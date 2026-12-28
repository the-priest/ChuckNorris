---
name: mac-help
description: "Repair and set up a Mac: storage, slow or hanging apps, updates, permissions, Time Machine, Homebrew and keys that are elsewhere. Use when the trouble is on macOS."
license: MIT
metadata:
  title: Help with a Mac
  group: computer
  credit: Chuck
  when: "macos/macbook/mac mini/imac/homebrew/time machine/finder/apple silicon/spotlight, my mac/the mac/a mac/on mac/on my mac + @broken/slow/help/full/install/uninstall/update/how"
---

# A Mac

Which? › About This Mac: chip (Apple M… or Intel) and version; much depends on both. **Time Machine first**, before anything heavy.

## Slow or full

- *Activity Monitor*, sorted by CPU and by memory pressure (yellow, red). `mds_stores`, `photoanalysisd` after an update: finds itself in a day.
- Storage: System Settings › General › Storage. Usual: `~/Library/Developer`, phone backups, *Photos* in full, Trash, snapshots (`tmutil listlocalsnapshots /`). `brew install ncdu && ncdu -x ~`. "System Data" shrinks after a restart and when there's need.
- Login items: General › Login Items & Extensions. "Cleaner" programs aren't needed.

## Something hangs

1. ⌥⌘Esc: end the app. Still: `~/Library/Containers/<id>`, `~/Library/Preferences/<id>.plist` moved to the desktop.
2. Start again. Then **safe mode** (M: hold the power button, choose the disk with ⇧ held; Intel: ⇧ while starting).
3. A new user: works there? Then something in the account.
4. Disk Utility › First Aid.
5. Install macOS over it from *Recovery* (M: hold the power button; Intel: ⌘R): keeps the data.

Intel only: SMC and NVRAM (⌥⌘PR) reset for battery, fan, sound, brightness.

## Usual matters

- **"Can't be opened, unidentified developer"**: only if you trust its source: System Settings › Privacy & Security › *Open Anyway*. "Damaged": `xattr -dr com.apple.quarantine App.app`, same condition.
- **App sees no files, microphone, screen**: Privacy & Security, switch it on, start the app anew. Terminal: *Full Disk Access*.
- **Update won't**: space (30 GB), power, safe mode, or `softwareupdate --fetch-full-installer`.
- **Bluetooth, Wi-Fi**: off and on, forget the network, new "location" in the network settings.
- **External disk read-only**: it's NTFS. For both worlds exFAT.
- **Two fingers scroll the wrong way**, keys: `Keyboard`, `Trackpad`; *Karabiner* for the rest.

## For somebody from Linux or Windows

⌘ is Ctrl. ⌘Space finds everything. ⌘⇧4 screenshot, then space for a window. `@` is ⌥L on a German keyboard. Closing the window doesn't quit: ⌘Q. Full paths: ⌥⌘P in Finder, ⌘⇧. shows hidden files. The tools are BSD's: `sed -i ''`, `date -v`; `brew install coreutils gnu-sed`.

Homebrew: `/opt/homebrew` on M, `/usr/local` on Intel: two in one PATH make trouble. `brew doctor`, `brew bundle dump` keeps the list.

Selling it: sign out of iCloud, then *Erase All Content and Settings*. Names of the buttons in the user's language.
