"""Draws the grain of the pack Frosted Glass: packs/frosted-glass/SKIN/grain.png. Run it with Pillow and numpy installed.

    python tools/make-frost.py

It is white with a little opacity that differs from dot to dot, so it goes with every theme. All skins have the same one, because a
skin can only show pictures from its own folder. They lay it four times beside each other at its own size: a picture that is
stretched or shrunk to a panel loses its grain.
"""
from pathlib import Path

import numpy as np
from PIL import Image

PACK = Path(__file__).resolve().parent.parent / "packs" / "frosted-glass"
SIZE = 450
MIDDLE, ROUGH = 8, 10  # opacity of 255: on average, and how much it differs
STEP = 5  # few steps make a small file, and nobody sees them

noise = np.random.default_rng(7).normal(MIDDLE, ROUGH, (SIZE, SIZE))
image = Image.fromarray(np.clip(np.round(noise / STEP), 0, 9).astype("uint8"))
image.putpalette([255] * 30)
for skin in sorted(PACK.glob("*/skin.toml")):
    if '"grain.png"' in skin.read_text("utf-8"):
        to = skin.with_name("grain.png")
        image.save(to, optimize=True, transparency=bytes(i * STEP for i in range(10)))
        print(f"{skin.parent.name}: {to.stat().st_size // 1024} KB")
