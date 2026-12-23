---
name: convert-files
description: Open an unknown or foreign file and turn it into something usable, one or hundreds, without losing quality. Use for HEIC, Pages, DWG, FLAC, old Office files and "nothing opens this".
license: MIT
metadata:
  title: Opening and converting files
  group: computer
  credit: Chuck
  hint: any format into any other
  when: convert/turn + heic/jpg/jpeg/png/webp/flac/mp3/wav/mkv/mp4/epub/mobi/odt/docx/xls/svg/avif/tiff/dwg/pages/m4a/opus + into/to/all/these, cant open/what opens/how do i open/nothing opens/open this + file/pages/dwg/heic/psd/key/numbers/pub/vsd/djvu/cbr/rar/dat/bin/ai/one, unknown file/strange file/file format, winmail, one pdf/single pdf/one file + out of/from/make/these/put/into, merge/combine/join/split/put together + pdf/pdfs, too big/smaller/shrink/compress + pdf
---

# Opening and converting

## What is it really?

The ending lies often. `file -k x`, `head -c 64 x | xxd`, `exiftool x`, `unzip -l x` (docx, pages, odt, epub, apk and many more are ZIPs), `ffprobe x`. A "photo.jpg" of 3 kB that `file` calls HTML is an error page that was saved.

## With what

| From | How |
|---|---|
| HEIC, AVIF, WebP | `magick x.heic -quality 92 x.jpg`, `heif-convert`; keeps the date in EXIF, check it |
| RAW (CR2, NEF, ARW) | `darktable-cli`, `rawtherapee-cli`; the preview inside: `exiftool -b -PreviewImage` |
| PSD, XCF, AI | GIMP, Krita, Inkscape; `magick 'x.psd[0]' x.png` |
| SVG to PNG, PDF | `rsvg-convert -w 2000`, `inkscape --export-type=pdf` |
| doc, docx, xls, ppt, odt, wpd, pub | `soffice --headless --convert-to pdf --outdir out *.doc` |
| Pages, Numbers, Keynote | ZIPs: older ones hold `QuickLook/Preview.pdf`; new ones: icloud.com opens and exports them, or ask for a PDF |
| epub, mobi, azw3 | `ebook-convert` (Calibre); not with copy protection |
| djvu, xps, cbr | `ddjvu -format=pdf`, `xpstopdf`, Okular |
| Sound | `ffmpeg -i x.flac -q:a 2 x.mp3`; from lossy to lossy loses, say so |
| Film | first **without recoding**: `ffmpeg -i x.mkv -c copy x.mp4`; else ```skill video-editing``` |
| DWG | LibreDWG (`dwg2dxf`), ODA File Converter, FreeCAD |
| winmail.dat, msg | `tnef`, `msgconvert` |
| Old text with garbled letters | `iconv -f WINDOWS-1252 -t UTF-8`; ```read``` finds the encoding by itself |
| Databases, dBase, Access | `mdb-export`, LibreOffice Base, SQLite |

Missing tools are installed with the system's packages. **Web pages that convert get a copy of the file**: nothing private there. Everything above works here.

## Many at once

One first, and look at it (```look```). Then all, side by side with the originals, never over them:

```bash
mkdir -p out; find . -maxdepth 1 -iname '*.heic' -print0 | xargs -0 -P4 -I{} sh -c 'magick "$1" -auto-orient -quality 92 "out/$(basename "${1%.*}").jpg" && touch -r "$1" "out/$(basename "${1%.*}").jpg"' _ {}
```

## Check

As many out as in; none empty (`find out -size -1k`); open three, the biggest and the oddest name among them. Pictures: right way up, colours right, date still there. Documents: page breaks, umlauts, tables. Films: the same length, sound there.

Say what got lost on the way (transparency, layers, comments, formulas, quality), and that the originals are still there. Delete them only when they say so.
