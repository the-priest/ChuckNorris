---
name: new-pc
description: Set up a fresh Linux computer, or move from Windows, Mac or an old machine with programs, files and settings. Use after an install, for a new laptop or when switching to Linux.
license: MIT
metadata:
  title: A new computer
  group: computer
  credit: Chuck
  when: fresh install, just installed linux, switch to linux, switching to linux, move from windows, coming from windows, set up my computer, which distro, set up my laptop, my new pc, my new laptop, my new computer, a new laptop with, just installed + linux/ubuntu/mint/fedora/arch/debian/cachyos/what, what should i do first + linux/ubuntu/installed, which linux + best/for me/should/windows/beginner, set up + new laptop/new computer/new pc/new machine, new laptop/new pc/new computer + set up/what now, switch + from windows to linux, switched from/came from/moved from/coming from/just switched + windows/mac/macos, new to linux/new on linux/linux beginner/never used linux/first time on linux, just installed/fresh install/freshly installed + first/what now/what next/what should/tips, new laptop/new pc/new computer/new machine/brand new laptop + ready/set up/get started/what first/prepare/install
---

# A new computer

Ask in one message: what will you do with it, what do you miss from the old one, is there another system on it that has to stay? Then show the plan, and do it in one go.

**Which Linux?** For beginners Linux Mint or Ubuntu; newest graphics card and games: Fedora, Bazzite, CachyOS; old and weak: Mint Xfce, MX Linux; like Windows to look at: anything with KDE. One recommendation, not a list. Try it from the stick first: Wi-Fi, sound, sleep, brightness.

## In this order

1. **Bring it up to date**, restart. Firmware: `fwupdmgr refresh && fwupdmgr get-updates` (install only on mains power, and ask).
2. **`check`**: what does it say? Drivers: ```skill graphics```, Wi-Fi, sound, webcam, fingerprint, sleep and waking up (try it!), function keys, touchpad.
3. **Codecs and fonts**: `ubuntu-restricted-extras`, RPM Fusion with `ffmpeg`, `noto-fonts` with CJK and emoji.
4. **Programs**: from the distribution first, else Flathub. Never from any site that turns up in a search. What replaces what: Office → LibreOffice or OnlyOffice; Photoshop → Krita, GIMP, Photopea; Outlook → Thunderbird; Notepad++ → Kate; what exists only for Windows: ```skill gaming``` (Wine), or a virtual machine.
5. **Files** from the old one: over the network with `rsync -avh --info=progress2`, or from its disk (mounted read-only). Count and compare afterwards. Delete nothing on the old one.
   - Browser: sign in to its sync, or copy the profile folder. Thunderbird: the whole `~/.thunderbird`. Passwords: their manager; never through a text file that stays around.
   - From Windows: BitLocker needs its key; Fast Startup must be off, or the disk stays read-only.
6. **Safe**: firewall on, automatic security updates, screen lock, disk encryption (only at install), ```skill backups``` with the first backup today.
7. **Comfortable**: scaling, night light, keyboard layouts, default programs, shortcuts as they know them, a printer. On a laptop ```skill battery```.

## Two systems on one disk

Backup first. Shrink Windows from inside Windows. An EFI partition for both is fine. Windows sets the clock to local time: `timedatectl set-local-rtc 0` here, and UTC there.

## Leave it tidy

Write down what you installed and set, in `~/Documents/my-computer.md`, so that it could be done again. Show them the five things that they'll need: where programs come from, how to update, where the files are, how to get help from you, how to get a file back.
