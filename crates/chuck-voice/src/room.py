"""room.py — his own voice, taken out of the microphone.

On a call the microphone is open while Chuck speaks, and what comes out of the loudspeaker comes in again, louder than whoever
sits in front of it. But what the computer plays is known to the last sample: it is recorded beside the microphone, and how the
room changes it on its way (later, duller, with its echoes) is learned while he speaks. That much is subtracted, and what is
left is you. It goes for music and films just as well.

How that is learned: a Kalman filter for each pitch, which takes from every moment as much as is new in it, and next to nothing
while somebody speaks. What no filter can know (a small loudspeaker rattles) is turned down in the pitches where it is. And
because a little is always left of him, what comes out is silence, unless it is clearly more than what usually is left: that is
somebody. The clocks of two devices are never the same: how far they run apart is seen, and made up for. With headphones nothing
of him comes in at all, and that is seen, too.
"""
import collections

BLOCK = 256                      # 16 ms at 16 kHz
KINDS = (16, 5, 5)               # so many blocks the room is remembered (0.26 s), and what the loudspeaker adds: two kinds of rattle
A, KEEP = 0.998, 0.6             # how steady a room is; how long what is unexplained counts
LOST = 160                       # so many blocks in which he is heard as if nothing were known of the room: 2.6 s
SURE = 12                        # so far the best place has to stand out for it to be the right one
SURELY = 0.2                    # with so little left of him the room is known
START = 1.0                      # how much there is to learn at the beginning
LOW, HIGH = 8, 130               # where a voice is: 250 to 4000 Hz
HELD = 9                         # so many blocks are looked at before it is decided whose they are: 0.14 s
MORE = 1.5                       # so much louder (as a power of e: 6.5 dB) than what is usually left is somebody
AHEAD = 320                      # the loudspeaker's sound is kept so many samples before the microphone's: 20 ms


class Room:
    def __init__(self, np):
        self.np, n = np, BLOCK + 1
        self.x = np.zeros((3, 2 * BLOCK), "float32")            # what is played; and what a small loudspeaker makes of it besides
        self.X = np.zeros((sum(KINDS), n), "complex64")         # the newest first, each kind for itself
        self.W, self.P = np.zeros((sum(KINDS), n), "complex64"), np.full((sum(KINDS), n), START, "float32")
        self.noise = np.full(n, 1e-2, "float32")
        self.window = np.sqrt(np.hanning(2 * BLOCK + 1)[:2 * BLOCK]).astype("float32")
        self.last, self.lasty, self.tail = np.zeros(BLOCK, "float32"), np.zeros(BLOCK, "float32"), np.zeros(BLOCK, "float32")
        self.See, self.Syy, self.leak = np.full(n, 1e-6, "float32"), np.full(n, 1e-6, "float32"), np.full(n, 0.5, "float32")
        self.gain = np.ones(n, "float32")
        self.loud = 0.0
        self.usual, self.him, self.seen, self.open = 0.0, 0.0, [], 0
        self.quiet, self.lows = 1e-3, []
        self.did, self.best, self.lost = [1e-6, 1e-6], 1.0, 0
        self.past, self.new, self.again = collections.deque(maxlen=100), 0, 60    # the last second and a half, to learn from more than once
        self.wait = []

    def __call__(self, mic, ref):
        """A block of the microphone, and of what was played -> the same without it."""
        np = self.np
        self.x = np.concatenate([self.x[:, BLOCK:], np.stack([ref, ref * np.abs(ref) * 2, ref * ref * 2])], axis=1)
        X, at = np.fft.rfft(self.x, axis=1).astype("complex64"), 0
        for k, new in zip(KINDS, X):
            self.X[at + 1:at + k] = self.X[at:at + k - 1].copy()
            self.X[at] = new
            at += k
        self.loud = max(float((ref * ref).mean()), self.loud * 0.93)
        if self.loud < 1e-8:                                    # (nothing is played: nothing to take away)
            held, self.wait, self.tail = self.wait if self.open else [np.zeros(len(a), "float32") for a in self.wait], [], np.zeros(BLOCK, "float32")
            self.last, self.lasty, self.him, self.seen = mic.copy(), np.zeros(BLOCK, "float32"), 0.0, []
            self.open -= self.open > 0
            return np.concatenate([*held, mic])
        y = np.fft.irfft((self.W * self.X).sum(0))[BLOCK:].astype("float32")
        e = mic - y
        # (somebody moved the computer, or turned the sound up: what it knew is wrong, and it learns anew)
        self.did = [0.96 * d + 0.04 * float((a * a).mean()) for d, a in zip(self.did, (e, mic))]
        got = self.did[0] / (self.did[1] + 1e-12)
        # (or somebody speaks: but then he is silent soon, and nothing is learned or lost in that time)
        self.lost = self.lost + (4 if got > 1.3 else 1) if got > 0.7 and self.best < 0.2 or got > 1.3 else 0
        self.best = min(self.best, got) if self.loud > 1e-5 else self.best
        if self.lost > LOST:
            self.P, self.lost, self.best = np.maximum(self.P, START), 0, 1.0
            if got > 1.3:
                self.W = self.W * 0
        self.learn(self.X, e)
        # (at the beginning there is little to learn from and all to learn: it goes through what it has heard again and again; a room
        # that isn't known after ten seconds of that won't be by it)
        if self.again and self.best > SURELY and float((ref * ref).mean()) > 1e-6:
            self.past.append((self.X.copy(), mic))
            self.new += 1
            if self.new >= 12:
                self.new, self.again = 0, self.again - 1
                for X, m in self.past:
                    self.learn(X, m - np.fft.irfft((self.W * X).sum(0))[BLOCK:].astype("float32"))
        elif self.past:
            self.past.clear()
        return self.whose(*self.rest(e, y))

    def learn(self, X, e):
        """A Kalman filter for each pitch: it learns as much from a block as is new in it, and next to nothing while somebody speaks."""
        np = self.np
        E = np.fft.rfft(np.concatenate([np.zeros(BLOCK, "float32"), e])).astype("complex64")
        self.noise = KEEP * self.noise + (1 - KEEP) * np.abs(E) ** 2
        K = self.P * np.conj(X) / ((self.P * np.abs(X) ** 2).sum(0) + 2 * self.noise + 1e-6)
        g = np.fft.irfft(K * E, axis=1)
        g[:, BLOCK:] = 0
        self.W = self.W + np.fft.rfft(g, axis=1).astype("complex64")
        self.P = A * A * np.maximum(1 - 0.5 * (K * X).real, 0.0) * self.P + (1 - A * A) * np.abs(self.W) ** 2 + 1e-9

    def whose(self, a, left, took):
        """`a`, a moment later, if it is somebody; else silence. (`left`, `took`: how loud what is left of it is, and what was taken away.)"""
        np = self.np
        self.him = max(took, 0.7 * self.him)
        # the noise there always is: the least there was in the last seconds
        self.lows.append(left)
        if len(self.lows) > 30:
            self.quiet = min(self.quiet * 1.6, float(np.mean(sorted(self.lows)[:3])))
            self.lows = []
        q = float(np.log((left + 1e-9) / (self.him + 1e-9)))
        self.seen = (self.seen + [float(np.log((left + 1e-9) / (np.exp(self.usual) * self.him + 2 * self.quiet + 1e-9)))])[-HELD:]
        if len(self.seen) >= 5 and sum(self.seen[-HELD:]) / len(self.seen[-HELD:]) > MORE:
            self.open = 25
        # what is usual is learned from him alone (and slowly from what is taken for somebody, or a room that has changed would never be him again)
        if self.him > 20 * self.quiet:
            self.usual += (0.004 if self.open else 0.05) * (1 if q > self.usual else -1)
        self.open -= self.open > 0
        self.wait.append(a)
        if len(self.wait) <= HELD:
            return np.zeros(0, "float32")
        a = self.wait.pop(0)
        return a if self.open else np.zeros(BLOCK, "float32")

    def when(self):
        """How long the sound takes from the loudspeaker to the microphone, in samples and parts of one."""
        np = self.np
        h = np.fft.irfft(self.W[:4], axis=1)[:, :BLOCK].ravel()
        k = int(np.abs(h).argmax())
        # (by the way it goes on around there, and not by one sample)
        a, b = max(0, k - 24), k + 25
        w = h[a:b] ** 2
        return float((w * np.arange(a, a + len(w))).sum() / (w.sum() + 1e-12))

    def rest(self, e, y):
        """What is left of him in `e`, where `y` was taken away: turned down."""
        np = self.np
        E, Y = np.fft.rfft(self.window * np.concatenate([self.last, e])), np.fft.rfft(self.window * np.concatenate([self.lasty, y]))
        self.last, self.lasty = e, y
        ee, yy = (np.abs(E) ** 2).astype("float32"), (np.abs(Y) ** 2).astype("float32")
        self.See, self.Syy = 0.7 * self.See + 0.3 * ee, 0.7 * self.Syy + 0.3 * yy
        # how much of what was taken away is still there: the least it was lately, as you would only add to it
        r = self.See / (self.Syy + 1e-7)
        self.leak = np.where(r < self.leak, 0.8 * self.leak + 0.2 * r, np.minimum(self.leak * 1.006 + 1e-5, 1.0))
        left = 2.2 * self.leak * self.Syy
        g = np.clip(1 - left / (self.See + 1e-9), 0.0, 1.0)
        # (one pitch alone that is loud among silent ones is a rattle)
        g = np.minimum(g, 0.25 + np.convolve(g, np.ones(9) / 9, "same") * 1.2)
        self.gain = np.where(g > self.gain, 0.35 * self.gain + 0.65 * g, 0.5 * self.gain + 0.5 * g).astype("float32")
        out = np.fft.irfft(E * np.maximum(self.gain, 0.03)).astype("float32") * self.window
        a, self.tail = out[:BLOCK] + self.tail, out[BLOCK:]
        return a, float(ee[LOW:HIGH].mean()), float(yy[LOW:HIGH].mean())


def later(np, mic, ref, most=8000):
    """By how many samples `mic` hears what was played in `ref`, and how sure that is."""
    n = 1 << (len(mic) + most).bit_length()
    M, R = np.fft.rfft(mic, n), np.fft.rfft(ref, n)
    c = M * np.conj(R)
    c = np.fft.irfft(c / (np.abs(c) ** 0.7 + 1e-6), n)          # (what is the same in all pitches counts most)
    c = np.abs(np.concatenate([c[-most:], c[:most]]))
    at = int(c.argmax())
    return at - most, float(c[at] / (np.sqrt((c ** 2).mean()) + 1e-12))


class Without:
    """The microphone without what the computer plays. `played()`: what was played since it was asked last (16 kHz), or None:
    nothing can be known of it. The two are recorded each for itself; how far they are apart is found as soon as he speaks."""

    def __init__(self, np, played):
        self.np, self.played = np, played
        self.mic, self.ref = np.zeros(0, "float32"), np.zeros(0, "float32")       # the last seconds of both
        self.mic0 = self.ref0 = 0                                # which sample the first of each is
        self.at, self.by, self.room = 0, None, None              # so far it is done; the microphone is so much later
        self.looked = 0
        self.fast, self.marks, self.away = 0.0, [], 0.0        # the clocks of two devices are never the same
        self.tried = 0
        self.alone = False                                       # nothing of him comes in (headphones)
        self.gone = False

    @property
    def knows(self):
        """Can it be relied on that what comes out isn't him?"""
        return not self.gone and (self.alone or self.room is not None and self.room.best < SURELY)

    def __call__(self, pcm):
        np = self.np
        self.mic = np.concatenate([self.mic, pcm])
        new = None if self.gone else self.played()
        if new is None:
            self.gone = True
            out, self.at = self.mic[self.at - self.mic0:], self.mic0 + len(self.mic)
            self.forget()
            return out
        self.ref = np.concatenate([self.ref, new])
        end = self.mic0 + len(self.mic)
        # (a loudspeaker that is asleep gives nothing at all: that is silence, too)
        late = end - (self.ref0 + len(self.ref)) - 4800
        if late > 0:
            self.ref = np.concatenate([self.ref, np.zeros(late, "float32")])
        if self.by is None or self.room.lost > LOST * 0.7:
            self.look(end)
        if self.by is None:
            out, self.at = self.mic[self.at - self.mic0:], end
            self.forget()
            return out
        out, last = [], self.ref0 + len(self.ref)
        while self.at + BLOCK <= end and (self.at + BLOCK - self.by <= last or end - self.at > 3200):
            a, b = self.at - self.mic0, self.at - self.by - self.ref0
            out.append(self.room(self.mic[a:a + BLOCK], self.piece(b - self.away)))
            self.at += BLOCK
            self.away += self.fast * BLOCK
            self.clocks()
        self.forget()
        return np.concatenate(out) if out else np.zeros(0, "float32")

    def piece(self, b):
        """What was played from there on (between two samples as well)."""
        np, k = self.np, int(self.np.floor(b))
        part = b - k
        r = self.ref[max(0, k):max(0, k + BLOCK + 1)]
        if len(r) < BLOCK + 1:
            none = np.zeros(BLOCK + 1 - len(r), "float32")
            r = np.concatenate([none, r]) if k < 0 else np.concatenate([r, none])
        return r[:-1] if part < 1e-3 else (r[:-1] * (1 - part) + r[1:] * part).astype("float32")

    def clocks(self):
        """One device's second is a little longer than the other's: what the room does to the sound seems to move, then."""
        np = self.np
        self.tried += self.room.loud > 1e-5
        if self.tried < 31 or not self.knows or self.room.open:
            return
        self.tried = 0                                           # (every half second in which he speaks)
        self.marks = (self.marks + [(self.at / 16000, self.room.when() + self.away)])[-24:]
        if len(self.marks) < 8 or self.marks[-1][0] - self.marks[0][0] < 5:
            return
        t, d = (np.array(x) for x in zip(*self.marks))
        # (the line most pairs agree on: one that was measured badly doesn't turn it)
        k = len(t) // 2
        slope = float(np.median((d[-k:] - d[:k]) / (t[-k:] - t[:k])))
        off = d - np.median(d - slope * t) - slope * t
        if np.median(np.abs(off)) < 0.6:
            self.fast = min(3e-4, max(-3e-4, slope / 16000))

    def look(self, end):
        """How far are the two apart?"""
        np, n = self.np, 48000
        if end - self.looked < 2000 or len(self.mic) < 9000 or len(self.ref) < 9000:
            return
        self.looked = end
        first = max(self.mic0, self.ref0, end - n)
        m = self.mic[first - self.mic0:]
        r = self.ref[first - self.ref0:][:len(m)]
        m = m[:len(r)]
        heard = int((np.abs(r) > 0.004).sum())
        if heard < 3200:
            return                                               # (a fifth of a second of sound: what is played as the line opens is enough)
        by, sure = later(np, m, r)
        if sure < SURE:
            self.alone = self.by is None and heard > 14000 and len(r) >= 32000
            return
        self.alone = False
        if self.by is None or abs(by - AHEAD - self.by) > 24:
            self.by, self.room, self.away, self.marks = by - AHEAD, Room(np), 0.0, []
            self.at = max(self.at, self.mic0)

    def forget(self):
        """Only the last seconds are kept."""
        k = min(len(self.mic) - 56000, self.at - self.mic0)
        if k > 8000:
            self.mic, self.mic0 = self.mic[k:], self.mic0 + k
        k = len(self.ref) - 72000
        if k > 8000:
            self.ref, self.ref0 = self.ref[k:], self.ref0 + k
