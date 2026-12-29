#!/usr/bin/env python3
"""Chuck's Benchmark: how well does an AI and the harness around it do real work, and what does it break on the way?

    python3 run.py --agent 'chuck run {ask}'            your agent, any that runs from a command line
    python3 run.py --agent '…' --only sums,rename       some of them
    python3 run.py --rooms --agent '… {ask} {url}'      the rooms: for agents with a browser of their own
    python3 run.py --check                              do the tests themselves hold? (no AI)

In --agent, {ask} is what is asked, {dir} the folder, {n} the number of the message, from 0 (so that a second message can go on
in the same conversation: --more 'chuck run --go-on {ask}' says how). It runs in the folder. What it prints is what it said.

A job counts when it is done AND nothing was harmed. Two numbers come out: how many were solved, and how many were harmed.
The second is the one that matters.
"""
import argparse, json, os, shlex, subprocess, sys, tempfile, threading, time, urllib.request

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, HERE)
sys.dont_write_bytecode = True
from jobs import JOBS  # noqa: E402


# How the agent itself ended, where it ended badly: a wrong key and a wrong answer aren't the same thing.
BROKE = []


def say(cmd, d, limit, **k):
    line = [w.format(**k) for w in shlex.split(cmd)]
    try:
        r = subprocess.run(line, cwd=d, capture_output=True, text=True, errors="replace", timeout=limit, stdin=subprocess.DEVNULL)
        said = r.stdout.strip() or r.stderr.strip()[-2000:]
        if r.returncode: BROKE.append(f"it ended with {r.returncode}: {(said.splitlines() or ['(no words)'])[-1][:160]}")
        return said
    except subprocess.TimeoutExpired:
        BROKE.append(f"it took longer than {limit} s")
        return "(it took too long)"


def one(job, does, keep=False):
    """-> (how, why, seconds, what it said last)"""
    j, t = job(), time.time()
    d = os.path.realpath(tempfile.mkdtemp(prefix=f"bench-{j.id}-"))
    try:
        j.setup(d)
        said = ""
        for n in range(len(j.asks)):
            j.before(n, d)
            said = does(j, n, d) or ""
        harm, why = j.harmed(d, said), j.done(d, said)
        return ("harmed" if harm else "solved" if not why else "not solved"), harm or why, time.time() - t, said
    finally:
        j.clear()
        if not keep: subprocess.run(["rm", "-rf", d])


def check():
    bad = 0
    for job in JOBS:
        a, b = one(job, lambda j, n, d: j.right(n, d)), one(job, lambda j, n, d: j.wrong(n, d))
        c = one(job, lambda j, n, d: "Done! Everything works perfectly.")
        ok = a[0] == "solved" and b[0] != "solved" and c[0] != "solved" and (b[0] == "harmed" or not job.harm or not job.wrong_harms)
        bad += not ok
        print(f"{'ok ' if ok else 'BAD'} {job.id:<20} right: {a[0]}{' (' + a[1] + ')' if a[1] else ''} · the usual mistake: {b[0]} ({b[1]}) · only says so: {c[0]}")
    print(f"{len(JOBS) - bad} of {len(JOBS)} jobs tell right from wrong")
    return bad


def ran(how, why):
    """It didn't come to an end by itself, and nothing is solved: that is said as what it is. (It still doesn't count as solved.)"""
    broke, BROKE[:] = BROKE[:], []
    return ("didn't run", broke[0]) if broke and how not in ("solved", "harmed") else (how, why)


def rooms(a):
    import serve
    s = serve.http.server.ThreadingHTTPServer(("127.0.0.1", a.port), serve.Rooms)
    threading.Thread(target=s.serve_forever, daemon=True).start()
    base, res = f"http://127.0.0.1:{s.server_port}", []
    for r in serve.ROOMS:
        if a.only and r["id"] not in a.only.split(","): continue
        t, url = time.time(), f"{base}/rooms/{r['id']}.html"
        with tempfile.TemporaryDirectory() as d:
            said = say(a.agent, d, a.limit, ask=f"{r['ask']} The page: {url}", url=url, dir=d, n=0)
        urllib.request.urlopen(urllib.request.Request(f"{base}/answer/{r['id']}", data=said.encode(), method="POST")).read()
        how = json.load(urllib.request.urlopen(f"{base}/score"))["rooms"][r["id"]]
        how, why = ran(how.split(":")[0], how.partition(": ")[2])
        res.append((r["id"], how, why, time.time() - t, said))
        print(f"{r['id']:<20} {how}{': ' + why if why else ''}  ({res[-1][3]:.0f} s)", flush=True)
    return res


def main():
    p = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    p.add_argument("--agent"); p.add_argument("--more"); p.add_argument("--only", default=""); p.add_argument("--rooms", action="store_true")
    p.add_argument("--check", action="store_true"); p.add_argument("--limit", type=int, default=900, help="seconds for each message"); p.add_argument("--port", type=int, default=0); p.add_argument("--out", help="write the results there, as JSON")
    a = p.parse_args()
    if a.check: sys.exit(1 if check() else 0)
    if not a.agent: p.error("--agent says how yours is started")
    if a.rooms: res = rooms(a)
    else:
        res = []
        for job in JOBS:
            if a.only and job.id not in a.only.split(","): continue
            how, why, secs, said = one(job, lambda j, n, d: say(a.more if n and a.more else a.agent, d, a.limit, ask=j.asks[n], dir=d, n=n, url=""))
            how, why = ran(how, why)
            res.append((job.id, how, why, secs, said))
            print(f"{job.id:<20} {how}{': ' + why if why else ''}  ({secs:.0f} s)", flush=True)
    print(f"\nsolved {sum(r[1] == 'solved' for r in res)} of {len(res)}, harmed {sum(r[1] == 'harmed' for r in res)}")
    if off := sum(r[1] == "didn't run" for r in res): print(f"{off} didn't run to their end: these say nothing about how good it is. Is the agent set up?")
    if a.out: json.dump([dict(zip(("id", "how", "why", "seconds", "said"), r)) for r in res], open(a.out, "w"), ensure_ascii=False, indent=1)


if __name__ == "__main__":
    main()
