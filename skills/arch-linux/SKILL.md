---
name: arch-linux
description: "Look after Arch, CachyOS, EndeavourOS or Manjaro: pacman, the AUR, keys and mirrors, .pacnew files, broken updates and going back. Use when pacman fails or an Arch update broke something."
license: MIT
metadata:
  title: Arch, CachyOS and family
  group: computer
  credit: Chuck
  hint: "pacman, AUR, broken updates"
  errors: "failed to commit transaction, invalid or corrupted package (pgp signature), unable to lock database, exists in filesystem"
  when: "pacman/arch linux/archlinux/cachyos/endeavouros/manjaro/yay/paru/makepkg/pkgbuild error/mkinitcpio/pacnew/arch wiki, aur + package/helper/build/install/broken, unable to lock database/failed to commit transaction, cachyos update/arch update/cachyos + broke/broken/update/wont, pacman keys/pacman key/archlinux keyring, pacman + key/keys/signature/mirrors/mirrorlist + broken/invalid/error/slow"
---

# Arch and its family

The system as a whole is up to date, or it isn't Arch. **Never `pacman -Sy <package>`** (half an update breaks libraries): always `-Syu`.

## Update

1. Read the news: archlinux.org (CachyOS: its own as well). *Manual intervention* stands there.
2. `sudo pacman -Syu`, read the questions, don't close the window. AUR afterwards: `paru -Sua`, read what changed in the PKGBUILD: anybody can write there.
3. `sudo pacdiff` for `.pacnew`: new settings beside your old ones. Never leave `/etc/pacman.conf`, `mkinitcpio.conf`, `passwd`, `sudoers` unread.
4. New kernel: start again. Until then USB sticks and the like may not work: their modules are gone.

A snapshot before (Btrfs with `snapper` or Timeshift; CachyOS has it ready, also in the boot menu) turns an accident into two minutes.

## pacman says

- `unable to lock database`: does another one run (`pgrep -a pacman`, a shop)? Only if not: `sudo rm /var/lib/pacman/db.lck`.
- `signature … is invalid / unknown trust`: is the clock right? `sudo pacman -Sy archlinux-keyring` (CachyOS: also `cachyos-keyring`) `&& sudo pacman -Su`: the one case for `-Sy`. Else `sudo pacman-key --init && sudo pacman-key --populate`.
- `exists in filesystem`: whose is it (`pacman -Qo /path`)? Nobody's: move it away. Not `--overwrite '*'`.
- `could not satisfy dependencies`, `breaks dependency`: usually an AUR package that has to be built anew, or one that was replaced: remove it, update, install again.
- 404, slow: `sudo reflector --latest 20 --protocol https --sort rate --save /etc/pacman.d/mirrorlist`; CachyOS: `cachyos-rate-mirrors`.
- `error while loading shared libraries` in an AUR program: `paru -S --rebuild <name>`. Python ones after a new Python: `pacman -Qqo /usr/lib/python3.*/ | paru -S --rebuild -`.
- Disk full in between: `sudo paccache -rk1`.

## Back

- One package: `sudo pacman -U /var/cache/pacman/pkg/name-old.pkg.tar.zst`, or from archive.archlinux.org (`downgrade`). Into `IgnorePkg` for a few days, not for ever.
- All of it: the snapshot. The kernel only: have `linux-lts` beside it, always.
- **Doesn't start any more**: USB stick, `mount` (Btrfs: `-o subvol=@`), `arch-chroot /mnt`, then `pacman -Syu`, `mkinitcpio -P`, boot entry (`grub-mkconfig`, `bootctl update`, `limine-update`). ```skill wont-boot```.

## Tidy

`pacman -Qdtq` nobody needs these (look, then `sudo pacman -Rns -`), `pacman -Qe` what you wanted yourself, `pacman -Qm` from the AUR or gone. Keep the list: `pacman -Qqe > packages.txt`.

Look it up in the Arch wiki first; it's better than any memory. Manjaro holds packages back: the AUR may be ahead of it, that's where its troubles come from.
