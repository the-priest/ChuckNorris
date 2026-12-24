"""rhythm.py by itself, with a made-up voice that says every sound as a hum and pauses where it shouldn't (tests/english.rs runs this)."""
import math
import os
import random
import sys

here = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, os.path.join(here, "..", "src"))
sys.dont_write_bytecode = True
try:
    import numpy as np
except ImportError:
    print("no numpy here")
    sys.exit(0)
import rhythm as R  # noqa: E402

RATE = 24000
bad = 0


def check(ok, *what):
    global bad
    if not ok:
        bad += 1
        print(*what)


def voice(gaps):
    """A voice that says 60 ms for every sound, and at the n-th place between two words is silent for gaps(n, mark) seconds."""
    asked = []

    def make(said):
        asked.append(said)
        spots = {a: (b, gaps(n, m)) for n, (a, b, m) in enumerate(R.places(said))}
        audio, edges, at, i = [np.zeros(int(0.05 * RATE), dtype="float32")], [None] * len(said), 0.05, 0
        while i < len(said):
            if said[i] in R.MARKS or said[i] == " ":        # (at the very end, or the start)
                edges[i] = (at, at)
                i += 1
                continue
            t = np.arange(int(0.06 * RATE)) / RATE
            audio.append((0.4 * np.sin(2 * math.pi * 180 * t)).astype("float32"))
            edges[i] = (at, at + 0.06)
            at += 0.06
            if i in spots:
                b, long = spots[i]
                audio.append(np.zeros(int(long * RATE), dtype="float32"))
                each = long / (b - i - 1)
                for k in range(i + 1, b):
                    edges[k] = (at, at + each)
                    at += each
                i = b
            else:
                i += 1
        audio.append(np.zeros(int(0.3 * RATE), dtype="float32"))
        return np.concatenate(audio), edges
    return make, asked


def ends(a):
    on = np.nonzero(np.abs(a) > 0.01)[0]
    return a[max(0, on[0] - 480):on[-1] + 960] if len(on) else a


def silences(audio):
    """How long it is quiet, each time, in seconds (from 30 ms on, without the ends)."""
    db = R.loudness(np, audio, 120)
    out, i = [], 0
    while i < len(db):
        j = i
        while j < len(db) and db[j] <= -38:
            j += 1
        if j - i >= 6 and i and j < len(db):
            out.append(round((j - i) * 0.005, 3))
        i = max(j, i + 1)
    return out


def said(text, gaps, speed=1.0):
    make, asked = voice(gaps)
    return silences(R.speak(np, make, text, RATE, speed, ends)), asked


near = lambda a, b, by=0.045: abs(a - b) <= by                                  # noqa: E731
LONG = "ðə kəmpjuTəɹ ɪz ɹˈʌnɪŋ ɐ lˈɪTᵊl hˈɑT təmˈɑɹO ænd wi"
# at a mark, whatever the voice made of it, there is what belongs there
for made in (0.0, 0.03, 0.2, 0.9):
    got, _ = said(f"{LONG}, ænd {LONG}. {LONG}.", lambda n, m: made if m else 0.0)
    want = [R.rest(",", len(LONG), len(LONG) + 4), R.rest(".", len(LONG) + 4, len(LONG))]
    if made >= 0.03:
        check(len(got) == 2 and all(near(a, b) for a, b in zip(got, want)), "pauses made of", made, ":", got, "wanted", want)
    elif len(got) != 1 or not near(got[0], want[1]):
        check(False, "run together:", got, "wanted a stop at the end of the sentence:", want[1])
# no stop between two words that belong together
got, _ = said(LONG, lambda n, m: 0.4 if n % 2 else 0.0)
check(all(g <= 0.12 for g in got), "stops in the middle of a sentence:", got)
# (a shut mouth is no stop: it stays)
got, _ = said(LONG, lambda n, m: 0.06)
check(all(near(g, 0.06, 0.012) for g in got) and len(got) == LONG.count(" "), "closed sounds were touched:", got)
# a short sentence is made by itself, and nobody runs it over
got, asked = said("ɪz ɪt dˈʌn? jˈɛs. dˈɪd ɪt wˈɜɹk? nˈO.", lambda n, m: 0.0)
check(asked == ["ɪz ɪt dˈʌn?", "jˈɛs.", "dˈɪd ɪt wˈɜɹk?", "nˈO."], "made as", asked)
check(len(got) == 3 and all(0.28 <= g <= 0.6 for g in got), "between short sentences:", got)
# a longer way to a mark, and after it, makes a longer pause; a sentence's end more than a comma
check(R.rest(",", 5, 5) < R.rest(",", 40, 10) < R.rest(",", 45, 45) < R.rest(".", 10, 10) < R.rest(".", 70, 70), "the lengths are out of order")
# speaking faster, one pauses less
slow, fast = (said(f"{LONG}. {LONG}.", lambda n, m: 0.3 if m else 0.0, s)[0] for s in (0.8, 1.6))
check(len(slow) == len(fast) == 1 and slow[0] > fast[0] * 1.6, "slow and fast:", slow, fast)
# a long way without any mark: a breath, before a word that joins, and only there
run = "wˌʌn tˈu θɹˈi fˈɔɹ " * 4 + "ænd " + "fˈIv sˈɪks sˈɛvən ˈAt " * 4
got, _ = said(run.strip(), lambda n, m: 0.0)
check(len(got) <= 1, "breaths:", got)
got, _ = said(run.strip(), lambda n, m: 0.02)
check(sum(g > 0.09 for g in got) == 1, "one breath was wanted:", got)
# nothing of what was said is lost, whatever the voice does, whatever is written
dice = random.Random(5)
for turn in range(120):
    words = ["".join(dice.choice("abdɛɪktsˈ") for _ in range(dice.randint(1, 9))) for _ in range(dice.randint(1, 40))]
    text = "".join(w + dice.choice([" ", " ", " ", " ", ", ", ". ", "? ", "; ", " — ", "… ", " (", ") ", ".) ", ",” ", " “"]) for w in words)
    wild = [dice.choice([0.0, 0.0, 0.01, 0.05, 0.2, 0.7]) for _ in range(200)]
    make, asked = voice(lambda n, m: wild[n % 200])
    try:
        audio = R.speak(np, make, text, RATE, dice.choice([0.7, 1.0, 1.5]), ends)
    except Exception as e:
        check(False, f"it fell over {text!r}: {type(e).__name__}: {e}")
        continue
    hum = float((np.abs(audio) > 0.01).sum()) / RATE
    want = 0.06 * sum(1 for c in text if c != " " and c not in R.MARKS)
    check(want * 0.90 - 0.03 <= hum <= want * 1.02 + 0.03, f"{hum:.2f} s of {want:.2f} s are left of {text!r}")
    check(np.isfinite(audio).all() and np.abs(audio).max() <= 0.41, "it got loud, or worse")
sys.exit(1 if bad else 0)
