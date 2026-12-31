# The words we use

Set by Jeremy on 29/12/2026. He changed the word theme later that day: it is the colours only. Use them this way in the program, the guides, the messages and the releases.

What comes with Reshell is a start. The goal is a strong foundation on which other people build their own.

| Word | What it is | Examples |
|---|---|---|
| **Widget** | Something that is pinned to the desktop | Calendar, music player, weather |
| **Shell** | Something that gives a part of Windows, or a program, another look | Start menu, taskbar, File Explorer, Chrome |
| **Skin** | A widget or a shell in a look of its own. It comes alone or in a **pack**, and can bring themes of its own | `weather`, or a liquid glass pack in which a clock and a dock match |
| **Theme** | A set of colours for widgets and shells, ready-made or saved by the person. It can belong to one skin | `Ivory` and `Obsidian` for all skins. A liquid glass skin with a clear, a smoked and a rose theme |

So a skin is the look and how it behaves, and a theme is only which colours it has. One skin can have many themes.
A whole look, such as a kawaii one from the Start menu to the icons, is a pack of skins with themes of its own.

A **panel** is none of these. It is what skins are built from: one shape on the screen. A skin has one or more.

"Shell" has a second meaning in "Windows shell" and in the "true shell mode" of the [brief](../BRIEF.md): the program that Windows starts at sign-in.
Write "Windows shell" for that one.

## The skins that come with Reshell

All of them are one pack, called **Default**. They are the base skins (Jeremy, 30/12/2026). There are 24 in version 0.2.1.

Sorted by what each one stands in for. `kind` in a skin says something close to it: a bar, a panel, a widget, a window or a demo.

| | |
|---|---|
| **Widgets** | `calendar`, `files`, `notes`, `player`, `tasks`, `toss`, `weather` |
| **Shells** | Taskbar: `bubble`, `dock`, `stack`, `starter`, `tuck`. Start and search: `launcher`, `start`. Beside the clock: `controls`, `island`, `notices`, `quick`, `tray`. Files: `desktop`, `explorer`. Windows: `overview`, `tiles`, `zones` |
| **New after 0.2.1** | `news`, `sound`, `system` <!-- check after merge --> |

## What the foundation lacks

The words are ahead of the program. This is how it is on 31/12/2026:

| | Today | Missing |
|---|---|---|
| **Skin** | A folder with a `skin.toml`, which says `format = 2` and what `kind` it is | Which part of Windows it stands in for. The control panel could then offer one Start menu in place of another |
| **Copy** | "Make a copy" makes a skin of your own. How it hears of changes in the one that it came from is in [bases](BASES.md) <!-- check after merge --> | |
| **Pack** | A folder of skins. `pack.toml` has a name, an author, a version, a licence and a format number, and `icon.png` beside it is its icon. Our own is "Default". A new version takes the place of the old one and keeps files that the person changed | A line in it that says what other pack or skin it needs |
| **Theme** | Colours by name, for all skins or for one. A skin or a pack can bring its own, and the editor saves new ones, see [themes](SKIN-SETTINGS.md#themes) | A format number, and changing a saved theme in the editor |
| **Sharing** | One file to pass on, a [package](SHARING.md), made, installed and updated in the control panel. A double-click opens one, when that is switched on | A place of our own to find them |
| **Chrome and other programs** | Only File Explorer, by a window of our own that opens in its place | A way in. We put no code into other programs, see the [brief](../BRIEF.md#what-windows-does-not-allow), so each program needs a route that it offers itself. None has been looked into |

What must stay true when these are built:

- **A theme from a stranger is safe.** It is colours only and gives no permission. Each skin in a pack asks for what it may do, like any other.
- **A theme can be taken off again**, and everything is as it was before.
- **Parts can be swapped alone.** Somebody can take a pack and use another Start menu with it.
- **What people have made keeps working.** That is what the format numbers are for.
