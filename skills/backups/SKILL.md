---
name: backups
description: Set up backups that run by themselves and can really be restored, or rescue deleted files. Use when the user wants a backup, moves to a new disk or has lost files.
license: MIT
metadata:
  title: Backups
  group: computer
  credit: Chuck
  when: deleted by accident, accidentally deleted,  timeshift, clone my disk, set up backups, set up a backup, back up my, backup my, automatic backup, automatic backups, a backup of my, my backup, my backups, backup/backups/back up + @get/@make/everything/files/drive/disk/automatic/every night/photos/regularly/computer/laptop, saves my files/save my files/copy my files + automatically/every, never lose + photos/files/data/pictures/anything, saves my files automatically, save my files automatically, no copy/no copies/only copy/dont have a copy/never made a copy, what if/in case/if my/when my + ssd/disk/laptop/drive/computer/house + dies/breaks/fails/burns/stolen, copy/sync/save + home folder/documents/photos/files/everything + nas/external/every sunday/every week/usb disk/every night/regularly
---

# Backups

## Something is lost right now?

**Write nothing more to that disk**: no installing, no saving, best switch it off.
1. Trash (`~/.local/share/Trash`, `.Trash-1000` on other disks), `chuck kept` (what Chuck deleted), old versions in the program, cloud, `git reflog`, snapshots (`sudo btrfs subvolume list /`, Timeshift, `.snapshots`), another device.
2. Still open in a program? `sudo lsof +L1`, then `cp /proc/<pid>/fd/<n>`.
3. Otherwise from another system: an image of the disk first (`ddrescue`, onto **another** disk), then `photorec` or `testdisk` on the image. On an SSD there is often nothing left after TRIM; say so. A disk that clicks belongs to a firm.

## Set one up

Ask only: what must never be lost, and where to (an external disk, NAS, a rented server, a cloud)? Suggest: **3** copies, on **2** kinds of thing, **1** of them out of the house. A second folder on the same disk is none, nor is syncing or RAID: they copy the deletion, too.

- **Files**: restic or BorgBackup (encrypted, only what is new, many versions). With a window: Pika Backup, Déjà Dup, Vorta.
- **The system**, to go back after a bad update: Timeshift or Snapper. That's no backup of the files.

```pc
export RESTIC_REPOSITORY=/run/media/$USER/Backup/restic RESTIC_PASSWORD_FILE=~/.config/restic/password
restic init
restic backup ~ --exclude-caches --exclude ~/.cache --exclude '**/node_modules' --exclude '**/target' --exclude ~/.local/share/Steam --exclude ~/.local/share/Trash
restic forget --keep-daily 7 --keep-weekly 5 --keep-monthly 12 --prune
```
- **The password** belongs somewhere else as well (password manager, paper): without it the backup is lost, and no one can help. Tell them clearly.
- Databases and virtual machines: dump or pause first.
- Lists that make a new start easy: installed packages, `~/.config`, `/etc`.

## By itself

A systemd user timer: `OnCalendar=daily`, `Persistent=true`; the service has `ExecCondition` or a mount check, so that it doesn't write into an empty folder when the disk isn't there. **It must say when it fails**: `OnFailure=` with `notify-send`, or ```daemon every sunday at 18:00: is the newest backup younger than a week?```

## Only now it's a backup

Restore something: a folder to `/tmp/try`, compare with `diff -r`. `restic check`. Show the user how they get one file back, in one command. Say what is *not* in it.
