"""veteran_server.py — the Veteran's voice, kept warm.

    python veteran_server.py MODEL_FOLDER VOICE.npz

The model is Chatterbox Turbo (Resemble AI, MIT), in the form that runs on onnxruntime alone: it says a text as whoever it
has heard. Whom it has heard is in VOICE.npz, made of the recordings by tools/veteran.py. It is asked, and answers, as
kokoro_server.py does (one JSON a line; raw 16-bit mono PCM at 24 kHz in "out"), whose way with silence it shares.

Three parts: `embed` and `talk` make sounds of the text, one after the other as a language model makes words, 25 to a second;
`sing` makes them audible. The first two throw dice, as speech without any sounds flat, and now and then the dice fall badly
(it stammers, trails off or goes on and on): what can't be the text by its length is said once more.

A sentence takes it seconds. SIGUSR1 says that this one is no longer wanted: it is left ("ok": false), and the next begins.
(Windows has no such signals: there a file with this program's number in its name says it.)
"""
import json
import os
import queue
import re
import select
import signal
import sys
import tempfile
import threading
import time

from english import SIGNS, number, numbered
from kokoro_server import stretched, trimmed

RATE = 24000
START, STOP, QUIET = 6561, 6562, 4299
SECOND = 25                      # so many sounds
HEAT, LIKELY, MANY, AGAIN = 0.7, 0.95, 1000, 1.2
LOUD = 0.095                      # as loud as Kokoro speaks, on average while there is speech
PAUSE = 0.4                      # seconds: as long as anybody stops between two sentences of one thought
ROOM = 2048                      # so much he can keep in mind: whom he heard, the text, and the sounds of it so far
IDLE = 20 * 60                   # it takes a gigabyte of memory: unused so long, it goes


def in_short(n):
    """192 -> one ninety two, 105 -> one oh five, 5432 -> fifty four thirty two: as an address or a port is said."""
    if n > 999 and n // 100 == n % 100:
        return " ".join(numbered(int(d)) for d in str(n))          # (8080: "eighty eighty" is soon an eighty eight)
    if n < 100 or n % 100 == 0 or n > 9999 or 1000 <= n and n % 1000 < 10:
        return numbered(n)
    return numbered(n // 100) + (" oh " if n % 100 < 10 else " ") + numbered(n % 100)


def spoken(text):
    """What it would read wrong, as words: numbers and signs. (Sources, tables, dates and times came as words already.)"""
    text = re.sub("[‘’]", "'", re.sub("[“”«»]", '"', text)).replace("…", ", ").replace("—", ", ").replace("–", "-").replace(":", ",")
    # (what stands in brackets is said a little apart, and nothing in quotes is nothing)
    text = re.sub(r"\s*\(\s*|\s*\)", ", ", re.sub(r"''|\"\"|\(\s*\)", " ", text))
    # a telephone number is said digit by digit, each group for itself
    text = re.sub(r"(?<![\w.,])\+?\d{1,4}(?:[ -]\d{2,4}){2,}(?![\w]|[.,]\d)", lambda m: ", ".join(" ".join(g) for g in re.findall(r"\d+", m[0])).join(
        ("plus " if m[0][0] == "+" else "", "")), text)
    # an address on the network, and a port
    text = re.sub(r"\b\d{1,3}(?: dot \d{1,3}){2,}\b", lambda m: re.sub(r"\d+", lambda d: in_short(int(d[0])), m[0]), text)
    text = re.sub(r"\b([Pp]orts? )(\d{3,4})\b", lambda m: m[1] + in_short(int(m[2])), text)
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
    # (what is in square brackets it would act: a cough, a laugh; and at a picture or an arrow it stumbles)
    text = re.sub(r"\s+([,.!?;])", r"\1", " ".join(re.sub(r"[^\w\s.,!?;'\"-]|_", " ", text).split()))
    text = re.sub(r"([,;])(?:\s*[,;])+", r"\1", text).strip(" ,;-")
    text = re.sub(r"[,;]+\s*([.!?])", r"\1", text)
    if not re.search(r"\w", text):
        return ""
    text = text[0].upper() + text[1:]
    return text if text[-1] in ".!?\"'" else text + "."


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


def number_of(b, at):
    """A number as these files write it, and where it ends."""
    n = shift = 0
    while True:
        n |= (b[at] & 127) << shift
        at, shift = at + 1, shift + 7
        if b[at - 1] < 128:
            return n, at


def written(n):
    out = bytearray()
    while n > 127:
        out.append(n & 127 | 128)
        n >>= 7
    return bytes(out) + bytes([n])


def fields(b):
    """The parts of a message: (its number, where it begins, where what is in it begins, its end)."""
    at = 0
    while at < len(b):
        begins = at
        key, at = number_of(b, at)
        kind = key & 7
        if kind == 2:
            long, at = number_of(b, at)
        elif kind == 0:
            long = number_of(b, at)[1] - at
        else:
            long = {1: 8, 5: 4}[kind]
        yield key >> 3, begins, at, at + long
        at += long


def faster(b):
    """The model as it came, with a word more for each of its great multiplications: that they may be done in small whole numbers
    (accuracy_level 4). It doesn't say, and so onnxruntime takes the long way. Its weights lie beside it and stay as they are."""
    word = b"\x0a\x0eaccuracy_level\x18\x04\xa0\x01\x02"
    word = b"\x2a" + written(len(word)) + word
    out = bytearray()
    for number, begins, inside, ends in fields(b):
        if number != 7:                                                # (7: the graph)
            out += b[begins:ends]
            continue
        graph, g = b[inside:ends], bytearray()
        for number, begins, inside, ends in fields(graph):
            node = graph[inside:ends]
            if number == 1 and any(n == 4 and node[i:e] == b"MatMulNBits" for n, _, i, e in fields(node)) and b"accuracy_level" not in node:
                g += b"\x0a" + written(len(node) + len(word)) + node + word
            else:
                g += graph[begins:ends]
        out += b"\x3a" + written(len(g)) + g
    return bytes(out)


def quicker(np, one, other):
    """Does `one` make a sound in less time than `other`? By the best of a few, in turns: a computer has other things to do as well."""
    feed = {"inputs_embeds": np.zeros((1, 1, 1024), "float32"), "attention_mask": np.ones((1, 201), "int64"), "position_ids": np.array([[200]], "int64")}
    feed.update({i.name: np.zeros((1, i.shape[1], 200, i.shape[3]), np.float16 if "16" in i.type else np.float32)
                 for i in one.get_inputs() if i.name.startswith("past")})
    best = [9e9, 9e9]
    for _ in range(12):
        for n, s in enumerate((one, other)):
            began = time.perf_counter()
            s.run(None, feed)
            best[n] = min(best[n], time.perf_counter() - began)
    return best[0] <= best[1]


class Hushed(Exception):
    """What is being said isn't wanted any more."""


class Veteran:
    hushed, mind = False, None

    def __init__(self, np, folder, voice):
        import onnxruntime as ort
        self.np = np
        # (only Linux tells which of them are ours)
        cores = len(os.sched_getaffinity(0)) if hasattr(os, "sched_getaffinity") else os.cpu_count() or 2

        def load(name, threads):
            opts = ort.SessionOptions()
            opts.log_severity_level = 3
            opts.intra_op_num_threads = threads
            # (the three take turns: whoever is done leaves the processor to the next)
            opts.add_session_config_entry("session.force_spinning_stop", "1")
            return ort.InferenceSession(os.path.join(folder, name + ".onnx"), opts, providers=["CPUExecutionProvider"])
        most = max(1, min(8, cores // 2 if cores > 4 else cores))
        self.embed, self.sing = load("embed_tokens_q4", 1), load("conditional_decoder_q4", most)
        try:
            quick = os.path.join(folder, "language_model_quick.onnx")
            if not os.path.exists(quick):
                with open(os.path.join(folder, "language_model_q4.onnx"), "rb") as fh:
                    new = faster(fh.read())
                with open(f"{quick}.{os.getpid()}", "wb") as fh:
                    fh.write(new)
                os.replace(fh.name, quick)
            self.talk = load("language_model_quick", most)
            # (which of the two is quicker is for the processor to say: they are tried side by side, once)
            told = os.path.join(folder, "language_model_quick.pace")
            mark = f"{ort.__version__} {most}"
            said = open(told, encoding="utf-8").read().split("\n") if os.path.exists(told) else []
            if len(said) != 2 or said[0] != mark:
                plain = load("language_model_q4", most)
                said = [mark, "quick" if quicker(np, self.talk, plain) else "plain"]
                with open(told, "w", encoding="utf-8") as fh:
                    fh.write("\n".join(said))
                del plain
            if said[1] == "plain":
                self.talk = load("language_model_q4", most)
        except Exception:                            # (a folder nobody can write to, a runtime that wants it otherwise)
            self.talk = load("language_model_q4", most)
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
        self.mind = self._mind()

    def _mind(self):
        """What it keeps in mind, in one place where each sound is added: handed on from sound to sound it is copied each time, seventy
        megabytes. None where that doesn't come to the same (looked at here, with one sound)."""
        np, n = self.np, self.heard.shape[1]
        try:
            io, room = self.talk.io_binding(), {}
            io.bind_output(self.gives[0])
            for (k, h, d, t), out, known in zip(self.past, self.gives[1:], self.begun):
                room[k] = np.zeros((1, h, ROOM, d), dtype=t)
                room[k][:, :, :n] = known.numpy()
                here = self.there(room[k])
                io.bind_ortvalue_input(k, here)
                io.bind_ortvalue_output(out, here)
            self.ones, self.places = np.ones((1, ROOM), dtype="int64"), np.arange(ROOM, dtype="int64")[None]
            mind = (io, room)
            x = self.embed.run(None, {"input_ids": np.array([[START]], dtype="int64")})[0]
            for more in (np.concatenate([x, x], axis=1), x):
                plain = self._step(more, dict(zip((p[0] for p in self.past), self.begun)), n, more.shape[1])[0].numpy()
                got = self._next(mind, more, n)
                if got.shape != plain.shape or np.abs(got - plain).max() > 0.05:
                    return None
            return mind
        except Exception:
            return None

    def _next(self, mind, x, at):
        """`x` is added to what it has in mind, at the place `at`. (Whom it heard stands before it, and is never written over.)"""
        io, end = mind[0], at + x.shape[1]
        ones, places = self.ones[:, :end], self.places[:, at:end]
        io.bind_cpu_input("inputs_embeds", x)
        io.bind_cpu_input("attention_mask", ones)
        io.bind_cpu_input("position_ids", places)
        io.bind_output(self.gives[0])                # (as long as this step is, not as the last one was)
        self.talk.run_with_iobinding(io)
        return io.get_outputs()[0].numpy()

    def _step(self, x, past, at, n):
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
            if self.mind:
                if at + x.shape[1] >= ROOM:
                    break
                logits = self._next(self.mind, x, at)
            else:
                logits, *now = self._step(x, past, at, x.shape[1])
                logits, past = logits.numpy(), dict(zip(past, now))
            at += x.shape[1]
            t = self.pick(logits[0, -1].astype("float64"), out, dice)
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
            try:
                got, ended = self.sounds(text, np.random.default_rng(1940 + go), most)
            except Hushed:
                raise
            except Exception:
                if not self.mind:
                    raise
                self.mind = None                     # (then the way that is longer, but always there)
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


def heard(old):
    """What says that a sentence isn't wanted any more."""
    if hasattr(signal, "SIGUSR1"):
        signal.signal(signal.SIGUSR1, lambda *_: setattr(old, "hushed", True))
        return

    def look(it=os.path.join(tempfile.gettempdir(), f"chuck-hush-{os.getpid()}")):
        while True:
            time.sleep(0.04)
            if os.path.exists(it):
                try:
                    os.remove(it)
                    old.hushed = True
                except OSError:
                    pass                          # (still being written: in a moment)
    threading.Thread(target=look, daemon=True).start()


def asked():
    """The requests, one by one, until there are no more, or none comes for so long."""
    if os.name != "nt":
        while select.select([sys.stdin], [], [], IDLE)[0]:
            line = sys.stdin.readline()
            if not line:
                return
            yield line
        return
    # (there one can wait for the network that way, and for nothing else)
    came = queue.Queue()

    def read():
        for line in sys.stdin:
            came.put(line)
        came.put("")
    threading.Thread(target=read, daemon=True).start()
    while True:
        try:
            line = came.get(timeout=IDLE)
        except queue.Empty:
            return
        if not line:
            return
        yield line


def main():
    try:
        import numpy as np
        old = Veteran(np, sys.argv[1], sys.argv[2])
        old.say("Ready.", 1.0)                    # the first time is the slow one: now
        heard(old)
    except Exception as ex:                      # report, don't just die
        print(json.dumps({"ready": False, "error": f"{ex.__class__.__name__}: {ex}"}), flush=True)
        return 1
    print(json.dumps({"ready": True, "voices": ["veteran"], "pauses": True}), flush=True)
    for line in asked():
        try:
            req = json.loads(line)
        except ValueError:
            continue
        rid = req.get("id", "")
        try:
            audio = old.say(req["text"], min(2.8, max(0.5, float(req.get("speed") or 1.0))))
            pcm = (np.clip(audio, -1.0, 1.0) * 32767).astype("<i2")
            with open(req["out"], "wb") as fh:
                fh.write(pcm.tobytes())
            print(json.dumps({"id": rid, "ok": True, "samples": int(len(pcm))}), flush=True)
        except Exception as ex:
            print(json.dumps({"id": rid, "ok": False, "error": f"{ex.__class__.__name__}: {ex}"}), flush=True)
        # (only now: one that came before this was read was meant for it. One that comes too late hushes the next, and it is asked again)
        old.hushed = False
    return 0


if __name__ == "__main__":
    sys.exit(main())
