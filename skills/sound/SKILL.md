---
name: sound
description: "Fix sound, microphone and Bluetooth audio on Linux: no sound, the wrong output, crackling, a headset that sounds bad or isn't found. Use for any audio or Bluetooth problem."
license: MIT
metadata:
  title: Sound and microphones
  group: computer
  credit: Chuck
  when: no sound, no audio, sound doesn't work, audio doesn't work, mic doesn't work, volume too low, my microphone, my headphones, my headset, my bluetooth headphones, my speakers, my airpods, bluetooth audio, sound crackles, sound is crackling, crackling sound, doesn't hear me, can't hear anything, sound/audio/speakers/headphones/headset/earphones/earbuds/microphone/mic/airpods/volume + @broken/crackling/crackle/quiet/crackles/one ear/loud enough/low, hear me + @broken, sound gone, nothing + speakers/headphones, hear nothing/cant hear/dont hear/no audio/no volume/nothing comes out + videos/video/anything/music/laptop/speakers/headphones/youtube/game/film/movie, mic/microphone + picked up/pick up/discord/recording/hiss/too quiet, one side/one ear/left side/right side + headphones/headset/earbuds/sound/speakers, hear me/hears me + mic/microphone/headset + @broken/broken/think, any sound/no sound/no audio/any audio + dont make/doesnt make/makes/make/gives/comes from/get/laptop/computer/pc/tv/hdmi
---

# Sound and Bluetooth

```pc
wpctl status 2>/dev/null || pactl info; pactl list short sinks; pactl list short sources; pactl get-default-sink; aplay -l
systemctl --user --no-pager status pipewire pipewire-pulse wireplumber pulseaudio 2>/dev/null | grep -E '●|Active'
bluetoothctl show 2>/dev/null | head -8; bluetoothctl devices Connected
```

## No sound

1. **Wrong output** is the most common: HDMI or a headset instead of the speakers. `wpctl set-default <id>`; the program itself may have its own choice (`pavucontrol`, tab Playback).
2. Muted or at zero: `wpctl get-volume @DEFAULT_AUDIO_SINK@`; also below, in ALSA: `amixer -c0 | grep -B4 off` (Master, Speaker, Headphone, Auto-Mute).
3. The card's profile is "off" or the wrong one: `pactl list cards`, then `pactl set-card-profile …`.
4. The sound server hangs: `systemctl --user restart wireplumber pipewire pipewire-pulse`. Two servers installed (pulseaudio *and* pipewire-pulse)? One has to go.
5. `aplay -l` finds no card: firmware. New laptops need `sof-firmware` (Debian, Ubuntu: `firmware-sof-signed`), `alsa-ucm-conf` and a fresh kernel. `journalctl -k | grep -iE 'sof|snd|hda|firmware'`; look up the card's id with ```search```.

Test: `speaker-test -c2 -t wav -l1` or `pw-play /usr/share/sounds/alsa/Front_Center.wav`. Then ask whether they heard it: you can't.

## Microphone

Default source, muted by a key on the laptop, profile without an input. Record and look: `timeout 4 pw-record /tmp/m.wav` (they speak), then ```hear /tmp/m.wav```. In the browser: is the page allowed to use it?

## Bluetooth

- Not there: `rfkill unblock bluetooth`, `systemctl enable --now bluetooth`, `journalctl -k | grep -i bluetooth` (firmware).
- Not found: is it in pairing mode (light blinks), still tied to the phone? `bluetoothctl`: `scan on`, `pair`, `trust`, `connect`. Paired but doesn't want to: `remove`, and once more.
- Connected, no sound: `libspa-0.2-bluetooth` (Debian, Ubuntu) or `pipewire-audio` (Arch) is missing.
- **Sounds like a telephone**: the headset is in HSP/HFP mode, because something uses its microphone. Choose A2DP (`pactl set-card-profile bluez_card.… a2dp-sink`) and take another microphone.
- Drops: too far, 2.4 GHz Wi-Fi beside it, power saving of USB, old firmware of the headset.

## Crackling, gaps, delay

Load on the processor (`pw-top`, column ERR), too small a buffer: in `~/.config/pipewire/pipewire.conf.d/` `default.clock.min-quantum = 1024`. The start of each sound missing: the card falls asleep; switch off `session.suspend-timeout-seconds` for it in WirePlumber.

Make it last (a file in `~/.config`, not only a command), restart it once, and let them confirm.
