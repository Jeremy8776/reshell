# Building the panel engine: plan and findings

Working note for step 3. Delete it when step 3 is done. The format is in `PANELS.md`, the acceptance list in `BRIEF.md`.
Jeremy has agreed to the format on 26/12/2026: build without stopping for each part.

## Where it stands

Stages 1 to 5 are done: reader, layout, windows, triggers, movement, scripts, permissions, slider, text field, screen readers.
Stage 6 is partly done: all five skins are in `skins`, and `SKIN-SETTINGS.md`, `SCRIPTS.md`, `PANELS.md`, `DECISIONS.md` and
`START HERE.md` are written for the new format. `the_guide_explains_every_setting` keeps the guide complete.

Seen on the screen on 26/12/2026: typing, Enter, Esc, slider, throwing, list events, `after`, states from a script, a stopped script with
its warning, the question about programs (No, asked again, Yes, program started), notes falling in, dropping out and
shuffling. Slider and field were read and set through UI Automation.

## Still open

1. **Text too wide.** Text with `wrap = true` and `width = "fill"` beside something else in a row is broken for the whole width of the
   row, not for what is left. In `skins/notes` a long line comes too close to the right edge. Probably `Layout::text` in
   `crates/skin/src/layout.rs`, measured before the row shares out its room. Not confirmed. Fix it with a test.
2. Look at `skins/dock`, `skins/bubble` and `skins/toss` once more with the finished engine, `on.wall` of the toss included.
3. Not tried: clipboard keys in a field, marking text with the mouse, a real click beside an open panel (the change of window works),
   the notification area icon, dragging to another screen.
4. Hiding the taskbar with the new code: **ask Jeremy first**, then start `target\debug\reshell.exe` directly.
5. Measure use at idle again with all five skins. Before scripts: 0 ms in 20 s with only a widget, about 1.2 ms a second
   with the starter skin. Put the result into `DECISIONS.md`.
6. Go through "Step 3 is done when" in `BRIEF.md` point by point. Mark step 3 as done there and in `START HERE.md`.
7. At the end: build without `fake-mouse`, all tests with the recovery cases, clippy, file lengths (`crates/skin/src/read.rs` has 491
   lines). Then delete this note and the links to it.

## Where things are in `crates/reshell`

- `app.rs` holds everything and takes the events. `show.rs` builds scenes and gives them to the `View`s, `act.rs` does triggers,
  actions and the one shared timer, `hand.rs` the mouse, `typing.rs` text fields, `scripts.rs` the scripts of the panels,
  `permit.rs` the programs a skin may start, `clipboard.rs` plain text.
- `view.rs` is one panel on one screen with its two windows. `draw/` are its visuals: `drive` the numbers, `piece` a part,
  `sheet` the panel, `art` what is painted. `strip.rs` works out the window of a panel at an edge.
- `uia.rs` is for screen readers, `clicks.rs` hears clicks beside our panels, `tray.rs` is the icon.
- `on.change` with `item.` works for windows, not for lists of your own.

## Trying things out

- `cargo build -p reshell --features fake-mouse` leaves out the news that the mouse left, so messages alone can hover. Build without it at the end.
- Post `WM_MOUSEMOVE`, `WM_LBUTTONDOWN` and `WM_LBUTTONUP` to the window of class `Reshell.Input`, and `WM_CLOSE` to `Reshell.Control` to quit.
- `RESHELL_HOME` moves the settings to another folder. Use a scratch folder, by its absolute path.

## What `crates/skin` gives you

- `LiveSkin::offer(Files, check)` reads a folder: skin file, scripts, and picture stamps. `check` tests a script's syntax.
- `Session` holds what is going on: open panels, states, `my`, hover, pressed, dragged, focus, mouse, `spots` (where free
  panels were dragged to, by panel name), `home` (screen and mouse when opened). `run` does actions, `wake` and `next` do `wait`,
  `effects` gives what the program must do: switch a window, start a program, run a script function.
- `seats(skin, session, screens)` says which panel is on which screen, in the order to build them.
- `Stage::build(panel, area, others)` gives a `Scene`: a tree of `Node`s with goals only. `others` are the scenes of the same
  screen built before.
- `Scene::hit`, `shape` (for the window region), `seen`, and `answers` (nearest part with an answer to a trigger).
- `Track` is one number on its way (rest, spring with delay, flight). It mirrors the compositor, so a new goal starts from the
  exact place and speed. `Flight` gives friction and bounces, `frames()` for the compositor, `walls` for `on.wall`, and
  `flight::speed` the speed of the hand.
- `Edit` is a text field without a window.

Children of a panel have places on the screen, deeper nodes in their holder. Closed panels keep the layout of their
open content; only `body.rect` and the look follow the closed state. Free panels have their body at (0, 0) and their place in
`look.x` and `look.y`.

## Decisions for the windows (`crates/reshell`)

- **Own tree of visuals instead of `Glass`.** Each node has a property set with x, y, w, h, radius, scale, rotate, opacity,
  the four parts of each colour, and the value of a ring. `glass::drive` moves those. Expressions make everything else from
  them (`ColorRgb` for colours, `Max(0, ...)` for sizes, or a spring that goes too far gives a negative size).
- The panel node also gets shadow, backdrop blur of what is behind the window, and a clip. See `vendor/smooth-compose` for how.
- Paint text white as a mask with a coloured brush over it, so its colour glides. Paint directly when it has emoji.
- Ring: an ellipse with `TrimEnd`, turned by 90 degrees. Figures: a path geometry through interop.
- Changed text size: start from the scale old/new, so it grows into place.
- Paint larger than needed only for icons, pictures and parts with `near` (`Node.sharp`).
- `stagger` counts only children that change in the same update, and passes the delay down. Colours, opacity and radius use a
  damping of at least 1. Without `when.new` and `when.gone` things fade; without `when.new` not on the first show.
- **Two windows for each panel and screen**, one shows and one catches the mouse. Edge panels: a strip large enough for all their
  states, worked out beforehand, growing when needed. All others: the whole usable screen. Never move the
  showing window while something is visible, or everything jumps.
- Layers: top is topmost, desktop is `HWND_BOTTOM` and must be lowered again after it has had the focus.
- A closed panel that is not seen is not updated. When it opens: put it at its closed scene at once, then go. Hide the window
  when closing has settled. Panels hide on a screen with a full-screen program, as the bar does now.
- Dragging works in screen coordinates and leaves the input window where it is. While something flies, a short timer
  moves the input window along so it can be caught. The panel changes screens with the mouse.
- `click_outside`: raw mouse input (`RIDEV_INPUTSINK`) only while such a panel is open, plus the events for a change of
  foreground window. No hook. It must not fire when the click is on a part whose own click names that panel, or `toggle` opens
  it again.
- `on.timer` runs only while its panel is seen. `on.change` compares after each reading.
- **Our menu**: Shift and right click always, right click where the skin has no answer to it, and a notification area icon.
- `start`: one question by Reshell for all of `[permissions] programs`. The answer is kept in the settings folder for this skin
  and this list; a menu entry asks again. `ShellExecuteW` without arguments.
- `takeover.rs` takes edge, thickness, margin and screens from panels with `reserve`, still at most a quarter of the screen, and
  only while the person has switched hiding on.
- Text fields: on a click `SetForegroundWindow` for the input window, then ordinary `WM_CHAR` and `WM_KEYDOWN`. No hooks. Enter does
  `on.enter`, Esc and `WM_KILLFOCUS` leave.
- Screen readers: names and roles come from `Node.says`. Slider with a range, field with a value. Children of a part
  with a label are not announced again.
- The watcher reads `skin.toml`, the `.luau` files (256 KiB each) and the modification times of pictures.

## Decisions for scripts (`crates/script`)

- `mlua` 0.12 with `luau`. Load only table, string, math, bit and utf8, remove `loadstring` and `require`, `set_interrupt` with a deadline,
  `sandbox(true)`, `set_memory_limit`. This was tried and holds; do not reopen it. `DECISIONS.md` has the harmful cases to test.
- `Machine::start(file, source, given)`, `call(function, event, given)`, `wake(timer, given)`. In goes data and `my`, out comes the new `my`
  and a list of orders: set, clear, flip, open, close, toggle, after. The script never holds anything of the program.
- 50 ms for each call, 16 MB for each panel. The interrupt goes on raising after the deadline, also inside `pcall`.
- At most 100 waiting timers; limited lengths of text and lists; only finite numbers; limited `print`.
- Any fault stops that script until the next save. Its panel keeps the last good content and shows a small warning.
- A syntax error refuses the save like a mistake in the skin.

## Known limits to tell Jeremy

- The place of a dragged widget is forgotten when Reshell restarts.
- Win+D may cover or hide panels on the desktop layer.
- Still his to test: display scaling, unplugging screens, real games and full-screen video, sleep and wake, sign-out.

Other sessions build Craft on this PC almost without a break. Wait for them with a loop that looks every second.
