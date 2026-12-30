# Reshell

A whole desktop for Windows 11 that you can shape in any way. Working name.

Status on 27/12/2026: steps 1 to 5 are done: the bar, hiding the taskbar, the panel engine, and what you need to use it
daily without a terminal: the control panel, quick settings, the launcher and the skin editor. Several skins can be on
at the same time. Step 5 added the icons beside the clock and the notifications. Step 6, windows, has the overview, tiling, Alt+Tab and windows that glide.
Everything on screen is a panel described by a skin file: shapes, places, states, movement and small safe scripts. It can hide the Windows
taskbar and take its place, which is off by default. It takes no keys, apart from shortcuts, the Windows key and Alt+Tab
if you choose so, and starts with Windows only if you switch that on.

**Taskbar gone? Press Ctrl and Esc.** It comes out with Windows' own Start, whoever has the Windows key. To get it back for good, double-click `restore-taskbar.cmd`, or untick "Automatically
hide the taskbar" in Windows Settings, Personalisation, Taskbar. More ways: [recovery](docs/TASKBAR-RECOVERY.md).

**Reshell's bars gone as well? Press the Windows key, if you gave it to Reshell, or double-click `reshell.exe` again.** Another program has hidden them, such as an
assistant that uses the mouse. Both bring them back.

**Icons on the desktop gone? Right-click the desktop, View, "Show desktop icons".**

## Run it

From a [release](https://github.com/Jeremy8776/reshell/releases): extract the whole ZIP file and double-click `reshell.exe`. Or in this folder:

    cargo run -p reshell

As long as nobody has switched a skin on or off, a start by hand opens the control panel by itself. Otherwise click Reshell's icon beside the clock. Windows puts it behind the arrow at first. The **control panel** opens:
its first page, "Home", has what is on your screen now, a card for each pack of skins, and what most people do next. Those that come with Reshell are the pack "Default". Click its card, and every skin has a picture.
**The switch on a skin puts it on the screen or takes it away**. Any of them can be on together, up to 12. The buttons above the pictures leave out all but one sort, and the list on the left has the same folders.
A click on a picture turns the page to that skin: change its look, copy it, fill in what it asks for, answer for what it may do, read its mistakes. Its file is under "For makers of skins". The folder "Demos" has skins that only show what is possible. The panel can be resized, maximised and minimised like any window.
**Settings**, at the bottom left, has what belongs to Reshell itself:
the shortcut, the Windows key, Alt+Tab, hiding or showing the Windows taskbar and Windows' icons on the desktop, starting with Windows, new versions, and quitting. The control panel is not part of any skin, so it also
works when a skin is broken. Shift and right click on a panel, or a right click on the icon, opens a short menu with the
same way in. On a panel it can also switch that skin off. On a bar it has the Task Manager of Windows too.

**Bars stand side by side.** Take one with the mouse and pull it: along the edge, to the opposite edge or to another screen.
The others make way. A bar beside the left or right edge stays at such an edge. Reshell remembers where you put bars and
widgets. **Put it back** on the page of a skin undoes that. Only when an edge is full does a bar stand in a second row,
further in, and its page says so.

**Line things up.** Panels that you drag snap to a grid. Shift and right click on a panel, or on the settings page of the control
panel, has **Snap to grid** and **Show the grid on every screen**. **Pin it here** keeps a panel where it is.

**Join bars.** Drag one close to another. They reach out for each other, and when you let go they are one bar that moves as one. Hold Shift
to keep them apart, or to pull one out again. **Separate it from the others** does that too.

**When two skins want the same shortcut, the Windows key or Alt+Tab, the one that was switched on first gets it.** To change who is first, switch the
first one off and on again. Or give one of them keys of its own: click "Keys of its own..." on its page in the control panel and press them.

**Change its look** in the control panel changes the colours, sizes, places and movement of the skin with sliders and colour
pickers. The panels change at once, and it is saved by itself into the skin file. Comments in it stay. Press "Make a copy"
first if you want to keep the example as it is.

The left of the editor has six topics, such as colours and movement. Open one, then choose what to change. Quicker: click **Point at it**, then click the thing itself on the
screen, also on another skin.

**When a skin needs your permission,** a window of Reshell's own asks, for all skins that are on at once. "Allow all" is for those that stay on this computer. What goes online stands apart, with the
address it goes to, and needs a yes of its own. You can change each answer on the page of the skin.

**Keep how it all stands.** "Layouts" in the control panel saves under a name which skins are on, where they are, and the themes. Click a name to switch. The menu of Reshell's icon beside the clock has them
too, and "back to how it was" undoes a switch.

**Connect your calendars and lists.** "Connections" in the control panel takes the address of a calendar from Google, Outlook or iCloud, or a file. All skins that you allow show what is in it. Tasks and notes
that you write in one skin are in the others too, and stay when Reshell restarts. How to get the address, and how any program can write such a file: [connect anything](docs/CONNECTIONS.md).

**Another order.** Pull the icons beside the clock, and the pinned programs in the dock and in Start, to where you want them. With the keyboard: Alt, Shift and an arrow.

**Other colours for one skin:** click a theme on its page in the control panel, under "Theme". `calendar`, `launcher` and `start` bring `Smoked`, `Rose` and `Ice`. To make your own, click "Change its look", change
the colours, give them a name and click "For this skin", or "For all skins" to have it on the page "Themes" too. The skin keeps the colours that it had before, and the new ones are one click away.

**One set of colours for all skins:** open "Themes" in the control panel and click a card. Ten come with Reshell: `Paper`, `Ivory`, `Frost` and `Petal` are light, `Obsidian`, `Graphite`, `Harbour`, `Fig`, `Ember` and `Moss` are dark.
It lies over all skins that are on, also over those with a theme of their own, and leaves their files as they are. The control panel takes the colours that most of them have. "Go back" brings back how it was, and "Each skin's own" takes every theme away.
To make your own, save the colours of a skin, see above, or click "Open the folder", copy a theme there and change the colours in it. More in the [guide](docs/SKIN-SETTINGS.md#themes).
Each brings a wallpaper too. It gets on the desktop only when you switch on "Themes change the wallpaper", below the cards, and yours comes back when you switch that off, choose another theme, or quit Reshell.

Or open the skin file from there, change something and save. The skins to begin with:

| Skin | What to do with it |
|---|---|
| `dock` | Move the mouse along the buttons. Rest it on one to see the window. Open and close a program |
| `bubble` | Click the clock, and a panel bubbles out of the bar |
| `toss` | Take the widget on the desktop and throw it |
| `notes` | Allow it once, then write a note on the desktop and press Enter. Click a note to drop it. "Put it back" brings the last one back |
| `quick` | Click the right end of the bar: volume, brightness, network and Bluetooth |
| `controls` | Click the sliders on the bar: sound, screens, network and power in one panel. A click on a title opens that page of Windows Settings |
| `launcher` | Click "Search" on the bar, type a few letters and press Enter to start a program. Type a sum such as `12*4` or `15% of 80`, and the answer stands below. A click on it puts it into the field. Type `;` and a few letters to find what you have copied: Enter puts it on the clipboard again, for Ctrl+V. Type `/` and a part of a name to find a file: Enter opens it, a right click shows it in Explorer. Each of the two asks you once |
| `island` | A pill at the top of the screen. It grows when a song plays, a notification comes or the volume changes. When a program asks you something, answer it there. Hold the mouse on it for the buttons of the song. Windows shows its own pop-ups as well |
| `tasks` | Allow it once: what is on today and what there is to do. Write a task and press Enter, click one to tick it off |
| `calendar` | The day and its month on the desktop. Turn the pages with the arrows or the mouse wheel. Allow it once, and it has a dot below each day on which something is. Click a day to see what, and to write a task for it |
| `weather` | On its page in the control panel, fill in where you are, then allow it once: the weather now and for five days. The numbers of a place are on any map, such as 51.5 and -0.1 for London |
| `player` | Play a song in any program: the widget on the desktop shows it, with its cover and buttons, and the load of the graphics card |
| `files` | Allow it once: your desktop files in a panel. Click a folder to look into it, a file to open it. After a click in it the arrow keys go from file to file, and Space shows what is in one. A right click opens a menu, also to rename a file or put it into the Recycle Bin. The buttons at the top make a new folder, paste, and undo. Pull a file to another panel or into any program, and drop files into it. It asks again before it first changes something |
| `desktop` | Allow it once: your desktop files on the wallpaper. Then hide Windows' own icons: "Hide the icons on the desktop" in the settings of the control panel. They come back when Reshell quits. A right click beside the files makes a new folder, pastes, and undoes. The Recycle Bin and This PC are not files, so they are not there |
| `explorer` | Allow it once: a file window like any other, with a button on the taskbar. One click chooses, two open. Type a path at the top, or click a part of it. The keys of Windows Explorer work, such as F2, Delete, Ctrl+Z and Alt with an arrow. It can open in place of Windows Explorer, see below |
| `stack` | Allow it once, then click the sheets of paper at the end of the dock: your newest downloads. Rest the mouse on a button to see its window, and right-click it to pin the program. The red numbers count its new notifications, and go away when you open the program |
| `notices` | Allow it once: a bell on the bar with the number of your notifications. Click it to read them, one of them to go to its program, the cross to dismiss it |
| `overview` | Click "Windows" on the bar: live pictures of all open windows, the one used last first. Click one to use it. It can open with the shortcut from the settings, or with Alt+Tab, see below |
| `zones` | Allow it once. Drag a window, hold Shift, and let go over one of the places that light up |
| `tiles` | Allow it once: **the windows on the main screen arrange themselves at once.** Drag one onto another to change their places. Hold Shift to leave it out. Switch the skin off, and they go back |
| `tuck` | Wait two seconds until the bar slides away, then move the mouse to the bottom edge. The button at its end shows the desktop |
| `tray` | Click the arrow on the bar: the icons of programs beside the clock. Click one, right-click it, or hold the mouse on it |
| `start` | Click "Start" on the bar. Right-click a program to pin it. The Windows key can open it, see below |

- A skin from somebody else: "Add skins" in the control panel, then "Choose a package...". You see what is in it before anything is installed
- Pass on your own as one file: "Make a package..." on its page, under "For makers of skins", or `cargo run -p reshell -- --pack mine`.
  Both are in [pass on a skin](docs/SHARING.md)
- Packs that do not come with Reshell are in `packs`. The first is [Frosted Glass](packs/frosted-glass/readme.md): ten skins and six themes. To make its package:
  `cargo run -p reshell -- --pack packs/frosted-glass`
  Its icon is drawn by `tools/make-frost-icon.py`. Any pack can have one: `icon.png` beside its `pack.toml`
- Another skin: "Make a copy" in the control panel, or copy a folder in `skins` yourself
- Open with the control panel: `cargo run -p reshell -- --panel`. With certain skins and no others:
  `cargo run -p reshell -- dock notes`
- Check a skin without showing it: `cargo run -p reshell -- --check mine`
- Paint a picture of a skin without showing it: `cargo run -p reshell -- --render mine mine.png --open`. The windows,
  programs and readings in it are made up. Without `--open` it has only the panels that are open from the start.
  `--theme paper` paints it in the colours of that theme.
- A second copy beside the first, with settings of its own: `$env:RESHELL_HOME = "$env:TEMP\reshell-try"` and then
  `cargo run -p reshell -- dock`. Its icon says "Reshell (reshell-try)". It cannot hide the taskbar while the first does
- Hiding the taskbar: start `target\debug\reshell.exe` directly after building, not through `cargo run`
- Give the taskbar back: `target\debug\reshell.exe --restore`
- Tests: `cargo test`

The first click on an icon in the `tray` skin asks for your permission. From then on Reshell asks the programs once how they want
their clicks, which takes about a second, and shows their live names. EarTrumpet does not answer, so clicks on it do nothing.

The `launcher` skin can also open with a shortcut, such as Alt and Space. Choose it in the settings of the control panel, or click
"Your own..." there and press the keys you want. It is off until then.

**Alt+Tab can open the `overview` skin.** Switch the skin on, then switch on "Alt + Tab" in the settings of the control panel. Hold Alt
and press Tab: live pictures of your windows come up, each Tab goes on by one, and letting Alt go brings that window to the front. A quick tap goes to the window from
before. Esc stops. When Reshell quits, crashes or hangs, Windows' own Alt+Tab is back by itself.

**Folders can open in the `explorer` skin.** Switch the skin on and allow it. Then switch on "Open folders in Reshell" in the settings of the control panel. From then on a folder, and
Windows and E, open there. The Recycle Bin, the Control Panel, a phone and "Show in Explorer" stay with Windows Explorer. Nothing in Windows is changed: when Reshell quits or crashes, Explorer opens folders again.

**The Windows key can open the `start` skin.** Switch the skin on, then switch on "Windows key" in the
settings of the control panel. The key pressed alone then opens the panel. Windows and E, Windows and the arrows and all others
stay as they are. Windows' own Start opens with Ctrl and Esc, or with "Windows Start" at the bottom of the panel. When Reshell
quits, crashes or hangs, the key opens Windows' own Start again by itself. Its "Power" button locks, sleeps, signs out, restarts
and shuts down, and Reshell asks before each of them.

**Skins can open with a double-click.** Switch on "Open skins with a double-click" in the settings, and a `.reskin` file that you double-click shows up in "Add skins". More in [pass on a skin](docs/SHARING.md#open-packages-with-a-double-click).

**Reshell can start with Windows.** Switch on "Start with Windows" in the settings of the control panel. Reshell then starts each time you
sign in, with the skins and settings it had last, also with a hidden taskbar and the Windows key if those are on. It opens no
terminal and no control panel. You can switch it off there or in Windows Settings, Apps, Startup. What you switch off in Windows can only
be switched on again in Windows. If you move the folder, start Reshell once by hand and it puts the entry right.

**Reshell can tell you about new versions.** Soon after the first start a small window at the bottom right asks whether it may look. After a yes it asks GitHub
once a day. When there is a newer version, the same window says so: "See what is new" opens its page in the browser, "Not now" is quiet until the next start,
and "Skip this version" is quiet until there is a still newer one. It never takes the keyboard. "Version", near the end of the settings of the control panel, has the
same, with "Check now". The switch is "Look for new versions", below it. An update replaces the skins that come with Reshell, so make a copy of one before you change it.

Reshell remembers which skins are on. Its own settings are in `%LOCALAPPDATA%\Reshell\settings.toml`, and your answers about what skins may do
in `permissions.toml` beside it. What you filled in for them is in `answers.toml`, keys encrypted for your Windows account. A skin cannot change them. If you change them by hand and one line is wrong, only that line is
left out, and your version is kept as `settings.toml.broken` when Reshell writes the file again.

If Reshell ever ends by itself, look for `crash.txt` in the same folder. It says where it went wrong, and holds no titles, texts
or names of yours, so you can hand it on.

## Read

- [Skin settings](docs/SKIN-SETTINGS.md): every setting, with defaults and limits.
- [Your first widget](docs/FIRST-WIDGET.md): from an empty file to a widget of your own, step by step
- [Pass on a skin](docs/SHARING.md): making, submitting and installing a package, and what may be in one.
- [Scripts](docs/SCRIPTS.md): what a script can do and what it cannot.
- [Panels](docs/PANELS.md): the design of the format.
- [Data sources](docs/SOURCES.md): what is playing, the counters of Windows, the names in a folder, files by a part of their name, notifications, the clipboard history, questions and the web are built. Your own programs are a design so far.
- [Connect anything](docs/CONNECTIONS.md): calendars, files, and how a program or an assistant writes one.
- [Answer programs](docs/ASK.md): how a program, a script or an assistant asks you something, and the hook for Claude Code.
- [Frosted glass](docs/FROST.md): what other interfaces do, and what ours is made of.
- [In place of Explorer](docs/EXPLORER.md): a file window of our own, and how it opens where Explorer would.
- [Windows](docs/WINDOWS.md): the overview, tiling with gaps, Alt+Tab and windows that glide are built.
- [BRIEF.md](BRIEF.md): goal, decisions, build order, licensing rules and known traps.
- [Hiding the taskbar and giving it back](docs/TASKBAR-RECOVERY.md): design, tests and known limits.
- [Decisions](docs/DECISIONS.md): technical choices, measurements and known limits.
- [Making a release](docs/RELEASING.md): the steps, and what the ZIP file holds.
- [Signing](docs/SIGNING.md): how Reshell can get a free signature, and what you would have to do. Nothing is done yet.
- [Vendored code](vendor/README.md): what came from Smooth, and its licence.

The public repository is https://github.com/Jeremy8776/reshell. Its first page is `README.md`; this page is for everyday use and for working on it.
Build output stays in `target` and is ignored by Git. GitHub checks format, lints and tests after each push (`.github/workflows/ci.yml`).

## Not tested yet

These need Jeremy, each with hiding switched on and again with it off:

- Unplug a screen and plug it in again.
- **Whether a monitor goes black** while a game fills a screen with the taskbar hidden, or while a video does, as was reported for Smooth. This is not known.
  Scripts tried both, but a script cannot see what a monitor really shows. Only someone in front of the screens can say.
- A real game on each side screen. Minecraft was tried on the main screen, see below.
- Sleep and wake. The clock should be right at once.
- Sign out and in while hiding. The taskbar should be back.

And quick ones, with any setting:

- **"Start with Windows"** (new on 28/12/2026): signing out and in, and switching it off in Windows. The button itself and the entry in Windows Settings were tried by a script, see below.
  What is left is in [recovery](docs/TASKBAR-RECOVERY.md#not-tried-yet).
- **"Open skins with a double-click"** (new on 30/12/2026): the switch itself, a double-click in Explorer, and the icon of the file. By a script the package was given to Reshell as Windows would do it, running and not running.
- **The `player` skin** (new on 27/12/2026) with the players you use, such as Spotify: the title, the cover, the bar, and the three buttons.
  The first click on a button asks for your permission. On a film of yours only pause and play were tried, see below.
- **The `files` and `stack` skins** with your own desktop and downloads. Only a made-up folder was tried, see below.
- **The `island` skin** (new on 28/12/2026) with your own songs and notifications, and the mouse on it. By a script it was seen resting and with the volume, on a copy in which a timer stood in for a change.
- **Questions on the `island`** (new on 29/12/2026) with your own programs and your real mouse: a notification with buttons, such as one of a chat program, and a request of Claude. By a script only made-up ones were tried, see [decisions](docs/DECISIONS.md#questions).
  Not tried: whether Claude ends the hook when you answer there first, a request of an assistant that works for Claude, a click beside the buttons that opens Claude, and Claude in a terminal.
- **Bent glass** (new on 28/12/2026): the edge of the `calendar` bends the wallpaper. Seen on the first screen only, with a wallpaper spread over all screens. Not tried: dragging it, the other ways to lay a wallpaper, a slide show.
- **The `weather` skin** (new on 28/12/2026) with your own place, on your own wallpaper. By a script it was tried with the real Open-Meteo and two places picked for the test, see below.
  Not tried: after sleep and wake, a connection that comes back, behind a proxy, and a second skin that shares its answer.
- **The `calendar` skin and the sums of the `launcher`** (new on 28/12/2026) with the mouse and the keyboard. The scripts have tests, and the calendar was seen on the screen.
- **What you have copied, in the `launcher`** (new on 28/12/2026): type `;`. Reshell asks once, when the skin is switched on. Not tried on purpose: "Clear all", because it would empty your
  real history, and Windows' history switched off, because that is a setting of yours. Both have tests with a made-up history.
- **The `notices` skin** (new on 27/12/2026) with your own notifications: how they read, and "Clear all". By a script only notifications made for the test were opened and dismissed, see below.
- **The `overview` skin** (new on 27/12/2026) with your own windows, and on each of your screens.
  By a script it was tried on windows made for the test, also with a list that scrolls and while the panel moves, see [Windows](docs/WINDOWS.md).
- **The `zones` and `tiles` skins** (new on 27/12/2026) with your own programs: which of them do not take their place, and whether a window goes where you
  expect it. Also screens with different scales, and a program that runs as administrator. By a script only windows made for the test were tried, see [Windows](docs/WINDOWS.md).
- **The wallpaper of a theme** (new on 28/12/2026). By a script it was tried on your three screens, and yours came back both times, see [Themes](docs/THEMES.md).
  How it looks is not seen yet: while Wallpaper Engine runs, its own picture lies over any wallpaper.
- **`{system.light}` and `{system.accent}`** (new on 28/12/2026): change the mode or the accent colour in Windows Settings while a skin that uses them is on. It should follow at once.
- **Windows that glide** (new on 28/12/2026) with your own programs. Take the `#` away before `move` in `skins/tiles/skin.toml` and save.
- **Alt+Tab** with your own programs, in a game, and after the lock screen. By a script it was tried on windows made for the test, see [Windows](docs/WINDOWS.md).
- The `notices` skin with "Notification access" switched off in Windows Settings, Privacy & security, Notifications: the skin should say so and offer that page.
- The `files` and `stack` skins with files in OneDrive that are only online: the panel must not download them. A click on one does, as in Explorer.
- The same with a folder on a USB stick that is pulled out.
- **Looking into files with Space** (new on 29/12/2026) with your own files, above all Word, Excel and films. Only made-up files were tried: a text, a PDF, a picture, a text marked as from the internet and a kind that Windows does not know, see [the files](docs/FILES.md#looking-into-a-file). A text takes two to three seconds on this computer, because PowerToys shows it and starts a program for it. Until then its icon is there.
- **The `desktop` skin and hiding Windows' icons** (new on 28/12/2026) with files on your desktop, which was empty when a script tried it. Also a click on "Show desktop icons" in Windows' own menu
  while Reshell hides them: Reshell should accept it, and say so when you open its settings. See [recovery](docs/TASKBAR-RECOVERY.md#the-icons-on-the-desktop).
- **Themes** (new on 28/12/2026) over the skins you use: whether you can read everything in each of the ten, on your own wallpaper. By a script only skins made
  for the test were tried, see below. Of the skins that come with Reshell, only painted pictures in both themes were looked at.
- **Changing files in the `files` skin** (new on 28/12/2026) with your own desktop. Begin with a file that you do not need. Only a folder made for the test was tried, see [Files](docs/FILES.md).
  Dragging was tried there too. Not tried: other programs than Explorer, such as a mail or a browser window, files dragged to another disk, and panels on screens with different scales.
  Also not tried: files in OneDrive that are only online, a large file that is moved to another disk, and quitting Reshell meanwhile.
- The `player` skin after sleep and wake.
- The launcher with a program that asks for administrator rights.
- The button of the `tuck` skin for the next language (this PC has one keyboard layout, so there was no next one).
- The Windows key after sleep and wake, and on another keyboard layout.
- The power buttons of the `start` skin: only the questions were tried, nothing was really locked or shut down.
- Quick settings: the pages of Windows Settings.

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
first, which is mended). More in [Windows](docs/WINDOWS.md).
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
The ZIP file of a release, by a script on 28/12/2026, extracted to another folder and started as with a double click, on a separate copy: the control panel opens. `reshell.exe` alone, as Explorer starts it
out of the ZIP file, says in a message that all of it has to be extracted (it ended without a word at first, which is mended). `restore-taskbar.cmd` with the mark that Windows gives to downloaded files, with a
harmless script in place of the real one: Windows refused it at first, which is mended. Not tried: the warning of SmartScreen, and a PC on which nothing of ours was built.
A bar over a full-screen window, seen with a video on 27/12/2026, has two causes that are mended: another screen was filled already, or the
window kept moving. It is not certain that the video had one of these, because that try could not be repeated. If it happens again, note
which programs were open on the other screens.

## Known limits

- A theme changes only colours that have a name in the skin. In a light theme, the big clock of `bubble` keeps its violet ground.

- What you connect is only read, so a calendar or a list elsewhere cannot be changed from here. Of the services with a sign-in only Google comes with Reshell, others need [a description](docs/SERVICES.md).
- Nothing is ever deleted for good: what cannot go into the Recycle Bin, as on a USB stick, stays where it is.
- A panel with `layer = "top"` can cover Windows' own window that says that a file is in use. The `files` skin is below all windows, so it does not.
- What Explorer or another program moved out of the `files` skin with the mouse, only that program can bring back.
- While files are dragged, a list does not scroll by itself, and holding them over a folder does not open it.
- What can be undone in the `files` skin is forgotten when the skin is switched off or Reshell restarts.
- What Windows puts on the desktop for all users is in a folder of its own, so the `files` skin does not show it. The `desktop` skin does.
- While a program that runs as administrator is in front, the Windows key opens Windows' own Start.

More of them are in [the decisions](docs/DECISIONS.md).

## Next

Step 7 in `BRIEF.md`: files and menus. Looking at files, changing and dragging them, and the desktop are built. All of step 6 is built, see [Windows](docs/WINDOWS.md). Of step 7, entries of other programs in our menu are for later, see [Files and menus](docs/FILES.md). All of step 8 is built, see [Settings and themes](docs/THEMES.md): what is left there is to try it.
