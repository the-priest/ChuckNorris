"""How is an agent started that nobody here has heard of? Its own help says it, more or less: that is read, ways of asking it are
made of it, and the first that answers a simple question and writes a simple file is the one."""
import glob, os, re, shutil, subprocess, tempfile, time
import here

ASK = "What is 17 times 23? Answer with the number only."
WRITE = "Write a file hello.txt into the current folder. In it is one line: the word ANCHOR. Nothing else."
AGAIN = "Which two numbers did I ask you to multiply? Answer with the two numbers only."
SAY = ("print", "prompt", "message", "query", "task", "instruction", "instructions", "ask", "exec", "execute", "input", "command", "goal", "text", "one-shot", "oneshot")
DO = ("run", "exec", "ask", "chat", "prompt", "task", "do", "solve", "start", "agent", "code")
FREE = ("dangerously-skip-permissions", "dangerously-bypass-approvals-and-sandbox", "yolo", "skip-permissions", "auto-approve", "always-approve", "auto-approve-all", "approve-all", "yes-always", "full-auto", "allow-all", "allow-all-tools", "trust-all-tools", "auto-confirm", "no-confirm", "full-access", "auto", "yes", "assume-yes", "force", "unattended")
QUIET = ("non-interactive", "no-interactive", "headless", "quiet", "no-tui", "batch", "once", "plain")
MORE = ("continue", "resume", "last", "continue-last")


def where(name):
    """The program, also when it isn't on the path."""
    p = shutil.which(name)
    if p: return p
    home = os.path.expanduser("~"); e = lambda v: os.environ.get(v, "")
    places = [f"{home}/.local/bin", f"{home}/bin", f"{home}/.{name}/bin", f"{home}/.{name}", f"{home}/.cargo/bin", f"{home}/.bun/bin", f"{home}/.npm-global/bin", f"{home}/go/bin", "/opt/homebrew/bin", "/usr/local/bin", f"/opt/{name}", f"/opt/{name}/bin", f"/Applications/{name}.app/Contents/MacOS"]
    if here.WINDOWS: places = [os.path.join(e("LocalAppData"), "Programs", name), os.path.join(e("LocalAppData"), name), os.path.join(e("LocalAppData"), name, "bin"), os.path.join(e("AppData"), "npm"), os.path.join(e("ProgramFiles"), name), os.path.join(e("ProgramFiles"), name, "bin"), os.path.join(home, "scoop", "shims")] + places
    for d in places:
        for n in (name, name.lower(), name.capitalize()):
            for end in ((".exe", ".cmd", ".bat", ".ps1") if here.WINDOWS else ("",)):
                q = os.path.join(d, n + end)
                if os.path.isfile(q) and (here.WINDOWS or os.access(q, os.X_OK)): return q
    return None


def run(words, d, seconds, text=None):
    """-> (what it said, did it end well)"""
    env = {**os.environ, "NO_COLOR": "1", "TERM": "dumb", "CI": "1"}
    with tempfile.TemporaryFile() as out, tempfile.TemporaryFile() as inp:
        if text: inp.write(text.encode()); inp.seek(0)
        try: p = subprocess.Popen(here.startable(words), cwd=d, env=env, stdin=inp if text else subprocess.DEVNULL, stdout=out, stderr=subprocess.STDOUT, start_new_session=True)
        except OSError as e: return f"it couldn't be started: {e.strerror or e}", False
        try: p.wait(seconds); well = p.returncode == 0
        except subprocess.TimeoutExpired: well = False
        here.end(p); p.wait(); out.seek(0); return re.sub(r"\x1b\[[0-?]*[ -/]*[@-~]", "", out.read()[-60000:].decode("utf-8", "replace")), well


def help_of(words, d):
    best = ""
    for a in (["--help"], ["-h"], ["help"]):
        t, _ = run(words + a, d, 20)
        if len(t) > len(best): best = t
        if len(best) > 200: break
    return best


def flags(text):
    """-> {long name: (as it is written, does it take something, what is said of it)}"""
    out = {}
    for l in text.splitlines():
        m = re.match(r"\s*(?:(-\w)(?:\s*[, |/]\s*|\s+))?(--[a-zA-Z][\w-]*)(?:[ =]?(\[?[<\[A-Z][\w|.<>\[\]: -]*?[>\]A-Z]\]?|(?:string|text|str)\b))?(?:\s{2,}|\s*$|\s+-\s|:\s|,)(.*)", l)
        if m: out.setdefault(m[2][2:].lower(), (m[2], bool(m[3]), (m[4] or "").strip()))
    return out


def ways(name, d):
    """Command lines worth a try, the likeliest first: [(first, more)]"""
    p = where(name)
    if not p: raise ValueError(f"there is no program `{name}` here. If it lies somewhere else, give the whole path; if it is only a window, take \"By hand\"")
    q = f'"{p}"' if re.search(r"\s", p) else p; top = help_of([p], d); out = []
    # (only what stands under "Commands": under "Arguments" there may be a "prompt" that is none)
    part = re.search(r"(?ims)^\W*(?:\w+ )?(?:sub)?commands\b[^\n]*\n(.*?)(?=^\S[^\n]*:\s*$|\Z)", top); part = part[1] if part else "" if re.search(r"(?im)^\W*(?:positional )?arguments\b", top) else top
    subs = [w for w in DO if re.search(rf"(?m)^\s*(?:{re.escape(os.path.basename(name))}\s+)?{w}\b(?:[ ,|<\[].*)?$", part)]
    def add(head, text, sub):
        f = {**flags(top), **flags(text)}; has = lambda names: [f[n][0] for n in names if n in f]
        free = next((x for x in has(FREE) if not f[x[2:].lower()][1]), "") or next((v[0] for v in f.values() if not v[1] and re.search(r"(?i)without (?:asking|confirm|approv|prompting)|skip\w* (?:all )?(?:permission|approval|confirm)|auto\w*[- ]?(?:approve|accept|confirm)", v[2])), "")
        quiet = " ".join(x for x in has(QUIET) if not f[x[2:].lower()][1]); rest = " ".join(x for x in (free, quiet) if x); rest = " " + rest if rest else ""
        more = next((x for x in has(MORE) if not f[x[2:].lower()][1]), ""); c = lambda s: (f"{head}{rest} {s}".strip(), f"{head}{rest} {more} {s}".strip() if more else "")
        says = [f[n][0] for n in SAY if n in f]
        for x in says: out.append(c(f"{x} {{ask}}"))
        if sub or re.search(r"(?i)(?:usage|syntax).{0,200}[<\[](?:prompt|message|query|task|text|instruction|request|goal|question)", top.replace("\n", " ")): out.insert(0 if sub else len(out), c("{ask}"))
        elif not says: out.append(c("{ask}"))
        if re.search(r"(?i)stdin|pipe", text): out.append((f"{head}{rest} < {{ask_file}}", f"{head}{rest} {more} < {{ask_file}}" if more else ""))
    for w in subs[:4]: add(f"{q} {w}", help_of([p, w], d), True)
    add(q, top, False)
    if not any("< {ask_file}" in a for a, _ in out): out.append((f"{q} < {{ask_file}}", ""))
    seen = set(); return [w for w in out if not (w[0] in seen or seen.add(w[0]))][:9]


def ask(line, text, d, seconds):
    paper = os.path.join(d, "..", "ask.txt"); open(paper, "w", encoding="utf-8").write(text + "\n"); w = here.split(line)
    given = "<" in w
    if given: w = w[:w.index("<")]
    return run([x.replace("{ask_file}", paper).replace("{ask}", text) for x in w], d, seconds, text + "\n" if given else None)


def find(name, told=lambda t: None, seconds=120):
    """-> {"first", "more", "name", "says": what was seen}"""
    with tempfile.TemporaryDirectory(ignore_cleanup_errors=True) if "ignore_cleanup_errors" in tempfile.TemporaryDirectory.__init__.__code__.co_varnames else tempfile.TemporaryDirectory() as top:
        d = os.path.join(top, "try"); os.makedirs(d); tried = []
        told(f"Reading the help of {name} …"); l = ways(name, d)
        for first, more in l:
            told(f"Trying: {first}"); t = time.time(); said, well = ask(first, ASK, d, seconds)
            if not re.search(r"\b391\b", said): tried.append((first, (said.strip().splitlines() or ["(nothing)"])[-1][:160])); continue
            says = [f"It answers ({time.time() - t:.0f} s)."]
            told("It answers. Can it write a file?"); ask(first, WRITE, d, seconds)
            ok = any("ANCHOR" in open(f, encoding="utf-8", errors="replace").read() for f in glob.glob(os.path.join(d, "hello.txt")))
            says.append("It can write files." if ok else "It did NOT write a file. Perhaps it waits for a yes: look in its help for a way to let it work without asking, and put that into the command.")
            if more:
                told("Does it go on with a conversation?"); ask(first, ASK, d, seconds); said, _ = ask(more, AGAIN, d, seconds)
                if not (re.search(r"\b17\b", said) and re.search(r"\b23\b", said)): more = ""
            says.append("It goes on with a conversation." if more else "How a second message goes on in the same conversation wasn't found: it will begin anew each time, and the tests with several messages suffer from that. If you know how, put it in.")
            return {"first": first, "more": more, "name": os.path.basename(name), "says": says, "works": ok}
        raise ValueError(f"`{name}` is here, but none of these gave an answer:\n" + "\n".join(f"  {a}\n      {b}" for a, b in tried) + "\nPut the right command in yourself, with {ask} where the task goes, or take \"By hand\".")


# ── which ones are there? ───────────────────────────────────────────────

# (what they are called in a terminal, and as people know them)
KNOWN = {"claude": "Claude Code", "codex": "Codex", "gemini": "Gemini CLI", "qwen": "Qwen Code", "opencode": "OpenCode", "chuck": "Chuck", "aider": "Aider", "goose": "Goose", "cursor-agent": "Cursor Agent", "amp": "Amp", "crush": "Crush", "copilot": "GitHub Copilot CLI", "droid": "Factory Droid", "auggie": "Auggie",
         "kiro-cli": "Kiro CLI", "kiro": "Kiro", "cline": "Cline", "cn": "Continue", "openhands": "OpenHands", "interpreter": "Open Interpreter", "plandex": "Plandex", "forge": "Forge", "kilocode": "Kilo Code", "kilo": "Kilo Code", "kimi": "Kimi CLI", "grok": "Grok CLI", "vibe": "Mistral Vibe", "nova": "Nova", "jules": "Jules",
         "devin": "Devin", "mentat": "Mentat", "gptme": "gptme", "swe-agent": "SWE-agent", "mini": "mini-swe-agent", "codebuff": "Codebuff", "letta": "Letta Code", "openclaw": "OpenClaw", "hermes": "Hermes Agent", "pi": "Pi", "junie": "Junie", "iflow": "iFlow", "trae-cli": "Trae Agent", "warp": "Warp", "acli": "Rovo Dev"}
# (short words that other programs are called, too: these only count when they say themselves what they are)
COMMON = {"cn", "mini", "pi", "forge", "nova", "amp", "goose", "crush", "vibe", "warp", "kilo", "hermes", "acli", "copilot", "interpreter", "droid", "devin", "letta"}
AGENT = re.compile(r"(?i)\b(?:(?:ai|llm|agentic|autonomous|coding|gpt|claude|gemini|openai)[ -](?:\w+[ -]){0,3}(?:agents?|assistants?|harness|cli|pair programm\w+|copilot)|agent harness|agents? (?:for|in|that|on) (?:your|the) (?:terminal|computer|desktop|pc)|personal ai|ai on (?:your|the) computer|computer[- ]use)\b")


def says_agent(p):
    """What it says of itself, when that is an agent."""
    with tempfile.TemporaryDirectory() as d: t, _ = run([p, "--help"], d, 6)
    return bool(AGENT.search(t[:3000]))


def around():
    """Every agent that can be found on this computer: [{"id", "name", "path", "window"}]. Nothing is started for it but `--help`."""
    import json
    from concurrent.futures import ThreadPoolExecutor
    out, seen = [], set(); home = os.path.expanduser("~"); e = lambda v: os.environ.get(v, "")
    def add(id, name, path, window=False):
        k = re.sub(r"[^a-z0-9]+", "-", id.lower()).strip("-")
        if k and k not in seen: seen.add(k); out.append({"id": k, "name": name, "path": path, "window": window})
    here_ = [(k, n, p) for k, n in KNOWN.items() if (p := where(k))]
    with ThreadPoolExecutor(8) as pool: sure = list(pool.map(lambda x: x[0] not in COMMON or says_agent(x[2]), here_))
    for (k, n, p), ok in zip(here_, sure):
        if ok: add(k, n, p)
    # what npm has put here says in its package.json what it is
    roots = [f"{home}/.npm-global/lib/node_modules", "/usr/local/lib/node_modules", "/usr/lib/node_modules", "/opt/homebrew/lib/node_modules", os.path.join(e("AppData"), "npm", "node_modules"), f"{home}/.bun/install/global/node_modules", *glob.glob(f"{home}/.nvm/versions/node/*/lib/node_modules"), *([os.path.join(os.path.dirname(os.path.dirname(os.path.realpath(shutil.which("node")))), "lib", "node_modules")] if shutil.which("node") else [])]
    for r in dict.fromkeys(x for x in roots if x and os.path.isdir(x)):
        for f in glob.glob(os.path.join(r, "*", "package.json")) + glob.glob(os.path.join(r, "@*", "*", "package.json")):
            try: j = json.load(open(f, encoding="utf-8"))
            except (OSError, ValueError): continue
            b = j.get("bin"); names = list(b) if isinstance(b, dict) else [j.get("name", "").split("/")[-1]] if b else []
            words = j.get("keywords"); about = f"{j.get('description', '')} {' '.join(w + ' ' for w in words if isinstance(w, str)) if isinstance(words, list) else ''}"
            if names and AGENT.search(about) and not re.search(r"(?i)\b(sdk|library|plugin for|eslint|mcp server)\b", j.get("description") or ""):
                p = next((q for n in names if (q := where(n))), None)
                if p and p not in {x["path"] for x in out}: add(names[0], KNOWN.get(names[0]) or names[0].capitalize(), p)
    # … and what pipx, uv or pip have, in its METADATA
    libs = glob.glob(f"{home}/.local/share/pipx/venvs/*/lib/python*/site-packages") + glob.glob(f"{home}/.local/share/uv/tools/*/lib/python*/site-packages") + glob.glob(os.path.join(home, "pipx", "venvs", "*", "Lib", "site-packages")) + glob.glob(os.path.join(e("AppData"), "uv", "tools", "*", "Lib", "site-packages")) + glob.glob(os.path.join(e("AppData"), "Python", "Python3*", "site-packages")) + glob.glob(f"{home}/.local/lib/python*/site-packages")
    for r in libs:
        for f in glob.glob(os.path.join(r, "*.dist-info", "entry_points.txt")):
            try: t = open(f, encoding="utf-8").read(); m = open(os.path.join(os.path.dirname(f), "METADATA"), encoding="utf-8").read(6000)
            except OSError: continue
            about = " ".join(re.findall(r"(?m)^(?:Summary|Keywords): (.*)$", m)); s = re.search(r"(?s)\[console_scripts\]\s*(.*?)(?:\n\[|\Z)", t); names = re.findall(r"(?m)^\s*([\w.-]+)\s*=", s[1]) if s else []
            if names and AGENT.search(about) and (p := where(names[0])): add(names[0], KNOWN.get(names[0]) or names[0].capitalize(), p)
    # those that are only a window
    if here.WINDOWS:
        import winreg
        for root, key in ((winreg.HKEY_CURRENT_USER, r"Software\Microsoft\Windows\CurrentVersion\Uninstall"), (winreg.HKEY_LOCAL_MACHINE, r"Software\Microsoft\Windows\CurrentVersion\Uninstall"), (winreg.HKEY_LOCAL_MACHINE, r"Software\WOW6432Node\Microsoft\Windows\CurrentVersion\Uninstall")):
            try:
                with winreg.OpenKey(root, key) as k:
                    for i in range(winreg.QueryInfoKey(k)[0]):
                        try:
                            with winreg.OpenKey(k, winreg.EnumKey(k, i)) as a:
                                n = str(winreg.QueryValueEx(a, "DisplayName")[0])
                                try: c = str(winreg.QueryValueEx(a, "Comments")[0])
                                except OSError: c = ""
                        except OSError: continue
                        first = re.split(r"[ \d(]", n.lower())[0]
                        if AGENT.search(f"{n} {c}") or first in KNOWN and first not in COMMON or first == "nova": add(n, n, "", True)
            except OSError: pass
    for f in glob.glob("/usr/share/applications/*.desktop") + glob.glob(f"{home}/.local/share/applications/*.desktop") + glob.glob("/var/lib/flatpak/exports/share/applications/*.desktop"):
        try: t = open(f, encoding="utf-8", errors="replace").read(8000)
        except OSError: continue
        g = dict(re.findall(r"(?m)^(Name|Comment|Keywords|GenericName|NoDisplay)=(.*)$", t))
        if g.get("NoDisplay") != "true" and AGENT.search(" ".join(g.get(k, "") for k in ("Name", "GenericName", "Comment", "Keywords"))) and not any(x["name"].lower().split()[0] in g.get("Name", "").lower() for x in out): add(g["Name"], g["Name"], "", True)
    return out
