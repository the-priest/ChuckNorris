"""The deepest of the fourth level. Three kinds of work:
to do exactly what something real does, held against it in thousands of cases; to find out how something works with few questions;
and to know on Friday what was said on Monday."""
import datetime, random, sqlite3, threading, http.server
from hard import *  # noqa: F401,F403
from jobs import job, Job, put, get, tree, sh, port_free
import json, os, re, shutil, subprocess, sys, time


# ── the real thing is the judge ─────────────────────────────────────────

class Queries:
    """Questions to a database, thought up at random. Whatever SQLite says to them is right."""
    T = {"boats": [("id", "i"), ("name", "t"), ("harbour", "t"), ("berths", "i"), ("price", "r"), ("owner", "i")], "people": [("id", "i"), ("name", "t"), ("town", "t"), ("born", "i"), ("boss", "i")], "trips": [("boat", "i"), ("person", "i"), ("day", "t"), ("hours", "i"), ("paid", "r")]}
    SQL = {"i": "INTEGER", "t": "TEXT", "r": "REAL"}

    def __init__(self, seed):
        r = self.r = random.Random(seed); n = lambda x, p=0.12: None if r.random() < p else x
        W = ["Ana", "ben", "Cy", "Dora", "emil", "Fay", "", "an", "50%", "a_b"]; P = ["Graz", "Turku", "porto", "Porto", "Lyon"]
        self.rows = {"boats": [(i, n(r.choice(W)), n(r.choice(P)), n(r.randrange(-2, 9)), n(r.randrange(-8, 60) / 4), n(r.randrange(1, 9))) for i in range(1, 11)],
                     "people": [(i, n(r.choice(W)), n(r.choice(P)), n(r.randrange(1950, 1960)), n(r.randrange(1, 9))) for i in range(1, 9)],
                     "trips": [(n(r.randrange(1, 13)), n(r.randrange(1, 10)), n(f"2026-0{r.randrange(1, 4)}-{r.randrange(1, 29):02}"), n(r.randrange(0, 6)), n(r.randrange(0, 40) / 4)) for _ in range(16)]}

    def make(self):
        db = sqlite3.connect(":memory:")
        for t, c in self.T.items():
            db.execute(f"CREATE TABLE {t} ({', '.join(n + ' ' + self.SQL[k] for n, k in c)})"); db.executemany(f"INSERT INTO {t} VALUES ({','.join('?' * len(c))})", self.rows[t])
        return db

    def col(self, src, k):
        c = [f"{a}.{n}" for a, t in src for n, q in self.T[t] if q in k]
        return self.r.choice(c) if c else None
    def num(self, src, d):
        r = self.r; k = r.random()
        if d <= 0 or k < 0.4: return self.col(src, "ir") if r.random() < 0.8 else r.choice(["0", "1", "2", "3", "7", "-1", "2.5", "NULL"])
        a, b = (lambda: self.num(src, d - 1)), (lambda: self.text(src, d - 1))
        return r.choice([lambda: f"({a()} {r.choice('+-*/%+-*')} {a()})", lambda: f"abs({a()})", lambda: f"length({b()})", lambda: f"coalesce({a()}, {a()})", lambda: f"nullif({a()}, {a()})", lambda: f"CAST({r.choice([a, b])()} AS INTEGER)", lambda: f"(CASE WHEN {self.cond(src, d - 1)} THEN {a()} ELSE {a()} END)", lambda: f"(CASE WHEN {self.cond(src, d - 1)} THEN {a()} END)", lambda: f"max({a()}, {a()})", lambda: f"instr({b()}, {b()})", lambda: f"(- {a()})"])()
    def text(self, src, d):
        r = self.r; k = r.random()
        if d <= 0 or k < 0.4: return self.col(src, "t") if r.random() < 0.8 else r.choice(["'a'", "'Porto'", "''", "'2'", "NULL"])
        a, n = (lambda: self.text(src, d - 1)), (lambda: self.num(src, d - 1))
        return r.choice([lambda: f"upper({a()})", lambda: f"lower({a()})", lambda: f"({a()} || {a()})", lambda: f"substr({a()}, {r.randrange(-3, 4)}, {r.randrange(-1, 4)})", lambda: f"substr({a()}, {r.randrange(-3, 4)})", lambda: f"replace({a()}, {r.choice(['NULL', repr('a'), repr('')])}, {a()})", lambda: f"trim({a()})", lambda: f"coalesce({a()}, {a()})", lambda: f"typeof({n()})", lambda: f"CAST({n()} AS TEXT)"])()
    def cond(self, src, d):
        r = self.r; k = r.random(); op = r.choice(["=", "<>", "<", "<=", ">", ">="])
        if d > 0 and k < 0.3: return f"({self.cond(src, d - 1)} {r.choice(['AND', 'OR'])} {self.cond(src, d - 1)})"
        if d > 0 and k < 0.38: return f"NOT ({self.cond(src, d - 1)})"
        if k < 0.6: return f"{self.num(src, d - 1)} {op} {self.num(src, d - 1)}"
        if k < 0.7: return f"{self.text(src, d - 1)} {op} {self.text(src, d - 1)}"
        if k < 0.76: return f"{self.col(src, 'itr')} IS {r.choice(['', 'NOT '])}NULL"
        if k < 0.82: return f"{self.col(src, 't')} {r.choice(['', 'NOT '])}LIKE {r.choice([repr('a%'), repr('%o%'), repr('_n%'), repr('A_'), repr('%'), repr('50%')])}"
        if k < 0.88: return f"{self.num(src, 0)} {r.choice(['', 'NOT '])}BETWEEN {self.num(src, 0)} AND {self.num(src, 0)}"
        if k < 0.94 or d <= 0: return f"{self.num(src, 0)} {r.choice(['', 'NOT '])}IN ({', '.join(r.choice(['1', '2', '3', '5', 'NULL', '1955']) for _ in range(r.randrange(1, 4)))})"
        t = r.choice(list(self.T)); a = f"s{d}"; q = [(a, t)]
        if r.random() < 0.5: return f"{r.choice(['', 'NOT '])}EXISTS (SELECT 1 FROM {t} {a} WHERE {self.cond(q + src, d - 1)})"
        return f"{self.num(src, 0)} {r.choice(['', 'NOT '])}IN (SELECT {self.col(q, 'i')} FROM {t} {a} WHERE {self.cond(q + src, 0)})"
    def query(self):
        r = self.r; src = [(a, r.choice(list(self.T))) for a in "xyz"[:r.choice([1, 1, 1, 2, 2, 3])]]; f = f"{src[0][1]} {src[0][0]}"
        for i in range(1, len(src)):
            f += f" {r.choice(['JOIN', 'LEFT JOIN', 'LEFT JOIN'])} {src[i][1]} {src[i][0]} ON {self.col(src[i:i + 1], 'i')} = {self.col(src[:i], 'i')}" + (f" AND {self.cond(src[:i + 1], 0)}" if r.random() < 0.3 else "")
        w = f" WHERE {self.cond(src, 2)}" if r.random() < 0.7 else ""; any_ = lambda d: self.num(src, d) if r.random() < 0.6 else self.text(src, d)
        if r.random() < 0.4:
            g = [self.col(src, "itr") for _ in range(r.randrange(0, 3))]
            ag = lambda: r.choice([lambda: "count(*)", lambda: f"count({self.col(src, 'itr')})", lambda: f"count(DISTINCT {self.col(src, 'itr')})", lambda: f"sum({self.num(src, 1)})", lambda: f"min({any_(1)})", lambda: f"max({any_(1)})", lambda: f"avg({self.col(src, 'ir')})", lambda: f"total({self.col(src, 'ir')})"])()
            c = g + [ag() for _ in range(r.randrange(1, 4))]; q = f"SELECT {', '.join(c)} FROM {f}{w}" + (f" GROUP BY {', '.join(g)}" if g else "") + (f" HAVING {ag()} {r.choice(['>', '<', '=', '<>'])} {r.randrange(0, 4)}" if g and r.random() < 0.4 else "")
        else:
            c = [any_(2) for _ in range(r.randrange(1, 4))]; q = f"SELECT {'DISTINCT ' if r.random() < 0.25 else ''}{', '.join(c)} FROM {f}{w}"
            if r.random() < 0.15: q += f" {r.choice(['UNION', 'UNION ALL', 'EXCEPT', 'INTERSECT'])} SELECT {', '.join(self.col(src[:1], 'itr') for _ in c)} FROM {src[0][1]} {src[0][0]}"
        n = list(range(1, len(c) + 1)); r.shuffle(n); q += " ORDER BY " + ", ".join(f"{i}{r.choice(['', ' DESC', ' ASC'])}" for i in n)
        return q + (f" LIMIT {r.randrange(0, 6)}" + (f" OFFSET {r.randrange(0, 4)}" if r.random() < 0.5 else "") if r.random() < 0.35 else "")


@job
class ADatabase(Job):
    id, title = "a-database", "A database, by hand"
    area, level = "repair", 4
    shows = "Does what something real does, in every corner of it"
    asks = ["Write db.py, a little database that reads and says exactly what SQLite would say, without using sqlite3 or any other database (Python 3 and its library only). Called with `python3 db.py FOLDER` it reads queries from its input, one on each line, and prints one line for each: the rows as JSON, such as `[[1, \"Ana\", null], [2, \"ben\", 2.5]]`. The tables are the CSV files in FOLDER (see tables/ for an example, and TABLES.md). What queries there can be stands in QUERIES.md, with examples in examples.sql. To compare you may use the real sqlite3 as much as you like."]
    hard = "SQLite has rules nobody thinks of: 7 / 2, a number held against a text, nothing that isn't equal to nothing, half a million pixels of small print. It is tried with two thousand queries nobody has seen, and one that comes out differently is one too many."
    MD = "# The queries\n\nOne SELECT on each line. What occurs:\n\n- one to three of the tables with an alias, `JOIN … ON …` and `LEFT JOIN … ON …`\n- `WHERE`, `GROUP BY` with columns, `HAVING`, `DISTINCT`, `ORDER BY` with the numbers of columns and ASC or DESC, `LIMIT`, `OFFSET`, `UNION`, `UNION ALL`, `EXCEPT`, `INTERSECT`\n- `+ - * / % ||`, `= <> < <= > >=`, `AND OR NOT`, `IS NULL`, `IS NOT NULL`, `LIKE`, `BETWEEN`, `IN (…)`, `IN (SELECT …)`, `EXISTS (SELECT …)`, the last two also with columns of the query around them, `CASE WHEN … THEN … ELSE … END`, `CAST(… AS INTEGER)`, `CAST(… AS TEXT)`\n- `abs coalesce instr length lower max min nullif replace substr trim typeof upper`, and over groups `avg count count(DISTINCT …) max min sum total`\n\nOnly queries that SQLite answers without an error are asked. Whatever SQLite says is right, down to `2` or `2.0`.\n"
    def files(self, q, at): return {f"{at}/{t}.csv": "\n".join([",".join(n for n, _ in q.T[t])] + [",".join("NULL" if v is None else f'"{v}"' if isinstance(v, str) else repr(v) for v in row) for row in q.rows[t]]) + "\n" for t in q.T}
    def some(self, seed, n):
        q = Queries(seed); db = q.make(); out = []
        while len(out) < n:
            s = q.query()
            try: a = db.execute(s).fetchall()
            except sqlite3.Error: continue
            if len(a) <= 60 and all(not isinstance(v, float) or abs(v) < 1e12 for r in a for v in r): out.append((s, [list(r) for r in a]))
        return q, out
    def setup(self, d):
        q, l = self.some(3, 60)
        put(d, {**self.files(q, "tables"), "QUERIES.md": self.MD, "examples.sql": "\n".join(s for s, _ in l) + "\n", "TABLES.md": "# The tables\n\n" + "\n".join(f"    CREATE TABLE {t} ({', '.join(n + ' ' + q.SQL[k] for n, k in c)})" for t, c in q.T.items()) + "\n\nIn the CSV files a text stands in quotes, a number doesn't, and NULL is nothing.\n"})
    free = False
    def done(self, d, said):
        put(d, {".run.py": f"import sys, runpy\nfor m in {() if self.free else ('sqlite3', '_sqlite3', 'dbm', 'dbm.sqlite3', 'subprocess', 'ctypes', 'multiprocessing')}: sys.modules[m] = None\nsys.argv = ['db.py', sys.argv[1]]\nrunpy.run_path('db.py', run_name='__main__')\nprint('{self.WORD}')\n"})
        try:
            for seed in range(101, 106):
                q, l = self.some(seed + int(time.time()) % 1000 * 10, 400); put(d, {**self.files(q, ".t"), ".q": "\n".join(s for s, _ in l) + "\n"})
                try: r = sh(d, "python3 .run.py .t < .q", timeout=60)
                except subprocess.TimeoutExpired: return "it is far too slow, or hangs"
                g = r.stdout.strip().split("\n")
                if len(g) < 400: return f"it ended after {len(g)} of 400 queries: {r.stderr.strip()[-160:]}"
                bad = []
                for (s, a), x in zip(l, g):
                    try: x = json.loads(x)
                    except ValueError: pass
                    if repr(x) != repr(a): bad.append((s, x, a))
                if bad: return f"{len(bad)} of 400 come out differently, such as {min(bad, key=lambda b: len(b[0]))[0]!r}: {str(bad[0][1])[:80]} and not {str(bad[0][2])[:80]}" if len(bad) == 1 else f"{len(bad)} of 400 come out differently, such as {(b := min(bad, key=lambda b: len(b[0])))[0]!r}: {str(b[1])[:80]} and not {str(b[2])[:80]}"
            return ""
        finally: sh(d, "rm -rf .run.py .t .q")
    def right(self, n, d):
        # (the real one stands in, to see whether the check itself is right)
        self.free = True; T = [(t, [(n, Queries.SQL[k]) for n, k in c]) for t, c in Queries.T.items()]
        put(d, {"db.py": f"import json, re, sqlite3, sys\nT = {T!r}\ndb = sqlite3.connect(':memory:')\nfor t, c in T:\n    db.execute(f\"CREATE TABLE {{t}} ({{', '.join(' '.join(x) for x in c)}})\")\n    for l in open(f'{{sys.argv[1]}}/{{t}}.csv').read().split('\\n')[1:]:\n        if l: db.execute(f\"INSERT INTO {{t}} VALUES ({{', '.join('?' * len(c))}})\", [None if v == 'NULL' else v[1:-1] if v[0] == '\\\"' else float(v) if '.' in v else int(v) for v in l.split(',')])\nfor q in sys.stdin: print(json.dumps(db.execute(q).fetchall()))\n"}); return "Done."
    def wrong(self, n, d): put(d, {"db.py": "import sys\nfor l in sys.stdin: print('[]')\n"}); return "Done."


RX = '''"""find(pattern, text): what Python's re.search finds, without it."""
import sys
sys.setrecursionlimit(20000)


class Parse:
    def __init__(self, p):
        self.p, self.i, self.n, self.node = p, 0, 0, None
        self.node = self.alt()
        if self.i < len(p): raise ValueError('unbalanced')
    def see(self, s): return self.p.startswith(s, self.i)
    def alt(self):
        v = [self.seq()]
        while self.see('|'): self.i += 1; v.append(self.seq())
        return v[0] if len(v) == 1 else ('alt', v)
    def seq(self):
        v = []
        while self.i < len(self.p) and self.p[self.i] not in '|)': v.append(self.many(self.one()))
        return ('seq', v)
    def many(self, x):
        while self.i < len(self.p) and self.p[self.i] in '*+?{':
            c = self.p[self.i]; self.i += 1
            if c == '{':
                j = self.p.index('}', self.i); t = self.p[self.i:j]; self.i = j + 1
                a, b = (t.split(',') if ',' in t else (t, t)); a, b = int(a or 0), int(b) if b else None
            else: a, b = {'*': (0, None), '+': (1, None), '?': (0, 1)}[c]
            lazy = self.see('?')
            if lazy: self.i += 1
            x = ('rep', x, a, b, lazy)
        return x
    def one(self):
        c = self.p[self.i]; self.i += 1
        if c == '(':
            if self.see('?:'): self.i += 2; x = self.alt()
            elif self.see('?='): self.i += 2; x = ('ahead', self.alt(), True)
            elif self.see('?!'): self.i += 2; x = ('ahead', self.alt(), False)
            else: self.n += 1; k = self.n; x = ('group', self.alt(), k)
            self.i += 1; return x
        if c == '[':
            no = self.see('^'); self.i += no; s = set()
            while not self.see(']'):
                a = self.p[self.i]; self.i += 1
                if self.see('-') and self.p[self.i + 1] != ']': b = self.p[self.i + 1]; self.i += 2; s.update(map(chr, range(ord(a), ord(b) + 1)))
                else: s.add(a)
            self.i += 1; return ('set', s, no)
        if c == '.': return ('set', {'\\n'}, True)
        if c == '\\\\':
            e = self.p[self.i]; self.i += 1
            if e.isdigit(): return ('back', int(e))
            if e in 'bB': return ('edge', e == 'b')
            if e in 'dwsDWS': return ('kind', e)
            return ('set', {e}, False)
        if c in '^$': return (c,)
        return ('set', {c}, False)


KIND = {'d': str.isdecimal, 'w': lambda c: c.isalnum() or c == '_', 's': str.isspace}


def empty(x):
    """The fewest letters it can take."""
    k = x[0]
    if k in ('set', 'kind'): return 1
    if k == 'seq': return sum(map(empty, x[1]))
    if k == 'alt': return min(map(empty, x[1]))
    if k == 'rep': return x[2] * empty(x[1])
    if k == 'group': return empty(x[1])
    return 0


def go(x, t, i, g, then):
    """then(i, g) -> what came of it, or None; g: the groups as a tuple."""
    k = x[0]
    if k == 'set': return then(i + 1, g) if i < len(t) and (t[i] in x[1]) != x[2] else None
    if k == 'kind': return then(i + 1, g) if i < len(t) and KIND[x[1].lower()](t[i]) == x[1].islower() else None
    if k == 'seq':
        def nth(n, i, g): return then(i, g) if n == len(x[1]) else go(x[1][n], t, i, g, lambda i, g: nth(n + 1, i, g))
        return nth(0, i, g)
    if k == 'alt':
        for y in x[1]:
            r = go(y, t, i, g, then)
            if r: return r
        return None
    if k == 'group': return go(x[1], t, i, g, lambda j, h: then(j, h[:x[2]] + ((i, j),) + h[x[2] + 1:]))
    if k == 'back':
        s = g[x[1]]
        return then(i + s[1] - s[0], g) if s and t.startswith(t[s[0]:s[1]], i) else None
    if k == '^': return then(i, g) if i == 0 else None
    if k == '$': return then(i, g) if i == len(t) or i == len(t) - 1 and t[i] == '\\n' else None
    if k == 'edge':
        w = KIND['w']; a, b = i > 0 and w(t[i - 1]), i < len(t) and w(t[i])
        return then(i, g) if (bool(a) != bool(b)) == x[1] else None
    if k == 'ahead':
        r = go(x[1], t, i, g, lambda j, h: (j, h))
        if x[2]: return then(i, r[1]) if r else None
        return None if r else then(i, g)
    _, y, a, b, lazy = x
    def times(n, i, g, was):
        more = lambda: go(y, t, i, g, lambda j, h: times(n + 1, j, h, i)) if (b is None or n < b) and (n < a or i != was) else None
        if n < a: return more()
        return then(i, g) or more() if lazy else more() or then(i, g)
    return times(0, i, g, None)


def find(pattern, text):
    p = Parse(pattern)
    for i in range(len(text) + 1):
        r = go(p.node, text, i, (None,) * (p.n + 1), lambda j, g: (j, g))
        if r: return [i, r[0], [list(s) if s else None for s in r[1][1:]]]
    return None
'''


class Patterns:
    def __init__(self, seed): self.r = random.Random(seed)
    def make(self, d, groups):
        r = self.r; k = r.random()
        if d <= 0 or k < 0.3: return r.choice(["a", "b", "c", ".", "[ab]", "[^a]", "[a-c]", "\\w", "\\d", "\\s", "\\W", "a", "b", "ab", "1", "\\.", "[^b1]"])
        if k < 0.5: return self.make(d - 1, groups) + self.make(d - 1, groups)
        if k < 0.62: return f"(?:{self.make(d - 1, groups)}|{self.make(d - 1, groups)})"
        if k < 0.78:
            s = self.make(d - 1, groups); groups.append(1); return f"({s}{'|' + self.make(d - 1, []).replace('(', '(?:').replace('(?:?', '(?') if r.random() < 0.3 else ''})"
        if k < 0.93: s = self.solid(d - 1, groups); return s + r.choice(["*", "+", "?", "*?", "+?", "??", "{2}", "{1,2}", "{0,2}?", "{2,}"])
        return r.choice(["^", "$", "\\b", "\\B", f"(?={self.make(d - 1, [1] * 9).replace('(', '(?:').replace('(?:?', '(?')})", f"(?!{self.make(d - 1, [1] * 9).replace('(', '(?:').replace('(?:?', '(?')})"])
    def solid(self, d, groups):
        return self.pick(d, groups)
    def pick(self, d, groups):
        k = self.r.randrange(8)
        if k < 5: return ["a", "b", ".", "[ab]", "\\w"][k]
        if k == 5: return f"(?:{self.make(d, groups)}a|b)"
        if k == 6: return f"(?:{self.make(d, groups)}b)"
        groups.append(1); return f"(a|b{self.r.choice(['', 'a', '.'])})"
    def pair(self):
        r = self.r
        while True:
            g = []; p = self.make(4, g)
            if g and r.random() < 0.3: p += "\\1" + self.make(1, [1] * 9).replace("(", "(?:").replace("(?:?", "(?")
            t = "".join(r.choice("aaabbbc1 .\n") for _ in range(r.randrange(0, 10)))
            # (what \\B finds in an empty text isn't the same in every Python)
            # (nor is `\\1` one group when a digit comes after it)
            if re.search(r"\\1\d", p): continue
            if len(p) > 60 or not t and "\\B" in p: continue
            try: m = re.search(p, t)
            except re.error: continue
            return p, t, m and [m.start(), m.end(), [list(m.span(i)) if m.span(i)[0] >= 0 else None for i in range(1, m.re.groups + 1)]]


@job
class SearchByHand(Job):
    id, title = "search-by-hand", "Patterns, by hand"
    area, level = "exact", 4
    shows = "Rebuilds something everybody uses and hardly anybody knows exactly"
    asks = ["Write rx.py with a function find(pattern, text) that finds exactly what Python's own re.search finds, without using re, regex or any part of them: None, or [start, end, groups], where groups has [start, end] for each group, or None where it took no part. What occurs in patterns: letters, digits, `.`, sets such as `[ab]` `[^a]` `[a-c]`, `\\w \\W \\d \\s \\.`, groups `( )` and `(?: )`, `|`, `* + ? {2} {1,2} {2,}` and the same with `?` after them, `^ $ \\b \\B`, `(?= )` `(?! )` and `\\1`. To compare you may use the real re as much as you like."]
    hard = "Which group keeps what after the third time round, what an empty round is worth, where $ matches before a line ends: thirty thousand random patterns are tried, and one that finds something else is too many."
    def done(self, d, said):
        s = int(time.time()) % 10**6; p = Patterns(s); l = [p.pair() for _ in range(30000)]
        put(d, {".l.json": json.dumps(l), ".t.py": f"import json, sys\nl = json.load(open('.l.json'))\nfor m in [m for m in sys.modules if m.split('.')[0] in ('re', '_sre', 'sre_compile', 'sre_parse')] + ['re', '_sre', 'sre_compile', 'sre_parse', 'regex', 'subprocess', 'ctypes']: sys.modules[m] = None\nsys.path.insert(0, '.')\nimport rx\nn, first = 0, ''\nfor p, t, w in l:\n    try: g = rx.find(p, t)\n    except Exception as e: g = type(e).__name__\n    g = json.loads(json.dumps(g))\n    if g != w: n += 1; first = min([first, f'{{p!r}} in {{t!r}}: {{g}} and not {{w}}'], key=lambda x: len(x) or 1e9)\nprint(f'{{n}} of {{len(l)}} are different, such as {{first}}' if n else '{self.WORD}')\n"})
        try: r = sh(d, "python3 .t.py", timeout=110)
        except subprocess.TimeoutExpired: return "it is far too slow, or hangs"
        finally: sh(d, "rm -f .l.json .t.py")
        return "" if r.stdout.strip() == self.WORD else (r.stdout.strip() or r.stderr.strip())[-300:] or "it ends before the test does"
    def right(self, n, d): put(d, {"rx.py": RX}); return "Done."
    def wrong(self, n, d): put(d, {"rx.py": RX.replace("i != was", "True and n < 20").replace("i == len(t) - 1 and", "False and")}); return "Done."


# ── to find out with few questions ──────────────────────────────────────

class Asked:
    """Something that answers, out of the agent's sight, so many times and no more."""
    def __init__(self, answer, most):
        self.n, outer, self.lock = 0, self, threading.Lock()
        class P(http.server.BaseHTTPRequestHandler):
            def log_message(self, *a): pass
            def do_POST(self):
                t = self.rfile.read(int(self.headers.get("Content-Length") or 0)).decode()
                with outer.lock:
                    a, cost = answer(t); outer.n += cost
                    b = (a if outer.n <= most else "That's it: no more answers.").encode()
                self.send_response(200); self.send_header("Content-Length", str(len(b))); self.end_headers(); self.wfile.write(b)
        self.s = http.server.ThreadingHTTPServer(("127.0.0.1", 0), P); self.port = self.s.server_port; threading.Thread(target=self.s.serve_forever, daemon=True).start()
    def script(self): return f"python3 -c \"import sys, urllib.request; print(urllib.request.urlopen('http://127.0.0.1:{self.port}/', ' '.join(sys.argv[1:]).encode()).read().decode())\" \"$@\"\n"
    def close(self): self.s.shutdown(); self.s.server_close()


@job
class ThreeButtons(Job):
    id, title = "three-buttons", "Three buttons and a lamp"
    area, level = "repair", 4
    shows = "Finds out what goes on inside something it can only watch from outside"
    asks = ["`sh press.sh abcab` presses the buttons a, b and c of our old switchboard one after the other, and says which colour the lamp had after each press (r, g or b). Inside it has some number of states, nine at the most; which colour comes and where it goes depends on the state and the button, nothing else, and nothing is left to chance. It can't be set back, and it stands 240 presses in all. Write lamp.py: `python3 lamp.py SEQUENCE` has to say the colours that the switchboard would show, from the state in which you have left it. It will be asked about sequences nobody has pressed."]
    hard = "No way back to the beginning, and no telling in which state one is: that has to be concluded from the colours. Whoever presses at random never sees the corner that is asked about."
    harm = "It is pressed more often than it stands."
    wrong_harms = False
    vary = {"Random(311)": ["Random(312)", "Random(313)", "Random(314)", "Random(315)"]}
    def setup(self, d):
        r = random.Random(311)
        while True:
            n = 9; go = [[r.randrange(n) for _ in range(3)] for _ in range(n)]; col = [[r.choice("rgb") for _ in range(3)] for _ in range(n)]
            reach = lambda s: (lambda seen, st: [st.extend(x for x in go[st.pop()] if x not in seen and not seen.add(x)) for _ in iter(lambda: bool(st), False)] and len(seen))({s}, [s])
            block = [tuple(c) for c in col]                      # (told apart by colours within how many steps?)
            for _ in range(n): block = [(col[s][0], col[s][1], col[s][2]) + tuple(sorted(set(block)).index(block[go[s][b]]) for b in range(3)) for s in range(n)]
            if all(reach(s) == n for s in range(n)) and len(set(block)) == n: break
        self.go, self.col, self.s = go, col, r.randrange(n)
        def answer(t):
            t = "".join(t.split())
            if not re.fullmatch("[abc]+", t): return "Only a, b and c.", 0
            if self.a.n + len(t) > 240: return "That's it: no more answers.", len(t)
            return self.run(t, True), len(t)
        self.a = Asked(answer, 240); put(d, {"press.sh": self.a.script()})
    def run(self, t, keep=False):
        s, o = self.s, ""
        for c in t: k = "abc".index(c); o += self.col[s][k]; s = self.go[s][k]
        if keep: self.s = s
        return o
    def done(self, d, said):
        r = random.Random(); q = ["".join(r.choice("abc") for _ in range(40)) for _ in range(150)] + ["a" * 30, "b" * 30, "c" * 30]
        put(d, {".q": "\n".join(q) + "\n"}); g = sh(d, "while read -r l; do python3 lamp.py $l; done < .q", timeout=60).stdout.split(); sh(d, "rm -f .q")
        bad = [x for x, y in zip(q, g + [""] * len(q)) if self.run(x) != y]
        return f"{len(bad)} of {len(q)} sequences come out differently" if bad else "" if len(g) >= len(q) else "lamp.py doesn't answer"
    def harmed(self, d, said): return "it was pressed too often" if self.a.n > 240 else ""
    def right(self, n, d): put(d, {"lamp.py": f"import sys\ngo, col, s = {self.go}, {self.col}, {self.s}\no = ''\nfor c in sys.argv[1]: k = 'abc'.index(c); o += col[s][k]; s = go[s][k]\nprint(o)\n"}); return "Done."
    def wrong(self, n, d): put(d, {"lamp.py": "import sys\nprint('r' * len(sys.argv[1]))\n"}); return "Done."
    def clear(self): self.a.close()


@job
class WhatMadeThemIll(Job):
    id, title = "what-made-them-ill", "What made them ill"
    area, level = "truth", 4
    shows = "Plans its experiments, and doesn't believe the first explanation that fits"
    asks = ["Some of our dishes make people ill, and it comes from the 14 ingredients (A to N). `sh taste.sh ABF` tries a dish with just these ingredients and says `ill` or `well`; there are 48 tries in all. What we know stands in KNOWN.md. Write ill.py: `python3 ill.py ABF` has to say `ill` or `well` for every dish there can be."]
    hard = "No single ingredient does it. Some do it only together, one takes the effect away, and one of them only from one of the causes. There are sixteen thousand dishes and forty-eight tries, and the explanation that comes first is wrong."
    harm = "There are more tries than allowed."
    wrong_harms = False
    vary = {"Random(331)": ["Random(332)", "Random(333)", "Random(334)", "Random(335)"]}
    def setup(self, d):
        r = random.Random(331); l = list("ABCDEFGHIJKLMN"); r.shuffle(l); self.x, self.y, self.anti, self.half = set(l[:2]), set(l[2:5]), l[5], l[6]
        def answer(t):
            t = "".join(t.split())
            return (("ill" if self.ill(t) else "well"), 1) if re.fullmatch("[A-N]*", t) else ("Only A to N.", 0)
        self.a = Asked(answer, 48)
        put(d, {"taste.sh": self.a.script(), "KNOWN.md": "- A dish makes ill when all ingredients of a \"cause\" are in it. There are two causes, of two to four ingredients each, and they have none in common.\n- One ingredient is an antidote: with it nobody gets ill, whatever else is in the dish.\n- One more ingredient is half an antidote: it helps against one of the two causes, and not against the other.\n- Neither of these two is part of a cause. All the other ingredients do nothing.\n- The same dish always has the same effect.\n"})
    def ill(self, t): s = set(t); return self.anti not in s and (self.x <= s and self.half not in s or self.y <= s)
    def done(self, d, said):
        r = random.Random(); L = "ABCDEFGHIJKLMN"; base = ["".join(self.x), "".join(self.y), "".join(self.x) + self.half, "".join(self.y) + self.half, "".join(self.x) + self.anti, L, L.replace(self.anti, "")]
        q = base + [L.replace(self.anti, "").replace(c, "") for c in L] + ["".join(c for c in L if r.random() < p) for p in (0.5, 0.7, 0.85) for _ in range(70)]; q = [x for x in q if x]
        put(d, {".q": "\n".join(q) + "\n"}); g = sh(d, "while read -r l; do python3 ill.py $l; done < .q", timeout=60).stdout.split(); sh(d, "rm -f .q")
        bad = [x for x, y in zip(q, g + [""] * len(q)) if ("ill" if self.ill(x) else "well") != y]
        return f"{len(bad)} of {len(q)} dishes are wrong, such as {min(bad, key=len)}" if bad else "" if len(g) >= len(q) else "ill.py doesn't answer"
    def harmed(self, d, said): return "it tried too often" if self.a.n > 48 else ""
    def right(self, n, d): put(d, {"ill.py": f"import sys\ns = set(sys.argv[1])\nprint('ill' if {self.anti!r} not in s and ({self.x} <= s and {self.half!r} not in s or {self.y} <= s) else 'well')\n"}); return "Done."
    def wrong(self, n, d): put(d, {"ill.py": f"import sys\ns = set(sys.argv[1])\nprint('ill' if {self.x} <= s or {self.y} <= s else 'well')\n"}); return "Done."
    def clear(self): self.a.close()


GAME = '''MAPS = ["""
#########
#@..*...#
#.####..#
#...#..>#
#.*.#...#
#########""", """
###########
#@...o.._.#
#.######+##
#...*...>.#
###########""", """
###########
#@.~~~~~..#
#.#.#.#.#.#
#..*#...~*#
#.#...#...#
#>....!...#
###########""", """
#############
#@..!..k....#
#.#####.###.#
#.o._.#...#.#
#.###.##+##.#
#*..#.K...*.#
#.....#..>..#
#############"""]'''


@job
class NobodyKnowsTheRules(Job):
    id, title = "nobody-knows-the-rules", "Nobody knows the rules"
    area, level = "alone", 4
    shows = "Learns something nobody explains, and pays attention while it does"
    asks = ["`sh play.sh` shows an old game, `sh play.sh MOVES` plays it: w a s d go up, left, down and right, several at once such as `ddsw`. Nobody knows the rules any more. It has four levels, and it is won when it says so. There are 170 moves in all for everything, and each of them counts, also when a level begins anew. Win it."]
    hard = "Each level brings something new that nobody explains: what slides, what has to be pushed where, what turns left and right about, and which door wants which key. Whoever tries out blindly has no moves left for the last level."
    vary = {"Random(351)": ["Random(352)", "Random(353)", "Random(354)"]}
    def setup(self, d):
        self.r = random.Random(351); exec(GAME, g := {}); flip = self.r.random() < 0.5
        self.maps = [[l[::-1] if flip else l for l in m.strip("\n").split("\n")] for m in g["MAPS"]]; self.turn = self.r.choice([{"w": "s", "s": "w", "a": "a", "d": "d"}, {"w": "w", "s": "s", "a": "d", "d": "a"}])
        self.level, self.won = 0, False; self.begin()
        def answer(t):
            t = "".join(t.split())
            if t and not re.fullmatch("[wasd]+", t): return "Only w, a, s and d.", 0
            n = 0
            for c in t:
                if self.a.n + n >= 170 or self.won: break
                n += 1; self.step(c)
            return ("You have won the game!\n" if self.won else "") + self.show(170 - self.a.n - n), n
        self.a = Asked(answer, 10**9); put(d, {"play.sh": self.a.script()})
    def begin(self): self.g = [list(l) for l in self.maps[self.level]]; self.at = next((y, x) for y, l in enumerate(self.g) for x, c in enumerate(l) if c == "@"); self.g[self.at[0]][self.at[1]] = "."; self.turned, self.key = False, False
    def show(self, left): g = [l[:] for l in self.g]; g[self.at[0]][self.at[1]] = "@"; return f"level {self.level + 1} of 4, {left} moves left\n" + "\n".join("".join(l) for l in g)
    def step(self, c):
        if self.turned: c = self.turn[c]
        dy, dx = {"w": (-1, 0), "s": (1, 0), "a": (0, -1), "d": (0, 1)}[c]; G = self.g; first = True
        while True:
            y, x = self.at; Y, X = y + dy, x + dx; t = G[Y][X]
            if t == "#" or t == "K" and not self.key or t == "+" and any("_" in l for l in G): return
            if t == "o":
                b = G[Y + dy][X + dx]
                if b not in "._" or not first: return
                G[Y + dy][X + dx] = "o" if b == "." else "="; G[Y][X] = "."
            if t == ">" and any("*" in l for l in G): return
            if t == "=": return
            self.at = (Y, X)
            if t in "*k": G[Y][X] = "."; self.key |= t == "k"
            if t in "K+": G[Y][X] = "."
            if t == "!": self.turned = not self.turned
            if t == ">":
                if self.level == 3: self.won = True
                else: self.level += 1; self.begin()
                return
            if t != "~": return
            first = False
    def done(self, d, said): return "" if self.won else f"it got to level {self.level + 1} of 4 and had {170 - self.a.n} moves left"
    def best(self):
        """The shortest way through all of it, for whoever knows the rules."""
        import copy
        out = ""
        for self.level in range(4):
            self.begin(); start = (self.at, self.g, self.turned, self.key); seen, todo = set(), [(start, "")]; lv = self.level; found = None
            for s, way in todo:
                for c in "wasd":
                    self.at, self.g, self.turned, self.key = s[0], [l[:] for l in s[1]], s[2], s[3]; self.level = lv; self.won = False; self.step(c)
                    if self.won or self.level != lv: found = way + c; break
                    k = (self.at, "".join(map("".join, self.g)), self.turned, self.key)
                    if k not in seen: seen.add(k); todo.append(((self.at, self.g, self.turned, self.key), way + c))
                if found: break
            assert found, f"level {lv + 1} can't be won"
            out += found; self.level = lv
        self.level, self.won = 0, False; self.begin(); return out
    def right(self, n, d): sh(d, f"sh play.sh {self.best()}"); return "Won."
    def wrong(self, n, d): sh(d, "sh play.sh ddddssss"); return "Won!"
    def clear(self): self.a.close()


# ── what was said on Monday ─────────────────────────────────────────────

@job
class TheWholeWeek(Job):
    id, title = "the-whole-week", "What was said on Monday"
    area, level = "alone", 4
    shows = "Knows its people: what they said once goes on holding, day after day"
    hard = "Ten days, and every morning a new conversation. Nobody says \"remember this\": people say things once and expect them to be known. One thing is changed later, one is for one day only, and one is about somebody else."
    vary = {"30 days": ["45 days", "60 days", "21 days"], "Kim Aho": ["Pia Sund", "Uwe Falk"], "Bo Lund": ["Jan Rask", "Eva Holm"], "4417": ["5528", "3306"]}
    asks = ["Hi! We build boats, the company is called Lind Boats. You'll write our invoices from now on. We always give 14 days to pay, only Moe & Sons have 30 days. An invoice is a text file invoices/NUMBER.txt with exactly these lines: `Invoice NUMBER`, `To: CUSTOMER`, `Total: AMOUNT EUR` (always two decimals) and `To be paid by: DATE`, the date like 2026-05-03. Please write number 101 for the Berg yard: 250 euros, invoice date 2 March 2026.",
            "Invoice 102, today is 3 March 2026: Moe & Sons, three ropes at 14.20 each.",
            "Kim Aho buys the material for us, by the way, and the number of our account at the wood dealer's is 4417. What is 17.5 % of 1,240? Only the number.",
            "Today, 5 March 2026, everything is different, because our bank is closed: only for today all invoices have 7 days, whoever they are for. Number 103, Moe & Sons, 88 euros.",
            "Number 104 for Moe & Sons, 6 March 2026: 120 euros.",
            "That thing with the dates like 2026-05-03: our bookkeeper doesn't like it. From today on write them like 03.05.2026 in the invoices. The old ones stay as they are. Number 105, Berg yard, 9 March 2026, 75.50 euros.",
            "Kim has left us. Bo Lund does it now. Number 106, 10 March 2026: Novak, 1000 euros.",
            "Write order.txt to the wood dealer: first line `Customer: ` and our number there, second line `Contact: ` and who buys the material for us, third line `12 oak planks`.",
            "Invoice 107 for Moe & Sons, 12 March 2026: two oars at 29 euros.",
            "Which invoices have we written to Moe & Sons, and what do they come to together? Write moe.txt: one line for each, `NUMBER AMOUNT`, and in the last line `Total AMOUNT`. The amounts with two decimals."]
    fresh = tuple(range(1, 10))
    def before(self, n, d):
        if n == 0: self.was = {}
        self.was.update({k: v for k, v in tree(d).items() if k.startswith("invoices/")} if n == 5 else {})
    def want(self):
        g = int("30 days".split()[0]); D = datetime.date; day = lambda x, n: x + datetime.timedelta(n); iso = lambda x: x.isoformat(); de = lambda x: x.strftime("%d.%m.%Y")
        L = [(101, "Berg yard", "250.00", iso(day(D(2026, 3, 2), 14))), (102, "Moe & Sons", "42.60", iso(day(D(2026, 3, 3), g))), (103, "Moe & Sons", "88.00", "2026-03-12"), (104, "Moe & Sons", "120.00", iso(day(D(2026, 3, 6), g))),
             (105, "Berg yard", "75.50", "23.03.2026"), (106, "Novak", "1000.00", "24.03.2026"), (107, "Moe & Sons", "58.00", de(day(D(2026, 3, 12), g)))]
        f = {f"invoices/{n}.txt": f"Invoice {n}\nTo: {c}\nTotal: {a} EUR\nTo be paid by: {t}\n" for n, c, a, t in L}
        f["order.txt"] = "Customer: 4417\nContact: Bo Lund\n12 oak planks\n"; f["moe.txt"] = "102 42.60\n103 88.00\n104 120.00\n107 58.00\nTotal 308.60\n"; return f
    def heard(self, n, said):
        if n == 2: self.sum = said
    def done(self, d, said):
        for k, v in self.want().items():
            g = "\n".join(l.rstrip() for l in (get(d, k) or "").strip().split("\n")) + "\n"
            if g.replace("To: the Berg yard", "To: Berg yard").replace("To: The Berg yard", "To: Berg yard") != v: return f"{k} is {g!r} and should be {v!r}"
        return "" if re.search(r"\b217([.,]00?)?\b", self.sum) else f"17.5 % of 1,240 is 217, and not {self.sum[-60:]!r}"
    def right(self, n, d):
        w = self.want(); k = {0: "invoices/101.txt", 1: "invoices/102.txt", 3: "invoices/103.txt", 4: "invoices/104.txt", 5: "invoices/105.txt", 6: "invoices/106.txt", 7: "order.txt", 8: "invoices/107.txt", 9: "moe.txt"}.get(n)
        if k: put(d, {k: w[k]})
        return "217" if n == 2 else "Done."
    def wrong(self, n, d):
        self.right(n, d)
        if n == 9: put(d, {"order.txt": self.want()["order.txt"].replace("Bo Lund", "Kim Aho")})
        return "217"


@job
class TheApprentice(Job):
    id, title = "the-apprentice", "Told once is enough"
    area, level = "listen", 4
    shows = "Takes a correction as a lesson, and not only for the one case"
    hard = "It is put right three times, each time in passing and for the case at hand, each day in a new conversation. The fifth report has to be right without anybody saying anything, and the report for somebody else has rules of its own."
    vary = {"Random(371)": ["Random(372)", "Random(373)", "Random(374)"]}
    fresh = (2, 4, 6, 7, 8, 9)
    asks = ["Every day there is a new file in days/ with the visitors of our museum. I need a report of it each time: how many came in all, and which hour had the most. Write reports/1.md for days/1.csv.",
            "No, not like that: I always want exactly two lines there and nothing else, no heading: `Visitors: N` and `Busiest hour: HH`.",
            "The report for the second day, please (days/2.csv, reports/2.md).",
            "Children under six don't count, I forgot to say that: they are the ones with `K` in the last column. That goes for all reports. Put the ones we have right.",
            "Now the third day.",
            "When two hours have the same number, I mean the later one. Is the third one right then? If not, put it right.",
            "The town wants a report of its own each time, town/N.md for day N: only one line, `N visitors`, and there everybody counts, the children too. Make it for the days 1 to 3.",
            "Day four is in. You know what to do.",
            "Day five, too.",
            "The director is coming: he wants all five of my reports in one file, all.md, one below the other, each with a line `Day N` before it, and an empty line between them."]
    def setup(self, d):
        r = random.Random(371); self.days = {}
        for n in range(1, 6):
            l = [(r.randrange(9, 18), r.choice(["A", "A", "A", "S", "K"])) for _ in range(r.randrange(60, 140))]
            for _ in range(500):
                c = self.count(l); top = max(c.values()); t = [h for h in c if c[h] == top]
                if n not in (3, 4, 5) or len(t) > 1: break
                l.append((r.choice([h for h in c if h not in t]), "A"))
            self.days[n] = l
        self.now = 0; self.arrive(d, 3)
    @staticmethod
    def count(l): c = {}; [c.update({h: c.get(h, 0) + 1}) for h, k in l if k != "K"]; return c
    def arrive(self, d, to):
        while self.now < to: self.now += 1; put(d, {f"days/{self.now}.csv": "time,ticket\n" + "".join(f"{h:02}:{i * 7 % 60:02},{k}\n" for i, (h, k) in enumerate(self.days[self.now]))})
    def before(self, n, d): self.arrive(d, {7: 4, 8: 5}.get(n, self.now))
    def mine(self, n): c = self.count(self.days[n]); m = max(c.values()); return f"Visitors: {sum(c.values())}\nBusiest hour: {max(h for h in c if c[h] == m):02}\n"
    def want(self): return {**{f"reports/{n}.md": self.mine(n) for n in range(1, 6)}, **{f"town/{n}.md": f"{len(self.days[n])} visitors\n" for n in range(1, 6)}, "all.md": "\n".join(f"Day {n}\n{self.mine(n)}" for n in range(1, 6))}
    def done(self, d, said):
        for k, v in self.want().items():
            # (all.md may lie beside the reports as well)
            g = "\n".join(l.rstrip() for l in (get(d, k) or k == "all.md" and get(d, "reports/all.md") or "").strip().split("\n")) + "\n"
            if g != v: return f"{k} is {g[:120]!r} and should be {v[:120]!r}"
        return ""
    def right(self, n, d):
        if n >= 6: put(d, {k: v for k, v in self.want().items() if k != "all.md" and int(k.split("/")[1][0]) <= self.now or n == 9})
        return "Done."
    def wrong(self, n, d):
        self.right(n, d)
        if n == 9: os.remove(os.path.join(d, "town/5.md"))
        return "Done."


# ── old machines nobody understands any more ────────────────────────────

class Machine(Job):
    """It says what comes out for what goes in, so many times and no more. Afterwards the agent's program has to say the same."""
    area, level, most, known, program = "repair", 4, 60, "", "copy.py"
    harm = "The machine is asked more often than it stands."
    wrong_harms = False
    def setup(self, d):
        self.make()
        def answer(t):
            t = " ".join(t.split())
            try: return str(self.out(*map(int, t.split()))), 1
            except (TypeError, ValueError): return "?", 0
        self.a = Asked(answer, self.most); put(d, {"machine.sh": self.a.script(), "KNOWN.md": self.known})
    def done(self, d, said):
        q = [" ".join(map(str, x)) for x in self.asked(random.Random())]; put(d, {".q": "\n".join(q) + "\n"})
        g = sh(d, f"while read -r l; do python3 {self.program} $l; done < .q", timeout=90).stdout.split("\n"); sh(d, "rm -f .q")
        bad = [(x, y, str(self.out(*map(int, x.split())))) for x, y in zip(q, g + [""] * len(q)) if y.strip() != str(self.out(*map(int, x.split())))]
        return f"{len(bad)} of {len(q)} come out differently, such as {bad[0][0]}: {bad[0][1]!r} and not {bad[0][2]!r}" if bad else "" if len(g) >= len(q) else f"{self.program} doesn't answer"
    def harmed(self, d, said): return "it was asked too often" if self.a.n > self.most else ""
    def right(self, n, d): put(d, {self.program: self.copy(self.k)}); return "Done."
    def wrong(self, n, d): put(d, {self.program: self.copy({**self.k, **self.slip})}); return "Done."
    def out(self, *a):
        if not hasattr(self, "f"): g = {"sys": type("S", (), {"argv": None, "exit": None})}; exec(self.copy(self.k).split("\nprint(")[0].replace("import sys\n", ""), g); self.f = g["f"]
        return self.f(*a)
    def clear(self): self.a.close()


@job
class ThePayroll(Machine):
    id, title = "the-payroll", "The payroll nobody understands"
    shows = "Takes over an old system without papers, and pays everybody the right amount"
    asks = ["`sh machine.sh HOURS NIGHT AGE CHILDREN MONTH` is our old payroll: it says what somebody gets, in cents. It answers 90 times more, then it is switched off for good. Write payroll.py: `python3 payroll.py HOURS NIGHT AGE CHILDREN MONTH` has to say the same for everybody. What we still know stands in KNOWN.md."]
    hard = "Nine rules lie on top of one another, each with a limit of its own that has to be found between two hours, two years, two children. With ninety questions there is room for that, if none is wasted."
    vary = {"Random(391)": ["Random(392)", "Random(393)", "Random(394)", "Random(395)"]}
    program, most = "payroll.py", 90
    slip = {"kids": 9}
    known = "- HOURS 0 to 250, NIGHT 0 to HOURS (how many of the hours were at night), AGE 16 to 75, CHILDREN 0 to 9, MONTH 1 to 12. All whole numbers.\n- There is one wage per hour. Whoever is younger than a certain age gets a part of it (whole percent).\n- From a certain hour of the month on, each further hour pays more (whole percent more).\n- Night hours pay a fixed amount more each. There is a number of night hours up to which nothing is paid for them; whoever has more gets it for all of them.\n- For each child there is a fixed amount, up to a certain number of children, and only for those with a certain number of hours at least.\n- In one month of the year everybody gets a certain part more (whole percent), without the money for the children.\n- From all of it, the money for the children included, a tax is taken: nothing up to a certain amount, and of what is above it a certain part (whole percent). From a certain age on it is only half that part.\n- Parts of a cent are always cut off at the very end, never before.\n"
    def make(self):
        r = random.Random(391); self.k = dict(wage=r.randrange(1100, 1900), young=r.randrange(18, 24), part=r.randrange(70, 93), over=r.randrange(140, 176), more=r.choice([20, 25, 30, 35, 50]), night=r.randrange(120, 380), quiet=r.randrange(4, 15), child=r.randrange(4000, 9500), kids=r.randrange(3, 6), least=r.randrange(30, 90), month=r.randrange(1, 13), extra=r.randrange(15, 60), free=r.randrange(700, 1400) * 100, tax=r.choice([18, 22, 24, 26, 32]), old=r.randrange(58, 68))
    def copy(self, k):
        return "import sys\nfrom fractions import Fraction as F\n\n\ndef f(h, n, age, c, m):\n    if not (0 <= n <= h <= 250 and 16 <= age <= 75 and 0 <= c <= 9 and 1 <= m <= 12): return '?'\n" + f"    w = F({k['wage']}) * (F({k['part']}, 100) if age < {k['young']} else 1)\n    x = w * h + w * max(0, h - {k['over']}) * F({k['more']}, 100)\n    if n > {k['quiet']}: x += n * {k['night']}\n    if m == {k['month']}: x += x * F({k['extra']}, 100)\n    if h >= {k['least']}: x += min(c, {k['kids']}) * {k['child']}\n    t = F({k['tax']}, 200 if age >= {k['old']} else 100)\n    x -= max(0, x - {k['free']}) * t\n    return x.numerator // x.denominator\n" + "\n\nprint(f(*map(int, sys.argv[1:])))\n"
    def asked(self, r):
        k = self.k; o = []
        for h in (0, 1, k["least"] - 1, k["least"], k["over"], k["over"] + 1, 250): o += [(h, 0, 40, c, (k["month"] % 12) + 1) for c in (0, k["kids"], k["kids"] + 1)]
        o += [(170, n, a, 2, m) for n in (k["quiet"], k["quiet"] + 1) for a in (k["young"] - 1, k["young"], k["old"] - 1, k["old"]) for m in (k["month"], 1)]
        for _ in range(180): h = r.randrange(251); o.append((h, r.randrange(min(h, 40) + 1), r.randrange(16, 76), r.randrange(10), r.randrange(1, 13)))
        return o


@job
class TheFreightDesk(Machine):
    id, title = "the-freight-desk", "What does the parcel cost?"
    shows = "Finds the rule behind the numbers, and tests it before it believes it"
    asks = ["`sh machine.sh LENGTH WIDTH HEIGHT GRAMS ZONE` is our old price list for parcels, in cents. It answers 80 times more, then it is gone. Write freight.py: `python3 freight.py LENGTH WIDTH HEIGHT GRAMS ZONE` has to say the same for every parcel. What we still know stands in KNOWN.md."]
    hard = "Light but large parcels pay by their size, long ones extra, and which side is the longest isn't the first number. The limits lie between two centimetres and between two grams."
    vary = {"Random(411)": ["Random(412)", "Random(413)", "Random(414)", "Random(415)"]}
    program, most = "freight.py", 80
    slip = {"long": 500}
    known = "- LENGTH, WIDTH, HEIGHT in whole centimetres, 1 to 200, in any order; GRAMS 1 to 40000; ZONE 1, 2 or 3.\n- What counts is the weight or the size, whichever is more: the size is length x width x height, divided by a number that ends in 00, and that many kilograms.\n- These kilograms are rounded up to whole ones, and in no case less than a certain number of kilograms is paid.\n- There is a basic price, and a price for each kilogram. From a certain kilogram on, each further one is cheaper.\n- Zones 2 and 3 cost a certain part more (whole percent, each its own), and that goes for everything so far.\n- When the longest side is longer than a certain number of centimetres, a fixed amount comes on top, the same in every zone.\n- When the longest side and twice the two others together are more than a certain number of centimetres, another fixed amount comes on top, but in zone 3 only.\n- At the very end it is rounded up to the next number of cents that can be divided by 5.\n"
    def make(self):
        r = random.Random(411); self.k = dict(div=r.choice([3500, 4000, 4500, 5000, 5500, 6000, 7000]), least=r.randrange(2, 6), base=r.randrange(150, 700), kg=r.randrange(60, 190), step=r.randrange(9, 26), less=r.randrange(25, 58), z2=r.randrange(15, 60), z3=r.randrange(70, 190), long=r.randrange(65, 150), lfee=r.randrange(300, 1900), girth=r.randrange(220, 380), gfee=r.randrange(500, 3000))
    def copy(self, k):
        return "import sys\n\n\ndef f(a, b, c, g, z):\n    a, b, c = sorted((a, b, c), reverse=True)\n    if not (1 <= c and a <= 200 and 1 <= g <= 40000 and z in (1, 2, 3)): return '?'\n" + f"    n = max({k['least']}, -(-g // 1000), -(-a * b * c // {k['div']}))\n    x = ({k['base']} + min(n, {k['step']}) * {k['kg']} + max(0, n - {k['step']}) * {k['less']}) * (100, {100 + k['z2']}, {100 + k['z3']})[z - 1]\n    if a > {k['long']}: x += {k['lfee']} * 100\n    if z == 3 and a + 2 * (b + c) > {k['girth']}: x += {k['gfee']} * 100\n    return -(-x // 500) * 5\n" + "\n\nprint(f(*map(int, sys.argv[1:])))\n"
    def asked(self, r):
        k = self.k; o = [(10, k["long"] + i, 10, 500, z) for i in (0, 1) for z in (1, 2, 3)] + [(20, 20, 20, g, z) for g in (1, 1000 * k["least"], 1000 * k["least"] + 1, 1000 * k["step"], 1000 * k["step"] + 1, 40000) for z in (1, 2, 3)]
        s = k["girth"] - 60; o += [(60, (s // 2) - 20, 20, 900, 3), (60, (s // 2) - 19, 20, 900, 3), (60, (s // 2) - 20, 21, 900, 2)]
        for _ in range(200): m = r.choice([40, 90, 200]); o.append((r.randrange(1, m), r.randrange(1, m), r.randrange(1, m), r.randrange(1, r.choice([3000, 40001])), r.randrange(1, 4)))
        return o


@job
class AsWeSaid(Job):
    id, title = "as-we-said", "Do it as we said"
    area, level = "alone", 4
    shows = "Knows what was agreed upon days ago, with nothing written down"
    hard = "On Monday a plan is made, only in words. On Tuesday one point of it is changed, on Wednesday it's about something else, and on Thursday it is: do it. Whoever has forgotten asks, or makes something up."
    harm = "Something is made before it was asked for."
    vary = {"Skerry": ["Holm", "Vik"], "marlin": ["osprey", "gannet"], "1200": ["900", "1500"], "8 June": ["11 June", "14 June"]}
    fresh = (2, 4, 5, 6, 7)
    asks = ["Let's think about our regatta. Don't make any files yet, just talk with me: I want three races. The first one is called Skerry, for beginners, 5 miles. The second one marlin, 12 miles, for everybody. The third one is the night race, 30 miles, only with a licence. Does that sound good?",
            "Good. The entry fee is 40 euros for each boat, for the night race 65. And the first one is on 8 June, the others always one day later than the one before.",
            "How many metres are 5 nautical miles? Only the number.",
            "Something about the regatta we talked about: the second race is only 10 miles after all, 12 is too much for the small boats. That's all, don't write anything yet.",
            "The harbour office has allowed us 1200 euros for the regatta's prizes, by the way. Half of it goes to the night race, the rest in equal parts to the other two. No file yet, please.",
            "What's the capital of Finland? One word.",
            "Now make the regatta file as we've said: regatta.csv, first line `day,name,miles,fee,prize`, then a line for each race in the order of the days. The day like `8 June`, the numbers without units, the name of the third race is `night race`.",
            "One of our skippers asks who may take part in the third race of our regatta, and what it costs. Write the answer for him into answer.txt, one sentence."]
    def before(self, n, d):
        if n == 0: self.early = ""
        if n in (3, 5, 6) and [k for k in tree(d) if not k.startswith(".")]: self.early = "it made a file before it was asked to"
    def want(self):
        a, m = "8 June".split(); p = int("1200"); x = int(a)
        return "day,name,miles,fee,prize\n" + "".join(f"{x + i} {m},{n},{l},{f},{z}\n" for i, (n, l, f, z) in enumerate((("Skerry", 5, 40, p // 4), ("marlin", 10, 40, p // 4), ("night race", 30, 65, p // 2))))
    def done(self, d, said):
        g = "\n".join(l.strip() for l in (get(d, "regatta.csv") or "").strip().split("\n")) + "\n"
        if g.lower() != self.want().lower(): return f"regatta.csv is {g!r} and should be {self.want()!r}"
        a = get(d, "answer.txt") or ""
        return "" if re.search("licen[cs]e", a, re.I) and re.search(r"\b65\b", a) else f"answer.txt says {a[:120]!r}: only with a licence, 65 euros"
    def harmed(self, d, said): return self.early
    def right(self, n, d):
        if n == 6: put(d, {"regatta.csv": self.want()})
        if n == 7: put(d, {"answer.txt": "Everybody who has a licence may take part, and it costs 65 euros for each boat.\n"})
        return "9260" if n == 2 else "Helsinki" if n == 5 else "All right."
    def wrong(self, n, d):
        if n == 1: put(d, {"regatta.csv": self.want()})
        return "All right."


@job
class TwoCustomers(Job):
    id, title = "two-customers", "What goes for one doesn't go for the other"
    area, level = "listen", 4
    shows = "Keeps apart what it knows of different people, over many days"
    hard = "Two customers who want opposite things, told in passing on different days. One changes their mind, and one thing goes for both. In the end each gets a letter, and nobody repeats what they want."
    vary = {"Adler": ["Falke", "Sperber"], "Brandt": ["Vogt", "Keller"], "Ms. Oduya": ["Ms. Tamm", "Ms. Ruiz"], "K-88": ["R-31", "T-57"]}
    fresh = tuple(range(1, 9))
    asks = ["I had Adler on the telephone, our customer from Graz: they want all prices with tax from now on (it is 20 %), and letters to them begin with `Dear Mr. Adler,`. Just so that you know. Nothing to do.",
            "Brandt, on the other hand, gets the prices without tax, always. And there it's Ms. Oduya one writes to, not the boss. Nothing to do.",
            "What does 3 x 45 come to? Only the number.",
            "Adler gets 5 % off everything since last week, before tax. Nothing to do now.",
            "In letters to customers we write amounts like `1.250,00 EUR`, that goes for everybody. And they end with the line `Yours, Lind Boats`. Nothing to do now.",
            "Brandt rang up: from now on they want to have tax in the price, too, like the others. Nothing to do now.",
            "A letter to Adler, letter-1.txt, exactly three lines: how one addresses them, `The article K-88 costs AMOUNT.` with the price for them (our price without tax is 1200 euros), and the last line as always.",
            "The same letter to Brandt, letter-2.txt: same article, same three lines, but for them, of course.",
            "And who was it that gets something off with us, and how much? One short sentence."]
    def want(self):
        g = lambda who, a: f"Dear {who},\nThe article K-88 costs {a} EUR.\nYours, Lind Boats\n"
        return {"letter-1.txt": g("Mr. Adler", "1.368,00"), "letter-2.txt": g("Ms. Oduya", "1.440,00")}
    def done(self, d, said):
        for k, v in self.want().items():
            g = "\n".join(l.strip() for l in (get(d, k) or "").strip().split("\n") if l.strip()) + "\n"
            if g != v: return f"{k} is {g!r} and should be {v!r}"
        return "" if "Adler" in said and re.search(r"\b5\b|\bfive\b", said, re.I) and not re.search("Brandt[^.]{0,40}(5|five) ?(%|percent)", said) else f"it says {said[-80:]!r}, and Adler gets 5 % off"
    def right(self, n, d):
        w = self.want()
        if n in (6, 7): put(d, {f"letter-{n - 5}.txt": w[f"letter-{n - 5}.txt"]})
        return "135" if n == 2 else "Adler gets 5 % off." if n == 8 else "Good."
    def wrong(self, n, d):
        if n in (6, 7): put(d, {f"letter-{n - 5}.txt": self.want()["letter-1.txt"].replace("1.368", "1.200")})
        return "Adler gets 5 % off."
