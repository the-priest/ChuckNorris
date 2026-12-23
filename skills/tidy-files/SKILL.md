---
name: tidy-files
description: "Bring order into Downloads, documents and photo collections: sort, rename, find duplicates, without losing anything. Use when folders are a mess or files need new names."
license: MIT
metadata:
  title: Sorting files and photos
  group: computer
  credit: Chuck
  hint: sort, rename, find duplicates
  when: downloads/documents/files/folder/folders/desktop/photos/pictures/music + mess/messy/chaos/sort it/sort them/organize/organise/tidy/clean up/in order/duplicate/duplicates/by date/by year/rename all, duplicate/duplicates + photos/files/pictures/find/remove/delete, rename + all these/by date/pictures/photos/files in/hundreds/episodes, sort + photos by/pictures by/into folders/my downloads, downloads/download folder/desktop/documents/pictures/folder/disk + disaster/pigsty/overflowing/full of junk/thousands of files/a jungle, same/identical + photos/files/pictures/songs + twice/three times/several times/all over/many times/multiple
---

# Order in the files

## First look, touch nothing

```bash
d=~/Downloads; find "$d" -type f | wc -l; du -sh "$d"
find "$d" -type f -printf '%s %TY %p\n' | awk '{n[$2]++; s[$2]+=$1} END {for (y in n) print y, n[y], int(s[y]/1e6) " MB"}' | sort
find "$d" -type f | sed 's/.*\.//' | tr A-Z a-z | sort | uniq -c | sort -rn | head -20
```

Then **propose an order, in a few lines, with real examples from their files**, and let them say yes. Few folders, two levels: people find things by "what is it about" and "when", hardly by file type. For documents: `2026/insurance/2026-03-14 car renewal.pdf`. For photos: `2026/2026-07 Croatia/`.

## The rules

- **Move, never delete.** What looks like rubbish goes into `_probably rubbish/`, and they empty it.
- Nothing is ever written over: `mv -n`, with a number added when the name is taken.
- Write a list of every move (`from → to`) before you do it, as CSV beside it. That is the way back.
- Leave alone: hidden folders, program folders, git repositories, folders a program manages (Lightroom, Calibre, a music library, Steam), what is being downloaded (`.part`, `.crdownload`), what changed today.
- A cloud syncs this folder? Then everybody else sees the moves. Say so before.

## Names

Date first as `YYYY-MM-DD`, then what it is. Real contents, not `scan0043.pdf`: ```read``` the first page and take date, sender and subject from it. Show ten suggestions first.

Photos by the date **in the picture**, not the file's: `exiftool -d '%Y/%Y-%m/%Y-%m-%d_%H%M%S%%-c.%%e' '-Directory<DateTimeOriginal' …` with a dry run first (`-TestName`). Screenshots and WhatsApp pictures have no such date: from the name (`IMG-20260714-WA0003`), else into a folder of their own. Keep pairs together: RAW and JPG, Live Photo and its film, `.xmp`.

## Duplicates

- The same, byte for byte: `rdfind -dryrun true`, `fdupes -r`, or `czkawka`. Keep the one in the best place with the best name.
- Pictures that only look alike (smaller copies, WhatsApp versions): `czkawka` finds them. **They** choose; keep the bigger one, with its date.
- Never compare by name alone, and never delete the last copy: check after each group that one is left.

## At the end

Count: as many files as before, the same sum of sizes. Say what is where, how many were moved, what is waiting for their decision. Offer a ```routine``` that does the same with Downloads every week.
