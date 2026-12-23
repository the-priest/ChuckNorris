"""hear.py — what is said in a recording or a film, on this machine.

Run by the voice venv's Python (it needs sherpa-onnx and numpy):

    python hear.py '{"file": ..., "model": DIR, "kind": "parakeet", "language": "",
                     "vad": VAD.onnx, "threads": 4, "speakers": null}'

The sound is decoded by ffmpeg (else PyAV), cut where nobody speaks, and each
stretch of speech is written down as soon as it is recognised. One JSON object
per line comes out:

    {"event": "ready"}                                  model loaded
    {"event": "said", "from": 1.2, "to": 4.0, "text": "...", "words": [[1.2, "Good"], ...], "sure": -0.04}
    {"event": "foreign"}                                this model doesn't know the language (with "watch")
    {"event": "at", "s": 61.0}                          how far it is
    {"event": "who", "turns": [[from, to, 0], ...]}     who speaks when, if asked for
    {"event": "done", "s": 184.2}                       how long the recording is
    {"event": "error", "error": "..."}
"""
import json
import os
import shutil
import subprocess
import sys

RATE = 16000
AROUND = int(0.2 * RATE)            # a little before and after what the detector cuts out
QUIET = RATE // 2                   # silence after it: cut off sharply, the model adds a word nobody said
GUESSES = -0.55                     # how sure (log) of its words it is in a language it doesn't know
ENOUGH = 40                         # pieces of words to judge that by


class Foreign(Exception):
    pass


def emit(**kw):
    sys.stdout.write(json.dumps(kw, ensure_ascii=False) + "\n")
    sys.stdout.flush()


def sound(path):
    """The recording as 16 kHz mono, a second at a time."""
    if shutil.which("ffmpeg"):
        p = subprocess.Popen(["ffmpeg", "-nostdin", "-v", "error", "-i", path, "-map", "0:a:0", "-ac", "1", "-ar", str(RATE), "-f", "s16le", "-"],
                             stdin=subprocess.DEVNULL, stdout=subprocess.PIPE, stderr=subprocess.PIPE)
        got = False
        while True:
            b = p.stdout.read(RATE * 2)
            if not b:
                break
            got = True
            yield b[:len(b) // 2 * 2]
        err = p.stderr.read().decode("utf-8", "replace").strip()
        p.wait()
        if not got:
            raise RuntimeError("there is no sound in it" if "matches no streams" in err else (err.splitlines() or ["there is no sound in it"])[-1][-200:])
        return
    import av
    with av.open(path) as f:
        if not f.streams.audio:
            raise RuntimeError("there is no sound in it")
        r = av.AudioResampler(format="s16", layout="mono", rate=RATE)
        for frame in f.decode(audio=0):
            for x in r.resample(frame):
                yield bytes(x.planes[0])[:x.samples * 2]


def load(so, o):
    d, n = o["model"], max(1, int(o.get("threads") or 2))
    j = lambda name: os.path.join(d, name)          # noqa: E731
    if o["kind"] == "parakeet":
        return so.OfflineRecognizer.from_transducer(encoder=j("encoder.int8.onnx"), decoder=j("decoder.int8.onnx"), joiner=j("joiner.int8.onnx"),
                                                    tokens=j("tokens.txt"), num_threads=n, model_type="nemo_transducer")
    if o["kind"] == "sense":
        return so.OfflineRecognizer.from_sense_voice(model=j("model.int8.onnx"), tokens=j("tokens.txt"), num_threads=n, use_itn=True,
                                                     language=o.get("language") or "auto")
    return so.OfflineRecognizer.from_whisper(encoder=j("turbo-encoder.int8.onnx"), decoder=j("turbo-decoder.int8.onnx"), tokens=j("turbo-tokens.txt"),
                                             num_threads=n, language=o.get("language") or "", task="transcribe", tail_paddings=300)


def whole(c):
    """A letter that is a word by itself (Chinese, Japanese, Korean)."""
    return "\u3040" <= c <= "\u9fff" or "\uac00" <= c <= "\ud7a3"


def words(tokens, times, at):
    """Pieces of words put together: [when, word]."""
    out, new = [], True
    for t, s in zip(tokens, times):
        t = t.replace("\u2581", " ")
        if not t.strip():                    # (a space of its own comes before a number)
            new = True
            continue
        if out and not new and not t.startswith(" ") and not any(whole(c) for c in t):
            out[-1][1] += t
        else:
            out.append([round(at + s, 2), t.strip()])
        new = t.endswith(" ")
    return out


def sentences(ws, begin, end):
    """(from, to) of each sentence among the words, and of each part of a long one."""
    out, first = [], begin
    for (t, w), nxt in zip(ws, ws[1:] + [None]):
        if nxt is None or w[-1] in ".!?\u2026\u3002\uff01\uff1f" or w[-1] in ",;:\uff0c\uff1b" and t - first > 2:
            stop = min(nxt[0] if nxt else end, t + 0.5 + 0.05 * len(w))
            out.append((first, stop))
            first = nxt[0] if nxt else end
    return out or [(begin, end)]


def main():
    o = json.loads(sys.argv[1])
    try:
        import numpy as np
        import sherpa_onnx as so
        rec = load(so, o)
        c = so.VadModelConfig()
        c.silero_vad.model = o["vad"]
        c.silero_vad.threshold = 0.4
        c.silero_vad.min_silence_duration = 0.35
        c.silero_vad.min_speech_duration = 0.2
        c.silero_vad.max_speech_duration = 18
        c.sample_rate = RATE
        window = c.silero_vad.window_size
        vad = so.VoiceActivityDetector(c, buffer_size_in_seconds=60)
        emit(event="ready")

        voices = Voices(so, np, o["speakers"], o.get("threads")) if o.get("speakers") else None
        past, begins = np.zeros(0, dtype=np.float32), 0      # what was heard lately, and where it begins
        waits = np.zeros(0, dtype=np.float32)
        total, last = 0, 0
        ended = True                                         # (a sentence did: the next begins with a capital)
        watch = bool(o.get("watch"))
        sure, pieces, spoken = 0.0, 0, 0

        def said():
            nonlocal last, ended, sure, pieces, spoken
            while not vad.empty():
                a, n = vad.front.start, len(vad.front.samples)
                vad.pop()
                a, b = max(last, a - AROUND, begins), a + n + AROUND
                x = past[a - begins:b - begins]
                last = min(b - AROUND, a + len(x))
                if len(x) < RATE // 10:
                    continue
                st = rec.create_stream()
                st.accept_waveform(RATE, np.concatenate([x, np.zeros(QUIET, dtype=np.float32)]))
                rec.decode_stream(st)
                r = st.result
                p = list(getattr(r, "ys_log_probs", None) or [])
                sure, pieces, spoken = sure + sum(p), pieces + len(p), spoken + len(x)
                if watch and (pieces >= ENOUGH or spoken > 30 * RATE):
                    watch_out()
                t = r.text.strip()
                if t:
                    try:
                        ws = words(list(r.tokens), list(r.timestamps), a / RATE)
                    except UnicodeDecodeError:               # (half a letter each: a model without times)
                        ws = []
                    if ended and t[0].islower():
                        t = t[0].upper() + t[1:]
                        if ws:
                            ws[0][1] = ws[0][1][0].upper() + ws[0][1][1:]
                    ended = t[-1] in ".!?"
                    if voices:
                        for f, u in sentences(ws, a / RATE, (a + len(x)) / RATE):
                            voices.heard(f, u, x[max(0, int(f * RATE) - a):int(u * RATE) - a])
                    emit(event="said", **{"from": round(a / RATE, 2), "to": round((a + len(x)) / RATE, 2)}, text=t, words=ws,
                         sure=round(sum(p) / len(p), 3) if p else None, lang=(getattr(r, "lang", "") or "").strip("<|>"))
                elif len(x) > 1.5 * RATE + 2 * AROUND:           # somebody spoke, and it couldn't make it out
                    emit(event="said", **{"from": round(a / RATE, 2), "to": round((a + len(x)) / RATE, 2)}, text="", words=[], sure=None)

        def watch_out():
            """Nonsense in place of a language it doesn't know is worse than nothing."""
            nonlocal watch
            watch = False
            if pieces < 0.4 * spoken / RATE or sure / max(pieces, 1) < GUESSES:
                raise Foreign()

        for b in sound(o["file"]):
            x = np.frombuffer(b, dtype="<i2").astype(np.float32) / 32768
            total += len(x)
            past = np.concatenate([past, x])
            if len(past) > 45 * RATE:
                begins += len(past) - 45 * RATE
                past = past[-45 * RATE:]
            waits = np.concatenate([waits, x])
            n = len(waits) // window * window
            for i in range(0, n, window):
                vad.accept_waveform(waits[i:i + window])
            waits = waits[n:]
            said()
            if total // RATE % 10 == 0:
                emit(event="at", s=round(total / RATE, 1))
        vad.flush()
        said()
        if watch and spoken > RATE:
            watch_out()
        if voices:
            emit(event="who", turns=voices.people())
        emit(event="done", s=round(total / RATE, 2))
    except Foreign:
        emit(event="foreign")
    except Exception as ex:
        emit(event="error", error=f"{ex}" or ex.__class__.__name__)
        return 1
    return 0


# How alike (cosine) two voiceprints of one person are at least, on average; how
# long a sentence has to be for its voiceprint to be worth much (seconds).
ALIKE = 0.36
WORTH = 1.4


class Voices:
    """Who speaks: a voiceprint of every sentence, those alike put together."""

    def __init__(self, so, np, s, threads):
        self.np, self.count = np, int(s.get("count") or 0)
        self.ex = so.SpeakerEmbeddingExtractor(so.SpeakerEmbeddingExtractorConfig(model=s["embedding"], num_threads=max(1, int(threads or 2))))
        self.said = []                                       # (from, to, voiceprint)

    def heard(self, a, b, x):
        np = self.np
        if len(x) < RATE // 4:
            self.said.append((a, b, None))
            return
        if len(x) < RATE // 2:
            x = np.concatenate([x, x])
        st = self.ex.create_stream()
        st.accept_waveform(RATE, x)
        st.input_finished()
        e = np.array(self.ex.compute(st), dtype=np.float32)
        self.said.append((a, b, e / max(float(np.linalg.norm(e)), 1e-9)))

    def people(self):
        np = self.np
        good = [i for i, (a, b, e) in enumerate(self.said) if e is not None and b - a >= WORTH] or [i for i, s in enumerate(self.said) if s[2] is not None]
        if not good:
            return [[round(a, 2), round(b, 2), 0] for a, b, _ in self.said]
        E = np.stack([self.said[i][2] for i in good])
        long = np.array([self.said[i][1] - self.said[i][0] for i in good])
        groups = self.together(E, long)
        # a single sentence that is a little like somebody's is theirs, said oddly: not one person more
        if not self.count and len(groups) > 1:
            alone = [g for g in groups if len(g) == 1]
            groups = [g for g in groups if len(g) > 1 or not any(h is not g and float((E[g] @ E[h].T).mean()) > ALIKE / 2 for h in groups)] or alone[:1]
        middle = np.stack([(E[g] * long[g, None]).sum(0) for g in groups])
        middle /= np.linalg.norm(middle, axis=1, keepdims=True)
        out, before = [], 0
        for a, b, e in self.said:
            who = before if e is None else int((middle @ e).argmax())
            before = who
            out.append([round(a, 2), round(b, 2), who])
        return out

    def together(self, E, long):
        """The two groups most alike put together, until none are alike enough (or `count` are left)."""
        np = self.np
        # (more than this take minutes: the longest are grouped, the rest go to the nearest)
        most = 2500
        pick = np.sort(np.argsort(-long)[:most])
        sim = E[pick] @ E[pick].T
        np.fill_diagonal(sim, -2)
        groups = [[int(i)] for i in pick]
        n = np.ones(len(groups))
        left = len(groups)
        while left > max(1, self.count):
            i, j = divmod(int(sim.argmax()), len(groups))
            if sim[i, j] <= -2 or not self.count and sim[i, j] < ALIKE:
                break
            i, j = min(i, j), max(i, j)
            sim[i] = (sim[i] * n[i] + sim[j] * n[j]) / (n[i] + n[j])
            sim[:, i] = sim[i]
            sim[i, i] = -2
            sim[j] = sim[:, j] = -2
            sim[i][[k for k in range(len(groups)) if not groups[k]]] = -2
            groups[i] += groups[j]
            groups[j] = []
            n[i] += n[j]
            left -= 1
        return [sorted(g) for g in groups if g]


if __name__ == "__main__":
    sys.exit(main())
