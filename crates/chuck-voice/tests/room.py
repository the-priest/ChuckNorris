"""His own voice is taken out of the microphone (room.py), in a made-up room: noise that comes and goes as speech does, out of a
loudspeaker that rattles, with echoes, louder than whoever speaks into it."""
import os
import sys

sys.path.insert(0, os.path.join(os.path.dirname(os.path.abspath(__file__)), "..", "src"))
try:
    import numpy as np
except ImportError:
    print("skipped: no numpy")
    sys.exit(0)
import room as R

RATE, STEP = 16000, 800
dice = np.random.default_rng(7)
wrong = []


def check(ok, *what):
    if not ok:
        wrong.append(" ".join(str(w) for w in what))


def speech(secs, low, seed):
    """Syllables of a buzzing voice, with short pauses."""
    d, out = np.random.default_rng(seed), []
    while sum(map(len, out)) < secs * RATE:
        n = int(RATE * d.uniform(0.09, 0.28))
        t = np.arange(n) / RATE
        high = low * d.uniform(0.85, 1.2) * (1 + 0.1 * t / t[-1])
        s = sum(np.sin(2 * np.pi * high * k * t + d.uniform(0, 6)) / k ** d.uniform(0.6, 1.4) for k in range(1, int(3800 / high.max())))
        s = s + d.standard_normal(n) * d.uniform(0.02, 0.4)
        out += [s * np.hanning(n) ** 0.4, np.zeros(int(RATE * (0.35 if d.random() < 0.12 else d.uniform(0.01, 0.05))))]
    a = np.concatenate(out)[:int(secs * RATE)]
    return (a / np.sqrt((a * a).mean()) * 0.06).astype("float32")


def through(a, seed, rattles=True):
    d = np.random.default_rng(seed)
    n = int(0.3 * RATE)
    h = d.standard_normal(n) * 10 ** (-3 * np.arange(n) / RATE / 0.3) * 0.1
    h[:50], h[40] = 0, 1
    b = np.tanh(5 * a) / 5 + 0.3 * a * a if rattles else a
    N = 1 << (len(b) + n).bit_length()
    return np.fft.irfft(np.fft.rfft(b, N) * np.fft.rfft(h, N), N)[:len(a)].astype("float32")


def call(echo, spoken, played=True, fast=0.0, late=900, whole=26.0):
    """-> (what came out, at what second it was sure of the room, what went in)."""
    he = np.concatenate([speech(whole - 2, 110, 3), np.zeros(2 * RATE, "float32")])
    mic = through(he, 5) * echo + dice.standard_normal(len(he)).astype("float32") * 0.0015
    for at, secs, seed in spoken:
        a = int(at * RATE)
        mic[a:a + int(secs * RATE)] += speech(secs, 190, seed)
    if fast:
        k = np.arange(len(mic)) * (1 + fast)
        mic = np.interp(k, np.arange(len(mic)), mic).astype("float32")
    mic = np.concatenate([np.zeros(late, "float32"), mic])
    given = [0, 0]

    def was_played():
        a, given[0] = he[given[0]:given[1]], min(len(he), given[1])
        return a if played else None
    w, out, sure = R.Without(np, was_played), [], None
    for i in range(0, len(mic) - STEP, STEP):
        given[1] += STEP
        out.append(w(mic[i:i + STEP]))
        if sure is None and w.knows:
            sure = i / RATE
    return np.concatenate(out), sure, mic


def loud(a, at, to):
    a = a[int(at * RATE):int(to * RATE)]
    return float((np.abs(a) > 0.004).mean())


def alike(a, seed, at, secs, late):
    """How much of what somebody said is in it (1: all of it, and nothing else)."""
    said = speech(secs, 190, seed)
    b = a[int(at * RATE) + late - 400:int((at + secs) * RATE) + late + 400]
    N = 1 << (len(b) + len(said)).bit_length()
    c = np.fft.irfft(np.fft.rfft(b, N) * np.conj(np.fft.rfft(said, N)), N)
    return float(np.abs(c).max() / np.sqrt((b ** 2).sum() * (said ** 2).sum() + 1e-12))


you = [(12.0, 2.0, 21), (18.0, 0.6, 22)]
for echo, fast in ((1.0, 0.0), (2.2, 0.0), (1.5, 4e-5)):
    out, sure, mic = call(echo, you, fast=fast)
    name = f"echo {echo}, clocks {fast}:"
    check(sure is not None and sure < 8, name, "it knows the room after", sure)
    check(abs(len(out) - len(mic)) < 4000, name, "nothing is lost:", len(out), len(mic))
    quiet = loud(out, 9.0, 11.8), loud(out, 15.0, 17.8), loud(out, 19.5, 23.0)
    check(max(quiet) < 0.05, name, "he is heard while nobody else speaks:", quiet)
    for at, secs, seed in you:
        late = 900
        had, has = alike(mic, seed, at, secs, late), alike(out, seed, at, secs, late)
        check(loud(out, at + 0.06, at + secs) > 0.4, name, "somebody isn't heard at", at)
        check(has > 0.62 and has > had + (0.05 if echo > 1 else 0), name, "at", at, "it is them:", has, "and was", had)

# with headphones nothing of him comes in, and what does is somebody
out, sure, mic = call(0.0, you)
check(sure is not None and sure < 6, "headphones: known after", sure)
check(alike(out, 21, 12.0, 2.0, 900) > 0.95, "headphones: it is left as it is", alike(out, 21, 12.0, 2.0, 900))

# where it can't be known what is played, the microphone is left as it is, and nothing is promised
out, sure, mic = call(1.0, you, played=False, whole=22.0)
check(sure is None and len(out) >= len(mic) - 2 * STEP and np.array_equal(out, mic[:len(out)]), "nothing known: left as it is")

# silence on both sides
w = R.Without(np, lambda: np.zeros(STEP, "float32"))
check(all(len(w(np.zeros(STEP, "float32"))) == STEP for _ in range(100)) and not w.knows, "silence")

if wrong:
    print("\n".join(wrong))
    sys.exit(1)
print("ok")
