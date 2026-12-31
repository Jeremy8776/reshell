# Working on Reshell

A whole desktop for Windows 11 that you can shape in any way. This page is for whoever works on it. How to **use** Reshell is in [everyday use](docs/GUIDE.md), and what to do when something goes wrong is in [help](docs/HELP.md).

**Taskbar gone? Press Ctrl and Esc.** To get it back for good, double-click `restore-taskbar.cmd` in this folder, or untick "Automatically hide the taskbar" in Windows Settings, Personalisation,
Taskbar, Taskbar behaviours. More ways: [recovery](docs/TASKBAR-RECOVERY.md).

## Where it stands

Everything on the screen is a panel described by a skin file: shapes, places, states, movement and small safe scripts. The bar, hiding the taskbar, the panel engine, the control panel, the launcher, the icons beside the
clock, notifications, windows, files, themes, packages, connections and questions are built. The build order and what each step means is in [BRIEF.md](BRIEF.md), what was tried and what was not in
[what is tested](docs/TESTED.md), and what changed in each version in the [changelog](CHANGELOG.md).

## Run it from source

You need Rust and Microsoft's C++ build tools: the two commands are in the [README](README.md#start), under "Build it yourself". The rules for changes are in [CONTRIBUTING.md](CONTRIBUTING.md).

    cargo run -p reshell -- --panel

| To | Command |
|---|---|
| Open it with the control panel | `cargo run -p reshell -- --panel` |
| Start certain skins and no others | `cargo run -p reshell -- dock notes` |
| Check a skin without showing it | `cargo run -p reshell -- --check mine` |
| Paint a picture of a skin without showing it | `cargo run -p reshell -- --render mine mine.png --open` |
| Make a package | `cargo run -p reshell -- --pack mine`, or `--pack packs/frosted-glass` |
| Give the taskbar back | `target\debug\reshell.exe --restore` |
| Take back all that Reshell changed in Windows | `target\debug\reshell.exe --remove`. With `--everything` your own skins and settings go to the Recycle Bin too |
| Run the tests of one package | `cargo test --locked -p reshell-skin` |

- **Pictures.** The windows, programs and readings in them are made up. Without `--open` they have only the panels that are open from the start. `--theme paper` paints them in the colours of that theme, and `--wallpaper lake.jpg` puts a picture of yours behind them.
- **A second copy beside the first**, with settings of its own: `$env:RESHELL_HOME = "$env:TEMP\reshell-try"` and then `cargo run -p reshell -- dock`. Its icon says "Reshell (reshell-try)". It cannot hide the taskbar while the first does.
- **Hiding the taskbar:** start `target\debug\reshell.exe` directly after building, not through `cargo run`.
- **Packs that do not come with Reshell** are in `packs`. The first is [Frosted Glass](packs/frosted-glass/readme.md). Its icon is drawn by `tools/make-frost-icon.py`. Any pack can have one: `icon.png` beside its `pack.toml`.
- **The documentation:** `python tools/check-docs.py` looks at every link, and `python tools/check-recipes.py target\debug\reshell.exe` at every skin in it. How the site is made is in [the docs](docs/README.md#the-site).

Build output stays in `target` and is ignored by Git. GitHub checks format, lints, tests and the documentation after each push (`.github/workflows/ci.yml`). The public repository is https://github.com/Jeremy8776/reshell.

## Read

**First:**

1. [BRIEF.md](BRIEF.md): goal, decisions, build order, licensing rules and known traps.
2. [Words](docs/TERMS.md): what we call a widget, a shell, a skin and a theme.
3. [Decisions](docs/DECISIONS.md): technical choices, measurements and known limits.
4. [CONTRIBUTING.md](CONTRIBUTING.md): how to build, check and write, and what will not be accepted.

**Then what you work on:**

| Page | What is in it |
|---|---|
| [Skin settings](docs/SKIN-SETTINGS.md) | Every setting, with defaults and limits. The reference for the format |
| [Scripts](docs/SCRIPTS.md) | What a script can do and what it cannot |
| [Panels](docs/PANELS.md) | The design of the format |
| [Data sources](docs/SOURCES.md) | The design of what a skin can read, and which parts are built |
| [Helpers](docs/HELPERS.md) | Programs of your own that hand data to a skin. An example is in `examples`, which nothing installs |
| [Commands](docs/COMMANDS.md) | Telling a running Reshell something from outside |
| [Install, update, remove](docs/INSTALL.md) | The installer and the ZIP file. Their code is in `packaging` and `crates/reshell/src/setup` |
| [Bases](docs/BASES.md) | How a copy of a skin follows the one that it came from. `python tools/base-changes.py v0.2.1 HEAD` lists what changed in the default skins, for the text of a release |
| [Pass on a skin](docs/SHARING.md) | Making, submitting and installing a package, and what may be in one |
| [Connect anything](docs/CONNECTIONS.md), [Services](docs/SERVICES.md) | Calendars, files, and services with a sign-in |
| [Answer programs](docs/ASK.md) | How a program, a script or an assistant asks something, and the hook for Claude Code |
| [Frosted glass](docs/FROST.md), [its movement](docs/FROST-MOTION.md) | What other interfaces do, and what ours is made of |
| [Settings and themes](docs/THEMES.md) | The design of the editor, layouts and themes |
| [Windows](docs/WINDOWS.md) | The overview, tiling with gaps, Alt+Tab and windows that glide |
| [Files and menus](docs/FILES.md), [In place of Explorer](docs/EXPLORER.md) | Files in a skin, and a file window of our own |
| [Hiding the taskbar](docs/TASKBAR-RECOVERY.md) | Design, tests and known limits |
| [What is tested](docs/TESTED.md) | What was tried and how, and what nobody has tried yet |
| [Making a release](docs/RELEASING.md), [Signing](docs/SIGNING.md) | The steps, what the ZIP file holds, and how Reshell can get a free signature. Nothing is signed yet |
| [Vendored code](vendor/README.md) | What came from Smooth, and its licence |

## Next

All steps of the build order in [BRIEF.md](BRIEF.md) up to 8 are built. Of step 7, entries of other programs in our menu are for later, see [Files and menus](docs/FILES.md). Of step 8 what is left is to try it, see [Settings and themes](docs/THEMES.md).
What still has to be tried is in [what is tested](docs/TESTED.md#not-tested-yet).
