# Files and menus: a design

Step 7 of the [brief](../BRIEF.md): our own file manager, and the menus in it and on the desktop. Written on 28/12/2026. Jeremy agreed to stage 3 on that day.
He agreed to stages 4 and 5 on the same day. All five stages are built. What skins can do with folders today is in [data sources](SOURCES.md#folder) and [changing files](SKIN-SETTINGS.md#changing-files).

## The idea in five lines

- A file manager is a skin like any other: a list of a folder, a row of buttons, a menu. The core offers folders and orders, the skin decides how they look.
- Looking at a folder and changing something in it are two permissions with two questions.
- Reshell never deletes for good. Files go to the Recycle Bin, and there is a way back from every change.
- Windows does the work (`IFileOperation`). So its own questions, its progress, its rights and OneDrive stay as people know them.
- A skin and its scripts still never see a path, and cannot name a file that nobody has clicked.

## What is there already

| There | Missing |
|---|---|
| A folder as a list, sorted and filtered, with icons, up to 20,000 entries, and several chosen at a time | |
| Going into a folder and back out, never above the allowed one | |
| Looking into a file with Space | |
| Opening a file as Explorer does, showing it there and copying it, also from a menu | Entries of other programs in that menu |
| Another name, cut and paste, a new folder, the Recycle Bin, and taking that back | |
| Dragging files between panels, and to and from other programs | Making shortcuts that way, and files that are on no disk yet |
| The `files`, `stack` and `desktop` skins | A skin with two folders side by side |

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
   **Built** on 28/12/2026, in the menu of the `files` skin and as buttons at its top: see [changing files](SKIN-SETTINGS.md#changing-files). Tried with the real mouse and keys on a folder made for the test:
   the question for the folder, a new folder, another name, a name that is taken, another ending, two files into the Recycle Bin at once, a file in use, cut and paste into a folder, a copy in the same
   folder, and files copied in Explorer whose name was taken here. Each change was taken back as well. The questions were in front. A No and a Yes in the control panel count at once.
4. **Dragging.** Files between two panels of ours and between us and other programs, in both directions.
   **Built** on 28/12/2026, in the `files` skin: see [dragging files](SKIN-SETTINGS.md#dragging-files). How it works is below.
   Tried with the real mouse and keys on folders made for the test, with two panels and an Explorer window: the questions at the first pull and the first drop, a move to the other panel, a name that is taken,
   a copy with Ctrl, onto a folder, into its own folder (nothing happens), Esc, two chosen files together, a move to Explorer and back, a copy from Explorer into a folder, and moving the panel by its title. All but the changes that
   Explorer made were taken back with "Undo". Two faults were found and mended: nothing could be dropped beside the last file, and Esc went to the program in front instead of stopping the carrying.
5. **The desktop.** A skin with the files of the desktop, where Windows' own icons are hidden. Hiding them is a setting of Reshell and is given back like the taskbar.
   **Built** on 28/12/2026: the skin `desktop`, and "Hide the icons on the desktop" in the settings of the control panel. How hiding works and what was tried is in
   [the recovery page](TASKBAR-RECOVERY.md#the-icons-on-the-desktop).
   The skin shows two folders in one column, your own desktop and what programs put there for all users. The second is only to look at and to open, because Windows wants an administrator to change it.
   It stands at the left, so Windows' own menu stays within reach on the rest of the wallpaper. The Recycle Bin and This PC are not files, so they are not shown.
   Tried with the real mouse on folders made for the test: one question for both folders, into a folder and back, a new folder, into the Recycle Bin, onto a folder, each taken back, and the menu of a shared file, which offers no change.

## How dragging works

- **The file or the panel?** A list says `drag = true`. Then pulling a file in it always carries the file, and pulling anything else moves the panel. It does not depend on a key or on how
  long the button was down, because nobody could see that.
- **With `handle` in the panel only that part moves it**, and a pull beside the files draws a box that chooses them. The skin `explorer` has that since 30/12/2026, because Jeremy expects it of a file window.
  In a row the empty space beside the name begins a box as well. Otherwise a long table would have no place for one.
- **Dropping here is a change like any other.** It needs the permission for that folder, goes through `crates/files`, and is taken back with "Undo".
- **A move by another program** is something that Reshell does not see. Explorer moves the file itself, so only Explorer can take it back. So other programs may only move files when the
  person lets the skin change files in that folder. Without that they can copy them. The answer is needed before the pull begins, so the first pull asks.
- **Some programs take a copy and tell us to delete the original.** We never do, or a mistake of theirs would cost the file.
- **We never say "moved" to a program whose files are dropped here.** It might delete them while we are still busy, or after the person said No. We move them ourselves.
- **A panel does not take the keyboard, so Esc would go to the program in front.** Reshell takes it for as long as files are carried, and gives it back.
- Windows does the carrying in a loop of its own on our main thread. A timer lets our own work go on meanwhile. See `crates/reshell/src/carry`.

## What makes it hard

- **The menu that Explorer shows holds entries of other programs.** To show them, their DLLs have to be loaded, and a bad one takes Reshell down with it. So they belong into
  a process of their own, or stay out.
- **Moving between disks takes time** and can fail halfway. Windows' own window for that shows the progress, and it should stay in the first version.
- **Files that are only online** are downloaded when they are copied or moved to another disk. That has to be said before it begins.
- **Names change under our hands.** An order means the file that was clicked. If its name now belongs to another one, nothing happens.

## Tests that stage 3 had to have

All are there, in `crates/files` and `crates/skin/tests/changes.rs`. A folder that is gone stands in for the stick, and a file of a sync service made for the test for one in OneDrive. Only in folders made for the test: a name that is taken, a file in use, a file without the right to change it, a path that is too long, a stick that is pulled out, a file that is only online, and
an order from a script, which has to be refused.

## Looking into a file

Space shows what is in the chosen file, in the `files` skin and in any other with a [preview](SKIN-SETTINGS.md#what-is-in-a-file-preview). **Built** on 29/12/2026. How it works and what it leaves alone is in
[the decisions](DECISIONS.md#looking-into-files).

**Tried** on 29/12/2026 on the screen, by a script with the real mouse and real keys, on a made-up folder:

- A text (shown by PowerToys), a PDF (by Acrobat) and a picture are to be seen. A text marked as from the internet and a kind that Windows does not know show their icon.
- The arrows go on to the next file, also held down. Space, Esc and a click beside the panel close it, no window of a handler stays behind, and Space opens it again at the file that was shown last.
- The wheel scrolls inside the text and the PDF. A click in there closes nothing, and the arrows and Esc still work after it.
- The entry "Preview" in the menu of the `files` skin.
- The `explorer` skin, with tiles, with the table, and with letters in "Find here": then the arrows only go to files that fit.

In the try the `files` panel lay above all windows, so that the mouse could reach it, and not on the desktop as in the skin.

**Not tried**: Word, Excel, films, other handlers than those two, files that are only online, and a second screen or another scale.

## Answered

On 28/12/2026 Jeremy said yes to building stage 3 as it stands here: a skin may change files, with a permission of its own for each folder, and nothing is deleted for good, only put into the Recycle Bin.

On the same day he said yes to stage 4, and to stage 5 with hiding Windows' own icons as a setting that is off by default.

On the evening of the same day he took the advice for the last two questions:

| Question | Answer |
|---|---|
| The entries of other programs, such as 7-Zip, in our menu? | Later, as "More..." in a process of its own. Until then the menus have only our own entries. |
| Should our file manager open in place of Explorer, such as with Windows and E? | No, not in this step. It would change settings of Windows, and Explorer has to stay as the way out. Later that evening Jeremy chose a way that changes none, see [In place of Explorer](EXPLORER.md). |

So step 7 is done as far as it is agreed.
