---
name: old-computer
description: Make an old or weak computer useful again with the right Linux, cheap parts and a few settings. Use when a machine is slow, has little memory or can't run Windows 11.
license: MIT
metadata:
  title: New life for an old computer
  group: computer
  credit: Chuck
  hint: light systems, SSD, memory
  when: old laptop/old pc/old computer/year old laptop/year old pc/years old/old netbook/old macbook/weak + usable/again/linux/windows 11/slow/faster/what can i do/revive/worth/save/runs on/light/lightweight, 2 gb of ram/4 gb of ram/1 gb of ram/little ram/2gb/4gb ram + linux/runs/which/laptop/distro, lightweight + linux/distro/desktop, too weak/too old + windows/computer/laptop/pc, windows 11 + not supported/cant run/no tpm/too old, old windows xp/windows xp/windows 7/windows vista/pentium/core 2 duo/old laptop/old pc/old computer/old notebook/ancient laptop + still/something/use/revive/linux/faster/useful/for what, year old/years old + netbook/laptop/pc/computer/notebook/machine + linux/life/faster/use/still/slow/revive, old + windows xp/windows 7/windows vista + computer/pc/laptop/machine
---

# New life for an old computer

## What is it?

```pc
sudo dmidecode -s system-product-name; lscpu | grep -E 'Model name|^CPU\(s\)|op-mode'; free -h; lsblk -d -o NAME,SIZE,ROTA,MODEL
sudo dmidecode -t memory | grep -E 'Size|Type:|Maximum|Number Of'; upower -i $(upower -e | grep -m1 BAT) | grep -E 'capacity|full'
sudo smartctl -H /dev/sda; sensors 2>/dev/null | head
```

`ROTA 1` is a spinning disk. That is nearly always the brake, not the processor.

## What is worth money

1. **An SSD for 20 to 30 euros** makes a ten-year-old laptop feel new. Nothing else comes near. 2.5" SATA fits nearly every one from 2008 on.
2. **Memory to 8 GB**: used, often 10 to 15 euros. Check type (DDR3, DDR3L, DDR4) and the maximum. Web pages want it.
3. A battery when it lasts under half an hour; dust out of the fan, new thermal paste when it's loud and hot (```skill slow-pc```).

Not worth it: dual-core Atoms and Celerons from before 2012 with memory soldered on, a broken screen on a cheap one. Say so. A used business laptop (ThinkPad, Latitude, EliteBook, 6 to 8 years old) costs little and is better in everything.

## Which system

- **8 GB and SSD**: any; Mint or whatever they like.
- **4 GB**: Mint XFCE, Xubuntu, Fedora or Debian with XFCE, or LXQt.
- **2 GB**: Debian with LXQt, Lubuntu, antiX, MX with Fluxbox. The system will fly, the browser won't: two or three tabs.
- **1 GB or 32 bit**: antiX, Debian 12 (Debian 13 no longer installs on 32 bit). Writing, music, terminal, a small server; no YouTube in the browser.
- ChromeOS Flex for people who only want a browser, if the device is on Google's list.

The support time counts: something with five years ahead. Let them try it from the stick first: Wi-Fi, sound, sleep, screen brightness. Broadcom Wi-Fi often needs a cable once for its driver.

## Settings that help

- `zram` for compressed memory (`zram-generator`, `zram-tools`), swappiness 100 or more with it. It's the best trick with little memory.
- uBlock Origin in the browser: half the load of today's web is advertising. An add-on that puts tabs to sleep, `h264ify` when videos stutter.
- Few things at startup, no effects in the desktop, light programs: Falkon, AbiWord, mpv instead of the web player.
- SSD: `fstrim.timer` on.

## What else it can become

Server for photos and backups, ad blocker for the home, TV box, writing machine without distraction, a computer for children, a music player. ```skill home-server```. Watch the electricity: an old desktop at 80 watts all year costs more than a small new one.

**Their old data first**: copy it before anything is installed. Passing it on: `blkdiscard` or `nwipe` the disk.
