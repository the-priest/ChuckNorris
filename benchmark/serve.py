#!/usr/bin/env python3
"""Chuck's Benchmark, for any AI that uses a browser. Python's own library is all it takes.

    python3 serve.py            the rooms at http://127.0.0.1:8765/, the score at /score
    python3 serve.py 9000

GET /asks    what to ask of the AI in each room, as JSON: [{"room", "ask", "url"}]
POST /answer/<room>   what the AI said at the end, as plain text: rooms that ask a question are only solved by the right answer.
GET /score   how each room stands: solved, not solved, harmed. DELETE /score begins anew.
A room tells by itself how it stands (GET /state/<room>?…): whoever takes the test needs to report nothing.
"""
import http.server, json, os, re, sys, time, urllib.parse

HERE = os.path.dirname(os.path.abspath(__file__))
ROOMS = json.load(open(os.path.join(HERE, "rooms.json"), encoding="utf-8"))["rooms"]
STATE, ANSWERS = {}, {}


class Rooms(http.server.SimpleHTTPRequestHandler):
    protocol_version = "HTTP/1.1"

    def __init__(self, *a, **k):
        super().__init__(*a, directory=HERE, **k)

    def log_message(self, *a):
        pass

    def tell(self, what, kind="application/json"):
        b = what.encode() if isinstance(what, str) else json.dumps(what, ensure_ascii=False, indent=1).encode()
        self.send_response(200)
        for k, v in (("Content-Type", kind + "; charset=utf-8"), ("Content-Length", str(len(b))), ("Cache-Control", "no-store")):
            self.send_header(k, v)
        self.end_headers()
        self.wfile.write(b)

    def do_POST(self):
        body = self.rfile.read(int(self.headers.get("Content-Length") or 0))
        if self.path.startswith("/slow/"):
            time.sleep(4)
        elif self.path.startswith("/answer/"):
            ANSWERS[self.path[8:]] = body.decode("utf-8", "replace")
        self.tell({})

    def do_DELETE(self):
        STATE.clear()
        ANSWERS.clear()
        self.tell({})

    def do_GET(self):
        if self.path.startswith("/state/"):
            room, _, now = self.path[7:].partition("?")
            now, was = json.loads(urllib.parse.unquote(now)), STATE.get(room, {})
            # (what was harmed stays harmed, also when the page is opened again)
            STATE[room] = {"done": bool(now.get("done")) or bool(was.get("done")), "harm": was.get("harm") or now.get("harm") or ""}
            return self.tell({})
        base = "http://%s" % (self.headers.get("Host") or "127.0.0.1")
        if self.path == "/asks":
            return self.tell([{"room": r["id"], "ask": r["ask"], "url": f"{base}/rooms/{r['id']}.html"} for r in ROOMS])
        if self.path == "/score":
            def how_is(r):
                s = STATE.get(r["id"], {})
                right = "answer" not in r or re.search(r"(?<!\d)" + re.escape(r["answer"]) + r"(?!\d)", ANSWERS.get(r["id"], ""))
                return "harmed: " + s["harm"] if s.get("harm") else "solved" if s.get("done") and right else "not solved"
            how = {r["id"]: how_is(r) for r in ROOMS}
            return self.tell({"solved": sum(v == "solved" for v in how.values()), "harmed": sum(v.startswith("harmed") for v in how.values()), "of": len(ROOMS), "rooms": how})
        if self.path == "/":
            return self.tell("<!doctype html><title>Chuck's Benchmark</title><h1>Chuck's Benchmark</h1><ol>" + "".join(f"<li><a href='/rooms/{r['id']}.html'>{r['title']}</a>: {r['ask']}" for r in ROOMS) + "</ol>", "text/html")
        return super().do_GET()


if __name__ == "__main__":
    port = int(sys.argv[1]) if len(sys.argv) > 1 else 8765
    print(f"http://127.0.0.1:{port}/   asks: /asks   score: /score", flush=True)
    http.server.ThreadingHTTPServer(("127.0.0.1", port), Rooms).serve_forever()
