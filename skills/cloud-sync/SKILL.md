---
name: cloud-sync
description: "Use Google Drive, OneDrive, Dropbox, Nextcloud or iCloud on Linux: mount or sync, conflicts, limits, encryption and moving out. Use when a cloud won't sync or files should be in one."
license: MIT
metadata:
  title: Clouds on Linux
  group: computer
  credit: Chuck
  when: "google drive/onedrive/dropbox/nextcloud/icloud/rclone/pcloud/mega sync/owncloud/proton drive"
---

# Clouds on Linux

**Sync** (a real copy on the disk, works offline, deleting deletes everywhere) or **mount** (only looks like a folder, needs the net)? Ask which is meant.

- Dropbox, Nextcloud, pCloud, MEGA: have a program of their own.
- **OneDrive**: `onedrive` (abraunegg): `onedrive --sync --dry-run` first, then the user service.
- **Google Drive**: no program. In GNOME and KDE through *Online Accounts* for a look; else rclone.
- **iCloud**: photos and Drive in the browser; rclone can do Drive, with trouble.
- All of them: **rclone**.

## rclone

`rclone config` (the user signs in in the browser), then:

```
rclone lsd drive:                                   # is it there?
rclone copy ~/Documents drive:Documents -P          # adds, deletes nothing
rclone sync ~/Documents drive:Backup --dry-run      # makes the target THE SAME: deletes there!
rclone bisync ~/Work drive:Work --resync            # both ways, first time
rclone mount drive: ~/Drive --vfs-cache-mode full   # as a folder
```

`sync` in the wrong direction empties a cloud: always `--dry-run`, and `--backup-dir drive:old` with it. As a service: ```skill services```. Google: an own *client id* makes it much quicker.

## Doesn't sync

1. What does its own status say; is there room, **there** as well?
2. Names: `:` `?` `*` `|`, a space at the end, two names that differ only in capitals, longer than 255.
3. Conflict files (`(conflicted copy)`): two devices without a net. Compare (`diff`, date, size), put together by hand, then delete.
4. Thousands of small files (`node_modules`, `.git`): don't belong in a cloud. Leave them out; projects go into git. Databases, mail folders and virtual machines while running: neither.
5. `inotify` limit: `fs.inotify.max_user_watches=524288`.
6. Signed out after a change of password: sign in again.

## Private

They can read it, unless you encrypt: **Cryptomator** (folder, works on the phone, too), `rclone crypt`. The password isn't kept anywhere: write it down.

A cloud is no backup; one account that is closed, and everything's gone. ```skill backups```.

## Move out

Copy, don't move. Google documents aren't files: export (Takeout, `--drive-export-formats docx,xlsx`). Photos: dates and albums stand in JSON beside them (`exiftool`, *immich-go*). Count and compare (`rclone check a: b: --one-way`), keep the old one for a month, only then delete. And: shared folders belong to somebody else and don't come along.
