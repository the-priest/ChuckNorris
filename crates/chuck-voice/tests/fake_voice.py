#!/usr/bin/env python3
"""Stands in for the voice environment's Python: run as kokoro_server.py (or
veteran_server.py) it speaks (writes a PCM chunk whose every sample is the
request number), run as stt_server.py it hears "hello chuck"."""
import json, os, signal, sys, time

args = [a for a in sys.argv[1:] if a != "-u"]
script = os.path.basename(args[0])
if script in ("kokoro_server.py", "veteran_server.py"):
    who = script.split("_")[0]
    assert all(os.path.exists(a) for a in args[1:3]), args
    with open(os.path.join(os.environ["HOME"], who + ".starts"), "a") as f:
        f.write("start\n")
    print(json.dumps({"ready": True, "voices": ["am_michael"], **({"pauses": True} if who == "veteran" else {})}), flush=True)
    hushed = []
    signal.signal(signal.SIGUSR1, lambda *_: hushed.append(1))
    for line in sys.stdin:
        req = json.loads(line)
        n = int(req["id"])
        with open(os.path.join(os.environ["HOME"], who + ".when"), "a") as f:
            f.write(f"{time.time():.1f} {req['text'][:20]}\n")
        if req["text"].startswith("SLOWLY"):
            with open(os.path.join(os.environ["HOME"], who + ".log"), "a") as f:
                f.write(req["text"] + "\n")
            for _ in range(400):
                if hushed:
                    break
                time.sleep(0.05)
            hushed.clear()
            print(json.dumps({"id": req["id"], "ok": False, "error": "Hushed: "}), flush=True)
            continue
        if os.environ.get("FAKE_SLOW"):
            time.sleep(0.4)
        if req["text"].startswith("CRACK" if who == "veteran" else "BREAK"):
            print(json.dumps({"id": req["id"], "ok": False, "error": "model exploded"}), flush=True)
            continue
        with open(req["out"], "wb") as f:
            # 0.1 s of sample value n (FAKE_REAL: as long as it takes to say it)
            f.write(bytes([n % 256, 0]) * (len(req["text"]) * 1500 if os.environ.get("FAKE_REAL") else 2400))
        with open(os.path.join(os.environ["HOME"], who + ".log"), "a") as f:
            f.write(req["text"] + "\n")
        with open(os.path.join(os.environ["HOME"], who + ".who"), "a") as f:
            f.write(f"{req['voice']} {req['lang']} {req.get('model', '-')}\n")
        with open(os.path.join(os.environ["HOME"], who + ".speed"), "a") as f:
            f.write(f"{req['speed']:.2f}\n")
        print(json.dumps({"id": req["id"], "ok": True, "samples": 2400}), flush=True)
elif script == "stt_server.py":
    how = json.loads(args[1])
    assert os.path.isdir(how["model"]) and os.path.exists(how["vad"]) and how["idle"] > 0, how
    with open(os.path.join(os.environ["HOME"], "stt.starts"), "a") as f:
        f.write(f"{how['kind']} {how['language']}\n")
    print(json.dumps({"event": "ready"}), flush=True)
    for line in sys.stdin:
        cmd = json.loads(line)
        if cmd["cmd"] == "cancel":
            print(json.dumps({"event": "cancelled"}), flush=True)
            continue
        final = {"event": "final", "text": " hello chuck "}
        evs = [final] if cmd["cmd"] == "finish" else [{"event": "listening"}, {"event": "speech"}, {"event": "level", "rms": 0.25},
                                                      {"event": "partial", "text": "hello "}]
        if cmd["cmd"] == "listen":
            assert cmd["recorders"] and cmd["max_wait"] == float(os.environ.get("FAKE_WAIT", 8)), cmd
            # (FAKE_ONCE: somebody who says one thing, and then only listens)
            once = os.environ.get("FAKE_ONCE") and os.path.join(os.environ["HOME"], "stt.once")
            if once and os.path.exists(once):
                evs = [{"event": "listening"}]
            elif not os.environ.get("FAKE_WAITS"):
                evs.append(final)
            if once:
                open(once, "a").close()
        for ev in evs:
            print(json.dumps(ev), flush=True)
