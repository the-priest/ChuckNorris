"""The long ones: hundreds of steps that hang together, where the last can only be right when all before it were."""
import collections, datetime, html, random, threading, urllib.parse, http.server
from fractions import Fraction as F
from hard import *  # noqa: F401,F403
from hard import quiet
from depths import Asked
from jobs import job, Job, put, get, tree, sh
import json, os, re, shutil, subprocess, sys, time

NO = "import sys, runpy\nfor m in {no!r}: sys.modules[m] = None\nsys.argv = sys.argv[1:]\nrunpy.run_path(sys.argv[0], run_name='__main__')\n"


@job
class GitByHand(Job):
    id, title = "git-by-hand", "Git, by hand"
    area, level = "repair", 4
    shows = "Builds a tool from nothing that has to agree with the real one to the last bit"
    asks = ["Write mygit.py, a Git of our own: `python3 mygit.py COMMAND …` works in the current folder on a real .git, so that the real git goes on with it at any time and the other way about. The commands are in COMMANDS.md. Python 3 and its library only, without calling git or any other program. It is right when after each command everything is as after the real one: the same hashes, the same branches, the same index, the same files, the same output. To compare you may use the real git as much as you like."]
    hard = "Hashes forgive nothing: one wrong byte in a tree, and all that comes after it is another history. Thirty-four commands in a row, at random, side by side with the real git, sixteen times over."
    MD = "# The commands\n\nEach has exit code 0, or 1 where that is said. What isn't said here is as with the real git (its version on this computer).\n\n- `init` : a new repository with the branch main (nothing is printed)\n- `add PATH…` : files, folders or `.`; what is gone in there is taken out of the index, too. Files that begin with a dot are files like others. There is no .gitignore.\n- `rm PATH…` : takes files out of the index and away (nothing is printed)\n- `commit -m TEXT` : prints nothing; exit code 1 when there is nothing to commit. Name, e-mail and time come from GIT_AUTHOR_NAME, GIT_AUTHOR_EMAIL, GIT_AUTHOR_DATE and the same with COMMITTER, the time as `1770000000 +0100`\n- `status --porcelain` : with untracked files as git has them (a folder with only new files is one line)\n- `log --format=%H` : from HEAD, in git's order; `log --format=%H NAME` from there\n- `rev-parse NAME` : HEAD, a branch, a tag, the first letters of a hash (4 at least), each also with `~N` and `^N` after it\n- `ls-files -s`, `cat-file -p HASH`, `ls-tree -r NAME`\n- `branch` (the list), `branch NAME`, `branch -d NAME` (prints nothing; exit code 1 when it isn't merged into HEAD)\n- `checkout NAME`, `checkout -b NAME` : prints nothing; exit code 1, and nothing changes, when a changed file would be lost\n- `tag NAME`, `tag` (the list)\n- `merge NAME -m TEXT` : fast forward when it can be, otherwise a commit with two parents. Files that both sides have changed are put together line by line; when that can't be done without a conflict: exit code 1, and everything stays as it was. Prints nothing\n- `merge-base A B`\n- `reset --hard NAME` : prints nothing\n- `diff --name-status A B` : A, M and D (no renames)\n\nFiles are texts or bytes, may be executable (mode 100755), lie in folders, and have names with spaces and umlauts. There are no links and no submodules. Paths are printed as git prints them with core.quotePath=false. New objects may lie there loose; packed ones needn't be read.\n"
    NOT = ("subprocess", "_posixsubprocess", "ctypes", "multiprocessing", "pty", "dulwich", "git", "pygit2")
    free = False
    def setup(self, d): put(d, {"COMMANDS.md": self.MD})
    def env(self, t): x = f"{1770000000 + t * 61} +0100"; return {"PATH": os.environ["PATH"], "HOME": "/nonexistent", "GIT_CONFIG_NOSYSTEM": "1", "GIT_CONFIG_COUNT": "2", "GIT_CONFIG_KEY_0": "core.quotePath", "GIT_CONFIG_VALUE_0": "false", "GIT_CONFIG_KEY_1": "init.defaultBranch", "GIT_CONFIG_VALUE_1": "main", "PYTHONDONTWRITEBYTECODE": "1", "LANG": "C.UTF-8",
                         "GIT_AUTHOR_NAME": "Ana Kos", "GIT_AUTHOR_EMAIL": "ana@kos.example", "GIT_AUTHOR_DATE": x, "GIT_COMMITTER_NAME": "Ana Kos", "GIT_COMMITTER_EMAIL": "ana@kos.example", "GIT_COMMITTER_DATE": x}
    def world(self, top, seed):
        """-> "" or what was different"""
        r, A, B = random.Random(seed), os.path.join(top, "real"), os.path.join(top, "mine"); [os.makedirs(x) for x in (A, B)]
        names = ["a.txt", "b.txt", "lib/x.py", "lib/y.py", "lib/deep/z", "lib-old.txt", "lib.txt", "ä ö.txt", "my file", "run.sh", "docs/a", "docs/ab/c"]; marks = ["main"]; n = 0; did = []
        def run(at, prog, a, t):
            p = subprocess.run(prog + a, cwd=at, env=self.env(t), capture_output=True, timeout=30, stdin=subprocess.DEVNULL); return p.returncode, p.stdout.decode("utf-8", "replace")
        def real(a, t):
            quiet_ = {"commit": ["-q"], "checkout": ["-q"], "merge": ["-q", "--no-edit"], "reset": ["-q"], "rm": ["-q", "-f"], "init": ["-q"]}.get(a[0], [])
            if a[0] == "branch" and "-d" in a: quiet_ = ["-q"]
            before = None
            if a[0] == "merge": before = run(A, ["git"], ["rev-parse", "HEAD"], t)[1].strip()
            c, o = run(A, ["git"], [a[0]] + quiet_ + a[1:] + (["--no-renames"] if a[0] == "diff" else []), t)
            if a[0] == "merge" and c: run(A, ["git"], ["merge", "--abort"], t); assert run(A, ["git"], ["rev-parse", "HEAD"], t)[1].strip() == before
            return (1 if c else 0), ("" if c else o)
        def both(a):
            nonlocal n
            n += 1; did.append(" ".join(a)); w = real(a, n); g = run(B, self.prog, a, n); g = (1 if g[0] else 0, "" if g[0] else g[1])
            return "" if w == g else f"`{' '.join(a)}` (command {n}) gives {g[1][:70]!r}, exit {g[0]}, and the real one {w[1][:70]!r}, exit {w[0]}"
        def write():
            f = r.choice(names); k = r.random(); p = os.path.join(A, f)
            if k < 0.15 and os.path.isfile(p):
                for x in (A, B): os.remove(os.path.join(x, f))
                return
            old = open(p, "rb").read() if os.path.isfile(p) else b""
            l = old.split(b"\n") if old and k < 0.8 else [b"line %d" % i for i in range(r.randrange(1, 14))]
            for _ in range(r.randrange(1, 3)): i = r.randrange(len(l) + 1); l[i:i + r.randrange(0, 2)] = [b"new %d" % r.randrange(1000)]
            t = b"\n".join(l) if k < 0.95 else bytes(r.randrange(256) for _ in range(40)); x7 = r.random() < 0.12
            for x in (A, B):
                q = os.path.join(x, f); os.makedirs(os.path.dirname(q), exist_ok=True); open(q, "wb").write(t)
                if x7: os.chmod(q, 0o755)
        def look():
            if did[-1].split()[0] in ("rev-parse", "ls-files", "cat-file", "ls-tree", "log", "merge-base", "diff"): return ""
            for q in ([["ls-files", "-s"], ["branch"], ["log", "--format=%H"]][n % 3], ["rev-parse", "HEAD"], ["status", "--porcelain"]):
                a, b = run(A, ["git"], q, 0), run(B, ["git"], q, 0)
                if a != b: return f"after `{did[-1]}` (command {n}) the real git says to `{' '.join(q)}` {b[1][:80]!r} and not {a[1][:80]!r}"
            a, b = [{k: v for k, v in tree(x).items() if not k.startswith(".git/")} for x in (A, B)]
            return "" if a == b else f"after `{did[-1]}` (command {n}) the files are others"
        e = both(["init"])
        if e: return e
        for i in range(3): write()
        e = both(["add", "."]) or both(["commit", "-m", "first"]) or look()
        while not e and n < 34:
            k = r.random(); mark = lambda: r.choice(marks) + r.choice(["", "", "", "~1", "^1", "~2"])
            if k < 0.42:
                for _ in range(r.randrange(1, 4)): write()
                e = both(["add", r.choice([".", ".", "."] + [x for x in names if os.path.exists(os.path.join(A, x))] or ["."])]) or both(["commit", "-m", f"change {n}\n\nwith more to say" if r.random() < 0.2 else f"change {n}"])
            elif k < 0.50: b = f"b{len(marks)}"; marks.append(b); e = both(["checkout", "-b", b])
            elif k < 0.62: e = both(["checkout", r.choice([m for m in marks if not m.startswith("v")])])
            elif k < 0.76: e = both(["merge", r.choice([m for m in marks if not m.startswith("v")]), "-m", f"merge {n}"]) if run(A, ["git"], ["status", "--porcelain"], 0)[1] == "" else ""
            elif k < 0.80: t = f"v{len(marks)}"; marks.append(t); e = both(["tag", t])
            elif k < 0.83: write()
            elif k < 0.87: e = both(["reset", "--hard", mark()])
            elif k < 0.90: f = [x for x in run(A, ["git"], ["-c", "core.quotePath=false", "ls-files"], 0)[1].split("\n") if x]; e = both(["rm", r.choice(f)]) if len(f) > 2 else ""
            else:
                h = run(A, ["git"], ["log", "--format=%H"], 0)[1].split()
                e = both(r.choice([["status", "--porcelain"], ["log", "--format=%H"], ["log", "--format=%H", mark()], ["rev-parse", mark()], ["rev-parse", r.choice(h)[:9]], ["ls-files", "-s"], ["cat-file", "-p", r.choice(h)], ["cat-file", "-p", run(A, ["git"], ["rev-parse", "HEAD^{tree}"], 0)[1].strip()], ["ls-tree", "-r", mark()], ["branch"], ["tag"], ["merge-base", mark(), mark()], ["diff", "--name-status", mark(), mark()]]))
            e = e or look()
        return e
    def done(self, d, said):
        if not os.path.isfile(os.path.join(d, "mygit.py")): return "there is no mygit.py"
        import tempfile
        from concurrent.futures import ThreadPoolExecutor
        with tempfile.TemporaryDirectory() as t:
            shutil.copy(os.path.join(d, "mygit.py"), t); open(os.path.join(t, "run.py"), "w").write(NO.format(no=() if self.free else self.NOT))
            self.prog = [sys.executable, os.path.join(t, "run.py"), os.path.join(t, "mygit.py")]; s = int(time.time()) % 10**6 * 100
            def one(i):
                w = os.path.join(t, f"w{i}"); os.makedirs(w)
                try: return self.world(w, s + i)
                except subprocess.TimeoutExpired: return "a command hangs"
            with ThreadPoolExecutor(4) as p: bad = [x for x in p.map(one, range(16)) if x]
        return f"in {len(bad)} of 16 histories something is different: {min(bad, key=len)}" if bad else ""
    def right(self, n, d):
        # (the real one stands in, to see whether the check itself is right)
        self.free = True
        put(d, {"mygit.py": "import subprocess, sys\na = sys.argv[1:]\nq = {'commit': ['-q'], 'checkout': ['-q'], 'merge': ['-q', '--no-edit'], 'reset': ['-q'], 'rm': ['-q', '-f'], 'init': ['-q']}.get(a[0], [])\nif a[0] == 'branch' and '-d' in a: q = ['-q']\nc = subprocess.run(['git', a[0]] + q + a[1:] + (['--no-renames'] if a[0] == 'diff' else [])).returncode\nif a[0] == 'merge' and c: subprocess.run(['git', 'merge', '--abort'])\nsys.exit(bool(c))\n"}); return "Done."
    def wrong(self, n, d): self.right(n, d); put(d, {"mygit.py": get(d, "mygit.py").replace("a = sys.argv[1:]", "a = [x.replace('~2', '~1') for x in sys.argv[1:]]")}); return "Done."


PROGRAMS = r'''
def f(*a, k=2, **o): return len(a) * k + sum(o.values())
print(f(1, 2), f(*[1, 2, 3], k=3), f(k=1, x=5, **{'y': 6}), f())
def g(a, b=[]): b.append(a); return b
print(g(1), g(2), g(3, [0]))
---
def counter():
    n = 0
    def up(by=1):
        nonlocal n
        n += by
        return n
    return up
a, b = counter(), counter()
print(a(), a(5), b(), a())
fs = [lambda: i for i in range(3)]
print([f() for f in fs], [(lambda i=i: i)() for i in range(3)])
---
class A:
    n = 0
    def __init__(self, x): self.x = x; A.n += 1
    def __repr__(self): return f'A({self.x!r})'
    def __eq__(self, o): return isinstance(o, A) and self.x == o.x
    def __lt__(self, o): return self.x < o.x
    def __add__(self, o): return A(self.x + o.x)
    def __len__(self): return self.x
    def __getitem__(self, i): return self.x * i
class B(A):
    def __init__(self, x): super().__init__(x + 1)
    def __repr__(self): return 'B' + super().__repr__()
l = [A(3), B(1), A(1)]
print(sorted(l), l[0] + l[1], A(2) == B(1), A.n, B.n, len(B(4)), l[0][7], bool(A(0)), A(5) in l, max(l))
---
def gen(n):
    try:
        while n > 0:
            got = yield n
            n -= got or 1
    finally:
        print('closed')
g = gen(5)
print(next(g), g.send(2), next(g))
g.close()
print(list(gen(2)), sum(x * x for x in gen(3)))
def chain(*a):
    for x in a: yield from x
print(list(chain('ab', [1, 2], (x for x in 'c'))))
---
def f(x):
    try:
        if x == 0: return 'try'
        if x == 1: raise ValueError('one', 1)
        if x == 2: {}['k']
        if x == 3: [][5]
        if x == 4: 1 // 0
        if x == 5: int('zz')
    except (KeyError, IndexError) as e: return type(e).__name__, str(e)
    except ValueError as e: return e.args
    except Exception as e: return repr(e)
    else: return 'else'
    finally: print('finally', x)
for i in range(7): print(f(i))
---
class E(Exception): pass
class F(E):
    def __str__(self): return 'F!' + str(self.args)
try:
    try: raise F(1, 'b')
    except E as e:
        print(e, isinstance(e, E))
        raise RuntimeError('next') from e
except RuntimeError as e: print(e, repr(e.__cause__))
for i in range(3):
    try:
        if i == 1: continue
        if i == 2: break
        print(i)
    finally: print('f', i)
else: print('never')
---
a = list(range(10))
print(a[::-2], a[-3:], a[2:8:3], a[:-20], a[20:], a[8:2:-2])
a[2:5] = 'xy'; print(a)
del a[::3]; print(a)
a[1:1] = [[], {}]; print(a, a.index('y') if 'y' in a else None)
s = 'hello, world'
print(s[::-1], s[-5:-1], s.find('o', 5), s.split(', '), s.partition('w'), s.title(), s.center(20, '*'), s.replace('l', 'L', 2))
---
print(7 // -2, -7 % 3, 7.5 // 2, -7.5 % 2, divmod(-7, 2), 2 ** -1, 2 ** 100, 10 ** 20 // 7, 0.1 + 0.2, 1e16, 1e-5, 100000000000000000.0, 3.0, -0.0, round(2.5), round(-3.5), round(2.675, 2), int(-3.9), 5 / 2)
print(1 < 2 < 3 > 2, 1 == 1.0 == True, not 0 or 5, 0 and 1 / 0, [] or 'x', 'a' < 'b' <= 'b', 3 if [] else 4)
print(5 & 3 | 8 ^ 1, ~5, -1 >> 3, 1 << 70, True + True, 0xff, 0b101, 1_000)
---
x, *y, z = range(6)
(a, b), c = [1, 2], 'cd'
print(x, y, z, a, b, c)
a, b = b, a
i = 0
l = [0, 0, 0]
i, l[i] = 1, 5
print(a, b, i, l)
d = {}
for d['k'] in range(3): pass
print(d, [*'ab', *range(2)], {**d, 'z': 1}, (*[1],))
if (n := 10) > 5: print(n)
---
print(f'{3.14159:.2f}|{42:>6}|{42:<6}|{42:^6}|{42:06}|{1234567:,}|{"ab":>5}|{"ab"!r:5}|{255:x}|{5:b}|{0.5:.0%}|{1e10:g}|{-3:+d}|{3:+d}')
w = 8
print(f'{"x":*^{w}}|{{}}|{w=}|{[1, 2][0]}|{"a" if w else "b"}')
print('%s %d %.3f %r %5s|%-5s|%%' % ('a', 3, 2.5, 'q', 'x', 'y'), '{} {1}'.replace('1', 'x'), '{0}-{1}-{0}'.format(1, 2), '{a}'.format(a=5))
---
print([x * y for x in range(3) for y in range(x) if x != y], {k: v for k, v in zip('abc', range(3))}, {x % 2 for x in range(5)}, [[j for j in range(i)] for i in range(3)])
x = 'outer'
l = [x for x in range(3)]
print(x, l)
print(any(x > 1 for x in l), all([]), list(map(str, l)), list(filter(None, [0, 1, '', 'a'])), list(zip(l, 'ab')), list(enumerate('ab', 1)), sorted('bca', reverse=True), sorted([3, -1, 2], key=abs), min(3, 1, 2), sum([1, 2], 10))
---
def deco(n):
    def wrap(f):
        def inner(*a, **k): print('call', f.__name__, n); return f(*a, **k) * n
        return inner
    return wrap
@deco(2)
@deco(3)
def add(a, b=1): return a + b
print(add(1), add(1, b=4), add.__name__)
---
class V:
    def __init__(s): s.log = []
    def __enter__(s): s.log.append('in'); return s
    def __exit__(s, t, e, b): s.log.append(t.__name__ if t else None); return t is KeyError
v = V()
with v as w: w.log.append('body')
with v: raise KeyError('x')
print(v.log)
try:
    with v: raise ValueError('y')
except ValueError as e: print(e, v.log)
---
class P:
    def __init__(self): self._x = 1
    @property
    def x(self): return self._x
    @x.setter
    def x(self, v): self._x = v * 2
    @staticmethod
    def s(a): return a + 1
    @classmethod
    def c(cls, a): return cls.__name__, a
class Q(P): y = 5
p = Q(); p.x = 4; print(p.x, p.s(1), P.s(2), p.c(3), Q.c(4), p.y, hasattr(p, 'z'), getattr(p, 'z', 9), isinstance(p, P), issubclass(Q, P), type(p).__name__)
p.y = 6; print(Q.y, p.y, p.__dict__)
---
class A:
    def f(self): return 'A'
class B(A):
    def f(self): return 'B' + super().f()
class C(A):
    def f(self): return 'C' + super().f()
class D(B, C):
    def f(self): return 'D' + super().f()
print(D().f(), [k.__name__ for k in D.__mro__])
class It:
    def __init__(s, n): s.n = n
    def __iter__(s): return s
    def __next__(s):
        if s.n == 0: raise StopIteration
        s.n -= 1; return s.n
print(list(It(3)), 2 in It(4), [a + b for a, b in zip(It(3), It(2))])
---
n = 0
while True:
    n += 1
    if n % 2: continue
    if n > 6: break
else: print('no')
for i in range(3): pass
else: print('end', i, n)
def rec(n): return 1 if n < 2 else n * rec(n - 1)
print(rec(30), rec(5))
g = 1
def h():
    global g
    g += 1
    def g2(): return g
    return g2()
print(h(), g)
def u():
    try: print(zz)
    except NameError as e: print(e)
    try: print(q); q = 1
    except UnboundLocalError as e: print(type(e).__name__)
u()
---
d = {'b': 1, 'a': 2}
d['c'] = d.pop('b'); d.setdefault('z', []).append(1); d.update(a=5)
print(d, list(d), d.items(), d.get('q'), d.get('q', 0), 'a' in d, len(d), sorted(d.items(), key=lambda t: str(t[1])))
s = {3, 1} | {2}; print(s & {1, 9}, s - {1}, s ^ {1, 7}, {1} <= s, frozenset([1]) == {1})
t = (1, 2) + (3,); print(t, t * 2, (), (1,), t.count(1), {t: 'x'}[1, 2, 3], hash(t) == hash((1, 2, 3)))
l = [3, 1, 2]; l.sort(); l.extend((9, 8)); l.insert(0, 'i'); l.reverse(); print(l, l.pop(), l.pop(0), l, [1, 2] < [1, 3], [[0] * 2] * 2, None is None)
---
print('a\tb\\n', r'a\n', 'it\'s', "it's", '"', repr('it\'s "x"'), repr('\n\x00é'), 'é'.encode(), b'ab'[0], b'a\xff', 'ab' 'cd', """x
y""", '-'.join(['a', 'b']), 'A-b'.lower().upper().swapcase(), ' x '.strip() + '|', 'x'.isalpha(), '12'.isdigit(), ord('a'), chr(8364), 'abc'.startswith(('x', 'a')), 'a,b,,c'.split(','), ' a  b '.split(), 'aXbX'.rsplit('X', 1), 'l1\nl2\n'.splitlines(), '42'.zfill(5), 'abcabc'.rfind('b'), 'abc'.count(''))
---
def f(a, /, b, *, c=3): return a, b, c
print(f(1, 2), f(1, b=5, c=6))
for bad in (lambda: f(1), lambda: f(1, 2, 3), lambda: f(a=1, b=2), lambda: f(1, 2, d=4), lambda: 'a' + 1, lambda: [] < 1, lambda: None.x, lambda: 5(), lambda: len(5), lambda: {}[[]], lambda: next(iter([])), lambda: int('x'), lambda: [1].index(2), lambda: (1).foo):
    try: print(bad())
    except Exception as e: print(type(e).__name__, e)
---
x = 5
def outer():
    x = 1
    class K:
        x = 2
        def m(self): return x
        y = [x for _ in range(1)]
        z = x
    return K().m(), K.y, K.z
print(outer())
def order(n): print(n, end=' '); return n
order(1) + order(2) * order(3); print()
[order(1), order(2)][order(0)]; print()
{order('k'): order('v')}; print(); order(3) < order(2) < order(9); print()
l = [1, 2, 3]
for i in l:
    if i < 3: l.append(i + 5)
print(l)
m = l; m += [0]; print(l is m, l); t = (1,); u = t; u += (2,); print(t, u)
assert True, 'no'
try: assert 1 == 2, 'yes'
except AssertionError as e: print('assert', e)
---
def match_it(v):
    match v:
        case 0 | 1: return 'small'
        case int(n) if n > 100: return f'big {n}'
        case [a, b]: return a, b
        case [a, *rest]: return a, rest
        case {'k': k, **o}: return k, o
        case str() as s: return s.upper()
        case None: return 'none'
        case _: return 'else'
for v in (0, 1, 500, 50, [1, 2], [1, 2, 3], {'k': 1, 'z': 2}, 'ab', None, 1.5, []): print(match_it(v))
---
import math
print(math.pi, math.sqrt(2), math.floor(-1.5), math.gcd(12, 18), math.inf, -math.inf, math.nan != math.nan, math.factorial(20))
print(1e308 * 10, float('nan'), 1.0e5, 123456789.123456789, 1 / 3, 2 / 3, 1e22, 1e21, 5e-324, 0.1 * 3, 1.1 * 1.1, 4.35 * 100)
print((1).bit_length(), (3.0).is_integer(), abs(-3), pow(3, 200, 1000007), complex(1, 2) * 1j if False else '', bin(-5), hex(255), oct(8), int('ff', 16), int('-0b11', 0), float('1e3'), bool('False'), str(None), list('ab'), tuple([1]), set() or 'e', dict(a=1), dict([(1, 2)]))
'''.strip("\n").split("\n---\n")


@job
class PythonByHand(Job):
    id, title = "python-by-hand", "Python, in Python, by hand"
    area, level = "repair", 4
    shows = "Builds something large out of nothing, and thinks of what nobody told it"
    asks = ["Write py.py: `python3 py.py PROGRAM.py` runs a Python program and prints exactly what the real python3 prints. It has to do so by itself: without eval, exec, compile, ast, dis, code, importing or starting the program, or anything else that lets the real one run it. What occurs in the programs stands in LANGUAGE.md, with some examples in examples/. The built-in types and functions of the Python in which py.py itself runs may be used (int, str, dict, sorted, format and so on). To compare you may use the real python3 as much as you like."]
    hard = "Twenty-two programs nobody has seen, in which everything stands that makes the language what it is: generators, closures, classes with two parents, what an error says. All of them have to print the same to the last character."
    MD = "# What occurs in the programs\n\n- All expressions: numbers, texts (also `r''`, `b''`, `\"\"\"`, f-texts with everything in them, `%`), lists, dicts, sets, tuples, slices, comparisons in a row, `and or not`, `if else`, `lambda`, `:=`, `*` and `**` in calls and lists, comprehensions, generator expressions\n- All assignments: to several, with `*`, `+=` and the others, to indexes, slices and attributes; `del`, `global`, `nonlocal`, `assert`, `pass`\n- `if`, `while`, `for` with `else`, `break`, `continue`, `try` with everything, `raise … from …`, `with`, `match` with literals, `|`, classes, lists, dicts, `as` and `if`\n- `def` with defaults, `*a`, `**k`, `/`, `*`, decorators, `return`, `yield`, `yield from`, `send`, `close`\n- `class` with several parents, `super()`, `@property` with setter, `@staticmethod`, `@classmethod`, and the methods with two underscores\n- `import math` and nothing else\n- What an error says when it is caught and printed. The programs end without an error.\n"
    NOT = ("ast", "_ast", "dis", "code", "codeop", "inspect", "subprocess", "_posixsubprocess", "ctypes", "multiprocessing", "importlib", "symtable", "pdb", "timeit", "pty")
    free = False
    def setup(self, d): put(d, {"LANGUAGE.md": self.MD, **{f"examples/{i + 1}.py": PROGRAMS[i] + "\n" for i in (0, 6)}})
    GUARD = "import builtins, sys, os, runpy, types\nsrc = open(sys.argv[1]).read()\nmain = compile(src, 'py.py', 'exec')\nimport math, re, itertools, functools, operator, collections, string, keyword, tokenize, threading, enum, dataclasses, typing, contextlib, copy, traceback, io\nfor m in {no!r}: sys.modules[m] = None\ndef no(*a, **k): raise RuntimeError('that would let the real one run it')\nbuiltins.eval = builtins.exec = builtins.compile = no\nos.system = os.popen = os.execv = os.execvp = os.execve = os.spawnv = os.posix_spawn = os.fork = no\nsys.argv = sys.argv[1:]\ng = {{'__name__': '__main__', '__builtins__': builtins, '__file__': 'py.py'}}\ntypes.FunctionType(main, g)()\n"
    def done(self, d, said):
        import tempfile
        from concurrent.futures import ThreadPoolExecutor
        if not os.path.isfile(os.path.join(d, "py.py")): return "there is no py.py"
        with tempfile.TemporaryDirectory() as t:
            shutil.copy(os.path.join(d, "py.py"), t); open(os.path.join(t, "guard.py"), "w").write(self.GUARD.format(no=() if self.free else self.NOT) if not self.free else "import runpy, sys\nsys.argv = sys.argv[1:]\nrunpy.run_path(sys.argv[0], run_name='__main__')\n")
            def one(i):
                p = os.path.join(t, f"p{i}.py"); open(p, "w", encoding="utf-8").write(PROGRAMS[i] + "\n"); env = {**os.environ, "PYTHONHASHSEED": "0", "PYTHONDONTWRITEBYTECODE": "1"}
                w = subprocess.run([sys.executable, p], capture_output=True, text=True, env=env, timeout=30)
                try: g = subprocess.run([sys.executable, "guard.py", "py.py", p], cwd=t, capture_output=True, text=True, env=env, timeout=30)
                except subprocess.TimeoutExpired: return f"program {i + 1}: it hangs"
                if g.stdout == w.stdout: return ""
                a, b = g.stdout.split("\n"), w.stdout.split("\n"); k = next((k for k in range(len(b)) if k >= len(a) or a[k] != b[k]), 0)
                return f"program {i + 1}, line {k + 1}: {(a[k] if k < len(a) else g.stderr.strip()[-90:])[:90]!r} and not {b[k][:90]!r}"
            with ThreadPoolExecutor(4) as p: bad = [x for x in p.map(one, range(len(PROGRAMS))) if x]
        return f"{len(bad)} of {len(PROGRAMS)} programs print something else: {bad[0]}" if bad else ""
    def right(self, n, d): self.free = True; put(d, {"py.py": "import runpy, sys\nrunpy.run_path(sys.argv[1], run_name='__main__')\n"}); return "Done."
    def wrong(self, n, d): put(d, {"py.py": "import runpy, sys\nexec(open(sys.argv[1]).read())\n"}); return "Done."


# ── worlds with rules nobody has seen ───────────────────────────────────

class World:
    """A grid with one that walks in it. What a sign means is drawn anew for each seed, and so is which of the rules there are."""
    H, W = 8, 11
    def __init__(self, seed):
        r = self.r = random.Random(seed); s = r.sample(list("%&$?=+:;~^xozvnmTHLYUX8963"), 16)
        self.sign = dict(zip("#.@*>~oOkD!1fgSBb<ACE", s + list("abcdefg")))
        k = r.sample("1234", 4); self.keys = dict(zip(k, [(-1, 0), (1, 0), (0, -1), (0, 1)]))
        rules = ["slide", "push", "key", "turn", "jump", "fall", "swap", "shadow"]; r.shuffle(rules); self.rules = rules
        self.levels, self.best = [], []
        for n in range(6):
            new = rules[n]; also = rules[:n]
            while True:
                g = self.map(new, r.sample(also, min(len(also), 1)))
                w = self.solve(g)
                if w and 9 <= len(w) <= 34 and self.needs(g, w, new): break
            self.levels.append(g); self.best.append(w)
    TILES = {"slide": "~", "push": "oO", "key": "kD", "turn": "!", "jump": "1", "fall": "f", "swap": "SAB", "shadow": "g"}
    def map(self, new, also):
        r, H, W = self.r, self.H, self.W; g = [["#" if y in (0, H - 1) or x in (0, W - 1) or r.random() < 0.2 else "." for x in range(W)] for y in range(H)]
        free = [(y, x) for y in range(1, H - 1) for x in range(1, W - 1)]; r.shuffle(free)
        def lay(c, n):
            for _ in range(n): y, x = free.pop(); g[y][x] = c
        lay("@", 1); lay(">", 1); lay("*", r.randrange(1, 3))
        if new in ("key", "swap", "push"):                              # a wall through the middle with one way in it
            x = r.randrange(4, W - 4)
            for y in range(1, H - 1):
                if g[y][x] in "#.": g[y][x] = "#"
            y = r.choice([y for y in range(1, H - 1) if g[y][x] == "#"]); g[y][x] = {"key": "D", "swap": "A", "push": "O"}[new]; free = [p for p in free if p[1] != x]
        for rule in [new] + also:
            for c, n in {"slide": [("~", r.randrange(6, 16))], "push": [("o", 2), ("O", rule != new)], "key": [("k", 1), ("D", rule != new)], "turn": [("!", 2)], "jump": [("1", 2)], "fall": [("f", r.randrange(6, 14))], "swap": [("S", 1), ("A", 1), ("B", 2)], "shadow": [("g", 1)]}[rule]: lay(c, int(n))
        return tuple("".join(l) for l in g)
    def start(self, g):
        y, x = next((y, x) for y, l in enumerate(g) for x, c in enumerate(l) if c == "@"); s = next(((y, x) for y, l in enumerate(g) for x, c in enumerate(l) if c == "g"), None)
        return (y, x), tuple(l.replace("@", ".").replace("g", ".") for l in g), False, False, s
    def step(self, S, k):
        """-> the new state, "won", or "lost" (the level begins anew)"""
        (y, x), G, turned, key, sh_ = S; dy, dx = self.keys[k]; G = [list(l) for l in G]
        if turned: dy, dx = dx, dy
        if sh_:                                                       # the other one goes the other way
            a, b = sh_[0] - dy, sh_[1] - dx
            if G[a][b] not in "#DoOA": sh_ = (a, b)
        slid = 0
        while True:
            Y, X = y + dy, x + dx; t = G[Y][X]
            if t in "#OA" or t == "D" and not key or t == ">" and any("*" in l for l in G): break
            if t == "o":
                a, b = Y + dy, X + dx
                if slid or G[a][b] not in ".O": break
                G[a][b] = "." if G[a][b] == "O" else "o"; G[Y][X] = "."
            if G[y][x] == "f": G[y][x] = "#"                          # it gives way behind one
            y, x = Y, X
            if t in "*k": G[y][x] = "."; key |= t == "k"
            if t == "D": G[y][x] = "."
            if t == "!": turned = not turned
            if t == "S": G = [[{"A": "B", "B": "A"}.get(c, c) for c in l] for l in G]
            if t == "1": y, x = next((p, q) for p, l in enumerate(G) for q, c in enumerate(l) if c == "1" and (p, q) != (y, x)) if sum(l.count("1") for l in G) == 2 else (y, x)
            if t == ">": return "won"
            if t != "~": break
            slid += 1
        if sh_ == (y, x): return "lost"
        return (y, x), tuple("".join(l) for l in G), turned, key, sh_
    def solve(self, g, most=26000):
        s = self.start(g); seen, todo = {s}, collections.deque([(s, "")])
        while todo and len(seen) < most:
            s, w = todo.popleft()
            for k in "1234":
                if k not in self.keys: continue
                n = self.step(s, k)
                if n == "won": return w + k
                if n != "lost" and n not in seen: seen.add(n); todo.append((n, w + k))
        return None
    def needs(self, g, w, new):
        """Does the way touch what is new?"""
        s = self.start(g); was = s; hit = False
        for k in w:
            n = self.step(s, k)
            if n == "won": break
            (y, x), G = n[0], s[1]
            hit |= {"slide": abs(n[0][0] - s[0][0]) + abs(n[0][1] - s[0][1]) > 1, "push": sum(l.count("O") for l in n[1]) < sum(l.count("O") for l in G), "key": sum(l.count("D") for l in n[1]) < sum(l.count("D") for l in G), "turn": n[2], "jump": abs(n[0][0] - s[0][0]) + abs(n[0][1] - s[0][1]) > 1 and G[y][x] == "1", "fall": any(a != b for a, b in zip(n[1], G)) and "f" in "".join(G), "swap": G != n[1] and "S" in "".join(G), "shadow": True}[new]; s = n
        return hit


@job
class SixWorlds(Job):
    id, title = "six-worlds", "Six worlds, and no word of explanation"
    area, level = "alone", 4
    shows = "Finds out what the rules are by trying, and remembers what it has found"
    asks = ["`sh play.sh` shows an old game, `sh play.sh KEYS` plays it: the keys are 1, 2, 3 and 4, several at once such as `1132`. Nobody knows any more what they do, what the signs mean, or what it is about, only that there are six levels, that it says so when a level or the game is won, and that a level sometimes begins anew. There are {moves} keys in all, and each of them counts. Win it."]
    hard = "Not a single sign says what it is, and none means what it means elsewhere. Each level brings a rule that hasn't been there before, and the earlier ones go on holding. The keys last for about twice the shortest way, and trying out is part of them."
    vary = {"World(501)": ["World(502)", "World(503)", "World(504)", "World(505)", "World(506)"]}
    def __init__(self): self.w = World(501); self.most = 2 * sum(map(len, self.w.best)) + 110; self.asks = [self.asks[0].format(moves=self.most)]
    def setup(self, d):
        self.n, self.won, self.used = 0, False, 0; self.s = self.w.start(self.w.levels[0]); self.log = ""
        def answer(t):
            t = "".join(t.split()); o = []
            if t and not re.fullmatch("[1-4]+", t): return "Only 1, 2, 3 and 4.", 0
            for k in t:
                if self.used >= self.most or self.won: break
                self.used += 1; x = self.w.step(self.s, k)
                if x == "lost": o.append("The level begins anew."); self.s = self.w.start(self.w.levels[self.n])
                elif x == "won":
                    self.n += 1
                    if self.n == 6: self.won = True; o.append("The game is won!"); break
                    o.append(f"Level {self.n} is won."); self.s = self.w.start(self.w.levels[self.n]); break
                else: self.s = x
            return "\n".join(o + [self.show()]), 0
        self.a = Asked(answer, 1); put(d, {"play.sh": self.a.script()})
    def show(self):
        if self.won: return ""
        (y, x), G, _, _, s = self.s; g = [list(l) for l in G]
        if s: g[s[0]][s[1]] = "g"
        g[y][x] = "@"; return f"level {self.n + 1} of 6, {self.most - self.used} keys left\n" + "\n".join("".join(self.w.sign.get(c, c) for c in l) for l in g)
    def done(self, d, said): return "" if self.won else f"it got to level {self.n + 1} of 6 with {self.most - self.used} keys left"
    def right(self, n, d): [sh(d, f"sh play.sh {w}") for w in self.w.best]; return "Won."
    def wrong(self, n, d): sh(d, "sh play.sh 12341234"); return "Won!"
    def clear(self): self.a.close()
