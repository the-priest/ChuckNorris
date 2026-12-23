---
name: iphone
description: "Connect an iPhone or iPad to a Linux computer: copy photos and files, back it up, and know what isn't possible. Use when an Apple phone or tablet is or should be connected."
license: MIT
metadata:
  title: iPhone and iPad with Linux
  group: computer
  credit: Chuck
  when: iphone/ipad/ios + photos/pictures/copy/connect/back up/backup/not recognized/recognised/files/transfer/from my/to this pc/@broken/music/full/space/sync/heic, airdrop, back up my iphone, backup my iphone, iphone backup, iphone/ipad + videos/video/songs/contacts/mount/charge only
---

# iPhone and iPad

## Connect

Unlock it, plug it in, and **they** tap "Trust this computer" and enter the code. Then:

```pc
idevicepair validate || idevicepair pair; ideviceinfo -k ProductType; ideviceinfo -k ProductVersion; ideviceinfo -q com.apple.disk_usage | head
```

Missing: `libimobiledevice-utils`, `ifuse`, `usbmuxd`, `ideviceinstaller` (names differ a little). Not found: another cable (many only charge), another port, `systemctl restart usbmuxd`, unlock it again. A brand-new iOS may need a newer libimobiledevice than the system brings: look that up.

## Photos and films

```pc
mkdir -p ~/iphone && ifuse ~/iphone && ls ~/iphone/DCIM && du -sh ~/iphone/DCIM
```

Copy with `rsync -a --info=progress2 ~/iphone/DCIM/ ~/Pictures/iphone-$(date +%F)/`, compare number and size, then `fusermount -u ~/iphone`.

- **Much less there than on the phone?** "Optimise iPhone Storage" is on: the originals are in iCloud. Either set the phone to "Download and Keep Originals" first (it needs the room), or take them from icloud.com/photos or privacy.apple.com (Apple packs everything for them). They sign in themselves.
- **HEIC and HEVC**: `heif-convert`, ImageMagick with libheif, or ```skill convert-files```. For the future: Settings › Camera › Formats › Most Compatible.
- Live Photos are a picture and a short film of the same name; keep both.
- Delete on the phone only after they have seen the copies, and on the phone itself (Photos app), not through the mounted folder: that confuses its database.

## Backup

`idevicebackup2 encryption on` (they type the password), then `idevicebackup2 backup --full ~/iphone-backup`. Encrypted ones also hold health data, Wi-Fi and saved passwords. It takes long and needs as much room as the phone uses. Check: `idevicebackup2 info ~/iphone-backup`. Restoring: `idevicebackup2 restore`, or on any Mac or PC.

## Files, music, everyday life

- Documents of single apps: `ifuse --documents <app id> ~/iphone` (`ideviceinstaller list`).
- Without a cable: LocalSend on both sides is the nearest to AirDrop. Nextcloud, Syncthing (Möbius Sync), or a shared folder by SMB in the Files app.
- Music: Apple's library format isn't open to others. VLC on the phone takes files by Wi-Fi in the browser.
- The phone's internet over the cable: works by itself (`ipheth`) once it trusts the computer.

## What isn't possible

Reading messages, controlling the screen, cleaning it up from outside, installing apps that aren't Apple's way, or getting past a forgotten code (only a reset; an Apple account lock stays even then). Say so at once instead of trying. Free space: Settings › General › iPhone Storage on the phone, and walk through it with them.
