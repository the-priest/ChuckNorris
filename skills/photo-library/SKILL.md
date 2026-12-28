---
name: photo-library
description: "Bring order into thousands of photos: gather, find doubles, right dates, folders or albums, and a place that is safe. Use for a photo mess on phones, disks and clouds, or for Immich and digiKam."
license: MIT
metadata:
  title: Photo collection
  group: computer
  credit: Chuck
  when: "immich/digikam/photoprism/google photos/shotwell/photo library/photo collection/duplicate photos/duplicate pictures, photos/pictures + organize/organise/sort/order/duplicates/duplicate/doubles/by date/by year/chaos/mess/thousands/all over"
---

# Thousands of photos

(One picture prettier: ```skill photo-editing```. Lost ones: ```skill file-recovery```.)

**Nothing is deleted until everything is in one place and that place has a copy.** Then in this order:

## 1. Gather

List the places: phones, old phones, cards, USB disks, clouds, mails, chats, the old laptop. Copy each into `In/2027-phone-ana/…`, keep times (`rsync -a`, not dragged). Count: files and gigabytes, here and there.

From clouds: export in full quality (Google Takeout puts dates into JSON files beside them: *google-photos-exif-merger*, *immich-go*). Phone: "save storage" there means only small copies are on it.

## 2. Doubles

- The same to the byte: `czkawka` (window) or `jdupes -r`. Safe to remove all but one: into a folder `Doubles/`, not gone.
- Alike (smaller, from a chat, edited): look, keep the largest **with a date in it**. `czkawka` similar images, *very high* first.

## 3. Dates

`exiftool -r -p '$DateTimeOriginal $Directory/$FileName' In | sort | head`. Missing (chats, scans): from the name (`IMG-20190714-WA0003`), from the neighbours, from the file's time last. Camera an hour or a year wrong: shift all of that camera at once: `exiftool "-AllDates+=1:0:0 0:0:0" -if '$Model eq "X"' dir`. On copies, on ten first.

## 4. Folders

```
exiftool -r -o . -d "Photos/%Y/%Y-%m/%Y%m%d_%H%M%S%%-c.%%le" "-FileName<DateTimeOriginal" In
```

By **time** in folders, by **matter** in albums and tags: a photo is taken once, but belongs to "Italy" and to "Grandma". Without a date: `Photos/unknown/`. RAW and JPG and the short film beside it stay together.

## 5. Look at them

- On one PC: **digiKam** (faces, tags, writes them *into* the file), gThumb, Shotwell.
- For the family, from the phone, by itself: **Immich** on a small server (```skill home-server```), finds "dog at the sea" without a cloud.

Tags written into the file (or `.xmp` beside it) survive a change of program; those in a database don't.

## 6. Choose

Little by little, a month while drinking coffee: of ten alike keep two, mark the best with stars. The best 100 of a year into a book or on the wall: that's what they are for.

Safe: three copies, one elsewhere: ```skill backups```. Pictures of other people's children don't go onto the net.
