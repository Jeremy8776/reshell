"""Writes SHA256SUMS beside the files of a release, with one line for each, as `sha256sum --check` and people read it.

    python tools/make-sums.py target/package

It is the last step, after everything is signed, because a signature changes the file.
"""
import hashlib
import sys
from pathlib import Path

NAME = "SHA256SUMS"


def sums(folder):
    files = sorted(f for f in folder.iterdir() if f.suffix in (".zip", ".exe"))
    return [(hashlib.sha256(f.read_bytes()).hexdigest(), f.name) for f in files]


def main():
    if len(sys.argv) != 2:
        sys.exit(__doc__)
    folder = Path(sys.argv[1])
    found = sums(folder)
    if not found:
        sys.exit(f"There is nothing in {folder}.")
    text = "".join(f"{number}  {name}\n" for number, name in found)
    (folder / NAME).write_text(text, encoding="utf-8", newline="\n")
    print(text, end="")


if __name__ == "__main__":
    main()
