---
name: podcast-audio
description: "Clean up and cut recordings: noise, hum, echo, silence, loudness, music, and make a podcast episode ready to publish. Use for voice recordings, interviews, podcasts and audio files."
license: MIT
metadata:
  title: Sound recordings
  group: write
  credit: Chuck
  hint: noise, silence, loudness, podcasts
  when: podcast/audiobook/voice recording/voice memo/interview recording + @make/louder/edit/cut/clean/publish/start/episode/noise/even, recording/audio/audio file/sound file + remove/noise/silence/hum/hiss/echo/louder/too quiet to hear/cut/clean up/normalize/background noise/trim, noise + from this recording/out of the/background + remove/recording, silence + cut/remove + recording/out
---

# Sound recordings

Keep the original. Work in WAV or FLAC, and make MP3 only at the very end. Measure and look first:

```bash
ffmpeg -hide_banner -i in.wav -af ebur128=peak=true -f null - 2>&1 | tail -14      # loudness, peaks
ffmpeg -i in.wav -lavfi showspectrumpic=s=1400x500:legend=1 spec.png -y              # then look
```

A line right across at 50 or 60 Hz: hum. A fog everywhere: hiss. Flat tops: distorted. You can't hear it as a person does: ```hear``` shows whether the words are clear; for the rest **they** listen, with headphones.

## In this order

1. **Rumble out**: `highpass=f=80`.
2. **Hum**: `bandreject=f=50:width_type=q:w=30`, also at 100, 150 …
3. **Noise**: a trained filter works best: `arnndn=m=std.rnnn`, DeepFilterNet; or `afftdn=nr=12:nf=-35`. Rather leave a bit: a voice under water is worse than hiss.
4. Clicks `adeclick`, distortion `adeclip` (helps a little), hissing s `deesser`.
5. **Tone**: a bit less at 250 to 400 Hz when it's muffled, a bit more at 3 to 5 kHz for clearness.
6. **Even loudness**: `acompressor=threshold=-20dB:ratio=3:attack=10:release=200`.
7. **Loudness last**, in two passes: `loudnorm=I=-16:TP=-1.5:LRA=11` (podcast stereo; mono -19; broadcasting in Europe -23). Not just "louder".

Echo of the room can hardly be taken out: next time nearer to the microphone, with blankets, a wardrobe full of clothes.

Several people on separate tracks: clean each alone, bring them to the same loudness, a gate against crosstalk, then mix.

## Cutting

- Pauses: `silenceremove=stop_periods=-1:stop_duration=0.8:stop_threshold=-38dB:stop_silence=0.35`. Leave breathing room; not all pauses are mistakes.
- By text: ```hear``` with times, mark what goes (false starts, "that belongs out"), cut with `atrim` and joins of 10 ms fades. **Don't change what somebody meant.** An "um" now and then may stay.
- Longer works by hand: Audacity, Ardour, Tenacity.

## No microphone: Chuck's voice

```say talk.mp3``` with `voices: Anna = heart, Ben = michael` and lines `Anna: …`, `Ben: …` speaks a talk; ```say book.m4b from book.epub``` reads a book with its chapters; ```say dub.wav from film.srt``` a film's lines at their times. Write for the ear: short sentences, no brackets, no lists. Say in the description that the voices are made by a computer.

## An episode

1. Question of the episode in one sentence; a hook of 15 to 30 seconds from the best passage; then who and what; then in. Intro music at most 8 seconds.
2. Music: with a licence, noted; -20 dB under the voice, fades.
3. Export: MP3, mono 96 or stereo 128 kbit/s, 44.1 kHz; title, number, cover (3000 × 3000), chapters.
4. Notes: what it's about in two sentences, chapters with times, links to everything named, a transcript (good for deaf people and for being found).
5. Out through a host that makes the RSS feed (Podigee, Transistor, Castopod on one's own server), entered once at Apple, Spotify and the like.

Equipment: a dynamic USB microphone for 60 to 100 euros, a hand's breadth away and a bit to the side, headphones, a room with carpet and curtains. Far-away guests: each records themselves.

Everyone recorded has agreed, also to publication. Cutting somebody else's voice together to say something they didn't: no.

## Check

Measure again, listen to the first and last minute and each cut, right length, no jump in loudness, tags in it.
