# A file window in place of Explorer: a design

Jeremy asked on 28/12/2026 for a way to reskin File Explorer completely. On the same day he chose the first of the routes below: **our own window**, made
of a skin file, with a switch that opens it where Explorer would have opened. It goes on from [Files and menus](FILES.md).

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

1. Windows tells us that Explorer has made a window (`SetWinEventHook`, outside of Explorer, as for all other news about windows).
2. Reshell makes that window see-through before it shows, asks which folder is in it (`IShellWindows`, documented), closes it, and opens our window at that folder.
3. Anything that is no folder on a disk stays with Explorer: Control Panel, a phone, the Recycle Bin, search results, other computers.

Measured in five tries each: the window is there 0.27 s after the click, it would show after 0.5 s, and its folder is known after 0.8 s. So nothing flashes, and ours comes a little later than Explorer's would.

**Nothing has to be given back.** When Reshell ends in any way, the next folder opens in Explorer. What could be left is one see-through window, if Reshell is ended by force in that half second.
So a window is never see-through for longer than 2 s, and the next start of Reshell makes such a window visible again. Until then its button on the taskbar can close it.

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
| `explorer = true` in a panel | This is the one that opens in place of Explorer, if the person has switched that on |

**The permission is a larger one than before.** `folders = ["Computer"]` lets a skin see the names of all files and folders and where they are. It never sees what is in a file, also when it shows a preview. Reshell says exactly that when it asks.
Changing files everywhere is a second question, as ever. All rules of [changing files](SKIN-SETTINGS.md#changing-files) stay: only by a click or a key, nothing is deleted for good, "Undo" takes it back.

## Stages

1. **The window**: `window`, `"Computer"`, going to folders and back, choosing with a click, sorting, and the skin `explorer` with places, disks, an address bar, tiles and details.
2. **In place of Explorer**: the switch in the control panel.
3. Later: tabs and more than one window, pictures of what is in files in the list, a tree, looking for files in all folders inside, folders on other computers.
