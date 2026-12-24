#!/usr/bin/env python3
"""His face for the water behind the first screen (crates/chuck-ui/src/glyphs.rs), out of the drawing in
assets/chucknorris-send.png: 132 x 122 points, a byte each: how light it is (high four bits), how much of it is there (low four).
Needs Pillow. With a file name as argument it also writes a picture of the points to look at."""
import os, sys
from PIL import Image, ImageDraw, ImageFilter

HERE = os.path.join(os.path.dirname(os.path.abspath(__file__)), "..")
COLS, ROWS = 132, 122
BOX = (232, -8, 558, 372)                                # where he is in the drawing
OUTLINE = [(238, 300), (262, 232), (252, 205), (266, 150), (270, 128), (280, 100), (290, 74), (320, 34), (352, 10), (408, -6), (470, 0), (520, 36), (544, 84),
           (548, 150), (545, 196), (520, 214), (512, 262), (498, 288), (472, 314), (458, 330), (448, 372), (430, 420), (300, 420), (232, 380), (200, 290)]

art = Image.open(os.path.join(HERE, "assets/chucknorris-send.png")).convert("RGBA")
flat = Image.new("RGB", art.size, (38, 24, 14))
flat.paste(art, (0, 0), art)
mask = Image.new("L", art.size, 0)
ImageDraw.Draw(mask).polygon(OUTLINE, fill=255)
mask = mask.filter(ImageFilter.GaussianBlur(5))
light = flat.convert("L")
here = art.getchannel("A").filter(ImageFilter.GaussianBlur(5))
soft = light.filter(ImageFilter.GaussianBlur(26))
light, mask, here = light.crop(BOX), mask.crop(BOX), here.crop(BOX)
soft = soft.crop(BOX)
w, h = light.size
out, L, S, M = [], light.resize((COLS, ROWS), Image.LANCZOS).load(), soft.resize((COLS, ROWS)).load(), mask.resize((COLS, ROWS)).load()
H = here.resize((COLS, ROWS)).load()
for r in range(ROWS):
    for c in range(COLS):
        l, s = L[c, r] / 255, S[c, r] / 255
        v = 0.5 + (l - s) * 1.45 + (s - 0.36) * 0.75        # its shapes stand out, its light stays
        v = max(0.0, min(1.0, v)) ** 1.25
        y, x = r / ROWS, c / COLS
        a = M[c, r] / 255 * (0.12 + 0.88 * min(1.0, H[c, r] / 255 * 1.35))
        a *= max(0.0, min(1.0, (0.985 - y) / 0.2))          # he comes out of the water: no edge below
        a *= max(0.0, min(1.0, 1 - (0.16 - x) / 0.2 * max(0.0, (y - 0.66) / 0.2))) if y > 0.66 else 1
        out.append(round(v * 15) << 4 | round(a * 15))
open(os.path.join(HERE, "crates/chuck-ui/src/portrait.bin"), "wb").write(bytes(out))
if len(sys.argv) > 1:
    p = Image.new("L", (COLS * 8, ROWS * 10))
    for i, b in enumerate(out):
        p.paste(round((b >> 4) / 15 * (b & 15) / 15 * 255), (i % COLS * 8, i // COLS * 10, i % COLS * 8 + 8, i // COLS * 10 + 10))
    p.save(sys.argv[1])
