"""Draws Reshell's icon, the coil: a shell in three half discs on one slanting line, with something soft inside.
And the one of the file window: a folder in the same colours, and the same soft disc looks out of it.
And the one of a package of skins, a .reskin file: the coil with a plus on it, for something to add.

Writes reshell, files and package, each as .ico and .svg, into crates/reshell/icon. Needs Pillow:

    python tools/make-icon.py [sheet.png]

With a name behind it, it also paints a sheet of the package with every size on a light and a dark ground, to look at.

Up to 24 pixels the shell fills more of the tile and its soft part is larger, or that part would be lost beside
the clock. The slanting line there also runs exactly through corners of pixels, so it stays sharp.
"""
import io
import math
import struct
import sys
from pathlib import Path

from PIL import Image, ImageDraw

OUT = Path(__file__).resolve().parent.parent / "crates" / "reshell" / "icon"
FINE = 16  # painted this many times larger, then made small

# All measures are for a picture of 256 by 256.
TILE, CORNER = "#8fd3ff", 58
MIDDLE = (132.9, 143.9)  # the point of the line that lies below the middle of the large disc
BLUE, INK, CORAL = "#2149e8", "#1d2140", "#ff6b4a"
GREEN, WHITE = "#12804a", "#ffffff"  # of the plus on a package, 5 to 1
START = -40  # on the line, where the dark disc and the soft one both begin
SIZES = (16, 20, 24, 32, 40, 48, 64, 128, 256)
SMALL = {16: (1.1, 54), 20: (1.08, 50), 24: (1.06, 47)}  # how much larger the shell is, radius of the soft disc


def halves(size, side=None):
    """Middle, radius, whether it lies above the line, colour. The line rises to the right by 45 degrees.
    `side`: how many pixels the coil has when it is not the whole picture."""
    grow, soft = SMALL.get(size, (1, 42))
    x, y = MIDDLE
    if size in SMALL:
        pixel = 256 / (side or size)
        off = (round((x + y) / pixel) * pixel - x - y) / 2
        x, y = x + off, y + off
    for along, r, above, colour in ((0, 106, True, BLUE), (33, 73, False, INK), (START + soft, soft, True, CORAL)):
        step = along * grow * math.sqrt(0.5)
        yield x + step, y - step, r * grow, above, colour


def coil(size, side=None):
    """Still FINE times larger."""
    whole = (side or size) * FINE
    im = Image.new("RGBA", (whole, whole))
    d = ImageDraw.Draw(im)
    unit = whole / 256
    d.rounded_rectangle((0, 0, whole - 1, whole - 1), CORNER * unit, TILE)
    for x, y, r, above, colour in halves(size, side):
        box = [v * unit for v in (x - r, y - r, x + r, y + r)]
        d.pieslice(box, *((135, 315) if above else (-45, 135)), fill=colour)
    return im


def paint(size):
    return coil(size).resize((size, size), Image.BOX)


def folder(size):
    """The shapes of the folder from back to front: ("box", four sides, corner, colour) or ("disc", x, y, radius, colour).

    On small pictures every edge lies on a whole pixel, and what is between the two halves is larger."""
    small = size <= 24
    pixel = 256 / size

    def on(v):
        return round(v / pixel) * pixel if small else v

    left, right, low = on(10), on(246), on(226)
    top, tab, front = on(62), on(30), on(116 if small else 108)
    corner = 22 if small else 26
    yield "box", (left, tab, on(124), low), corner, BLUE
    yield "box", (left, top, right, low), corner, BLUE
    yield "disc", on(176), front, 46 if small else 50, CORAL
    yield "box", (left, front, right, low), corner, TILE


def package(size):
    """The sides of the coil on a package, and of the plus: middle, radius, the gap around it, half the length and half
    the width of its bars.

    The coil is smaller here, or the plus would hide half of it. On small pictures all edges lie on whole pixels."""
    if size > 24:
        return 212, 200, 56, 11, 31, 8.5
    pixel = 256 / size
    r = {16: 5, 20: 6, 24: 7}[size]
    return round(size * 0.83) * pixel, 256 - r * pixel, r * pixel, pixel, round(r * 0.6) * pixel, pixel


def paint_package(size):
    whole = size * FINE
    unit = whole / 256
    side, at, r, gap, long, wide = package(size)
    im = Image.new("RGBA", (whole, whole))
    im.paste(coil(size, round(side * size / 256)))
    d = ImageDraw.Draw(im)
    at, r, gap, long, wide = (v * unit for v in (at, r, gap, long, wide))
    d.ellipse((at - r - gap, at - r - gap, at + r + gap, at + r + gap), (0, 0, 0, 0))
    d.ellipse((at - r, at - r, at + r - 1, at + r - 1), GREEN)
    ends = wide if size > 24 else 0
    d.rounded_rectangle((at - long, at - wide, at + long - 1, at + wide - 1), ends, WHITE)
    d.rounded_rectangle((at - wide, at - long, at + wide - 1, at + long - 1), ends, WHITE)
    return im.resize((size, size), Image.BOX)


def package_svg():
    side, at, r, gap, long, wide = package(256)
    head, *coil_, end = svg().splitlines()
    bar = f'rx="{wide}" fill="{WHITE}"/>'
    return "\n".join([
        head,
        f'<mask id="cut"><rect width="256" height="256" fill="#fff"/><circle cx="{at}" cy="{at}" r="{r + gap}"/></mask>',
        f'<g mask="url(#cut)"><g transform="scale({side / 256})">',
        *coil_,
        "</g></g>",
        f'<circle cx="{at}" cy="{at}" r="{r}" fill="{GREEN}"/>',
        f'<rect x="{at - long}" y="{at - wide}" width="{2 * long}" height="{2 * wide}" {bar}',
        f'<rect x="{at - wide}" y="{at - long}" width="{2 * wide}" height="{2 * long}" {bar}',
        end,
        "",
    ])


def paint_folder(size):
    whole = size * FINE
    im = Image.new("RGBA", (whole, whole))
    d = ImageDraw.Draw(im)
    unit = whole / 256
    for kind, *rest in folder(size):
        if kind == "box":
            (a, b, c, e), r, colour = rest
            d.rounded_rectangle((a * unit, b * unit, c * unit - 1, e * unit - 1), r * unit, colour)
        else:
            x, y, r, colour = rest
            d.ellipse([v * unit for v in (x - r, y - r, x + r, y + r)], colour)
    return im.resize((size, size), Image.BOX)


def folder_svg():
    out = ['<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 256 256">']
    for kind, *rest in folder(256):
        if kind == "box":
            (a, b, c, e), r, colour = rest
            out.append(f'<rect x="{a}" y="{b}" width="{c - a}" height="{e - b}" rx="{r}" fill="{colour}"/>')
        else:
            x, y, r, colour = rest
            out.append(f'<circle cx="{x}" cy="{y}" r="{r}" fill="{colour}"/>')
    return "\n".join(out + ["</svg>", ""])


def ico(pictures):
    """By hand, because Pillow would make the small ones out of the largest."""
    head, body = struct.pack("<3H", 0, 1, len(pictures)), b""
    for im in pictures:
        if im.width < 256:
            # The plain form, which everything can read. Twice as high, for the old mask of one bit below it.
            data = struct.pack("<IiiHHIIiiII", 40, im.width, im.height * 2, 1, 32, 0, 0, 0, 0, 0, 0)
            data += im.transpose(Image.FLIP_TOP_BOTTOM).tobytes("raw", "BGRA")
            data += bytes((im.width + 31) // 32 * 4 * im.height)
        else:
            png = io.BytesIO()
            im.save(png, "PNG", optimize=True)
            data = png.getvalue()
        side = im.width % 256
        head += struct.pack("<4B2H2I", side, side, 0, 0, 1, 32, len(data), 6 + 16 * len(pictures) + len(body))
        body += data
    return head + body


def svg():
    out = ['<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 256 256">']
    out.append(f'<rect width="256" height="256" rx="{CORNER}" fill="{TILE}"/>')
    for x, y, r, above, colour in halves(256):
        d = r * math.sqrt(0.5)
        ends = f"M{x - d:.2f} {y + d:.2f}A{r:g} {r:g} 0 0 {int(above)} {x + d:.2f} {y - d:.2f}Z"
        out.append(f'<path d="{ends}" fill="{colour}"/>')
    return "\n".join(out + ["</svg>", ""])


def sheet(pictures):
    im = Image.new("RGB", (1500, 560), "#e8eaf0")
    ImageDraw.Draw(im).rectangle((750, 0, 1500, 560), fill="#1c1d21")
    for half in (0, 750):
        x = half + 10
        for p in reversed(pictures):
            im.paste(p, (x, 10), p)
            x += p.width + 12
        x = half + 10
        for p in pictures[:4]:
            large = p.resize((p.width * 7, p.height * 7), Image.NEAREST)
            im.paste(large, (x, 300), large)
            x += large.width + 14
    return im


if __name__ == "__main__":
    pictures = [paint(n) for n in SIZES]
    OUT.mkdir(exist_ok=True)
    (OUT / "reshell.ico").write_bytes(ico(pictures))
    (OUT / "reshell.svg").write_text(svg(), encoding="utf-8", newline="\n")
    pictures = [paint_folder(n) for n in SIZES]
    (OUT / "files.ico").write_bytes(ico(pictures))
    (OUT / "files.svg").write_text(folder_svg(), encoding="utf-8", newline="\n")
    pictures = [paint_package(n) for n in SIZES]
    (OUT / "package.ico").write_bytes(ico(pictures))
    (OUT / "package.svg").write_text(package_svg(), encoding="utf-8", newline="\n")
    if len(sys.argv) > 1:
        sheet(pictures).save(sys.argv[1])
