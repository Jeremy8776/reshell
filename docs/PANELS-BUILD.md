# Building the panel engine: plan and findings

Working note for step 3. Delete it when step 3 is done. The format is in `PANELS.md`, the acceptance list in `BRIEF.md`.

State on 26/12/2026: design, examples and choice of script language only. No engine code. Jeremy has been asked about
the examples and has not answered yet. After that answer, build without stopping for each part.

## How it should work

- **Layout works out goals, springs do the way.** For each change: which states hold, which settings follow, where
  everything belongs. Then every number that differs is sent off with `drive`. No frame loop of our own.
- **Everything but drawing is in `crates/skin`** and has tests without a window: reading, conditions, states, layout,
  nearness to the mouse, throwing, editing text. Scripts get a crate of their own, `crates/script`, with `mlua`.
- **One tree of visuals like the tree of parts.** Each part: container, box (compositor shapes, so size, radius and
  colour can move), painted layer for text and pictures, children. Direct children of a panel are placed on the
  screen, not in the panel, so they stay put while a panel grows around them. Deeper ones are placed in their holder.
- **A closed panel keeps the layout of its open content.** Only its glass shrinks. That makes the bubble.
- **`Glass` from Smooth** gives backdrop, shadow and clip. Its own tint and rim stay clear, and our box draws them,
  because `Glass` changes colours at once. `x`, `y`, dragging, `scale` and `rotate` go on its root visual.
- **Two windows for each panel and screen**, as now: one shows, one catches the mouse. Edge panels keep a strip
  that is large enough for all their states, worked out beforehand. A panel that can be dragged gets the whole usable
  screen. Moving the showing window means everything jumps, so avoid it while something is visible.
- **Throwing**: a tested function gives the place at any time, with friction and bounces. The compositor gets it as key
  frames. While it flies, a short timer moves the input window along, so it can be caught.
- **Nearness** (`near`): worked out from the places at rest, or growing parts would chase the mouse. Paint at the
  largest size and scale down, so icons stay sharp.
- **Lists that do not fit**: texts with `shrink` get narrower, then go, then the last entries become `more`. Same rules
  and tests as `layout_apps.rs`. The entry in use always stays.
- **One script machine for each panel**, so a bad script takes down only its own panel. `my` values live in the program.

## Things that must not be forgotten

- Our own menu must be within reach when a skin shows nothing or uses the right button: Shift and right click, and a
  notification area icon made by the program.
- `takeover.rs` reads edge, thickness and margin of the bar. It needs them from the panel with `reserve`, still never
  more than a quarter of the screen, and only while the person has switched hiding on.
- Text fields need the focus. The input window has `WS_EX_NOACTIVATE`, so take the focus on a click in a field, and
  read ordinary key messages. No hooks.
- Screen readers: button, text, slider with a range, edit field with a value. `uia.rs` knows only the first two.
- Skins in `format = 1` get an error that says what to do. Only the starter skin exists.
- `the_guide_explains_every_setting` checks `SKIN-SETTINGS.md` against the reader. Keep that test.

## Stages, each running and committed

1. New reader, model, conditions, states and layout, with tests. The bar still runs on the old code.
2. Panel windows and the tree of visuals. The starter skin on the new format. Remove the old layout and bar code.
3. Clicks and other triggers, actions, several panels, opening and closing, "beside". The bubble works.
4. `near`, dragging, throwing, `new` and `gone`, stagger. The dock works.
5. Scripts and permissions, slider, text field, screen readers for both.
6. The four examples in `skins`, `SKIN-SETTINGS.md`, idle measurement, all tests with the recovery cases.

Other sessions build Craft on this PC almost without a break. Wait for them with a loop that looks every second.
