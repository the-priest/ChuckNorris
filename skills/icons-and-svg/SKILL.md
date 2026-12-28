---
name: icons-and-svg
description: "Draw and repair SVG: icon sets that belong together, simple illustrations, favicons and app icons in all sizes, small clean files. Use when an icon, favicon or vector drawing is needed."
license: MIT
metadata:
  title: Icons and SVG
  group: code
  credit: Chuck
  when: "svg icon/svg file/svg logo animation/favicon/app icon/icon set/vector graphic/vector graphics/inkscape/viewbox, icon/icons + make/draw/create/design/need/set of/for my app/for my website/convert, vectorize/vectorise/trace this/trace the image, svg + draw/make/create/edit/cut off/convert/blurry/clean/optimize/colour/color/animate/@broken, convert/turn/trace + png/jpg/logo/picture + svg/vector/to svg"
---

# Icons and SVG

First: is there a set already in the project, or a free one (Lucide, Tabler, Phosphor, Material Symbols: read the licence)? One set, one line width. Own ones only for what's missing, in *its* style.

## Draw an icon

- Grid 24 × 24, 2 left empty all round. Lines 2 wide (or 1.5), round ends and corners, everywhere the same.
- Sit on whole or half dots: a 2-wide line on whole numbers is sharp, a 1-wide one on .5.
- **Looks** the same size: circle 20, square 18, wide 20 × 16.
- One idea, two or three shapes. Can one tell what it is at 16 px, black on white?

```svg
<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="currentColor"
     stroke-width="2" stroke-linecap="round" stroke-linejoin="round" role="img" aria-label="Bell">
  <path d="M6 16V11a6 6 0 0 1 12 0v5l1.5 2h-15z"/><path d="M10 21h4"/>
</svg>
```

`currentColor` takes the colour of the text. Reckon with symmetry: draw the left half, mirror by numbers around 12.

**Look at it**: `rsvg-convert -w 512 a.svg -o a.png`, then ```look```, large and at 16, light and dark, beside its brothers. From the numbers alone you don't see that it's crooked. Twice or three times is usual.

## Illustration

Few flat shapes from back to front, 4 to 6 colours, one light. `<defs>` with gradients, `<use>` for what repeats, `<g transform>` for moving. Words as paths, or the typeface is missing at others'.

## App and web

- Web: `favicon.svg` (may have a dark version by `@media (prefers-color-scheme: dark)`), `favicon.ico` 32, `apple-touch-icon.png` 180 without see-through, `icon-192` and `icon-512` in the manifest, one *maskable* (the matter within the middle 80 %).
- Linux: SVG into `hicolor/scalable/apps`. Windows `.ico` 16 to 256: `magick icon-*.png app.ico`. Mac `.icns` with a margin.

## Repair

- *Not seen*: `viewBox` missing, `xmlns` missing in a file, colour like the ground.
- *Cut off*: line runs over the edge of the viewBox.
- *Won't take the colour*: used as `<img>`; put it into the page, or as a `mask`.
- *Huge*: `svgo a.svg` (keep the `viewBox`), a photo hidden inside, thousands of points: *Simplify* in Inkscape.
- From a pixel picture: `potrace` (black and white), `vtracer` (colour); drawing it anew is often quicker and better.

SVG from strangers can hold scripts: clean it before it goes into a page. A logo: ```skill logo```.
