"""veteran_server.py without its model: what it reads, in which pieces, how fast, and what it does when the dice fall badly
(tests/english.rs runs this)."""
import json
import os
import sys
import tempfile
import time

here = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, os.path.join(here, "..", "src"))
sys.dont_write_bytecode = True
import veteran_server as V  # noqa: E402

bad = 0


def check(ok, *what):
    global bad
    if not ok:
        bad += 1
        print(*what)


for text, want in {
    "I found 3 broken links": "I found three broken links.",
    "It took 14 minutes, 1,250 files.": "It took fourteen minutes, one thousand two hundred fifty files.",
    "Version 2.5 is 40% faster & smaller!": "Version two point five is forty percent faster and smaller!",
    "on the 3rd of May 2026": "On the third of May twenty twenty six.",
    "Look: it\u2019s \u201cdone\u201d \u2026 or is it?": "Look, it's \"done\", or is it?",
    "a [laugh] b": "A laugh b.",
    "It is out (was version 2).": "It is out, was version two.",
    "Three quarters (75%) are done": "Three quarters, seventy five percent, are done.",
    "parse '' now returns () instead": "Parse now returns instead.",
    "Call +1 555 010 9999 or 112.": "Call plus one, five five five, zero one zero, nine nine nine nine or one hundred twelve.",
    "A 16x9 screen, H2O and mp3 at 5pm": "A sixteen by nine screen, H two O and mp three at five pm.",
    "the 1980s, 2nd, 0.6s": "The nineteen eighties, second, zero point six seconds.",
    "in 2026 it took 14 30": "In twenty twenty six it took fourteen thirty.",
    "It is at 192 dot 168 dot 1 dot 40": "It is at one ninety two dot one sixty eight dot one dot forty.",
    "10 dot 0 dot 105 dot 200, port 8080": "Ten dot zero dot one oh five dot two hundred, port eight zero eight zero.",
    "ports 443 and 8000, 192 files": "Ports four forty three and eight thousand, one hundred ninety two files.",
    "All good \U0001F600 \u2192 next \u2713 caf\u00e9": "All good next caf\u00e9.",
    "Yes.": "Yes.", " ... ": "", "": "", "\u2014": "",
}.items():
    check(V.spoken(text) == want, repr(text), "is read as", repr(V.spoken(text)), "not", repr(want))

# the pieces of a word, by a list of a few: the pair that comes first in it is joined first
with tempfile.TemporaryDirectory() as d:
    f = os.path.join(d, "tokenizer.json")
    vocab = {c: n for n, c in enumerate(["h", "e", "l", "o", "\u0120", "he", "ll", "hell", "\u0120o", "!", "<|endoftext|>"])}
    for merges in (["h e", "l l", "he ll", "\u0120 o"], [["h", "e"], ["l", "l"], ["he", "ll"], ["\u0120", "o"]]):
        with open(f, "w", encoding="utf-8") as fh:
            json.dump({"model": {"vocab": vocab, "merges": merges}}, fh)
        got = V.Words(f)("hello o!")
        check(got == [7, 3, 8, 9, 10, 10], "in pieces:", got)

try:
    import numpy as np
except ImportError:
    print("no numpy here")
    sys.exit(bad)

# faster and slower, and as high as before
t = np.arange(2 * V.RATE) / V.RATE
hum = (0.4 * np.sin(2 * np.pi * 150 * t)).astype("float32")
for speed in (0.5, 0.8, 1.0, 1.3, 2.0):
    a = V.stretched(np, hum, speed)
    check(abs(len(a) / V.RATE - 2 / speed) < 0.06, speed, "takes", len(a) / V.RATE)
    m = a[V.RATE // 4:V.RATE * 3 // 4]
    high = np.argmax(np.abs(np.fft.rfft(m * np.hanning(len(m))))) * V.RATE / len(m)
    check(abs(high - 150) < 4 and 0.3 < np.abs(m).max() < 0.5, speed, "sounds at", high, np.abs(m).max())
check(len(V.stretched(np, hum[:100], 2.0)) == 100, "too short to be made faster")

# each sentence as loud as the next, one with a click in it too, and never too loud for a file
click = hum * 0.2
click[9000] = 0.9
loud = [float(np.sqrt((V.even(np, a)[20000:40000] ** 2).mean())) for a in (hum, hum * 0.1, np.concatenate([hum, np.zeros(V.RATE, "float32")]))]
check(max(loud) - min(loud) < 0.002 and abs(loud[0] - V.LOUD) < 0.002, "as loud as each other:", loud)
check(np.abs(V.even(np, click)).max() <= 0.951 and not V.even(np, np.zeros(5000, "float32")).any() and len(V.even(np, hum[:9])) == 9, "at the ends")


# pauses: what is longer than a breath is drawn in, the shorter ones stay, and nothing that is said is lost
def talk(*parts):
    return np.concatenate([hum[:int(p * V.RATE)] if n % 2 == 0 else np.zeros(int(p * V.RATE), "float32") for n, p in enumerate(parts)])


for parts, want in (((1, 0.2, 1), 2.2), ((1, 1.2, 1), 2.56), ((0.5, 0.7, 0.5, 1.4, 0.5), 2.56), ((1,), 1.0)):
    a = V.paced(np, np.concatenate([np.zeros(6000, "float32"), talk(*parts), np.zeros(9000, "float32")]))
    check(abs(len(a) / V.RATE - want - 0.12) < 0.05, parts, "->", len(a) / V.RATE, "not", want)
    check(abs((np.abs(a) > 0.05).sum() - (np.abs(talk(*parts)) > 0.05).sum()) < 500, parts, "something said is gone")
    check(np.abs(np.diff(a)).max() < 0.03, parts, "it clicks", np.abs(np.diff(a)).max())
check(len(V.paced(np, hum[:500])) == 500 and len(V.paced(np, np.zeros(9000, "float32"))) == 9000, "nothing to pace")


# the model is told that it may count in small whole numbers: each great multiplication once, and nothing else is touched
def part(number, inside):
    return bytes([number << 3 | 2]) + V.written(len(inside)) + inside


great, other = part(1, b"x") + part(4, b"MatMulNBits") + part(5, b"\x0a\x04bits\x18\x04"), part(4, b"Add") + part(3, b"n" * 300)
model = b"\x08\x0a" + part(2, b"maker") + part(7, part(1, great) + part(1, other) + part(2, b"name") + part(1, great)) + part(8, b"\x10\x15")
quick = V.faster(model)
check(quick.count(b"accuracy_level") == 2 and V.faster(quick) == quick, "marked twice, and only once each")
word = part(5, b"\x0a\x0eaccuracy_level\x18\x04\xa0\x01\x02")
check(quick == b"\x08\x0a" + part(2, b"maker") + part(7, part(1, great + word) + part(1, other) + part(2, b"name") + part(1, great + word)) + part(8, b"\x10\x15"),
      "and nothing else is touched")
check([V.number_of(V.written(n), 0) for n in (0, 127, 128, 300, 70000)] == [(0, 1), (127, 1), (128, 2), (300, 2), (70000, 3)], "numbers")


# of two ways the quicker one is taken, whichever that is
class Way:
    def __init__(self, long):
        self.long = long

    def get_inputs(self):
        return []

    def run(self, _, feed):
        time.sleep(self.long)


check(V.quicker(np, Way(0.001), Way(0.004)) and not V.quicker(np, Way(0.004), Way(0.001)), "the quicker of two")


class Dice(V.Veteran):
    """Whose dice fall as they are told to."""

    def __init__(self, falls):
        self.np, self.falls, self.went = np, list(falls), 0
        self.said, self.who = np.zeros((1, 3), dtype="int64"), {}
        self.sing = self

    def sounds(self, text, dice, most):
        self.went += 1
        n, ended = self.falls.pop(0)
        return [1] * min(n, most), ended

    def run(self, _, how):
        self.got = how["speech_tokens"].shape[1] - 6      # (what it had heard, and the quiet at the end)
        return [hum[None, :self.got * 960]]


SAY = "There is nothing left to do here."               # 33 letters: between 1.3 and 7.3 seconds
for falls, went, got in (([(50, True)], 1, 50),                       # as it should be
                         ([(5, True), (48, True)], 2, 48),            # it swallowed the words
                         ([(9999, False), (52, True)], 2, 52),        # it went on and on
                         ([(9999, False), (20, True), (9999, False)], 3, 20)):  # never well: what is least wrong
    v = Dice(falls)
    v.say(SAY, 1.0)
    check((v.went, v.got) == (went, got), falls, "->", v.went, v.got)
try:
    Dice([(0, True)] * 3).say(SAY, 1.0)
    check(False, "nothing said is no speech")
except RuntimeError:
    pass
check(len(Dice([]).say("...", 1.0)) > 0, "nothing to say is a short silence")

# whom the dice choose: only what is likely, and what was said before less often
v = Dice([])
z = np.full(V.STOP + 1, -20.0)
z[[7, 8]] = 5.0, 4.9
dice = np.random.default_rng(1)
fresh = [v.pick(z, [V.START], dice) for _ in range(400)]
again = [v.pick(z, [V.START, 7], dice) for _ in range(400)]
check(set(fresh) == {7, 8} and again.count(7) < fresh.count(7) - 40, fresh.count(7), again.count(7))

sys.exit(1 if bad else 0)
