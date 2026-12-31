"""Makes the installer out of the ZIP file of a release, so that both bring the same files.

    python tools/make-release.py
    python tools/make-installer.py --iscc "C:/path/to/ISCC.exe"

It needs Inno Setup 6.7, writes target/package/reshell-VERSION-setup.exe, and starts nothing of it. The script for Inno Setup is
packaging/reshell.iss. GitHub does all this in .github/workflows/release.yml, and tries the installer out with tools/try-installer.py.
"""
import argparse
import shutil
import subprocess
import sys
import zipfile
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
TOP = "Reshell"
AFTER = "-windows-x64.zip"


def the_package(folder):
    found = sorted(folder.glob(f"reshell-*{AFTER}"))
    if len(found) != 1:
        sys.exit(f"There should be one ZIP file in {folder}, and there are {len(found)}. Run tools/make-release.py first.")
    return found[0], found[0].name.removeprefix("reshell-").removesuffix(AFTER)


def main():
    ask = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    ask.add_argument("--iscc", type=Path, required=True, help="the compiler of Inno Setup, ISCC.exe")
    ask.add_argument("--package", type=Path, default=ROOT / "target/package")
    a = ask.parse_args()
    package, version = the_package(a.package.resolve())
    # A place of its own, that only this script uses.
    stage = ROOT / "target/installer"
    shutil.rmtree(stage, ignore_errors=True)
    with zipfile.ZipFile(package) as z:
        z.extractall(stage)
    defined = {"Version": version, "Files": stage / TOP, "Output": package.parent}
    subprocess.run([a.iscc, "/Qp", *(f"/D{k}={v}" for k, v in defined.items()), ROOT / "packaging/reshell.iss"], check=True)
    installer = package.parent / f"reshell-{version}-setup.exe"
    print(f"{installer}\n{installer.stat().st_size / 1e6:.1f} MB")


if __name__ == "__main__":
    main()
