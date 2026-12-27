# Windows: overview, tiling and Alt+Tab

Step 6 of the [brief](../BRIEF.md). **Agreed with Jeremy on 27/12/2026: zones by hand and automatic layouts, both off until switched on.**
Built in this order. Each stage is of use without the next one.

| Stage | What | State |
|---|---|---|
| 1 | **Overview.** Skins show live pictures of the open windows, those used last first. A click brings one to the front | Built |
| 2 | **Tiling and gaps.** Zones to drop windows into, and layouts that arrange them by themselves | Built |
| 3 | **Alt+Tab** of our own, as a switch in Reshell's settings | Design |
| 4 | **Windows that glide** to their place | To be tried last, no promise |

## 1. Overview

- `type = "window"` in a list of windows is the live picture of that window. `of = "apps.recent"` lists them with the one used last first.
- `"show item"` brings a window to the front and never minimises it, unlike `"switch item"`.
- **The pictures need no permission.** Windows' compositor lays them into our window (`DwmRegisterThumbnail`). Neither Reshell nor a skin or script
  ever has the picture itself, so nothing can be read, kept or sent. Pictures of a skin made with `--render` have stand-ins.
- Nothing is asked for while the panel is closed.

Tried on build 26300 with windows of the same kind as our panels:

- The picture **always lies above everything that we draw** in that window, wherever it was registered. So a title or a button has to stand beside it,
  and it has neither round corners nor a turn of its own.
- It follows changes of the window at once, and a minimised window keeps its last picture.
- The compositor moves our parts by itself but not these pictures. So while a panel moves, Reshell places them about 60 times a second. At rest it does nothing.

The `overview` skin was tried on 27/12/2026 with the real mouse and keys from a script, on two windows made for the test:

- It is there 0.1 s after the click, and a change of colour in a window shows in its picture.
- A click brings a minimised window back and to the front, and leaves one that is in front already where it is. The one used last is first in the list.
- Esc closes it and gives the keyboard back to the window before. Tab, Tab, Enter picks the second window.
- Reshell uses no measurable processor time while it lies open and nothing changes, the same as with icons in place of the pictures. One run of three
  showed about 28 million cycles a second. Somebody touched the PC in that run. The cause is not known.

Not tried: how closely the pictures keep to a panel that moves, a list long enough to scroll, and screens with different scales.

## 2. Tiling

- A skin file describes the arrangement for a screen: the zones, or a layout, and the gaps.
- Reshell asks before a skin may move windows, once for each skin, as for everything else that reaches beyond it.
- The first skin that was switched on arranges a screen, as with the shortcut and the Windows key.
- Switching it off puts the windows back where they were.
- Windows of programs that run as administrator stay where they are: Windows does not let us move them.

How it is written is in [the skin settings](SKIN-SETTINGS.md#the-windows-of-your-programs). The skins `zones` and `tiles` show both ways. The arithmetic is in
`crates/skin/src/tiles.rs`, everything with Windows in `crates/reshell/src/tiling/`.

**How it works**

- **Noticing a drag.** Windows tells every program when the person takes hold of a window and lets it go (`EVENT_SYSTEM_MOVESIZESTART` and `END`).
  Only in between Reshell looks about 60 times a second where the mouse is and whether Shift is held. There is no hook, and no other key is looked at.
- **What is lit up when the window is let go is what counts.** So nothing happens that could not be seen before.
- **Moving.** `SetWindowPos`, without waiting for the program, without bringing the window to the front. A window is a few pixels larger than what can be
  seen of it, so Reshell measures both, and the gaps are as wide as the skin says.
- **No fighting.** A window is told its place when that place changes, and again up to two times if it came to rest somewhere else 0.2 s later. After that it
  is left where it is, for some programs do not take every size.
- **Going back.** Reshell remembers where each window was before it first moved it. That is in memory only. A window that the person carries away and
  puts back later still goes to that first place, unless the person has given it another size in between.

**Tried** on build 26300 on 27/12/2026, before it was built, on a window made for the test: the news about a drag come for a move, for pulling an edge, for a
maximised window that is pulled down, and across screens. At the top edge Windows maximises the window by itself, and it can be given its place after that. A
minimised window can be given another place without coming up, and a window can be maximised without coming to the front.

Then the skins `zones` and `tiles`, on the night of 27/12/2026, with the real mouse and keys from a script, on windows made for the test on an upright side
screen, with `hold = "ctrl"` because FancyZones runs on that PC:

- Without the permission nothing is placed. With it a window that is dropped with the key held is in its zone at once, and one dropped without it stays where it is.
- Pulling the edge of a window in a zone is not a drop. A window that keeps its size stands in the middle of its zone. A changed gap in the file counts within 0.1 s.
- In the layout the others close up or make room within 0.1 s when a window comes, goes, is minimised, maximised or dropped on another one. One that is left
  out keeps its size.
- Quitting, and switching the skin off in the control panel, puts every window back where it was, a minimised one as well. (One that had been left out and
  put in again went to where it was left out, with the size from the layout, which is mended.)
- At rest it costs nothing that can be measured. All other windows of the PC were as before after each try.

**Known limits**

- A program that moves its window with code of its own does not tell Windows about it, so its drags are not noticed.
- **FancyZones of PowerToys also acts when a window is dragged with Shift held.** With both on, two programs place the same window. Reshell had the last
  word for a drop into its zone, but a window that was left out of a layout with Shift took a size from FancyZones. Choose `hold = "ctrl"` in the skin, or
  switch FancyZones off.
- Windows' own snapping (the Windows key and the arrows) takes a window out of its place. A layout puts it back only with the next change.
- Pulling an edge in a layout does not last, and does not make the neighbour larger or smaller.
- After a crash the windows stay where they are.
- When the only screen of a window is unplugged, it is not put back there.

## 3. Alt+Tab

- Windows has registered Alt+Tab and Alt+Shift+Tab for itself: `RegisterHotKey` answers that they are taken. So this needs a keyboard hook **that holds
  the Tab key back**. The hook for the Windows key never holds a key back, so this one needs its own rules and tests.
- It is a setting of Reshell, never of a skin, and off by default. When Reshell quits, hangs or crashes, Windows' own Alt+Tab is back.
