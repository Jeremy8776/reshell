# A file window in place of Explorer: a design

Jeremy asked on 28/12/2026 for a way to reskin File Explorer completely. On the same day he chose the first of the routes below: **our own window**, made
of a skin file, with a switch that opens it where Explorer would have opened. It goes on from [Files and menus](FILES.md).
All nine stages are built since 29/12/2026: the skin `explorer`, and the button "Make this my file explorer" in it, which is off until the person clicks it.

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
3. Anything that is no folder on a disk stays with Explorer: Control Panel, a phone, search results, the list of computers. The Recycle Bin and the folders of
   another computer open in ours if the person has allowed the skin to go there. Until then Explorer keeps them, and nobody is asked because a window has opened.
   A file that a program has chosen in the folder, as "Show in Explorer" does, is chosen in ours as well.
   Home and This PC open as "Computer".

It is in `crates/reshell/src/explorer/`: `watch.rs` hears of the windows on a thread of its own, `ask.rs` asks Explorer on another, `held.rs` knows which windows are in our hands and for how long, `window.rs` touches them.

**The button.** "Make this my file explorer" stands at the bottom of the window, and the settings of the control panel have the same switch. A skin can only bring up the question: Reshell asks
in a window of its own, says what still opens in Windows Explorer, and "No" is what Enter does. After a yes the button says "Back to Windows Explorer", and that is one click without a question.
Only one skin can have it. With another one the button says which skin has it. It is in `choice.rs`.

**Among the programs.** Our window has a name for Windows (`Reshell.Files`) and an icon of its own, a folder in the colours of Reshell. It shows on the taskbar, in Alt+Tab, in the start menu and on the bar.

- While folders open in it, "File Explorer" in the start menu and on the bar has our icon and opens our window at once, without a window of Explorer in between. A pinned File Explorer counts our window as its own.
- Otherwise File Explorer stays what it is, and our window has an entry of its own, "Explorer (Reshell)", with the name of the skin.
- The start menu of Windows itself does not know our window, because that would need an entry in Windows. File Explorer there opens ours by the way described above.

It is in `entry.rs`. The name is only on the window, and goes with it.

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
| `"tab files ..."`, `of = "data.files.tabs"`, `"another window ..."` | Tabs, and one more window of the same skin |
| `type = "preview"` and `on.space` | Space shows what is in the chosen file. Built on 29/12/2026, see [the settings](SKIN-SETTINGS.md#what-is-in-a-file-preview) |
| `find`, `deep`, `filter`, `group` in a source, `heads` in a list, `of = "data.files.chosen"` | Finding in all folders inside, filters, groups, and what is known about the chosen files |
| `explorer = "files"` in a panel | This is the one that opens in place of Explorer, if the person has switched that on, and `files` is the source that shows the folder |

**The permission is a larger one than before.** `folders = ["Computer"]` lets a skin see the names of all files and folders and where they are. It never sees what is in a file, also when it shows a preview. Reshell says exactly that when it asks.
Changing files everywhere is a second question, as ever. All rules of [changing files](SKIN-SETTINGS.md#changing-files) stay: only by a click or a key, nothing is deleted for good, "Undo" takes it back.

## Beside Windows Explorer

Compared on 29/12/2026 with Explorer of Windows 11 build 26300, by reading its buttons and menus from a made-up folder, and by reading our code. "Built" is only written here when it was also tried.
Every row is settled since 29/12/2026: built and tried, or with Windows Explorer for the reason that stands there.

| What Windows Explorer has | Ours | Stage |
|---|---|---|
| Back, forward, up, address bar, typed path | Built | 1 |
| Tiles and a table with name, date, type, size, sorted by a click | Built | 1 |
| Space shows a file (PowerToys, not Explorer itself) | Built | 1 |
| Rename, cut, copy, paste, new folder, Recycle Bin, undo, dragging, several chosen | Built | 1 |
| A box drawn around files chooses them, with Ctrl and Shift, and scrolls at the ends | Built on 30/12/2026. Only the strip at the top moves the window | 3 |
| Progress, conflicts and administrator rights when copying | Windows' own window for it comes up. A name that is taken gets another one, nothing is written over | 1 |
| Folders that other programs open | Built, off by default: "Make this my file explorer" at the bottom of the window | 2 |
| Keyboard shortcuts (Ctrl+C, F2, Delete, Alt+Left, Ctrl+Shift+N ...), arrows, letters that go to a name | Built. The skin says which key does what | 3 |
| Maximise and restore | Built: a button, F11, or a double click at the top | 3 |
| Properties, Copy as path, Create shortcut | Built. The properties are Windows' own window, in a process of its own | 3 |
| Refresh (F5) | Not needed, a list follows its folder by itself | 3 |
| Thumbnails | Built, for files. A folder has its icon, without a look inside. A PDF shows its first page only if a program on the PC makes such pictures, as in Explorer | 4 |
| Icons in four sizes, List, Details, Tiles, Content | Built, seven of them. "Small icons" is the same as List here | 4 |
| Hidden files, file endings | Built, two switches in the menu "View". The files of Windows itself stay hidden | 4 |
| Long lists | Built, up to 20,000 entries in a folder. More are counted and not shown | 4 |
| Tabs, and more than one window | Built. Tabs can be pulled into another order, and keep their scroll and what was chosen. Each window has its own tabs, view and size. A folder that another program opens is a new tab in the window used last | 5 |
| Search in all folders inside | Built, by name, with "Go to its folder". Up to 5,000 files, and a minute at most. By what is in a file stays with Explorer: a skin never learns that | 6 |
| Filters on a column, grouping | Built: one menu for type, date and size, and groups by name, type, date or size | 6 |
| Details pane, preview pane | Built, Alt+Shift+P and Alt+P. The foot says how many are chosen and how large they are | 6 |
| Navigation tree | Built: folders unfold below each disk, with menu and the arrow keys. Dropping files there and on a tab has tests, and was not tried with the real mouse | 7 |
| Quick access: own pins, recent files | Built: "Pin to the side" in the menu of a folder, and what was opened lately below the disks. Pins stand in the order in which they were made | 7 |
| New text document and other new files | Built: the menu "New", by its button or a right click between the files | 7 |
| Menu entries of other programs (7-Zip, Git, Print, Share, earlier versions) | Built: "More..." opens Windows' own menu, in a process of its own. Delete, cut, copy and rename are left out of it, because ours can be undone | 8 |
| Format a disk, its earlier versions, pin to Start | "More..." on a disk is the same menu of Windows. A whole disk cannot be renamed or deleted in ours, which says so | 8 |
| ZIP files: extract, compress | Built: "Extract all" and "Compress to ZIP", with Undo. A ZIP file does not open as a folder: a click opens it in Explorer | 8 |
| "Show in Explorer" with the file marked | Built: our window opens the folder and chooses the file. "Show in Explorer" in our own menu still goes to Explorer | 8 |
| Snap at the screen edges | Built: halves, quarters and the whole screen by dragging, halves by Ctrl+Shift and an arrow, on every screen. The Windows key and the menu of layouts stay with Windows: it does that only for windows that it moves itself, and ours is painted and moved by Reshell | 8 |
| Folders on other computers | Built: `\\name` in the address bar, and disks with a letter. One question for each computer, because Windows signs in there. A computer that does not answer holds up nothing. There is no Recycle Bin there, so Delete leaves the file and says so | 9 |
| A computer that wants a name and a password | Stays with Explorer: a password has no business in a skin. Once it is open there, it opens here | 9 |
| Recycle Bin: look into it, put back | Built: "Recycle Bin" at the side, "Put back" in its menu, with Undo | 9 |
| Recycle Bin: empty it. Deleting for good (Shift+Delete) | Stays with Explorer, decided by Jeremy on 29/12/2026: nothing in Reshell deletes for good | |
| Phones and cameras | Stay with Explorer: what is on a phone has no path. Undo, telling files apart and holding a folder still all rest on one, so changes there could not be as safe. "Open in Windows Explorer" in the menu "View" leads there | 9 |
| Control Panel, the list of computers under Network, libraries | Stay with Explorer: they are no folders on a disk. The folders in a library can be pinned | |
| Linux | Stays with Explorer as far as we know: `\\wsl.localhost` in the address bar should open like any other computer, but there is no Linux on this PC to try it with | 9 |

## Stages

1. **The window** (built): `window`, `"Computer"`, going to folders and back, choosing with a click, sorting, and the skin `explorer` with places, disks, an address bar, tiles and details.
2. **In place of Explorer** (built): the switch in the control panel.
3. **By hand and by key** (built): shortcuts, maximise, properties, the path, a shortcut to a file.
4. **Looking** (built): thumbnails, views, hidden files, long lists.
5. **Tabs and windows** (built): tabs with the keys of Explorer, and up to 16 windows of a skin.
6. **Finding** (built): in all folders inside, filters, groups, panes.
7. **Places** (built): a tree, pins, recent files, new files.
8. **With others** (built): "More...", ZIP files, a marked file, snapping.
9. **Elsewhere** (built): other computers and the Recycle Bin. Phones stay with Explorer.

Each row says "Built" only when its stage has tests and was tried.

## Tried

By scripts on 29/12/2026, with a separate copy of Reshell and folders made for it. The window itself was used with messages, not with the real mouse:

- The question for the permission, a typed path, two clicks into a folder, back, forward and up, sorting by a column, finding, pulling the edges and the corner, moving, minimising and coming back, closing, and the same place and size after a new start.
- In place of Explorer: a folder, another one into the same window, back from the taskbar, two folders at once, Home. The Recycle Bin stayed with Explorer.
- Ended by force while a window was see-through: visible again after 0.01 to 0.25 s, by the guard. Quitting then: 0.01 to 0.04 s. With the main thread stopped: after 1.7 s, and the folder did not open twice.
- The guard ended by force: Reshell says so, and folders open in Explorer. Switched off in the control panel, or the permission refused: the same.

By hand and by key, in the same way, with keys that only the copy got:

- The arrows, Home, End, Page Down, letters, a name with a space in it, Shift and the arrows, Ctrl+A, the menu by key, Enter, Alt and the arrows, Backspace.
- F2, Delete, Ctrl+Z, Ctrl+Shift+N. A new folder asks for its name beside it and stays chosen, and after Delete the arrows go on beside the place. In a text field Delete takes no file.
- Alt+Enter: the properties of Windows come up, and their process ends with them. A shortcut to a file, and Undo. F11 and its button, and back to the same size. Tiles and details. Ctrl+W.
- Over a game that filled the screen: the menu of the window did not show at first, which is mended.

Looking, in the same way:

- All seven views, by the menu and by key, and the last one is there again after a restart. Pictures that lie, that stand, and one that is broken: it keeps its icon.
- A folder with 6,000 files: End was there after 0.15 s, letters go to a name, all of them chosen, finding one. Reshell took 25 MB before and up to 97 MB after.
- Hidden files on and off, names without endings. The processes that make the pictures end by themselves.

Tabs and windows, in the same way:

- A new tab, one behind, going from one to the next, closing by its cross, the middle button, the menu and Ctrl+W, and Ctrl+Shift+T. The last one closes the window.
- Another window at the same folder, there after about half a second, with its own view and its own way back. Closing either one leaves the other.

- Tabs pulled to the end and to the front, and by Alt, Shift and an arrow. The one that is shown stays, and Ctrl+1 is the first one in the new order. The scroll and the choice of a tab are there again.
- The tree at the side stays where it was scrolled to when another folder is shown.

Finding, in the same way:

- A name in three folders below each other, there 0.02 s after the last letter. "Go to its folder", groups, a filter with words of two columns, and everything again.
- The details of one file, of all, and the preview of a picture and a text. The window of the preview lies right above ours and below the windows of others, goes when ours is minimised, and comes back.

Places, in the same way, with made-up shortcuts in place of the real folder "Recent":

- Unfolding a disk and folding it. Pinning a folder, going to it, a new tab from its menu, taking it away. The pins are kept.
- A new text document, which asks for its name, another name, and undoing both. A new ZIP file, which has in it what Windows says. The menu by its button and by a right click between the files.

- One of those files opened with a click. The shortcut was made for it and led to a small program without a window.
- Mended on the way: since the window has a preview pane, the arrows did nothing in its list. Now they choose files again.
- In the tree Tab reaches a disk, the right arrow unfolds it and goes in, the left arrow goes out and folds it.

Several files, disks and the clipboard, in the same way, on 29/12/2026. These copies ran on a desktop of their own that nobody sees, so they could not take the front or a key from the person:

- Three chosen files by Enter, and by "Open all of these" in the menu. A double click opens one.
- Delete on a whole disk, with a letter made for it: Reshell says that it cannot, and nothing was gone.
- What a screen reader is told: which files can be chosen and which are. Choosing one, adding one and taking one away, as a reader does it.
- Ctrl+C, Ctrl+X, Ctrl+V, "Copy as path", and the same keys in the address bar, on a clipboard that is not the one of the person. A copy beside the file, two files into another folder, and Undo.
- A copy of a file of 9 GB: Windows' own window for it came up. Nothing asked for administrator rights, because only the person may answer that.
- The thumbnails of a film and a picture, and the film in the preview pane.
- "More..." on a disk: it has "Format...", "Restore previous versions" and "Properties". None of them was used.

Not tried, and why:

- Dropping files on a tab or in the tree has tests only, because Windows wants the real mouse for it.
- The Recycle Bin opened outside of Reshell while the skin may show it. Explorer takes the front for a moment then, and the PC was in use.
- A screen reader that speaks. Only what one is told was looked at.
- The keys Windows and E themselves, a double click on a folder on the desktop with the real mouse, a phone, a disk that sleeps, a restart of Explorer, a screen with another scale, and a program that fills the screen.

Not seen by Reshell: a folder that opens as a tab in a window of Explorer that is there already.

The button and the programs, in the same way, on 29/12/2026:

- The question, "No", closing it, "Yes", and back with one click. Only "Yes" changed anything.
- Off: a folder opened elsewhere came up in Explorer. On: in ours after 1.1 s, and no window of Explorer was left. Off again: in Explorer.
- "Open in Windows Explorer" for a folder and for the Recycle Bin, while the button was on. The next folder was ours again.
- "File Explorer" in the start menu of Reshell: our window after 0.17 s, at "Computer". Our icon stood in the start menu and on the bar, with the mark of an open window. With the button off, both entries were there, each with its own icon.

With others, in the same way:

- A folder into a ZIP file, a name for it, out again beside it, and Undo three times. Names in other languages by tests.
- "More..." for a file and a folder: the menu is there after 0.9 s, without the four that ours has, "Properties" out of it, and the process ends with its last window. Entries of other programs were seen in it and not used.
- The left and right half, two quarters and the whole screen, with the place shown before the hand lets go, and the old size after pulling it away. The halves by key.
- The same on a screen that stands upright at the left and on one at the right. Mended on the way: on another screen the window forgot what was chosen and how far it was scrolled, and the address bar took the keys.
- The half of the screen and the size from before it, after a restart.
- A ZIP file of 4.4 GB from two files of 4.4 GB each and small ones: made in 15 s, and neither 7-Zip nor Python found a fault. Another one stopped by its window: over after 0.3 s, and nothing was left of it.
- From outside: a folder, a second one as a new tab, a file chosen by `explorer /select`. "Show in Explorer" from our menu went to Explorer, and the next folder was ours again.

Elsewhere, in the same way, on 29/12/2026, with this PC as the other computer (`\\localhost`):

- The question comes before anything is asked there, and without an answer nothing is shown.
- The made-up folder by its way through the network, a folder in it, and a new file, which shows after 10 seconds at most.
- An address where nobody answers: Windows needs 21 seconds to give up. The window says that it looks for the folder, and three other folders opened meanwhile as fast as ever.
- A made-up file into the Recycle Bin, found there, opened (Reshell says to put it back first), put back by its menu.

- A disk with a letter that is such a folder: there among the disks, open after 0.7 s, a folder in it, a new file and a new folder. Undo left that folder there, because it cannot go into a Recycle Bin, and said so.
- Delete for a file there: Reshell says that it cannot go into a Recycle Bin, and the file stays.
- A folder of another computer that was opened outside of Reshell came up in ours after 1.2 s, and no window of Explorer was left.

Not tried of that: a real second computer, one that is switched off while its folder is shown, a computer that wants a password, and files that are only online.
