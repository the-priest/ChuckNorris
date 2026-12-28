---
name: windows-help
description: "Repair and set up a Windows PC, for the user or somebody they help: updates that fail, blue screens, slow start, sfc and DISM, printers, winget. Use when the trouble is on Windows itself."
license: MIT
metadata:
  title: Help with Windows
  group: computer
  credit: Chuck
  when: "windows update/blue screen/bsod/powershell/task manager/regedit/registry editor/winget/windows defender/device manager/control panel, windows pc/windows laptop/windows computer/on windows + @broken/slow/help/fix/install/uninstall/clean, dads/moms/mums/friends/colleagues + windows, windows 10/windows 11 + slow/crash/crashes/error/fails/stuck/fix/freezes/wont start/hangs"
---

# A Windows PC

(To Linux: ```skill new-pc```. Both on one PC: ```skill dual-boot```. Reach it from here: ```on <device>``` when it is connected, or say the steps one by one.)

Which one? *Win+R*, `winver`. Windows 10 gets no more updates since October 2025 (paid or registered ones aside): say so.

**Copy first** what can't be replaced. Then the harmless before the heavy.

## Slow

Task Manager (Ctrl+Shift+Esc) sorted by processor, memory, disk; *Startup apps*: off with what isn't needed. Disk full (Settings › Storage), a hard disk instead of an SSD (the change does more than anything), two virus scanners, 4 GB of memory. "PC cleaner" and "driver updater" programs: **remove**, they are the trouble.

## Broken

In a terminal as administrator, in this order:

```
DISM /Online /Cleanup-Image /RestoreHealth
sfc /scannow
chkdsk C: /scan
```

- **Update fails**: 20 GB free? USB things off, start again, *Settings › System › Troubleshoot › Windows Update*. Then look up the code (0x80070…). Last: *Fix problems using Windows Update* (reinstalls, keeps everything).
- **Blue screen**: the name (`IRQL_NOT_LESS_OR_EQUAL`) and the file. *Reliability Monitor* shows since when; what was new then? Driver back, memory test (`mdsched`), `Get-PhysicalDisk | Get-StorageReliabilityCounter`.
- **Doesn't start**: hold the power button three times → repair menu → *Startup repair* → *Uninstall updates* → *Safe mode* (F4) → *System restore*. It asks for the BitLocker key: account.microsoft.com/devices/recoverykey.
- **Program hangs or won't go**: `Get-Process name | Stop-Process`; uninstall in Settings, leftovers with `winget uninstall`.
- **Printer**: remove it, `Restart-Service Spooler`, add it again with its driver.
- **No internet**: *Network reset*, `ipconfig /flushdns`, `netsh winsock reset`.
- **Profile broken, menu dead**: a new user account, files over.

## Set up well

`winget install Mozilla.Firefox VideoLAN.VLC 7zip.7zip`, `winget upgrade --all`. The built-in Defender is enough. Every day without administrator rights. Fewer ads: Settings › Privacy and Personalisation. "Debloat" scripts from the net change hundreds of things that nobody finds again: no.

New from scratch: *Reset this PC* › cloud download; or the stick from Microsoft's Media Creation Tool. The key sticks to the hardware or the account. No "activators": that's where the viruses are.

Name buttons as they stand there **in the user's language**, one step at a time, and wait what they see.
