---
name: wont-boot
description: Get a Linux computer going again that doesn't start, ends in a black screen, in GRUB or in emergency mode. Use for boot problems, also when working from a USB stick.
license: MIT
metadata:
  title: It won't start
  group: computer
  credit: Chuck
  when: won't boot, wont boot, doesn't boot, not booting, doesn't start up, grub rescue, emergency mode, kernel panic, boot loop, stuck at boot, lost grub, windows removed grub, computer/pc/laptop/linux/machine/system/ubuntu + doesnt start/wont start/not start/doesnt turn on/wont turn on/stuck at the logo/stuck at + start/boot/turn on/starts/logo, boots/booting/boot + emergency mode/stuck/black/loop/fails/broken/@broken, after the update + black screen, grub + rescue/@broken, only see + black screen, blinking cursor/blank screen/black screen/nothing on the screen + turn it on/when i start/on boot/boot/start/@pc, only get a black screen, just a black screen, only a black screen, nothing happens when i turn it on, @pc + wont turn on/doesnt turn on/wont start/doesnt come up/no longer starts/restarts by itself/reboots in a loop
---

# It doesn't start

Chuck runs on it, on another computer, or from a live stick. If the user has to do it by hand, give **one step at a time** and ask what they see, best with a photo (```look```).

**Their data come first.** Before repairing a file system or a partition: is there a backup? From the stick, copy what matters first. Never format, never `fsck` something mounted, never write a partition table on suspicion.

## How far does it get?

| They see | Likely |
|---|---|
| nothing, not even the maker's logo | hardware: power, memory, screen. Not a matter for Linux |
| the logo, then "no bootable device" | boot order, disk not seen, boot entry gone |
| `grub>` or `grub rescue>` | GRUB doesn't find its files |
| text, then a stop, "emergency mode" | a disk in `/etc/fstab` that is missing, or a damaged file system |
| "kernel panic … unable to mount root" | no initramfs for this kernel, wrong UUID |
| black after the start, but Ctrl+Alt+F3 gives text | graphics or the login screen |
| the login comes back again and again | home full, wrong owner of `~/.Xauthority`, the session crashes |

## The easy ways first

1. In GRUB (hold Shift or tap Esc): **older kernel** under "Advanced options". Works? Then it's the new kernel or its driver.
2. `e` in GRUB, at the end of the `linux` line: `nomodeset` (graphics), or `systemd.unit=multi-user.target` (no desktop). F10 starts. It holds only this once.
3. Emergency mode: `journalctl -xb -p err`, `systemctl --failed`. A missing disk: comment its line in `/etc/fstab` out, or give it `nofail`; first `mount -o remount,rw /`.
4. Full disk: ```skill disk-space```.

## From a live stick

```
lsblk -f                               # which one is the system, which the EFI part (vfat)?
sudo mount /dev/ROOT /mnt              # btrfs often: -o subvol=@ (openSUSE, Fedora: other names)
sudo mount /dev/EFI /mnt/boot/efi      # or /mnt/boot, as /mnt/etc/fstab says
for d in dev proc sys run; do sudo mount --rbind /$d /mnt/$d; done
sudo chroot /mnt /bin/bash
```
Encrypted: `cryptsetup open` first, with their password (they type it). Then, inside:
- Read what happened: `journalctl -D /var/log/journal -b -1 -p err`; the package manager's log: was an update broken off? Finish it (`dpkg --configure -a && apt -f install`, `pacman -Syu`, `dnf distro-sync`).
- initramfs: `update-initramfs -u -k all`, `mkinitcpio -P`, `dracut --regenerate-all --force`.
- Boot loader: `grub-install --target=x86_64-efi --efi-directory=/boot/efi` and `update-grub` or `grub-mkconfig -o /boot/grub/grub.cfg` (Fedora: don't run `grub2-install` on EFI, reinstall `grub2-efi-x64 shim-x64`); systemd-boot: `bootctl install`.
- Boot entries: `efibootmgr -v`. Windows likes to put itself first: change the order.

Disk or file system: `smartctl -a`, then `fsck` only unmounted; btrfs: `btrfs check --readonly`, never `--repair` without a copy.

## At the end

Start it twice. Say what it was, and what prevents it: keep an older kernel, snapshots, a live stick in the drawer, a backup (```skill backups```).
