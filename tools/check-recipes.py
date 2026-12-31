"""Runs `reshell --check` on every whole skin that the guides show, so that nobody copies one that does not work.

    python tools/check-recipes.py target/debug/reshell.exe
    python tools/check-recipes.py target/debug/reshell.exe --pictures some/folder

A block of TOML that begins with `format = 2` is a whole skin. When it names a script, that is the next block of Lua on the page.
Other blocks are pieces, and nobody checks those here. It shows nothing on the screen and has settings of its own in a temporary folder.
--pictures also paints each skin, with the panels that a click opens.
"""
import argparse
import os
import re
import subprocess
import sys
import tempfile
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
PAGES = ["docs/RECIPES.md", "docs/FIRST-WIDGET.md", "docs/FROM-RAINMETER.md", "README.md"]
BLOCK = re.compile(r"^```(toml|lua)\n(.*?)^```$", re.M | re.S)
SCRIPT = re.compile(r'^script = "([\w-]+\.luau)"', re.M)


def skins(text):
    """Every whole skin of a page: (its line, skin.toml, the name of its script, the script)."""
    blocks = [(m[1], m[2], text.count("\n", 0, m.start()) + 2) for m in BLOCK.finditer(text)]
    for i, (kind, code, line) in enumerate(blocks):
        if kind == "toml" and code.startswith("format = 2"):
            script = SCRIPT.search(code)
            lua = next((c for k, c, _ in blocks[i + 1:] if k == "lua"), None)
            yield line, code, script and script[1], script and lua


def main():
    args = argparse.ArgumentParser(description=__doc__.split("\n")[0])
    args.add_argument("reshell", type=Path, help="a built reshell.exe")
    args.add_argument("--pictures", type=Path, help="paint each skin into this folder")
    args = args.parse_args()
    program, wrong, number = args.reshell.resolve(strict=True), 0, 0
    with tempfile.TemporaryDirectory() as scratch:
        env = os.environ | {"RESHELL_HOME": str(Path(scratch) / "home")}

        def run(*command):
            return subprocess.run([program, *command], env=env, cwd=scratch, capture_output=True, encoding="utf-8", timeout=60)

        for page in PAGES:
            for line, code, name, lua in skins((ROOT / page).read_text(encoding="utf-8")):
                number += 1
                folder = Path(scratch) / "skins" / f"{Path(page).stem.lower()}-{line}"
                folder.mkdir(parents=True)
                (folder / "skin.toml").write_text(code, encoding="utf-8")
                if name and lua is None:
                    print(f"{page}:{line}: no script {name} follows")
                    wrong += 1
                    continue
                if name:
                    (folder / name).write_text(lua, encoding="utf-8")
                done = run("--check", str(folder))
                # A name in `content` without a part is no mistake for Reshell, but it is one in a guide.
                slip = done.stdout.partition("\nIt reads these")[0].splitlines()[2:]
                if done.returncode or slip:
                    print(f"{page}:{line}:\n{done.stderr or done.stdout}")
                    wrong += 1
                elif args.pictures:
                    args.pictures.mkdir(parents=True, exist_ok=True)
                    painted = run("--render", str(folder), str((args.pictures / f"{folder.name}.png").resolve()), "--open")
                    print(f"{page}:{line}: {(painted.stderr or painted.stdout).strip()}")
    print(f"{number} skins, {wrong} wrong")
    return 1 if wrong or not number else 0


if __name__ == "__main__":
    sys.exit(main())
