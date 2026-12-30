"""stt_server.py — Chuck's ears, kept warm.

Run by the voice venv's Python (it needs sherpa-onnx and numpy):

    python stt_server.py '{"kind": "moonshine", "model": DIR, "vad": VAD.onnx, "language": "en", "idle": 600}'

kind: moonshine (English), parakeet (European languages), sense (Chinese,
Japanese, Korean), whisper (the rest). Orders are taken from the first moment:
the first listen records while the libraries and the speech model are still
being loaded, so nothing of what you say is lost. The program ends by itself
when nothing was asked of it for `idle` seconds: the model takes hundreds of
megabytes.
Then, per command line on stdin:

    {"cmd": "listen", "recorders": [[argv...], ...], "max_wait": 8, "max_len": 120}
    {"cmd": "listen", "stay": true, ...}     a call: the microphone stays open from one sentence to the next, until "cancel"
        "played": [[argv...], ...]           what records what the loudspeaker plays (as the microphone is recorded): with it
                                             that is taken out of the microphone (room.py)
    {"cmd": "finish"}                        that was all: write down what was said up to now
    {"cmd": "drop"}                          that was nobody (the loudspeaker): forget what was said up to now, and go on
    {"cmd": "cancel"}

"listen" starts a recorder (raw 16 kHz mono s16 on its stdout) and runs the
Silero voice-activity detector over it. Every stretch of speech is written
down as soon as it ends; you are done when it has been quiet for a moment, or
for a longer one when what you said breaks off ("open the folder with the").
A recorder that ends before giving any sound (pw-record that can't write raw
audio to a pipe, parecord with no pipewire-pulse, a missing device) is not
silence: the next one is tried, and only when none works is it an error,
naming why each failed. Events go to stdout, one JSON object per line:

    {"event": "ready"}                       commands are read
    {"event": "listening"}                   the recorder is running, nothing said yet
    {"event": "level", "rms": 0.08}          about twenty a second, for a meter
    {"event": "speech"}                      you started talking
    {"event": "clear", "is": true}           what is heard from now on isn't the loudspeaker (false: it may be)
    {"event": "partial", "text": "..."}      what you said up to now
    {"event": "loading"}                     you were heard; the model isn't there yet
    {"event": "final", "text": "..."}        what you said
    {"event": "nothing"}                     no speech before max_wait
    {"event": "cancelled"}
    {"event": "recorder", "argv": [...]}     the recorder that worked (if not the first)
    {"event": "error", "error": "..."}
"""
import collections
import json
import os
import queue
import subprocess
import sys
import threading
import time

RATE = 16000
# a recorder that ends having given less than this much audio never worked
MIN_AUDIO = RATE * 2 // 5          # 0.2 s of 16-bit samples, in bytes
# one that runs but sends nothing for this long (no source linked, a
# suspended device) is dead too: the next one is tried, not "silence"
NO_AUDIO_AFTER = 3.0
# how long it is quiet (seconds) after a sentence that is plainly over, after a few words that may be all, after a sentence
# without a mark at its end, and after half of one
SURE, DONE, MAYBE, MORE = 0.55, 0.8, 1.1, 2.0
# nobody ends a sentence with one of these, whatever mark the model put after it
HANGING = set("the a an and or but to of for with in on at from into my your our is are was because so if that which when um uh er "
              "i you we they und oder aber der die das mit für weil dass i ili ali da za sa na u kad jer et ou mais le la les de y o el con".split())


def emit(**kw):
    sys.stdout.write(json.dumps(kw) + "\n")
    sys.stdout.flush()


class Ear:
    """The libraries and the speech model, loaded beside everything else."""

    def __init__(self, o):
        self.o, self.failed = o, None
        self.so = self.np = self.vad = self.rec = None
        self.libs, self.there = threading.Event(), threading.Event()
        self.cost = 0.0                                    # what the last writing down took
        threading.Thread(target=self.load, daemon=True).start()

    def begin(self):
        """The libraries, and what tells speech from noise."""
        import numpy
        import sherpa_onnx as so
        cfg = so.VadModelConfig()
        cfg.silero_vad.model = self.o["vad"]
        cfg.silero_vad.threshold = 0.5
        cfg.silero_vad.min_silence_duration = 0.45     # a stretch of speech ends; whether you do is seen below
        cfg.silero_vad.min_speech_duration = 0.25
        cfg.silero_vad.max_speech_duration = 25
        cfg.sample_rate = RATE
        self.call = so.VadModelConfig()                # on a call nobody waits: he is to fall silent when you begin
        self.call.silero_vad.model, self.call.sample_rate = self.o["vad"], RATE
        self.call.silero_vad.threshold, self.call.silero_vad.min_silence_duration = 0.5, 0.4
        self.call.silero_vad.min_speech_duration, self.call.silero_vad.max_speech_duration = 0.14, 25
        self.so, self.np, self.vad = so, numpy, cfg

    def tools(self):
        self.libs.wait()
        if self.vad is None:
            raise RuntimeError(self.failed)
        return self.so, self.np, self.vad

    def load(self):
        try:
            self.begin()
        except Exception as ex:
            self.failed = f"{ex.__class__.__name__}: {ex}"
        self.libs.set()
        if self.failed:
            self.there.set()
            return
        so, o, d = self.so, self.o, self.o["model"]
        j = lambda n: os.path.join(d, n)                   # noqa: E731
        n = max(1, min(4, (os.cpu_count() or 2) - 1))
        try:
            if o["kind"] == "moonshine":
                self.rec = so.OfflineRecognizer.from_moonshine(
                    preprocessor=j("preprocess.onnx"), encoder=j("encode.int8.onnx"), uncached_decoder=j("uncached_decode.int8.onnx"),
                    cached_decoder=j("cached_decode.int8.onnx"), tokens=j("tokens.txt"), num_threads=n)
            elif o["kind"] == "parakeet":
                self.rec = so.OfflineRecognizer.from_transducer(
                    encoder=j("encoder.int8.onnx"), decoder=j("decoder.int8.onnx"), joiner=j("joiner.int8.onnx"), tokens=j("tokens.txt"),
                    num_threads=n, model_type="nemo_transducer")
            elif o["kind"] == "sense":
                self.rec = so.OfflineRecognizer.from_sense_voice(model=j("model.int8.onnx"), tokens=j("tokens.txt"), num_threads=n,
                                                                 use_itn=True, language=o.get("language") or "auto")
            else:
                self.rec = so.OfflineRecognizer.from_whisper(
                    encoder=j("turbo-encoder.int8.onnx"), decoder=j("turbo-decoder.int8.onnx"), tokens=j("turbo-tokens.txt"), num_threads=n,
                    language=o.get("language") or "", task="transcribe", tail_paddings=300)
            self._write(self.np.zeros(RATE // 2, dtype=self.np.float32))   # so the first words are quick
        except Exception as ex:
            self.failed = f"{ex.__class__.__name__}: {ex}"
        self.there.set()

    def _write(self, samples):
        st = self.rec.create_stream()
        st.accept_waveform(RATE, samples)
        self.rec.decode_stream(st)
        return st.result.text.strip()

    def write(self, samples):
        if not self.there.is_set():
            emit(event="loading")
            self.there.wait()
        if self.failed:
            raise RuntimeError(self.failed)
        t = time.monotonic()
        text = self._write(samples)
        self.cost = time.monotonic() - t
        return text

    def quick(self):
        """Can it keep up with writing down half sentences?"""
        return self.there.is_set() and not self.failed and self.o["kind"] != "whisper" and self.cost < 0.6


def joined(parts):
    out = ""
    for p in parts:
        # (no space between two Chinese or Japanese letters)
        out += p if not out or out[-1] >= "\u2e80" and not "\uac00" <= out[-1] <= "\ud7a3" else " " + p
    return out


def whole(text):
    """Does it sound finished?"""
    words = text.lower().split()
    if len(words) <= 3 and not (words and words[-1].strip(".,!?") in HANGING):
        return True
    return text.rstrip("\"'”»)").endswith((".", "!", "?", "…", "。", "！", "？")) and words[-1].strip(".,!?\"'") not in HANGING


def patience(text):
    """How long to wait for more."""
    end = text.rstrip("\"'”»)")[-1:]
    if end and end in "?!？！" and len(text.split()) > 1:
        return SURE                                        # ("how far are you?")
    if not whole(text):
        return MORE if text.lower().split()[-1].strip(".,!?\"'") in HANGING or text.rstrip().endswith(("..", ",", "…")) else MAYBE
    return SURE if len(text.split()) > 3 and text.rstrip("\"'”»)")[-1:] in ".!?。！？" and not text.rstrip().endswith("..") else DONE


def marked(text, before):
    """The same words, read twice: with the full stop or question mark that one of them has."""
    bare = lambda t: "".join(c for c in t.lower() if c.isalnum())                # noqa: E731
    if text and before and text[-1] not in ".!?…" and before[-1] in ".!?…" and bare(text) == bare(before):
        return before
    return text


class Recorder:
    """Its sound is read whatever else goes on: nothing is lost while a sentence is written down."""

    def __init__(self, argv):
        self.proc = subprocess.Popen(argv, stdout=subprocess.PIPE, stderr=subprocess.PIPE, stdin=subprocess.DEVNULL)
        self.sound = queue.Queue()
        threading.Thread(target=self.read, daemon=True).start()

    def read(self):
        fd = self.proc.stdout.fileno()
        while True:
            try:
                data = os.read(fd, 1600)                   # 0.05 s
            except OSError:
                data = b""
            self.sound.put(data)
            if not data:
                return

    def why(self):
        try:
            self.proc.wait(timeout=1)
            return (self.proc.stderr.read() or b"").decode("utf-8", "replace").strip()[-200:]
        except Exception:
            return ""

    def end(self):
        try:
            self.proc.kill()
            self.proc.wait(timeout=2)
        except Exception:
            pass


class Played:
    """What comes out of the loudspeaker, with the first recorder that gives any. (None: nothing can be known of it.)"""

    def __init__(self, np, argvs):
        self.np, self.left, self.rec, self.got = np, list(argvs), None, 0
        self.odd = b""

    def __call__(self):
        out = [self.odd]
        while True:
            if self.rec is None:
                if not self.left:
                    return None
                try:
                    self.rec, self.got = Recorder(self.left.pop(0)), 0
                except OSError:
                    continue
            try:
                data = self.rec.sound.get_nowait()
            except queue.Empty:
                break
            if not data:
                self.end()
                if self.got > MIN_AUDIO:           # (it worked, and is gone: another device was plugged in, say)
                    self.left = []
                continue
            self.got += len(data)
            out.append(data)
        out = b"".join(out)
        k = len(out) // 2 * 2
        self.odd = out[k:]
        return self.np.frombuffer(out[:k], dtype="<i2").astype(self.np.float32) / 32768

    def end(self):
        if self.rec:
            self.rec.end()
        self.rec = None


class Orders:
    """What is asked, as it comes in."""

    def __init__(self):
        self.listens, self.cancel, self.finish, self.drop = queue.Queue(), threading.Event(), threading.Event(), threading.Event()
        threading.Thread(target=self.read, daemon=True).start()

    def read(self):
        for line in sys.stdin:
            try:
                c = json.loads(line)
            except ValueError:
                continue
            if c.get("cmd") == "listen":
                self.cancel.clear()
                self.finish.clear()
                self.drop.clear()
                self.listens.put(c)
            elif c.get("cmd") == "cancel":
                self.cancel.set()
            elif c.get("cmd") == "finish":
                self.finish.set()
            elif c.get("cmd") == "drop":
                self.drop.set()
        self.cancel.set()
        self.listens.put(None)


def main():
    o = json.loads(sys.argv[1])
    if not os.path.exists(o["vad"]) or not os.path.isdir(o["model"]):
        emit(event="error", error=f"no speech model in {o['model']}")
        return 1
    ear, orders = Ear(o), Orders()
    emit(event="ready")
    while True:
        try:
            c = orders.listens.get(timeout=float(o.get("idle") or 600))
        except queue.Empty:
            return 0
        if c is None:
            return 0
        try:
            listen(c, ear, orders)
        except Exception as ex:
            emit(event="error", error=f"{ex}")
            if ear.failed:
                return 1


def listen(c, ear, orders):
    failed, told = [], False
    played = None
    if c.get("stay") and c.get("played"):
        try:
            import room
            np = ear.tools()[1]
            played = Played(np, c["played"])
            c["without"] = room.Without(np, played)
        except Exception:                          # (then his own words are told from yours, as ever)
            played = None
    for i, argv in enumerate(c.get("recorders") or []):
        try:
            mic = Recorder(argv)
        except OSError as ex:
            failed.append(f"{argv[0]}: {ex.strerror or ex}")
            continue
        if not told:
            emit(event="listening")
            told = True
        try:
            dead = listen_on(mic, c, ear, orders, announce=argv if (i or failed) else None)
        finally:
            mic.end()
            if played and (dead is None or i + 1 == len(c.get("recorders") or [])):
                played.end()
        if dead is None:
            return
        failed.append(f"{argv[0]}: {dead or 'stopped at once, with no sound'}")
    emit(event="error", error="no microphone recorder worked (" + "; ".join(failed or ["none found"])
         + "). Check that a microphone is connected and selected in your sound settings, or "
           "set Settings \u203a Voice \u203a microphone command.")


def listen_on(mic, c, ear, orders, announce=None):
    """One recorder -> None, or why it gave no sound."""
    t0 = time.monotonic()
    so, np, cfg = ear.tools()                 # (it records meanwhile)
    if c.get("stay"):
        cfg = ear.call
    ears = lambda: so.VoiceActivityDetector(cfg, buffer_size_in_seconds=60)      # noqa: E731
    vad, window = ears(), cfg.silero_vad.window_size
    stay = bool(c.get("stay"))
    max_wait, max_len = float(c.get("max_wait", 8)), float(c.get("max_len", 120))
    got = 0                                   # bytes that came in
    loudest = 0.0
    at = since = 0                            # samples looked at, and from which on we wait for a word
    buf = np.zeros(0, dtype=np.float32)
    before = collections.deque(maxlen=8)      # the moment before you were noticed
    now = None                                # the sound of the stretch you are in
    parts, first, ended = [], None, 0         # what was said, since when, until when (samples)
    look = 0
    read = 0                                  # up to where it was read last
    lately = collections.deque(maxlen=5)      # how loud it was in the last quarter of a second
    without, clear = c.get("without"), False
    seen = ""                                 # the stretch you are in, as it was read last

    def written():
        """Stretches of speech that ended."""
        nonlocal ended, seen
        while not vad.empty():
            s = vad.front
            ended = s.start + len(s.samples)
            # (all of it was read already, with the breath after it? With one: cut off at the last sound, a question loses its mark)
            if stay and seen and read >= ended + RATE // 10:
                text = seen
            else:
                text = ear.write(np.concatenate([np.array(s.samples, dtype=np.float32), np.zeros(RATE // 3, dtype=np.float32)]))
            vad.pop()
            text, seen = marked(text, seen), ""
            if text:
                parts.append(text)

    def anew(tail=None):
        """Nothing was said yet. `tail`: the last moment of sound, which may be the beginning of something."""
        nonlocal vad, at, since, buf, now, parts, first, ended, look, seen, read
        # (a new one: it counts from here on)
        vad = ears()
        at = since = ended = look = read = 0
        now, parts, first, seen = None, [], None, ""
        before.clear()
        if tail is not None:
            buf = np.concatenate([tail, buf])

    def over():
        """-> it goes on (a call)."""
        vad.flush()
        written()
        if parts:
            emit(event="final", text=joined(parts))
        elif not stay:
            emit(event="nothing")
        if stay:
            anew()
            emit(event="listening")
        return stay

    while True:
        if orders.cancel.is_set():
            emit(event="cancelled")
            return None
        if orders.drop.is_set():
            orders.drop.clear()
            if first is not None:
                anew(np.concatenate(now)[-int(RATE * 0.4):] if now else None)
        if orders.finish.is_set():
            orders.finish.clear()
            if not over():
                return None
        try:
            data = mic.sound.get(timeout=0.1)
        except queue.Empty:
            if got < MIN_AUDIO and time.monotonic() - t0 > min(NO_AUDIO_AFTER, max_wait):
                return f"gave no audio in {min(NO_AUDIO_AFTER, max_wait):.0f} s"
            if first is None and time.monotonic() - t0 > max_wait and not over():
                return None
            continue
        if not data:
            # the recorder ended (a file being replayed, or a closed device): whatever was said up to now is it
            if got < MIN_AUDIO:
                return mic.why()
            over()
            if stay:
                emit(event="cancelled")
            return None
        if got < MIN_AUDIO <= got + len(data) and announce:
            emit(event="recorder", argv=announce)
        got += len(data)
        pcm = np.frombuffer(data[:len(data) // 2 * 2], dtype="<i2").astype(np.float32) / 32768
        if without:
            pcm = without(pcm)
            if without.knows != clear:
                clear = without.knows
                emit(event="clear", **{"is": clear})
        emit(event="level", rms=round(float(np.sqrt(np.mean(pcm * pcm))) if pcm.size else 0.0, 4))
        buf = np.concatenate([buf, pcm])
        while buf.size >= window:
            vad.accept_waveform(buf[:window])
            buf, at = buf[window:], at + window
        speaking = vad.is_speech_detected()
        if speaking:
            if first is None:
                first = at
                emit(event="speech")
            if now is None:
                now, look, loudest = list(before), at + int(0.5 * RATE), 0.0
            now.append(pcm)
        else:
            before.append(pcm)
        if not vad.empty():
            written()
            now = None
            if parts:
                emit(event="partial", text=joined(parts))
        lately.append(float(np.sqrt(np.mean(pcm * pcm))) if pcm.size else 0.0)
        # (quiet for a quarter of a second: that may be all, and is read now, and not when that is certain)
        done = stay and now and len(now) > 8 and max(lately) < 0.12 * loudest and read < at - RATE // 2
        if speaking and now:
            loudest = max(loudest, lately[-1])
        if speaking and now and (at >= look or done) and ear.quick():
            text = ear.write(np.concatenate([*now, np.zeros(RATE // 3, dtype=np.float32)]) if done else np.concatenate(now))
            look, read = at + int(RATE * max(0.5, 5 * ear.cost)), at
            if text:
                seen = text
                emit(event="partial", text=joined(parts + [text]))
        if first is None:
            if (at - since) / RATE > max_wait:
                if not over():
                    return None
        elif not speaking:
            quiet = (at - ended) / RATE
            if not parts:
                # (a cough, a door: that was nobody)
                if quiet > 0.3:
                    first, since = None, at
                    emit(event="listening")
            elif quiet >= patience(joined(parts)):
                if not over():
                    return None
        elif (at - first) / RATE > max_len:
            if not over():
                return None


if __name__ == "__main__":
    sys.exit(main())
