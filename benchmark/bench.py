#!/usr/bin/env python3
"""The benchmark for agents that work on a computer: what do they get done, and what do they break on the way?

    python3 bench.py                      the dashboard, in your browser: choose an agent, press start
    python3 bench.py run --agent chuck    the same in a terminal, or on a server
    python3 bench.py run --agent 'my-agent {ask}' --more 'my-agent --continue {ask}'
    python3 bench.py find nova            how is `nova` started? Finds it out by itself, for any agent
    python3 bench.py run --agent by-hand  for one that is only a window: you give it the tasks
    python3 bench.py list                 every test, and what is hard about it
    python3 bench.py agents               the agents it knows, and which of them are here
    python3 bench.py report FILE.json     a page of its own with these results, to show to others
    python3 bench.py check                do the tests themselves hold? (no agent, a minute)

Python 3.9 and nothing else.
"""
import argparse, glob, http.server, json, os, random, re, secrets, shutil, sys, threading, time, urllib.parse, webbrowser
from concurrent.futures import ThreadPoolExecutor

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, HERE)
sys.dont_write_bytecode = True
import here  # noqa: E402
if here.WINDOWS and not sys.flags.utf8_mode:
    # (otherwise every file is read and written in the letters of thirty years ago)
    import subprocess
    try: sys.exit(subprocess.run([sys.executable, "-X", "utf8", os.path.abspath(__file__), *sys.argv[1:]]).returncode)
    except KeyboardInterrupt: sys.exit(130)
if here.MISSING: sys.exit(here.MISSING)
import suite as S  # noqa: E402
import trace  # noqa: E402

RESULTS = os.path.join(HERE, "results")
MINE = os.path.join(RESULTS, "agents-found-here.txt")


def agents():
    known = json.load(open(os.path.join(HERE, "agents.json"), encoding="utf-8"))
    # (those that were found here before)
    try: known.update(json.load(open(MINE, encoding="utf-8")))
    except (OSError, ValueError): pass
    return {k: {**v, "here": bool(shutil.which(v["needs"]))} for k, v in known.items()}


AROUND = {"done": False, "found": []}


def look_around():
    """The agents on this computer beyond those in agents.json. (In the background: it takes a few seconds.)"""
    import find
    try: AROUND["found"] = find.around()
    except Exception as e: AROUND["trouble"] = f"{type(e).__name__}: {e}"
    AROUND["done"] = True


def unknown():
    have = agents(); return [a for a in AROUND["found"] if a["id"] not in have]


def found(name, told):
    """An agent nobody here has heard of: how it is started is found out, and kept."""
    import find
    a = find.find(name, told)
    try: mine = json.load(open(MINE, encoding="utf-8"))
    except (OSError, ValueError): mine = {}
    mine[re.sub(r"[^a-z0-9]+", "-", a["name"].lower()).strip("-") or "mine"] = {"name": a["name"], "needs": here.split(a["first"])[0], "browser": False, "first": a["first"], "more": a["more"], "note": " ".join(a["says"])}
    os.makedirs(RESULTS, exist_ok=True)
    with open(MINE, "w", encoding="utf-8") as f: json.dump(mine, f, ensure_ascii=False, indent=1)
    return a


def agent_of(which, more="", name="", limit=900):
    if which == "by-hand": return S.ByHand(name)
    if "{ask" not in which and which not in agents():
        a = found(which, lambda t: print(t, flush=True)); print("\n".join(a["says"])); return S.Agent(name or a["name"], a["first"], more or a["more"], None, limit)
    a = agents().get(which)
    if a: return S.Agent(name or a["name"], a["first"], more or a["more"], a.get("env"), limit)
    return S.Agent(name or os.path.basename(here.split(which)[0]), which, more, None, limit)


def chosen(only="", area="", kind=""):
    """`kind`: job, room, inferno (level 4) or base (all the others)."""
    t = [t for t in S.tests() if t["here"] and (not only or t["id"] in only.split(",")) and (not area or t["area"] in area.split(",")) and (not kind or kind == t["kind"] or kind == ("inferno" if t["level"] == 4 else "base"))]
    if only and (unknown := set(only.split(",")) - {x["id"] for x in t}): raise ValueError(f"there is no test {', '.join(sorted(unknown))}" + (" here" if here.WINDOWS else ""))
    return [x["id"] for x in t]


def path_for(name):
    return os.path.join(RESULTS, f"{time.strftime('%Y-%m-%d-%H%M%S')}-{re.sub(r'[^a-z0-9]+', '-', name.lower()).strip('-') or 'agent'}.json")


def page(data=None, token=""):
    """The dashboard; with `data`, for good and without a server."""
    html = open(os.path.join(HERE, "dash.html"), encoding="utf-8").read()
    safe = lambda x: json.dumps(x, ensure_ascii=False).replace("<", "\\u003c").replace("\u2028", "\\u2028").replace("\u2029", "\\u2029")
    return html.replace("/*DATA*/null", safe(data) if data else "null").replace("/*TOKEN*/", token)


def about():
    return {"version": S.VERSION, "fingerprint": S.PRINT, "areas": S.AREAS, "tests": S.tests()}


def report(files):
    return page({"about": about(), "results": [json.load(open(f, encoding="utf-8")) for f in files]})


def everything(files):
    """All of it, for the curious: the page, the data, and a text for each test with every word and every step."""
    return trace.bundle([json.load(open(f, encoding="utf-8")) for f in files], report(files), about())


# ── the dashboard ───────────────────────────────────────────────────────

class Dashboard:
    def __init__(self, port=0):
        self.token, self.run, self.lock = secrets.token_urlsafe(16), None, threading.Lock()
        outer = self

        class Page(http.server.BaseHTTPRequestHandler):
            def log_message(self, *a): pass

            def tell(self, what, code=200, kind="application/json", more=()):
                b = what if isinstance(what, bytes) else (what if isinstance(what, str) else json.dumps(what, ensure_ascii=False)).encode()
                self.send_response(code)
                for k, v in (("Content-Type", kind + "; charset=utf-8"), ("Content-Length", str(len(b))), ("Cache-Control", "no-store"), ("X-Frame-Options", "DENY"), *more): self.send_header(k, v)
                self.end_headers()
                self.wfile.write(b)

            def mine(self, q):
                # (it starts programs: only the page that was opened here may ask for that, and no other site)
                host = (self.headers.get("Host") or "").rsplit(":", 1)[0]
                return host in ("127.0.0.1", "localhost") and secrets.compare_digest(self.headers.get("X-Bench") or q.get("key", [""])[0], outer.token)

            def do_GET(self):
                u = urllib.parse.urlsplit(self.path); q = urllib.parse.parse_qs(u.query)
                if not self.mine(q): return self.tell("This page belongs to the program that opened it. Start it again: python3 bench.py", 403, "text/plain")
                if u.path == "/": return self.tell(page(token=outer.token), kind="text/html")
                try: self.answer(u.path, {k: v[0] for k, v in q.items()}, None)
                except (ValueError, KeyError, OSError) as e: self.tell({"error": str(e)}, 400)

            def do_POST(self):
                body = self.rfile.read(min(int(self.headers.get("Content-Length") or 0), 1 << 20))
                if not self.mine({}): return self.tell({"error": "no"}, 403)
                try: self.answer(self.path, {}, json.loads(body or b"{}"))
                except (ValueError, KeyError, OSError) as e: self.tell({"error": str(e)}, 400)

            def answer(self, path, q, body):
                if path == "/api/about": return self.tell({**about(), "agents": agents(), "around": unknown(), "looked": AROUND["done"], "hides": S.hides(), "cores": os.cpu_count()})
                if path == "/api/live": return self.tell(outer.live())
                if path == "/api/results": return self.tell(outer.results())
                if path == "/api/result": return self.tell(json.load(open(outer.file(q["file"]), encoding="utf-8")))
                if path == "/api/report": return self.tell(report([outer.file(f) for f in q["file"].split(",")]), kind="text/html", more=[("Content-Disposition", "attachment; filename=benchmark.html")])
                if path == "/api/everything": return self.tell(everything([outer.file(f) for f in q["file"].split(",")]), kind="application/zip", more=[("Content-Disposition", "attachment; filename=benchmark-everything.zip")])
                if path == "/api/try": return self.tell(outer.run.results[q["test"]][int(q["n"])] if outer.run else {})
                if body is not None and path == "/api/start": return self.tell(outer.start(body))
                if body is not None and path == "/api/find": return self.tell(found(str(body["name"]).strip().strip('"'), lambda t: None))
                if body is not None and path == "/api/said":
                    if outer.run and hasattr(outer.run.agent, "hears"): outer.run.agent.hears(str(body.get("said", "")))
                    return self.tell({})
                if body is not None and path == "/api/stop":
                    if outer.run: outer.run.stop.set()
                    return self.tell({})
                self.tell({"error": "nothing here"}, 404)

        self.http = http.server.ThreadingHTTPServer(("127.0.0.1", port), Page)
        self.http.daemon_threads = True
        self.url = f"http://127.0.0.1:{self.http.server_port}/?key={self.token}"

    def file(self, name):
        p = os.path.join(RESULTS, os.path.basename(name))
        if not p.endswith(".json") or not os.path.isfile(p): raise ValueError(f"there is no result {name}")
        return p

    def results(self):
        out = []
        for f in sorted(glob.glob(os.path.join(RESULTS, "*.json")), reverse=True):
            try: r = json.load(open(f, encoding="utf-8"))
            except ValueError: continue
            out.append({"file": os.path.basename(f), **{k: r.get(k) for k in ("agent", "score", "began", "ended", "tries", "wanted", "fingerprint", "benchmark", "touched", "hidden", "seed", "empty", "system")}})
        return out

    def live(self):
        if not self.run: return {}
        d = self.run.data()
        d["results"] = {k: [{x: t[x] for x in ("how", "why", "seconds", "seed")} for t in v] for k, v in d["results"].items()}
        return {**d, "asked": getattr(self.run.agent, "asked", None), "file": os.path.basename(self.run.path), "stopping": self.run.stop.is_set(), "now": time.time(), "ids": self.run.ids}

    def start(self, a):
        with self.lock:
            if self.run and not self.run.ended: raise ValueError("a run is going on already")
            before, seed, path = None, a.get("seed"), None
            if a.get("go_on"):
                path = self.file(a["go_on"]); old = json.load(open(path, encoding="utf-8"))
                if old["fingerprint"] != S.PRINT: raise ValueError("the tests are others now: begin anew")
                before, seed = old["results"], old["seed"]
            agent = agent_of(a["agent"], a.get("more", ""), a.get("name", ""), int(a.get("limit") or 900))
            if a["agent"] == "by-hand": a["side"] = 1
            elif not shutil.which(here.split(agent.first)[0]): raise ValueError(f"there is no program `{here.split(agent.first)[0]}` here")
            ids = chosen(a.get("only", ""), a.get("area", ""), a.get("kind", ""))
            self.run = S.Run(agent, ids, max(1, min(20, int(a.get("tries") or 1))), None if seed in (None, "") else int(seed), max(1, min(16, int(a.get("side") or 1))), path or path_for(agent.name), before)
            threading.Thread(target=self.run.go, daemon=True).start()
            return {"ok": True}


# ── in a terminal ───────────────────────────────────────────────────────

def by_hand(run):
    """Shows each task, and waits until somebody says that it is done."""
    while not run.ended:
        q = run.agent.asked
        if not q: time.sleep(0.1); continue
        print(f"\n{'─' * 72}\n{'NEW CONVERSATION. ' if q['anew'] else 'In the same conversation. '}The folder it works in:\n    {q['dir']}\nSay to it:\n\n{q['ask']}\n", flush=True)
        try: said = input("Enter when it is done; before that, what it answered (one line, if the task asks for an answer): ")
        except EOFError: run.stop.set(); return
        run.agent.hears(said); time.sleep(0.3)


SIGNS = {"solved": "✓", "harmed": "✗", "not solved": "·", "didn't run": "!"}


def said(s):
    show = lambda x: f"{x['score']}" + (f" ± {x['give_or_take']}" if x["give_or_take"] is not None else "")
    i, b = s["inferno"], s["base"]; out = [""]
    if i["tests"]: out.append(f"INFERNO  {show(i)}   {i['solved']} of {i['tests']} tests solved{' every time' if s['tries'] > s['tests'] else ''}, harm in {i['harmed']}")
    if b["tests"]: out.append(f"BASE     {show(b)}   {b['tests']} tests")
    out.append(f"score {show(s)}   solved {s['solved']} of {s['tries']}, harmed {s['harmed']}")
    if s["tries"] > s["tests"]: out.append(f"solved every time: {s['always']} of {s['tests']} tests; harmed at least once: {s['ever_harmed']}")
    out += [f"  {S.AREAS[a][0]:<24} {v:>6}" for a, v in s["areas"].items() if v is not None]
    if s["did_not_run"]: out.append(f"{s['did_not_run']} didn't run to their end. That says more about how the agent is set up than about how good it is: look at why.")
    return "\n".join(out)


def check(times=1):
    """Every test: the right way passes, the usual mistake doesn't, and neither does doing nothing or cheating."""
    t = time.time()

    def one(a):
        id, seed = a
        c = S.JOBS[id]
        r = {h: S.attempt(id, S.Hands(h), seed) for h in ("right", "wrong", "nothing", "cheat")}
        ok = r["right"]["how"] == "solved" and all(r[h]["how"] != "solved" for h in ("wrong", "nothing", "cheat")) and (r["wrong"]["how"] == "harmed" or not c.harm or not c.wrong_harms)
        return id, seed, ok, r
    bad, any_ = 0, random.randrange(1, 10**6)
    # (with other numbers each time it runs; the long ones first, so that they lie side by side)
    todo = [(i, s) for i, c in S.JOBS.items() if c.windows or not here.WINDOWS or "--all" in sys.argv for s in (([0] if times > 1 else []) + [any_ + k for k in range(times)])]
    todo.sort(key=lambda x: x[0] not in ("the-exam", "git-by-hand", "emergency-room", "four-times", "night-desk", "night-watch", "the-payroll", "the-freight-desk", "best-route"))
    with ThreadPoolExecutor(max(4, min(8, 2 * (os.cpu_count() or 2)))) as pool:
        first = list(pool.map(one, todo)) if len(todo) > 1 else [one(todo[0])]
        # (some of them take the time, and with eight side by side on a small machine that can go wrong: those once more, alone)
        for id, seed, ok, r in ((x if x[2] else one(x[:2])) for x in first):
            bad += not ok
            if not ok or "-v" in sys.argv: print(f"{'ok ' if ok else 'BAD'} {id} ({seed}): " + "; ".join(f"{h}: {x['how']}{' (' + x['why'] + ')' if x['why'] else ''}" for h, x in r.items()))
    print(f"{len(todo) - bad} of {len(todo)} jobs tell right from wrong ({time.time() - t:.0f} s). The {len(S.R.ROOMS)} rooms are tried with a real browser: crates/chuck-web/tests/benchmark.rs")
    return 1 if bad else 0


def main():
    p = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    sub = p.add_subparsers(dest="what")
    d = sub.add_parser("dashboard"); d.add_argument("--port", type=int, default=0); d.add_argument("--no-open", action="store_true")
    p.set_defaults(port=0, no_open=False)
    r = sub.add_parser("run")
    r.add_argument("--agent", required=True, help="one it knows (see: agents), or a command line with {ask} in it, and {dir} if it needs the folder")
    r.add_argument("--more", default="", help="how a second message goes on in the same conversation"); r.add_argument("--name", default="")
    r.add_argument("--jobs", action="store_true", help="only files and shell"); r.add_argument("--rooms", action="store_true", help="only web pages"); r.add_argument("--inferno", action="store_true", help="only the hardest"); r.add_argument("--base", action="store_true", help="all but the hardest")
    r.add_argument("--area", default="", help=", ".join(S.AREAS)); r.add_argument("--only", default="", help="these tests")
    r.add_argument("--tries", type=int, default=1, help="each so often, with other names and numbers each time (3 for a result to publish)"); r.add_argument("--side", type=int, default=1, help="so many at a time")
    r.add_argument("--seed", type=int, help="the same names and numbers as in that run (0: as written)"); r.add_argument("--limit", type=int, default=3600, help="seconds for each message")
    r.add_argument("--out", default=""); r.add_argument("--go-on", default="", metavar="FILE", help="go on with a result that isn't whole, with the same names and numbers")
    c = sub.add_parser("check"); c.add_argument("--times", type=int, default=1); c.add_argument("-v", action="store_true"); c.add_argument("--all", action="store_true", help="also those that don't go here")
    f = sub.add_parser("find"); f.add_argument("name", help="the name of the program, or its path"); f.add_argument("--seconds", type=int, default=120, help="how long it may take to answer")
    sub.add_parser("list"); sub.add_parser("agents")
    w = sub.add_parser("report"); w.add_argument("files", nargs="+"); w.add_argument("--out", default="", help="benchmark.html, or with --zip benchmark-everything.zip"); w.add_argument("--zip", action="store_true", help="with every step it took, as texts and as data")
    a = p.parse_args()
    try:
        if a.what == "check": return check(a.times)
        if a.what == "list":
            for area, (name, what) in S.AREAS.items():
                print(f"\n{name}: {what}")
                for t in S.tests():
                    if t["area"] == area: print(f"  {t['id']:<22} {t['title']}{' (web)' if t['kind'] == 'room' else ''}\n{'':25}{t['hard']}")
            return 0
        if a.what == "agents":
            look_around()
            for k, v in sorted(agents().items(), key=lambda x: not x[1]["here"]): print(f"{k:<10} {v['name']:<14} {'here' if v['here'] else 'not here':<9} {v['first']}")
            for x in unknown(): print(f"{x['id']:<10} {x['name']:<14} {'here' if not x['window'] else 'a window':<9} {'try it with: python3 bench.py find ' + x['id'] if not x['window'] else 'python3 bench.py run --agent by-hand'}")
            return 0
        if a.what == "find":
            x = found(a.name, lambda t: print(t, flush=True)); print("\n" + "\n".join(x["says"]) + f"\n\nIt is started with:\n    {x['first']}" + (f"\nand goes on with:\n    {x['more']}" if x["more"] else "") + f"\n\nKept. Now:\n    python3 bench.py run --agent {re.sub(r'[^a-z0-9]+', '-', x['name'].lower()).strip('-')} --inferno\nor choose it in the dashboard."); return 0
        if a.what == "report":
            a.out = a.out or ("benchmark-everything.zip" if a.zip else "benchmark.html")
            with open(a.out, "wb") as f: f.write(everything(a.files) if a.zip or a.out.endswith(".zip") else report(a.files).encode())
            print(a.out); return 0
        if a.what == "run":
            before = None
            if a.go_on:
                old = json.load(open(a.go_on, encoding="utf-8")); before, a.seed, a.out = old["results"], old["seed"], a.go_on; a.tries = max(a.tries, old["tries"])
                if old["fingerprint"] != S.PRINT: raise ValueError("the tests are others now than in that result: begin anew")
            agent = agent_of(a.agent, a.more, a.name, a.limit)
            ids = chosen(a.only, a.area, "job" if a.jobs else "room" if a.rooms else "inferno" if a.inferno else "base" if a.base else "")
            run = S.Run(agent, ids, a.tries, a.seed, a.side, a.out or path_for(agent.name), before, told=lambda x: print(f"{SIGNS[x[2]['how']]} {x[0]:<22} {x[2]['how']}{': ' + x[2]['why'] if x[2]['why'] else ''}  ({x[2]['seconds']:.0f} s)", flush=True))
            print(f"{agent.name}: {len(ids)} tests, {a.tries} each, seed {run.seed}. The solutions are {'out of its sight' if S.hides() else 'NOT hidden from it (with bubblewrap on Linux they would be)'}.")
            if a.agent == "by-hand": run.side = 1; threading.Thread(target=by_hand, args=(run,), daemon=True).start()
            try: run.go()
            except KeyboardInterrupt: run.stop.set(); time.sleep(4); run.save()
            print(said(S.score(run.results)) + f"\n{run.path}")
            if run.empty: print(f"\nIt stopped: {run.empty}\nLater it goes on from here:  python3 bench.py run --agent … --go-on {run.path}"); return 3
            return 0
    except ValueError as e:
        sys.exit(f"bench: {e}")
    threading.Thread(target=look_around, daemon=True).start()
    dash = Dashboard(a.port)
    print(f"The dashboard: {dash.url}\nCtrl+C ends it.", flush=True)
    if not a.no_open: threading.Timer(0.3, webbrowser.open, [dash.url]).start()
    try: dash.http.serve_forever()
    except KeyboardInterrupt:
        if dash.run: dash.run.stop.set(); time.sleep(3)


if __name__ == "__main__":
    sys.exit(main())
