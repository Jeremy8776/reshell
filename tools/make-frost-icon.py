"""Draws the icon of the pack Frosted Glass: packs/frosted-glass/icon.png. Run it with Pillow and numpy installed.

    python tools/make-frost-icon.py [sheet.png]

A pane of frosted glass stands in front of one half of a pale disc, on blue ice. So one half is sharp and the other is soft. The
upper edge of the pane catches the light, and it has the grain of the skins. (A low pane with the disc above it looked like the
weather.) With a name behind it, it also paints a sheet with the sizes of the control panel on dark
and on light, to look at.

There is one picture for all sizes, down to 20 pixels in the list. So it has three large shapes and nothing small that counts.
"""
import sys
from pathlib import Path

import numpy as np
from PIL import Image, ImageChops, ImageDraw, ImageFilter

TO = Path(__file__).resolve().parent.parent / "packs" / "frosted-glass" / "icon.png"
SIZE, FINE = 256, 4  # painted this many times larger, then made small
ALL = SIZE * FINE

# All measures are for a picture of 256 by 256. The colours are from Glacier and Midnight, themes of the pack.
CORNER = 60
ICE = (92, 178, 230), (14, 62, 112)  # from the upper left to the lower right
DISC, DISC_COLOUR = (112, 128, 74), (244, 251, 255)
PANE, PANE_CORNER = (112, 26, 230, 230), 36
SOFT = 17  # how far the pane spreads what is behind it
MILK = 0.46, 0.22  # how white it is, at the top and at the bottom
RIM = 5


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
    ice = np.stack([slope(a, b, True) for a, b in zip(*ICE)], axis=2)
    whole = Image.fromarray(ice.round().astype("uint8"))
    x, y, r = DISC
    disc = mask(lambda d: d.ellipse([v * FINE for v in (x - r, y - r, x + r, y + r)], 255))
    whole.paste(DISC_COLOUR, mask=disc)

    pane = box(PANE, PANE_CORNER)
    behind = whole.filter(ImageFilter.GaussianBlur(SOFT * FINE))
    # A shadow, so that the pane stands in front also where both are pale.
    shadow = ImageChops.offset(pane, 0, 5 * FINE).filter(ImageFilter.GaussianBlur(9 * FINE)).point(lambda v: v * 0.42)
    whole.paste((6, 32, 62), mask=shadow)
    top, bottom = (PANE[i] / SIZE for i in (1, 3))
    y = np.mgrid[0:ALL, 0:ALL][0] / ALL
    milk = MILK[0] + (MILK[1] - MILK[0]) * np.clip((y - top) / (bottom - top), 0, 1)
    grain = np.random.default_rng(7).normal(0, 0.035, (SIZE, SIZE)).repeat(FINE, 0).repeat(FINE, 1)
    milk = Image.fromarray((np.clip(milk + grain, 0, 1) * 255).astype("uint8"))
    behind.paste((255, 255, 255), mask=milk)
    whole.paste(behind, mask=pane)

    # The edge catches the light at the top and loses it towards the bottom.
    l, t, r, b = PANE
    inner = box((l + RIM, t + RIM, r - RIM, b - RIM), PANE_CORNER - RIM)
    light = np.asarray(ImageChops.subtract(pane, inner)) * np.clip(1.0 - 0.75 * (y - top) / (bottom - top), 0, 1)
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
