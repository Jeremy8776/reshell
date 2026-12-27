# Reshell

A whole desktop for Windows 11 that you can shape in any way. Working name.

Status on 26/12/2026: steps 1 to 4 are done: the bar, hiding the taskbar, the panel engine, and what you need to use it
daily without a terminal: the control panel, quick settings, the launcher and the skin editor. Several skins can be on
at the same time.
Everything on screen is a panel described by a skin file: shapes, places, states, movement and small safe scripts. It can hide the Windows
taskbar and take its place, which is off by default. It takes no keys, apart from one shortcut and the Windows key
if you choose so, and does not start with Windows.

**Taskbar gone? Press Ctrl and Esc.** It comes out with Windows' own Start, whoever has the Windows key. To get it back for good, double-click `restore-taskbar.cmd`, or untick "Automatically
hide the taskbar" in Windows Settings, Personalisation, Taskbar. More ways: [recovery](docs/TASKBAR-RECOVERY.md).

## Run it

In this folder:

    cargo run -p reshell

Then click Reshell's icon beside the clock. Windows puts it behind the arrow at first. The **control panel** opens:
the skins are on the left, and **the switch beside each one puts it on the screen or takes it away**. Any of them can be on
together, up to 12. A click on a skin turns the page to it: change its look, copy it, answer for what it may do, open its
file, read its mistakes. **Settings**, at the bottom left, has what belongs to Reshell itself:
the shortcut, the Windows key, hiding or showing the Windows taskbar, and quitting. The control panel is not part of any skin, so it also
works when a skin is broken. Shift and right click on a panel, or a right click on the icon, opens a short menu with the
same way in. On a panel it can also switch that skin off.

**Bars stand side by side.** Take one with the mouse and pull it: along the edge, to the opposite edge or to another screen.
The others make way. A bar beside the left or right edge stays at such an edge. Reshell remembers where you put bars and
widgets. **Put it back** on the page of a skin undoes that. Only when an edge is full does a bar stand in a second row,
further in, and its page says so.

**When two skins want the same shortcut or the Windows key, the one that was switched on first gets it.** To change who is first, switch the
first one off and on again.

**Change its look** in the control panel changes the colours, sizes, places and movement of the skin with sliders and colour
pickers. The panels change at once, and it is saved by itself into the skin file. Comments in it stay. Press "Make a copy"
first if you want to keep the example as it is.

Or open the skin file from there, change something and save. The skins to begin with:

| Skin | What to do with it |
|---|---|
| `dock` | Move the mouse along the buttons. Open and close a program |
| `bubble` | Click the clock, and a panel bubbles out of the bar |
| `toss` | Take the widget on the desktop and throw it |
| `notes` | Write a note on the desktop and press Enter. Click a note to drop it |
| `quick` | Click the right end of the bar: volume, brightness, network and Bluetooth |
| `launcher` | Click "Search" on the bar, type a few letters and press Enter to start a program |
| `start` | Click "Start" on the bar. Right-click a program to pin it. The Windows key can open it, see below |

- Another skin: "Make a copy" in the control panel, or copy a folder in `skins` yourself
- Open with the control panel: `cargo run -p reshell -- --panel`. With certain skins and no others:
  `cargo run -p reshell -- dock notes`
- Check a skin without showing it: `cargo run -p reshell -- --check mine`
- Hiding the taskbar: start `target\debug\reshell.exe` directly after building, not through `cargo run`
- Give the taskbar back: `target\debug\reshell.exe --restore`
- Tests: `cargo test`

The `launcher` skin can also open with a shortcut, such as Alt and Space. Choose it in the settings of the control panel. It
is off until then.

**The Windows key can open the `start` skin.** Switch the skin on, then click "Use it for Reshell" beside "Windows key" in the
settings of the control panel. The key pressed alone then opens the panel. Windows and E, Windows and the arrows and all others
stay as they are. Windows' own Start opens with Ctrl and Esc, or with "Windows Start" at the bottom of the panel. When Reshell
quits, crashes or hangs, the key opens Windows' own Start again by itself. Its "Power" button locks, sleeps, signs out, restarts
and shuts down, and Reshell asks before each of them.

Reshell remembers which skins are on. Its own settings are in `%LOCALAPPDATA%\Reshell\settings.toml`, and your answers about what skins may do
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

- Unplug a screen and plug it in again.
- A real game on each screen. Look for the black screens reported for Smooth, also with a full-screen video: a script played one on each
  screen, but cannot see what a monitor really shows.
- Sleep and wake. The clock should be right at once.
- Sign out and in while hiding. The taskbar should be back.

And two quick ones, with any setting:

- Ctrl+C, Ctrl+X and Ctrl+V in the text field of the `notes` skin.
- "Show the Windows taskbar" in the menu of Reshell's icon beside the clock. It was tried, but afterwards the setting still said
  that the taskbar is to be hidden. It may have been hidden again by hand, so try it once more.
- "Switch ... off" in the menu of a panel, with several skins on.
- "Make a copy" with several skins on, and the skin editor with the real mouse and keyboard, on a second screen and with display scaling.
- The `start` skin by hand: searching and starting a program with Enter, and pinning one.
- The launcher with its real shortcut and keyboard, and with a program that asks for administrator rights.
- The Windows key while a real game or a program running as administrator is in front, and on another keyboard layout.
- The power buttons of the `start` skin: only the questions were tried, nothing was really locked or shut down.
- Quick settings: mute, Wi-Fi and Bluetooth, the pages of Windows Settings, and another sound output.

Tested on 26/12/2026: a restart of Explorer, a plain full-screen window (the panels and the strips hide and come
back), a program running as administrator (its button brings it to the front, but cannot minimise it), a click
beside an open panel, dragging a widget to every screen, five skins on together and switched one by one, dragging bars
along an edge, to the top and to both other screens (with messages in place of the real mouse), marking text with the
mouse, and the volume and brightness sliders with pulls and the wheel. By Jeremy's own hand on the same day: the Windows key alone and
with E, D, L and Shift+S, "Hide it..." in the settings, Ctrl+Esc ten times and "Windows Start" while the taskbar is hidden, dragging a
bar along the edge, to the top and to another screen while it is hidden, "Put it back", and the icon beside the clock.
By a script on 27/12/2026: the main screen at 150% with the taskbar hidden and at 125% with it showing, while Reshell runs (the bars are redrawn sharp, in the
right places), and, both hidden and showing, a full-screen video on each screen and the Windows key with such a video in front (Windows' own Start opens). One of the three screens, the MSI, does not take a brightness.

Failed on 27/12/2026, not mended yet:

- A bar sometimes stays on top of a full-screen video. Seen only with the first video window after Reshell started, on the two side screens.
- When the scale of a screen goes up to 150%, an open control panel moves and can hang over the bottom edge.

## Known limits

- The notes of the `notes` skin are forgotten when Reshell restarts, and when the skin is switched off.
- While a program that runs as administrator is in front, the Windows key opens Windows' own Start.
- Win+D may cover or hide panels on the desktop layer.

More of them are in [the decisions](docs/DECISIONS.md).

## Next

Step 5 in `BRIEF.md`: tray and notifications.
