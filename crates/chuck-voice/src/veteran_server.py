"""veteran_server.py — the Veteran's voice, kept warm.

    python veteran_server.py MODEL_FOLDER VOICE.npz

The model is Chatterbox Turbo (Resemble AI, MIT), in the form that runs on onnxruntime alone: it says a text as whoever it
has heard. Whom it has heard is in VOICE.npz, made of the recordings by tools/veteran.py. It is asked, and answers, as
kokoro_server.py does (one JSON a line; raw 16-bit mono PCM at 24 kHz in "out"), whose way with silence it shares.

Three parts: `embed` and `talk` make sounds of the text, one after the other as a language model makes words, 25 to a second;
`sing` makes them audible. The first two throw dice, as speech without any sounds flat, and now and then the dice fall badly
(it stammers, trails off or goes on and on): what can't be the text by its length is said once more.

A sentence takes it seconds. SIGUSR1 says that this one is no longer wanted: it is left ("ok": false), and the next begins.
"""
import json
import os
import re
import select
import signal
import sys

from english import SIGNS, number
from kokoro_server import trimmed

RATE = 24000
START, STOP, QUIET = 6561, 6562, 4299
SECOND = 25                      # so many sounds
HEAT, LIKELY, MANY, AGAIN = 0.7, 0.95, 1000, 1.2
LOUD = 0.095                      # as loud as Kokoro speaks, on average while there is speech
PAUSE = 0.4                      # seconds: as long as anybody stops between two sentences of one thought
IDLE = 20 * 60                   # it takes a gigabyte of memory: unused so long, it goes


def spoken(text):
    """What it would read wrong, as words: numbers and signs. (Sources, tables, dates and times came as words already.)"""
    text = re.sub("[‘’]", "'", re.sub("[“”«»]", '"', text)).replace("…", ", ").replace("—", ", ").replace("–", "-").replace(":", ",")
    # (what stands in brackets is said a little apart, and nothing in quotes is nothing)
    text = re.sub(r"\s*\(\s*|\s*\)", ", ", re.sub(r"''|\"\"|\(\s*\)", " ", text))
    # a telephone number is said digit by digit, each group for itself
    text = re.sub(r"(?<![\w.,])\+?\d{1,4}(?:[ -]\d{2,4}){2,}(?![\w]|[.,]\d)", lambda m: ", ".join(" ".join(g) for g in re.findall(r"\d+", m[0])).join(
        ("plus " if m[0][0] == "+" else "", "")), text)
    # 16x9, H2O, 5pm: the parts of it
    text = re.sub(r"(?<=\d)x(?=\d)", " by ", text)
    text = re.sub(r"(?<=[^\W\d_])(?=\d)|(?<=\d)(?=(?!(?:s|st|nd|rd|th)\b)[^\W\d_])", " ", text)
    before = [""]

    def word(m):
        w = m[0]
        if w[0].isdigit():
            w = number(w, before[0], None)
        before[0] = m[0].lower()
        return w
    text = re.sub(r"\d[\d,]*\d(?:\.\d+)?(?:'?s|st|nd|rd|th)?(?![\w'])|\d(?:\.\d+)?(?:'?s|st|nd|rd|th)?(?![\w'])|[^\W\d_]+|\d+", word, text)
    text = re.sub("[" + re.escape("".join(k for k in SIGNS if k != "'")) + "]", lambda m: f" {SIGNS[m[0]]} ", text)
    # (what is in square brackets it would act: a cough, a laugh)
    text = re.sub(r"\s+([,.!?;])", r"\1", " ".join(re.sub(r"[\[\]{}*_`|\\^]", " ", text).split()))
    text = re.sub(r"([,;])(?:\s*[,;])+", r"\1", text).strip(" ,;-")
    text = re.sub(r"[,;]+\s*([.!?])", r"\1", text)
    if not re.search(r"\w", text):
        return ""
    text = text[0].upper() + text[1:]
    return text if text[-1] in ".!?\"'" else text + "."


def stretched(np, audio, speed):
    """The same, `speed` times as fast and as high as before: overlapping slices, each laid where it fits the last one best."""
    if abs(speed - 1.0) < 0.02 or len(audio) < RATE // 5:
        return audio
    hop = near = RATE * 12 // 1000                               # (his voice swings about a hundred times a second)
    size = 2 * hop
    window = np.hanning(size + 1)[:size].astype("float32")
    n = int((len(audio) / speed - size) // hop) + 1
    audio = np.concatenate([np.zeros(near, "float32"), np.asarray(audio, dtype="float32"), np.zeros(size + hop + 2 * near, "float32")])
    out, weight = np.zeros(n * hop + size, "float32"), np.zeros(n * hop + size, "float32")
    at = near
    for i in range(n):
        if i:
            follows = audio[at + hop:at + hop + size] * window ** 2 if at + hop + size <= len(audio) else audio[:0]   # how it would go on by itself
            want = near + int(i * hop * speed)
            field = audio[want - near:want + near + size]
            if len(field) < size + 1 or len(follows) < size:
                break
            slices = np.lib.stride_tricks.sliding_window_view(field, size)
            at = want - near + int(np.argmax(slices @ follows / (np.sqrt((slices ** 2).sum(1)) + 1e-3)))
        out[i * hop:i * hop + size] += audio[at:at + size] * window
        weight[i * hop:i * hop + size] += window
    return out / np.maximum(weight, 0.1)


def even(np, audio):
    """As loud as any other sentence: by how loud its speech is, not by its one loudest moment."""
    audio, step = np.asarray(audio, dtype="float32"), RATE // 50
    n = len(audio) // step
    if not n:
        return audio
    each = np.sqrt((audio[:n * step].reshape(n, step) ** 2).mean(1))
    if each.max() < 1e-4:
        return audio
    speech = float(np.sqrt((each[each > each.max() * 0.1] ** 2).mean()))
    return audio * min(LOUD / speech, 0.95 / float(np.abs(audio).max()))


def paced(np, audio):
    """Without the pauses nobody would make. The model stops for a second and more where it likes, in the middle of what belongs
    together: what is longer than a breath is drawn in, the longer the more; and the ends are cut close (how long to wait between two
    pieces is for whoever plays them to say)."""
    step = RATE // 100
    n = len(audio) // step
    if n < 10:
        return audio
    each = np.sqrt((np.asarray(audio[:n * step], dtype="float32").reshape(n, step) ** 2).mean(1))
    on = np.nonzero(each > each.max() * 0.045)[0]
    if not len(on):
        return audio
    first, last = max(0, on[0] - 4), min(n, on[-1] + 9)
    parts, at = [], first * step
    for a, b in zip(on, on[1:]):
        long = (b - a - 1) / 100
        if long > PAUSE:
            keep = int((PAUSE + (long - PAUSE) * 0.2) * RATE)           # half after what was said, half before what comes
            parts += [audio[at:(a + 1) * step + keep // 2]]
            at = b * step - (keep - keep // 2)
    parts.append(audio[at:last * step])
    fade, out = RATE // 200, parts[0]
    ramp = np.linspace(0.0, 1.0, fade, dtype="float32")
    for p in parts[1:]:                                                # (from quiet to quiet, without a click)
        out = np.concatenate([out[:-fade], out[-fade:] * ramp[::-1] + p[:fade] * ramp, p[fade:]])
    return out


class Words:
    """A text in the pieces the model was taught (GPT-2's), by its own list of them."""

    def __init__(self, path):
        with open(path, encoding="utf-8") as fh:
            m = json.load(fh)["model"]
        self.ids = m["vocab"]
        self.first = {tuple(x if isinstance(x, list) else x.split(" ")): n for n, x in enumerate(m["merges"])}
        plain = [*range(33, 127), *range(161, 173), *range(174, 256)]
        others = [b for b in range(256) if b not in plain]
        self.letter = {**{b: chr(b) for b in plain}, **{b: chr(256 + n) for n, b in enumerate(others)}}
        self.end = self.ids.get("<|endoftext|>", 50256)

    def __call__(self, text):
        out = []
        for w in re.findall(r"'(?:s|t|re|ve|m|ll|d)| ?[^\W\d_]+| ?\d+| ?(?:[^\w\s]|_)+|\s+(?!\S)|\s+", text):
            parts = [self.letter[b] for b in w.encode("utf-8")]
            while len(parts) > 1:
                n, i = min((self.first.get(pair, 1 << 30), i) for i, pair in enumerate(zip(parts, parts[1:])))
                if n == 1 << 30:
                    break
                parts[i:i + 2] = [parts[i] + parts[i + 1]]
            out += [self.ids[x] for x in parts]
        return [*out, self.end, self.end]            # (the text is over; and now it speaks)


class Hushed(Exception):
    """What is being said isn't wanted any more."""


class Veteran:
    hushed = False

    def __init__(self, np, folder, voice):
        import onnxruntime as ort
        self.np = np
        cores = len(os.sched_getaffinity(0))

        def load(name, threads):
            opts = ort.SessionOptions()
            opts.log_severity_level = 3
            opts.intra_op_num_threads = threads
            # (the three take turns: whoever is done leaves the processor to the next)
            opts.add_session_config_entry("session.force_spinning_stop", "1")
            return ort.InferenceSession(os.path.join(folder, name + ".onnx"), opts, providers=["CPUExecutionProvider"])
        most = max(1, min(8, cores // 2 if cores > 4 else cores))
        self.embed, self.talk, self.sing = load("embed_tokens_q4", 1), load("language_model_q4", most), load("conditional_decoder_q4", most)
        self.words = Words(os.path.join(folder, "tokenizer.json"))
        v = np.load(voice)
        self.heard = v["heard"].astype("float32")
        self.who = {"speaker_embeddings": v["who"].astype("float32"), "speaker_features": v["how"].astype("float32")}
        self.said = v["said"].astype("int64")
        self.past = [(i.name, i.shape[1], i.shape[3], np.float16 if "16" in i.type else np.float32)
                     for i in self.talk.get_inputs() if i.name.startswith("past")]
        # (what comes before every text is the same: the model reads it once)
        n = self.heard.shape[1]
        self.gives = [o.name for o in self.talk.get_outputs()]
        self.there = ort.OrtValue.ortvalue_from_numpy
        _, *self.begun = self._step(self.heard, {k: self.there(np.zeros([1, h, 0, d], dtype=t)) for k, h, d, t in self.past}, 0, n)

    def _step(self, x, past, at, n):
        """(What it keeps in mind stays where it is: copied to and fro it is seventy megabytes for every sound.)"""
        np = self.np
        return self.talk.run_with_ort_values(self.gives, {"inputs_embeds": self.there(x), "attention_mask": self.there(np.ones((1, at + n), dtype="int64")),
                                                          "position_ids": self.there(np.arange(at, at + n, dtype="int64")[None]), **past})

    def sounds(self, text, dice, most):
        """The sounds of `text`, and whether it came to an end by itself."""
        np = self.np
        ids = np.array([self.words(text)], dtype="int64")
        x = self.embed.run(None, {"input_ids": ids})[0]
        past, at, out = dict(zip((p[0] for p in self.past), self.begun)), self.heard.shape[1], [START]
        for _ in range(most):
            if self.hushed:
                raise Hushed
            logits, *now = self._step(x, past, at, x.shape[1])
            at += x.shape[1]
            past = dict(zip(past, now))
            t = self.pick(logits.numpy()[0, -1].astype("float64"), out, dice)
            if t == STOP:
                return out[1:], True
            out.append(t)
            x = self.embed.run(None, {"input_ids": np.array([[t]], dtype="int64")})[0]
        return out[1:], False

    def pick(self, z, out, dice):
        np = self.np
        had = np.unique(out)
        z = z / HEAT
        top = np.argpartition(z, -MANY)[-MANY:]
        top = top[np.argsort(-z[top])]
        p = np.exp(z[top] - z[top[0]])
        p /= p.sum()
        keep = top[:max(1, int(np.searchsorted(np.cumsum(p), LIKELY)) + 1)]
        w = z[keep]
        w = np.where(np.isin(keep, had), np.where(w < 0, w * AGAIN, w / AGAIN), w)
        p = np.exp(w - w.max())
        return int(dice.choice(keep, p=p / p.sum()))

    def say(self, text, speed):
        np = self.np
        text = spoken(text)
        if not text:
            return np.zeros(RATE // 20, "float32")
        # (nobody says less than 7 letters a second, or more than 24)
        long = sum(c.isalnum() or c == " " for c in text)
        most, least = int((long / 7 + 2.5) * SECOND), long / 26 * SECOND
        best = None
        for go in range(3):
            got, ended = self.sounds(text, np.random.default_rng(1940 + go), most)
            got = [t for t in got if t < START]
            off = 0 if ended and len(got) >= least else 1 if ended else 2
            if got and (best is None or off < best[0]):
                best = (off, got)
            if off == 0:
                break
        if best is None:
            raise RuntimeError("it said nothing")
        row = np.concatenate([self.said, np.array([best[1] + [QUIET] * 3], dtype="int64")], axis=1)
        audio = self.sing.run(None, {"speech_tokens": row, **self.who})[0].reshape(-1)
        return stretched(np, even(np, paced(np, trimmed(np, audio))), speed)


def main():
    try:
        import numpy as np
        old = Veteran(np, sys.argv[1], sys.argv[2])
        old.say("Ready.", 1.0)                    # the first time is the slow one: now
        signal.signal(signal.SIGUSR1, lambda *_: setattr(old, "hushed", True))
    except Exception as ex:                      # report, don't just die
        print(json.dumps({"ready": False, "error": f"{ex.__class__.__name__}: {ex}"}), flush=True)
        return 1
    print(json.dumps({"ready": True, "voices": ["veteran"], "pauses": True}), flush=True)
    while select.select([sys.stdin], [], [], IDLE)[0]:
        line = sys.stdin.readline()
        if not line:
            break
        try:
            req = json.loads(line)
        except ValueError:
            continue
        rid, old.hushed = req.get("id", ""), False
        try:
            audio = old.say(req["text"], min(2.0, max(0.5, float(req.get("speed") or 1.0))))
            pcm = (np.clip(audio, -1.0, 1.0) * 32767).astype("<i2")
            with open(req["out"], "wb") as fh:
                fh.write(pcm.tobytes())
            print(json.dumps({"id": rid, "ok": True, "samples": int(len(pcm))}), flush=True)
        except Exception as ex:
            print(json.dumps({"id": rid, "ok": False, "error": f"{ex.__class__.__name__}: {ex}"}), flush=True)
    return 0


if __name__ == "__main__":
    sys.exit(main())
