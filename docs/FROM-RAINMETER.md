# From Rainmeter

You have made skins for [Rainmeter](https://www.rainmeter.net) and want to make one here. This page says what each piece is called in Reshell, what is different on purpose, and what is missing.

Skins of Rainmeter do not run in Reshell, and nothing translates them by itself. But most small ones are quickly written again, often in fewer lines. Both programs can run at the same time.

- [The same clock in both](#the-same-clock-in-both)
- [The idea is another one](#the-idea-is-another-one)
- [Where each piece is](#the-files), as tables: [files](#the-files), [measures](#measures), [meters](#meters), [mouse actions](#mouse-actions), [bangs](#bangs), [settings of a skin](#settings-of-a-skin), [variables and sums](#variables-and-sums), [Lua](#lua), [packages](#packages)
- [Different on purpose](#different-on-purpose)
- [What is missing](#what-is-missing)

## The same clock in both

A dark box with the time and the date. In Rainmeter, as `Clock.ini`:

```ini
[Rainmeter]
Update=1000
AccurateText=1

[Variables]
Ink=255,255,255,255
Quiet=255,255,255,150

[MeasureTime]
Measure=Time
Format=%H:%M

[MeasureDate]
Measure=Time
Format=%A %#d %B

[MeterBox]
Meter=Shape
Shape=Rectangle 0,0,210,96,14 | Fill Color 20,22,28,215 | StrokeWidth 0

[MeterTime]
Meter=String
MeasureName=MeasureTime
X=105
Y=14
FontFace=Segoe UI
FontSize=30
FontColor=#Ink#
StringAlign=Center
AntiAlias=1

[MeterDate]
Meter=String
MeasureName=MeasureDate
X=105
Y=64
FontFace=Segoe UI
FontSize=10
FontColor=#Quiet#
StringAlign=Center
AntiAlias=1
```

In Reshell, as `skins/my-clock/skin.toml`:

```toml
format = 2
name = "My clock"
kind = "widget"

[colors]
paper = "#14161cd7"
ink = "#ffffff"
quiet = "#ffffff96"

[panel.box]
place = "free"
x = 40
y = 40
layer = "desktop"
drag = true
width = 210
padding = 14
gap = 2
radius = 14
background = "paper"
text_color = "ink"
content = ["time", "date"]

[part.time]
text = "{time:HH:mm}"
text_size = 40

[part.date]
text = "{time:dddd d MMMM}"
color = "quiet"
```

What you see in it:

- **There is no measure.** The value stands right in the text, in curly brackets.
- **There is no place for each line.** The box puts its parts below each other and gets as high as they need.
- **There is no `Update`.** Reshell knows that this text changes once a minute, and paints it then.
- **Its place is in the file.** When you drag it, Reshell remembers the new one beside the settings and leaves the file alone.
- Sizes of text are in pixels, not in points: 30 points are 40 pixels.

## The idea is another one

| Rainmeter | Reshell |
|---|---|
| A skin is one window | A skin has one or more **panels**, and they know of each other: a bar, and what opens from it |
| Measures fetch, meters show, both in the order of the file | **Parts** show values directly. Only what Reshell does not have by itself needs a **source** |
| Everything is worked out again at each `Update` | A part changes when its value does. Nothing changed means nothing is done |
| You move and hide meters with bangs | You say how a part looks in a **state**, such as `when.hover`, and Reshell moves it there and back |
| Places in pixels, `X=5R` | Rows, columns, grids and stacks that arrange what is in them |

## The files

| Rainmeter | Reshell |
|---|---|
| `Documents\Rainmeter\Skins\MyRoot\Clock\Clock.ini` | `skins\my-root\clock\skin.toml`, beside `reshell.exe`. The folder `my-root` is a [pack](SKIN-SETTINGS.md) |
| `[Section]` and `Key=Value` | [TOML](https://toml.io): `[part.time]` and `key = value`. Text is in quotes |
| `[Metadata]` | `name` and `about` in the skin, `author`, `version` and `licence` in `pack.toml` |
| Several `.ini` files in one folder | A folder for each skin |
| `@Resources` | No folder that skins share. Pictures lie beside `skin.toml`. Fonts can also lie in the folder `fonts` of a pack, for all its skins |
| `@Include` | None. For colours, a [theme](SKIN-SETTINGS.md#themes) goes over any number of skins. How a copy stays in step with the skin that it came from is in [bases](BASES.md) |
| Refresh | Save the file. The change moves in. A mistake keeps the last good version and names the line |
| The log | The page of the skin in the control panel, or `reshell.exe --check my-clock` |

## Measures

| Rainmeter | Reshell |
|---|---|
| `Time` | `{time:HH:mm}`, with [these codes](SKIN-SETTINGS.md#live-values) |
| `CPU`, `Memory` | `{cpu}`, `{memory}`, `{memory.used}`, or `value = "cpu"` in a meter |
| `UsageMonitor`, `PerfMon` | [`from = "counter"`](SKIN-SETTINGS.md#counters-from--counter), with any performance counter |
| `Net` | A counter: see [network speed](RECIPES.md#network-speed) |
| `FreeDiskSpace` | A counter for the free per cent: see [free room on the disks](RECIPES.md#free-room-on-the-disks). In the file window, `item.free` and `item.size` of a disk |
| `Power` | `{battery}`, `{battery.charging}`, `{power.plugged}`, `{power.mode}` |
| `NowPlaying`, `MediaKey` | [`from = "media"`](SKIN-SETTINGS.md#what-is-playing-from--media) with the cover, and `"media play"`, `"media next"`, `"media previous"`. It works with every player that Windows knows of |
| `WebParser` | [`from = "web"`](SKIN-SETTINGS.md#web-from--web). It reads JSON and picks by name, not with a regular expression. Each address needs a yes |
| `WebParser` on an RSS feed | [`read = "feed"`](SKIN-SETTINGS.md#news-read--feed), for RSS and Atom. The skin `news` shows it |
| `FileView`, `FolderInfo` | [`from = "folder"`](SKIN-SETTINGS.md#files-from--folder), with filters and groups. It shows the names, and never what is in the files |
| `RecycleManager` | The same source, with [the Recycle Bin](SKIN-SETTINGS.md#the-recycle-bin) |
| `DragDrop` | [Dragging files](SKIN-SETTINGS.md#dragging-files) into a list |
| `InputText` | A part with `type = "field"`, inside the skin |
| `Win7Audio` and others for the volume | `{volume}`, `{muted}`, and `value = "volume"` in a slider |
| `AudioLevel` | [`from = "sound"`](SKIN-SETTINGS.md#how-loud-it-is-from--sound), with 1 to 64 bands. The skin `sound` shows it |
| `Ping`, `Uptime` | [`from = "ping"`](SKIN-SETTINGS.md#whether-something-answers-from--ping), and `{uptime:span}` |
| `SysInfo` | Its most used ones: `{network}`, `{system.light}`, `{system.accent}`, `{language}`. A list with [`of = "screens"`](SKIN-SETTINGS.md#the-screens) for the screens |
| `WiFiStatus` | `{network}` for the name, `{network.kind}`, `{wifi}` for on or off. Not the strength |
| `Process` | `of = "apps"` has every window. For the number of processes there is the counter `\System\Processes` |
| `Calc` | Sums belong in a [script](SCRIPTS.md). Comparing needs none: `when."cpu > 80"` |
| `String` with `IfMatch` | `when.'my.name == "Bo"'` |
| `Loop`, `ActionTimer` | `on.timer`, `"wait 300"` in a list of actions, and `after(…)` in a script. For movement you need none of them |
| `Mouse` | `on.hover`, `on.leave`, `near`. A slider for pulling |
| `Script` | [`script = "clock.luau"`](SCRIPTS.md) in a panel |
| `Plugin` with a DLL | None, on purpose. For your own programs that hand over data there are helpers: see [helpers](HELPERS.md) |
| `RunCommand` | None. `"start notepad"` starts a program after a yes, and gets nothing back from it. See [helpers](HELPERS.md) |
| `CoreTemp`, `SpeedFan` | None. Windows has no counter for temperatures that works on every computer |
| `Registry`, `ResMon`, `WindowMessage`, `Quote` | None |

## Meters

| Rainmeter | Reshell |
|---|---|
| `String` | `text = "…"` |
| `Image`, `Bitmap` | `type = "image"`. Not a strip of frames in one picture |
| `Bar` | `type = "meter"` |
| `Roundline` | `type = "meter"` with `shape = "ring"`. For a hand, see [a clock with hands](RECIPES.md#a-clock-with-hands) |
| `Rotator` | `rotate = "{my.angle}"` on any part |
| `Shape` | `type = "shape"`: a box, a circle, or a figure of points. Any part also has `background`, `border` and `radius` |
| `Button` | Any part with `on.click`. How it looks is in `when.hover` and `when.pressed` |
| `Line`, `Histogram` | [`type = "graph"`](SKIN-SETTINGS.md#graph-graph), as a line, an area or bars |
| `SVG` | A [picture](SKIN-SETTINGS.md#picture-image) can be an `.svg` |
| `TextEdit` | `type = "field"` |
| A meter for each entry, such as `MeterFile1` to `MeterFile20` | **One** part, and a part of `type = "list"` that makes a copy for each entry |
| `Container` | `content` of a panel or a holder. What sticks out of a panel is cut off, unless it has `clip = false` |

| Option | Reshell |
|---|---|
| `X`, `Y`, `X=5R` | `direction`, `gap`, `padding` and `align` of what it is in. `x` and `y` move it from there |
| `FontFace`, `FontSize` | `font` at the top of the file or in a part, `text_size` in pixels |
| `FontColor=255,255,255,150` | `color = "#ffffff96"`, or a name from `[colors]` |
| `StringStyle=Bold` | `text_weight = 700`, or any other weight |
| `StringStyle=Italic`, `StringEffect=Shadow` | `italic = true`, `text_shadow`, and `text_outline` for a line around the [letters](SKIN-SETTINGS.md#how-letters-look) |
| `ClipString` | `wrap`, with `width` or `height` |
| `SolidColor`, `GradientAngle` | `background`, also with two colours from top to bottom |
| `Hidden` | `when` with another `content`, or `opacity = 0` with `mouse = false` |
| `MeterStyle` | Repeat it, or make one part and use it in a list |
| `ToolTipText` | `label` for screen readers, and [a tooltip](RECIPES.md#a-tooltip) of your own |
| `Angle` | `rotate`, in degrees |

## Mouse actions

| Rainmeter | Reshell |
|---|---|
| `LeftMouseUpAction` | `on.click` |
| `RightMouseUpAction`, `MiddleMouseUpAction` | `on.right_click`, `on.middle_click` |
| `MouseScrollUpAction`, `MouseScrollDownAction` | `on.scroll_up`, `on.scroll_down` |
| `MouseOverAction`, `MouseLeaveAction` | For the look, `when.hover`. To do something, `on.hover` and `on.leave` |
| `OnRefreshAction`, `OnCloseAction` | `on.open`, `on.close` of a panel. A script also runs once at the start |
| `OnChangeAction` | `on.change = { of = "cpu", do = "…" }` |
| `IfCondition`, `IfAboveAction` | `when."cpu > 80"` for the look |
| `["notepad"]` | `"start notepad"`, with the name in `programs` |

## Bangs

| Rainmeter | Reshell |
|---|---|
| `!SetVariable` | `my.name = …` in a script. For on and off, `"set loud"`, `"clear loud"`, `"flip loud"` |
| `!SetOption` | `when` with other settings, or a live value in the setting: `width = "{my.size}"` |
| `!ShowMeter`, `!HideMeter`, `!ToggleMeter` | `"flip more"`, and `when.more` with another `content` |
| `!ActivateConfig`, `!ToggleConfig` | `"open more"`, `"toggle more"` for a panel **of the same skin**. A skin cannot switch another one on |
| `!Move` | `"snap left files"` for a window. The person moves the rest, or [a script throws it](../skins/toss/toss.luau) |
| `!Refresh`, `!Update`, `!Redraw` | Not needed |
| `!Delay` | `"wait 300"` |
| `!WriteKeyValue` | `remember = ["note"]` keeps values. Tasks and notes have [a place of their own](SKIN-SETTINGS.md#events-tasks-and-notes-from--items). A skin never writes into files |
| `!CommandMeasure` with a script | `"run add"` |
| `!SetClip` | `"copy item"` for a file or a text that you had copied. Not for a text of the skin |
| `!SetWallpaper` | Themes can bring one, if the person allows that. A skin cannot |
| `!LoadLayout` | The person switches [layouts](GUIDE.md#layouts) |
| `!SetTransparency`, `!SetZoomFactor` | `opacity` and `scale` in a `when` |
| `!ZPos` | `layer` |
| Bangs from the command line, `Rainmeter.exe !…` | `reshell --do …`: see [commands](COMMANDS.md) |
| `Play` | None |

## Settings of a skin

| Rainmeter | Reshell |
|---|---|
| `WindowX`, `WindowY`, `AnchorX`, `AnchorY` | `place`, `x` and `y`. `place = "top right"` holds the corner |
| `@2` for another screen | `screens`, see [several screens](RECIPES.md#only-on-the-other-screens) |
| `AlwaysOnTop` from -2 to 2 | `layer = "desktop"`, `"normal"` or `"top"` |
| `Draggable` | `drag`, and "Pin it here" for the person |
| `SnapEdges` | Snap to a grid, and bars that join: see [move things](GUIDE.md#move-things) |
| `ClickThrough` | `mouse = false` for a part or a panel. For a whole skin, the person chooses it on its page |
| `AlphaValue`, `OnHover` | `opacity`, and `when.hover` |
| Zoom | "Size" on the page of a skin, 50% to 300%. The settings have one for all skins |
| `Blur`, `BlurRegion` and other glass | `backdrop = "blur"`, `"bent"` or `"frost"` |
| Leaving room for a bar, by hand in Windows | `reserve = true` |

## Variables and sums

| Rainmeter | Reshell |
|---|---|
| `[Variables]` | `[colors]` for colours, `[my]` for the rest |
| `#Name#`, `[#Name]`, `[MeasureCPU]` in a text | `{my.name}`, `{cpu}` |
| `DynamicVariables=1` | Always so. There is no other way |
| A file of settings for the person, `Variables.inc` | [`ask`](SKIN-SETTINGS.md#what-the-person-fills-in-ask): questions that are on the page of the skin in the control panel |
| `(#W# / 2 + 5)` | A script, or no sum at all: `align`, `width = "fill"`, `type = "space"` |
| `[%APPDATA]` and others from Windows | `folder = "Desktop"` and the other names of a [folder](SKIN-SETTINGS.md#files-from--folder) |

## Lua

A script is [Luau](https://luau.org), a Lua of today with `+=` and `//`. It is there for behaviour and sums, not for painting.

| Rainmeter | Reshell |
|---|---|
| `Initialize()` | What stands outside of functions runs once at the start |
| `Update()` at each update | A function of your own, called by `on.click`, `on.change`, `on.timer` or `after(1000, …)` |
| `SKIN:GetMeasure('MeasureCPU'):GetValue()` | `data.cpu` |
| `SKIN:Bang('!SetVariable', 'Size', 5)` | `my.size = 5` |
| `SKIN:GetMeter('Box'):Hide()` | `set("box.away")`, and `when.away` in the skin |
| `SELF:GetOption('Limit')` | `my.limit`, from `[my]` |
| `print('hello')` in the log | `print("hello")`, on the page "Live values" of the skin and in the terminal that Reshell was started from |
| `io`, `os`, `require` | None. The time is in `data.hour`, `data.day` and so on |

## Packages

| `.rmskin` | `.reskin` |
|---|---|
| Made with the window of the Skin Packager | "Make a package..." on the page of the skin, or `reshell.exe --pack my-pack` |
| Can bring plugins, which are programs | Can bring no program at all |
| Can switch on a skin or a layout after it is installed | Everything starts switched off, and the person sees first what it will ask for |
| Keeps files of variables at an update | What you filled in stays. So do your own copies. More in [pass on a skin](SHARING.md) |
| Can bring fonts | Can [bring fonts](SKIN-SETTINGS.md#fonts-that-a-skin-brings) too. Only its skins see them, and nothing is installed |

## Different on purpose

**A skin asks first.** In Rainmeter a skin can do what you can do: start programs, read files, go online, load a DLL. In Reshell it can do none of that until the person allows it, once, by name. This costs you a line under `[permissions]`. In return people can try skins of strangers.

**What a skin sees does not leave the computer.** A web address can hold what the person has filled in, and nothing that the skin sees.

**No DLLs.** They would run inside Reshell with all its rights, and break with new versions.

**Movement belongs to the engine.** You name how something is in a state, and a spring takes it there. It can be stopped half way, and follows "Animation effects" in Windows Settings.

**No interval for everything.** A clock without seconds wakes up once a minute.

**It can be the desktop, too.** Lists of windows, the icons beside the clock, notifications, files, Start: skins have all that without plugins, so a taskbar is a skin like any other.

## What is missing

Think of these before you begin:

- **Sums in the skin file.** `width = "{my.size}"` works, `width = "{my.size} * 2"` does not. That needs a script.
- **Curves and gradients at an angle** as `Shape` has them. A figure has straight lines, and a gradient goes from top to bottom. An `.svg` drawing can have both, but does not change its form. Arcs are [meters](SKIN-SETTINGS.md#meter-meter).
- **Reading web pages** with a regular expression, and reading text files. A source from the web can bring pictures, but only from addresses that the person allowed.
- **Temperatures and fans**, and the values of tools such as HWiNFO, except through [helpers](HELPERS.md).
- **Strips of frames** for animation, and playing sounds.
- **Your old skins.** There are thousands for Rainmeter, and few here so far. [Yours](SHARING.md#submit-it) could be one of the first.

Something else that you need? [Ask for it](https://github.com/Jeremy8776/reshell/issues/new/choose), best with the name of the skin that you want to bring.
