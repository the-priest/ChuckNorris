#!/usr/bin/env python3
"""Chuck's app icon, in every size, and the jacket alone.

    python3 tools/app_icon.py        (needs Pillow, numpy and scipy)

A squircle: a superellipse, whose edge bends all the way round, not a square
with quarter circles for corners. On it the white gi, cut out of
assets/gi-source.png (drawn on white) along a smoothed outline.
"""
import os
import numpy as np
from PIL import Image, ImageFilter
from scipy import ndimage as nd

HERE = os.path.join(os.path.dirname(os.path.abspath(__file__)), "..", "assets")
BIG = 2048  # drawn at this size, and made smaller from there


def jacket():
    """The gi, cut out: smooth edges, nothing of the white round it."""
    src = Image.open(os.path.join(HERE, "gi-source.png")).convert("RGB")
    by = 4
    big = src.resize((src.width * by, src.height * by), Image.LANCZOS)
    light = np.asarray(big.convert("L"), float)
    # what can be reached from the corner without crossing the darker rim is not the gi. Reached through
    # openings wide enough not to be a leak, and from there on into the slits between sleeve and body
    white = light > 236
    wide, _ = nd.label(nd.binary_opening(white, iterations=4))
    outside = nd.binary_dilation(wide == wide[40, 40], iterations=70, mask=white)
    # (the last bit of a slit is a blur of white and shade)
    narrow = outside & ~nd.binary_dilation(nd.binary_erosion(outside, iterations=14), iterations=16)
    outside |= nd.binary_dilation(narrow, iterations=14, mask=light > 150)
    parts, n = nd.label(~outside)
    inside = nd.binary_fill_holes(parts == 1 + np.argmax(nd.sum(~outside, parts, range(1, n + 1))))
    # how far each point is from the edge, smoothed: a clean outline, a little inside the rim
    far = nd.distance_transform_edt(inside) - nd.distance_transform_edt(~inside)
    far = nd.gaussian_filter(far, 3.5)
    alpha = np.clip((far - 4.5) / 2.0 + 0.5, 0, 1)
    # the colours at the edge are taken from inside it
    rgb = np.asarray(big, float)
    core = far > 8
    at = nd.distance_transform_edt(~core, return_distances=False, return_indices=True)
    rgb = np.where(core[..., None], rgb, rgb[at[0], at[1]])
    out = Image.fromarray(np.dstack([rgb, alpha * 255]).clip(0, 255).astype("uint8"), "RGBA")
    return out.crop(out.getchannel("A").getbbox())


def squircle(size, inset, n=5.0):
    """How much of each pixel is in it, 0 to 1."""
    r = size / 2 - inset
    y, x = np.mgrid[0:size, 0:size]
    x, y = np.abs(x + .5 - size / 2) / r, np.abs(y + .5 - size / 2) / r
    f = (x ** n + y ** n) ** (1 / n)
    return np.clip((1 - f) * r + .5, 0, 1)


def mix(a, b, t):
    a, b = np.array(a, float), np.array(b, float)
    return a + (b - a) * t[..., None]


def icon(gi, small=False):
    s = BIG
    y, x = np.mgrid[0:s, 0:s] / (s - 1)
    margin = s * (0.012 if small else 0.035)
    rim = s * (0.026 if small else 0.0135)
    tile = squircle(s, margin)
    # (as wide everywhere: a smaller squircle inside would leave it wider at the corners)
    face = np.clip(nd.distance_transform_edt(tile > .5) - rim, 0, 1)
    # the face: charcoal, lit from above, with a little warmth behind the gi
    c = mix((52, 50, 54), (13, 13, 15), np.clip(y * 1.08, 0, 1) ** .8)
    glow = np.exp(-(((x - .5) / .36) ** 2 + ((y - .46) / .34) ** 2))
    c += glow[..., None] * np.array((34, 27, 15))
    # the rim: gold, with the light on its upper left
    along = np.clip((x + y) / 2, 0, 1)
    gold = np.where(along[..., None] < .5, mix((255, 236, 178), (212, 160, 62), along * 2), mix((212, 160, 62), (138, 92, 26), along * 2 - 1))
    gold += (np.exp(-((along - .82) / .07) ** 2) * 60)[..., None]
    c = c * face[..., None] + gold * (1 - face[..., None])
    # a hairline of shade inside the rim, so that it stands out from the face
    edge = np.clip(nd.gaussian_filter(1 - face, s * .006), 0, 1) * face
    c *= 1 - .55 * edge[..., None]
    img = Image.fromarray(np.dstack([c, tile * 255]).clip(0, 255).astype("uint8"), "RGBA")
    # the gi, in the middle by its weight to the eye, over its own shadow
    w = int(s * (.76 if small else .69))
    g = gi.resize((w, int(gi.height * w / gi.width)), Image.LANCZOS)
    at = ((s - g.width) // 2, int((s - g.height) / 2 + s * .004))
    shadow = Image.new("L", (s, s), 0)
    shadow.paste(g.getchannel("A"), (at[0], at[1] + int(s * .022)))
    shadow = np.asarray(shadow.filter(ImageFilter.GaussianBlur(s * .024)), float) * .75 * face
    img = Image.alpha_composite(img, Image.fromarray(np.dstack([np.zeros((s, s, 3)), shadow]).astype("uint8"), "RGBA"))
    top = Image.new("RGBA", (s, s))
    top.paste(g, at)
    img = Image.alpha_composite(img, top)
    # a sheen across the upper part
    sheen = np.clip(.34 - y - .10 * (x - .5) ** 2, 0, 1) / .34 * 20 * face
    return Image.alpha_composite(img, Image.fromarray(np.dstack([np.full((s, s, 3), 255), sheen]).astype("uint8"), "RGBA"))


def smaller(im, size):
    """Made smaller with its transparent parts weighing nothing."""
    a = np.asarray(im, float) / 255
    a[..., :3] *= a[..., 3:]
    parts = [Image.fromarray(a[..., i].astype("float32"), "F").resize((size, size), Image.LANCZOS) for i in range(4)]
    b = np.dstack([np.asarray(p) for p in parts]).clip(0, 1)
    b[..., :3] /= np.maximum(b[..., 3:], 1e-6)
    return Image.fromarray((b.clip(0, 1) * 255 + .5).astype("uint8"), "RGBA")


if __name__ == "__main__":
    gi = jacket()
    large, little = icon(gi), icon(gi, small=True)
    for size in (512, 256, 128, 64, 48, 32):
        name = "chucknorris-icon.png" if size == 512 else f"chucknorris-icon-{size}.png"
        smaller(large if size > 64 else little, size).save(os.path.join(HERE, name), optimize=True)
    side = max(gi.size)
    square = Image.new("RGBA", (side, side))
    square.paste(gi, ((side - gi.width) // 2, (side - gi.height) // 2))
    smaller(square, 224).save(os.path.join(HERE, "gi-224.png"), optimize=True)
