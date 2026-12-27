"""Draws Reshell's icon: a snail's shell made of panels, each the size of the two before it together.

Writes reshell.ico and reshell.svg into crates/reshell/icon. Needs Pillow:

    python tools/make-icon.py [sheet.png]

With a name behind it, it also paints a sheet with every size on a light and a dark ground, to look at.

Up to 24 pixels there is no tile behind the shell, because beside the clock each pixel counts. All straight
edges fall on whole pixels, so they stay sharp.
"""
import io
import struct
import sys
from pathlib import Path

from PIL import Image, ImageChops, ImageDraw

OUT = Path(__file__).resolve().parent.parent / "crates" / "reshell" / "icon"
FINE = 16  # painted this many times larger, then made small
TILE, LINE = "#17181d", "#34353b"  # paper and line of the control panel

# x, y and side in units, the corner in the middle of its circle (right, bottom), colour.
PANELS = [
    (0, 0, 5, (1, 1), "#8ab4f8"),
    (5, 0, 3, (0, 1), "#ff7a90"),
    (6, 3, 2, (0, 0), "#ff9f6b"),
    (5, 4, 1, (1, 0), "#ffc46b"),
]
# Size in pixels: unit, gap.
SIZES = {16: (2, 1), 20: (2.4, 1), 24: (3, 1), 32: (3, 1), 40: (4, 1), 48: (4, 1), 64: (6, 2), 128: (12, 3), 256: (24, 6)}


def panels(size):
    """Left, top, side, centre of the circle, colour. The gap is taken off to the right and below."""
    unit, gap = SIZES[size]
    left, top = (int((size - n * unit + gap) / 2) for n in (8, 5))
    for x, y, n, (right, bottom), colour in PANELS:
        l, t, side = left + round(x * unit), top + round(y * unit), round(n * unit) - gap
        yield l, t, side, (l + right * side, t + bottom * side), colour


def paint(size):
    whole = size * FINE
    im = Image.new("RGBA", (whole, whole))
    if size > 24:
        d = ImageDraw.Draw(im)
        d.rounded_rectangle((0, 0, whole - 1, whole - 1), whole * 0.22, TILE, LINE, max(FINE, whole // 128))
    for l, t, side, (cx, cy), colour in panels(size):
        l, t, side, cx, cy = (v * FINE for v in (l, t, side, cx, cy))
        square, circle = Image.new("L", im.size), Image.new("L", im.size)
        ImageDraw.Draw(square).rounded_rectangle((l, t, l + side - 1, t + side - 1), side * 0.1, 255)
        ImageDraw.Draw(circle).ellipse((cx - side, cy - side, cx + side - 1, cy + side - 1), 255)
        im.paste(colour, (0, 0), ImageChops.multiply(square, circle))
    # BOX, because the others put a faint edge around what fits the pixels exactly.
    return im.resize((size, size), Image.BOX)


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
    out.append(f'<rect x="1" y="1" width="254" height="254" rx="55" fill="{TILE}" stroke="{LINE}" stroke-width="2"/>')
    for i, (l, t, side, (cx, cy), colour) in enumerate(panels(256)):
        out.append(f'<clipPath id="p{i}"><rect x="{l}" y="{t}" width="{side}" height="{side}" rx="{side * 0.1:g}"/></clipPath>')
        out.append(f'<circle cx="{cx}" cy="{cy}" r="{side}" fill="{colour}" clip-path="url(#p{i})"/>')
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
    if len(sys.argv) > 1:
        sheet(pictures).save(sys.argv[1])
