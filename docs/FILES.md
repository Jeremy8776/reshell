# Files and menus: a design

Step 7 of the [brief](../BRIEF.md): our own file manager, and the menus in it and on the desktop. Written on 28/12/2026. Not agreed with Jeremy yet.
Only the first two stages are built, which change nothing. What skins can do with folders today is in [data sources](SOURCES.md#folder).

## The idea in five lines

- A file manager is a skin like any other: a list of a folder, a row of buttons, a menu. The core offers folders and orders, the skin decides how they look.
- Looking at a folder and changing something in it are two permissions with two questions.
- Reshell never deletes for good. Files go to the Recycle Bin, and there is a way back from every change.
- Windows does the work (`IFileOperation`). So its own questions, its progress, its rights and OneDrive stay as people know them.
- A skin and its scripts still never see a path, and cannot name a file that nobody has clicked.

## What is there already

| There | Missing |
|---|---|
| A folder as a list, sorted and filtered, with icons, up to 2,000 entries, and several chosen at a time | |
| Going into a folder and back out, never above the allowed one | Pasting a file |
| Opening a file as Explorer does, showing it there and copying it, also from a menu | Renaming, moving, deleting |
| The `files` and `stack` skins | A skin with two folders side by side, and dragging between them |

## Stages

Each can be used by itself. The first two change nothing on the disk.

1. **Show in Explorer.** An order `"reveal item"`: Explorer opens the folder with that file marked. It needs no other permission than `"open item"` does.
   **Built** on 28/12/2026: a right click in the `stack` skin, and an entry in the menu of the `files` skin. Tried with the real mouse on a folder made for the test: a file with a comma and an umlaut in its name, a folder, and
   a file one folder deeper. Explorer is in front with it marked within 0.2 s.
2. **A menu for an entry.** A panel that opens at the mouse and knows which entry it is for, so `item` works in it as in the list. With it come `"copy item"`,
   which puts the file on the clipboard as Explorer does, and choosing several entries with Ctrl and Shift. The `files` skin gets such a menu.
   **The menu is built** on 28/12/2026, with "Open", "Copy" and "Show in Explorer": see [a menu for a file](SKIN-SETTINGS.md#a-menu-for-a-file). Tried with the real mouse and keys. A copied file can be pasted elsewhere, also
   after Reshell has quit. Several files
   can be chosen with Ctrl and Shift, then copied or shown together.
3. **Changes, with undo.** Rename, move to the Recycle Bin, new folder, paste. A permission of its own, `change = ["Desktop"]`, asked for each folder. Orders work only
   in a click or a key of the person, never in a script or on a timer. The last change can be taken back.
4. **Dragging.** Files between two panels of ours and between us and other programs, in both directions.
5. **The desktop.** A skin with the files of the desktop, where Windows' own icons are hidden. Hiding them is a setting of Reshell and is given back like the taskbar.

## What makes it hard

- **The menu that Explorer shows holds entries of other programs.** To show them, their DLLs have to be loaded, and a bad one takes Reshell down with it. So they belong into
  a process of their own, or stay out.
- **Moving between disks takes time** and can fail halfway. Windows' own window for that shows the progress, and it should stay in the first version.
- **Files that are only online** are downloaded when they are copied or moved to another disk. That has to be said before it begins.
- **Names change under our hands.** An order means the file that was clicked. If its name now belongs to another one, nothing happens.

## Tests that must be there before stage 3

Only in folders made for the test: a name that is taken, a file in use, a file without the right to change it, a path that is too long, a stick that is pulled out, a file that is only online, and
an order from a script, which has to be refused.

## Questions for Jeremy

| Question | Advice |
|---|---|
| May a skin change files at all, with a permission of its own for each folder? | Yes. Without it there is no file manager. |
| Never delete for good, only into the Recycle Bin? | Yes. Explorer is still there for the rest. |
| The entries of other programs, such as 7-Zip, in our menu? | Later, as "More..." in a process of its own. The first menus have only our own entries. |
| Should our file manager open in place of Explorer, such as with Windows and E? | No, not in this step. It would change settings of Windows, and Explorer has to stay as the way out. |
| Hide Windows' own icons on the desktop when a skin shows them? | Yes, as a setting that is off by default. |
