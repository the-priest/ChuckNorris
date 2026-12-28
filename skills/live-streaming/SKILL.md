---
name: live-streaming
description: "Stream games, music or talks with OBS: scenes, encoder and bitrate, sound, dropped frames, and what to prepare on the day. Use for Twitch and YouTube live, and when a stream stutters."
license: MIT
metadata:
  title: Stream live
  group: computer
  credit: Chuck
  when: "obs/obs studio/live stream/livestream/livestreaming/streaming setup/stream on twitch/stream on youtube/stream to twitch, stream + twitch/lagging/dropped frames/bitrate/overlay/go live, start streaming/want to stream/start a stream, obs + black screen/black/captures/scene/scenes/wayland, obs + captures/capture/source/recording/scene + black screen/black/only/empty/flickers"
---

# Streaming live

(Only recording: ```skill screen-recording```. A meeting: ```skill video-calls```.)

## First measure

Upload, over a cable: the stream may take at most **70 %** of it. Video 720p60 or 1080p30: 4,500 kbit/s; 1080p60: 6,000 (Twitch's limit); YouTube takes more. Sound 160. Constant bitrate, key frame every 2 s.

Encoder: **the graphics card's** (NVENC, VAAPI on AMD and Intel, QuickSync): costs the game hardly anything. `x264 veryfast` only with many cores to spare. `vainfo` shows what the card can do; Flatpak version of OBS brings most with it.

## OBS on Linux

- Wayland: source *Screen Capture (PipeWire)*; black picture → `xdg-desktop-portal-<desktop>` missing. Games: *obs-vkcapture* takes them directly and more smoothly.
- Sound: desktop and microphone on **separate tracks**. Microphone: filter *noise suppression (RNNoise)* → *compressor* → *limiter* at −3. Voice peaks around −10, game 12 below it. Listen to it yourself, on headphones, recorded.
- Scenes: *starting soon*, *game*, *talk*, *back in a minute*, *end*. Keys for changing and for **mute**. No scene that shows the whole desktop: mails and keys are on it.

The stream key is a password: the user puts it in; seen once on the stream → make a new one.

## It stutters: which of the three?

OBS › Docks › Stats says it:

- **Dropped frames (network)**: bitrate down, cable, another server, nothing else uploading.
- **Skipped (encoding)**: encoder on the card, 720p, faster preset.
- **Rendering lag**: the game takes all of the card: limit its frames, OBS with higher priority, fewer browser sources.

## The day

Test an hour before, privately, and look at it on the phone. Title, tags and category. Water, door, notifications off (*do not disturb*). Record at the same time: clips for later (```skill video-editing```).

While nobody talks: say aloud what you think. Fixed days help more than long hours; the first months are for few. Somebody who watches the chat, words that are filtered, and no answer to provocation.

Music from the charts brings down the recording, sometimes the channel: free music (with its licence noted) or none. People who can be seen or heard have to know.
