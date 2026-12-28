---
name: app-wont-start
description: Find out why a program doesn't open, closes by itself or crashes on Linux, and get it going without losing its data. Use when an app does nothing, freezes or disappears.
license: MIT
metadata:
  title: A program won't start
  group: computer
  credit: Chuck
  hint: apps that crash or don't open
  when: firefox/chrome/chromium/brave/discord/spotify/libreoffice/thunderbird/steam/gimp/vlc/telegram/signal/slack/obs/zoom/blender/krita/app/program/application/browser + wont open/doesnt open/wont start/not open/not opening/doesnt launch/wont launch/closes by itself/crashes on start/crashes right after/crashes when i open/nothing happens/disappears/not responding/quits by itself, i click on + nothing happens, segmentation fault + when i open/start, closes/closing/quits/crashes/exits/vanishes/disappears + right after/immediately/at once/again/when i open/on start/on startup/straight away/as soon as/after opening + firefox/chrome/brave/spotify/discord/steam/app/program/window/libreoffice/gimp/it, discord/spotify/libreoffice/thunderbird/gimp/vlc/telegram/signal/slack/zoom/blender/krita/app/program/application + keeps crashing
---

# A program won't start

## Let it speak

Started from the menu, its errors go nowhere. Find out what the menu runs, and run that:

```pc
grep -h '^Exec' /usr/share/applications/*NAME*.desktop ~/.local/share/applications/*NAME*.desktop /var/lib/flatpak/exports/share/applications/*NAME*.desktop 2>/dev/null
pgrep -a NAME; journalctl --user -b -n 60 --no-pager | grep -i NAME; coredumpctl list --no-pager 2>/dev/null | tail -5
```

Then the command itself with `timeout 20 … 2>&1 | tail -40`. Nine times out of ten the reason stands there.

## The usual ones, in this order

1. **It runs already**, invisible or hung: `pgrep`. End *that* one (`kill`, only then `kill -9`), and remove a stale lock if there is one: `~/.config/<app>/SingletonLock`, Firefox' `lock` and `.parentlock` in the profile, and only when nothing of it runs any more.
2. **Disk full** or home not writable: `df -h ~; touch ~/.x && rm ~/.x`. Things owned by root in the home folder after a `sudo app`: `find ~/.config ~/.cache ~/.local -user root`.
3. **A library is missing or wrong** (`error while loading shared libraries`): a half-finished update. ```skill updates```.
4. **Its settings are broken.** Test it with fresh ones without touching the old: `firefox -P` with a new profile, `libreoffice --safe-mode`, for others rename the folder in `~/.config` to `.old`, start, look. If that was it, bring the settings back piece by piece.
5. **Graphics**: `--disable-gpu` for Electron and Chromium apps, `LIBGL_ALWAYS_SOFTWARE=1`, X11 instead of Wayland (`--ozone-platform=x11`, `QT_QPA_PLATFORM=xcb`, `GDK_BACKEND=x11`). If one helps, the driver is the matter: ```skill graphics```.
6. **Flatpak**: `flatpak run <id>` shows errors, `flatpak update`, `flatpak repair --user`, `flatpak override --show <id>`. Snap: `snap logs`, `snap refresh`.
7. **AppImage**: executable? `libfuse2` there? Otherwise `--appimage-extract-and-run`.

Crashed with a core dump: `coredumpctl info` names the library it died in. That and the version go into ```search```, with quotation marks around the odd part of the message. A program from last week that broke for everybody has a fix or a version to go back to.

## With care

Profiles hold passwords, bookmarks and mails. **Rename, never delete**, and say where the old one is. Reinstalling hardly ever helps, because the settings survive it.

Done when it opens from the menu, the way the user starts it, twice. Tell them the cause in one sentence.
