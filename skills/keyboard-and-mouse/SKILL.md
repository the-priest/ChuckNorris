---
name: keyboard-and-mouse
description: Fix a keyboard that types wrong letters, set layouts and special characters, remap keys, and tame mouse or touchpad on X11 and Wayland. Use for anything with input devices.
license: MIT
metadata:
  title: Keyboard, mouse, touchpad
  group: computer
  credit: Chuck
  hint: layouts, remapping, touchpad
  when: keyboard + wrong letters/layout/@broken/types/language/letters/remap/shortcut/set/umlaut/german/special characters/backlight, touchpad/trackpad/trackpoint + @broken/scroll/gesture/tap/click/disable/while typing, caps lock/caps/ctrl key/key/keys + map/remap/swap/to escape/to ctrl, mouse + too fast/too slow/scrolls/scrolling/speed/sensitivity/acceleration/@broken/buttons/pointer, umlauts/accents/special characters + type/how, tap to click, spacebar/space bar/backspace/enter key/shift key/arrow keys/function keys/numpad + @broken/not work, key/keys/letter/letters + keyboard/laptop + @broken, a key/b key/c key/d key/e key/f key/g key/h key/i key/j key/k key/l key/m key/n key/o key/p key/q key/r key/s key/t key/u key/v key/w key/x key/y key/z key + @broken
---

# Keyboard, mouse, touchpad

Which session, which desktop decides where the setting lives:

```pc
echo "$XDG_SESSION_TYPE $XDG_CURRENT_DESKTOP"; localectl status; cat /proc/bus/input/devices | grep -E '^N|^H' | paste - - | cut -c1-120
libinput list-devices 2>/dev/null | grep -E 'Device|Capab|Tap|Accel' | head -40; gsettings get org.gnome.desktop.input-sources sources 2>/dev/null
```

## Wrong letters

- **Layout** (y and z swapped, @ missing): desktop settings first (GNOME: `gsettings set org.gnome.desktop.input-sources sources "[('xkb','de')]"`; KDE: System Settings › Keyboard). For the login and the console: `localectl set-x11-keymap de`, `localectl set-keymap de`. Several layouts switch with Super+Space, often by accident: remove the ones nobody needs.
- **Numbers instead of letters** on a laptop: Num Lock. **Everything a shortcut**: a stuck Ctrl or Alt, or sticky keys (Shift five times).
- Keys stuck or doubled: test with `libinput debug-events --show-keycodes` or `wev`. If the key itself sends nothing or twice, it's the hardware: cleaning, or a new keyboard. An external one tells you at once.
- Accents and signs (é, ñ, „“, €): a Compose key (`compose:ralt` or `compose:caps` in the xkb options), or a layout with dead keys (`us(altgr-intl)`).

## Other keys do other things

- Only Caps Lock, Ctrl, Alt: xkb options, everywhere and simple: `caps:escape`, `ctrl:nocaps`, `caps:ctrl_modifier`. GNOME: `gsettings set org.gnome.desktop.input-sources xkb-options "['caps:escape']"`.
- More (layers, tap and hold, one device only): **keyd**, a small service below everything, works on X11, Wayland and the console. `/etc/keyd/default.conf`: `[ids]` `*` `[main]` `capslock = overload(control, esc)`. Its way out if something goes wrong: Backspace+Escape+Enter together.
- Mouse buttons: `input-remapper`, Piper for gaming mice, `logiops` or Solaar for Logitech.

`xmodmap` is of yesterday and doesn't work on Wayland.

## Mouse and touchpad

- Speed and acceleration: in the desktop's settings; GNOME `org.gnome.desktop.peripherals.mouse speed` (-1 to 1) and `accel-profile 'flat'`.
- Wheel too fast: rarely offered. In Firefox `mousewheel.default.delta_multiplier_y`; on KDE a setting; else `imwheel` (X11), or the high-resolution wheel switched off in Solaar.
- Touchpad dead: a key like Fn+F9 switched it off; `i2c_hid` in the kernel log; after suspend `modprobe -r i2c_hid_acpi && modprobe i2c_hid_acpi`. New laptops need a new kernel.
- Tap to click, two fingers, "disable while typing": settings, or a file in `/etc/X11/xorg.conf.d/` with `Driver "libinput"` on plain X11.
- The hand touches it while typing: switch on "disable while typing" and raise the palm threshold (a libinput quirk).

Let them try every change themselves; you can't feel it. Make it last over a restart, and say which file or setting holds it.
