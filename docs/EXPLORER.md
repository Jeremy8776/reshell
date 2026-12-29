# A file window in place of Explorer: a design

Jeremy asked on 28/12/2026 for a way to reskin File Explorer completely. On the same day he chose the first of the routes below: **our own window**, made
of a skin file, with a switch that opens it where Explorer would have opened. It goes on from [Files and menus](FILES.md).
Stages 1 and 2 are built since 29/12/2026: the skin `explorer`, and the switch "Folders" in the settings of the control panel.

## The routes, and what was tried

On Windows 11 build 26300, with a made-up folder:

| Route | How much can be reskinned | What a Windows update can break | Way back |
|---|---|---|---|
| **Our own window** (chosen) | All of it: layout, colours, shapes, movement | The switch may stop working. Then Explorer opens as ever | Explorer itself is never changed |
| The real one, from outside | The title strip, the border, the corners, see-through. The files, the toolbar and the tree stay as they are | Little, it is documented | A new window has none of it |
| The real one, with code inside | More, within Explorer's own layout | A lot | Explorer can crash, and the taskbar with it |

- The attributes of `DwmSetWindowAttribute` work on a window of Explorer from another program. Microsoft does not say that they do or do not.
- Code inside Explorer is what [ExplorerPatcher](https://github.com/valinet/ExplorerPatcher/wiki/Frequently-asked-questions) does. It says itself that scanners have taken it for
  malware. We never put code into other programs, see the [brief](../BRIEF.md).
- **The registry is not used** to open our window for folders or for Windows and E. Such an entry stays when Reshell is gone, and then folders do not open at all.

## How our window opens in place of Explorer

Off by default, a setting of Reshell and not of a skin. Only while it is on:

1. Windows tells us that Explorer shows a window (`SetWinEventHook`, outside of Explorer, as for all other news about windows).
2. Reshell makes that window see-through and asks which folder is in it (`IShellWindows`, documented). Then it opens our window at that folder and closes the other one.
3. Anything that is no folder on a disk stays with Explorer: Control Panel, a phone, the Recycle Bin, search results, other computers. So does a folder in which a program has chosen a file, as "Show in Explorer" does.
   Home and This PC open as "Computer".

It is in `crates/reshell/src/explorer/`: `watch.rs` hears of the windows on a thread of its own, `ask.rs` asks Explorer on another, `held.rs` knows which windows are in our hands and for how long, `window.rs` touches them.

**What was found out about Explorer** (build 26300):

- It keeps one hidden window ready and uses it for Home. So a window that is only made, and not shown, is left alone.
- `explorer /select` has the file chosen as soon as the folder is known. Other programs choose it up to 0.33 s later (24 tries). So Reshell waits 0.35 s for that before it takes a folder, but not for Home.

**Measured**, from the start of `explorer.exe` with a folder: the window is see-through after 0.3 s, and ours is there after 1.0 to 1.3 s. For Home it is 0.1 and 0.25 s. Explorer's window alone would show after about 0.35 s with nothing in it yet.
Nothing of a folder window is seen. For Home, which is there at once, one look in several hundred still saw it.

**Nothing has to be given back.** When Reshell ends in any way, the next folder opens in Explorer. What could be left is one see-through window, if Reshell is ended by force in that second. So:

- A window is given back after 1.8 s at the latest, also while the rest of Reshell hangs.
- **A guard**, the same small program that gives the taskbar back, makes such a window visible when Reshell ends in any way. No window is touched before it is waiting. When it is gone, a new one is started. When that ends soon as well, folders open in Explorer and Reshell says so.
- The next start of Reshell and `restore-taskbar.cmd` look for such windows too. They can be told by looking at them, so nothing has to be written down.

The keyboard goes to our window only if Explorer's would have had it.

## What a skin needs for it

| New | What it does |
|---|---|
| `window = true` in a panel | An ordinary window: a button on the taskbar, Alt+Tab, minimise, and a size that the person changes at its edges |
| `folder = "Computer"` | All disks of this computer, and all that is in them |
| `"go files Downloads"`, `"go files item"`, `"go files my.path"` | To another folder |
| `"back files"`, `"forward files"` | The way the person went |
| `of = "data.files.way"` | The folders around the one that is shown, for an address bar |
| `choose = "click"` in a list | A click chooses and a double click opens, as in Explorer |
| `sort = "my.sort"` | The order is a value of the skin, so a click on a column can change it |
| `type = "preview"` and `on.space` | Space shows what is in the chosen file. Built on 29/12/2026, see [the settings](SKIN-SETTINGS.md#what-is-in-a-file-preview) |
| `explorer = "files"` in a panel | This is the one that opens in place of Explorer, if the person has switched that on, and `files` is the source that shows the folder |

**The permission is a larger one than before.** `folders = ["Computer"]` lets a skin see the names of all files and folders and where they are. It never sees what is in a file, also when it shows a preview. Reshell says exactly that when it asks.
Changing files everywhere is a second question, as ever. All rules of [changing files](SKIN-SETTINGS.md#changing-files) stay: only by a click or a key, nothing is deleted for good, "Undo" takes it back.

## Stages

1. **The window** (built): `window`, `"Computer"`, going to folders and back, choosing with a click, sorting, and the skin `explorer` with places, disks, an address bar, tiles and details.
2. **In place of Explorer** (built): the switch in the control panel.
3. Later: tabs and more than one window, pictures of what is in files in the list, a tree, looking for files in all folders inside, folders on other computers, a maximised or snapped window, and marking a file that a program shows, so that "Show in Explorer" can open here as well.

## Tried

By scripts on 29/12/2026, with a separate copy of Reshell and folders made for it. The window itself was used with messages, not with the real mouse:

- The question for the permission, a typed path, two clicks into a folder, back, forward and up, sorting by a column, finding, pulling the edges and the corner, moving, minimising and coming back, closing, and the same place and size after a new start.
- In place of Explorer: a folder, another one into the same window, back from the taskbar, two folders at once, Home. A chosen file (13 times) and the Recycle Bin stayed with Explorer.
- Ended by force while a window was see-through: visible again after 0.01 to 0.25 s, by the guard. Quitting then: 0.01 to 0.04 s. With the main thread stopped: after 1.7 s, and the folder did not open twice.
- The guard ended by force: Reshell says so, and folders open in Explorer. Switched off in the control panel, or the permission refused: the same.

Not tried: the keys Windows and E themselves, a double click on a folder on the desktop with the real mouse, a phone, a disk that sleeps, a restart of Explorer, a screen with another scale, and a program that fills the screen.
Not seen by Reshell: a folder that opens as a tab in a window of Explorer that is there already.
