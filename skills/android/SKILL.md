---
name: android
description: "Help with an Android phone from the computer: copy photos, free space, find what drains it, remove bloatware, back it up, mirror the screen. Use when a phone is or can be connected."
license: MIT
metadata:
  title: Android phones
  group: computer
  credit: Chuck
  when: adb, samsung galaxy, bloatware, phone storage, mirror my phone, photos from phone, my android, android phone, connect my phone, my phone is full, my phone is slow, back up my phone, my phone to, my smartphone, off my phone, phone/samsung/android/pixel/xiaomi/galaxy/smartphone + free up space/space/so full/full/pictures off/photos off/get the pictures/get the photos/junk apps/bloatware/slow/back up/remove apps/mirror/files, android + junk/bloat/@broken, off my samsung/off my phone/from my phone, free up space on my phone, space on my phone, space on my android, from my phone/on my phone/to my phone/off my phone + photos/music/app/apps/files/songs/pictures/videos/ads/contacts/notes, put/copy + songs/music/files/photos + phone, phone/samsung/pixel/xiaomi/oneplus/android/galaxy + storage/storage is full/whatsapp/pictures/photos/videos/apps/bloatware/contacts + full/move/to the pc/to my pc/to this pc/to my computer/off/from/transfer/delete/save, preinstalled/bloatware + remove/xiaomi/phone/samsung/apps/get rid
---

# An Android phone

## Connect

```devices``` lists it. If not: Settings › About phone, tap "Build number" seven times, then Developer options › USB debugging, plug it in, and **they** confirm the question on the phone. Without a cable: Wireless debugging › pair with a code (`adb pair <ip>:<port>`). Only for copying files, file transfer mode in the USB notification is enough. "unauthorized": look at the phone; "no permissions": `android-udev` rules. A cable that only charges is a common reason.

Then ```on <device>``` runs commands there, ```push``` and ```pull``` copy, ```screen @<device>``` shows and uses it.

## What it does

- **How is it?** `getprop ro.product.model ro.build.version.release ro.build.version.security_patch`, `df -h /sdcard`, `dumpsys battery` (health, temperature). No security updates for over a year: say what that means.
- **Photos and files**: `pull /sdcard/DCIM ~/Pictures/phone`. Count and compare sizes before anything is deleted on the phone, and delete only when they say so. WhatsApp: `/sdcard/Android/media/com.whatsapp/`.
- **Full**: `du -d1 -h /sdcard | sort -h | tail`, downloads, old films, WhatsApp's media, caches (Settings › Storage). `pm list packages -3` lists their apps.
- **Drains fast**: `dumpsys batterystats --charged | head -120` (who used it), screen, poor reception, an app that never sleeps: restrict it in Settings › Battery.
- **Away with preinstalled apps**: `pm uninstall --user 0 <package>`; back with `cmd package install-existing <package>`. Look up each package with ```search``` first; never the launcher, keyboard, phone, SystemUI, Play services or anything with `overlay` or `provider`. Make a list of what went.
- **Mirror and control it**: `scrcpy` in ```pc```. Keep both in step: KDE Connect, Syncthing.
- **Something is fishy**: apps with device admin or accessibility rights they don't know (`dumpsys device_policy`, `settings get secure enabled_accessibility_services`), installed from elsewhere (`pm list packages -i -3`). Remove it, then change the passwords from another device.

## Backup

Photos, downloads, documents and WhatsApp's folder with ```pull```. Google's own backup in the settings covers apps and messages. `adb backup` brings hardly anything any more. Two-factor apps have to be moved by hand **before** a phone is reset.

## With care

Messages, photos and accounts are private: look only at what the job needs. Only their own phone; a phone of somebody else, or watching someone secretly: no. Unlocking the bootloader **erases** everything and can break banking apps: only if they really want it, after a backup. A forgotten lock code can't be got round without a reset.

iPhones: `ideviceinfo`, `ifuse` for photos, `idevicebackup2` for a backup; more isn't possible from here. At the end switch USB debugging off again.
