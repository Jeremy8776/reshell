"""Films how the ten skins of the pack Frosted Glass move. Run from the repository:

    python docs/art/frosted.py FOLDER [--wall PICTURE] [--skins dock,start]

For each skin it leaves NAME.mp4 and NAME.png, a strip of its frames, in that folder, and all.mp4 with one after the other. Reshell
itself makes the frames, without showing them (`crates/reshell/src/render/film/frosted.rs`), with windows, files and a mouse that are
made up. The picture behind the glass is the one of the previews, or yours. Needs Pillow and ffmpeg.
"""

import argparse
import importlib.util
import json
import os
import subprocess
import tempfile
from concurrent.futures import ThreadPoolExecutor
from pathlib import Path

from PIL import Image, ImageChops, ImageDraw, ImageFont

from film import RATE, ROOT, pointer

BUILD = ["cargo", "test", "-j", "8", "-p", "reshell", "--bin", "reshell", "--no-run", "--message-format=json"]
TEST = ["the_film_of_frosted_glass", "--ignored", "--nocapture"]
SKINS = "dock,start,search,controls,tray,island,calendar,weather,notes,explorer"
AT_ONCE = 10  # so many skins are filmed side by side
SET = 1080, 740  # all.mp4, as large as the largest of them
MOST = 24  # pictures in a strip


def ground(to: Path) -> Path:
    """The picture behind the glass in the previews of the pack."""
    spec = importlib.util.spec_from_file_location("previews", ROOT / "tools" / "make-previews.py")
    previews = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(previews)
    return previews.ground(to)


def film(frames: Path, to: Path, more: list[str] = []) -> None:
    make = ["ffmpeg", "-v", "error", "-y", "-framerate", str(RATE), "-i", str(frames / "%04d.png"), *more]
    subprocess.run([*make, "-c:v", "libx264", "-crf", "17", "-pix_fmt", "yuv420p", str(to)], check=True)


def strip(frames: list[Path], to: Path) -> None:
    """The frames in which most happens, six in a row, each with its second. Only the part of the screen in which something does."""
    small = [Image.open(f).convert("L").resize((160, 110)) for f in frames]
    moved = [0] + [sum(abs(a - b) for a, b in zip(x.tobytes(), y.tobytes())) for x, y in zip(small, small[1:])]
    total, step, seen, picked = sum(moved), sum(moved) / MOST, 0.0, []
    for i, m in enumerate(moved):
        seen += m
        if len(picked) < MOST and seen >= step * len(picked) and total:
            picked.append(i)
    pictures = [Image.open(frames[i]).convert("RGB") for i in picked]
    where = [ImageChops.difference(pictures[0], p).convert("L").point(lambda v: 255 if v > 12 else 0) for p in pictures[1:]]
    boxes = [b for b in (w.getbbox() for w in where) if b]
    left, top = max(min(b[0] for b in boxes) - 20, 0), max(min(b[1] for b in boxes) - 20, 0)
    pictures = [p.crop((left, top, *p.size)) for p in pictures]
    wide = 480
    high = round(pictures[0].height * wide / pictures[0].width)
    sheet = Image.new("RGB", (wide * 6, high * -(-len(pictures) // 6)))
    font = ImageFont.load_default(16)
    for n, (i, p) in enumerate(zip(picked, pictures)):
        p = p.resize((wide, high), Image.LANCZOS)
        ImageDraw.Draw(p).text((8, 6), f"{i / RATE:.2f} s", fill="#ffffff", font=font, stroke_width=2, stroke_fill="#000000")
        sheet.paste(p, (n % 6 * wide, n // 6 * high))
    sheet.save(to)


def built() -> str:
    """The program with the test in it."""
    said = subprocess.run(BUILD, cwd=ROOT, check=True, stdout=subprocess.PIPE, encoding="utf-8").stdout
    made = [json.loads(line).get("executable") for line in said.splitlines() if line.startswith("{")]
    return [m for m in made if m][-1]


def one(skin: str, program: str, folder: Path, wall: Path, to: Path) -> Path:
    """Film this skin. Gives the part of it for all.mp4."""
    env = {**os.environ, "RESHELL_FILM": str(folder), "RESHELL_WALL": str(wall), "RESHELL_SKINS": skin}
    done = subprocess.run([program, *TEST], cwd=ROOT, env=env, capture_output=True, encoding="utf-8")
    if done.returncode:
        raise SystemExit(f"{skin}: {done.stdout}{done.stderr}")
    made, frames = folder / skin, []
    arrows = {pressed: pointer(pressed) for pressed in (False, True)}
    for number, line in enumerate((made / "mouse.txt").read_text().splitlines()):
        x, y, pressed = line.split()
        frames.append(made / f"{number:04}.png")
        image = Image.open(frames[-1]).convert("RGB")
        arrow = arrows[pressed == "1"]
        image.paste(arrow, (round(float(x)) - 3, round(float(y)) - 3), arrow)
        image.save(frames[-1], compress_level=1)
    strip(frames, to / f"{skin}.png")
    film(made, to / f"{skin}.mp4")
    part = folder / f"{skin}.mp4"
    film(made, part, ["-vf", f"pad={SET[0]}:{SET[1]}:(ow-iw)/2:(oh-ih)/2:color=0x14181f"])
    return part


def main() -> None:
    ask = argparse.ArgumentParser()
    ask.add_argument("folder", type=Path)
    ask.add_argument("--wall", type=Path)
    ask.add_argument("--skins", default=SKINS)
    how = ask.parse_args()
    how.folder.mkdir(parents=True, exist_ok=True)
    program = built()
    with tempfile.TemporaryDirectory() as name:
        folder = Path(name)
        wall = (how.wall or ground(folder / "ground.png")).resolve()
        with ThreadPoolExecutor(AT_ONCE) as side:
            parts = list(side.map(lambda s: one(s, program, folder, wall, how.folder), how.skins.split(",")))
        if how.skins == SKINS:
            names = folder / "parts.txt"
            names.write_text("".join(f"file '{p.as_posix()}'\n" for p in parts))
            join = ["ffmpeg", "-v", "error", "-y", "-f", "concat", "-safe", "0", "-i", str(names), "-c", "copy"]
            subprocess.run([*join, str(how.folder / "all.mp4")], check=True)
    print(*(p.name for p in sorted(how.folder.iterdir())))


if __name__ == "__main__":
    main()
