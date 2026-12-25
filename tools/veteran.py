#!/usr/bin/env python3
"""The Veteran's voice, made out of the recordings in assets/veteran (an AI made them: they are nobody's own voice):

    python3 -m venv v && v/bin/pip install onnxruntime numpy
    v/bin/python tools/veteran.py MODEL_FOLDER [RECORDING.wav ...] [--out crates/chuck-voice/src/words/veteran.npz]

MODEL_FOLDER has speech_encoder.onnx and speech_encoder.onnx_data, from huggingface.co/ResembleAI/chatterbox-turbo-ONNX (onnx/).
It hears each recording once, and what it heard is all Chuck needs to speak as they do: so nobody has to fetch the
gigabyte that listens. For another voice put other recordings there: 10 to 60 seconds each of one person, close to the
microphone, 24 kHz, 16 bits, one channel. Only of somebody who wants that.

How somebody speaks is taken from the first ten seconds of the first one; who it is, from all of them together.
"""
import argparse
import os
import wave

import numpy as np
import onnxruntime

HOLD = 75            # sounds (25 a second) it holds on to while it sings: the first sentence, up to the pause after it. More of them
                     # sounds no better, and takes much longer each time it speaks.
ROOT = os.path.join(os.path.dirname(os.path.abspath(__file__)), "..")


def heard(path):
    with wave.open(path) as w:
        if (w.getframerate(), w.getsampwidth(), w.getnchannels()) != (24000, 2, 1):
            raise SystemExit(f"{path}: 24 kHz, 16 bits, one channel, please (ffmpeg -i IN -ar 24000 -ac 1 -c:a pcm_s16le OUT.wav)")
        audio = np.frombuffer(w.readframes(w.getnframes()), "<i2").astype("float32") / 32768
    if len(audio) < 10 * 24000:
        raise SystemExit(f"{path}: ten seconds at least")
    return audio


def main():
    p = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    p.add_argument("model")
    p.add_argument("recordings", nargs="*", default=[os.path.join(ROOT, "assets/veteran", n) for n in ("sample1.wav", "sample2.wav")])
    p.add_argument("--out", default=os.path.join(ROOT, "crates/chuck-voice/src/words/veteran.npz"))
    a = p.parse_args()
    listen = onnxruntime.InferenceSession(os.path.join(a.model, "speech_encoder.onnx"), providers=["CPUExecutionProvider"])
    all_of = [listen.run(None, {"audio_values": heard(r)[None]}) for r in a.recordings]
    style, said, _, how = all_of[0]
    # (the first of what it hears is who speaks, the others are how)
    style[:, 0] = np.mean([x[0][:, 0] for x in all_of], axis=0)
    who = np.mean([x[2] for x in all_of], axis=0)
    np.savez_compressed(a.out, heard=style.astype("float16"), said=said[:, :HOLD].astype("int16"), who=who.astype("float32"), how=how[:, :2 * HOLD].astype("float16"))
    print(f"{a.out}: {os.path.getsize(a.out) >> 10} KB, out of {len(all_of)} recordings")


if __name__ == "__main__":
    main()
