---
name: video-calls
description: Fix webcam, microphone and screen sharing in Zoom, Teams, Meet and the like on Linux, and look and sound good in calls. Use when a call has no picture, no sound or a black screen share.
license: MIT
metadata:
  title: Camera and video calls
  group: computer
  credit: Chuck
  hint: webcam, screen sharing
  when: webcam/camera + @broken/zoom/teams/meet/call/calls/not found/dark/upside down/blurry/quality/linux/laptop, screen sharing/share my screen/screen share/sharing my screen + black/teams/zoom/meet/@broken/wayland/discord, video call/video calls/zoom call/teams call/online meeting/video conference + look/sound/dark/echo/@broken/set up/better/light/background, zoom/teams/google meet + @broken/picture/no picture, hears me/hear me/sees me/see me/my camera/my mic/my picture + teams/zoom/meet/skype/jitsi/webex/call/calls/meeting/facetime
---

# Video calls

## No picture

```pc
v4l2-ctl --list-devices; ls -l /dev/video*; fuser -v /dev/video* 2>&1; lsusb | grep -i cam; journalctl -k -b | grep -iE 'uvc|video4|ipu' | tail
```

1. A slider or a key (F-key with a camera) covers it on many laptops. The first thing to ask.
2. Another program has it: `fuser` says which.
3. No device: not found by the kernel. New Intel laptops (IPU6/IPU7, MIPI cameras) need drivers that not every system brings: ```search``` the model name with "webcam linux". Otherwise a USB camera for little money works everywhere.
4. It's there, the browser shows nothing: permission for the site (the lock in the address bar), Flatpak without access to devices (`flatpak override --user --device=all <id>`), the wrong camera chosen: laptops have a second one for infrared that shows black.
5. A try without a call: `mpv av://v4l2:/dev/video0`, `cheese`, or webcamtests in the browser.

## Black screen when sharing

Nearly always Wayland: the program has to ask the desktop. Needed: `pipewire`, `wireplumber`, `xdg-desktop-portal` **and** the one for the desktop (`-gnome`, `-kde`, `-wlr`, `-hyprland`), all running: `systemctl --user status xdg-desktop-portal*`. Two portals that fight each other: remove the wrong one.

- Browser: Firefox and Chromium can do it today. The web version of Teams, Zoom and Meet often shares better than the program.
- Old Electron programs: `--ozone-platform-hint=auto --enable-features=WebRTCPipeWireCapturer`.
- Still black: log in with "on Xorg" for this one call.

## They can't hear me, echo

The right microphone chosen in the program *and* in the system; muted by a key? Record yourself: `timeout 5 pw-record /tmp/m.wav`, then ```hear```. Echo comes from the speakers of whoever *doesn't* hear it; headphones end it. Fans and typing: EasyEffects or the program's own noise suppression. More in ```skill sound```.

## Look and sound better, for nothing

- **Light from the front**: face the window, never sit with your back to it. A lamp behind the screen, against a white wall. That does more than a new camera.
- Camera at eye level: books under the laptop. Wipe the lens.
- Settings of the camera: `v4l2-ctl -d /dev/video0 --list-ctrls`: exposure, white balance and 50 Hz (`power_line_frequency=1`) against flicker.
- Any headset beats the laptop's microphone. Carpets and curtains take out the echo of a room.
- Background blur: built into Zoom, Teams, Meet.

Before something important, make a test call: `zoom.us/test`, "Make a test call" in Teams, or with a friend. Five minutes before is too late for an update.
