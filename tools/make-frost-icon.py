"""Draws the icon of the pack Frosted Glass: packs/frosted-glass/icon.png. Run it with Pillow and numpy installed.

    python tools/make-frost-icon.py [sheet.png]

A pane of frosted glass stands in front of one half of a warm disc, on violet and blue. So one half is sharp and the other is soft.
It is made much as the skins are, see docs/FROST.md: soft and strong colours under a thin dark tint. The icon alone has a grain and light in the edge. (A low pane with the disc above it looked like the
weather.) With a name behind it, it also paints a sheet with the sizes of the control panel on dark
and on light, to look at.

There is one picture for all sizes, down to 20 pixels in the list. So it has three large shapes and nothing small that counts.
"""
import sys
from pathlib import Path

import numpy as np
from PIL import Image, ImageChops, ImageDraw, ImageEnhance, ImageFilter

TO = Path(__file__).resolve().parent.parent / "packs" / "frosted-glass" / "icon.png"
SIZE, FINE = 256, 4  # painted this many times larger, then made small
ALL = SIZE * FINE

# All measures are for a picture of 256 by 256.
CORNER = 60
GROUND = (124, 72, 236), (18, 132, 214)  # from the upper left to the lower right
DISC, DISC_COLOUR = (106, 128, 74), (255, 158, 150)
PANE, PANE_CORNER = (108, 26, 230, 230), 36
SOFT = 17  # how far the pane spreads what is behind it
VIVID = 1.5  # how much stronger the colours in it are. A disc needs less than a wallpaper
TINT = (18, 22, 44, 0.24)
LIGHT, DEEP = 1.0, 11  # how bright its edge is, and how far the light goes in
ACROSS = 1.0, 0.3, 0.7  # that light at the upper left, in the middle and at the lower right


def mask(draw):
    out = Image.new("L", (ALL, ALL))
    draw(ImageDraw.Draw(out))
    return out


def box(sides, corner):
    return mask(lambda d: d.rounded_rectangle([v * FINE for v in sides], corner * FINE, 255))


def slope(first, last, across):
    """From one number to another, down the picture or from its upper left to its lower right."""
    y, x = np.mgrid[0:ALL, 0:ALL] / (ALL - 1)
    way = (x + y) / 2 if across else y
    return first + (last - first) * way


def paint():
    ground = np.stack([slope(a, b, True) for a, b in zip(*GROUND)], axis=2)
    whole = Image.fromarray(ground.round().astype("uint8"))
    x, y, r = DISC
    disc = mask(lambda d: d.ellipse([v * FINE for v in (x - r, y - r, x + r, y + r)], 255))
    whole.paste(DISC_COLOUR, mask=disc)

    pane = box(PANE, PANE_CORNER)
    behind = ImageEnhance.Color(whole.filter(ImageFilter.GaussianBlur(SOFT * FINE))).enhance(VIVID)
    # A shadow, so that the pane stands in front.
    shadow = ImageChops.offset(pane, 0, 5 * FINE).filter(ImageFilter.GaussianBlur(9 * FINE)).point(lambda v: v * 0.45)
    whole.paste((10, 10, 40), mask=shadow)
    grain = np.random.default_rng(7).normal(0, 9, (SIZE, SIZE)).repeat(FINE, 0).repeat(FINE, 1)
    glass = np.asarray(behind).astype(float) + grain[..., None]
    glass = glass * (1 - TINT[3]) + np.array(TINT[:3]) * TINT[3]
    whole.paste(Image.fromarray(np.clip(glass, 0, 255).astype("uint8")), mask=pane)

    # The light goes in at the upper left and leaves again at the lower right.
    l, t, r, b = PANE
    y, x = np.mgrid[0:ALL, 0:ALL] / FINE
    way = np.clip(((x - l) / (r - l) + (y - t) / (b - t)) / 2, 0, 1)
    across = np.interp(way, (0, 0.5, 1), ACROSS)
    deep = np.zeros((ALL, ALL))
    steps = DEEP * FINE
    for i in range(steps):
        d = i / FINE
        deep[np.asarray(box((l + d, t + d, r - d, b - d), PANE_CORNER - d)) > 127] = (1 - (i + 1) / steps) ** 2
    light = np.asarray(pane) * deep * across * LIGHT
    whole.paste((255, 255, 255), mask=Image.fromarray(light.astype("uint8")))

    whole.putalpha(box((0, 0, SIZE - 1 / FINE, SIZE - 1 / FINE), CORNER))
    return whole.resize((SIZE, SIZE), Image.LANCZOS)


def sheet(icon, to):
    sizes, grounds = (20, 25, 30, 40, 44, 60, 128), ("#17181d", "#2b2d36", "#f4f5f8", "#c6e4f5")
    out = Image.new("RGB", (sum(sizes) + 16 * (len(sizes) + 1), 160 * len(grounds)))
    for row, ground in enumerate(grounds):
        out.paste(ground, (0, 160 * row, out.width, 160 * (row + 1)))
        x = 16
        for s in sizes:
            small = icon.resize((s, s), Image.LANCZOS)
            out.paste(small, (x, 160 * row + (160 - s) // 2), small)
            x += s + 16
    out.resize((out.width * 2, out.height * 2), Image.NEAREST).save(to)


if __name__ == "__main__":
    made = paint()
    made.save(TO, optimize=True)
    print(f"{TO.name}: {TO.stat().st_size // 1024} KB")
    if len(sys.argv) > 1:
        sheet(made, sys.argv[1])
