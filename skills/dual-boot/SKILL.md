---
name: dual-boot
description: "Put Linux and Windows on one computer safely: make room, install beside each other, fix the boot menu and the clock. Use for dual boot, shrinking a partition or a lost boot menu."
license: MIT
metadata:
  title: Linux and Windows side by side
  group: computer
  credit: Chuck
  hint: Linux next to Windows
  when: dual boot, windows + next to linux/beside linux/alongside/keep my windows/keep windows/partition/side by side/as well as linux/boot menu/clock/both, linux + keep my windows/keep windows/next to windows/beside windows/alongside, clock/time + wrong + windows, partition + smaller/shrink/resize/bigger, install windows, windows + linux/ubuntu/mint/fedora/arch + same machine/same computer/same laptop/same pc/side by side/both/at the same time/one disk/second disk, ubuntu/linux/mint/fedora/arch/debian + next to windows/beside windows/alongside windows/besides windows/without losing windows/keep windows, windows + wiped/overwrote/removed/deleted/killed/destroyed/broke + grub/linux/boot menu/bootloader
---

# Two systems on one computer

**Partitions are where data dies.** Before anything is moved: a backup of everything that matters, on another disk, and one file from it opened. No backup, no resizing. Say it that plainly.

## See what is there

```pc
lsblk -o NAME,SIZE,FSTYPE,LABEL,MOUNTPOINTS,MODEL; [ -d /sys/firmware/efi ] && echo UEFI || echo BIOS
sudo parted -l; efibootmgr 2>/dev/null; mokutil --sb-state 2>/dev/null
```

Best of all: **a second disk**. Each system gets its own, nothing is resized, and the BIOS menu (F12, F8, Esc …) chooses. An SSD costs little; mention it.

## Linux beside Windows (the easy way round)

1. In Windows: switch off **fast startup** and hibernation (`powercfg /h off`), or its partition stays locked and gets damaged. BitLocker on (`manage-bde -status`)? The recovery key has to be written down **first**; changing the boot order may ask for it.
2. Shrink Windows' partition **with Windows' own disk management**, not from Linux. Leave the free space empty: 60 GB at least, 100 and more is better.
3. Start the Linux stick in UEFI mode. The installer offers "alongside". By hand: use the **EFI partition that exists**, don't format it; one ext4 or btrfs for `/`.
4. Boot menu: GRUB finds Windows with `os-prober` (`GRUB_DISABLE_OS_PROBER=false` in `/etc/default/grub`, then `update-grub` or `grub-mkconfig -o /boot/grub/grub.cfg`).

## Windows beside a Linux that is there

Windows puts itself first in the boot order, that's all; Linux isn't gone. Shrink Linux from a live stick (ext4 and btrfs shrink, **XFS can't**), install into the free space, then set the order back: `efibootmgr -o <Linux>,<Windows>`, or in the BIOS. If GRUB is really missing: ```skill wont-boot```.

## Both

- **Clock an hour or two off after Windows**: Linux keeps UTC, Windows local time. In Linux: `timedatectl set-local-rtc 1`. Cleaner in Windows: the registry value `RealTimeIsUniversal` = 1 under `HKLM\SYSTEM\CurrentControlSet\Control\TimeZoneInformation`.
- **Share files** on an NTFS or exFAT partition, not in Windows' system partition. Read-only NTFS: Windows is only asleep, shut it down properly.
- Big Windows updates may put Windows first again: once `efibootmgr -o`.

Resizing, formatting and changing the boot order are asked about each time, with the device's name and size said aloud. Done when both have started twice from the menu.
