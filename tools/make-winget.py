"""Writes the three files that winget wants for a version, out of the templates in packaging/winget. It sends nothing anywhere.

    python tools/make-winget.py --file target/package/reshell-0.3.0-setup.exe
    python tools/make-winget.py --version 0.3.0 --sha256 NUMBER

It needs the version, the address and the SHA-256 of the installer. The version comes from the name of the file, and the address is that of
the release on GitHub, if nothing else is said. They go to target/winget, in the folders that winget has. How to submit them is in
docs/RELEASING.md.
"""
import argparse
import hashlib
import re
import shutil
import sys
from datetime import date
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
TEMPLATES = ROOT / "packaging/winget"
IDENTIFIER = "Jeremy8776.Reshell"
ADDRESS = "https://github.com/Jeremy8776/reshell/releases/download/v{0}/reshell-{0}-setup.exe"


def product_code():
    """Under this Windows knows the installation. Inno Setup makes it out of AppId."""
    said = re.search(r"^AppId=\{(\{[0-9A-F-]{36}\})$", (ROOT / "packaging/reshell.iss").read_text(encoding="utf-8"), re.M)
    return said[1] + "_is1" if said else sys.exit("There is no AppId in packaging/reshell.iss")


def manifests(version, url, sha256, day):
    if not re.fullmatch(r"\d+\.\d+\.\d+", version):
        sys.exit(f"{version} is no version of three numbers")
    if not re.fullmatch(r"[0-9A-Fa-f]{64}", sha256):
        sys.exit("A SHA-256 has 64 digits")
    if not re.fullmatch(r"https://[^\s'\"#]+", url):
        sys.exit("The address has to begin with https://")
    words = {"VERSION": version, "URL": url, "SHA256": sha256.upper(), "PRODUCT": product_code(), "DATE": day}
    out = {}
    for file in sorted(TEMPLATES.glob("*.yaml")):
        text = re.sub(r"@([A-Z0-9]+)@", lambda m: words[m[1]], file.read_text(encoding="utf-8"))
        name = "" if file.stem == "version" else f".{file.stem}"
        out[f"{IDENTIFIER}{name}.yaml"] = text
    return out


def main():
    ask = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    what = ask.add_mutually_exclusive_group(required=True)
    what.add_argument("--file", type=Path, help="the installer, exactly as it is in the release")
    what.add_argument("--sha256")
    ask.add_argument("--version")
    ask.add_argument("--url")
    ask.add_argument("--date", default=date.today().isoformat(), help="of the release, such as 2027-01-31")
    ask.add_argument("--out", type=Path, default=ROOT / "target/winget")
    a = ask.parse_args()
    version = a.version
    if a.file and not version:
        said = re.fullmatch(r"reshell-(.+)-setup\.exe", a.file.name)
        version = said[1] if said else None
    if not version:
        sys.exit("Say the version with --version")
    sha256 = a.sha256 or hashlib.sha256(a.file.read_bytes()).hexdigest()
    made = manifests(version, a.url or ADDRESS.format(version), sha256, a.date)
    publisher, name = IDENTIFIER.split(".")
    folder = a.out / "manifests" / publisher[0].lower() / publisher / name / version
    shutil.rmtree(folder, ignore_errors=True)
    folder.mkdir(parents=True)
    for file, text in made.items():
        (folder / file).write_text(text, encoding="utf-8", newline="\n")
    print(folder)


if __name__ == "__main__":
    main()
