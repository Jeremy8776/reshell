# Reshell

A skinnable shell for Windows 11, in the spirit of Rainmeter. Working name.

Status on 26/12/2026: slice 1 is built. A bar runs beside the normal taskbar and follows its skin file live.
It hides nothing, takes no keys, writes nothing to the registry and does not start with Windows.

## Run it

In this folder:

    cargo run -p reshell

Then open `skins/starter/skin.toml`, change something and save. Right-click the bar to edit the skin or quit.

- Another skin: copy `skins/starter` to `skins/mine` and run `cargo run -p reshell -- mine`
- Check a skin without showing it: `cargo run -p reshell -- --check mine`
- Tests: `cargo test`

## Read

- [Skin settings](docs/SKIN-SETTINGS.md): every setting, with defaults and limits.
- [BRIEF.md](BRIEF.md): goal, decisions, build order, licensing rules and known traps.
- [Decisions](docs/DECISIONS.md): technical choices, measurements and known limits.
- [Vendored code](vendor/README.md): what came from Smooth, and its licence.

This folder is the only working copy. Build output stays in `target` and is ignored by Git. There is no
GitHub repository yet.

## Not tested yet

- Display scaling other than 100%, and screens plugged in or out while it runs
- Real games in full screen, and the black screens reported for Smooth
- Sleep and wake, a restart of Explorer, programs that run as administrator

## Next

Slice 2 in `BRIEF.md`: hide the taskbar and always be able to give it back. Recovery must work when our own
program is gone. Design and test that first.
