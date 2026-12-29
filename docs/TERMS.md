# The words we use

Set by Jeremy on 29/12/2026. Use them this way in the program, the guides, the messages and the releases.

What comes with Reshell is a start. The goal is a strong foundation on which other people build their own.

| Word | What it is | Examples |
|---|---|---|
| **Widget** | Something that is pinned to the desktop | Calendar, music player, weather |
| **Shell** | Something that gives a part of Windows, or a program, another look | Start menu, taskbar, File Explorer, Chrome |
| **Skin** | A widget or a shell in a look of its own. It comes alone or in a **pack** | `weather`, or a pack with a clock and a dock that match |
| **Theme** | A whole look: skins for widgets and shells, and also colours, icons, behaviour and more | A kawaii theme, where everything from the Start menu to the icons is cute |

So a theme is made of skins and more, a pack is made of skins only, and each skin is a widget or a shell.

A **panel** is none of these. It is what skins are built from: one shape on the screen. A skin has one or more.

"Shell" has a second meaning in "Windows shell" and in the "true shell mode" of the [brief](../BRIEF.md): the program that Windows starts at sign-in.
Write "Windows shell" for that one.

## The skins that come with Reshell

Sorted by what each one stands in for. Reshell itself does not know the difference yet.

| | |
|---|---|
| **Widgets** | `calendar`, `files`, `notes`, `player`, `toss`, `weather` |
| **Shells** | Taskbar: `bubble`, `dock`, `stack`, `starter`, `tuck`. Start and search: `launcher`, `start`. Beside the clock: `controls`, `island`, `notices`, `quick`, `tray`. Files: `desktop`, `explorer`. Windows: `overview`, `tiles`, `zones` |

## What the foundation lacks

The words are ahead of the program. This is how it is on 29/12/2026:

| | Today | Missing |
|---|---|---|
| **Skin** | A folder with a `skin.toml`, which says `format = 2` | A way to say "widget" or "shell", and which part of Windows it stands in for. The control panel could then sort them, and offer one Start menu in place of another |
| **Pack** | A folder of skins. `pack.toml` has a name and an author | A format number and a version |
| **Theme** | Colours by name and a wallpaper, see [themes](SKIN-SETTINGS.md#themes) | Skins that it switches on, icons, fonts, behaviour such as movement, and a format number |
| **Sharing** | Copy a folder to the right place | One file to pass on, and one step to add it |
| **Chrome and other programs** | Only File Explorer, by a window of our own that opens in its place | A way in. We put no code into other programs, see the [brief](../BRIEF.md#what-windows-does-not-allow), so each program needs a route that it offers itself. None has been looked into |

What must stay true when these are built:

- **A theme from a stranger is safe.** It gives no permission. Each skin in it asks for what it may do, like any other.
- **A theme can be taken off again**, and everything is as it was before.
- **Parts can be swapped alone.** Somebody can take a theme and use another Start menu with it.
- **What people have made keeps working.** That is what the format numbers are for.
