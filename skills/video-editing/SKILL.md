---
name: video-editing
description: Cut, join, shrink, stabilise, speed up and caption films with ffmpeg, or edit a clip from raw material. Use for anything to do with video files, from trimming to a finished short film.
license: MIT
metadata:
  title: Cutting and converting video
  group: write
  credit: Chuck
  hint: cut, join, shrink films
  when: video/videos/clip/clips/film/movie/mp4/footage/reel + cut/trim/first/seconds off/together/join/merge/smaller/compress/edit/shorten/music/speed up/slow motion/rotate/crop/convert/too big/subtitle/stabilize/so i can send/vertical/gif/sound off/without sound, ffmpeg
---

# Cutting video

Look first: `ffprobe -v error -show_entries format=duration,size:stream=codec_name,width,height,r_frame_rate,channels -of compact x.mp4`, then pictures from it: `ffmpeg -i x.mp4 -vf "fps=1/10,scale=320:-1,tile=5x4" -frames:v 1 sheet.png`, ```look```. What's said: ```hear```. **The original stays.**

## The usual wishes

```bash
# cut without loss (starts at the nearest key frame before)
ffmpeg -ss 00:00:10 -i in.mp4 -c copy -avoid_negative_ts make_zero out.mp4
# to the exact frame
ffmpeg -ss 10.0 -to 42.5 -i in.mp4 -c:v libx264 -crf 18 -preset medium -c:a aac -b:a 160k out.mp4
# small enough to send
ffmpeg -i in.mp4 -vf "scale='min(1280,iw)':-2" -c:v libx264 -crf 26 -preset slow -pix_fmt yuv420p -c:a aac -b:a 96k -movflags +faststart out.mp4
# sound louder and even
ffmpeg -i in.mp4 -c:v copy -af loudnorm=I=-16:TP=-1.5:LRA=11 -c:a aac out.mp4
```

- **Down to a size** (a mail takes 20 MB): bitrate = MB × 8000 ÷ seconds, minus sound; two passes.
- **Join**: same format: list file and `-f concat -safe 0 -c copy`. Different: bring all to the same size, frame rate, 48 kHz first, then the `concat` filter. That's where sound runs away from the picture: check the end.
- **Upright for the phone**: `crop=ih*9/16:ih:X:0`; where does the action take place? Or blurred behind it.
- **Turn** (a phone's flag): `-display_rotation`, `transpose=1`. **Faster**: `setpts=PTS/2`, `atempo=2`. **Shaky**: `vidstabdetect`, then `vidstabtransform`. **Music under it**: `amix` with `sidechaincompress`, so that it gets quieter when somebody speaks. **GIF**: `palettegen`, 12 pictures a second, short; or better a silent MP4.
- Pauses out: `silencedetect=noise=-35dB:d=0.8`, build the list, leave 0.2 s at each end.
- `yuv420p` and `+faststart`, or it won't run on some phones and in browsers.

## A real film out of raw material

1. Look at all of it, note per clip what's good, with times. Most of it isn't.
2. What does it tell, for whom, how long? Beginning, middle, end. **The best comes in the first three seconds.** Holiday: two to three minutes, not twenty.
3. Order as a table (clip, from, to, why). The user agrees before you compute.
4. Cut on movement, before it gets boring: 2 to 5 seconds a shot. Wide, half, near in turn. Hard cuts; a fade for a jump in time. No star wipes.
5. Music: with a licence (YouTube Audio Library, Free Music Archive, Pixabay; note it). Cuts on the beat, voice in front.
6. Titles short, readable for three seconds, within the edge that phones cover.
7. Colours equal from shot to shot (`eq`, `curves`, a LUT).

More by hand: Kdenlive (free, also reads what you prepared), DaVinci Resolve.

## Check

Pictures from start, middle and end, and around each cut; length as expected; sound runs with the picture *at the end*; loudness; does it play in the browser (```browse```)? Give size and length. Other people in it: do they agree to it being shown?
