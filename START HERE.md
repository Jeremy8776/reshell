# Reshell

A whole desktop for Windows 11 that you can shape in any way. Working name.

Status on 26/12/2026: steps 1 and 2 are built. A bar follows its skin file live. It can hide the Windows
taskbar and take its place, which is off by default. It takes no keys and does not start with Windows.

**Taskbar gone? Press the Windows key.** To get it back for good, double-click `restore-taskbar.cmd`, or untick "Automatically
hide the taskbar" in Windows Settings, Personalisation, Taskbar. More ways: [recovery](docs/TASKBAR-RECOVERY.md).

## Run it

In this folder:

    cargo run -p reshell

Then open `skins/starter/skin.toml`, change something and save. Right-click the bar to edit the skin,
to hide or show the Windows taskbar, or to quit.

- Another skin: copy `skins/starter` to `skins/mine` and run `cargo run -p reshell -- mine`
- Check a skin without showing it: `cargo run -p reshell -- --check mine`
- Hiding the taskbar: start `target\debug\reshell.exe` directly after building, not through `cargo run`
- Give the taskbar back: `target\debug\reshell.exe --restore`
- Tests: `cargo test`

Reshell's own settings are in `%LOCALAPPDATA%\Reshell\settings.toml`. A skin cannot change them.

## Read

- [Skin settings](docs/SKIN-SETTINGS.md): every setting, with defaults and limits.
- [BRIEF.md](BRIEF.md): goal, decisions, build order, licensing rules and known traps.
- [Hiding the taskbar and giving it back](docs/TASKBAR-RECOVERY.md): design, tests and known limits.
- [Decisions](docs/DECISIONS.md): technical choices, measurements and known limits.
- [Vendored code](vendor/README.md): what came from Smooth, and its licence.

This folder is the only working copy. Build output stays in `target` and is ignored by Git. There is no
GitHub repository yet.

## Not tested yet

These need Jeremy, each with hiding switched on and again with it off:

- Display scaling: set one screen to 125% or 150% while Reshell runs. The bar should be redrawn sharp.
- Unplug a screen and plug it in again.
- A real game and a full-screen video on each screen. Look for the black screens reported for Smooth.
- Sleep and wake. The clock should be right at once.
- Sign out and in while hiding. The taskbar should be back.

Tested on 26/12/2026: a restart of Explorer, a plain full-screen window (the bar and the strips hide and come
back), and a program running as administrator (its button brings it to the front, but cannot minimise it).

## Next

Step 3 in `BRIEF.md`: the panel engine. The goal is now a whole desktop, not a bar, so everything on screen
becomes a panel described by skin files, with states, movement and safe scripts.
