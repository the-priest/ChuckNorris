---
name: screen-recording
description: Record the screen with sound, make a tutorial people can follow, or stream with OBS on Linux. Use for screen videos, how-to clips, game capture or live streams.
license: MIT
metadata:
  title: Recording and streaming
  group: computer
  credit: Chuck
  hint: screen videos, OBS
  when: record + screen/desktop/my screen/gameplay/game/tutorial/this window, screen + recording/recorder/video/capture, stream/streaming + twitch/obs/youtube/live/game/set up, obs + @broken/black/set up/settings/record, video of + how to use/this program/how it works/my screen, screencast/tutorial video, record/capture/film + gameplay/my screen/the screen/my desktop/a window/a tutorial/what i do/clips
---

# Recording the screen

## The quick way

```screen record``` films this desktop with its sound (`record mic`: with their voice, `record silent`: without any), ```screen record stop``` saves it in their Videos. If it says a program is missing, install that. By hand:

GNOME: Ctrl+Shift+Alt+R or the screenshot key, tab "video" (newer versions with sound). KDE: Spectacle › Recording. Others: **Kooha** (Wayland), SimpleScreenRecorder (X11), `wf-recorder` (Sway, Hyprland), `gpu-screen-recorder` for games without losing speed.

From the terminal on X11: `ffmpeg -f x11grab -framerate 30 -i :0 -f pulse -i default -c:v libx264 -preset veryfast -crf 20 -pix_fmt yuv420p out.mp4`. On Wayland that gives a black picture: use a program that asks through the portal.

## OBS, once and right

- Sources: "Screen Capture (PipeWire)" on Wayland, "XSHM" on X11, "Window Capture" when nothing else should be seen. **Black?** `xdg-desktop-portal` with the backend of the desktop is missing, see ```skill video-calls```.
- Sound: "Desktop audio" and "Mic" as two sources, on separate tracks (Settings › Output › Recording › Audio tracks 1 and 2), so that they can be edited apart. Microphone filters in this order: noise suppression (RNNoise), compressor, limiter. Peaks at -12 to -6 dB.
- Recording: **MKV**, not MP4: a crash leaves MP4 unreadable. Afterwards File › Remux. Hardware encoder (VAAPI, NVENC), quality CQP 20 to 23. 1080p, 30 frames; 60 only for games.
- Streaming: upload speed measured first; bitrate at most 70 % of it, 6000 kbit/s for 1080p on Twitch, keyframe every 2 s, a cable instead of Wi-Fi. The stream key is a password: they type it in, and it's never on the screen. A test stream that isn't public (Twitch: `?bandwidthtest=true`).

## A how-to that people watch to the end

1. **One question, one film**, two to five minutes. Write down the steps, do them once without recording.
2. Clean up: notifications off (Do Not Disturb), private tabs, bookmarks, names and mails out of the picture, a test account, the pointer big, text at 125 to 150 %, 1920 × 1080.
3. Say in the first ten seconds what they'll be able to do at the end, and show the result.
4. Speak while you click, slowly; say *why*. Stop the mouse when you talk. Mistakes: pause, say the sentence again, cut later.
5. Cut the waiting out: ```skill video-editing```. Subtitles: ```skill subtitles```. Many watch without sound.

Often a page with five pictures is better than a film: quicker to make, to find, to change. Say so if it fits.

## Before it goes out

Watch all of it, with sound, on another device. Is anything private in it: address bar, file names, a mail at the edge, a key? Other people in a call have to know **before** they're recorded; in many countries it's a crime otherwise. Music only with a licence for it.

Name, length, size, and where it's saved: `ffprobe out.mkv`.
