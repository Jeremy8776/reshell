"""Draws the picture of each skin that the control panel shows: skins/NAME/preview.png. Run it after changing a skin:

    cargo build -p reshell
    python tools/make-previews.py [names]

Reshell paints every one itself, with `--render`, so nothing in them is the person's own. Needs Pillow.
"""
import subprocess
import sys
import tempfile
from concurrent.futures import ThreadPoolExecutor
from pathlib import Path

from PIL import Image, ImageChops

ROOT = Path(__file__).resolve().parent.parent
EXE = ROOT / "target" / "debug" / "reshell.exe"
SIZE = 640, 400
# These say more at rest: with all panels open, menus and empty previews lie over them.
CLOSED = {"desktop", "dock", "explorer", "files", "island", "stack", "starter"}


def render(skin: Path) -> Image.Image:
    with tempfile.TemporaryDirectory() as folder:
        to = Path(folder) / "skin.png"
        words = [str(EXE), "--render", str(skin), str(to), *([] if skin.name in CLOSED else ["--open"])]
        done = subprocess.run(words, capture_output=True, encoding="utf-8", cwd=ROOT)
        if not to.exists():
            sys.exit(f"{skin.name}: {done.stdout}{done.stderr}")
        return Image.open(to).convert("RGB")


def around(image: Image.Image) -> Image.Image:
    """The panels in the middle, with a little of the desktop around them."""
    # The desktop only changes from top to bottom, so its left edge knows all of it.
    empty = image.crop((0, 0, 1, image.height)).resize(image.size)
    left, top, right, bottom = ImageChops.difference(image, empty).convert("L").point(lambda v: 255 if v > 2 else 0).getbbox()
    scale = max((right - left + 48) / SIZE[0], (bottom - top + 48) / SIZE[1], 0.6)
    w, h = min(round(SIZE[0] * scale), image.width), min(round(SIZE[1] * scale), image.height)
    x = min(max((left + right - w) // 2, 0), image.width - w)
    y = min(max((top + bottom - h) // 2, 0), image.height - h)
    part = image.crop((x, y, x + w, y + h))
    # One that takes the whole screen has another shape than the picture: more of the desktop above and below it.
    high = round(SIZE[0] * h / w)
    out = empty.crop((x, y, x + w, y + h)).resize(SIZE)
    out.paste(part.resize((SIZE[0], high), Image.LANCZOS), (0, (SIZE[1] - high) // 2))
    return out


def one(skin: Path) -> str:
    to = skin / "preview.png"
    # A few hundred colours are enough at this size, and make a third of the file.
    around(render(skin)).quantize(256, dither=Image.Dither.FLOYDSTEINBERG).save(to, optimize=True)
    return f"{skin.name}: {to.stat().st_size // 1024} KB"


if __name__ == "__main__":
    names = sys.argv[1:] or [p.name for p in sorted((ROOT / "skins").iterdir()) if (p / "skin.toml").is_file()]
    with ThreadPoolExecutor(4) as pool:
        for line in pool.map(one, [ROOT / "skins" / n for n in names]):
            print(line)
