"""Draws the picture of each skin that the control panel shows: skins/NAME/preview.png. Run it after changing a skin:

    cargo build -p reshell
    python tools/make-previews.py [names]
    python tools/make-previews.py packs/frosted-glass

Reshell paints every one itself, with `--render`, so nothing in them is the person's own. Needs Pillow.
A folder of a pack does all skins in it. Glass says little on a plain ground, so skins with a frosted panel get a picture behind them.
"""
import shutil
import subprocess
import sys
import tempfile
from concurrent.futures import ThreadPoolExecutor
from pathlib import Path

from PIL import Image, ImageChops, ImageDraw

ROOT = Path(__file__).resolve().parent.parent
EXE = ROOT / "target" / "debug" / "reshell.exe"
SIZE = 640, 400
# These say more at rest: with all panels open, menus and empty previews lie over them.
CLOSED = {"desktop", "dock", "explorer", "files", "island", "stack", "starter"}
# A panel that only comes for a moment, and would lie over the others here.
WITHOUT = {"charge": "warning"}


# Soft colours, from the upper left to the lower right, for the picture behind glass. It is ours, so it has the licences of the project.
GLOW = ["#1b1464", "#5b2be0", "#c04be8", "#ff8fb4"], ["#123a9c", "#2f7df2", "#7b5cf5", "#ff9a7a"], ["#0b8fb8", "#25c9d8", "#3a6cf0", "#7a2fd0"]


def ground(to: Path) -> Path:
    """That picture, with a few clean lines in it: only they show that glass softens what is behind it."""
    small = Image.new("RGB", (len(GLOW[0]), len(GLOW)))
    for y, row in enumerate(GLOW):
        for x, colour in enumerate(row):
            small.paste(colour, (x, y, x + 1, y + 1))
    out = small.resize((1920, 1080), Image.BICUBIC)
    lines = Image.new("L", (3840, 2160))
    draw = ImageDraw.Draw(lines)
    for i in range(9):
        reach = 500 + 330 * i
        draw.ellipse((2900 - reach, 2300 - reach, 2900 + reach, 2300 + reach), outline=70 - 5 * i, width=90)
    out.paste("#ffffff", mask=lines.resize(out.size, Image.LANCZOS))
    out.save(to)
    return to


def render(skin: Path, behind: Path | None = None) -> Image.Image:
    with tempfile.TemporaryDirectory() as folder:
        to = Path(folder) / "skin.png"
        if panel := WITHOUT.get(skin.name):
            skin = Path(shutil.copytree(skin, Path(folder) / skin.name))
            text = (skin / "skin.toml").read_text(encoding="utf-8")
            (skin / "skin.toml").write_text(text.replace(f"[panel.{panel}]\n", f"[panel.{panel}]\nopacity = 0\n"), encoding="utf-8")
        words = [str(EXE), "--render", str(skin), str(to), *([] if skin.name in CLOSED else ["--open"])]
        words += ["--wallpaper", str(behind)] if behind else []
        done = subprocess.run(words, capture_output=True, encoding="utf-8", cwd=ROOT)
        if not to.exists():
            sys.exit(f"{skin.name}: {done.stdout}{done.stderr}")
        return Image.open(to).convert("RGB")


def around(image: Image.Image, shown: Image.Image | None = None) -> Image.Image:
    """The panels in the middle, with a little of the desktop around them. `shown`: the same on another wallpaper, to take it from."""
    # The desktop only changes from top to bottom, so its left edge knows all of it.
    empty = image.crop((0, 0, 1, image.height)).resize(image.size)
    left, top, right, bottom = ImageChops.difference(image, empty).convert("L").point(lambda v: 255 if v > 2 else 0).getbbox()
    scale = max((right - left + 48) / SIZE[0], (bottom - top + 48) / SIZE[1], 0.6)
    w, h = min(round(SIZE[0] * scale), image.width), min(round(SIZE[1] * scale), image.height)
    x = min(max((left + right - w) // 2, 0), image.width - w)
    y = min(max((top + bottom - h) // 2, 0), image.height - h)
    part = (shown or image).crop((x, y, x + w, y + h))
    # One that takes the whole screen has another shape than the picture: more of the desktop above and below it.
    high = round(SIZE[0] * h / w)
    out = (shown or empty).crop((x, y, x + w, y + h)).resize(SIZE)
    out.paste(part.resize((SIZE[0], high), Image.LANCZOS), (0, (SIZE[1] - high) // 2))
    return out


def one(skin: Path) -> str:
    to = skin / "preview.png"
    glass = None
    if 'backdrop = "frost"' in (skin / "skin.toml").read_text(encoding="utf-8"):
        with tempfile.TemporaryDirectory() as folder:
            glass = render(skin, ground(Path(folder) / "ground.png"))
    # A few hundred colours are enough at this size, and make a third of the file.
    made = around(render(skin), glass)
    few = made.quantize(256)
    # Only with a palette given does Pillow mix them, which a picture behind glass needs, or it shows steps.
    (made.quantize(palette=few, dither=Image.Dither.FLOYDSTEINBERG) if glass else few).save(to, optimize=True)
    return f"{skin.name}: {to.stat().st_size // 1024} KB"


if __name__ == "__main__":
    names = sys.argv[1:] or [p.name for p in sorted((ROOT / "skins").iterdir())]
    folders = [f for n in names for f in ([ROOT / n, *sorted((ROOT / n).glob("*/"))] if "/" in n else [ROOT / "skins" / n])]
    with ThreadPoolExecutor(4) as pool:
        for line in pool.map(one, [f for f in folders if (f / "skin.toml").is_file()]):
            print(line)
