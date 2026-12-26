# Technical decisions

Choices made while building steps 1 and 2 on 26/12/2026. The goal and Jeremy's own decisions are in `BRIEF.md`.

## Structure

- `crates/skin`: the panel format (step 3): validation, states, actions, layout and movement. No Windows code.
- `crates/oldbar`: the bar format of step 1, which the program still uses. It goes when the panels have windows.
- In both, text sizes come in through a trait, so tests need no window.
- `crates/taskbar`: hiding the taskbar, giving it back, and keeping room for the bar.
- `crates/reshell`: windows, drawing, system readings and input.
- `vendor`: three unchanged crates from Smooth. See `vendor/README.md`.

## Skin format

- One folder per skin with one `skin.toml`. Order in the file is order on the bar.
- Settings are read by hand from the parsed file, not with derived code. That way every mistake is
  reported at once with its line, and a typo gets a suggestion.
- Unknown settings are errors. Every number has a range. Files over 256 KiB are refused.
- Limits in step 1: one bar per skin, one font per bar, one apps item, one button per window.

## Live reload

- The rule "accept completely or change nothing" and the check for unchanged bytes follow `LiveFile` in
  Rust UI Live. No code was taken: that project checks its file ten times a second, reads JSON with a fixed
  schema and includes a network endpoint, none of which fits here.
- Windows wakes our thread when the folder changes. The file is read after 60 ms of quiet.
- The error message is drawn by the program with its own font and colours. A skin cannot hide it.
- If the file is broken from the start, the starter skin built into the program is shown.

## Windows side

- Two windows per screen, as proposed in the brief. They cover only a strip along the edge, not the whole
  screen, to stay out of the way of games. When the edge changes, the bar jumps instead of gliding.
- The bar keeps to the usable part of the screen, so it never lies over the taskbar. Beside the
  taskbar it does not reserve room, so maximised windows go under it. In place of the taskbar it does.
- News about windows comes from the shell message Windows sends to registered windows, and from
  out-of-process window events. Neither is a hook in other programs. Neither sees keys.
- The bar hides on a screen whose topmost window fills it. While every bar is hidden, the clock and load
  readings stop.
- Load is shown in whole per cent. Smaller changes are not painted.
- Processor load is busy time as Windows counts it. Task Manager also weighs clock speed, so its number can
  differ.
- Windows settings for animation effects and transparency are followed.
- Screen readers get a toolbar with a button for each window. It is made from the same record as painting
  and clicking.

## Hiding the taskbar

The design and its tests are in `TASKBAR-RECOVERY.md`. The choices behind it:

- **Windows' own automatic hiding, not hiding the window.** It is the only way in which the taskbar stays within
  reach when nothing of ours is left. It uses one documented call, which may also look less suspicious to
  Defender.
- **The guard waits on a pipe**, not on a process number. Windows closes the pipe however Reshell ends.
- **Room comes from Windows' application bars.** Measured: Windows gives the room back as soon as the process
  that holds it is ended by force.
- **Reserved room** is the bar with its margin on both sides, and never more than a quarter of the screen.
- **The switch is in the program**, in its menu and its own `settings.toml`. Switching it on asks first.

## Script language: Luau

Chosen on 26/12/2026 for step 3, from the current documentation of Rhai 1.27, Lua 5.4 and Luau (through `mlua` 0.12),
and a trial of Rhai and Luau. In the trial both ran the script of one panel, a list of 20 open windows, without a
window on screen. Then each got scripts made to do harm, with 50 ms and, for Luau, 8 MB.

| | Rhai | Lua 5.4 | Luau |
|---|---|---|---|
| Licence | MIT or Apache | MIT | MIT |
| Sandbox | Yes | To be built by hand | Built in: no files, programs or bytecode, libraries locked |
| Limit on memory | Only for each value, not in total | In total | In total |
| Limit on time | Checked at each operation | Not inside library functions | Also inside the slow library functions tried |
| Added to the program | 3.5 MB | not tried | 1.6 MB |
| First build | 26 s with download | not tried | 58 s with download, needs the C++ compiler we have |
| The panel's script | 107 µs | not tried | 8 µs |

- Luau stopped all 18 harmful or faulty scripts: endless loops, also inside `pcall`, endless recursion, memory
  eaten in five ways, and slow searching, replacing and sorting. The latest stop came after 53.6 ms.
- Files, programs and loading code were out of reach, and the libraries could not be changed.
- Syntax and running errors name file and line. A script stopped for time or memory gives no line by itself.
- Rhai stopped its endless scripts too, but has no limit on total memory.
- The Luau page warns that a slow function of ours cannot be interrupted, so what we hand to scripts must be quick.

## Checked by measurement

- **Spring `Period`.** Smooth's claim holds: it behaves as 1/ω, not as the time of one oscillation. The bar's
  edge was sampled on screen and compared with the exact spring. At speed 8 and damping 0.5 the difference
  was 1.6 pixels over a move of 730. At speed 12 and damping 1 it was 1.5 pixels.
- **Idle.** With only fixed text, 8 seconds used no measurable processor time. With the starter skin, 20
  seconds held 11 paints, all of them load readings that had changed.

## Known limits

- A window that runs as administrator can be brought to the front but may refuse to be minimised.
- If the skin's folder is deleted, the program looks for it once a second until it is back.
- The bar cannot be reached with the keyboard yet. That needs keys, which come from step 4 on.
