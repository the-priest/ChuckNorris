"""veteran_server.py without its model: what it reads, in which pieces, how fast, and what it does when the dice fall badly
(tests/english.rs runs this)."""
import json
import os
import sys
import tempfile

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
