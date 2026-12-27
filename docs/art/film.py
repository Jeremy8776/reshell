"""Films the README's demo. Run from the repository: `python docs/art/film.py`.

Reshell itself makes the frames, without showing them: its own skins, springs, throws and scripts, with windows, a
mouse and a clock that are made up (`crates/reshell/src/render/film.rs`). So the film comes out the same every time
and nothing of the person's gets into it. Here only the pointer is added. Needs Pillow and ffmpeg.
"""

import os
import subprocess
import tempfile
from pathlib import Path

from PIL import Image, ImageDraw

HERE = Path(__file__).resolve().parent
ROOT = HERE.parent.parent
RATE = 20  # as in film.rs
FINE = 4  # the pointer is drawn larger and made smaller, so its edges are smooth
ARROW = [(0, 0), (0, 17), (4, 13.3), (6.8, 19.6), (9.6, 18.4), (6.9, 12.2), (12.2, 12.2)]


def pointer(pressed: bool) -> Image.Image:
    size = 1.15 if pressed else 1.3
    image = Image.new("RGBA", (30 * FINE, 34 * FINE))
    points = [((x * size + 3) * FINE, (y * size + 3) * FINE) for x, y in ARROW]
    draw = ImageDraw.Draw(image)
    draw.polygon(points, fill="#ffffff")
    draw.line([*points, points[0], points[1]], fill="#14181f", width=round(1.5 * FINE), joint="curve")
    return image.resize((30, 34), Image.LANCZOS)


def main() -> None:
    arrows = {pressed: pointer(pressed) for pressed in (False, True)}
    with tempfile.TemporaryDirectory() as folder:
        words = ["cargo", "test", "-p", "reshell", "--bin", "reshell", "the_film_of_the_readme", "--", "--ignored"]
        subprocess.run(words, cwd=ROOT, env={**os.environ, "RESHELL_FILM": folder}, check=True)
        for number, line in enumerate((Path(folder) / "mouse.txt").read_text().splitlines()):
            x, y, pressed = line.split()
            frame = Path(folder) / f"{number:04}.png"
            image = Image.open(frame).convert("RGB")
            arrow = arrows[pressed == "1"]
            image.paste(arrow, (round(float(x)) - 3, round(float(y)) - 3), arrow)
            image.save(frame)
        # One set of colours for the whole film, and only what has changed in each frame.
        colours = "split[a][b];[a]palettegen=max_colors=128:stats_mode=full[p];[b][p]paletteuse=dither=none:diff_mode=rectangle"
        make = ["ffmpeg", "-v", "error", "-y", "-framerate", str(RATE), "-i", str(Path(folder) / "%04d.png")]
        subprocess.run([*make, "-vf", colours, "-loop", "0", str(HERE / "film.gif")], check=True)
    print("film.gif", (HERE / "film.gif").stat().st_size // 1024, "KB")


if __name__ == "__main__":
    main()
