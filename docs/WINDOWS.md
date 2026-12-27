# Windows: overview, tiling and Alt+Tab

Step 6 of the [brief](../BRIEF.md). **Agreed with Jeremy on 27/12/2026: zones by hand and automatic layouts, both off until switched on.**
Built in this order. Each stage is of use without the next one.

| Stage | What | State |
|---|---|---|
| 1 | **Overview.** Skins show live pictures of the open windows, those used last first. A click brings one to the front | Built |
| 2 | **Tiling and gaps.** Zones to drop windows into, and layouts that arrange them by themselves | Design |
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

## 3. Alt+Tab

- Windows has registered Alt+Tab and Alt+Shift+Tab for itself: `RegisterHotKey` answers that they are taken. So this needs a keyboard hook **that holds
  the Tab key back**. The hook for the Windows key never holds a key back, so this one needs its own rules and tests.
- It is a setting of Reshell, never of a skin, and off by default. When Reshell quits, hangs or crashes, Windows' own Alt+Tab is back.
