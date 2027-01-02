# What has been tested

Reshell has been used on one Windows 11 computer with three screens. This page says what still waits for somebody to try it, what was tried
and how, and which limits are known. If you try something from the first list, [tell us](https://github.com/Jeremy8776/reshell/issues) how it went.

- [Not tested yet](#not-tested-yet)
- [Tested](#tested)
- [Known limits](#known-limits)

## Not tested yet

These need Jeremy, each with hiding switched on and again with it off:

- Unplug a screen and plug it in again.
- **Whether a monitor goes black** while a game fills a screen with the taskbar hidden, or while a video does, as was reported for Smooth. This is not known.
  Scripts tried both, but a script cannot see what a monitor really shows. Only someone in front of the screens can say.
- A real game on each side screen. Minecraft was tried on the main screen, see below.
- Sleep and wake. The clock should be right at once.
- Sign out and in while hiding. The taskbar should be back.

And quick ones, with any setting:

- **Widgets together** (new on 01/01/2027) with your own mouse: how the snapping, the making way and the group behind the hand feel, and whether 0.6 seconds are right for the offer of a group. Also a click on the empty desktop, which has to let the
  chosen ones go, and Ctrl+A and Ctrl+G. By a script all else was tried, see below.
- **"Start with Windows"** (new on 28/12/2026): signing out and in, and switching it off in Windows. The button itself and the entry in Windows Settings were tried by a script, see below.
  What is left is in [recovery](TASKBAR-RECOVERY.md#not-tried-yet).
- **"Open skins with a double-click"** (new on 30/12/2026): the switch itself, a double-click in Explorer, and the icon of the file. By a script the package was given to Reshell as Windows would do it, running and not running.
- **The `player` skin** (new on 27/12/2026) with the players you use, such as Spotify: the title, the cover, the bar, and the three buttons.
  The first click on a button asks for your permission. On a film of yours only pause and play were tried, see below.
- **The `files` and `stack` skins** with your own desktop and downloads. Only a made-up folder was tried, see below.
- **The `island` skin** (new on 28/12/2026) with your own songs and notifications, and the mouse on it. By a script it was seen resting and with the volume, on a copy in which a timer stood in for a change.
- **Notifications that go by themselves, and "Clear all" on the `island`** (new on 02/01/2027) with your own notifications. The times, the setting and what the island shows have tests. Not tried for real, because it would dismiss all old ones of yours.
- **Questions on the `island`** (new on 29/12/2026) with your own programs and your real mouse: a notification with buttons, such as one of a chat program, and a request of Claude. By a script only made-up ones were tried, see [decisions](DECISIONS.md#questions).
  Not tried: whether Claude ends the hook when you answer there first, a request of an assistant that works for Claude, a click beside the buttons that opens Claude, and Claude in a terminal.
- **Bent glass** (new on 28/12/2026): the edge of the `calendar` bends the wallpaper. Seen on the first screen only, with a wallpaper spread over all screens. Not tried: dragging it, the other ways to lay a wallpaper, a slide show.
- **The `weather` skin** (new on 28/12/2026) with your own place, on your own wallpaper. By a script it was tried with the real Open-Meteo and two places picked for the test, see below.
  Not tried: after sleep and wake, a connection that comes back, behind a proxy, and a second skin that shares its answer.
- **The `calendar` skin and the sums of the `launcher`** (new on 28/12/2026) with the mouse and the keyboard. The scripts have tests, and the calendar was seen on the screen.
- **The skin `clips` with your real history** (new on 01/01/2027): a screenshot with the Windows key, Shift and S has to be there as a picture, and a click has to put it back. The try below used made-up copies only, so that nobody's clipboard was touched.
- **What you have copied, in the `launcher`** (new on 28/12/2026): type `;`. Reshell asks once, when the skin is switched on. Not tried on purpose: "Clear all", because it would empty your
  real history, and Windows' history switched off, because that is a setting of yours. Both have tests with a made-up history.
- **The `notices` skin** (new on 27/12/2026) with your own notifications: how they read, and "Clear all". By a script only notifications made for the test were opened and dismissed, see below.
- **The `overview` skin** (new on 27/12/2026) with your own windows, and on each of your screens.
  By a script it was tried on windows made for the test, also with a list that scrolls and while the panel moves, see [Windows](WINDOWS.md).
- **The `zones` and `tiles` skins** (new on 27/12/2026) with your own programs: which of them do not take their place, and whether a window goes where you
  expect it. Also screens with different scales, and a program that runs as administrator. By a script only windows made for the test were tried, see [Windows](WINDOWS.md).
- **The wallpaper of a theme** (new on 28/12/2026). By a script it was tried on your three screens, and yours came back both times, see [Themes](THEMES.md).
  How it looks is not seen yet: while Wallpaper Engine runs, its own picture lies over any wallpaper.
- **`{system.light}` and `{system.accent}`** (new on 28/12/2026): change the mode or the accent colour in Windows Settings while a skin that uses them is on. It should follow at once.
- **Windows that glide** (new on 28/12/2026) with your own programs. Take the `#` away before `move` in `skins/tiles/skin.toml` and save.
- **Alt+Tab** with your own programs, in a game, and after the lock screen. By a script it was tried on windows made for the test, see [Windows](WINDOWS.md).
- The `notices` skin with "Notification access" switched off in Windows Settings, Privacy & security, Notifications: the skin should say so and offer that page.
- The `files` and `stack` skins with files in OneDrive that are only online: the panel must not download them. A click on one does, as in Explorer.
- The same with a folder on a USB stick that is pulled out.
- **Looking into files with Space** (new on 29/12/2026) with your own files, above all Word, Excel and films. Only made-up files were tried: a text, a PDF, a picture, a text marked as from the internet and a kind that Windows does not know, see [the files](FILES.md#looking-into-a-file). A text takes two to three seconds on this computer, because PowerToys shows it and starts a program for it. Until then its icon is there.
- **The `desktop` skin and hiding Windows' icons** (new on 28/12/2026) with files on your desktop, which was empty when a script tried it. Also a click on "Show desktop icons" in Windows' own menu
  while Reshell hides them: Reshell should accept it, and say so when you open its settings. See [recovery](TASKBAR-RECOVERY.md#the-icons-on-the-desktop).
- **Themes** (new on 28/12/2026) over the skins you use: whether you can read everything in each of the ten, on your own wallpaper. By a script only skins made
  for the test were tried, see below. Of the skins that come with Reshell, only painted pictures in both themes were looked at.
- **Changing files in the `files` skin** (new on 28/12/2026) with your own desktop. Begin with a file that you do not need. Only a folder made for the test was tried, see [Files](FILES.md).
  Dragging was tried there too. Not tried: other programs than Explorer, such as a mail or a browser window, files dragged to another disk, and panels on screens with different scales.
  Also not tried: files in OneDrive that are only online, a large file that is moved to another disk, and quitting Reshell meanwhile.
- The `player` skin after sleep and wake.
- The launcher with a program that asks for administrator rights.
- The button of the `tuck` skin for the next language (this PC has one keyboard layout, so there was no next one).
- The Windows key after sleep and wake, and on another keyboard layout.
- The power buttons of the `start` skin: only the questions were tried, nothing was really locked or shut down.
- Quick settings: the pages of Windows Settings.

What came on 31/12/2026, with your own things. What a script tried of it is below:

- **The `charge` skin** with more than a Logitech mouse: a headset, a controller, a keyboard by Bluetooth, a device on its cable, and one that is really low.
- **What a layout also does** with another sound output, a brightness that is different, Store apps, and a program that asks whether to save.
- **The `mixer` skin** with real music, a click on other speakers and headphones, and calls while it changes. A script only chose the output that was in use already.
- **The `sound` skin** while music plays, after changing to other headphones, and when the output is muted. A script saw it only at rest. Also whether the computer still goes to sleep by itself after the music has ended.
- **Size and clicks:** a skin at 150% on a screen that has a scale of its own, a larger bar beside a joined one, and clicks through a skin with your real mouse.
- **How it looks:** outlines and shadows of text while a panel glides, meters as arcs, and your own SVG files.
- **Helpers:** a real program for temperatures, such as LibreHardwareMonitor, and Reshell itself as administrator, where none should run.
- **"Use the proxy of Windows"** behind a real proxy, at work or at school.
- **The safe start** with the taskbar hidden and the Windows key taken over. A script tried it with neither.
- **Installing:** the installer, installing over an older version while Reshell runs, removing it, and `reshell --remove`. The installer is built for the first time on GitHub, and so is the site.
- **Packs with fonts** through "Add skins". Only skins with a font beside them were tried.
- `{battery.left}` on a laptop, and another Windows region while Reshell runs.
- `reshell --do` from a terminal that runs as administrator.

## Tested

Tested on 26/12/2026: a restart of Explorer, a plain full-screen window (the panels and the strips hide and come
back), a program running as administrator (its button brings it to the front, but cannot minimise it), a click
beside an open panel, dragging a widget to every screen, five skins on together and switched one by one, dragging bars
along an edge, to the top and to both other screens (with messages in place of the real mouse), marking text with the
mouse, and the volume and brightness sliders with pulls and the wheel. One of the three screens, the MSI, does not take a brightness.
The `tray` skin: the icons of 17 programs, right clicks on seven programs, all kinds of clicks on an icon made for the test, and once
with the Windows taskbar hidden.
By a script on 27/12/2026, with Windows' Media Player and messages in place of the real mouse: the `player` skin follows a song, a second one and the closing of the player, and its
middle button pauses.
Then with the real mouse from a script, on a film that Jeremy watched in Chrome and two silent players made for the test: the middle button paused the film and let it go on. The skin shows
the player that began last. When that one pauses, it shows one that still plays, and the button is always for the one that is shown. With two windows of
one program the title of the first was shown while the button paused the second, which is mended. "Next" and "Previous" were pressed on the two silent players only, and went to the one that is shown.
The `quick` skin, with the real mouse from a script: mute, Bluetooth and Wi-Fi go off and on, really and in the skin, and a change from elsewhere is seen within 0.1 s. With
another sound output the volume and mute are those of the new one, and the first one is left alone. While the Wi-Fi was off the skin showed the name of
Tailscale, which is mended: it says "Not connected". The Wi-Fi was connected again 1 to 2 s after it was switched on.
"Show the desktop" with the `notes` skin: five of six windows went down, and all six were up again after the second click. Which one stayed, and why, is not known. The notes stay in sight,
and a note can be written, shuffled and dropped meanwhile without a window coming back.
The skin editor while the main screen goes to 150% and back: it stays sharp and in the middle, and a value that is typed and the slider of a colour change the file as they do at 100%.
Also by a script on that day, with a made-up folder and orders in place of the mouse: the `files` and `stack` skins. The question comes once, a No is remembered, and
the control panel changes the answer at once. New files come and go by themselves. The way into folders and back works, and out of one that is deleted. When the
first folder gets another name the skin says so, and it comes back with it. A double click opens a file once.
Then with the real mouse and real keys from a script, on a made-up folder too: the question of both skins is in front, Alt+Y answers it. A click goes into a folder
and "Back" out of it. One click opens a file, two quick ones open it once, and its window is in front. The wheel scrolls to the last file and back. Pulling the panel by a file
moves the panel and opens nothing. In the `stack` skin Tab, the arrows and Enter open a file, and the panel closes. Esc closes it as well, and the program from before has the keyboard.
On 29/12/2026, by a script with orders in place of the mouse, the `stack` skin with real windows: the look at a window opens, goes along to the next button and makes way
for the menu. "Pin to the bar" puts the program first. A pinned program that was closed starts with a click, and its button stays. Numbers of real notifications stand on the buttons.
In the same way with `dock`, `bubble` and `notes` on together, all of them copies made for the test: "Switch ... off" in the menu of a panel takes away that skin alone, with the mouse
and with its letter, down to the last one. Esc changes nothing, and the switches in the control panel bring them back. "Make a copy" puts the copy in the place of its
original, also where that had been dragged to, and leaves the files of the original as they were. The skin editor on such a copy: sliders, one step back and forth, values typed as text,
a wrong one that is refused with a reason, and a colour from the picker. All are saved in the copy alone. A slider also works with the control panel on a side screen.
The window buttons of the `tuck` skin, on two windows made for the test on a side screen: a click brings a window to the front, the next one minimises it, and another brings it back.
The button goes when its window is closed.
The `notices` skin, by a script and with orders in place of the mouse: the question is there within 0.2 s, and before a Yes and after a No the skin gets nothing. A silent notification made for the test
shows up by itself, and its cross takes away that one and no other. A click on one opens the program that sent it. When Windows does not know the program, nothing happens.
By Jeremy's own hand on 27/12/2026: Win+D with the `notes` skin, whose panel stays in sight. "Show the Windows taskbar" in the menu of Reshell's icon. The taskbar stays, the bars move to just above it, and the
setting says so afterwards. The Windows key: held for almost four seconds, with E, with an administrator's window in front (Windows' own
Start opens), and as ever after that. While Windows' own Start is open, the key closes it and our panel stays shut (it opened as well at
first, which is mended). The `start` skin: starting Notepad with Enter and typing at once, twice, and pinning a program.
By Jeremy's own hand on 26/12/2026: the Windows key alone and with E, D, L and Shift+S, "Hide it..." in the settings, Ctrl+Esc ten times and "Windows Start" while the taskbar is hidden, dragging a
bar along the edge, to the top and to another screen while it is hidden, "Put it back", and the icon beside the clock.
By a script on 27/12/2026: the main screen at 150% with the taskbar hidden and at 125% with it showing, while Reshell runs (the bars are redrawn sharp, in the
right places), and, both hidden and showing, a full-screen video on each screen and the Windows key with such a video in front (Windows' own Start opens).
A real game by a script on that day, Minecraft 26.2 on the main screen, with the taskbar hidden and again with it showing, borderless and in exclusive full screen: our bar goes away on that
screen and is back within about a second after Alt+Tab or quitting. The Windows key opens Windows' own Start, and our panel stays shut. Taskbar and room were back
after Reshell was closed. With the taskbar showing, no monitor went black: Jeremy watched. With it hidden that is not known.
Also by a script on that day: the control panel while the scale goes to 150% and back, where it stays in the middle, and
maximised windows on each screen, which leave room for the bar while the Windows taskbar shows. With the taskbar really hidden:
the same on all three screens (the side screens lost 48 pixels too many at first, which is mended), a second copy that is refused, quitting, a restart of
Explorer, and an end of Reshell with every process below it. The taskbar and the room were back within two seconds each time.
A window that asks for attention while the taskbar is hidden: the taskbar stays away, the `dock` skin marks the window with a red dot, and Windows' setting
for flashing is given back after quitting and after an end by force (it brought the taskbar out over our bars at first, which is mended).
The question whether a skin may start programs, with real keys from a script: it is there 0.03 s after Enter, with the keyboard. After a No the program
from before has the keyboard again within 0.02 s (it stayed with a window that nobody can see at first, which is mended).
After a Yes that starts nothing, to the question of a permission and to "Lock the computer?" in a copy that only tries things out, it has it within 0.02 s too.
When the panel stays open, the panel has it.
With the taskbar hidden and `start`, `dock` and `tray` on, the question is in front as fast. Once, in an earlier try, it seemed to come two seconds late. That
did not happen again, and its cause is not known.
The `tray` skin with the real mouse and real keys, on two icons made for the test, one that speaks the newest way of Windows and one the oldest: the question
with Alt+Y, left, right and double clicks, Tab, the arrows, Enter and Esc. The menu and the window of the program come to the front, and Esc closes the menu.
Sometimes the panel stayed open behind the window that had come to the front, which is mended. Jeremy also clicked the icons of five real programs.
The `tuck` skin with the mouse, moved by a script, on all three screens and with the Windows taskbar showing and hidden: the bar comes when the mouse is at the
edge and goes half a second after it left. "Show the desktop" takes all windows down and brings them back, with the same one in front. (With the taskbar
hidden the bar did not come at first, and Windows' taskbar came instead, which is mended.)
The Windows key while something is typed in the search of Windows' own Start: the first press leaves the search open, the second closes it. That is
Windows itself: it was the same six times of six without Reshell and with it. Our panel stays shut.
The launcher, with real keys and the mouse from a script on 27/12/2026: "Your own..." in the settings takes Ctrl+Alt+K and refuses Ctrl+C. The shortcut opens
and closes the panel, and the program from before has the keyboard again, three times of three. Calculator, started with Enter, is in front at once, also
right after the first question, and gets what is typed next. It loses the first digit, and it does so without Reshell too.
The `notes` skin in the same way: Ctrl+C, Ctrl+X and Ctrl+V, also with text of another program. Several lines become one, with a space between them (their words
were joined at first, which is mended). On this PC the End key does nothing in any program, because one of them has taken it for itself.
The `zones` and `tiles` skins, with the real mouse and keys from a script on windows made for the test, on a side screen and with Ctrl in place of Shift: dropping into zones, pulling an
edge, changing the gap, windows that come, go, change places and are left out, switching off and quitting. All go back where they were (one that was left out and put in again did not at
first, which is mended). More in [Windows](WINDOWS.md).
The skin `clips`, by a script on 01/01/2027 on a separate copy, with a folder of made-up texts and a picture in the place of Windows' history: a text that is pinned comes first and is there after a restart, and nobody can read it in `pins.toml`.
A click puts a pinned text on the clipboard and closes the panel, and a click on a picture puts the picture back. The cross on a pinned one lets it go and takes it out of the history. "Clear all" empties the list. The picture is there each time the
panel opens. Not tried live: the question for the permission, and the list of 50 pins being full. A test covers the limit.

What was copied, in the `launcher`, by a script on 28/12/2026 with made-up texts on a separate copy: Reshell asks when the skin is on. After a No the list waits and programs are still found.
After a Yes, `;` and a few letters show the texts, the newest first, and one that is copied while the panel is open was there after 0.3 seconds. One with the mark of password managers never
came. A click puts a text on the clipboard and closes the panel, and it is still there after Reshell was ended by force. The cross takes one out of Windows' history. Nothing copied was in
Reshell's own files. The clipboard and the history were as before afterwards.
After it was joined with the web sources on that day, again by a script on separate copies: answers from before the two were joined still count, and no question comes twice. A click puts a text back, and
so does Enter. (Enter and the arrows did nothing behind the `;` at first, which is mended.) `weather` with the real service: another unit, another place, a new start and a latitude of 95.
Looking for files, in the `launcher`, by a script on 28/12/2026 on a made-up folder with 20,000 files, on a separate copy: after the answers from before only the question for this is new. After a
No the list waits and programs are still found. With one letter after the `/` nothing is read. With more, three files in folders up to four deep were there after 0.1 seconds, and other letters took as
long. A hidden `.git` folder and `node_modules` stay out. The skin has the name of the file and of its folder, and no path. Enter opens a file, a right click (with the real mouse) shows it in
Explorer, marked, and both close the panel. The names took about 3 MB of memory. Files that are only online stay there: that is a test with a made-up service, not tried with OneDrive itself.
The arrow keys and Enter open the entry that is picked. "Do not allow" and "Allow" in the control panel count at once, without another question, and the answer is there after a new start.
On the six folders of this PC, with a word that no file has: 64,730 names in 4,666 folders were looked through in 0.7 seconds, just after another program had read them, and took 14 MB of memory. The ends at
10 seconds and 200,000 names are covered by a test. Not tried: OneDrive itself, because none of these folders is in it on this PC, and a slow disk.
Starting with Windows, by a script on 28/12/2026 on separate copies, which leave the real list alone: started with `--sign-in`, as Windows would do it, the skins from the last time are there, without a
terminal and without the control panel. A second start of that kind ends at once and changes nothing, and a start by hand opens the control panel. With all skins off it runs and shows nothing.
When it cannot start, a message says why. The settings say that a copy cannot start with Windows, and have no button for it. The list of Windows and the taskbar were as before afterwards.
The real button on the same day, with Jeremy's yes: it writes the right line, Windows Settings shows "Reshell" as on, that line starts Reshell without a terminal and without the control panel, and the button
takes it out again. The list was as before afterwards.
Themes, with the real mouse from a script on 28/12/2026, on skins made for the test: a click on `Paper` or `Moss` changes the colours in a movement, and the skin goes on with
its count and its open panel. A theme with a mistake is refused with a message. A new colour in the file of the chosen theme is followed. With a mistake in that file, or without the
file, the last good colours stay and a message says so, until it is mended. The skin editor shows the skin without the theme, and it is back afterwards. After a new start the theme is there
at once, without the colours of the skin first. If the file has a mistake at the start, or is gone, each skin has its own colours, with a message. Three skins together, one of them switched on
later, all have it. "Those of each skin" takes it away, and the file of the skin is not touched. Not tried live: saving a change in the skin editor while a theme is chosen, a theme
chosen with the keyboard, and panels on the other screens.
Themes of single skins, by a script on 29/12/2026 on a separate copy, on a desktop that nobody sees: `calendar` offers its own three and those for all. It keeps `Rose` when `Moss` is chosen for all, goes with the others again,
and stays out of it with "Its own colours". In the editor a colour was changed and saved as a theme: a missing name and one that is taken are refused, the theme is chosen, and the file of the skin is the same as before, byte for byte.
A layout brings the theme back. A new start has it at once. A change in its file is followed, with a mistake in it the last good colours stay, and with a mistake at the start the skin has its own colours and its page says so.
The page "Themes", in the same way on 30/12/2026: a click lays a theme over all that is on, also over a skin with a theme of its own and one that wanted its own colours. "Go back" brings both back, and once more goes forth. One with a mistake
is refused, and the page says why. Colours saved in the editor for all skins are on the page and can be laid over all. No file of a skin was changed. Not tried: the real mouse and keyboard, the button that opens the folder, and the new wallpapers on a real desktop.
The control panel in the colours of the theme, in the same way later that day: all ten were laid over it one after the other, and it changed at once.
"Make a copy" copies the themes. Not tried: the real mouse and keyboard, a screen reader, themes of a pack in the program (only by a test), and `launcher` and `start` other than in painted pictures.
The `weather` skin and sources from the web, by a script on 28/12/2026, on copies made for the test, partly with the real mouse and keys. Not filled in, it shows what to do, asks nothing, and
nothing goes out. `abc` as a latitude is refused with a message. The question names the address and that it sees the internet address. After a No nothing goes out, after
"Allow" the numbers of Open-Meteo are there within half a second, the same as the service itself gives. (No answer came at all at first, because Windows cannot unpack what that server sends,
which is mended.) Another unit and another place: the old numbers go at once, and the new ones come without another question. With a small server on this computer in place of
Open-Meteo: switched off and on three times, it is asked once. When the server goes away, the last numbers stay and turn pale after a minute, and the page of the skin says why without
the address. When it is back, so are the numbers, a minute later. A key: "Paste" takes it, it arrives at the server and at no picture, it is in no file as plain text,
a copy of the skin does not get it, and "Remove" takes it away. Pictures come from allowed hosts only, each once (one came twice at first, which is mended). A link to a page with `https`
opens in the browser. A link into the home network or to a program opens nothing.
"Choose..." for a folder opens Windows' own dialog in front. Esc changes nothing, a chosen folder is named in the question, its files are shown after a Yes, and "Remove" takes them away.
A latitude that does not exist, such as 95, is accepted. The page then says that the service has no answer (400), and the skin says to look at the numbers.
Once, the panels of the test copy were gone in the middle of a try. It did not happen again, and its cause is not known.
The `controls` skin, by a script on 28/12/2026 on a separate copy, without the mouse: the panel opens and shows the real output for sound, the network, the volume, the brightness, the power mode, and
all three screens with their names, sizes and rates, one of them upright. Not tried: its sliders, switches and links with the mouse, a change of the output or of the screens while it is open, and a computer with a battery.
Connections, by a script on 29/12/2026 on a separate copy, with made-up data and a server on this computer: nothing is asked of the server before the yes for the skins. A calendar and a JSON file show in `tasks`, `notes` and
`calendar` together with what Reshell keeps, also after a restart. Tasks and notes written in each of the three, one for another day, ticking off, removing and "Put it back". A click on something from elsewhere changes nothing. A file that
changes is shown within 4 seconds, one entry with a mistake is named, and what somebody writes into `items.toml` by hand stays. "Read again", a server that has nothing there or sends on to another host, "Remove" with its question, and
"Choose a file". This found two mistakes, which are mended: `tasks` said "Nothing for today" while it waited for its yes, and `calendar`, `tasks` and `notes` lay over each other at first.
Not tried: "Paste its address" with the real clipboard, a real calendar of Google, Outlook or iCloud, midnight, and a screen reader.
On the same day, in the same way: layouts from the menu of Reshell's icon, one of them with another theme, and "Back to how it was". Pulling a pinned program in `start`, and Alt, Shift and an arrow. In the look editor: opening
a folded state, and changing a colour while a theme is on. The theme is off that skin until the editor closes. Not tried: brightness for one screen of several, because asking a screen can turn it black for a moment.
Reading at once, by a script on 01/01/2027 on a separate copy, on a desktop that nobody sees, with a made-up calendar on this computer: the round arrow in `calendar` shows a changed event without the wait, says that it reads, and two more clicks meanwhile ask nobody.
When the server fails it says so, what was there stays, and the next click brings the new event. Not tried: Google, and how the arrow turns on a real screen.
The ZIP file of a release, by a script on 28/12/2026, extracted to another folder and started as with a double click, on a separate copy: the control panel opens. `reshell.exe` alone, as Explorer starts it
out of the ZIP file, says in a message that all of it has to be extracted (it ended without a word at first, which is mended). `restore-taskbar.cmd` with the mark that Windows gives to downloaded files, with a
harmless script in place of the real one: Windows refused it at first, which is mended. Not tried: the warning of SmartScreen, and a PC on which nothing of ours was built.
A bar over a full-screen window, seen with a video on 27/12/2026, has two causes that are mended: another screen was filled already, or the
window kept moving. It is not certain that the video had one of these, because that try could not be repeated. If it happens again, note
which programs were open on the other screens.

By a script on 31/12/2026, on a separate copy with settings of its own, on a hidden desktop, with messages in place of the real mouse and keyboard:

- **The skins `system`, `news` and `notes`.** `system` uses less than 1% of one core. `news` names the site in its question, and shows its stories after the yes.
- **Commands:** each of them, with the right words and exit code, wrong names, and 16 at once, of which 11 came through. An answer takes 20 to 45 ms.
- **Size:** one skin larger and back, and all of them together. **Clicks through a skin** go to the window below, and "Take clicks again" brings them back.
- **The safe start:** one crash is followed by an ordinary start. After two, no skin is on and the settings are untouched. "Switch them on again" and "Leave the others off" do so, and `--safe` does the same as two crashes. Ending Reshell twice from outside is no crash.
- **A copy and its base:** "Make a copy", what is new, "Update", and `--base` in a terminal. A change of yours stays, old files are kept, a line that both have changed is yours and is named, and "Not now" holds after a restart.
- **Live values** follow what a skin reads, do not show who and where you are, and cost nothing once they are closed. A drawing with a mistake is named with its line while the last good one stays. A font beside a skin shows, and deleting it does no harm.
- **Ping:** the router, with its question. **A helper:** both questions, its lines, a mistake in its file, a change that asks again, its end 10 seconds after the last panel, and its end when Reshell is ended by force.
- **What goes out:** a skin that shows `{user}` asked the addresses of its closed panel too, and one that sees nothing did not. A script got no name that nobody was asked about.

- **The control panel in German:** "Deutsch" changes the open panel at once, and "As in Windows" brings English back. Pictures of the home page, the settings, themes, layouts, connections, "Add skins", the page of a skin and the
  colours in the skin editor at the smallest size of the window, and of the other topics of the editor, live values and passing a skin on at the usual one. A `de.toml` with one text changes that text only, and `--check` reads it.
  Questions stay in English, and so does the menu beside the clock, with the panel open or closed. This found three mistakes, which are mended: the edge of the list had a name for screen readers that was half English, the
  button of the language slid out of a small window when it was clicked, and one title of the editor was cut off.
  Not tried: Windows itself in German, a real screen reader, and in German the pages for a package, a sign-in, a new version, the base of a copy and a safe start. Tests go through those without a window.

### Widgets together

By a script on 01/01/2027 on separate copies, on a desktop that nobody sees, with messages in place of the mouse. Five made-up widgets of different sizes, one of them at 150%:

- **Lining up:** one stands beside another with a gap of 8 pixels and the upper edges in line, to the pixel. The others make way under the hand, are back at home when it goes on, and stay aside when it lets go there.
- **Choosing:** Shift and a click, Shift and a double-click for all on a screen, and the menu. All move by the same amount. A button of a chosen one still works, and with Shift it is not pressed. Esc and a click on another widget let go.
- **Groups:** by resting beside one, by the menu with a real click, with three, moved after a restart, with one whose skin was off meanwhile, pulled apart with Shift and by the menu, and with "Put it back".
- Two of them to another screen, one that is thrown onto others, one that is pinned, and one that is caught while it makes way.
- The ten free widgets that come with Reshell and the three of Frosted Glass, with their files unchanged: pulled apart from one heap, then all chosen and moved.
- **Without a hand:** one grows, the two below it go down by the same and come back when it shrinks. The same after a restart, with places from before that lie on each other, with a pinned one, and with one laid on another with Shift. The
  calendar of Frosted Glass with two tasks, and Notes below it.
- **The pin:** there on a pinned one under the mouse, not on a free one, larger while it is pulled, and the widget stays. Its buttons still work.
- **The guides:** the lines along the edges of two widgets, to the pixel, those of the grid across the screen, and one for a bar. The distance to another widget is drawn as wide as its number says, and the third in a row snaps to the same gap as the first two. With Shift only the distances. Nothing at rest, after letting go, and with the grid off.

How it moves has tests: between two pictures nothing jumps, neither when it snaps nor when the hand lets go.

### Each program by itself

By a script on 01/01/2027 on a separate copy, on a desktop that nobody sees: the `mixer` skin shows the 6 outputs, 3 microphones and the programs of Jeremy's PC with their names and icons. The first pull asks for leave, and nothing changes before.
With a yes, the slider of a silent program of our own went to 53, its button muted it, and pulling it up let it be heard again, each time as Windows says it is.

### Batteries

By a script on 01/01/2027 on a separate copy, on a desktop that nobody sees: the `charge` skin shows Jeremy's Logitech G Pro with 85 per cent, in the ring and in the list. The card was tried with a copy of the skin that takes 85 for low: it came by itself and went again.
The questions for other makers are only tested against made-up answers, as in Charge.

By a script on 01/01/2027 in the same way: a layout that also sets the volume, opens the character map and closes another program of Windows. All of it happened, the sound and the brightness of both screens that answer were in the way back, and what was not there was said.
On the page "Also" each button did what it says. Choosing the layout a second time opened the character map twice, which is mended.

## Known limits

- **The German of the control panel** has not been checked by a native speaker. [What stays in English](TRANSLATING.md#what-is-translated).
- A theme changes only colours that have a name in the skin. In a light theme, the big clock of `bubble` keeps its violet ground.

- What you connect is only read, so a calendar or a list elsewhere cannot be changed from here. Of the services with a sign-in only Google comes with Reshell, others need [a description](SERVICES.md).
- Nothing is ever deleted for good: what cannot go into the Recycle Bin, as on a USB stick, stays where it is.
- A panel with `layer = "top"` can cover Windows' own window that says that a file is in use. The `files` skin is below all windows, so it does not.
- What Explorer or another program moved out of the `files` skin with the mouse, only that program can bring back.
- While files are dragged, a list does not scroll by itself, and holding them over a folder does not open it.
- What can be undone in the `files` skin is forgotten when the skin is switched off or Reshell restarts.
- What Windows puts on the desktop for all users is in a folder of its own, so the `files` skin does not show it. The `desktop` skin does.
- While a program that runs as administrator is in front, the Windows key opens Windows' own Start.

More of them are in [the decisions](DECISIONS.md).
