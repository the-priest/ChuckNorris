---
name: photo-editing
description: "Improve and change photos, one or hundreds: crop, brighten, straighten, cut out, resize, restore old ones, prepare for print or web, originals untouched. Use for any work on pictures."
license: MIT
metadata:
  title: Editing photos
  group: write
  credit: Chuck
  hint: crop, brighten, cut out, restore
  when: photo/photos/picture/pictures/image/images/selfie/portrait + crop/brighter/brighten/darker/edit/retouch/resize/smaller/enhance/sharpen/sharper/blurry/background/straighten/rotate/watermark/restore/black and white/colorize/colourise/collage/filter/contrast/red eyes/remove the/cut out/square, remove the background/transparent background, old photo/old photos + restore/scan/repair
---

# Editing photos

**Never over the original.** Results into `edited/` beside it, same names. Look first (```look```), one after the other: what is it of, what's it for (print, web, passport, present)?

## What makes most of the difference, in this order

1. Right way up, **straight horizon**: `magick in.jpg -auto-orient -rotate -1.8 …`, then crop the corners off.
2. **Crop**: what's the picture about? Away with the rest. Not through joints; room in the direction someone looks or moves.
3. **Light**: exposure, then open the shadows, bring back the highlights. White balance: what should be white or grey?
4. Contrast and a little colour. Skin decides whether it's too much.
5. Sharpen last, for the final size.

```bash
mkdir -p edited; magick in.jpg -auto-orient -channel RGB -contrast-stretch 0.3%x0.3% -modulate 100,108 -unsharp 0x0.8+0.7+0.02 -quality 92 edited/in.jpg
```

RAW, or many by hand: darktable, RawTherapee (`-cli` with a profile makes a series equal). GIMP and Krita for retouching.

**Less is more.** Put before and after side by side, wait, take back a third. A series: set the look with one picture, the user agrees, then all, and look at each.

## Often wanted

- **Background away**: `rembg i in.jpg out.png` (runs here, a model of 170 MB). Look at the hair and edges on a white *and* on a dark ground. For the shop: pure white, soft shadow, the same size and position everywhere.
- **Something out of the picture** (wire, passer-by): GIMP's heal selection (Resynthesizer), IOPaint (LaMa) on one's own machine. Not to deceive someone: evidence, documents and damage photos stay as they are.
- **Size**: web 1600 to 2000 px, JPEG 80 to 85 or WebP, under 400 kB; print: 300 dpi, so centimetres ÷ 2.54 × 300. Small into big (Real-ESRGAN, Upscayl) invents details; faces get strange. Say it.
- **Blurred**: slight softness can be sharpened. Really shaken or out of focus stays so.
- **Passport**: look up size, head height, background for *that* country. No retouching of the face.
- **Old photos**: scan at 600 dpi (or photograph evenly, without reflection), remove scratches, lift contrast. Colour is guessed: mark it as such and keep the black and white one. Date and names into the file: `exiftool -DateTimeOriginal='1962:07:01 12:00:00' -ImageDescription='…'`.
- **Collage**: `magick montage`, same height, same distances.

## People

Skin: spots go, moles and wrinkles stay, no other body. Children, other people: post only with their consent. Don't put someone into places, clothes or company where they never were, and no pictures that make a fool of a real person.

Before posting: location out (```skill privacy```); look at what's in the background.

## Check

Each result once at full size: edges, halos, blotches in the sky, colours. As many out as in, right way up, the date kept (`exiftool -TagsFromFile`). Say what you did in a line, so that it can be repeated.
