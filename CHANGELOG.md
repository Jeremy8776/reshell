# Changelog

What is new in each version, for people who use Reshell and for people who make skins. The newest is at the top. Why something was built as it is stands in the [decisions](docs/DECISIONS.md).

An update replaces the skins that come with Reshell, but never your copies, your own skins or your settings. Every skin that worked in an older version goes on working.

## Not released yet

### New

- **Clear all notifications on the island.** Hold the mouse on `island` while it shows the time or a song: it says how many notifications Windows still has, with "Clear all" beside it. A question that waits comes first. An open notification has the same button when there are more. `notices` has had one from the start.
- **Old notifications go by themselves.** Choose a time under "Clear old notifications" in the settings: 10 minutes, 1, 4 or 12 hours, or a day. It is off until you choose one, because what goes is gone from Windows' own notification centre too. [How it works](docs/GUIDE.md#old-notifications).

## 0.3.3 (02/01/2027)

### New

- **A volume for each program.** The skin `mixer` is a speaker on the bar: each program has a slider and a mute, a click uses other speakers or headphones, and the microphones are there as well. A right click on the speaker goes on to the next output.
- **The batteries of your mouse, headset, keyboard and controllers.** The skin `charge` is a ring on the bar with the emptiest one, a click shows all, and a card tells you when one is low. It knows Logitech, Razer, SteelSeries, Corsair, HyperX, ASUS, Glorious and others, Xbox and PlayStation controllers, and whatever tells Windows its level by Bluetooth.
- **What you have copied, with a search, pins and pictures.** The skin `clips` is a clipboard on the bar: type to search, press Enter, and paste with Ctrl+V. A text that you pin is there after a restart too. It uses the history of Windows, and only what you pin is kept by Reshell, encrypted. Reshell asks you once.
- **Layouts do more.** Click "Also" beside a layout, and it sets the speakers and the volume, the brightness of each screen, and opens and closes programs. "Go back to how it was" brings the sound and the brightness back. [How it works](docs/GUIDE.md#layouts).
- **For skin makers:** `clipboard_pictures` and `clipboard_pins` under `[permissions]`, and `"pin item"` in a list of what was copied. [How to use them](docs/SKIN-SETTINGS.md#what-you-have-copied-from--clipboard).
- **For skin makers:** the source `"batteries"`. [How to use it](docs/SKIN-SETTINGS.md#batteries-of-your-devices-from--batteries).
- **For skin makers:** the sources `"mixer"`, `"outputs"` and `"microphones"`, sliders with `value = "item.volume"`, and the actions `"mute item"`, `"use item"`, `"next output"` and `"mute microphone"`, with `control = ["mixer"]`.
  [How to use them](docs/SKIN-SETTINGS.md#each-program-by-itself-from--mixer).

### Fixed

- **Joined bars stay in the middle.** When you closed programs, bars that you had joined slid to one side, because the one you had dragged last stayed where it was. Now all of them keep their middle, and bars at an end of the screen stay at that end. Bars that you joined with an older version need one more drag to the place where you want them.

## 0.3.2 (01/01/2027)

### New

- **Widgets know of each other.** While you drag one, it lines up with the others, with an even gap, and those that are in its way make room. When one gets larger by itself, those below it step aside and come back later. One that is pinned stays, and so does one that you have laid on another with Shift.
- **Guides as in Photoshop.** While you drag a widget or a bar and "Snap to a grid" is on, pink lines show what it snaps to, and numbers show how many pixels it is from what is around it. A widget also snaps to where the gaps in a row or a column are equal.
- **Pinned or not:** a pinned widget shows a small pin in its corner while the mouse is on it, and the pin swells when you pull. Until now nothing told it from one that you can drag.
- **Several widgets at once.** Shift and a click chooses one more, and Shift with a double-click chooses all on that screen. Drag one of them and all go along. Esc lets them go.
- **Groups of widgets.** Rest a widget beside another one until both get a blue line, and let go. Or choose some and take "Group these widgets" in the menu of Shift and right click, or Ctrl+G. A group moves as one, also
  after a restart. [How it works](docs/GUIDE.md#widgets-together).
- **Your calendars at once:** the round arrow in `calendar` reads everything that you have connected, without the wait of up to 15 minutes. "Read again" in the control panel now shows that it is at work.
- **For skin makers:** the action `"read items"`, and the value `reading` of a source with `from = "items"`.

## 0.3.1 (01/01/2027)

### Better

- **Scrolling a long list,** such as a folder with many files, takes less than half the work for files that come into sight for the first time, and about a third less for the others. Rows are used again instead of made anew, and what they say no longer fades in while you scroll.
- **A dock that swells under the mouse** takes a third to a half less work for each movement.
- **Notifications** take less than a tenth of the work while none comes or goes. A new one still shows up within three seconds.

## 0.3.0 (31/12/2026)

### New

- **Frosted glass.** `backdrop = "frost"` keeps the colours behind a panel strong, and evens their light so that text stays readable. [What it is made of](docs/FROST.md).
- **Frosted Glass, a pack** of ten skins and six themes. It does not come with Reshell itself: it is in [packs](packs/frosted-glass/readme.md).
- **Themes of a pack.** The page "Themes" has a group for each pack that brings some, and one click gives a whole pack one of them.
- **An icon for a pack:** `icon.png` beside `pack.toml`. Reshell 0.2.1 and older refuse a package with such an icon.
- **An icon for packages.** A `.reskin` file has a sign of its own in Windows, once "Open skins with a double-click" is on.
- **A picture of a skin on your wallpaper:** `--render` with `--wallpaper`.
- **For skin makers:** `heads` over the groups of a list of your own, and a grid whose parts share the room, with `columns = "fit"` and `align = "fill"`.
- **Documentation:** [everyday use](docs/GUIDE.md), [help](docs/HELP.md), [recipes](docs/RECIPES.md) and a page for people who come [from Rainmeter](docs/FROM-RAINMETER.md), all with a list of [contents](docs/README.md).
- **The control panel in German.** It takes the language of Windows, and you can choose another one in the settings. A new language is one file with texts: [translate the control panel](docs/TRANSLATING.md). No native speaker has checked the German yet. Questions, menus and skins stay in English.
- **An installer.** It needs no administrator rights, and you can remove Reshell in the settings of Windows. The ZIP file stays. [Install, update, remove](docs/INSTALL.md).
- **`reshell --remove`** takes back everything that Reshell has changed in Windows.
- **A copy of a skin follows its base.** When the skin that yours was made from gets better, you see what is new and take it over with "Update" or `reshell --base`. Nothing changes by itself, and your old files are kept. [Bases](docs/BASES.md).
- **Three new skins:** `system` with graphs of how busy the computer is, `sound` with bars that move with the music, and `news` with the headlines of a site that you choose.
- **The size of a skin,** from 50% to 300%, for one or for all. And clicks can go through a skin that is only there to look at.
- **A safe start.** After two crashes within five minutes Reshell starts without skins and shows how to switch them on again. `reshell --safe` does the same.
- **Telling Reshell something from outside:** `reshell --do` and `--list`, for scripts, macro keys and assistants. [Commands](docs/COMMANDS.md).
- **Helpers:** a skin can show what a program of your own says, such as temperatures. Reshell asks before it runs one, and no skin can bring one along. [Helpers](docs/HELPERS.md).
- **The proxy of Windows.** Reshell can go online through it. That is off until you switch it on.

New for skin makers, all in [skin settings](docs/SKIN-SETTINGS.md):

- **Text** can be italic, spaced, in capitals and even at both sides, with a shadow or an outline.
- **Fonts:** a skin or a pack can bring its own. Nothing is installed in Windows.
- **Graphs** as lines, areas or bars. Meters can be arcs, and bars can fill in any direction.
- **SVG drawings** stay sharp at any size and can follow the theme.
- **Sources:** `ping`, `sound`, `helper`, and `read = "feed"` for RSS and Atom.
- **Values:** `uptime`, `computer`, `user`, `network.address`, `network.address6`, `battery.left` and `week.first`, and the format `:span`.
- **`kind = "address"`** in `ask`, for a whole web address that the person fills in.
- **"Live values",** a page that shows what a skin reads and does at this moment. `--render` has `--zoom`, and `--check` names a font that is missing.
- **`mouse = false`** lets clicks through one panel.

### Changed

- **Days and months have their names in the language of your Windows region,** and calendars begin the week as Windows does. A skin that should stay English needs `language = "en"`.
- **An update keeps what you changed.** If you changed a skin that comes with Reshell, your old files go to the folder `replaced`, and Reshell tells you. With the ZIP file this works from this version on.
- **The island shows the newest notification.** One with buttons that you have not answered makes room after 15 seconds, and a number says that it waits. A minute after it came it waits no more. Programs that ask still wait for your answer.
- **Joined bars** are one sheet of glass, so nobody sees where they meet.
- **The control panel** takes the theme that most of your skins have.

### Fixed

- **Another computer is only asked after your yes.** An address with too many `\` in front, such as `\\\server\share`, reached that computer without the question, and Windows signs in there as you.
- **Nothing is lost when a file is busy.** When another program held one of Reshell's own files for a moment, such as your answers or your pinned programs, the next change could write over all that was in it.
- **An answer that could not be saved** counts for no window of the skin, and what you clicked is not done.
- **No name in a skin can steer the terminal** in which you check, pack or paint that skin.
- **An SVG drawing** whose gradients refer to each other in a ring is refused however their names are written. Two gradients that go on from another one cannot have the same `id`.

## 0.2.1 (30/12/2026)

The first release. All of it is in [the text of the release](docs/releases/0.2.1.md):

- 24 skins, of which up to 12 can be on together, and ten themes.
- An editor with sliders and colour pickers for every skin, and layouts.
- A file window that can open in place of Windows Explorer, Alt+Tab with live pictures, and a Start panel for the Windows key. Each of them is off until you switch it on.
- Calendars and lists, by a sign-in with Google, an address or a file.
- Answers to programs and assistants on the island.
- Skins and packs as one `.reskin` file.

## 0.2.0 and 0.1.0

They were made to try out how a release is built, and were never published. All that was in them is in 0.2.1.
