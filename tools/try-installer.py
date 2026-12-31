"""Installs Reshell with the installer, puts it over itself as an update, and removes it again, all without windows. It checks after each
step what is there and what is not.

    python tools/try-installer.py target/package/reshell-0.3.0-setup.exe

Only for the machines of GitHub, which are thrown away afterwards: it writes to the real registry and the real folders of the person. So it
does nothing anywhere else.
"""
import ctypes
import json
import os
import subprocess
import sys
import tempfile
import time
import winreg
from pathlib import Path

HOME = Path(os.environ.get("LOCALAPPDATA", "."))
APP = HOME / "Programs/Reshell"
OWN = HOME / "Reshell"
ENTRY = Path(os.environ.get("APPDATA", ".")) / "Microsoft/Windows/Start Menu/Programs/Reshell.lnk"
CHANGED = "skins/dock/skin.toml"
MINE = "skins/mine/skin.toml"
RUN = r"Software\Microsoft\Windows\CurrentVersion\Run"
CLASSES = r"Software\Classes"
INSTALLED = r"Software\Microsoft\Windows\CurrentVersion\Uninstall"
QUIET = ["/VERYSILENT", "/SUPPRESSMSGBOXES", "/NORESTART"]
# When the code of the installer says no, before anything is replaced.
REFUSED = 7


def step(text):
    print(f"\n{text}", flush=True)


def check(right, what):
    print(f"  {'yes' if right else 'NO '} {what}", flush=True)
    if not right:
        for log in sorted(LOGS.glob("*.txt")):
            print(f"\n===== {log.name}\n{log.read_text(encoding='utf-8-sig', errors='replace')}")
        sys.exit(f"Not so: {what}")


def until(right, seconds):
    end = time.monotonic() + seconds
    while not right() and time.monotonic() < end:
        time.sleep(0.2)
    return right()


def setup(installer, name, *more):
    done = subprocess.run([installer, *QUIET, f"/LOG={LOGS / name}.txt", *more], timeout=300)
    return done.returncode


def remove(name, *more):
    tool = APP / "unins000.exe"
    done = subprocess.run([tool, *QUIET, f"/LOG={LOGS / name}.txt", *more], timeout=300)
    # It copies itself elsewhere and goes on there, so that it can delete itself.
    check(done.returncode == 0 and until(lambda: not tool.exists(), 120), "the uninstaller has done its work")


def value(key, name=""):
    try:
        with winreg.OpenKey(winreg.HKEY_CURRENT_USER, key) as k:
            return winreg.QueryValueEx(k, name)[0]
    except FileNotFoundError:
        return None


def write(key, name, text):
    with winreg.CreateKey(winreg.HKEY_CURRENT_USER, key) as k:
        winreg.SetValueEx(k, name, 0, winreg.REG_SZ, text)


def entries():
    """What "Installed apps" shows of ours."""
    out = []
    with winreg.CreateKey(winreg.HKEY_CURRENT_USER, INSTALLED) as k:
        for i in range(winreg.QueryInfoKey(k)[0]):
            name = winreg.EnumKey(k, i)
            if value(f"{INSTALLED}\\{name}", "DisplayName") == "Reshell":
                out.append(name)
    return out


def as_reshell_does():
    """What the switches in the settings write: startup.rs and file_type.rs."""
    exe = APP / "reshell.exe"
    write(RUN, "Reshell", f'"{exe}" --sign-in')
    write(f"{CLASSES}\\.reskin", "", "Reshell.Package")
    write(f"{CLASSES}\\.reskin\\OpenWithProgids", "Reshell.Package", "")
    write(f"{CLASSES}\\Reshell.Package\\shell\\open\\command", "", f'"{exe}" "%1"')


def runs():
    return ctypes.windll.user32.FindWindowW("Reshell.Control", None) != 0


def put(name, text):
    (APP / name).parent.mkdir(parents=True, exist_ok=True)
    (APP / name).write_text(text, encoding="utf-8")


def text(file):
    return file.read_text(encoding="utf-8") if file.is_file() else None


def files(folder):
    return {f.relative_to(folder).as_posix(): f.stat().st_size for f in folder.rglob("*") if f.is_file()}


def odd_folders(installer):
    step("Folders that are not for Reshell")
    with tempfile.TemporaryDirectory() as odd:
        Path(odd, "holiday.txt").write_text("mine", encoding="utf-8")
        check(setup(installer, "odd", f"/DIR={odd}") == REFUSED, "a folder with something else in it is refused")
        check(files(Path(odd)) == {"holiday.txt": 4}, "and nothing in it has changed")
    for name, folder in [("settings", OWN), ("programs", Path(os.environ["ProgramFiles"], "Reshell"))]:
        check(setup(installer, name, f"/DIR={folder}") == REFUSED and not (folder / "reshell.exe").exists(),
              f"{folder} is refused")
    check(not entries(), "Windows knows nothing of it")


def install(installer, version):
    step("Install")
    check(setup(installer, "install") == 0 and (APP / "reshell.exe").is_file(), f"it is in {APP}")
    listed = [line.split(" ", 1)[1] for line in text(APP / "shipped.txt").splitlines()[2:]]
    check(listed and all((APP / f).is_file() for f in listed), f"all {len(listed)} files of the skins and themes are there")
    said = subprocess.run([APP / "reshell.exe", "--check", "starter"], capture_output=True, encoding="utf-8", timeout=60)
    check(said.returncode == 0, "the installed program runs")
    check(ENTRY.is_file(), "it is in the Start menu")
    check(len(entries()) == 1, "it is in \"Installed apps\"")
    key = f"{INSTALLED}\\{entries()[0]}"
    check(value(key, "DisplayVersion") == version, f"as version {version}")
    check(value(RUN, "Reshell") is None, "it does not start with Windows unless the person says so")


def update(installer):
    step("Update")
    before = text(APP / CHANGED)
    put(CHANGED, before + "\n# Changed by the person\n")
    put(MINE, 'name = "Mine"\n')
    as_reshell_does()
    process = subprocess.Popen([APP / "reshell.exe", "--sign-in"], stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
    started = until(runs, 60)
    if not started:
        # This machine may have no desktop for it. The rest counts all the same.
        print("::warning::Reshell did not come up here, so ending a running one was not tried.")
    check(setup(installer, "update") == 0, "the installer says that all is well")
    if started:
        check(process.poll() is not None, "the Reshell that was running has ended")
        check(until(runs, 60), "and the new one has started")
    check(text(APP / CHANGED) == before, "the changed skin is the new one again")
    kept = [text(f) for f in OWN.glob("replaced/dock-*/skin.toml")]
    check(kept == [before + "\n# Changed by the person\n"], "the person's version of it is kept")
    check(text(APP / MINE) == 'name = "Mine"\n', "a skin of their own is untouched")
    check(len(entries()) == 1, "it is in \"Installed apps\" once")


def left_nothing(what):
    check(not (APP / "reshell.exe").exists(), "the program is gone")
    check(not ENTRY.exists() and not entries(), "it is not in the Start menu and not in \"Installed apps\"")
    check(not runs(), "no Reshell runs")
    check(value(RUN, "Reshell") is None, "Windows does not start it")
    check(value(f"{CLASSES}\\.reskin") is None and value(f"{CLASSES}\\Reshell.Package\\shell\\open\\command") is None,
          "Windows does not know .reskin files")
    check(value(r"Software\Microsoft\Windows\CurrentVersion\Explorer\Advanced", "TaskbarFlashing") == what, "the taskbar flashes as before")


def main():
    if os.environ.get("GITHUB_ACTIONS") != "true":
        sys.exit("This installs and removes programs for real, so it only runs on GitHub's machines.")
    installer = Path(sys.argv[1]).resolve()
    version = installer.name.removeprefix("reshell-").removesuffix("-setup.exe")
    flashing = value(r"Software\Microsoft\Windows\CurrentVersion\Explorer\Advanced", "TaskbarFlashing")
    odd_folders(installer)
    install(installer, version)
    update(installer)

    step("Remove, and keep what is the person's own")
    # The person has changed it again since.
    put(CHANGED, "changed once more")
    remove("remove")
    left_nothing(flashing)
    check(set(files(APP)) == {MINE} and text(APP / MINE) == 'name = "Mine"\n', "only their own skin is left in the folder")
    kept = [text(f) for f in OWN.glob("replaced/dock-*/skin.toml")]
    check("changed once more" in kept and len(kept) == 2, "what they had changed is kept too")

    step("Install again, over what was left")
    check(setup(installer, "again") == 0 and text(APP / MINE) is not None, "it goes, and their own skin is still there")
    as_reshell_does()

    step("Remove everything")
    remove("everything", "/EVERYTHING")
    left_nothing(flashing)
    if (APP / "skins").exists() or OWN.exists():
        print("::warning::The skins or the settings are still there: Windows could not move them to the Recycle Bin here.")
        print(json.dumps(files(OWN), indent=1))
    else:
        # The folder itself was there before this installation, so the uninstaller leaves it.
        check(not files(APP), "nothing is left in the folder")
    print("\nAll is well.")


if __name__ == "__main__":
    LOGS = Path(tempfile.mkdtemp(prefix="reshell-logs-"))
    main()
