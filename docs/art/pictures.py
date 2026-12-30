"""Draws the pictures of the README. Run from the repository, after `cargo build -p reshell`:

    python docs/art/pictures.py

The panels are not redrawn here: Reshell paints every one itself, with `--render`, so the pictures cannot drift
away from what is on the screen. The windows, programs and readings in them are made up by Reshell. Needs
Pillow, and the free Figtree font for the banner.
"""

import subprocess
import sys
import tempfile
from pathlib import Path

from PIL import Image, ImageChops, ImageDraw, ImageFont

HERE = Path(__file__).resolve().parent
ROOT = HERE.parent.parent
EXE = ROOT / "target" / "debug" / "reshell.exe"
SKINS = ROOT / "skins"
sys.path.insert(0, str(ROOT / "tools"))
shell = __import__("make-icon")  # our own icon

INK, PAPER, WHITE = "#1d2140", "#f3efe6", "#ffffff"
FONT = "Figtree-VariableFont_wght.ttf"


def font(size: int, weight: int) -> ImageFont.FreeTypeFont:
    try:
        face = ImageFont.truetype(FONT, size)
    except OSError:
        face = ImageFont.truetype(Path.home() / "AppData/Local/Microsoft/Windows/Fonts" / FONT, size)
    face.set_variation_by_axes([weight])
    return face


# ---------------------------------------------------------------- what Reshell paints


def render(skin: Path, opened: bool = True) -> Image.Image:
    with tempfile.TemporaryDirectory() as folder:
        to = Path(folder) / "skin.png"
        words = [str(EXE), "--render", str(skin), str(to), *(["--open"] if opened else [])]
        done = subprocess.run(words, capture_output=True, text=True, cwd=ROOT)
        if not to.exists():
            sys.exit(f"{skin}: {done.stdout}{done.stderr}")
        return Image.open(to).convert("RGB")


def empty(image: Image.Image) -> Image.Image:
    """The desktop behind the panels. It only changes from top to bottom, so its left edge knows all of it."""
    return image.crop((0, 0, 1, image.height)).resize(image.size)


def used(image: Image.Image) -> tuple[int, int, int, int]:
    """Where the panels are, with their shadows."""
    different = ImageChops.difference(image, empty(image)).convert("L").point(lambda v: 255 if v > 2 else 0)
    box = different.getbbox()
    if not box:
        sys.exit("There is no panel in this picture.")
    return box


def around(image: Image.Image, wide: int, high: int) -> Image.Image:
    """A piece of this shape with the panels in its middle, and no smaller than them."""
    left, top, right, bottom = used(image)
    scale = max((right - left + 40) / wide, (bottom - top + 40) / high, 0.5)
    w, h = round(wide * scale), round(high * scale)
    x = min(max((left + right - w) // 2, 0), image.width - w)
    y = min(max((top + bottom - h) // 2, 0), image.height - h)
    return image.crop((x, y, x + w, y + h)).resize((wide, high), Image.LANCZOS)


def save(image: Image.Image, name: str) -> None:
    image.convert("RGB").save(HERE / name, optimize=True)
    print(name, image.size)


# ---------------------------------------------------------------- the pictures


def banner() -> None:
    """The letters and our icon stand on a bar at the bottom of the screen."""
    wide, high, ground, fine = 1600, 600, 446, 4
    image = Image.new("RGB", (wide * fine, high * fine), PAPER)
    draw = ImageDraw.Draw(image)
    draw.rectangle([0, ground * fine, wide * fine, high * fine], fill=INK)
    face = font(322 * fine, 900)
    icon = shell.paint(256).resize((256 * fine, 256 * fine), Image.LANCZOS)
    letters, space = face.getlength("Reshell"), 56 * fine
    left = round((wide * fine - letters - space - icon.width) / 2)
    draw.text((left, ground * fine), "Reshell", font=face, fill=INK, anchor="ls")
    # Round letters hang a little below the line.
    draw.rectangle([0, ground * fine, wide * fine, high * fine], fill=INK)
    image.paste(icon, (round(left + letters + space), ground * fine - icon.height), icon)
    line = "A whole desktop for Windows 11 that you can shape in any way."
    draw.text((left + 16 * fine, 523 * fine), line, font=font(38 * fine, 600), fill=WHITE, anchor="lm")
    save(image.resize((wide, high), Image.LANCZOS), "banner.png")


def desktop() -> None:
    """Several skins together. Each was painted alone, and the bars are moved side by side as Reshell does it."""
    bars = [render(SKINS / "start"), render(SKINS / "dock", False), render(SKINS / "quick", False)]
    whole = empty(bars[0])
    resting = [used(render(SKINS / "start", False)), used(bars[1]), used(bars[2])]
    middle, lap = whole.width // 2, 8
    total = sum(r[2] - r[0] for r in resting) - lap * (len(bars) - 1)
    x = middle - total // 2
    places = []
    for rest in resting:
        places.append(x - rest[0])
        x += rest[2] - rest[0] - lap
    for image, place in zip(bars, places):
        paste(whole, image, place)
    paste(whole, render(SKINS / "notes"), -700, 60)
    paste(whole, render(SKINS / "toss"), 1150)
    save(whole.crop((0, 60, whole.width, whole.height)), "desktop.png")


def paste(whole: Image.Image, image: Image.Image, by: int, down: int = 0) -> None:
    box = used(image)
    piece = image.crop(box)
    mask = ImageChops.difference(image, empty(image)).convert("L").point(lambda v: 255 if v else 0).crop(box)
    at = (box[0] + by, box[1] + down, box[2] + by, box[3] + down)
    if min(piece.convert("L").getextrema()) < 60:  # a dark panel: its shadow must not wipe out what is under it
        soft = ImageChops.difference(image, empty(image)).convert("L").point(lambda v: 255 if 0 < v < 12 else 0).crop(box)
        there = ImageChops.difference(whole, empty(whole)).convert("L").point(lambda v: 255 if v else 0).crop(at)
        soft = ImageChops.multiply(soft, there)
        whole.paste(ImageChops.darker(piece, whole.crop(at)), at, soft)
        mask = ImageChops.subtract(mask, soft)
    whole.paste(piece, at, mask)


def gallery() -> None:
    for name in ["start", "launcher", "quick", "bubble", "notes", "toss", "tray", "dock", "starter"]:
        save(around(render(SKINS / name), 640, 400), f"skin-{name}.png")


LOOKS = [
    {},
    {"#14181fe6": "#f6efe2f2", "#ffffff12": "#0000000f", "#ffffff22": "#0000001c", "#f2f5fa99": "#3a2f2599",
     "#f2f5fa": "#3a2f25", "#ffc46b": "#e2725b", "#2a1c05": "#ffffff"},
    {"#14181fe6": "#0b1f1aee", "#ffc46b": "#5ce1a5", "#2a1c05": "#04261a", "radius = 16": "radius = 3",
     "radius = 24": "radius = 4", "radius = 22": "radius = 4", "radius = 15": "radius = 2", "radius = 17": "radius = 2"},
    {"#14181fe6": "#3b2a6bf2", "#ffc46b": "#ff8fc7", "#2a1c05": "#3a0a26", "radius = 16": "radius = 26",
     "radius = 24": "radius = 40"},
]


def looks() -> None:
    """One skin and four versions of its file."""
    text = (SKINS / "quick" / "skin.toml").read_text(encoding="utf8")
    pieces = []
    with tempfile.TemporaryDirectory() as folder:
        for number, change in enumerate(LOOKS):
            new = text
            for old, value in change.items():
                assert old in new, old
                new = new.replace(old, value)
            skin = Path(folder) / f"look{number}"
            skin.mkdir()
            (skin / "skin.toml").write_text(new, encoding="utf8")
            pieces.append(around(render(skin), 800, 560))
    whole = Image.new("RGB", (1600, 1120))
    for number, piece in enumerate(pieces):
        whole.paste(piece, (number % 2 * 800, number // 2 * 560))
    save(whole, "looks.png")


def steps() -> None:
    """The widget of docs/FIRST-WIDGET.md after each step: the first two are whole files in the guide, the third is the
    finished one without its button."""
    guide = (HERE.parent / "FIRST-WIDGET.md").read_text(encoding="utf8")
    done = (HERE / "widget" / "skin.toml").read_text(encoding="utf8")
    files = [part.split("```")[0] for part in guide.split("```toml\n")[1:3]]
    files += [done.replace(', "water"]', "]"), done]
    whole = Image.new("RGB", (1600, 400))
    with tempfile.TemporaryDirectory() as folder:
        for number, text in enumerate(files):
            skin = Path(folder) / f"step{number}"
            skin.mkdir()
            (skin / "skin.toml").write_text(text.replace("x = 60", "x = 400"), encoding="utf8")
            (skin / "water.luau").write_bytes((HERE / "widget" / "water.luau").read_bytes())
            image = render(skin)
            left, top, right, _ = used(image)
            x = max((left + right) // 2 - 140, 0)
            piece = image.crop((x, max(top - 20, 0), x + 280, max(top - 20, 0) + 280))
            whole.paste(piece.resize((400, 400), Image.LANCZOS), (number * 400, 0))
    save(whole, "widget.png")


if __name__ == "__main__":
    if len(sys.argv) > 1:
        SKINS = Path(sys.argv[1]).resolve()
    banner()
    desktop()
    gallery()
    looks()
    save(around(render(HERE / "hello"), 800, 330), "hello.png")
    steps()
