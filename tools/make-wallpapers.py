"""Draws the wallpapers of the themes that come with Reshell: soft hills in the colours of the theme.

Run it with Pillow and numpy installed. The pictures are ours, so they have the licences of the project.
"""
from pathlib import Path

import numpy as np
from PIL import Image

W, H = 3840, 2160
THEMES = Path(__file__).resolve().parent.parent / "themes"

# The sky from top to bottom, then the hills from the far one to the near one.
LOOKS = {
    "paper": (["#dfe6ee", "#f3ece1", "#f7dfc9"], ["#e3cfc0", "#cfc0bd", "#aeb3bf", "#8795a9", "#667a94"]),
    "moss": (["#0d1712", "#1a2b22", "#33483a"], ["#2b4033", "#22362a", "#1a2b21", "#132219", "#0c1811"]),
    "obsidian": (["#000000", "#050505", "#141414"], ["#1c1c1c", "#141414", "#0d0d0d", "#070707", "#000000"]),
    "ivory": (["#f3e3c3", "#fbf0d6", "#ffe9b8"], ["#efd6a3", "#e0bf86", "#cba36b", "#ae8453", "#8b663f"]),
    "frost": (["#b9d3ea", "#d9e8f5", "#f4f8fb"], ["#cfe0ee", "#b0cbe0", "#8db0cd", "#6990b3", "#476f94"]),
    "petal": (["#f3c9d8", "#fbdfe4", "#fff0e6"], ["#f5cfd6", "#ebb0c0", "#d98ea6", "#bb6c8a", "#914c6b"]),
    "graphite": (["#141518", "#212328", "#363a42"], ["#30343b", "#272a30", "#1e2025", "#16181b", "#0e0f11"]),
    "harbour": (["#070e1c", "#10264a", "#2a5478"], ["#1f4366", "#173453", "#102640", "#0a1a2e", "#060f1c"]),
    "fig": (["#130c1c", "#2c1b40", "#5e3a66"], ["#4a2d57", "#392245", "#2a1934", "#1d1125", "#120a18"]),
    "ember": (["#1a0d09", "#472014", "#a34f26"], ["#743820", "#552818", "#3c1c12", "#27120c", "#170a07"]),
}


def rgb(code):
    return np.array([int(code[i : i + 2], 16) for i in (1, 3, 5)], float)


def ridge(x, seed, rough):
    """The height of a hill line at each place, as a sum of a few waves."""
    r = np.random.default_rng(seed)
    out = np.zeros_like(x)
    for n in range(1, 7):
        out += np.sin(x * n * r.uniform(0.7, 1.3) * 2.1 + r.uniform(0, 6.3)) * rough / n**1.25
    return out


def draw(sky, hills, seed):
    x = np.linspace(0, 3.2, W)
    y = np.linspace(0, 1, H)[:, None]
    stops = np.array([rgb(c) for c in sky])
    at = np.linspace(0, 0.75, len(sky))
    picture = np.stack([np.interp(y, at, stops[:, i]) for i in range(3)], -1).repeat(W, 1)
    for n, colour in enumerate(hills):
        top = 0.48 + n * 0.105 + ridge(x, seed + n, 0.022 + 0.008 * n)
        # One pixel of soft edge, and each hill is a little lighter at its foot, as in mist.
        cover = np.clip((y - top) * H + 0.5, 0, 1)[..., None]
        mist = np.clip((y - top) / 0.3, 0, 1)[..., None] * 0.28
        picture += (rgb(colour) * (1 - mist) + stops[-1] * mist - picture) * cover
    # A little noise, or the soft slopes show steps.
    picture += np.random.default_rng(seed).normal(0, 0.7, (H, W, 1))
    return Image.fromarray(np.clip(picture + 0.5, 0, 255).astype("uint8"))


for number, (name, (sky, hills)) in enumerate(LOOKS.items()):
    draw(sky, hills, 11 + 20 * number).save(THEMES / name / f"{name}.jpg", quality=88, optimize=True)
