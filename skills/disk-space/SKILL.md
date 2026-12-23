---
name: disk-space
description: Find what fills a disk and free it without losing anything that matters. Use when a disk is full or nearly, "no space left on device" shows up, or the user wants to clean up.
license: MIT
metadata:
  title: Disk space
  group: computer
  credit: Chuck
  errors: no space left on device, disk quota exceeded
  when: disk is full, disk full, disk space, no space left, out of space, clean up my disk, clean up my computer, storage is full, running out of space, what takes up space, disk/ssd/drive/partition/storage/laptop/computer/pc/root + full/almost full/free up/gb free/make some room/make room/running out/gb left, storage + go/gone/eats/uses, no space left on device, clean up + disk/computer/pc/laptop/system, free up space, free up + space + disk/computer/laptop/pc/linux/system, gb/mb + left/free/what can go/to spare, partition/disk/ssd/drive/hdd/root/home partition + is at/almost full/filling up/nearly full/full, delete/clean + junk/room again/more room/caches/old kernels
---

# A full disk

## Which one, and full of what?

```pc
df -hT -x tmpfs -x devtmpfs -x squashfs -x overlay; df -i / /home 2>/dev/null; lsblk -o NAME,SIZE,FSTYPE,MOUNTPOINTS
sudo du -xhd1 / 2>/dev/null | sort -h | tail -15
du -xhd1 ~ 2>/dev/null | sort -h | tail -20
```

Go on into the biggest. `ncdu` shows it nicely if it's there. Watch for:
- **btrfs**: `df` misleads. `sudo btrfs filesystem usage /`, and snapshots (Timeshift, Snapper) keep what was deleted.
- `du` finds much less than `df`: a deleted file is still open (`sudo lsof +L1`; restart that program), or something lies under a mount point.
- Space there but no **inodes** left (`df -i`): millions of tiny files; find the folder.
- A small `/boot`: old kernels.

## What may go, in this order

Say how much each would give. What makes itself again needs no fear:

| What | How |
|---|---|
| Package cache | `sudo apt clean`, `sudo paccache -rk1` (or `pacman -Sc`), `sudo dnf clean packages`, `sudo zypper clean` |
| Packages nobody needs | `sudo apt autoremove --purge`; `pacman -Qdtq` to look first; `sudo dnf autoremove`. Read the list before you say yes |
| Old logs | `sudo journalctl --vacuum-size=200M`; a giant in `/var/log` has a cause: read its end |
| Flatpak, snap | `flatpak uninstall --unused`; old snap revisions (`snap list --all`, those marked disabled) |
| Docker | `docker system df`, then `docker system prune`. **Not** `--volumes`: data live there |
| Developers' leftovers | `target/`, `node_modules/`, `.venv` in projects not touched for long; `~/.cargo/registry`, `~/.npm`, `~/.gradle/caches`, `~/.cache/pip` |
| `~/.cache` | browsers' parts with the browser closed |
| Trash | theirs: ask, then `gio trash --empty` |

**Belongs to the user, so show it and ask**: downloads, videos, games (Steam: `~/.local/share/Steam/steamapps`), virtual machines, old backups, big files not opened for long:
`find ~ -xdev -type f -size +500M -printf '%s %TY-%Tm-%Td %p\n' | sort -rn | head -30`. The same file twice: `fdupes` or `rdfind -dryrun true`.

Never by hand: anything in `/usr`, `/var/lib`, `/lib/modules`, a database's files, `.git`.

## If nothing works any more because it's full

First make a little room with something surely worthless (package cache, one old log), then in peace.

## At the end

`df -h` before and after, what went, what you left for them to decide, and *why* it got full, so that it doesn't come back: offer ```daemon when disk / is above 90%: tell me what grew```.
