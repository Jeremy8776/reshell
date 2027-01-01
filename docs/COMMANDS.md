# Tell Reshell what to do from outside

A script, a macro key or an assistant can open a panel, switch a skin on or off, and change the layout or the theme. It tells the Reshell that is running:

```
reshell --do "open launcher"
```

That is all that it can do. A command never allows a skin something, answers a question, starts a program, presses a button or reads what is on your screen.

## The commands

| Command | What it does |
|---|---|
| `open launcher` | Opens the panel that the shortcut or the Windows key opens in this skin, or its only one |
| `open bubble.today` | Opens this panel of this skin |
| `close bubble.today` | Closes it. A skin alone works here as well |
| `toggle bubble.today` | Opens it, or closes it when it is open |
| `switch on dock` | Switches a skin on. It asks for what it may do as ever |
| `switch off dock` | Switches it off |
| `layout Work` | Turns everything to this layout, with its sound and brightness, but opens and closes no programs |
| `theme obsidian` | Gives all skins this theme |
| `theme none` | Each skin has its own colours again |

- **Names.** A skin is called like its folder, one in a pack like `neon/clock`. What the skin calls itself works too, such as "Quick settings". Capitals do not count.
  When a name can mean several, nothing happens, and the answer names them. Two skins with the same name in different places are told apart by their whole folder, such as `switch on C:\skins\dock`.
- **A panel opens only while its skin is on**, on the screen with the mouse if it can be there, as with the shortcut.
- **Some panels stay closed.** When a skin starts a program or changes something on the computer as a panel opens or closes, or by itself while it is open, only a person can open it.
- **A [helper](HELPERS.md) that you have allowed** runs while a panel that shows it is open, also when a command opened that panel.
- A command has at most 200 letters. Ten can come at once, and five a second after that.

## What it says

The answer is one sentence, such as `dock is on.` What went wrong is on the error output, and the exit code says which kind it was:

| Exit code | Meaning |
|---|---|
| 0 | It is done |
| 1 | It could not be done, such as a skin that is not there, or too many commands at once |
| 2 | There is a mistake in the command |
| 3 | Reshell is not running, or does not answer |

A layout with a skin that is gone still turns on, with exit code 0. The answer then has a line about that skin, and one when programs of the layout were left alone.

## What there is

```
reshell --list
reshell --list --json
```

This names all skins with their panels, your layouts and the themes for all skins. It works without a Reshell that runs, and then says which skins the settings have as on. As long as you have never switched a skin that is none, although a start then shows `starter`. With `--json`:

```json
{
  "running": true,
  "skins": [
    {"id": "dock", "name": "Dock", "on": true, "broken": false, "panels": ["dock", "look"], "file": "C:\\Reshell\\skins\\dock\\skin.toml"}
  ],
  "layouts": [
    {"id": "Work", "name": "Work", "now": true}
  ],
  "themes": [
    {"id": "obsidian", "name": "Obsidian", "now": false}
  ]
}
```

Use the `id` in a command. `broken` is true for a skin with mistakes, and `reshell --check` names them. Later versions can add more, so pass over what you do not know.

## Examples

Write the whole path of `reshell.exe` if its folder is not in your `PATH`.

**PowerShell**, a dark theme in the evening:

```powershell
$reshell = "C:\Reshell\reshell.exe"
$theme = if ((Get-Date).Hour -ge 19) { "obsidian" } else { "paper" }
& $reshell --do "theme $theme"
if ($LASTEXITCODE -ne 0) { Write-Warning "The theme stays as it is." }
```

All skins that are on:

```powershell
(& $reshell --list --json | Out-String | ConvertFrom-Json).skins | Where-Object on | ForEach-Object id
```

**AutoHotkey** 2, with F13 of a macro pad:

```autohotkey
F13::Run('"C:\Reshell\reshell.exe" --do "toggle launcher"', , "Hide")
F14::Run('"C:\Reshell\reshell.exe" --do "layout Work"', , "Hide")
```

**An assistant** that can run programs. Tell it this, and allow only these two:

```
To change my desktop, run: reshell --list --json   to see what there is,
and then: reshell --do "<command>"   with one of: open <skin>.<panel>, close <skin>.<panel>,
toggle <skin>.<panel>, switch on <skin>, switch off <skin>, layout <name>, theme <id>, theme none.
Exit code 0 means that it is done. Otherwise read the error output, and do not try the same again.
```

To let an assistant ask you something, see [questions](ASK.md).

## Who can do this

Any program that runs as you, with the same rights as Reshell. Such a program could also move your mouse, so this gives it nothing new.

- A program of another person, or one that runs as administrator while Reshell does not, is refused. Windows itself keeps programs with fewer rights away.
- Nothing listens on the network, and nothing leaves the computer.
- A second Reshell with its own `RESHELL_HOME` has its own commands: set the same folder for `reshell --do`.
