"""kokoro_server.py — Chuck's natural voice, kept warm.

Run by the voice venv's Python (it needs kokoro-onnx, numpy and
onnxruntime, which the system Python doesn't have):

    python kokoro_server.py MODEL.onnx VOICES.bin

Loading the model takes a few seconds, so it is loaded once and the process
stays up. One JSON request per line on stdin:

    {"id": "7", "text": "...", "voice": "am_michael:0.6,am_fenrir:0.4",
     "speed": 1.0, "out": "/path/chunk.pcm"}

and one JSON reply per line on stdout: {"id": "7", "ok": true, "samples": N}
or {"id": "7", "ok": false, "error": "..."}. The audio is written to "out" as
raw 16-bit mono PCM at 24 kHz with no silence at its end: how long to pause
after it is for whoever plays it to say. Within one text rhythm.py places the
pauses, as the model tells when each sound is said; one that doesn't is
asked to pause between sentences ("sentence", "comma", in seconds) if the
engine can; "ready" says whether it does either ("pauses").

A voice ending in "@0.9" is that much lower, as somebody bigger would sound, at the same pace; in "@0.9 drawl" it
speaks as they do in Texas, too.

A language Kokoro doesn't speak has a voice of its own: with "model" (the
.onnx of a Piper voice, its .onnx.json beside it) that one says the text.

english.py (and its dictionaries) lie beside this script: how English is said. So does rhythm.py.
"""
import inspect
import json
import os
import sys
import unicodedata

CALM = 22      # the way Kokoro says so many sounds is good for fewer, too

_TYPES = {"tensor(float)": "float32", "tensor(double)": "float64", "tensor(int32)": "int32",
          "tensor(int64)": "int64"}


def session(engine):
    """What runs the model, whatever this version of kokoro-onnx calls it."""
    return next((v for v in vars(engine).values() if hasattr(v, "get_inputs") and hasattr(v, "run")), None)


class Timed:
    """Kokoro, asked directly. The model tells when it says each sound; kokoro-onnx hands that on from 0.6 on only, and on a
    Python newer than it knows pip installs a 0.4 without a word. So it is the same with every version."""

    def __init__(self, np, engine):
        self.np, self.sess, self.vocab = np, session(engine), engine.tokenizer.vocab
        ins = {i.name for i in self.sess.get_inputs()}
        self.ids = "input_ids" if "input_ids" in ins else "tokens"
        outs = [o.name for o in self.sess.get_outputs()]
        self.when = outs.index("duration")          # (ValueError: a model that doesn't)

    def __call__(self, said, style, speed):
        """-> the audio, and (from, to) of each sound of `said`, in seconds."""
        np = self.np
        if not 0 < len(said) <= 500:
            raise LookupError(f"{len(said)} sounds")
        ids = [self.vocab[c] for c in said]
        row = np.asarray(style[min(len(ids), len(style)) - 1], dtype="float32").reshape(1, -1)
        out = self.sess.run(None, {self.ids: np.array([[0, *ids, 0]], dtype="int64"), "style": row, "speed": np.array([speed], dtype="float32")})
        audio, long = np.asarray(out[0], dtype="float32").ravel(), np.asarray(out[self.when]).ravel()
        if len(long) != len(ids) + 2 or not long.sum():
            raise LookupError("no times")
        at = np.concatenate([[0], np.cumsum(long)]) * (len(audio) / float(long.sum()) / 24000)
        return audio, [(float(at[i + 1]), float(at[i + 2])) for i in range(len(ids))]


def stretched(np, audio, speed):
    """The same, `speed` times as fast and as high as before: overlapping slices, each laid where it fits the last one best."""
    if abs(speed - 1.0) < 0.02 or len(audio) < 24000 // 5:
        return audio
    hop = near = 24000 * 12 // 1000                               # (a voice swings a hundred times a second and more)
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


def fit_inputs(engine, np, want_speed):
    """Feed the model exactly the input types IT declares. kokoro-onnx
    0.4-0.5 send `speed` as int32 to the v1.0 model, which expects float
    (INVALID_ARGUMENT: Unexpected input data type), and truncate 0.97 to 0
    on the way; 0.6 reads the types itself. Wrapping the session's run makes
    every version work with the same model file."""
    sess = session(engine)
    if sess is None:
        return False
    want = {i.name: _TYPES.get(i.type) for i in sess.get_inputs()}
    run = sess.run

    def fitted(output_names, feed, *a, **k):
        out = {}
        for name, val in feed.items():
            dt = want.get(name)
            if name == "speed":
                sp = float(want_speed[0])
                if dt in ("int32", "int64"):
                    sp = max(1, round(sp))            # a model exported with an integer speed
                val = np.array([sp], dtype=dt or "float32")
            elif dt and isinstance(val, np.ndarray) and val.dtype != np.dtype(dt):
                val = val.astype(dt)
            out[name] = val
        return run(output_names, out, *a, **k)
    sess.run = fitted
    return True


def trimmed(np, audio, rate=24000):
    """Without the silence at its ends (what is left there is a breath)."""
    step = rate // 100
    n = len(audio) // step
    if n < 3:
        return audio
    loud = np.sqrt((audio[:n * step].reshape(n, step) ** 2).mean(1))
    on = np.nonzero(loud > max(float(loud.max()) * 0.006, 1e-5))[0]
    if not len(on):
        return audio
    a, b = max(0, on[0] - 2) * step, min(len(audio), (on[-1] + 4) * step)
    audio = np.array(audio[a:b], dtype="float32")
    fade = min(step, len(audio) // 2)               # no click at either end
    if fade:
        ramp = np.linspace(0.0, 1.0, fade, dtype="float32")
        audio[:fade] *= ramp
        audio[-fade:] *= ramp[::-1]
    return audio


class Piper:
    """A Piper voice, run with what Kokoro needs anyway: espeak-ng for the
    sounds, onnxruntime for the voice."""

    def __init__(self, np, path, sounds):
        import onnxruntime
        with open(path + ".json", encoding="utf-8") as fh:
            c = json.load(fh)
        self.np, self.sounds = np, sounds
        self.ids, self.lang = c["phoneme_id_map"], c["espeak"]["voice"]
        self.letters = c.get("phoneme_type") == "text"   # it learned from letters, not from sounds
        self.rate = int(c["audio"]["sample_rate"])
        i = c.get("inference") or {}
        self.noise, self.long, self.noise_w = (float(i.get(k) or d) for k, d in
                                               (("noise_scale", 0.667), ("length_scale", 1.0), ("noise_w", 0.8)))
        self.many = int(c.get("num_speakers") or 1) > 1
        self.sess = onnxruntime.InferenceSession(path, providers=["CPUExecutionProvider"])

    def say(self, text, speed):
        np = self.np
        said = text.strip().lower() if self.letters else self.sounds(text, self.lang)
        ids = list(self.ids["^"]) + list(self.ids["_"])
        for c in unicodedata.normalize("NFD", said):
            if c in self.ids:
                ids += list(self.ids[c]) + list(self.ids["_"])
        ids += list(self.ids["$"])
        feed = {"input": np.array([ids], dtype="int64"), "input_lengths": np.array([len(ids)], dtype="int64"),
                "scales": np.array([self.noise, self.long / speed, self.noise_w], dtype="float32")}
        if self.many:
            feed["sid"] = np.array([0], dtype="int64")
        return level(np, self.sess.run(None, feed)[0], self.rate)


def sounds(text, lang):
    """How it is said, in espeak-ng's letters for sounds. A foreign name in it
    is said the foreign way, without the marks espeak-ng puts around it."""
    import phonemizer
    return phonemizer.phonemize(text.strip(), lang, preserve_punctuation=True, with_stress=True,
                                language_switch="remove-flags").strip()


# espeak-ng's letters for two sounds that are one, and the one Kokoro learned for them
TWO_IN_ONE = (("a^ɪ", "I"), ("a^ʊ", "W"), ("d^z", "ʣ"), ("d^ʒ", "ʤ"), ("e^ɪ", "A"), ("o^ʊ", "O"), ("ə^ʊ", "Q"), ("s^s", "S"), ("t^s", "ʦ"),
              ("t^ʃ", "ʧ"), ("ɔ^ɪ", "Y"), ("^", ""), ("-", ""))


class Reader:
    """Texts in the sounds Kokoro learned. It was taught in an alphabet of its
    own, and given another one it speaks like a foreigner."""

    def __init__(self):
        self.backends, self.english = {}, {}

    def espeak(self, text, lang):
        b = self.backends.get(lang)
        if b is None:
            from phonemizer.backend import EspeakBackend
            b = self.backends[lang] = EspeakBackend(lang, preserve_punctuation=True, with_stress=True, tie="^", language_switch="remove-flags")
        return "".join(b.phonemize([text])[:1]).strip()

    def __call__(self, text, lang, british):
        if lang.startswith("en"):
            e = self.english.get(british)
            if e is None:
                from english import English
                here = os.path.join(os.path.dirname(os.path.abspath(__file__)), "british" if british else "american") + ".z"
                e = self.english[british] = English(here, lambda w: self.espeak(w, "en-gb" if british else "en-us"), british,
                                                    os.path.join(os.path.dirname(here), "names.txt"))
            return e(text)
        said = self.espeak(text.strip().replace("«", "“").replace("»", "”"), lang)
        for a, b in TWO_IN_ONE:
            said = said.replace(a, b)
        return said


def level(np, audio, rate):
    """As loud as Kokoro is, at its rate."""
    audio = np.asarray(audio, dtype="float32").reshape(-1)
    loud = float(np.abs(audio).max()) if len(audio) else 0.0
    return resampled(np, audio * (0.75 / loud) if loud > 1e-4 else audio, rate)


def resampled(np, audio, rate, to=24000):
    """At `to` samples a second (through its spectrum: nothing is added)."""
    if rate == to or len(audio) < 2:
        return audio
    n = round(len(audio) * to / rate)
    f = np.fft.rfft(audio)
    g = np.zeros(n // 2 + 1, dtype=f.dtype)
    k = min(len(f), len(g))
    g[:k] = f[:k]
    return (np.fft.irfft(g, n) * (n / len(audio))).astype("float32")


def ways(voice):
    """"am_onyx:0.6,am_michael:0.4@0.92 drawl": whose voice it is, how much lower, and whether with a Texan's drawl."""
    who, _, how = voice.partition("@")
    low, _, more = how.partition(" ")
    try:
        low = min(1.0, max(0.7, float(low or 1.0)))
    except ValueError:
        low = 1.0
    return who.strip(), low, "drawl" in more


def lowered(np, audio, low):
    """The same, `low` times as high: drawn out by as much."""
    audio = np.asarray(audio, dtype="float32").reshape(-1)
    if low >= 1.0 or audio.size < 2:
        return audio
    # (its end must not run into its beginning)
    return resampled(np, np.concatenate([audio, np.zeros(480, "float32")]), 24000 * low)[:round(audio.size / low)]


VOWELS = frozenset("AIOWYiuæɑɔəɛɜɪʊʌᵊᵻaɒ")
SOFT = frozenset("bdvzʒʤðɡmnlɹŋ")


def drawl(said):
    """English as it is said in Texas: "mah tahm", "nothin'", and "ten" like "tin"."""
    out = []
    for w in said.split(" "):
        sung = [c for c in w if c in VOWELS]
        core = w.rstrip(".,!?;:…—”\"’)")
        tail = w[len(core):]
        if core.endswith("ɪŋ") and len(sung) > 1:
            core = core[:-1] + "n"
        s = ""
        for k, c in enumerate(core):
            after = core[k + 1:k + 2]
            if c == "I" and (not after or after in SOFT):
                s += "aː"
            elif c == "ɛ" and after and after in "nm":
                s += "ɪ"
            else:
                s += c
        out.append(s + tail)
    return " ".join(out)


def main():
    model, voices = sys.argv[1], sys.argv[2]
    try:
        import numpy as np
        from kokoro_onnx import Kokoro
        engine = Kokoro(model, voices)
        speed_now = [1.0]
        fit_inputs(engine, np, speed_now)
    except Exception as ex:                      # report, don't just die
        print(json.dumps({"ready": False, "error": f"{ex.__class__.__name__}: {ex}"}), flush=True)
        return 1
    styles, others, read, last = {}, {}, Reader(), [""]

    def style(spec):
        """'am_michael' or a blend 'am_michael:0.6,am_fenrir:0.4'."""
        if spec in styles:
            return styles[spec]
        parts = []
        for item in spec.split(","):
            name, _, w = item.strip().partition(":")
            parts.append((name.strip(), float(w) if w else 1.0))
        total = sum(w for _n, w in parts) or 1.0
        st = np.array(sum(engine.get_voice_style(n) * (w / total) for n, w in parts))
        # (it has a way of its own for each length, and hurries through a word or two)
        if len(st) > 60:
            st[:CALM] = st[CALM]
        styles[spec] = st
        return st

    pauses = "sentence_pause" in inspect.signature(engine.create).parameters
    try:
        import rhythm
        timed = Timed(np, engine)
    except Exception:
        timed = None

    def paced(said, voice, speed):
        """The sounds `said`, with the pauses that belong into them. (None: this model doesn't tell when it says what.)"""
        try:
            return rhythm.speak(np, lambda now: timed(now, voice, speed), said, 24000, speed, lambda a: trimmed(np, a))
        except LookupError:
            return None
    try:                                   # the first inference is the slow one: pay it now
        read("Ready.", "en-us", False)
        engine.create("Ready.", voice=style("am_michael"))
    except Exception:
        pass
    print(json.dumps({"ready": True, "voices": sorted(engine.get_voices()), "pauses": pauses or bool(timed)}), flush=True)
    for line in sys.stdin:
        try:
            req = json.loads(line)
        except ValueError:
            continue
        rid = req.get("id", "")
        try:
            speed_now[0] = wanted = min(2.8, max(0.5, float(req.get("speed") or 1.0)))
            how = {}
            if pauses:
                how = {"sentence_pause": float(req.get("sentence") or 0.4), "clause_pause": float(req.get("comma") or 0.12)}
            if req.get("model"):
                if req["model"] not in others:
                    others.clear()                  # one at a time is enough memory
                    others[req["model"]] = Piper(np, req["model"], sounds)
                audio = others[req["model"]].say(req["text"], speed_now[0])
            else:
                text, lang, voice = req["text"], req.get("lang") or "en-us", req.get("voice") or "am_michael"
                voice, low, texan = ways(voice)
                try:
                    said = read(text, lang, voice.startswith("b"))
                    if texan and lang.startswith("en"):
                        said = drawl(said)
                except Exception as ex:                 # (kokoro-onnx has a way of its own, not as good)
                    if not lang.startswith("en"):
                        raise
                    said, last[0] = "", f"{ex.__class__.__name__}: {ex}"
                said = "".join(c for c in said if c in engine.tokenizer.vocab or c.isspace())
                # Asked to hurry, the model swallows words ("I looked" is only "look", and at 1.7 it is one word in ten) and it goes in
                # jumps. So it says everything as it says it best, and is made faster afterwards. (Slow it can.)
                own = min(1.0, wanted)
                speed_now[0] = min(2.0, own / low)                 # (it is drawn out by as much afterwards)
                audio = paced(said, style(voice), speed_now[0]) if timed and said.strip() else None
                if audio is None:
                    if said.strip():
                        text, how["is_phonemes"] = said, True
                    audio, _sr = engine.create(text, voice=style(voice), speed=speed_now[0], lang=lang, **how)
                audio = stretched(np, trimmed(np, lowered(np, audio, low)), wanted / own)
            audio = trimmed(np, audio)
            pcm = (np.clip(audio, -1.0, 1.0) * 32767).astype("<i2")
            with open(req["out"], "wb") as fh:
                fh.write(pcm.tobytes())
            print(json.dumps({"id": rid, "ok": True, "samples": int(pcm.size), **({"note": last[0]} if last[0] else {})}), flush=True)
        except Exception as ex:
            print(json.dumps({"id": rid, "ok": False, "error": f"{ex.__class__.__name__}: {ex}"}),
                  flush=True)
    return 0


if __name__ == "__main__":
    sys.exit(main())
