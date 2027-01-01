# Help

What to do when something is not as you expect, and answers to questions that people ask. How everything works from day to day is in [everyday use](GUIDE.md).

**First of all, one trick helps with most of it:** double-click `reshell.exe` again, or click Reshell's icon beside the clock. The control panel opens, also when every skin is broken.

| Windows | Skins | Reshell itself |
|---|---|---|
| [The taskbar is gone](#the-taskbar-is-gone) | [A skin does not show](#a-skin-does-not-show) | [Windows or a virus scanner warns](#windows-or-a-virus-scanner-warns) |
| [The icons on the desktop are gone](#the-icons-on-the-desktop-are-gone) | [A part of a skin stays empty](#a-part-of-a-skin-stays-empty) | [It does not start, or it ended by itself](#it-does-not-start-or-it-ended-by-itself) |
| [The Windows key or Alt+Tab](#the-windows-key-or-alttab) | [I gave the wrong answer](#i-gave-the-wrong-answer) | [Start afresh](#start-afresh) |
| [Folders open in the wrong window](#folders-open-in-the-wrong-window) | [There is a mistake in a skin](#there-is-a-mistake-in-a-skin) | [Report a problem](#report-a-problem) |
| [Games and full screen](#games-and-full-screen) | [The shortcut does nothing](#the-shortcut-does-nothing) | [Questions](#questions) |
| [Several screens](#several-screens) | [It has no glass, or nothing moves](#it-has-no-glass-or-nothing-moves) | |
| [Reshell's bars are gone](#reshells-bars-are-gone) | | |

## The taskbar is gone

**Press Ctrl and Esc.** The taskbar comes out with Windows' own Start, also while Reshell runs. To get it back for good, any one of these is enough:

1. Hold Shift, right-click a bar of Reshell, and choose "Show the Windows taskbar".
2. Double-click `restore-taskbar.cmd` in the folder of Reshell. It works without Reshell.
3. Open Windows Settings, Personalisation, Taskbar, Taskbar behaviours, and untick "Automatically hide the taskbar". This works also when the folder of Reshell is gone.

If it comes back after the next sign-in and goes again, "Hide the Windows taskbar" in the settings of Reshell is still on. More: [giving the taskbar back](TASKBAR-RECOVERY.md).

## Reshell's bars are gone

- **Is something full screen on that screen?** Bars and panels leave while a game or a video fills it, and come back after.
- **Does the bar slide away by itself?** `tuck` does. Move the mouse to the edge of the screen.
- **Does Reshell run?** Look for its icon beside the clock, also behind the small arrow. If it is not there, double-click `reshell.exe`.
- **Has another program hidden them?** An assistant that uses the mouse can do that. Double-click `reshell.exe` again, or press the Windows key if you gave it to Reshell.
- **Are they switched off?** Open the control panel. "Home" says what is on.
- **Are they somewhere you cannot reach?** Open the page of the skin and click "Put it back".

## The icons on the desktop are gone

Right-click an empty place of the desktop, then View, then "Show desktop icons". Or switch off "Hide the icons on the desktop" in the settings of Reshell. No file has been moved: they are all in your folder Desktop.

## The Windows key or Alt+Tab

| What happens | Why, and what to do |
|---|---|
| The Windows key opens Windows' own Start | "Windows key" in the settings is off, or the skin `start` is. Or a program that runs as administrator is in front: Windows shows us no keys then |
| The Windows key opens Reshell's Start, and you want the other one | Switch "Windows key" off in the settings. For once, press Ctrl and Esc |
| Alt+Tab is Windows' own | "Alt + Tab" in the settings is off, or the skin `overview` is. Over a full-screen window Windows' own opens on purpose |

When Reshell ends in any way, both keys work as Windows made them. Nothing is left to repair.

## Folders open in the wrong window

"Open folders in Reshell" in the settings decides it. The skin `explorer` has to be on and allowed as well. The Recycle Bin, the Control Panel, a phone and a ZIP file always open in Windows Explorer.

## Games and full screen

- **Panels go away on that screen** while a program fills it, and stay on the others.
- **Does a bar of Reshell stay over your game?** Then the game is in a window that does not fill the whole screen. Look for "borderless" or "full screen" in the settings of the game.
- **Cheat protection.** Reshell puts no code into other programs and does not read them. This is a rule of the project. Nobody but the maker of a game can promise how its protection behaves, though.
- For the least risk, quit Reshell while you play. The taskbar comes back by itself.

What was tried with games so far is in [what is tested](TESTED.md).

## Several screens

- Bars and widgets stand on the main screen, unless a skin says otherwise. Drag a bar to another screen, and it stays there.
- **A bar on every screen** is one word in a skin: `screens = "all"`. There is a [recipe](RECIPES.md#a-bar-on-every-screen).
- Which screen is the main one is set in Windows Settings, System, Display.
- Is a widget on a screen that is not connected? "Put it back" on its page brings it home.

## A skin does not show

Open its page in the control panel. What is wrong stands at the top.

| It says | What to do |
|---|---|
| "1 mistake" and a line | [There is a mistake in the skin](#there-is-a-mistake-in-a-skin) |
| "Its bar at the bottom stands in row 2...", beside "On screen" | The edge is full. Switch off another bar, or drag one to another edge |
| "A source does not answer" | See [a part stays empty](#a-part-of-a-skin-stays-empty) |
| Nothing is wrong there | See the list below |

- **It opens with a click.** `launcher`, `start`, `quick` and others are only a word on the bar, until you click it.
- **It lies below your windows.** Widgets do. Press the Windows key and D to see the desktop.
- **It has nothing to show.** `player` waits for a song, `island` for something that happens.
- **It asks for something.** Look for "It wants to" and "Fill in" on its page.
- **Twelve are on already.** That is the most. Switch one off.

A new skin that you made yourself is not in the list? The file has to be called `skin.toml`, in a folder of its own inside `skins`.

## A part of a skin stays empty

A source gives a skin its data, such as the weather. When it says nothing:

1. **Have you allowed it?** Look under "It wants to" on the page of the skin. Until you say yes, the source waits.
2. **Does it want an answer?** The weather needs to know where you are. Fill it in under "Fill in".
3. **Read what the page says.** The reason stands there, such as "no connection" or "no such counter".
4. **Notifications** can be switched off for all programs in Windows: Settings, Privacy and security, Notifications.
5. **What you have copied:** the history has to be on in Windows Settings, System, Clipboard. What you pinned with the Windows key and V is not marked as pinned in a skin: Windows tells nobody.
6. **At work or at school** a proxy can stand between you and the internet. Switch on "Use the proxy of Windows" in the settings. Version 0.2.1 does not have that yet.

When a source fails, the last good answer mostly stays, and it tries again by itself. A ping and the sound show nothing while they fail, because an old value would look like a new one. A [helper](HELPERS.md) that has failed five times in a row waits until you press "Allow" again on the page of the skin.

## I gave the wrong answer

Open the page of the skin in the control panel. Each answer is under "It wants to", with "Allow" and "Do not allow". Click the other one. It counts at once.

Closing the window with the question is a no. So is an answer that you never gave.

## There is a mistake in a skin

- **The last good version stays on the screen** while you mend the file. So nothing is lost, and nothing flickers.
- **The page of the skin names the line**, and says in words what is wrong there. "Open the file" on that page takes you to it.
- In a terminal, in the folder of Reshell: `.\reshell.exe --check my-skin`. It shows nothing on the screen and says the same.
- Did you change a skin that comes with Reshell? Take the ZIP file of your version, and copy its folder of that skin over yours. Next time, click "Make a copy" first.

Common ones: a text without quotes, a name in `content` that has no `[part.…]`, and a path with single strokes in double quotes. Write paths in single quotes: `'C:\My folder'`.

## The shortcut does nothing

- "Shortcut" in the settings opens the first skin that can use one. Is `launcher` on, and was it on first? "Keys of its own..." on the page of a skin is for that skin alone.
- Another program can have the same keys. Then Reshell says so when you choose them. Choose others.

## It has no glass, or nothing moves

- **Glass** needs "Transparency effects" in Windows Settings, Personalisation, Colours. Windows also switches it off to save the battery.
- **Movement** needs "Animation effects" in Windows Settings, Accessibility, Visual effects. Reshell follows that on purpose, for people who do not want things to move.

## Windows or a virus scanner warns

Reshell is not signed yet. So Windows does not know who made it, and SmartScreen may stop the first start.

1. **Only take it from [the releases of the project](https://github.com/Jeremy8776/reshell/releases).** Nobody else hands it out.
2. **Check your download.** Beside the ZIP file is one that ends in `.sha256`, with a long number. In PowerShell, `Get-FileHash` and the name of your ZIP file has to show the same one.
3. If both are right and you trust it, the window of SmartScreen has "More info" and then "Run anyway".
4. Does a virus scanner take it away? [Tell us](https://github.com/Jeremy8776/reshell/issues) the name of the scanner and what it says. Please do not switch your scanner off for Reshell.

GitHub builds the file from the source that everybody can read. See the [code signing policy](CODE-SIGNING-POLICY.md).

## It does not start, or it ended by itself

- **"Reshell does not find its folder "skins""**: you have started it from inside the ZIP file. Extract the whole file first, then start it from there.
- **Nothing happens at a double-click:** double-click it once more. If Reshell runs, its control panel opens now. If still nothing comes, it did not start: look for a message of Windows or of your virus scanner, and for `crash.txt` in `%LOCALAPPDATA%\Reshell`.
- **It ended by itself:** start it again. What happened is in `crash.txt`. Please send us [a report](#report-a-problem).
- **It started without your skins:** Reshell crashed twice within five minutes, so it left them off. The control panel shows them. Switch them on one by one until you know which one it was. `reshell --safe` starts it like that when you want it.
- **It still ends at each start:** move `settings.toml` out of `%LOCALAPPDATA%\Reshell`. Then it starts with only the skin `starter`, and you can switch your skins on one by one until you know which one it was.

## Start afresh

**Only the skins and settings:** quit Reshell, then delete `settings.toml` in `%LOCALAPPDATA%\Reshell`. Your answers, tasks and layouts stay.

**Everything:**

1. In the settings switch off "Hide the Windows taskbar", "Hide the icons on the desktop", "Start with Windows" and "Open skins with a double-click".
2. Quit Reshell, with "Quit" at the end of the settings.
3. Delete the folder `%LOCALAPPDATA%\Reshell`.

**This takes your tasks and notes, your layouts and what you have connected as well.** Your [helpers](HELPERS.md) lie there too, in `helpers`, and the files that an update has put aside for you, in `replaced`. Copy what you want to keep first, such as `items.toml` and `helpers`, and put it back after.

Your other skins and themes are not in there. They are in the folder of Reshell, in `skins` and `themes`. To remove Reshell from the computer, see [install](INSTALL.md).

## Report a problem

[Write to us on GitHub](https://github.com/Jeremy8776/reshell/issues/new/choose). A good report has:

- What you did, what you expected, and what happened.
- The version of Reshell. It is under "Version" in the settings.
- The skin, and whether it is one of ours or your own. A small file that shows the problem helps most.
- How many screens you have, and their scale in Windows Settings, System, Display.
- `crash.txt` from `%LOCALAPPDATA%\Reshell`, if there is one. It has the last five sudden ends. It holds no names of yours, no titles of windows and no texts, but read it before you send it.

Look at your pictures before you add them: they can show names and messages. **Never send `answers.toml`, `connections.toml` or the address of a calendar.**

Is it a way for a skin to do something that nobody has allowed? Then do not write it there. Use the [private way](../SECURITY.md).

## Questions

### Does Reshell send anything about me?

No. It has no telemetry, no account, and no server of its own. It goes online only for what you have allowed: to look for new versions, for the web addresses of a skin, for your calendars, and for another computer that you open. The whole list is in [privacy](CODE-SIGNING-POLICY.md#privacy).

### Can a skin read my files, or steal something?

Not without your yes, and not much then either. A skin is a text file, and it cannot bring programs with it. A script in it reaches no files, no programs and no internet by itself. What a skin sees
of your computer never goes along with a question to the web. Before you install a skin from somebody else, Reshell shows what it will ask for.

### Does it change Windows?

Only what you switch on, and hiding the taskbar and the icons is undone when Reshell ends. It puts no code into Explorer or any other program, and it replaces no file of Windows. The Windows desktop goes on running below.

### Does it slow my computer down?

It does work when something changes: a second, a song, the mouse on a button. When nothing changes it does nothing. `Task Manager` shows what it takes on yours.

### Which Windows does it need?

Windows 11, 64 bit. It is made for that and tried on nothing older.

### Can I use it beside the Windows taskbar?

Yes. That is how it starts. Hiding the taskbar is a choice, and it is off until you switch it on.

### Can I use it together with Rainmeter, or bring my skins?

They do not know of each other, so both can run. Skins of Rainmeter do not run in Reshell, but [from Rainmeter](FROM-RAINMETER.md) shows how each piece is written here.

### Will an update delete my skins?

No. It replaces only the skins that come with Reshell. What you copied or made stays, and an [old version of a skin that you changed](INSTALL.md#update) is kept.

### What does it cost?

Nothing. It is free, also at work, and its source is open: MIT or Apache-2.0, as you like.
