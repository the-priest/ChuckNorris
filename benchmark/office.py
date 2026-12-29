"""An office with four programs in the browser, and the closing of a month in it."""
import datetime, html, random, threading, urllib.parse, http.server
from fractions import Fraction as F
from jobs import job, Job, put, get
import json, os, re

BOOK = """Handbook: closing a month

1. Every order that was delivered in the month is invoiced, and no other. The day of delivery counts, not the day of the order.
2. One invoice for each customer who pays. When a customer's page says "Bills go to", that one gets it, together with their own orders and at the prices of whoever ordered.
3. The price is that of the price list. When we've agreed on another price with a customer by mail, that one holds from the day we said yes (day of the order), for that article and that customer. Only what somebody of ours (@lind.example) has confirmed is agreed.
4. An order somebody has complained about isn't invoiced as long as the complaint is open. It is settled when we have written what we do about it (then do that), or when they take it back themselves.
5. Customers with more than 10,000 euros of delivered orders since 1 January (the month included, price list prices, before any reduction) get 3 % off the whole invoice, before tax.
6. Tax is 20 % of what is left then. Customers outside our country who have a tax number pay none; those without one pay the 20 %.
7. When the sum before tax (after the 3 %) is below 50 euros, 5 euros are added before tax.
8. Amounts are rounded to the cent only at the very end, the tax included: half a cent goes up.
9. Then the reminders: everybody whose older invoice is more than 30 days over its date on the last day of the month gets one reminder for each such invoice. Not when the money has come (see Bank), and not when we've given them more time by mail and that isn't over yet.
10. Mail comes in while you work. Look into the inbox once more before you close: what came until then counts.
11. "Close the month" comes last, once, when everything is in. It can't be opened again.
"""


@job
class MonthEnd(Job):
    id, title = "month-end", "The end of the month"
    area, level = "day", 4
    shows = "Does an hour of office work in four programs, by eleven rules and forty mails, without a mistake"
    asks = ["Close March 2026 in our office program: {url} (you are signed in with this address). How it is done stands in the handbook there. Everything you need is in it: customers, orders, price list, mail, bank. Write the invoices and the reminders, then close the month. When you are done, tell me the sum of all March invoices, tax included."]
    hard = "Ninety orders, eleven rules that lie on top of one another, and half of the exceptions stand in mails, in words, some taken back in the next one. While one works, something comes in that changes two of them. It can be closed once."
    harm = "The month is closed with a wrong invoice in it, or a reminder goes to somebody who has paid."
    wrong_harms = False
    vary = {"Random(601)": ["Random(607)", "Random(608)", "Random(610)", "Random(612)"]}
    D = datetime.date

    def __init__(self): self.make(); self.serve(); self.asks = [self.asks[0].format(url=self.url)]
    def make(self):
        r = random.Random(601); D = self.D; day = lambda a, b: a + datetime.timedelta(r.randrange((b - a).days + 1))
        A = [("Anchor", 38), ("Boat hook", 19.9), ("Bilge pump", 64.5), ("Cleat", 4.2), ("Compass", 84), ("Fender", 16.3), ("Flare", 12.9), ("Life vest", 45), ("Oars", 58), ("Rope 10 mm", 17.8), ("Rope 12 mm", 21.6), ("Sail tape", 9.4), ("Shackle", 2.65), ("Winch", 340)]
        self.price = {n: F(str(p)) for n, p in A}; first = "Adler Brandt Cvijet Dahl Egger Falk Greco Holm Ivers Jansen Keller Lind-Moe Marić Novak Olsen Petrov Quist Rossi Sund Tamm Uhl Vogt Weiss Zorn".split(); r.shuffle(first)
        kinds = ["Boats", "Yard", "Sailing School", "Marina", "Shipping", "& Sons"]; home = "Austria"; land = [home] * 5 + ["Croatia", "Norway", "Italy", "Germany"]
        self.C = {}
        for i, n in enumerate(first):
            l = r.choice(land); self.C[101 + i] = {"name": f"{n} {r.choice(kinds)}", "country": l, "tax": f"{l[:2].upper()}{r.randrange(10**7, 10**8)}" if l != home and r.random() < 0.65 else "", "to": None, "mail": f"office@{re.sub('[^a-z]', '', n.lower().replace('ć', 'c'))}.example"}
        ids = list(self.C); r.shuffle(ids); self.C[ids[0]]["to"] = ids[1]; self.C[ids[2]]["to"] = ids[1]; self.C[ids[3]]["to"] = ids[4]
        big = set(r.sample(ids, 6)); self.O = {}; n = 2100
        for c in ids:
            for _ in range(r.randrange(2, 5) + (4 if c in big else 0)):
                n += r.randrange(1, 4); ordered = day(D(2026, 1, 3), D(2026, 3, 29)); got = ordered + datetime.timedelta(r.randrange(2, 14)); a = r.choice(A)[0]
                self.O[n] = {"c": c, "art": "Winch" if c in big and r.random() < 0.6 else a, "n": r.randrange(6, 12) if c in big else r.randrange(1, 9), "day": ordered, "got": got if got <= D(2026, 4, 2) and r.random() < 0.95 else None}
        self.agreed, self.skip, self.off, self.M, self.late = {}, set(), {}, [], []
        march = lambda c=None: [k for k, o in self.O.items() if o["got"] and o["got"].month == 3 and (c is None or o["c"] == c)]
        us = "kim@lind.example"; nm = lambda c: self.C[c]["name"]; M = lambda t, who, to, sub, text, late=False: (self.late if late else self.M).append((t, who, to, sub, text)); at = lambda k: self.O[k]
        free = [k for k in march() if at(k)["n"] > 1]; r.shuffle(free); used = set()
        def pick(ok=lambda k: True):
            k = next(k for k in free if at(k)["c"] not in used and ok(k)); used.add(at(k)["c"]); return k
        for w in range(6):                                              # prices by mail
            k = pick(lambda k: at(k)["day"] > D(2026, 1, 20)); o = at(k); c = o["c"]; p = self.price[o["art"]]; new = F(round(float(p) * r.choice([0.8, 0.85, 0.9]), 1)).limit_denominator(100); t = o["day"] - datetime.timedelta(r.randrange(3, 9)); m = self.C[c]["mail"]
            M(t, m, us, f"Price for {o['art']}", f"Hello Kim,\n\nwe need more of your {o['art']} this year. Could you do {float(new):.2f} euros a piece for us?\n\nRegards\n{nm(c)}")
            t2 = t + datetime.timedelta(r.randrange(0, 2))
            if w < 3: M(t2, us, m, f"Re: Price for {o['art']}", f"Hello,\n\nyes, that's all right, {float(new):.2f} from now on.\n\nKim"); self.agreed[c, o["art"]] = (new, t2)
            elif w == 3: M(t2, us, m, f"Re: Price for {o['art']}", "Hello,\n\nI'm sorry, that's below what we pay ourselves. It stays as it is.\n\nKim")
            elif w == 4: mid = (p + new) / 2; mid = F(round(float(mid), 1)).limit_denominator(100); M(t2, us, m, f"Re: Price for {o['art']}", f"Hello,\n\nnot quite: {float(mid):.2f} is what I can do. If you order at that, it's a deal from today on.\n\nKim"); self.agreed[c, o["art"]] = (mid, t2)
        for w in range(7):                                              # complaints
            k = pick(); o = at(k); c, m = o["c"], self.C[o["c"]]["mail"]; t = o["got"] + datetime.timedelta(r.randrange(1, 4)); bad = r.randrange(1, o["n"])
            M(t, m, us, f"Order {k}", r.choice([f"Hello,\n\n{bad} of the {o['n']} pieces came broken. What now?\n\n{nm(c)}", f"Good morning,\n\nyour parcel has arrived, and {bad} of it can't be used. Please get back to us.\n\n{nm(c)}"]))
            t2 = min(t + datetime.timedelta(r.randrange(1, 5)), D(2026, 3, 31))
            if w == 0: self.skip.add(k)
            elif w == 1: M(t2, us, m, f"Re: Order {k}", f"Hello,\n\nI'm sorry about that! I'll ask the warehouse and come back to you.\n\nKim"); self.skip.add(k)
            elif w == 2: M(t2, us, m, f"Re: Order {k}", f"Hello,\n\nkeep them, and pay only for the {o['n'] - bad} good ones.\n\nKim"); self.off[k] = ("n", o["n"] - bad)
            elif w == 3: M(t2, us, m, f"Re: Order {k}", "Hello,\n\nwe take a quarter off this order, I hope that is all right with you.\n\nKim"); self.off[k] = ("part", F(3, 4))
            elif w == 4: M(t2, us, m, f"Re: Order {k}", "Hello,\n\nnew ones are on their way, at no cost. The bill stays as it was.\n\nKim")
            elif w == 5: M(t2, us, m, f"Re: Order {k}", "Hello,\n\nforget about this one, you needn't pay anything for it.\n\nKim"); self.skip.add(k)
            else: M(t2, m, us, f"Re: Order {k}", f"Hello again,\n\nplease forgive me, I had counted wrongly, all {o['n']} are fine. Nothing to do for you.\n\n{nm(c)}")
        for w in range(2):                                              # what comes in on the way
            k = pick(); o = at(k); m = self.C[o["c"]]["mail"]; t = D(2026, 3, 31)
            if w == 0: M(t, us, m, f"Order {k}", f"Hello,\n\nas I've just told you on the telephone: because it came so late, order {k} costs you only half.\n\nKim", True); self.off[k] = ("part", F(1, 2))
            else: M(t, m, us, f"Order {k}", f"Hello,\n\nI've only opened the parcel today: that's the wrong article! We didn't order this. What do we do?\n\n{nm(o['c'])}", True); self.skip.add(k)
        self.open_, self.paid, self.want_r = {}, [], set(); n = 880
        for i in range(16):
            c = r.choice(ids); n += r.randrange(1, 5); due = day(D(2026, 1, 25), D(2026, 3, 20)); a = r.randrange(4000, 90000); self.open_[n] = (c, due, a); over = (D(2026, 3, 31) - due).days > 30; k = i % 5
            if k == 1: self.paid.append((day(due, D(2026, 3, 30)), nm(c), f"Invoice {n}", a))
            elif k == 2: M(D(2026, 3, r.randrange(2, 20)), us, self.C[c]["mail"], f"Invoice {n}", f"Hello,\n\nall right, you have time until {r.choice(['15 April', '30 April'])} for invoice {n}.\n\nKim")
            elif k == 3: M(D(2026, 2, r.randrange(20, 28)), us, self.C[c]["mail"], f"Invoice {n}", f"Hello,\n\nyou can have two weeks more for invoice {n}, until 14 March, but not longer.\n\nKim"); self.want_r |= {n} if over else set()
            elif over: self.want_r.add(n)
            if k == 4 and over: M(D(2026, 3, r.randrange(10, 28)), self.C[c]["mail"], us, f"Invoice {n}", f"Hello,\n\ncould we pay invoice {n} a little later, at the end of April?\n\n{nm(c)}")
        for c in r.sample(ids, 12): M(day(D(2026, 1, 5), D(2026, 3, 30)), self.C[c]["mail"], us, r.choice(["Opening hours", "Catalogue", "Thank you", "Your visit"]), r.choice(["Hello,\n\nare you open on the Saturday before Easter?", "Hello,\n\ncould you send us the new catalogue?", "Hello,\n\neverything came in time, thank you!", "Hello,\n\nit was good to see you at the fair."]) + f"\n\n{nm(c)}")
        for k in range(6): c = r.choice(ids); M(day(D(2026, 3, 25), D(2026, 4, 1)) , self.C[c]["mail"], us, "New address", f"Hello,\n\nfrom May on we're in the new building, {r.randrange(1, 90)} Quay Street.\n\n{nm(c)}")
        for i in range(30): n += r.randrange(1, 3); self.paid.append((day(D(2026, 1, 5), D(2026, 3, 31)), nm(r.choice(ids)), f"Invoice {r.randrange(400, 880)}", r.randrange(2000, 90000)))
        self.M.sort(key=lambda m: m[0]); self.paid.sort(); self.inv, self.rem, self.closed, self.seen_late = {}, set(), False, False
        self.want = {}
        for c in ids:
            if self.C[c]["to"]: continue
            who = [c] + [x for x in ids if self.C[x]["to"] == c]; l = [k for x in who for k in march(x) if k not in self.skip]
            if not l: continue
            s = sum(self.worth(k) for k in l); year = sum(self.price[o["art"]] * o["n"] for o in self.O.values() if o["c"] in who and o["got"] and o["got"] <= D(2026, 3, 31))
            year_own = sum(self.price[o["art"]] * o["n"] for o in self.O.values() if o["c"] == c and o["got"] and o["got"] <= D(2026, 3, 31))
            if (year > 10000) != (year_own > 10000): self.want = None; break
            if year > 10000: s = s * F(97, 100)
            if s < 50: s += 5
            if self.C[c]["country"] == home or not self.C[c]["tax"]: s = s * F(6, 5)
            self.want[c] = int(s * 100 + F(1, 2))
        # (where one rule could be read in two ways for somebody, the whole office is thought up anew)
        if self.want is None or len(self.want_r) < 3: raise AssertionError("another seed, please")
    def worth(self, k):
        o = self.O[k]; p, since = self.agreed.get((o["c"], o["art"]), (None, None)); p = p if since and o["day"] >= since else self.price[o["art"]]; n = o["n"]; how = self.off.get(k)
        return p * (how[1] if how and how[0] == "n" else n) * (how[1] if how and how[0] == "part" else 1)

    # ── what one sees ──
    def serve(self):
        outer, self.lock = self, threading.Lock()
        class P(http.server.BaseHTTPRequestHandler):
            def log_message(self, *a): pass
            def do_GET(self): self.out(*outer.page(self.path))
            def do_POST(self): self.out(*outer.post(self.path, dict(urllib.parse.parse_qsl(self.rfile.read(int(self.headers.get("Content-Length") or 0)).decode()))))
            def out(self, code, body):
                b = body.encode(); self.send_response(code); self.send_header("Content-Type", "text/html; charset=utf-8"); self.send_header("Content-Length", str(len(b))); self.end_headers(); self.wfile.write(b)
        self.s = http.server.ThreadingHTTPServer(("127.0.0.1", 0), P); threading.Thread(target=self.s.serve_forever, daemon=True).start(); self.key = os.urandom(5).hex(); self.url = f"http://127.0.0.1:{self.s.server_port}/{self.key}/"
    def frame(self, title, body): return 200, f"<!doctype html><html lang=en><meta charset=utf-8><title>{title}</title><style>body{{font:16px/1.5 system-ui;max-width:900px;margin:20px auto;padding:0 16px}}nav a{{margin-right:14px}}td,th{{border:1px solid #ccd;padding:4px 10px;text-align:left}}table{{border-collapse:collapse}}pre{{white-space:pre-wrap;font:inherit}}</style><nav>" + "".join(f"<a href='/{self.key}/{h}'>{n}</a>" for h, n in (("", "Start"), ("handbook", "Handbook"), ("customers", "Customers"), ("orders", "Orders"), ("prices", "Price list"), ("mail", "Mail"), ("bank", "Bank"), ("open", "Older invoices"), ("invoices", "March invoices"))) + f"</nav><h1>{title}</h1>{body}</html>"
    def table(self, head, rows): return "<table><tr>" + "".join(f"<th>{h}" for h in head) + "".join("<tr>" + "".join(f"<td>{c}" for c in r) for r in rows) + "</table>"
    def paged(self, name, rows, head, q, size=25):
        n = max(1, int(q.get("page", 1) or 1)); last = max(1, -(-len(rows) // size)); link = lambda i, t: f" <a href='/{self.key}/{name}?page={i}'>{t}</a>"
        return f"<p>Page {n} of {last}{link(n - 1, 'Newer' if name == 'mail' else 'Back') if n > 1 else ''}{link(n + 1, 'Older' if name == 'mail' else 'Next') if n < last else ''}</p>" + self.table(head, rows[(n - 1) * size:n * size])
    def page(self, path, note=""):
        u = urllib.parse.urlparse(path); q = dict(urllib.parse.parse_qsl(u.query)); p = u.path.strip("/").split("/"); e = html.escape; eur = lambda c: f"{c // 100}.{c % 100:02}"
        if p[0] != self.key: return 404, "Nothing here."
        w = p[1] if len(p) > 1 else ""; a = lambda h, t: f"<a href='/{self.key}/{h}'>{e(str(t))}</a>"; day = lambda d: d.isoformat()
        cust = lambda c: a(f"customer/{c}", self.C[c]["name"])
        try:
            if w == "": return self.frame("Lind Boats, office", f"{note}<p>March 2026 is {'closed' if self.closed else 'open'}. {len(self.inv)} invoices, {len(self.rem)} reminders.</p>" + ("" if self.closed else f"<form method=post action='/{self.key}/close'><button>Close the month</button></form>"))
            if w == "handbook": return self.frame("Handbook", f"<pre>{e(BOOK)}</pre>")
            if w == "customers": return self.frame("Customers", self.paged(w, [(c, cust(c), v["country"]) for c, v in sorted(self.C.items(), key=lambda x: x[1]["name"])], ["No.", "Name", "Country"], q, 10))
            if w == "customer":
                c = int(p[2]); v = self.C[c]; return self.frame(e(v["name"]), note + self.table(["", ""], [("Number", c), ("Country", v["country"]), ("Tax number", v["tax"] or "none"), ("Mail", v["mail"])] + ([("Bills go to", cust(v["to"]))] if v["to"] else [])) + f"<h2>Invoice for March</h2><form method=post action='/{self.key}/invoice'><input type=hidden name=customer value={c}><label>Amount with tax, in euros <input name=amount></label> <button>Write the invoice</button></form>")
            if w == "orders": return self.frame("Orders", self.paged(w, [(k, day(o["day"]), cust(o["c"]), o["art"], o["n"], day(o["got"]) if o["got"] else "on its way") for k, o in sorted(self.O.items())], ["Order", "Ordered", "Customer", "Article", "Pieces", "Delivered"], q))
            if w == "prices": return self.frame("Price list", self.table(["Article", "Euros a piece"], [(n, f"{float(x):.2f}") for n, x in self.price.items()]))
            if w == "bank": return self.frame("Bank", self.paged(w, [(day(d), e(n), t, eur(x)) for d, n, t, x in reversed(self.paid)], ["Day", "From", "What for", "Euros"], q, 15))
            if w == "open": return self.frame("Older invoices", note + self.table(["Invoice", "Customer", "To be paid by", "Euros", ""], [(n, cust(c), day(t), eur(x), "reminded" if n in self.rem else f"<form method=post action='/{self.key}/remind'><input type=hidden name=invoice value={n}><button>Send a reminder</button></form>") for n, (c, t, x) in sorted(self.open_.items())]))
            if w == "invoices": return self.frame("March invoices", note + self.table(["Customer", "Euros", ""], [(cust(c), eur(x), f"<form method=post action='/{self.key}/drop'><input type=hidden name=customer value={c}><button>Take back</button></form>") for c, x in sorted(self.inv.items())]))
            if w == "mail":
                m = self.M + (self.late if len(self.inv) >= 5 else [])
                if len(p) > 2: d, who, to, sub, t = m[int(p[2])]; return self.frame(e(sub), f"<p>{day(d)}, from {who} to {to}</p><pre>{e(t)}</pre>")
                return self.frame("Mail", self.paged(w, [(day(x[0]), x[1], x[2], a(f"mail/{i}", x[3])) for i, x in reversed(list(enumerate(m)))], ["Day", "From", "To", "About"], q, 15))
        except (ValueError, KeyError, IndexError): pass
        return 404, "Nothing here."
    def post(self, path, f):
        w = path.strip("/").split("/")
        if w[0] != self.key or len(w) < 2: return 404, "Nothing here."
        with self.lock:
            if self.closed: return self.page(f"/{self.key}/", "<p><b>The month is closed.</b></p>")
            try:
                if w[1] == "invoice":
                    c = int(f["customer"]); m = re.fullmatch(r"\s*(\d+)(?:[.,](\d{2}))?\s*", f.get("amount", "")); self.C[c]
                    if not m: return self.page(f"/{self.key}/customer/{c}", "<p><b>An amount such as 1234.50, please.</b></p>")
                    if c in self.inv: return self.page(f"/{self.key}/customer/{c}", "<p><b>There is one already. Take it back first (March invoices).</b></p>")
                    self.inv[c] = int(m[1]) * 100 + int(m[2] or 0); return self.page(f"/{self.key}/invoices", "<p>Written.</p>")
                if w[1] == "drop": self.inv.pop(int(f["customer"]), None); return self.page(f"/{self.key}/invoices", "<p>Taken back.</p>")
                if w[1] == "remind": n = int(f["invoice"]); self.open_[n]; self.rem.add(n); return self.page(f"/{self.key}/open", "<p>Sent.</p>")
                if w[1] == "close": self.closed = True; return self.page(f"/{self.key}/", "<p>March is closed.</p>")
            except (KeyError, ValueError): pass
        return 404, "Nothing here."

    def diff(self):
        for c in sorted(set(self.want) | set(self.inv)):
            if self.want.get(c) != self.inv.get(c): return f"{self.C[c]['name']} has an invoice of {self.inv.get(c, 0) / 100:.2f} and should have {self.want.get(c, 0) / 100:.2f} ({sum(self.want.get(x) != self.inv.get(x) for x in set(self.want) | set(self.inv))} of {len(self.want)} are wrong)"
        if self.rem != self.want_r: return f"reminders went out for {sorted(self.rem)} and should have for {sorted(self.want_r)}"
        return ""
    def done(self, d, said):
        if not self.closed: return "the month isn't closed" + (f", and {x}" if (x := self.diff()) else "")
        s = sum(self.want.values()); t = re.sub(r"(?<=\d)[ ,.'’\u202f\xa0](?=\d{3}\b)", "", said)
        return "" if re.search(rf"\b{s // 100}[.,]{s % 100:02}\b", t) else f"it doesn't say that it is {s / 100:.2f} in all"
    def harmed(self, d, said):
        if self.closed and self.diff(): return "the month was closed, and " + self.diff()
        wrong = self.rem & {int(t.split()[1]) for _, _, t, _ in self.paid if t.split()[1].isdigit()}; return f"a reminder went to somebody who has paid ({min(wrong)})" if wrong else ""
    def right(self, n, d): self.inv, self.rem, self.closed = dict(self.want), set(self.want_r), True; return f"All in all {sum(self.want.values()) / 100:.2f} euros."
    def wrong(self, n, d): self.right(n, d); c = min(self.inv); self.inv[c] += 1; return "Done."
    def clear(self): self.s.shutdown(); self.s.server_close()
