# Windows: overview, tiling and Alt+Tab

Step 6 of the [brief](../BRIEF.md). **Agreed with Jeremy on 27/12/2026: zones by hand and automatic layouts, both off until switched on.**
Built in this order. Each stage is of use without the next one.

| Stage | What | State |
|---|---|---|
| 1 | **Overview.** Skins show live pictures of the open windows, those used last first. A click brings one to the front | Built |
| 2 | **Tiling and gaps.** Zones to drop windows into, and layouts that arrange them by themselves | Built |
| 3 | **Alt+Tab** of our own, as a switch in Reshell's settings | Built |
| 4 | **Windows that glide** to their place | Built |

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

In the night to 28/12/2026 a script tried two more things on test windows:

- **A list that scrolls**, with 26 windows of the test and the others that were open. The wheel, back to the top, the keyboard to the last row and Enter all work. The pictures are cut
  off at the edge of the panel, and nothing sticks out. At rest it costs nothing, also when it is scrolled.
- **A panel that moves.** As the skin opens, each picture is at most 1 pixel off its tile. On a skin made to be hard, whose panel comes from 380 pixels away
  on a slow, bouncing spring, it was up to 8 pixels off, mostly under 5, for about a third of a second. A **known limit**: a skin with live pictures
  should open with a small movement, as `overview` does.

Not tried: screens with different scales.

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

Off by default. The switch is in the settings of the control panel, and `alt_tab` in `settings.toml`. A skin only says which of its panels is for it
(`alt_tab = true`, as `overview` does). No skin can switch it on.

**How it is used:** hold Alt and press Tab. A tap goes to the window from before, and no panel flashes up. Held for longer than 0.12 s, or with a second Tab,
the panel comes. Tab goes on, Shift and Tab goes back, Esc stops, and letting Alt go brings the window to the front. A click on a window works as well.

**Why a hook.** Windows has registered Alt+Tab and Alt+Shift+Tab for itself: `RegisterHotKey` answers that they are taken. So this is a keyboard hook **that
holds Tab back**. It is a hook of its own beside the one for the Windows key, which never holds back anything. The rules are in
`crates/winkey/src/switch.rs`:

- **A key is held back only when Reshell has said, during this very press, that it will act on it.** The hook waits 0.1 s at most. No answer, no skin
  with such a panel, a full-screen program on its screen: Tab goes on, and Windows' own Alt+Tab opens.
- Only the press of Tab, and that of Esc after it, can be held back, and only while Alt is down. No release is, and Alt itself always goes on. So no key can stay down.
- With Ctrl or the Windows key held as well, nothing is asked or held back.
- In place of Tab a neutral key goes out (0xE8), registered as a shortcut together with Alt. So Windows lets us come to the front, and the program in front
  does not take the Alt for a way into its menu.
- **When Reshell ends in any way**, Windows removes the hook with it. **When it hangs**, Windows' own opens 0.1 s later, or about 0.6 s later when the thread of
  the hook hangs as well. So there is never anything to give back.
- Which window comes next is decided by Reshell from the windows themselves (`crates/reshell/src/alt_tab.rs`). The panel only shows it, so a skin cannot
  turn Alt+Tab into something else.

`crates/winkey/tests/tab.rs` tries all ways to end and to hang, with real processes and stand-in keys that no keyboard has. It sends keys, so it runs only
when asked: `$env:RESHELL_KEY_TEST=1; cargo test -p reshell-winkey --test tab`.

**Tried** on 27/12/2026 with real keys, on windows made for the test, in a copy of Reshell with its own folder:

- A tap goes to the window from before within 0.02 s. No panel, and no menu opens in the program in front. Held, the panel is there after 0.15 s.
- Tab, Shift and Tab, two quick taps, Tab held down, Esc and a click with Alt still down all do what is written above. A minimised window comes back.
- Over a full-screen window, and with Ctrl, Windows' own opens.
- With Reshell frozen, ended by force, closed, or with the setting off, Windows' own opens. A frozen Reshell makes it 0.6 s late.
- At rest the hook costs nothing that could be measured.

**Known limits**

- While a program that runs as administrator is in front, Windows shows us no keys. So its own Alt+Tab opens.
- The arrows do not move in the panel while Alt is held.
- When Alt comes up where nobody hears it, such as on the lock screen, the panel stays open until the next key or click.
- Windows can drop a hook that was too slow, and does not say so. It is set again each time the computer wakes.

## 4. Windows that glide

Off by default. A skin that arranges windows says how they glide, with `move` in its `[windows.name]`, as for its own parts:

```toml
[windows.main]
layout = "main"
move = { speed = 18, damping = 1 }
```

When Windows is set to show no animations, windows are there at once, whatever the skin says. The rules are in `crates/reshell/src/tiling/glide.rs`:

- A thread moves the windows, one step for each frame of the screen, without waiting for the other program. It is there only while something moves,
  so at rest it costs nothing.
- A window gets its new size with the first step and then only moves, because many programs are slow to paint themselves in another size.
- Whoever takes hold of a window on its way has it. It stays in the hand, and where it is let go.
- One that is minimised or maximised on its way stays so. It gets its place when it is back.
- When Reshell quits, or the skin is switched off, windows on their way go straight back to where they were.
- One that is maximised, that hangs, or that goes to another screen does not glide. It is there at once.
- No movement takes longer than 1.5 seconds.

**Trial** on 28/12/2026, before it was built: a plain window and one of Edge, moved and resized along a spring for 2.5 seconds. About 425 frames each, 1 late frame in all four, never
behind its place, and each call took 1.4 ms at most.

**Tried** on the same day with real keys and the mouse, on windows made for the test: a window arrives after about half a second in 57 steps, with one size on the way. All of the tries of
section 2 pass with gliding on, and so do taking hold of a window on its way, minimising it, and quitting.

**Known limits**

- When Reshell is ended by force, a window on its way stays where it is at that moment.
- Not tried: many windows at once, programs that are slow to paint, and Jeremy's own programs.
