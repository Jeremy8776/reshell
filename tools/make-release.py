"""Packs a built reshell.exe with all it needs into a ZIP file, and tries it out.

    cargo build --release --locked -p reshell
    python tools/make-release.py

It writes target/package/reshell-VERSION-windows-x64.zip and a .sha256 beside it. Only files that git knows get in, so a
skin of your own does not. The licences of all libraries in the program go along. A library without one stops the build.
The same commit and program give the same ZIP file. GitHub does all this in .github/workflows/release.yml.
tools/make-installer.py makes the installer out of the ZIP file.
"""
import argparse
import hashlib
import json
import os
import re
import shutil
import subprocess
import sys
import tempfile
import tomllib
import zipfile
from datetime import datetime, timezone
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
TARGET = "x86_64-pc-windows-msvc"
TOP = "Reshell"
FOLDERS = ["skins", "themes"]
FILES = ["restore-taskbar.cmd", "tools/restore-taskbar.ps1", "tools/claude-code/permission.ps1", "LICENSE-MIT", "LICENSE-APACHE"]
LICENCE = re.compile(r"(licen[sc]e|copying|copyright|notice|unlicense)", re.I)
# It has no licence file of its own. It comes from the same repository as mlua.
SAME_AS = {"mlua-sys": "mlua"}

README = """Reshell {version}

A desktop for Windows 11 that you can shape in any way.

START
  Extract the whole ZIP file first, to a folder that may stay, for example in your user folder.
  Then double-click reshell.exe. The control panel opens. Later you find it behind Reshell's icon beside the clock.
  Reshell is not signed yet, so Windows may warn about it.

TASKBAR GONE?
  Press Ctrl and Esc. To get it back for good, double-click restore-taskbar.cmd. It works without Reshell too.

UPDATE
  Quit Reshell, and extract the new ZIP file to the same place. That replaces the skins that come with Reshell. Your own
  copies stay. So press "Make a copy" in the control panel before you change one. If you did not, the new Reshell puts your
  old files into %LOCALAPPDATA%\\Reshell\\replaced when it starts, and tells you.
  Reshell can tell you when there is a new version. It asks you first whether it may look.

REMOVE
  With the installer: in the settings of Windows, Apps, Installed apps.
  With the ZIP file: open a terminal in this folder and run

    .\\reshell --remove

  It quits Reshell, gives the taskbar back and takes away the start with Windows and the type of .reskin files. Then delete
  this folder. Your own skins are in it. Your settings are in %LOCALAPPDATA%\\Reshell, which you can delete as well.

Guide and source: https://github.com/Jeremy8776/reshell
Licence: MIT or Apache-2.0, at your choice. Those of the libraries are in LICENSES-OF-LIBRARIES.txt.
"""


def run(*command):
    return subprocess.run(command, cwd=ROOT, check=True, capture_output=True, encoding="utf-8").stdout


def libraries():
    """Every package whose code ends up in the program: (name, version, licence, folder)."""
    data = json.loads(run("cargo", "metadata", "--format-version", "1", "--locked", "--filter-platform", TARGET))
    packages = {p["id"]: p for p in data["packages"]}
    needs = {n["id"]: n["deps"] for n in data["resolve"]["nodes"]}
    todo, seen = [i for i, p in packages.items() if p["name"] == "reshell"], set()
    while todo:
        one = todo.pop()
        # Macros run while building and are not in the program.
        if one in seen or any("proc-macro" in t["kind"] for t in packages[one]["targets"]):
            continue
        seen.add(one)
        for need in needs[one]:
            # luau0-src is needed to build mlua-sys only, but what it builds is Luau, which is in the program.
            into = any(k["kind"] is None for k in need["dep_kinds"])
            if packages[need["pkg"]]["name"] == "luau0-src":
                seen.add(need["pkg"])
            elif into:
                todo.append(need["pkg"])
    for p in sorted((packages[i] for i in seen), key=lambda p: (p["name"], p["version"])):
        if not p["name"].startswith("reshell"):
            yield p["name"], p["version"], p["license"], Path(p["manifest_path"]).parent


def licences():
    found = list(libraries())
    folders = {name: folder for name, _, _, folder in found}
    texts = {}
    for name, version, licence, folder in found:
        folder = folders[SAME_AS.get(name, name)]
        files = sorted(f for f in folder.iterdir() if f.is_file() and LICENCE.match(f.name))
        if not files:
            sys.exit(f"{name} {version} ({licence}) has no licence file. Look at it and say in SAME_AS where its licence is.")
        for f in files:
            text = "\n".join(f.read_text(encoding="utf-8").split("\r\n")).strip()
            texts.setdefault(text, []).append(f"{name} {version} ({licence})")
    out = ["Reshell contains the libraries named here, and the standard library of Rust (MIT OR Apache-2.0,",
           "https://github.com/rust-lang/rust). Each text stands below the libraries that it belongs to."]
    # Not a library, but some of our code is adapted from it.
    adapted = (ROOT / "crates/reshell/src/preview/LICENSE-PixelPerch").read_text(encoding="utf-8").strip()
    texts.setdefault(adapted, []).append("PixelPerch 1.4.2 (MIT), https://github.com/Rover1218/PixelPerch, for the preview of files")
    for text, names in texts.items():
        out += ["", "=" * 100, *dict.fromkeys(names), "=" * 100, "", text]
    return "\n".join(out) + "\n"


def mark(bytes_):
    """What tells files apart, as `home::mark_in` in the program makes it. 64 bits of FNV-1a. It proves nothing."""
    h = 0xCBF29CE484222325
    for b in bytes_:
        h = (h ^ b) * 0x100000001B3 & 0xFFFFFFFFFFFFFFFF
    return h


def shipped(files, version):
    """The list by which Reshell knows what came with it and what the person has changed. crates/reshell/src/setup reads it."""
    lines = [f"{mark(b):016x} {name}" for name, b in sorted(files.items()) if name.split("/")[0] in FOLDERS]
    return "\n".join(["# What came with this version, and a mark of what was in it. Reshell keeps what you have changed.",
                      f"version {version}", *lines]).encode() + b"\n"


def contents(program, version):
    """What gets into the package: path to bytes."""
    lines = lambda text: "\r\n".join(text.splitlines()).encode() + b"\r\n"
    known = run("git", "ls-files", "--", *FOLDERS).splitlines()
    out = {f: (ROOT / f).read_bytes() for f in [*known, *FILES]}
    out["restore-taskbar.cmd"] = lines(out["restore-taskbar.cmd"].decode())
    out["reshell.exe"] = program.read_bytes()
    out["shipped.txt"] = shipped(out, version)
    out["README.txt"] = lines(README.format(version=version))
    out["LICENSES-OF-LIBRARIES.txt"] = lines(licences())
    return out


def pack(files, to):
    when = datetime.fromtimestamp(int(run("git", "log", "-1", "--format=%ct")), timezone.utc).timetuple()[:6]
    with zipfile.ZipFile(to, "w") as z:
        for name in sorted(files):
            entry = zipfile.ZipInfo(f"{TOP}/{name}", when)
            entry.compress_type = zipfile.ZIP_DEFLATED
            z.writestr(entry, files[name])


def try_out(package):
    """Extract it elsewhere and let the program in it check every skin in it. Nothing is shown."""
    # A name of its own, so that no skins folder of this repository is found on the way up.
    with tempfile.TemporaryDirectory(prefix="reshell-package-") as folder:
        with zipfile.ZipFile(package) as z:
            z.extractall(folder)
        top = Path(folder, TOP)
        env = {**os.environ, "RESHELL_HOME": str(Path(folder, "home"))}
        skins = sorted(p.name for p in (top / "skins").iterdir())
        for skin in skins:
            done = subprocess.run([top / "reshell.exe", "--check", skin], cwd=folder, env=env, capture_output=True,
                                  encoding="utf-8", timeout=60)
            if done.returncode or str(top).lower() not in done.stdout.lower():
                sys.exit(f"The packaged skin {skin} is not in order:\n{done.stdout}{done.stderr}")
    return len(skins)


def main():
    ask = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    ask.add_argument("--exe", type=Path, default=ROOT / "target/release/reshell.exe")
    ask.add_argument("--out", type=Path, default=ROOT / "target/package")
    ask.add_argument("--tag", help="stop unless this is v and the version in Cargo.toml")
    a = ask.parse_args()
    version = tomllib.loads((ROOT / "Cargo.toml").read_text(encoding="utf-8"))["workspace"]["package"]["version"]
    if a.tag and a.tag != f"v{version}":
        sys.exit(f"The tag is {a.tag}, but Cargo.toml says {version}")
    shutil.rmtree(a.out, ignore_errors=True)
    a.out.mkdir(parents=True)
    package = a.out / f"reshell-{version}-windows-x64.zip"
    pack(contents(a.exe, version), package)
    number = hashlib.sha256(package.read_bytes()).hexdigest()
    Path(f"{package}.sha256").write_text(f"{number}  {package.name}\n", encoding="utf-8", newline="\n")
    print(f"{package}\n{package.stat().st_size / 1e6:.1f} MB, {try_out(package)} skins checked, SHA-256 {number}")


if __name__ == "__main__":
    main()
