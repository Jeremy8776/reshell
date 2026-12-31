# Install, update, remove

Reshell needs Windows 11 on a 64-bit PC. It never asks for administrator rights. There are two ways to get it, both from the
[releases](https://github.com/Jeremy8776/reshell/releases), and both bring the same files.

| | Installer | ZIP file |
|---|---|---|
| File | `reshell-VERSION-setup.exe` | `reshell-VERSION-windows-x64.zip` |
| Where it goes | `%LOCALAPPDATA%\Programs\Reshell`, or a folder that you choose | Wherever you extract it |
| Start menu, "Installed apps" | Yes | No |
| Update | Run the new one | Quit Reshell and extract the new one over it |
| Remove | In the settings of Windows | One command, then delete the folder |

Paths such as `%LOCALAPPDATA%\Reshell` work in the address bar of Explorer.

## Install

**With the installer:** double-click it, look at the folder, and press "Install". Reshell saves changes to skins in its own folder, so it does not go into
"Program Files". It also refuses a folder with other things in it, so that nothing gets mixed up.

**With the ZIP file:** extract all of it to a folder that may stay, for example in your user folder. Then double-click `reshell.exe`. Do not start it from inside the
ZIP file.

Either way, Reshell does not start with Windows until you switch that on in its settings.

### "Windows protected your PC"

Reshell is not signed yet. Windows then does not know who made it, and shows this blue window for a program that few people have downloaded. It does not mean
that something was found. If you want to be sure that your file is the one that we made:

1. Open a terminal in the folder with the download.
2. Run `Get-FileHash reshell-VERSION-setup.exe`, with the real name of the file.
3. Compare the number with the line of that file in `SHA256SUMS`, which is beside it on the page of the release.

If they are the same, press "More info", then "Run anyway". If they are not, delete the file. A PC of a company or school may not offer that button, and then its
administrator decides. If Smart App Control is on in Windows, it can block an unsigned program for good. Do not switch it off just for Reshell.
What we plan about signing is in the [code signing policy](CODE-SIGNING-POLICY.md).

## Update

Reshell can tell you that there is a new version, if you allow it. It downloads nothing by itself.

- **Installer:** run the new one. It lets the running Reshell end in the ordinary way, so your taskbar comes back first. "Start Reshell" on the last page starts the new one.
- **ZIP file:** quit Reshell with its icon beside the clock, extract the new file to the same place, and say yes to replacing files.
- **From the ZIP file to the installer:** quit Reshell, run the installer, and choose the folder in which you have it. In another folder it goes on
  showing the skins that were on from the old folder, also old versions of ours, for as long as that folder is there. Without that folder they are missing.

**Your own skins and settings stay as they are.** The skins that come with Reshell are replaced. If you have changed one of those, your old files go to
`%LOCALAPPDATA%\Reshell\replaced` first, in a folder such as `dock-0-3-0`, and you are told. To go on with your old one, copy that folder into `skins` under a
name of your own, and switch it on in the control panel.

Better is to press "Make a copy" on the page of the skin before you change it. Copies are never replaced.

Three limits for the ZIP file:

- Versions up to 0.2.1 do not know yet which files came with them. Coming from one of those, use the installer, or copy the skins that you have changed first.
  The installer then keeps every skin that is different in the new version, because nobody can tell which ones you have changed.
- Reshell remembers your changes when it starts and when it ends. What you change while it does not run, and replace before it runs again, is lost.
- Extract the files, do not delete the folder first. Your own skins are in it.

## Move to another computer

Quit Reshell on both, and install it on the new one first. Then copy:

| What | From |
|---|---|
| Your own skins and themes | The folders `skins` and `themes` beside `reshell.exe` |
| Settings, places, layouts, answers | `%LOCALAPPDATA%\Reshell` |

- **The same path on both** (with the same user name, for example): everything goes on as it was.
- **Another path:** the files in `%LOCALAPPDATA%\Reshell` name your skins with their whole path. Either replace the old path in the `.toml` and `.txt` files
  there, where a `\` in a `.toml` file is often written `\\`, or copy only the skins and switch them on again in the control panel.
- **Keys and sign-ins do not move.** Windows seals them for your account on that computer. Fill them in, or sign in, again.
- Leave out `taskbar-is-hidden.txt`, `desktop-icons-are-hidden.txt` and `wallpaper-before.toml` if they are there. They are notes about the old computer.
- Skins from a package can also be installed again from the `.reskin` file.

## Remove

**Installed:** Settings of Windows, Apps, Installed apps, Reshell, Uninstall. It asks whether your own skins and settings stay. They do, unless you say
otherwise, and are there again when you install Reshell again.

**ZIP file:** open a terminal in the folder of Reshell and run:

    .\reshell --remove

Then delete the folder. Your own skins are in it, so copy them first if you want to keep them.

Both do the same before any file goes. It works whether Reshell runs or not:

1. A running Reshell ends.
2. The taskbar, the icons on the desktop, the windows of Explorer and the wallpaper are as they were.
3. Reshell does not start with Windows any more, and Windows does not know `.reskin` files any more.

If one of them cannot be done, it says so, and the uninstaller stops before it deletes anything.

`.\reshell --remove --everything` also moves the skins, the themes and your settings to the Recycle Bin. Nothing is deleted for good. If a drive has no
Recycle Bin, they stay where they are, and it says so.

### Without windows

    reshell-VERSION-setup.exe /VERYSILENT /SUPPRESSMSGBOXES
    "%LOCALAPPDATA%\Programs\Reshell\unins000.exe" /VERYSILENT /SUPPRESSMSGBOXES

The second one keeps your skins and settings. Add `/EVERYTHING` to move them to the Recycle Bin. An installer that says no ends with the number 7.

## What is left behind

- Your own skins and themes in the folder of Reshell, and `%LOCALAPPDATA%\Reshell`, if you kept them. In there are also `helpers`, with programs that you put there yourself, and `replaced`, with old files of skins.
- If you once switched off Reshell in the Task Manager, on its page of startup apps, Windows keeps a small note of that. It does nothing.
- If you have chosen Reshell yourself in "Open with", Windows remembers that, and asks again when you open such a file.
- A sign-in at Google: you can take the permission away on the page of your Google account. The key that Reshell had goes with its settings.
- If you connected Claude Code as in [questions of other programs](ASK.md), you have put a line into its settings. Take it out there.

Taskbar gone, and Reshell is too? Press Ctrl and Esc, and see [getting it back](TASKBAR-RECOVERY.md).
