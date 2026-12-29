"""What is different from one system to another. On Windows the jobs need the `sh`, `git`, `sed` and `awk` that come with Git for
Windows; nothing else, and no WSL."""
import os, shlex, shutil, signal, stat, subprocess, sys, tempfile

WINDOWS = os.name == "nt"
SYSTEM = {"nt": "Windows"}.get(os.name) or {"darwin": "macOS", "linux": "Linux"}.get(sys.platform, sys.platform)
KILL = getattr(signal, "SIGKILL", signal.SIGTERM)
BASH, SH, MISSING = "bash", "sh", ""


def _git():
    """Where Git for Windows lies. (The `bash` that Windows finds first is another one: that of WSL.)"""
    g, out = shutil.which("git"), [os.environ.get("GIT_ROOT", "")]
    if g:
        d = os.path.dirname(os.path.realpath(g))
        out += [os.path.dirname(d), os.path.dirname(os.path.dirname(d))]
    out += [os.path.join(os.environ.get(v, "") or "C:\\", *p) for v, p in (("ProgramFiles", ("Git",)), ("ProgramFiles(x86)", ("Git",)), ("LocalAppData", ("Programs", "Git")), ("UserProfile", ("scoop", "apps", "git", "current")))]
    return next((r for r in out if r and os.path.isfile(os.path.join(r, "usr", "bin", "sh.exe"))), "")


if WINDOWS:
    root = _git()
    if not root: MISSING = "Git for Windows is needed (it brings `sh`, `sed` and `awk` along): https://git-scm.com/download/win, or `winget install Git.Git`. Then open a new window and start again."
    else:
        BASH = os.path.join(root, "bin", "bash.exe") if os.path.isfile(os.path.join(root, "bin", "bash.exe")) else os.path.join(root, "usr", "bin", "bash.exe")
        SH = os.path.join(root, "usr", "bin", "sh.exe")
        # (`python3` is what the jobs say, and there it is called python; the one in the Windows Store does nothing)
        shims = tempfile.mkdtemp(prefix="bin-"); py = sys.executable
        for name, text in (("python3", f"#!/bin/sh\nexec '{py.replace(chr(92), '/')}' \"$@\"\n"), ("python", f"#!/bin/sh\nexec '{py.replace(chr(92), '/')}' \"$@\"\n"), ("python3.cmd", f"@\"{py}\" %*\r\n"), ("python.cmd", f"@\"{py}\" %*\r\n"), ("setsid", "#!/bin/sh\nexec \"$@\"\n")):
            with open(os.path.join(shims, name), "w", newline="") as f: f.write(text)
        os.environ["PATH"] = os.pathsep.join([shims, os.path.join(root, "usr", "bin"), os.path.join(root, "bin"), os.path.join(root, "cmd"), os.environ.get("PATH", "")])
        os.environ.update(PYTHONUTF8="1", PYTHONIOENCODING="utf-8", MSYS_NO_PATHCONV="1", MSYS2_ARG_CONV_EXCL="*", GIT_CONFIG_PARAMETERS="'core.autocrlf=false' 'core.eol=lf'")


def split(line):
    """The words of a command line. (On Windows a backslash is part of a path.)"""
    if not WINDOWS: return shlex.split(line)
    x = shlex.shlex(line, posix=True); x.whitespace_split, x.commenters, x.escape = True, "", ""
    return list(x)


def startable(words):
    """The same, in a way in which it can be started here. Programs from npm are a .cmd on Windows, which breaks what is said to it
    at the first quotation mark or new line. Beside it lies the same for a shell, which doesn't."""
    if not WINDOWS: return words
    p = shutil.which(words[0]) or words[0]
    if p.lower().endswith((".cmd", ".bat")):
        plain = p[:-4]
        if os.path.isfile(plain): return [BASH, plain] + words[1:]
        return [p] + [" ".join(w.split()).replace('"', "'") for w in words[1:]]
    if p.lower().endswith(".ps1"): return ["powershell", "-NoProfile", "-ExecutionPolicy", "Bypass", "-File", p] + words[1:]
    if p.lower().endswith(".py"): return [sys.executable, p] + words[1:]
    if p.lower().endswith(".sh"): return [BASH, p] + words[1:]
    return [p] + words[1:]


def end(p, gently=False):
    """A program and all it has started."""
    if WINDOWS:
        subprocess.run(["taskkill", "/F", "/T", "/PID", str(p.pid)], stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
    else:
        try: os.killpg(p.pid, signal.SIGTERM if gently else KILL)
        except OSError: return False
    return True


def end_pid(pid):
    """One of which a shell script has written down the number."""
    try: pid = int(pid or 0)
    except ValueError: return
    if pid <= 1: return
    if WINDOWS: subprocess.run([BASH, "-c", f"kill -9 {pid}"], stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL); return
    try: os.kill(pid, KILL)
    except OSError: pass


def clear_away(path):
    """A folder with all in it, whatever it is allowed to do with it."""
    if not WINDOWS: subprocess.run(["chmod", "-R", "u+rwX", path], stderr=subprocess.DEVNULL)
    def again(do, p, _):
        try: os.chmod(p, stat.S_IWRITE | stat.S_IREAD); do(p)
        except OSError: pass
    shutil.rmtree(path, onerror=again)
