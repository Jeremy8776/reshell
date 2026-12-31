# Your first widget

You make a widget from an empty file: a clock with the date, the load of the computer, and a button that counts your glasses of water.
You need Reshell and a text editor such as Notepad. You need not know how to program.

<p align="center">
  <img src="art/widget.png" alt="The widget after each of the four steps: a small clock, a large clock with the date, the same with a ring for the load, and the same with a button that counts glasses of water." width="100%">
</p>

1. [A clock on the desktop](#1-a-clock-on-the-desktop)
2. [Its look](#2-its-look)
3. [Something that changes](#3-something-that-changes)
4. [A button that does something](#4-a-button-that-does-something)
5. [Check it and share it](#5-check-it-and-share-it)

## Before you begin

- A **skin** is a folder with a file `skin.toml`. It is read by Reshell, so there is nothing to build or install.
- A **panel** is one shape on the screen. It holds **parts**, such as a text, a ring or a button.
- Each panel and part has a name that you make up. `content` lists the names of what is inside, in order.

## 1. A clock on the desktop

1. In the control panel, click "Add skins", then "Open the skins folder".
2. Make a new folder there and call it `my-widget`.
3. Put this text into a new file in it, and save that as `skin.toml`:

```toml
format = 2
name = "My widget"
kind = "widget"

[panel.card]
place = "free"
x = 60
y = 60
layer = "desktop"
drag = true
content = ["clock"]

[part.clock]
text = "{time:HH:mm}"
```

4. Go back to the control panel and switch "My widget" on.

There is a small clock at the top left of your desktop. Windows lie over it, so make them smaller if you do not see it. Drag it to where you want it.

> [!TIP]
> Notepad likes to call the file `skin.toml.txt`, and then Reshell does not find it. In "Save as", choose "All files" under "Save as type".

What you wrote:

| Line | Means |
|---|---|
| `format = 2` | The version of this format. It is always 2 |
| `place = "free"` | Anywhere, at `x` and `y`. A bar would have `"top"` or `"bottom"` |
| `layer = "desktop"` | Below all windows. `"top"` is above them |
| `drag = true` | The mouse can move it |
| `{time:HH:mm}` | A live value: Reshell puts the time there |

## 2. Its look

Leave the widget on, and change the file to this. Each time you save, it changes on the screen:

```toml
format = 2
name = "My widget"
kind = "widget"

[colors]
paper = "#1d2140"
ink = "#f3efe6"
warm = "#ffd166"

[panel.card]
place = "free"
x = 60
y = 60
layer = "desktop"
drag = true
width = 220
padding = 22
gap = 10
radius = 28
background = "paper"
text_color = "ink"
content = ["clock", "date"]

[part.clock]
text = "{time:HH:mm}"
text_size = 52
text_weight = 700

[part.date]
text = "{time:dddd d MMMM}"
color = "warm"
```

- `[colors]` gives colours a name, so you change each one in a single place.
- `padding` is the space inside, `gap` the space between the parts, and `radius` how round the corners are.
- The date is a new part. It shows because its name is in `content` too.

**Now make a mistake on purpose.** Write `raduis` in place of `radius` and save. The widget stays as it was, and a message says:

```text
[panel.card] has no setting "raduis". Did you mean "radius"?
```

You cannot break anything, so try things out. You can also click "Change its look" on the page of the widget, and use sliders and colour pickers. They write into this same file.

## 3. Something that changes

Add these parts at the end of the file:

```toml
[part.load]
type = "row"
gap = 8
content = ["ring", "percent"]

[part.ring]
type = "meter"
value = "cpu"
shape = "ring"
fill = "warm"
background = "#ffffff22"

[part.percent]
text = "{cpu}% busy"

[part.percent.when."cpu > 80"]
color = "#ff7a90"
```

Then put `load` into the panel: `content = ["clock", "date", "load"]`.

- A part with `type = "row"` holds others side by side. `"column"` puts them below each other.
- `when` changes something while a condition is true. Here the text turns red while the computer is very busy.
- Other values work in the same way: `{memory}`, `{volume}`, `{battery}` and [many more](SKIN-SETTINGS.md#live-values).

## 4. A button that does something

Any part can be a button. Add this at the end:

```toml
[part.water]
text = "{my.glasses} glasses of water"
padding = [8, 14]
radius = 14
background = "#ffffff18"
on.click = "run drink"
on.right_click = "run again"
when.hover = { background = "#ffffff30" }
when.pressed = { scale = 0.94 }
```

Many buttons need no script: `on.click = "toggle today"` opens a panel, for example. Counting does, and it is a short one. Save this beside
`skin.toml`, as `water.luau`:

```lua
function drink()
	my.glasses += 1
end

function again()
	my.glasses = 0
end
```

Three things are left to do in `skin.toml`:

1. At the top, below `kind`, say where the counting begins, and that it is there again after a restart:

```toml
remember = ["glasses"]

[my]
glasses = 0
```

2. In `[panel.card]`, name the script: `script = "water.luau"`.
3. In the same place, add the button: `content = ["clock", "date", "load", "water"]`.

A click counts one glass, and a right click begins again at 0. It shrinks a little while you press it, and Reshell makes the movement for you.

Does something not work? Compare it with the finished [skin.toml](art/widget/skin.toml) and [water.luau](art/widget/water.luau).

## 5. Check it and share it

Open a terminal in the folder of Reshell:

```powershell
.\reshell.exe --check my-widget
```

It names each mistake with its line, or says that there is none. To paint a picture of it, with made-up values:

```powershell
.\reshell.exe --render my-widget my-widget.png
```

To pass it on, open "For makers of skins" on its page and click "Make a package...". You get one `.reskin` file that others can install.
[How to submit it](SHARING.md#submit-it).

## Where to go from here

| You want | Look at |
|---|---|
| More small skins to copy | [Recipes](RECIPES.md) |
| Music, with its cover and buttons | [What is playing](SKIN-SETTINGS.md#what-is-playing-from--media), and the skin [player](../skins/player/skin.toml) |
| The weather, or anything else from the web | [Web](SKIN-SETTINGS.md#web-from--web), and the skin [weather](../skins/weather/skin.toml) |
| A calendar, tasks or notes | [Events, tasks and notes](SKIN-SETTINGS.md#events-tasks-and-notes-from--items), and the skin [tasks](../skins/tasks/skin.toml) |
| The files of a folder | [Files](SKIN-SETTINGS.md#files-from--folder), and the skin [files](../skins/files/skin.toml) |
| Load of the graphics card, disks or network | [Counters](SKIN-SETTINGS.md#counters-from--counter) |
| A widget to throw across the desktop | The skin [toss](../skins/toss/skin.toml) |
| A bar or a dock in place of a widget | `place = "bottom"`, and the skins [starter](../skins/starter/skin.toml) and [dock](../skins/dock/skin.toml) |
| A panel that a click opens | The skin [bubble](../skins/bubble/skin.toml) |
| To let people fill in a town or a key | [What the person fills in](SKIN-SETTINGS.md#what-the-person-fills-in-ask) |
| Sums, lists and timers | [Scripts](SCRIPTS.md) |
| To bring a skin over from Rainmeter | [From Rainmeter](FROM-RAINMETER.md) |

A skin that starts a program, sees files or goes online says so under `[permissions]`, and Reshell asks the person first.

**With an assistant.** Give it [skin settings](SKIN-SETTINGS.md), [scripts](SCRIPTS.md) and this page, and say what you want. Then run `--check` and hand it what that says.
