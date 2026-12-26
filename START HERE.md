# Reshell

A whole desktop for Windows 11 that you can shape in any way. Working name.

Status on 26/12/2026: steps 1 to 3 are done: the bar, hiding the taskbar, and the panel engine. Step 4, everything you
need to use it daily without a terminal, is under way: the control panel, quick settings and the launcher are done.
Everything on screen is a panel described by a skin file: shapes, places, states, movement and small safe scripts. It can hide the Windows
taskbar and take its place, which is off by default. It takes no keys, apart from one shortcut
if you choose one, and does not start with Windows.

**Taskbar gone? Press the Windows key.** To get it back for good, double-click `restore-taskbar.cmd`, or untick "Automatically
hide the taskbar" in Windows Settings, Personalisation, Taskbar. More ways: [recovery](docs/TASKBAR-RECOVERY.md).

## Run it

In this folder:

    cargo run -p reshell

Then click Reshell's icon beside the clock. Windows puts it behind the arrow at first. The **control panel** opens:
choose a skin with a click, open its file, read its mistakes, change your answer about what it may do, hide or show
the Windows taskbar, and quit. It is not part of any skin, so it also works when a skin is broken. Shift and right
click on a panel, or a right click on the icon, opens a short menu with the same way in.

Open a skin file from there, change something and save: the panels change at once. The skins to begin with:

| Skin | What to do with it |
|---|---|
| `dock` | Move the mouse along the buttons. Open and close a program |
| `bubble` | Click the clock, and a panel bubbles out of the bar |
| `toss` | Take the widget on the desktop and throw it |
| `notes` | Write a note on the desktop and press Enter. Click a note to drop it |
| `quick` | Click the right end of the bar: volume, brightness, network and Bluetooth |
| `launcher` | Click "Search" on the bar, type a few letters and press Enter to start a program |

- Another skin: copy `skins/starter` to `skins/mine`. It is in the control panel the next time you open it
- Open with the control panel: `cargo run -p reshell -- --panel`. With a certain skin: `cargo run -p reshell -- dock`
- Check a skin without showing it: `cargo run -p reshell -- --check mine`
- Hiding the taskbar: start `target\debug\reshell.exe` directly after building, not through `cargo run`
- Give the taskbar back: `target\debug\reshell.exe --restore`
- Tests: `cargo test`

With the `launcher` skin the control panel also offers a shortcut, such as Alt and Space. It is off until you choose one.

Reshell remembers the skin you chose last. Its own settings are in `%LOCALAPPDATA%\Reshell\settings.toml`, and your answers about what skins may do
in `permissions.toml` beside it. A skin cannot change them.

## Read

- [Skin settings](docs/SKIN-SETTINGS.md): every setting, with defaults and limits.
- [Scripts](docs/SCRIPTS.md): what a script can do and what it cannot.
- [Panels](docs/PANELS.md): the design of the format.
- [BRIEF.md](BRIEF.md): goal, decisions, build order, licensing rules and known traps.
- [Hiding the taskbar and giving it back](docs/TASKBAR-RECOVERY.md): design, tests and known limits.
- [Decisions](docs/DECISIONS.md): technical choices, measurements and known limits.
- [Vendored code](vendor/README.md): what came from Smooth, and its licence.

This folder is the only working copy. Build output stays in `target` and is ignored by Git. There is no
GitHub repository yet.

## Not tested yet

These need Jeremy, each with hiding switched on and again with it off:

- Display scaling: set one screen to 125% or 150% while Reshell runs. The panels should be redrawn sharp.
- Unplug a screen and plug it in again.
- A real game and a full-screen video on each screen. Look for the black screens reported for Smooth.
- Sleep and wake. The clock should be right at once.
- Sign out and in while hiding. The taskbar should be back.

And two quick ones, with any setting:

- Ctrl+C, Ctrl+X and Ctrl+V in the text field of the `notes` skin.
- Reshell's icon in the notification area. Windows puts it behind the arrow at first; drag it out to keep it in
  sight. A click opens the control panel, a right click the menu.
- "Hide the Windows taskbar" in the control panel. It leads to the same question as before.

Tested on 26/12/2026: a restart of Explorer, a plain full-screen window (the panels and the strips hide and come
back), a program running as administrator (its button brings it to the front, but cannot minimise it), a click
beside an open panel, dragging a widget to every screen, and marking text with the mouse.

## Known limits

- The place of a dragged widget is forgotten when Reshell restarts.
- Win+D may cover or hide panels on the desktop layer.

More of them are in [the decisions](docs/DECISIONS.md).

## Next

Step 4 in `BRIEF.md`: the skin editor.
