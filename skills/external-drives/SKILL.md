---
name: external-drives
description: Get a USB stick, SD card or external disk recognised, readable and writable, format it, or make a bootable stick. Use for "doesn't show up", "read-only" or "which format?".
license: MIT
metadata:
  title: USB sticks and disks
  group: computer
  credit: Chuck
  hint: "sticks, cards, disks: format, mount, read-only"
  errors: wrong fs type, unknown filesystem type
  when: usb stick/usb drive/usb disk/flash drive/pendrive/thumb drive/sd card/memory card/external drive/external hard drive/external disk/hard drive + doesnt show up/not show/not recognized/not recognised/not detected/read only/cant write/wont mount/format/bootable/so windows can read/not found/wont open/cant open/permission/safely/@broken/encrypt, bootable + stick/usb/iso, exfat/ntfs + format/mount/read only/@broken
---

# USB sticks and external disks

```pc
lsblk -o NAME,SIZE,FSTYPE,LABEL,RO,MOUNTPOINTS,MODEL,TRAN; journalctl -k -n 40 --no-pager | grep -iE 'usb|sd[a-z]|error|mount'
```

Pull it out, plug it in, look at `journalctl -kf` meanwhile: what does the system say?

## It doesn't show up

- Nothing in the log at all: cable (many only charge), hub without power, port; try one at the back and another computer.
- The log knows a disk, the desktop doesn't: no file system the system reads. `exfatprogs`, `ntfs-3g` or the kernel's `ntfs3`, `hfsprogs`, `cryptsetup` for encrypted ones. `lsblk` shows the type.
- `I/O error`, sizes that change, 0 bytes: it's dying. Data first: ```skill file-recovery```. No formatting "to repair it".
- 2.5" disks need more power than some ports give: another port, a Y cable.

## It can't be written to

1. SD cards have a tiny switch at the side.
2. NTFS that Windows left asleep (fast startup) is read-only by design. Shut Windows down properly, or as a last resort `ntfsfix -d`.
3. ext4: it belongs to root. `chown` its top folder to the user, don't use `chmod 777`.
4. Went read-only in the middle of work: an error on it. Save the data, then `fsck` unmounted.
5. A stick that stays read-only whatever you do has locked itself at the end of its life.

## Which format

- **exFAT**: Windows, Mac, Linux, TVs, no limit on size. The right one for most sticks.
- **FAT32**: old radios, cameras and printers; no file over 4 GB.
- **ext4**: only Linux; keeps rights and links; right for backups. **NTFS**: mainly for Windows.

**Formatting wipes everything.** Show the line of `lsblk` with name, size and model, let them confirm *that* device, look whether something is on it. Then `umount`, `wipefs -a /dev/sdX`, one partition with `parted`, `mkfs.exfat -L NAME /dev/sdX1`. Always the whole name, never from memory: sda and sdb change places between restarts.

## A stick to start from

`sha256sum` of the ISO against the maker's page. Then Ventoy (several ISOs on one stick, copied like files), or `dd if=x.iso of=/dev/sdX bs=4M status=progress oflag=sync`, to the **device**, not to a partition. Windows' ISO doesn't work with `dd`: Ventoy or WoeUSB.

Before they pull it out: `sync` and `udisksctl power-off -b /dev/sdX`. Done when a file was copied over, taken out, plugged in again and still compares (`cmp`).
