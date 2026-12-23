---
name: file-recovery
description: Bring back deleted, overwritten or formatted-over files and save data from a dying disk or card. Use when something was lost by mistake or a drive fails.
license: MIT
metadata:
  title: Getting lost files back
  group: computer
  credit: Chuck
  hint: deleted files, broken cards, dying disks
  when: =deleted + by mistake/by accident/accidentally/get it back/get them back/bring back/folder/recover/undo/restore, recover + files/photos/pictures/data/sd card/usb/folder/documents/deleted/thesis, formatted + wrong/by mistake/lost/accidentally, formatted the wrong, hard drive/disk/drive/hdd/ssd + clicking/dying/data off/failing/get the data/broken and, lost my/i lost/are lost/are gone/lost all + files/photos/pictures/documents/folder/thesis, sd card/memory card + broken/recover/corrupted/unreadable/damaged/lost, undelete, overwrote/overwritten + file/document/by mistake, emptied + trash/bin/recycle bin, card/usb stick/disk/drive/stick + needs to be formatted/need to format/asks to format/wants to format/must be formatted, recover/restore/get back/rescue + deleted/lost/erased/formatted + sd card/card/usb/stick/disk/files/photos/from
---

# Getting files back

**Stop writing to that disk now.** Deleted data is still there until something new lies on it. No installing, no downloading, no "let me just try" on the same drive. For the system disk that means: work from a live stick, or at least recover **onto another disk**.

## The easy places first

1. ```undo kept``` when Chuck did it. The Trash (`gio list trash://`), and `.Trash-1000` on USB sticks.
2. The program's own copy: LibreOffice › Tools › Options › Paths › Backups, `~`-files, `.swp`, the browser's downloads, the editor's local history, a mail it was once attached to.
3. The cloud: Nextcloud, Dropbox, Google Drive and OneDrive keep deleted files and old versions for 30 days and more, on their web page. Phones: "Recently deleted".
4. Snapshots and backups: `timeshift --list`, `snapper list`, `btrfs subvolume list`, `~/.snapshots`, the backup disk in the drawer.
5. **Still open in a program?** Then it can be copied out: `lsof +L1 | grep deleted`, `cp /proc/<pid>/fd/<n> /other/disk/`.

## A drive that is dying

Clicking, `I/O error`, `smartctl -a` with *Reallocated*, *Pending* or *Uncorrectable* rising: every minute it runs counts. **No `fsck`, no scanning on it.** Copy it once, then work on the copy:

```
ddrescue -d -n /dev/sdX /big/disk/rescue.img /big/disk/rescue.map
ddrescue -d -r3 /dev/sdX /big/disk/rescue.img /big/disk/rescue.map
```

Check the direction twice (`lsblk`): source first, target second. The wrong way round is the end. The image needs as much room as the drive is big. If it knocks or isn't found any more, and the data is worth money or tears: switch it off, a data recovery firm, no more tries at home. Say so.

## Deleted or formatted

On the image, or on the device mounted read-only:

- **testdisk**: lost partitions, deleted files on FAT, exFAT, NTFS, with their names. First choice for USB sticks and cards.
- **photorec**: finds photos, films and documents by what they look like, without names. Works on nearly everything, also after formatting. Result into a new folder on another disk, then sorted by kind and date (`exiftool -d %Y-%m-%d …`).
- **ext4**: `extundelete` or `ext4magic`, unmounted, soon after. **btrfs**: `btrfs restore`. **NTFS**: `ntfsundelete`.
- **SSDs**: TRIM really wipes deleted blocks, often at once (`fstrim.timer` weekly). Honest words: little hope there, except from snapshots.

Both are programs that ask: ```bg start rescue terminal```.

## At the end

Open samples: a photo that has a preview may still be half grey. Count what came back and what didn't. Then ```skill backups```, today rather than tomorrow.
