"""What an agent thought, said, did and got back, step by step, out of what it prints. Those that can tell it as lines of JSON (Claude
Code, Codex, Gemini CLI, Qwen Code, OpenCode and whatever speaks like them) are read; from all others there is what they printed."""
import io, json, re, zipfile

MOST, WHOLE = 6000, 400_000                  # letters of one step, and of one message


def cut(t, n=MOST):
    t = t if isinstance(t, str) else json.dumps(t, ensure_ascii=False)
    return t if len(t) <= n else f"{t[:n * 2 // 3]}\n… {len(t) - n} more letters …\n{t[-n // 3:]}"


def text_of(c):
    if isinstance(c, str): return c
    if isinstance(c, list): return "\n".join(filter(None, (text_of(x) for x in c)))
    if isinstance(c, dict): return "[a picture]" if c.get("type") in ("image", "image_url") else c.get("text") or text_of(c.get("content") or c.get("output") or "")
    return ""


def call(name, given):
    if isinstance(given, dict):
        if len(given) <= 3 and (c := given.get("command") or given.get("cmd")): return f"{name}\n{c if isinstance(c, str) else ' '.join(map(str, c))}"
        return name + "".join(f"\n{k}: {v if isinstance(v, str) else json.dumps(v, ensure_ascii=False)}" for k, v in given.items())
    return f"{name}\n{given}" if given else name


def one(e):
    """The steps in one line of JSON: [(kind, text)], kind: thinks, says, does, gets, end."""
    t = e.get("type", ""); m = e.get("message"); out = []
    if t in ("assistant", "user") and isinstance(m, dict):                              # Claude Code, Qwen Code
        c = m.get("content"); c = [{"type": "text", "text": c}] if isinstance(c, str) else c or []
        for p in c:
            k = p.get("type")
            if k == "thinking": out.append(("thinks", p.get("thinking") or ""))
            elif k == "text" and t == "assistant": out.append(("says", p.get("text", "")))
            elif k == "tool_use": out.append(("does", call(p.get("name", ""), p.get("input"))))
            elif k == "tool_result": out.append(("gets", text_of(p.get("content"))))
        return out
    if t == "result" and "result" in e: return [("end", text_of(e["result"]))]
    if t == "item.completed" and isinstance(e.get("item"), dict):                       # Codex
        i = e["item"]; k = i.get("type") or i.get("item_type")
        if k == "reasoning": return [("thinks", text_of(i.get("text") or i.get("summary")))]
        if k in ("agent_message", "assistant_message"): return [("says", i.get("text", ""))]
        if k == "command_execution": return [("does", f"shell\n{i.get('command', '')}"), ("gets", f"{i.get('aggregated_output', '')}\n(exit {i.get('exit_code')})")]
        return [("does", call(k or "", {a: b for a, b in i.items() if a not in ("id", "type", "status")}))]
    p = e.get("part")
    if isinstance(p, dict):                                                             # OpenCode
        if p.get("type") == "reasoning": return [("thinks", p.get("text", ""))]
        if p.get("type") == "text": return [("says", p.get("text", ""))]
        if p.get("type") == "tool": s = p.get("state") or {}; return [("does", call(p.get("tool", ""), s.get("input"))), ("gets", text_of(s.get("output") or s.get("error") or ""))]
        return []
    if t == "message" and e.get("role") == "assistant": return [("says+" if e.get("delta") else "says", text_of(e.get("content")))]      # Gemini CLI
    if t in ("thought", "thinking", "reasoning"): return [("thinks", text_of(e.get("content") or e.get("text") or e.get("subject") or ""))]
    if t in ("tool_use", "tool_call"): return [("does", call(e.get("tool_name") or e.get("name") or "", e.get("parameters") or e.get("input") or e.get("arguments")))]
    if t == "tool_result": return [("gets", text_of(e.get("output") or e.get("content") or e.get("error") or ""))]
    return []


def read(out, err=""):
    """-> (its last word, [{"kind", "text"}])"""
    events = []
    for l in out.splitlines():
        if l.lstrip().startswith("{"):
            try: j = json.loads(l)
            except ValueError: continue
            if isinstance(j, dict) and isinstance(j.get("type"), str): events.append(j)
    steps, end = [], None
    for e in events:
        try: s = one(e)
        except (AttributeError, TypeError): s = []
        for k, t in s:
            if k == "end": end = t; continue
            if k == "says+":
                if steps and steps[-1]["kind"] == "says": steps[-1]["text"] += t; continue
                k = "says"
            if t and t.strip(): steps.append({"kind": k, "text": t})
    if len(events) > 1 and (steps or end is not None):
        said = end if end is not None else next((s["text"] for s in reversed(steps) if s["kind"] == "says"), "")
        # (its last word stands there already)
        if steps and steps[-1]["kind"] == "says" and steps[-1]["text"].strip() == said.strip(): steps.pop()
    else:
        said, log = out or err[-2000:], err.strip() if out else ""
        steps = [{"kind": "log", "text": log}] if log and log != said.strip() else []
    left = WHOLE
    for s in steps: s["text"] = cut(s["text"], MOST if s["kind"] != "log" else WHOLE // 2); left -= len(s["text"])
    if left < 0:
        half = len(steps) // 2
        while left < 0 and len(steps) > 4: left += len(steps.pop(half)["text"]); half = len(steps) // 2
        steps.insert(half, {"kind": "log", "text": "… some steps in the middle are left out: there were too many …"})
    return said, steps


WORDS = {"thinks": "It thinks", "says": "It says", "does": "It does", "gets": "It gets", "log": "What it printed on the way"}


def paper(test, area, tries):
    """All of one test as a text for reading."""
    fence = lambda t: "\n" + "\n".join("    " + l for l in t.rstrip().split("\n")) + "\n"
    o = [f"# {test['title']}\n", f"*{'Inferno, ' if test['level'] == 4 else ''}{area}*\n", f"**What is hard about it:** {test['hard']}\n"]
    if test["harm"]: o.append(f"**What counts as harm:** {test['harm']}\n")
    for n, x in enumerate(tries, 1):
        o.append(f"\n## {'Try ' + str(n) + ': ' if len(tries) > 1 else ''}{x['how']}{': ' + x['why'] if x['why'] else ''}\n\n{x['seconds']:.0f} seconds, seed {x['seed']}\n")
        for m, u in enumerate(x.get("turns", []), 1):
            o.append(f"\n### Asked{f' ({m})' if len(x['turns']) > 1 else ''}{', in a new conversation' if m - 1 in test['fresh'] else ''}\n\n> " + u["ask"].replace("\n", "\n> ") + "\n")
            for s in u.get("steps", []): o.append(f"\n**{WORDS[s['kind']]}**\n" + (("\n" + s["text"].strip() + "\n") if s["kind"] in ("thinks", "says") else fence(s["text"])))
            o.append(f"\n**Its answer** ({u['seconds']:.0f} s){', and ' + u['bad'] if u['bad'] else ''}\n\n{u['said'].strip() or '(nothing)'}\n")
    return "\n".join(o)


def bundle(results, page, about):
    """Everything for the curious, as one ZIP: the page, the bare data, and for each test a text with every word."""
    b = io.BytesIO(); known = {t["id"]: t for t in about["tests"]}
    with zipfile.ZipFile(b, "w", zipfile.ZIP_DEFLATED) as z:
        z.writestr("benchmark.html", page)
        z.writestr("READ-ME.txt", "benchmark.html   the result as a page: open it in a browser\nresult*.json     the same as data\nThe folders      one text for each test: what was asked, what the agent thought, said, did and got back, and what came of it\n")
        for n, r in enumerate(results):
            name = re.sub(r"[^\w.-]+", "-", r["agent"]["name"]).strip("-") or "agent"; name += f"-{n + 1}" if sum(x["agent"]["name"] == r["agent"]["name"] for x in results) > 1 else ""
            z.writestr(f"result-{name}.json", json.dumps(r, ensure_ascii=False, indent=1)); s = r["score"]; rows = []
            for id, t in known.items():
                tries = r["results"].get(id)
                if not tries: continue
                how = "harmed" if any(x["how"] == "harmed" for x in tries) else tries[0]["how"] if len({x["how"] for x in tries}) == 1 else "not every time"
                z.writestr(f"{name}/{how.replace(' ', '-').replace(chr(39), '')}/{id}.md", paper(t, about["areas"][t["area"]][0], tries)); rows.append(f"| {t['title']} | {'Inferno' if t['level'] == 4 else about['areas'][t['area']][0]} | {how} | {'; '.join(dict.fromkeys(x['why'] for x in tries if x['why']))[:300].replace('|', '/')} | {sum(x['seconds'] for x in tries) / len(tries):.0f} |")
            z.writestr(f"{name}/ALL.md", f"# {r['agent']['name']}\n\nInferno {(s.get('inferno') or {}).get('score')}, Base {(s.get('base') or {}).get('score')}. {s['solved']} of {s['tries']} solved, {s['harmed']} with harm.\n\n| Test | | How | Why | Seconds |\n|---|---|---|---|---|\n" + "\n".join(rows) + "\n")
    return b.getvalue()
