<p align="center">
  <img src="docs/art/banner.svg" alt="Reshell. A Windows 11 desktop made of text files. One line is edited, and the dock and the clock move, change shape and change colour." width="100%">
</p>

Your bar, dock, Start panel, launcher and widgets, made of text files that you can change. Save a file, and the screen changes at
once. Reshell can also hide the Windows taskbar and take its place, and it always gives it back.

**One system for all of it.** A bar from here, a dock from there and a widget from somewhere else are each a program of their own. In
Reshell they are all skins: they run together, take the same colours and ask before they do anything. Use the 30 that come with it, or
[build your own](#build-your-own) and [share it](#submit-your-skin).

<p align="center">
  <a href="#start"><b>Start</b></a> &nbsp;·&nbsp;
  <a href="#one-system-many-skins"><b>Why one system</b></a> &nbsp;·&nbsp;
  <a href="#the-skins"><b>See the skins</b></a> &nbsp;·&nbsp;
  <a href="#build-your-own"><b>Build your own</b></a> &nbsp;·&nbsp;
  <a href="#submit-your-skin"><b>Submit your skin</b></a> &nbsp;·&nbsp;
  <a href="#safety"><b>Safety</b></a>
</p>

<p align="center">
  <img src="docs/art/film.gif" alt="Windows drop into a dock, and its buttons swell under the mouse. A click on a clock lets a panel bubble out of the bar. A yellow widget is thrown and comes back from the edge of the screen. A note drops out of a list." width="100%">
</p>

<p align="center"><sub>Four of the skins that come with it. Reshell painted every frame with its own springs. The programs and the mouse are made up.</sub></p>

> [!NOTE]
> **Early version.** It has been used on one Windows 11 computer with three screens. It is not signed yet, so Windows may warn about it.
> Hiding the taskbar is off until you switch it on. See [what is tested](docs/TESTED.md#not-tested-yet) and
> [known limits](docs/TESTED.md#known-limits).

## One system, many skins

People build wonderful bars, docks and widgets for Windows, and many begin again from nothing: the same windows, the same settings
page, the same work with screens and updates. Reshell does that part once. What is left is your idea.

| | Every idea its own program | A skin in Reshell |
|---|---|---|
| **To make one** | A project with code, an installer and releases | A folder with a text file. Save it, and it is on the screen |
| **To have several** | Several programs, each with its own settings, look and updates | Up to 12 skins together in one program. Bars make room for one another |
| **To make them match** | Set the colours in each one | One click on a theme |
| **To trust one** | It can do whatever a program can do | It holds no programs, and Reshell asks you before it sees your files, starts a program or goes online |
| **To share one** | People have to find it, install it and trust it | One `.reskin` file. They see its picture and what it will ask for first |

If you make a skin, this is there already: movement on springs, several screens, live values from windows, sound, music, files, calendars and the
web, a page with sliders and colour pickers, a question for each permission, messages that name the line of a mistake, and updates that keep what people changed.

Have you built a bar or a widget of your own? [Bring the idea over](docs/FIRST-WIDGET.md). If something that it needs is missing here,
[tell us](https://github.com/Jeremy8776/reshell/issues).

## Start

You need Windows 11.

1. Download `reshell-VERSION-setup.exe` from the [newest release](https://github.com/Jeremy8776/reshell/releases/latest) and run it. It needs no administrator rights.
2. Or without an installer: take the ZIP file, extract all of it to a folder that may stay, and double-click `reshell.exe`.

The control panel opens. What to do next is in [everyday use](docs/GUIDE.md). Switch a skin on, and it is on your screen. Up to 12 can be on together, and bars at the same edge stand side by
side. Later you find the control panel behind Reshell's icon beside the clock.

To quit, use the control panel or right-click that icon. To update, run the new installer, or quit and extract the new ZIP file to the same place. Your own copies stay, and what you
changed in a skin that comes with Reshell is kept in the folder `replaced`. Reshell can tell you when there is a new version. It asks you first
whether it may look. Each step, and how to remove it again, is in [install, update, remove](docs/INSTALL.md).

<details>
<summary><b>Build it yourself</b></summary>

You need [Rust](https://rustup.rs) and Microsoft's C++ build tools:

```powershell
winget install Rustlang.Rustup
```

```powershell
winget install Microsoft.VisualStudio.2022.BuildTools --override "--wait --passive --add Microsoft.VisualStudio.Workload.VCTools --includeRecommended"
```

Then, in a new terminal:

```powershell
git clone https://github.com/Jeremy8776/reshell
cd reshell
cargo run -p reshell -- --panel
```

</details>

## The skins

<p align="center">
  <img src="docs/art/desktop.png" alt="A desktop with a Start panel, a dock, a bar with quick settings, a list of notes and a yellow widget." width="100%">
</p>

<p align="center"><sub>Five of them together. Reshell painted each of them, with made-up programs. The picture puts them together.</sub></p>

<table>
  <tr>
    <td width="33%"><img src="docs/art/skin-start.png" alt=""><br><b>start</b><br>Pinned, recent and all programs, search and power. The Windows key can open it</td>
    <td width="33%"><img src="docs/art/skin-dock.png" alt=""><br><b>dock</b><br>Buttons for your windows that swell under the mouse</td>
    <td width="33%"><img src="docs/art/skin-quick.png" alt=""><br><b>quick</b><br>Volume, brightness, network and Bluetooth</td>
  </tr>
  <tr>
    <td><img src="docs/art/skin-launcher.png" alt=""><br><b>launcher</b><br>Type a few letters, press Enter. It also does sums, and finds what you copied and your files</td>
    <td><img src="docs/art/skin-notes.png" alt=""><br><b>notes</b><br>A list whose items fall into place</td>
    <td><img src="docs/art/skin-bubble.png" alt=""><br><b>bubble</b><br>A clock that bubbles out of the bar</td>
  </tr>
  <tr>
    <td><img src="docs/art/skin-toss.png" alt=""><br><b>toss</b><br>A widget to throw across the desktop</td>
    <td><img src="docs/art/skin-tray.png" alt=""><br><b>tray</b><br>The icons of programs beside the clock</td>
    <td><img src="docs/art/skin-starter.png" alt=""><br><b>starter</b><br>Windows, load and clock. A good one to copy for your own</td>
  </tr>
</table>

There are also `controls` with sound, screens, network and power in one panel, `tuck`, a bar that slides away when you do not need it, `player` for what is playing, `files` with the files of your desktop,
`desktop`, which puts them on the wallpaper in place of Windows' own icons, `island`, a pill that grows for a song, a notification, the volume, or a program that asks you something,
`calendar` with the month on the desktop and what is on, `tasks` with what there is to do today, `weather` with the days to come,
`system` with how busy the computer is and graphs of the last minutes, `sound` with bars that move with whatever plays, `mixer` with a volume for each program and your speakers a click apart, `charge` with the batteries of your mouse and headset, `clips` with all that you have copied, `news` with the headlines of a site that you choose,
`stack`, a dock with your newest downloads, `notices` with your notifications, `overview` with live pictures of your open windows,
`explorer`, a file window that can open in place of Windows Explorer,
`zones` with places to drop your windows into, and `tiles`, where they arrange themselves.

## Build your own

Everything on this page is a skin, and you can open, copy and change each one. Begin as small as you like:

| You want to | Do this |
|---|---|
| **Change the colours of everything** | Click a theme on the page "Themes" of the control panel. Ten come with it, light and dark, and your own is [one small file](docs/SKIN-SETTINGS.md#themes) |
| **Change one skin** | "Make a copy" on its page, then "Change its look": sliders and colour pickers, no typing |
| **Keep a copy up to date** | When the skin that yours was made from gets better, its page shows what is new and takes it over with one press. Your changes stay. See [bases](docs/BASES.md) |
| **Build one from nothing** | Follow [your first widget](docs/FIRST-WIDGET.md): from an empty file to a widget of your own in four small steps |

<p align="center">
  <a href="docs/FIRST-WIDGET.md"><img src="docs/art/widget.png" alt="A widget after each of four steps: a small clock, a large clock with the date, the same with a ring for the load, and the same with a button that counts glasses of water." width="100%"></a>
</p>

<p align="center"><sub>The four steps of <a href="docs/FIRST-WIDGET.md">your first widget</a>.</sub></p>

One file can look like anything. These are four versions of the same skin, `quick`:

<p align="center">
  <img src="docs/art/looks.png" alt="The same quick settings four times: dark with yellow, cream with red, green with square corners, and purple with round corners." width="100%">
</p>

A skin is a folder in `skins` with a `skin.toml`. This is a whole one, with a bar and a panel that a click opens. Save it as
`skins/hello/skin.toml`, and switch "Hello" on in the control panel:

<!-- The same text as docs/art/hello/skin.toml, which the picture is made from. -->
```toml
format = 2
name = "Hello"

[panel.bar]
place = "bottom"
padding = [12, 20]
gap = 14
radius = 22
background = "#17181d"
content = ["hello", "clock"]

[part.hello]
text = "Hello"
color = "#ff7a90"
on.click = "toggle card"

[part.clock]
text = "{time:HH:mm}"
color = "#ffffff"

[panel.card]
place = "beside bar"
open = false
padding = 28
radius = 28
background = "#8ab4f8"
content = ["words"]

[part.words]
text = "Made of one text file"
text_size = 26
color = "#17181d"
```

<p align="center">
  <img src="docs/art/hello.png" alt="A small dark bar with the word Hello and a clock. Above it a blue panel says: Made of one text file." width="70%">
</p>

- **A mistake breaks nothing.** The last good version stays on the screen, and a message names the line and what you may have meant.
- **Everything moves on springs**, and you can interrupt any movement.
- **It can show nearly anything**: your windows, what is playing, files, calendars, the load of the computer, or [JSON from the web](docs/SKIN-SETTINGS.md#web-from--web).
- **Graphs, arcs, SVG drawings and fonts of your own** are a few lines in the skin file, with no script.
- **"Live values"** on the page of a skin shows what it reads while it runs, which states are on, and what its scripts print.
- **Scripts are optional.** Small ones in Luau can calculate and react. Most of the skins above have none.
- **An assistant can help.** Give it [skin settings](docs/SKIN-SETTINGS.md) and a skin that you like. `.\reshell.exe --check hello` tells it what is wrong.

New to this? Begin with [your first widget](docs/FIRST-WIDGET.md), or copy one of the [recipes](docs/RECIPES.md). You come [from Rainmeter](docs/FROM-RAINMETER.md)?
Each piece is listed with its name here. Every setting is in [skin settings](docs/SKIN-SETTINGS.md), and what a script can do in [scripts](docs/SCRIPTS.md).

## Submit your skin

Made something? Pass it on. One skin or a whole pack, with its themes, becomes one `.reskin` file:

1. **Pack it.** On the page of your skin, open "For makers of skins" and click "Make a package...". Fill in its name, yours, a version and a licence.
2. **Check it.** `.\reshell.exe --check Hello_1.0.reskin` finds mistakes, and lists what people will be asked to allow.
3. **Post it.** Put the file where people are, with a picture: a forum about desktops, Reddit, Discord, DeviantArt, or a release in your own
   repository on GitHub. There is [a text to copy](docs/SHARING.md#submit-it).

There is no shop, no account and nobody who has to approve it. There is no gallery of ours either: your skin stays yours, under the licence you choose.

**Got one from somebody else?** Click "Add skins", then "Choose a package...". You see its picture and what it will ask for before anything is
installed. It starts switched off, and it cannot hold programs. A new version can take the place of the old one.

All of it is in [pass on a skin](docs/SHARING.md). Is something missing that your skin needs, or did something go wrong?
[Open an issue](https://github.com/Jeremy8776/reshell/issues).

## Connect your calendars and lists

Sign in with Google, paste the address of an Outlook or iCloud calendar, or choose a file that any program can write: connect it once in the control panel, and every skin that you allow shows it.
Tasks and notes are shared between skins as well. [How to connect anything](docs/CONNECTIONS.md).

## Answer programs without opening them

A program or an assistant asks, and you press its button on the island. Any program can ask, and there is a hook for Claude Code.
[How it works](docs/ASK.md).

## Safety

> [!TIP]
> **Taskbar gone? Press Ctrl and Esc.** It comes out with Windows' own Start. To get it back for good, double-click
> `restore-taskbar.cmd`. That works without Reshell too.

| | |
|---|---|
| **The taskbar** | Reshell never touches its window. It uses Windows' own setting to hide it automatically, so Windows itself can always undo it. A second small process gives it back when Reshell crashes or is ended by force. [How that works](docs/TASKBAR-RECOVERY.md) |
| **The icons on the desktop** | Reshell can hide them, which is off until you switch it on. It is the same as "Show desktop icons" in Windows' own menu of the desktop, so that always brings them back. Reshell does it by itself when it quits, crashes or is ended |
| **Skins** | A skin cannot hide the taskbar or the icons on the desktop, or take the Windows key or Alt+Tab. Before it starts a program, changes the volume or uses the network switches, Reshell asks you once |
| **Commands from outside** | Programs that run as you can open panels and switch skins, layouts and themes with `reshell --do`. They can allow nothing, start no program and change no other setting, except the sound and brightness that you gave a layout. [More](docs/COMMANDS.md) |
| **Skins of other people** | A package is looked at as a whole before anything is installed, and can hold no programs. It is installed switched off, with nothing allowed. A new version can take the place of the old one, and files that you changed are kept. [More](docs/SHARING.md#install-a-package) |
| **Your files** | A skin sees the names in a folder only after you allowed that folder, and never the path or what is in a file. It can open a file that you click. To rename or move files or to put them into the Recycle Bin it needs another yes for each folder, does it only when you click, and never deletes one for good. Files that are only online stay online until you open one. It goes to another computer only after a yes for just that one |
| **Your notifications** | A skin sees them only after you allowed it, and nothing they say is saved. It can dismiss one or open its program when you click. The permission of Windows is never changed by Reshell |
| **What you have copied** | A skin sees it only after a yes to a question of its own. It is the history of Windows itself: Reshell saves nothing of it but the texts that you pin, encrypted for your account, and never switches it on. What a password manager keeps out of that history is never shown |
| **Your calendars** | Their addresses, and the key that a sign-in gives, are encrypted for your Windows account and never shown. You sign in in your browser, so Reshell never sees your password. A skin sees events, tasks and notes only after you allowed it, and never an address. Reshell reads what you connect and changes nothing there |
| **Helpers** | A program of your own can hand data to a skin. No skin can bring one along or choose one. Reshell shows you the whole command and asks before it runs it the first time. A helper can do all that you can do, so allow only one that you trust. [More](docs/HELPERS.md) |
| **Scripts** | They run inside Reshell with nothing in reach but what they are handed, and with a limit on time and memory |
| **The Windows key** | Off until you choose it. It needs a keyboard hook, which only looks for that one key and passes every key on |
| **Alt+Tab** | Off until you choose it. Its hook holds back Tab and Esc while Alt is down, and only when Reshell has just said that it will act on them. When Reshell quits, hangs or crashes, Windows' own is back |
| **Your data** | There is no telemetry. Apart from the question about new versions below, Reshell goes online only to addresses you allow, for a skin that shows something from there, and to calendars and accounts that you connect yourself. Nothing that a skin sees on your computer can go along, only what you fill in for it. Until you allow one, no skin sends anything |
| **New versions** | Reshell asks you once whether it may look for them. After a yes it asks GitHub once a day which version is the newest. After a no it does so only when you click "Check now" in the settings, where you can change your answer. The question is the same from everybody: it does not even say which version you have. GitHub sees your internet address, as every website does. Nothing is downloaded by itself: a click opens the page of the release in your browser. Before your first yes or click nothing goes out at all |

Reshell is not signed yet, so Windows or a virus scanner may warn about it. See the [code signing policy](docs/CODE-SIGNING-POLICY.md).
Have you found a way around one of these rules? Please [tell us in private](SECURITY.md).

## More

| Page | What is in it |
|---|---|
| [Everyday use](docs/GUIDE.md) | The control panel, bars, themes, layouts, permissions, and Reshell in place of parts of Windows |
| [Install, update, remove](docs/INSTALL.md) | Each step, and what is left behind |
| [Help](docs/HELP.md) | When something is not as you expect, and questions that people ask |
| [Your first widget](docs/FIRST-WIDGET.md) | From an empty file to a widget of your own, step by step |
| [Recipes](docs/RECIPES.md) | Small whole skins to copy: clocks, rings, the weather, buttons, a tooltip |
| [From Rainmeter](docs/FROM-RAINMETER.md) | What each measure, meter and bang is called here, and what is missing |
| [Words](docs/TERMS.md) | What we call a widget, a shell, a skin and a theme |
| [Skin settings](docs/SKIN-SETTINGS.md) | Every setting, with defaults and limits |
| [Pass on a skin](docs/SHARING.md) | Making, submitting and installing a package |
| [Scripts](docs/SCRIPTS.md) | What a script can do and what it cannot |
| [Bases](docs/BASES.md) | How your copy of a skin keeps up with the one that it came from |
| [Commands](docs/COMMANDS.md), [helpers](docs/HELPERS.md) | Reshell and other programs: telling it something, and data of your own |
| [Hiding the taskbar](docs/TASKBAR-RECOVERY.md) | The design, every way to get it back, and the tests |
| [Decisions](docs/DECISIONS.md) | Technical choices, measurements and limits |
| [Changelog](CHANGELOG.md) | What is new in each version |
| [Working on it](START%20HERE.md) | Running it from source, all the designs, and [how to contribute](CONTRIBUTING.md) |
| [Brief](BRIEF.md) | The goal, and the order in which it is built |

<details>
<summary><b>Why Rust and no browser engine</b></summary>

A desktop is always there, so it has to cost next to nothing while nobody uses it. Panels are drawn with Direct2D and moved by the
compositor of Windows itself. While nothing changes, nothing is painted.

| Part | What it does |
|---|---|
| `crates/skin` | The format: checking, states, layout and movement. No Windows code |
| `crates/script` | Runs the scripts of a skin and holds them to their limits |
| `crates/sources` | Reads counters, what is playing, the names in folders, files by a part of their name, notifications, the clipboard history, JSON and feeds from the web, how loud the sound is, pings, what helpers say, connected calendars and accounts, for the data sources of skins |
| `crates/service` | What a service with a sign-in is, from a small description in TOML. No Windows code |
| `crates/items` | Events, tasks and notes: days, time zones, what repeats, and calendar files. No Windows code |
| `crates/address` | Which web addresses a skin may name, and what may be behind them |
| `crates/files` | Renames, moves and copies files, puts them into the Recycle Bin, and takes that back |
| `crates/taskbar` | Hides the taskbar and the icons on the desktop, gives them back, and keeps room for bars |
| `crates/tray` | Finds the icons beside the clock and passes clicks on |
| `crates/winkey` | The Windows key and Alt+Tab |
| `crates/reshell` | Windows, drawing, readings and input |

</details>

<details>
<summary><b>Development</b></summary>

```powershell
cargo test
```

The rules for changes are in [CONTRIBUTING.md](CONTRIBUTING.md), and all the designs behind [START HERE.md](START%20HERE.md). The tests never touch your real taskbar: they use a stand-in, with real processes that crash and are ended by force. To check a skin or paint a
picture of it without showing it:

```powershell
cargo run -p reshell -- --check skins/dock
```

```powershell
cargo run -p reshell -- --render dock dock.png --open
```

The pictures on this page come from `python docs/art/pictures.py`, which needs Pillow and the free Figtree font. The film comes from
`python docs/art/film.py`, which needs Pillow and ffmpeg.

</details>

## Thanks

The springs, shapes and compositor code in `vendor` come from [Smooth](https://github.com/fursonek/smooth) by fursonek, from the parts under MIT or Apache-2.0. See
[vendored code](vendor/README.md). The mixer follows that of [taskbar.cc](https://taskbar.cc/) by Matisse Duffield (MIT), and how to ask mice and headsets about their batteries is from his Charge. That a layout also sets the sound, the brightness and programs is from his Scenes, and the pins and pictures of `clips` are from his Clips.

## Licence

MIT or Apache-2.0, at your choice. See [LICENSE-MIT](LICENSE-MIT) and [LICENSE-APACHE](LICENSE-APACHE).
