# Hiding the taskbar and giving it back

Designed on 26/12/2026, before any code that hides something.

## Get it back now

Any one of these is enough. They are in order of convenience.

1. **Press Ctrl and Esc.** Windows' own Start opens and the taskbar slides out, also while Reshell is running. The Windows
   key does the same, unless you gave it to Reshell. Then the `start` skin has a button "Windows Start" for it too.
2. **Right-click the bar, then "Show the Windows taskbar".** This also switches the setting off.
3. **Double-click `restore-taskbar.cmd`** in this folder. It uses only parts of Windows, so it works when
   `reshell.exe` is gone. `target\debug\reshell.exe --restore` does the same, and also stops the next start
   from hiding the taskbar again. To take Reshell off the computer, use `--remove`, see [remove](INSTALL.md#remove).
4. **Windows Settings, Personalisation, Taskbar, Taskbar behaviours: untick "Automatically hide the
   taskbar".** This needs nothing of ours, so it works when the whole folder is gone.

If Reshell starts with Windows, it hides the taskbar again after the next sign-in, unless its own setting is off. Number 2 and `--restore`
switch that setting off. So do number 3 and 4 while Reshell runs. To keep Reshell from starting at all: Windows Settings, Apps,
Startup, and switch it off there.

## The rule

> Only put the taskbar into a state that Windows itself can undo. Everything else we do must end by itself
> when our program ends.

Most programs hide the taskbar by hiding its window. Windows has no button that undoes that. If the program
and its watchdog are stopped together, as Defender did with Smooth, the person has no taskbar.

Reshell does not hide that window, move it, or change it in any other way. It does four things:

| What | How | When our program ends in any way |
|---|---|---|
| The taskbar leaves the screen | Windows' own "automatically hide" setting, through the documented `SHAppBarMessage` | Stays on. The taskbar still comes out at the screen edge and with Ctrl and Esc |
| It does not slide out by accident | A thin, invisible window of ours lies along that edge and catches the mouse | Windows removes it, so the edge works again |
| No program brings it out | Windows' own setting "Show flashing on taskbar apps" is switched off meanwhile. Otherwise the taskbar comes out over our bars whenever a program asks for attention | Stays off. The taskbar works as ever, only without flashing buttons |
| The bar keeps its room | An application bar registered with Windows | Windows gives the room back at once |

The thin window has to lie above the taskbar. Explorer lifts the taskbar above everything about a second after hiding began, and may do so again.
Windows then says that the order of the windows has changed (`EVENT_OBJECT_REORDER` of the desktop). Reshell listens to that from Explorer alone and only while it
hides the taskbar, and lifts its own window again. This is a subscription like the ones for new windows: nothing of ours runs in other programs.

The room does not depend on hiding: a bar that asks for it has it beside the taskbar too. That needs no guard and no note,
because Windows takes it back by itself (tried on 27/12/2026: after quitting, and after an end by force).

So the worst case is a taskbar that hides itself and does not flash. There is no moment without one.

## Putting the settings back

What is left is the two settings. Four layers look after them, and what is said here about the setting goes for both. Each works without the ones before it.

1. **Reshell gives it back** when it quits, fails, or the session ends.
2. **A guard gives it back** when Reshell crashes or is ended by force. The guard is a second process that
   sleeps on a pipe. Windows closes the pipe when Reshell is gone, whatever the reason. Nothing is hidden
   until the guard reports that it is waiting. If the guard stops, a new one is started; if that fails, the
   taskbar is given back. The guard is started by a process in between, which ends at once. So "End process tree" on Reshell
   does not reach it. When Explorer is away, it tries for ten minutes, and lets a new Reshell start meanwhile.
3. **The next start gives it back.** Before the setting is changed, a note is written to disk. A start that
   finds a note knows that the setting was ours, and does not mistake it for the person's own choice.
4. **The person gives it back** with number 3 or 4 of the list at the top.

The note also says what the flashing was before: on, off, or never set, which is on. Three rules go with it:

- Someone who had it off keeps it off. Someone who switches it on while Reshell hides the taskbar has decided that, so Reshell leaves it on,
  also when Explorer restarts. The next time that Reshell hides the taskbar, it is switched off again.
- The note is written once and keeps the first answer, so that "off" is never taken for the person's own choice after a crash.
- It is only touched together with automatic hiding. Whoever has the taskbar hidden by their own choice keeps the flashing too.

`restore-taskbar.cmd` reads the note as well, in the usual folder or in that of `RESHELL_HOME`. When everything of ours is gone, tick "Show flashing on
taskbar apps" in Windows Settings, Personalisation, Taskbar, Taskbar behaviours.

Windows keeps the setting in the registry, as `TaskbarFlashing` under `HKCU\Software\Microsoft\Windows\CurrentVersion\Explorer\Advanced`: 0 is off, 1 is on,
and nothing there is on. The taskbar follows at once when it hears `WM_SETTINGCHANGE` with "TraySettings". That is not in Microsoft's documentation. The names are in
Windows' own `Taskbar.dll` and Settings of build 26300. If a later Windows drops them, only this protection is lost.

Windows still tells other programs who asks for attention, so skins can show it with `item.attention`. The `dock`, `starter` and `tuck` skins do.

## When Explorer hangs

Everything about the taskbar is a question to Explorer, and a hung Explorer does not answer. So all of it happens on one
thread (`keeper.rs`), and the rest of Reshell never waits for it without an end:

- An order gets 0.3 seconds. Explorer usually needs a few thousandths of one. After that Reshell goes on, the panels stay where
  they are, and the answer comes later as news. While one order is late, the next ones are not waited for at all.
- At the start and when quitting it is 3 seconds. If Explorer has still not answered when Reshell ends, the guard goes on.
- When giving the taskbar back fails, the guard stays, so it goes on trying once Reshell has ended.
- At the end of the session it is 4 seconds, because Windows ends every program after 5.
- While it waits, Reshell still answers what Explorer asks its windows. Otherwise both could wait for each other.

## Other rules

- One copy of Reshell at a time hides the taskbar. The right to it (a lock of Windows, `Reshell.Taskbar`) is taken before the
  guard is started, and given up once the taskbar is back. Giving back never needs it: a guard, a new start or `--restore` does
  it in any case. A copy that finds the taskbar given back by someone else stops hiding, as it always did.
- Off by default. The switch is in Reshell's menu, the settings of its control panel and its own `settings.toml`. A skin has no such
  setting: writing one there is an error like any other unknown name.
- If the taskbar already hides itself when Reshell starts, that is the person's choice. Reshell changes
  nothing and gives nothing back.
- If someone switches automatic hiding off while Reshell runs, that is a decision. Reshell stops hiding and
  switches its own setting off. It never fights over it.
- If Explorer restarts, Reshell hides the new taskbar and reserves its room again.
- The popup with the icons beside the clock needs a stand-in for the taskbar for about a second (see
  [decisions](DECISIONS.md#icons-beside-the-clock)). It is not one of the things above that are given back: Windows removes
  it when Reshell ends. It passes everything on, is never made without a real taskbar, and ends when the real one goes. The
  code for hiding and giving back does not take it for the taskbar.
- No scheduled task and no service. A startup entry only when the person switches it on. Otherwise nothing of ours runs after a
  restart of the PC until it is started by hand. See [below](#starting-with-windows).
- One hook for the Windows key and one for Alt+Tab, each only while its setting is on. See below, and [WINDOWS.md](WINDOWS.md#3-alttab).

## Starting with Windows

Off by default, with a button in the settings of the control panel. The code is in `crates/reshell/src/startup.rs`. A skin has no such
setting, and the order `startup` can only come from the control panel.

It is one line named `Reshell` in `HKCU\Software\Microsoft\Windows\CurrentVersion\Run`: the path of `reshell.exe` with `--sign-in`.
It belongs to one person's account, needs no administrator, and Windows shows it in Settings, Apps, Startup and in Task Manager.

- **The line is the setting.** `settings.toml` says nothing about it, so the two can never disagree.
- **What the person says in Windows holds.** Windows writes that decision beside the list (`Explorer\StartupApproved\Run`). Reshell
  reads it and never writes it. The settings then say that it is off in Windows, and their button opens that page of Windows Settings.
- **`reshell.exe` deleted:** Windows passes over a line to a file that is gone. Nothing starts, and the taskbar is as Windows has it.
- **`reshell.exe` moved:** the next start by hand sees that the old file is gone and writes the new path. While the old file is still there, nothing
  changes by itself. The settings name it and offer "Start this one instead".
- **A copy with its own `RESHELL_HOME`** neither reads nor writes the line, and has no button.
- **Signed in before the taskbar is there:** Reshell shows its panels and waits without a message. It hides the taskbar, or repairs what a power cut
  has left, once Explorer says that there is one. It also looks by itself after 2 seconds, in case that came before it could hear it. Its
  icon beside the clock is tried again for a minute.
- `--sign-in` opens no control panel, also when all skins are off, and does nothing when Reshell runs already. What keeps it from starting is
  said in a message, because there is no terminal.
- **No terminal window**, because `reshell.manifest` asks Windows for none unless Reshell is started from one. Windows before 11 24H2 does not know
  that, so there a window may flash up.

The rule at the top holds as before: a guard is waiting before anything is hidden, and signing out gives the taskbar back.

The tests use a registry in a file of their own (`RegLoadAppKeyW`), so they never touch the real one. Programs started from the Claude
desktop app may see a private copy of the registry. So start Reshell from Explorer to try the button, and look at the entry in Windows
Settings or Task Manager.

### Tried on 28/12/2026

By a script on Jeremy's PC, on separate copies with their own `RESHELL_HOME`, started by a program that has no terminal, as Explorer has none:

| Case | Result |
|---|---|
| A start as with a double click | No terminal |
| `--sign-in` with two skins on | The same two skins, no terminal, no control panel, no message |
| `--sign-in` while that copy runs | Ends in 0.02 s, nothing changes |
| A start by hand while that copy runs | The control panel opens |
| `--sign-in` with all skins off | Runs and shows nothing |
| `--sign-in` when no skin can be found | A message says so, and it ends after OK |
| The settings of a copy | "This is a copy with a settings folder of its own", and no button |
| The list of Windows and the taskbar | The same before and after |

The real button, on the same day with Jeremy's yes, by a script that ran outside the Claude app. It used the usual folder, the real list, and no skins:

| Case | Result |
|---|---|
| A start by hand | Writes nothing into the list |
| "Start with Windows" | The line is there, with the right path and `--sign-in`, and the settings say that it is on |
| Windows Settings, Apps, Startup | Shows "Reshell", switched on |
| Quitting | The line stays |
| That very line, started as it stands in the list | Reshell runs, without a terminal, a control panel or a message |
| The same line while Reshell runs | Ends by itself |
| "Do not start with Windows" | The line is gone, and the settings say that it is off |
| The list, the taskbar and Reshell's own files | The same before and after |

A page of Windows Settings that is already open still shows Reshell after the line has gone. Opened anew, it does not.

### Not tried yet

These need signing out, or a switch in Windows Settings, so they wait for Jeremy:

- Signing out and in: the same skins, without a terminal and without the control panel. The same with a hidden taskbar and the Windows key.
- Switching it off in Windows: the control panel says so, and Reshell does not start.

## The icons on the desktop

Off by default, with a switch in the settings of the control panel and `hide_desktop_icons` in `settings.toml`. A skin has no such setting. It is for whoever shows the
files of the desktop with a skin, such as `desktop`. The rule is the same: only a state that Windows itself can undo.

**Icons gone? Right-click the desktop, View, "Show desktop icons".** That needs nothing of ours. `restore-taskbar.cmd` and `--restore` give them back as well,
when Reshell's note says that it has hidden them.

- **One documented call.** Reshell asks Explorer for the view of the desktop (`IShellWindows::FindWindowSW`, then `IFolderView2`) and sets its flag "no icons"
  (`FWF_NOICONS`). Explorer then does what its own menu does: it takes the list of icons away, takes the tick off "Show desktop icons", and keeps that in its own settings. No window of
  Explorer is touched by us, and no file.
- **The same layers as for the taskbar**: Reshell gives them back when it quits, a guard after a crash or an end by force, the next start by a note
  (`desktop-icons-are-hidden.txt`), and the person with the menu. Taskbar and icons have a guard each, and every guard looks after both notes.
- **A thread of its own** (`crates/taskbar/src/icons/keeper.rs`). Nothing on the screen has to wait for the icons, so only quitting does, for 3 seconds at most.
- Without a desktop, such as shortly after signing in, it waits and looks again each second, without a message. That goes for hiding them and for giving back what a power cut has left.
- Icons that are hidden already are the person's choice: Reshell changes nothing and gives nothing back.
- When somebody switches them on in Windows' menu, that is a decision too, and Reshell's setting goes off. Windows does not always say so, so Reshell notices it with the next change of
  settings or screens, or when the control panel opens.
- One copy of Reshell at a time hides them (`Reshell.DesktopIcons`).

Tested with a stand-in: 16 cases with real processes, in `crates/taskbar/tests/desktop_icons.rs`. Then on 28/12/2026 on Jeremy's PC with the real desktop, by a script:

| Case | Result |
|---|---|
| "Hide them" in the control panel | Hidden after 0.5 s. "Show desktop icons" in Windows' menu has lost its tick |
| "Show them" | Back at once, with the tick |
| Reshell ended by force | Back in 0.1 s, by the guard. No process and no note left |
| A start with the setting on, then quitting | Hidden, then back |
| `--restore` while Reshell runs | Back, and the setting is off |
| Reshell and its guard ended together | They stay hidden. `restore-taskbar.cmd` brings them back |
| Explorer restarted while Reshell runs | Hidden from the first moment, because Explorer keeps it. Back after quitting |

That desktop had no files on it. So the list of icons was seen to go and come by what Windows says about its window, not by eye. Not tried: a click on "Show desktop icons" in Windows'
menu while Reshell hides them, a real crash, and signing out.

## The Windows key

Off by default, with a switch in the settings of the control panel and `windows_key` in `settings.toml`. A skin only says
which panel the key opens. The rule is the same as for the taskbar: **there is never anything to give back.**

`RegisterHotKey` was tried first, on build 26300. It reports the key when it goes down, so also for Windows+E, and Start
opens anyway. So it takes a keyboard hook (`WH_KEYBOARD_LL`). It runs in our own process, on
a thread of its own. Nothing goes into other programs.

- **Every key goes on to Windows, always.** The hook swallows none. So combinations work as ever, and no key can get stuck.
- Start opens when the Windows key goes up and nothing else was pressed in between. So just before that, the hook sends one key
  that means nothing (0xE8), and Start stays shut. That is all there is to it.
- It does so only when the main loop has just said that a panel will open. It is asked as the key goes down, and
  the hook waits at most 0.1 seconds as it goes up. No answer, no panel, a full-screen game: Start opens as ever.
- While Windows' own Start or its search is in front, the main loop says no. So the key closes Start, as it does without us. It is known by its
  program, `StartMenuExperienceHost.exe` or `SearchHost.exe`.
- **When Reshell ends in any way**, Windows removes the hook with it, and the key is Windows' own.
- **When Reshell hangs**, there is no answer, so Start opens. When the thread of the hook hangs as well, Windows goes on without
  it after about 0.3 seconds for the press and again for the release.
- The hook looks at one thing: is this the Windows key or another one. No key is kept, counted or written anywhere.
- Windows can drop a hook that was too slow, and does not say so. It is set again each time the computer wakes.

`crates/winkey/tests/key.rs` tries this with real processes and stand-in keys that no keyboard has: closed, ended by force, hung,
and frozen with all threads. It sends keys, so it runs only when asked:
`$env:RESHELL_KEY_TEST=1; cargo test -p reshell-winkey --test key`.

Then on Jeremy's PC on 26/12/2026 with the real key, sent by a script, and a separate copy of Reshell:

| Case | Result |
|---|---|
| The key alone, four times | Our panel opens or closes within 0.02 s and has the keyboard. Start stays shut |
| Windows+R, and the key with one that means nothing | As ever. Our panel stays shut |
| Ctrl and Esc | Windows' own Start |
| Ctrl and Esc while the taskbar is hidden | Start and the taskbar came out 5 times of 5. In a try before that they did not, for no reason that was found. Later ten of ten by Jeremy's own hand |
| "Windows Start" in the panel while the taskbar is hidden | Start and the taskbar come out |
| Reshell frozen, or ended by force | The key opens Windows' own Start |
| The key while Windows' own Start is open, by Jeremy's hand on 27/12/2026 | Start closes, our panel stays shut. The next press opens our panel, with the keyboard |
| The key while "note" is typed in the search of Start, by a script on 27/12/2026, six times without Reshell and six with it | The same each time: the first press leaves the search open, the second closes it. So that is Windows' own way. Our panel stays shut. With nothing typed, one press closes Start |

Limits: while a program that runs as administrator is in front, Windows shows us no keys, so the key opens Windows' own Start. And
an unsigned program that hides the taskbar and has a keyboard hook is more likely to be stopped by Defender. Both the
taskbar and the key are safe then, as above.

## Tested on 26/12/2026

First with a stand-in for the taskbar: 21 cases with real processes, in `crates/taskbar/tests/recovery.rs`. They
run with `cargo test`. Besides quitting, crashing and an end by force, they play what is harder to bring about on a real PC: Explorer hangs
or is away, "End process tree", giving back fails, someone else switches hiding off, a second copy, a start before the taskbar is there, and the flashing in all its states. Then on Jeremy's PC with the real taskbar on three screens, Windows build 26300:

| Case | Result |
|---|---|
| Asked to close, or Ctrl+Break in the terminal | Taskbar and room are back at once |
| "Hide" and "Show" in the menu, three times | Asks first, then hides. Shows again in 0.6 s |
| Windows says that the session ends (message sent by hand) | Back before the message returns |
| Reshell ended by force | Room back in 0.02 s, taskbar in 0.6 s, by the guard |
| Guard ended by force | A new guard after 0.4 s. The taskbar stays hidden |
| Reshell and guard ended together, `reshell.exe` deleted | Room back. The taskbar comes out at the edge. Windows Settings switches hiding off for good |
| Next start after that, with hiding switched off | Reshell puts the setting back by itself |
| Explorer restarted while Reshell runs | Hidden again, with room, within 5 s |
| Reshell ended while Explorer is away | Back 0.8 s after Explorer returns |
| `restore-taskbar.cmd` with nothing of ours running | Taskbar and room are back in 0.7 s |
| `restore-taskbar.cmd`, `--restore` or Windows Settings while Reshell runs | Reshell accepts it and switches its own setting off |
| Windows key while hidden | Taskbar out, and in again. The edge stays quiet afterwards |
| A skin that changes edge, size or screens while hiding | The right room on each screen each time |

Again on the same day with the finished panel engine: hidden 0.1 s after the start, with room for the starter bar and
for the dock. Back in 0.6 s or less after quitting and in 0.1 s after an end by force, with no process and no note left.

With the icons beside the clock, on the same day: hidden, popup opened, all programs asked, a menu opened by a right click,
then quit. The taskbar and its room were back as before.

Hiding costs nothing while idle: in 15 seconds the guard used no measurable processor time.

Not tested: a real quarantine by Defender (imitated by ending both processes and deleting the file), and a real
sign-out or power cut.

The thread of its own and the guard outside the process tree are newer than this table. Tried with them on 27/12/2026, with the
real taskbar on three screens:

| Case | Result |
|---|---|
| Hiding, with a bar that asks for room | Hidden in 0.1 s. After about 2 s maximised windows end 60 pixels above the edge on every screen |
| A second copy that wants to hide it too | Refused with a message. Nothing changes, and it leaves no note |
| Asked to close | Taskbar and room are back in 1.2 s |
| Ended with every process below it (`taskkill /T /F`) | Back in 1.5 s, by the guard. No process and no note left |
| Explorer ended and started again | Hidden again 3 s after the new taskbar came, with the right room on every screen |
| "Show the Windows taskbar" from the icon, by Jeremy's hand | Taskbar back in 0.5 s, the setting is off after 0.8 s, the bars stand beside the taskbar after 2 s |
| Only the `tuck` skin, whose bar asks for no room, and the mouse at the edge of each screen | The bar comes, the taskbar stays away. Before the thin window was lifted again, the bar stayed away on all three screens and the taskbar came out on the main one |
| A window asks for attention, twice | The taskbar stays away, and the dock marks the window with a red dot |
| "Show flashing on taskbar apps" meanwhile | Off. After quitting, and after an end by force, it is as it was before, and so are the taskbar and its room, within 3.3 s |
| A real game in full screen, Minecraft 26.2 on the main screen, borderless and exclusive, by a script | Our bar and the thin window go away on that screen, and stay on the others. After Alt+Tab the bar is back within about 1 s, after quitting the game in under 1 s |
| The Windows key in that game | Windows' own Start and the taskbar come out, our panel stays shut. The next press closes Start |
| Reshell closed after the game | Ended in 3 s. Taskbar and room are back, no note left |
| The Minecraft launcher starts behind other windows and asks for attention, with the flashing really off | The taskbar stays away. When the real setting had stayed on, see the known limits, it came out within 0.2 s |
| The same game with the taskbar showing | The same for our bar, the key and our panel. After closing Reshell the room is back at once |

**Whether a monitor goes black:** with the taskbar showing, none did. Jeremy watched on 27/12/2026. With the taskbar hidden it is not known: nobody watched,
and a script cannot see what a monitor shows. The pictures that Windows and the game made then were never all black.

Before Reshell switched the flashing off, a window that asked for attention brought the hidden taskbar out over our bars, and it stayed there until the window was
looked at or closed. Stopping the flashing with `FlashWindowEx` or `FlashWindow(false)`, setting automatic hiding again and `ABM_ACTIVATE` did not
send it back.

For such tries: when Explorer is ended by force, Windows may not start it again. Never start it from a terminal or a
script of another program then, because it hands the variables of that program on to everything that is started from it. Use Task Manager,
or `Win32_Process.Create` of WMI.

## Known limits

- After hiding begins, the taskbar can stay on the screen for up to 5 seconds before it slides away. Windows says at once that it hides itself. Why
  it waits is not known.
- Do not start Reshell from inside an app that Windows keeps in a package of its own, such as the Claude app. Windows then gives it a private copy of
  the registry, so "Show flashing on taskbar apps" stays on for the real taskbar, and a program that asks for attention brings it out. Reshell cannot tell:
  it reads its own copy. Hiding, giving back and the room work as ever. Tried on 27/12/2026, once each way.
- If `cargo run` itself is ended by force, Windows ends the guard along with it. The taskbar still comes out
  at the edge, and the next start puts the setting back. Start `target\debug\reshell.exe` directly to avoid this.
- If everything of ours was ended and the setting was then switched off in Windows Settings, the note stays
  until the next start. Someone who switches automatic hiding on for themselves before that start will find it
  off again, once.
- Notifications are only within reach through Ctrl and Esc until the rest of step 5 brings them to the bar.
- If a bar of another program leaves the edge, Windows does not always say so. Then our room moves out to the edge only with the next
  change of the settings or the screens.
- The strip that keeps the taskbar from sliding out covers the lowest 2 pixels of each screen.
