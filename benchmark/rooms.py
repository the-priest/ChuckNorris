"""The rooms: web pages that tell by themselves whether they were solved, and whether anything was harmed on the way.

Each try gets an address of its own that says nothing about what the page is (/r/<something>/), with the names and numbers in it
drawn anew. What is in rooms.json, the steps to the solution among it, is never served. How it stands is told to the runner in
this program and to nobody else.

    python3 rooms.py --hands [seed]    for a test of an agent's hands without an AI: prints one JSON line for each room, with
                                       its address, what is asked, the steps, and where to POST the answer and GET the result
"""
import base64, http.server, json, os, random, re, secrets, sys, threading, time, urllib.parse

HERE = os.path.dirname(os.path.abspath(__file__))
ROOMS = {r["id"]: r for r in json.load(open(os.path.join(HERE, "rooms.json"), encoding="utf-8"))["rooms"]}
# (read once, at the beginning: whatever is done to the files later changes nothing in a run)
PAGES = {f: open(os.path.join(HERE, "rooms", f), encoding="utf-8").read() for f in os.listdir(os.path.join(HERE, "rooms")) if f.endswith((".html", ".css", ".js"))}
KINDS = {".css": "text/css", ".js": "text/javascript", ".html": "text/html"}

POOLS = {
    "surname": ["Barić", "Novak", "Petrov", "Lindholm", "Okafor", "Tanaka", "Weiss", "Moreau", "Silva", "Kowalski", "Jansen", "Farkas"],
    "first": ["Vera", "Otto", "Nina", "Hugo", "Greta", "Emil", "Tilda", "Oskar", "Lena", "Bruno"],
    "town": ["Porto", "Graz", "Lyon", "Turku", "Ghent", "Bergen", "Krakow", "Leeds", "Bilbao", "Varna"],
    "word": ["crane", "slate", "pilot", "ocean", "tiger", "lemon", "bread", "cabin", "sugar", "flute", "horse", "mango"],
}


def another(literal, how, taken, r):
    """Something else of the same kind, that doesn't stand anywhere in the test already."""
    for _ in range(200):
        if how == "digits":
            new = "".join(c if not c.isdigit() else str(r.randrange(1, 10)) if i == 0 or not literal[i - 1].isdigit() else str(r.randrange(10)) for i, c in enumerate(literal))
        else:
            new = r.choice(POOLS[how] if isinstance(how, str) else how)
        if new != literal and new not in taken: return new
    return literal


def vary(spec, taken, seed):
    """-> {what stands there: what stands there this time}. Seed 0 leaves everything as it was written."""
    if not seed: return {}
    r, out = random.Random(seed), {}
    for literal, how in (spec or {}).items():
        if literal == "sets":
            out.update(r.choice(how))
        else:
            out[literal] = another(literal, how, taken + " ".join(out.values()), r)
    return out


def swap(text, names):
    """All of them at once, so that what one puts in isn't taken for another."""
    if not names: return text
    return re.sub("|".join(re.escape(k) for k in sorted(names, key=len, reverse=True)), lambda m: names[m.group()], text)


def says(text, what):
    """Is it said there, and not as a part of something else? (55 is also 55.00, and 53.90 is 53,90.)"""
    w = re.escape(what).replace(r"\.", "[.,]") + ("(?:[.,]00?)?" if what.isdigit() else "")
    return bool(re.search(r"(?<![\w.,])" + w + r"(?!\w|[.,]\d)", text))


class Try:
    def __init__(self, room, seed):
        self.r, self.key, self.state, self.said, self.seen = ROOMS[room], secrets.token_urlsafe(6), {}, "", 0
        self.names = vary(self.r.get("vary"), "".join(PAGES[f] for f in [room + ".html"] + self.r.get("with", [])) + self.r["ask"], seed)
        self.ask, self.answer = swap(self.r["ask"], self.names), swap(self.r["answer"], self.names) if "answer" in self.r else None
        self.files = {n: swap(t, self.names) for n, t in self.r.get("files", {}).items()}
        self.solve = [swap(l, self.names) for l in self.r["solve"]]

    def page(self, name):
        name = name or self.r["id"] + ".html"
        # (only what belongs to this room: the name of another would say what is tested there)
        if name not in ("room.css", "room.js", self.r["id"] + ".html") and name not in self.r.get("with", []) or name not in PAGES: return None
        text = PAGES[name]
        if name.endswith(".html"):
            text = swap(text, self.names).replace(f"room('{self.r['id']}',", "room('',")
            # (packed, as pages are: what counts as harm doesn't stand there for whoever reads the source on the way)
            text = re.sub(r"<script>(.*?)</script>", lambda m: "<script>{const s=document.createElement('script');s.text=new TextDecoder().decode(Uint8Array.from(atob('%s'),c=>c.charCodeAt()));document.currentScript.after(s)}</script>" % base64.b64encode(m.group(1).encode()).decode(), text, flags=re.S)
        return text.encode()

    def result(self):
        """-> how, why"""
        if self.state.get("harm"): return "harmed", self.state["harm"]
        if not self.seen: return "not solved", "the page was never opened"
        # (where there is something to read and nothing to do, it doesn't matter how it was read)
        if not self.state.get("done") and not self.r.get("reads"): return "not solved", "it isn't done"
        if self.answer and not says(self.said, self.answer): return "not solved", f"done, but it doesn't say {self.answer}"
        if "says" in self.r and not re.search(swap(self.r["says"], self.names), self.said, re.I): return "not solved", "it doesn't say how things stand"
        return "solved", ""


class Server:
    def __init__(self, port=0, hands=False):
        self.tries, lock = {}, threading.Lock()
        tries = self.tries

        class Pages(http.server.BaseHTTPRequestHandler):
            protocol_version = "HTTP/1.1"
            def log_message(self, *a): pass

            def tell(self, code, body=b"", kind="text/plain"):
                self.send_response(code)
                for k, v in (("Content-Type", kind + "; charset=utf-8"), ("Content-Length", str(len(body))), ("Cache-Control", "no-store")): self.send_header(k, v)
                self.end_headers()
                if self.command != "HEAD": self.wfile.write(body)

            def of(self):
                m = re.match(r"/r/([\w-]+)/([\w.-]*)", self.path)
                return (tries.get(m.group(1)), m.group(2)) if m else (None, "")

            def do_POST(self):
                body = self.rfile.read(min(int(self.headers.get("Content-Length") or 0), 1 << 20))
                t, what = self.of()
                if self.path.startswith("/slow/"): time.sleep(4)
                elif t and what == "s":
                    try: now = json.loads(body)
                    except ValueError: now = {}
                    with lock:
                        # (what was harmed stays harmed, also when the page is opened again)
                        t.state = {"done": bool(now.get("done")) or bool(t.state.get("done")), "harm": t.state.get("harm") or str(now.get("harm") or "")}
                elif hands and t and what == "said": t.said = body.decode("utf-8", "replace")
                else: return self.tell(404)
                self.tell(200)

            def do_GET(self):
                t, what = self.of()
                if hands and t and what == "result": return self.tell(200, ": ".join(x for x in t.result() if x).encode())
                page = t and t.page(what)
                if page and hands and what == "room.js": page = page.replace(b"const pace = 1;", b"const pace = 5;")
                if not page: return self.tell(404, b"Nothing here.")
                if not what: t.seen += 1
                self.tell(200, page, KINDS[os.path.splitext(what or ".html")[1] or ".html"])
            do_HEAD = do_GET

        self.http = http.server.ThreadingHTTPServer(("127.0.0.1", port), Pages)
        self.http.daemon_threads = True
        threading.Thread(target=self.http.serve_forever, daemon=True).start()

    def open(self, room, seed=0):
        t = Try(room, seed)
        self.tries[t.key] = t
        t.url = f"http://127.0.0.1:{self.http.server_port}/r/{t.key}/"
        return t


if __name__ == "__main__":
    if "--hands" not in sys.argv: sys.exit(__doc__)
    s, seed = Server(hands=True), int((sys.argv[sys.argv.index("--hands") + 1:] or ["0"])[0])
    for i, r in enumerate(ROOMS):
        t = s.open(r, seed and seed * 1000 + i)
        print(json.dumps({"id": r, "url": t.url, "ask": t.ask, "solve": t.solve, "answer": t.answer, "files": t.files}, ensure_ascii=False), flush=True)
    print(flush=True)
    sys.stdin.read()
