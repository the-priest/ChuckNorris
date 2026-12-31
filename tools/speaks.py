#!/usr/bin/env python3
"""tools/speaks.py CHUCK: does Chuck's voice work on this computer? It is set up as a user would do it (a gigabyte and a half
comes from the net), says a sentence into a file instead of a loudspeaker, and each engine is asked once more by itself."""
import json, os, pathlib, struct, subprocess, sys, tempfile, time

sys.stdout.reconfigure(encoding="utf-8", errors="replace")
chuck = os.path.abspath(sys.argv[1])
home = pathlib.Path(tempfile.mkdtemp(prefix="chuck-speaks-")).resolve()
os.environ.update(HOME=str(home), PYTHONUTF8="1")
data, conf = home / ".local/share/chucknorris", home / ".config/chucknorris"
conf.mkdir(parents=True)
(home / "cat.py").write_text("import shutil, sys\nwith open(sys.argv[1], 'wb') as f:\n    shutil.copyfileobj(sys.stdin.buffer, f)\n")
SAYS = "Good morning. The build is done, all 12 tests pass, and nothing of yours was touched."
bad = []


def loud(raw):
    n = struct.unpack(f"<{len(raw) // 2}h", raw[:len(raw) // 2 * 2])
    return len(n) / 24000, (sum(x * x for x in n) / max(1, len(n))) ** 0.5


def judge(what, raw, secs):
    long, much = loud(raw)
    ok = 3 < long < 15 and much > 300
    print(f"{'ok ' if ok else 'NOT'} {what}: {long:.1f} s of sound, loudness {much:.0f}, after {secs:.1f} s", flush=True)
    ok or bad.append(what)


for more in ([], ["veteran"]):
    r = subprocess.run([chuck, "voice", "install", *more], stdin=subprocess.DEVNULL, stdout=subprocess.PIPE, stderr=subprocess.STDOUT, timeout=1500)
    print("\n".join(l for l in r.stdout.decode("utf-8", "replace").splitlines() if "%" not in l)[-1800:], f"\n(install {' '.join(more)}: {r.returncode})", flush=True)

for voice in ("am_michael", "veteran"):
    out = home / f"{voice}.raw"
    (conf / "settings.json").write_text(json.dumps({"kokoro_voice": voice, "voice_player": f"{sys.executable} {home / 'cat.py'} {out}"}))
    t = time.time()
    r = subprocess.run([chuck, "voice", "say", SAYS], stdin=subprocess.DEVNULL, stdout=subprocess.PIPE, stderr=subprocess.STDOUT, timeout=300)
    print(r.stdout.decode("utf-8", "replace")[-600:], end="")
    judge(f"Chuck says it as {voice}", out.read_bytes() if out.exists() else b"", time.time() - t)

# (when one can't, Chuck has another one read: so each is asked by itself)
beside, voices = data / "rust-sidecars", data / "voices"
py = data / ("voice/Scripts/python.exe" if os.name == "nt" else "voice/bin/python")
for name, args, how in (("kokoro_server.py", [voices / "kokoro/kokoro-v1.0.onnx", voices / "kokoro/voices-v1.0.bin"], {"voice": "am_michael", "lang": "en-us"}),
                        ("veteran_server.py", [voices / "veteran", beside / "veteran.npz"], {})):
    t = time.time()
    try:
        p = subprocess.Popen([py, "-u", beside / name, *args], stdin=subprocess.PIPE, stdout=subprocess.PIPE, cwd=data)
        first = json.loads(p.stdout.readline() or b"{}")
        print(name, "is ready after", f"{time.time() - t:.1f} s:", json.dumps({k: v for k, v in first.items() if k != "voices"}), flush=True)
        t = time.time()
        p.stdin.write((json.dumps({"id": "1", "text": SAYS, "speed": 1.0, "out": str(home / "one.raw"), **how}) + "\n").encode())
        p.stdin.flush()
        print("  ", p.stdout.readline().decode()[:300].strip())
        judge(name, (home / "one.raw").read_bytes(), time.time() - t)
        (home / "one.raw").unlink()
        p.stdin.close()
        p.wait(20)
    except Exception as e:
        print("NOT", name, repr(e), flush=True)
        bad.append(name)
print("FAILED: " + ", ".join(bad) if bad else "his voice works here")
sys.exit(bool(bad))
