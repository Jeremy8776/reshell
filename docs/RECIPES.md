# Recipes

Small skins to copy. Each one is whole: it works as it stands, and does one thing.

**To use one:** in the control panel click "Add skins", then "Open the skins folder". Make a new folder there, such as `my-clock`. Save the text in it
as `skin.toml`, and switch the skin on in the control panel. Some have a script as well: that goes into the same folder, under the name that is given.

- They use the [usual names for colours](SKIN-SETTINGS.md#the-usual-names), so every theme fits them.
- To put two of them together, copy the parts of one below the other, and add their names to `content`. Each name can be there only once.
- Something does not work? `.\reshell.exe --check my-clock` names the line. What each setting means is in [skin settings](SKIN-SETTINGS.md).
- New to all this? Make [your first widget](FIRST-WIDGET.md) before.

| Clocks and dates | The computer | Your day |
|---|---|---|
| [A large clock](#a-large-clock) | [Rings for the load](#rings-for-the-load) | [The weather](#the-weather) |
| [Seconds, and AM and PM](#seconds-and-am-and-pm) | [The graphics card](#the-graphics-card) | [What is playing](#what-is-playing) |
| [The date in another form](#the-date-in-another-form) | [Network speed](#network-speed) | [A note](#a-note) |
| [A clock with hands](#a-clock-with-hands) | [Free room on the disks](#free-room-on-the-disks) | [What to do today](#what-to-do-today) |
| [Days until something](#days-until-something) | [The battery, if there is one](#the-battery-if-there-is-one) | [Good morning](#good-morning) |
| [A timer for tea](#a-timer-for-tea) | [A slider for the volume](#a-slider-for-the-volume) | |

| Bars and buttons | Looks | Screens and windows |
|---|---|---|
| [A button for a program](#a-button-for-a-program) | [Colours that follow Windows](#colours-that-follow-windows) | [A bar on every screen](#a-bar-on-every-screen) |
| [Your pinned programs](#your-pinned-programs) | [Something that blinks](#something-that-blinks) | [Only on the other screens](#only-on-the-other-screens) |
| [A panel that a click opens](#a-panel-that-a-click-opens) | [It grows under the mouse](#it-grows-under-the-mouse) | [A bar that slides away](#a-bar-that-slides-away) |
| [A tooltip](#a-tooltip) | [Glass](#glass) | [Open it with a shortcut](#open-it-with-a-shortcut) |

## Clocks and dates

### A large clock

```toml
format = 2
name = "Large clock"
kind = "widget"

[colors]
paper = "#1b1d23e6"
ink = "#ffffff"
quiet = "#ffffff99"

[panel.clock]
place = "free"
x = 80
y = 80
layer = "desktop"
drag = true
padding = [18, 30]
radius = 26
background = "paper"
text_color = "ink"
content = ["time", "date"]

[part.time]
text = "{time:HH:mm}"
text_size = 84
text_weight = 200

[part.date]
text = "{time:dddd d MMMM}"
text_size = 17
color = "quiet"
```

- `text_weight` is how thick the letters are: 100 is a hair, 900 is black.
- For another font put `font = "Georgia"` below `name`. It has to be installed on the computer, or lie [beside `skin.toml`](SKIN-SETTINGS.md#fonts-that-a-skin-brings).
- `background = "none"` with `shadow = 0` and `backdrop = "none"` leaves only the letters on the wallpaper.

### Seconds, and AM and PM

```toml
format = 2
name = "Clock with seconds"
kind = "widget"

[colors]
paper = "#1b1d23e6"
ink = "#ffffff"
accent = "#ffd166"

[panel.clock]
place = "free"
x = 80
y = 80
layer = "desktop"
drag = true
direction = "row"
padding = [14, 24]
gap = 8
radius = 22
background = "paper"
text_color = "ink"
content = ["time", "rest"]

[part.time]
text = "{time:h:mm}"
text_size = 46
text_weight = 600

[part.rest]
type = "column"
gap = 0
color = "accent"
content = ["seconds", "half"]

[part.seconds]
text = "{time:ss}"
text_size = 17

[part.half]
text = "{time:tt}"
text_size = 13
```

Seconds make Reshell paint once a second instead of once a minute. That is little work, but it is not nothing.

### The date in another form

What stands behind `time:` is up to you. Words go into single quotes:

| Write | Shows |
|---|---|
| `{time:dd/MM/yyyy}` | 27/12/2026 |
| `{time:yyyy-MM-dd}` | 2026-12-27 |
| `{time:ddd d MMM}` | Sun 27 Dec |
| `{time:d MMMM yyyy}` | 27 December 2026 |
| `{time:MMMM}` | December |
| `{time:'It is' dddd}` | It is Sunday |
| `{time:HH:mm 'on' dddd}` | 14:30 on Sunday |

A page of a calendar, made of three of them:

```toml
format = 2
name = "Page of a calendar"
kind = "widget"

[colors]
paper = "#fbf7ef"
ink = "#22242a"
accent = "#d6453d"

[panel.page]
place = "free"
x = 80
y = 80
layer = "desktop"
drag = true
width = 130
padding = [0, 0, 14, 0]
gap = 2
radius = 18
background = "paper"
text_color = "ink"
content = ["month", "day", "weekday"]

[part.month]
type = "row"
width = "fill"
padding = 8
background = "accent"
content = ["flex", "month_name", "flex"]

[part.flex]
type = "space"
size = "flex"

[part.month_name]
text = "{time:MMMM}"
color = "paper"
text_weight = 600

[part.day]
text = "{time:d}"
text_size = 60
text_weight = 700

[part.weekday]
text = "{time:dddd}"
```

### A clock with hands

A hand is a line in the upper half of a box as large as the clock. The box turns around its middle, and `rotate` takes the angle from a script.

```toml
format = 2
name = "Clock with hands"
kind = "widget"

[colors]
paper = "#1b1d23e6"
ink = "#ffffff"
accent = "#ff7a90"

[my]
hours = 0
minutes = 0

[panel.clock]
place = "free"
x = 80
y = 80
width = 180
height = 180
layer = "desktop"
drag = true
direction = "stack"
padding = 0
radius = 90
background = "paper"
script = "hands.luau"
content = ["hour_box", "minute_box", "middle"]
on.change = { of = "minute", do = "run turn" }

[part.hour_box]
type = "stack"
width = 180
height = 180
rotate = "{my.hours}"
move = "none"
content = ["hour_hand"]

[part.hour_hand]
type = "shape"
width = 6
height = 48
radius = 3
align = "top"
y = 46
background = "ink"

[part.minute_box]
type = "stack"
width = 180
height = 180
rotate = "{my.minutes}"
move = "none"
content = ["minute_hand"]

[part.minute_hand]
type = "shape"
width = 4
height = 72
radius = 2
align = "top"
y = 22
background = "accent"

[part.middle]
type = "shape"
shape = "circle"
size = 12
background = "ink"
```

Save this beside it as `hands.luau`:

```lua
function turn()
	my.minutes = data.minute * 6
	my.hours = data.hour % 12 * 30 + data.minute / 2
end

turn()
```

`move = "none"` lets the hands jump. With a spring the long one would run all the way back at each full hour, from 354 degrees to 0.

### Days until something

```toml
format = 2
name = "Days until"
kind = "widget"

[colors]
paper = "#1f2a24e6"
ink = "#eef5ee"
accent = "#8fe3a8"

[my]
left = 0

[panel.until]
place = "free"
x = 80
y = 80
layer = "desktop"
drag = true
padding = [16, 26]
gap = 2
radius = 24
background = "paper"
text_color = "ink"
script = "until.luau"
content = ["number", "words"]
on.change = { of = "day", do = "run count" }

[part.number]
text = "{my.left:0}"
text_size = 58
text_weight = 700
color = "accent"

[part.words]
text = "days until the holidays"
when."my.left == 1" = { text = "day until the holidays" }
when."my.left == 0" = { text = "The holidays begin today" }
when."my.left < 0" = { text = "The holidays have begun" }
```

Save this as `until.luau`, and put your own day into the first line:

```lua
local YEAR, MONTH, DAY = 2027, 7, 24

-- The number of a day, counted from a day long ago.
local function number(y, m, d)
	if m < 3 then
		y, m = y - 1, m + 12
	end
	return 365 * y + y // 4 - y // 100 + y // 400 + (153 * m - 457) // 5 + d
end

function count()
	my.left = number(YEAR, MONTH, DAY) - number(data.year, data.month, data.day)
end

count()
```

### A timer for tea

A click starts four minutes. Another click stops it.

```toml
format = 2
name = "Tea"
kind = "widget"

[colors]
paper = "#2a2118e6"
ink = "#fff3df"
accent = "#ffb454"
raised = "#ffffff1c"

[my]
left = 0
shown = "Tea"

[panel.tea]
place = "free"
x = 80
y = 80
layer = "desktop"
drag = true
padding = 14
radius = 22
background = "paper"
text_color = "ink"
script = "tea.luau"
content = ["button"]

[part.button]
text = "{my.shown}"
text_size = 24
text_weight = 600
padding = [10, 22]
radius = 14
background = "raised"
on.click = "run press"
when."my.left > 0" = { color = "accent" }
when.ready = { background = "accent", color = "paper", scale = 1.1, move = { speed = 14, damping = 0.35 } }
when.pressed = { scale = 0.95 }
```

Save this as `tea.luau`:

```lua
local MINUTES = 4
local round = 0 -- another number for each start, so that an old second counts no more

local function second(mine)
	if mine ~= round then
		return
	end
	my.left -= 1
	my.shown = string.format("%d:%02d", my.left // 60, my.left % 60)
	if my.left > 0 then
		after(1000, function() second(mine) end)
	else
		my.shown = "Ready"
		set("button.ready")
	end
end

function press()
	round += 1
	clear("button.ready")
	if my.left > 0 or my.shown == "Ready" then
		my.left, my.shown = 0, "Tea"
	else
		my.left = MINUTES * 60 + 1
		second(round)
	end
end
```

## The computer

### Rings for the load

```toml
format = 2
name = "Rings"
kind = "widget"

[colors]
paper = "#1b1d23e6"
ink = "#ffffff"
raised = "#ffffff1c"
accent = "#7aa2f7"
call = "#ff7a90"

[panel.rings]
place = "free"
x = 80
y = 80
layer = "desktop"
drag = true
direction = "row"
padding = 18
gap = 18
radius = 24
background = "paper"
text_color = "ink"
content = ["processor", "memory"]

[part.processor]
type = "stack"
content = ["processor_ring", "processor_text"]

[part.processor_ring]
type = "meter"
shape = "ring"
value = "cpu"
width = 76
height = 76
thickness = 6
fill = "accent"
background = "raised"
when."cpu > 80" = { fill = "call" }

[part.processor_text]
text = "CPU\n{cpu}%"

[part.memory]
type = "stack"
content = ["memory_ring", "memory_text"]

[part.memory_ring]
type = "meter"
shape = "ring"
value = "memory"
width = 76
height = 76
thickness = 6
fill = "accent"
background = "raised"

[part.memory_text]
text = "RAM\n{memory}%"
```

### The graphics card

Windows counts each program on its own. `join = "sum"` adds them up.

```toml
format = 2
name = "Graphics card"
kind = "widget"

[data.gpu]
from = "counter"
counter = '\GPU Engine(*engtype_3D)\Utilization Percentage'
join = "sum"
every = 2

[colors]
paper = "#1b1d23e6"
ink = "#ffffff"
raised = "#ffffff1c"
accent = "#7fe0c3"

[panel.gpu]
place = "free"
x = 80
y = 80
layer = "desktop"
drag = true
width = 200
padding = 18
gap = 10
radius = 22
background = "paper"
text_color = "ink"
content = ["words", "load"]

[part.words]
text = "Graphics card {data.gpu.value:0}%"

[part.load]
type = "meter"
value = "data.gpu.value"
width = "fill"
height = 6
radius = 3
fill = "accent"
background = "raised"
```

More counters, such as for disks and for each core, are in [counters](SKIN-SETTINGS.md#counters-from--counter).

### Network speed

```toml
format = 2
name = "Network speed"
kind = "widget"

[data.down]
from = "counter"
counter = '\Network Interface(*)\Bytes Received/sec'
join = "sum"

[data.up]
from = "counter"
counter = '\Network Interface(*)\Bytes Sent/sec'
join = "sum"

[colors]
paper = "#1b1d23e6"
ink = "#ffffff"
quiet = "#ffffff99"

[panel.net]
place = "free"
x = 80
y = 80
layer = "desktop"
drag = true
width = 190
padding = [14, 20]
gap = 6
radius = 22
background = "paper"
text_color = "ink"
content = ["name", "speed_down", "speed_up"]

[part.name]
text = "{network}"
color = "quiet"

[part.speed_down]
text = "Down {data.down.value:size}/s"
text_size = 17

[part.speed_up]
text = "Up {data.up.value:size}/s"
text_size = 17
```

`:size` writes bytes as KB, MB or GB.

### Free room on the disks

A `*` without `join` makes a list, with one entry for each disk.

```toml
format = 2
name = "Disks"
kind = "widget"

[data.disks]
from = "counter"
counter = '\LogicalDisk(*)\% Free Space'
every = 60

[colors]
paper = "#1b1d23e6"
ink = "#ffffff"
quiet = "#ffffff99"

[panel.disks]
place = "free"
x = 80
y = 80
layer = "desktop"
drag = true
padding = [16, 22]
gap = 8
radius = 22
background = "paper"
text_color = "ink"
content = ["title", "list"]

[part.title]
text = "Free room"
color = "quiet"

[part.list]
type = "list"
of = "data.disks"
each = "disk"
direction = "column"

[part.disk]
text = "{item.name}  {item.value:0}%"
text_size = 17
```

### The battery, if there is one

`{battery}` is a dash on a computer without a battery. So `battery >= 0` is true only when there is one.

```toml
format = 2
name = "Battery"
kind = "widget"

[colors]
paper = "#1b1d23e6"
ink = "#ffffff"
accent = "#8fe3a8"
call = "#ff7a90"

[panel.battery]
place = "free"
x = 80
y = 80
layer = "desktop"
drag = true
padding = [14, 22]
radius = 22
background = "paper"
text_color = "ink"
content = ["words"]

[part.words]
text = "This computer has no battery"
when."battery >= 0" = { text = "Battery {battery}%" }
when."battery < 20" = { color = "call" }
when."battery.charging" = { text = "Charging, {battery}%", color = "accent" }
```

When two of them are true, the later one in the file wins.

### A slider for the volume

```toml
format = 2
name = "Volume"
kind = "bar"

[permissions]
control = ["volume"]

[colors]
paper = "#1b1d23e6"
ink = "#ffffff"
raised = "#ffffff30"
accent = "#7aa2f7"

[panel.volume]
place = "bottom"
height = 44
padding = [0, 18]
gap = 12
radius = 22
background = "paper"
text_color = "ink"
content = ["sign", "slide", "number"]

[part.sign]
type = "icon"
symbol = "E767"
label = "Sound on or off"
on.click = "flip muted"
when.muted = { symbol = "E74F" }

[part.slide]
type = "slider"
value = "volume"
width = 160
fill = "accent"
background = "raised"
label = "Volume"

[part.number]
text = "{volume}"
width = 30
```

Reshell asks you once whether the skin may change the volume.

## Your day

### The weather

Fill in the two numbers of your town on the page of the skin in the control panel. They are on any map, such as 51.5 and -0.1 for London.
Then Reshell asks you whether it may go to `api.open-meteo.com`, and to nowhere else.

```toml
format = 2
name = "Small weather"
kind = "widget"

[permissions]
web = ["api.open-meteo.com"]

[ask.latitude]
label = "Latitude, such as 51.5"
kind = "number"

[ask.longitude]
label = "Longitude, such as -0.1"
kind = "number"

[data.weather]
from = "web"
address = "https://api.open-meteo.com/v1/forecast?latitude={ask.latitude}&longitude={ask.longitude}&current=temperature_2m,wind_speed_10m"
every = 900
pick = { temp = "current.temperature_2m", wind = "current.wind_speed_10m" }

[colors]
paper = "#1b2430e6"
ink = "#ffffff"
quiet = "#ffffff99"

[panel.weather]
place = "free"
x = 80
y = 80
layer = "desktop"
drag = true
padding = [16, 26]
gap = 2
radius = 24
background = "paper"
text_color = "ink"
content = ["temp", "wind"]
when."data.weather.waiting" = { content = ["hint"] }

[part.temp]
text = "{data.weather.temp:0}°"
text_size = 52
text_weight = 300
when."data.weather.failed" = { opacity = 0.5 }

[part.wind]
text = "Wind {data.weather.wind:0} km/h"
color = "quiet"

[part.hint]
text = "Fill in where you are in the control panel, then allow it"
width = 200
wrap = true
```

The skin [weather](../skins/weather/skin.toml) has the days to come as well. Any service that answers with JSON works in the same way: [web](SKIN-SETTINGS.md#web-from--web).

### What is playing

```toml
format = 2
name = "Now playing"
kind = "widget"

[permissions]
control = ["media"]

[data.song]
from = "media"

[colors]
paper = "#1b1d23e6"
ink = "#ffffff"
quiet = "#ffffff99"
lit = "#ffffff26"

[panel.song]
place = "free"
x = 80
y = 80
layer = "desktop"
drag = true
direction = "row"
width = 340
padding = 14
gap = 14
radius = 22
background = "paper"
text_color = "ink"
content = ["cover", "words", "play", "next"]

[part.cover]
type = "image"
of = "data.song.cover"
size = 56
radius = 10
background = "lit"

[part.words]
type = "column"
width = "fill"
gap = 2
content = ["title", "artist"]

[part.title]
text = "{data.song.title}"
width = "fill"
wrap = false
text_align = "left"
text_weight = 600
when."not data.song.title" = { text = "Nothing is playing" }

[part.artist]
text = "{data.song.artist}"
width = "fill"
wrap = false
text_align = "left"
color = "quiet"

[part.play]
type = "icon"
symbol = "E768"
size = 18
padding = 8
radius = 17
label = "Play or pause"
on.click = "media play"
when."data.song.playing" = { symbol = "E769" }
when.hover = { background = "lit" }

[part.next]
type = "icon"
symbol = "E893"
size = 18
padding = 8
radius = 17
label = "Next"
on.click = "media next"
when.hover = { background = "lit" }
```

The song needs no permission. The buttons do, and Reshell asks once.

### A note

One line that is still there tomorrow. `remember` keeps it.

```toml
format = 2
name = "One note"
kind = "widget"
remember = ["note"]

[my]
note = ""

[colors]
paper = "#ffe08a"
ink = "#3a2f10"

[panel.note]
place = "free"
x = 80
y = 80
layer = "desktop"
drag = true
keys = true
padding = [18, 20]
radius = 6
rotate = -2
background = "paper"
backdrop = "none"
text_color = "ink"
content = ["line"]

[part.line]
type = "field"
value = "my.note"
placeholder = "Click here and write"
width = 220
text_size = 17
text_align = "left"
```

For a whole list that other skins can show too, see the skin [notes](../skins/notes/skin.toml).

### What to do today

Your tasks, and a line for a new one. A click ticks one off. The same tasks are in every skin that shows tasks.

```toml
format = 2
name = "To do"
kind = "widget"

[permissions]
items = ["task"]
keep = ["task"]

[my]
line = ""

[data.todo]
from = "items"

[colors]
paper = "#1f2a24e6"
ink = "#eef5ee"
quiet = "#eef5ee99"
raised = "#ffffff1c"

[panel.todo]
place = "free"
x = 80
y = 80
layer = "desktop"
drag = true
keys = true
width = 260
padding = 18
gap = 12
radius = 22
background = "paper"
text_color = "ink"
content = ["list", "write"]

[part.list]
type = "list"
of = "data.todo"
each = "task"
none = "nothing"
most = 10
direction = "column"
width = "fill"

[part.task]
text = "{item.title}"
width = "fill"
text_align = "left"
label = "Tick off {item.title}"
on.click = "finish item"
when."item.done" = { opacity = 0.4 }
when.gone = { opacity = 0, y = 12 }

[part.nothing]
text = "Nothing to do"
color = "quiet"
when."data.todo.waiting" = { text = "Allow it in the control panel" }

[part.write]
type = "field"
value = "my.line"
placeholder = "Add a task and press Enter"
width = "fill"
padding = [8, 12]
radius = 10
background = "raised"
text_align = "left"
on.enter = ["add task my.line", "empty my.line"]
```

### Good morning

Another text for each part of the day.

```toml
format = 2
name = "Good morning"
kind = "widget"

[colors]
paper = "#1b1d23e6"
ink = "#ffffff"

[panel.hello]
place = "top right"
margin = 40
layer = "desktop"
padding = [14, 24]
radius = 22
background = "paper"
text_color = "ink"
content = ["greeting"]

[part.greeting]
text = "Good night"
text_size = 22
when."hour >= 5" = { text = "Good morning" }
when."hour >= 12" = { text = "Good afternoon" }
when."hour >= 18" = { text = "Good evening" }
when."weekday == 5 and hour >= 16" = { text = "The weekend begins" }
```

Sunday is weekday 0, so 5 is Friday.

## Bars and buttons

### A button for a program

```toml
format = 2
name = "Launch buttons"
kind = "bar"

[permissions]
programs = ["notepad", "calc", 'C:\Windows\explorer.exe']

[colors]
paper = "#1b1d23e6"
ink = "#ffffff"
lit = "#ffffff26"

[panel.launch]
place = "bottom"
height = 48
padding = [0, 10]
gap = 4
radius = 24
background = "paper"
text_color = "ink"
content = ["notes", "sums", "files"]

[part.notes]
type = "icon"
symbol = "E70F"
size = 20
padding = 9
radius = 19
label = "Notepad"
on.click = "start notepad"
when.hover = { background = "lit" }
when.pressed = { scale = 0.9 }

[part.sums]
type = "icon"
symbol = "E8EF"
size = 20
padding = 9
radius = 19
label = "Calculator"
on.click = "start calc"
when.hover = { background = "lit" }
when.pressed = { scale = 0.9 }

[part.files]
type = "icon"
symbol = "E8B7"
size = 20
padding = 9
radius = 19
label = "Files"
on.click = 'start C:\Windows\explorer.exe'
when.hover = { background = "lit" }
when.pressed = { scale = 0.9 }
```

- Each program stands in `programs` as well, and Reshell asks you once for all of them.
- Write a path in single quotes, so that its strokes stay as they are.
- The codes of the symbols are on [Microsoft's page of Segoe Fluent Icons](https://learn.microsoft.com/windows/apps/design/style/segoe-fluent-icons-font).

### Your pinned programs

The ones that you pinned in Start of Reshell, with their real icons. A right click lets one go.

```toml
format = 2
name = "Pinned"
kind = "bar"

[permissions]
launch = true

[colors]
paper = "#1b1d23e6"
ink = "#ffffff"
quiet = "#ffffff99"

[panel.pinned]
place = "bottom"
height = 56
padding = [0, 14]
radius = 18
clip = false
background = "paper"
text_color = "ink"
content = ["programs"]

[part.programs]
type = "list"
of = "programs.pinned"
each = "program"
none = "nothing"
gap = 10
drag = true

[part.program]
type = "icon"
of = "item"
size = 32
label = "{item.name}"
near = { reach = 100, zoom = 1.4 }
on.click = "start item"
on.right_click = "pin item"
when.pressed = { scale = 0.9 }

[part.nothing]
text = "Pin a program in the skin Start"
color = "quiet"
```

### A panel that a click opens

```toml
format = 2
name = "Click for more"
kind = "panel"

[springs]
bouncy = { speed = 16, damping = 0.6 }

[colors]
paper = "#1b1d23e6"
ink = "#ffffff"
quiet = "#ffffff99"

[panel.bar]
place = "bottom"
height = 44
padding = [0, 20]
radius = 22
background = "paper"
text_color = "ink"
content = ["clock"]

[part.clock]
text = "{time:HH:mm}"
text_weight = 600
on.click = "toggle more"

[panel.more]
place = "beside bar.clock"
open = false
padding = 22
gap = 6
radius = 22
background = "paper"
text_color = "ink"
move = "bouncy"
content = ["day", "load"]
on.click_outside = "close more"
when.closed = { opacity = 0, scale = 0.8, y = 20 }

[part.day]
text = "{time:dddd d MMMM yyyy}"
text_size = 18

[part.load]
text = "Processor {cpu}%, memory {memory}%"
color = "quiet"
```

- `place = "beside bar.clock"` puts it next to the clock, and it goes along when the bar is dragged.
- `when.closed` is where it comes from and goes to.

### A tooltip

A small text beside a button while the mouse is on it. `mouse = false` lets the mouse through to the button, and `clip = false` lets the text stick out of the bar.

```toml
format = 2
name = "Tooltip"
kind = "bar"

[colors]
paper = "#1b1d23e6"
ink = "#ffffff"
tip = "#30333cf5"

[panel.bar]
place = "bottom"
height = 44
padding = [0, 18]
radius = 22
clip = false
background = "paper"
text_color = "ink"
content = ["button"]

[part.button]
type = "stack"
padding = 8
content = ["sign", "tooltip"]

[part.sign]
type = "icon"
symbol = "E839"
size = 18

[part.tooltip]
text = "{network}"
width = 180
height = 30
y = -46
radius = 10
background = "tip"
mouse = false
opacity = 0
when."button.hover" = { opacity = 1, y = -52, delay = 300 }
```

## Looks

### Colours that follow Windows

Light or dark, and the accent colour, as they are in Windows Settings under Colours:

```toml
format = 2
name = "Like Windows"
kind = "widget"

[panel.clock]
place = "free"
x = 80
y = 80
layer = "desktop"
drag = true
padding = [16, 28]
radius = 12
border = "{system.accent}"
border_width = 2
background = "#202020f0"
text_color = "#ffffff"
content = ["time"]
when."system.light" = { background = "#fbfbfbf0", text_color = "#1b1b1b" }

[part.time]
text = "{time:HH:mm}"
text_size = 44
```

Colours that are written out, as here, do not change with a [theme](SKIN-SETTINGS.md#themes). All other recipes have names for them, and do.

### Something that blinks

A dot that blinks while the computer is very busy. The timer switches a state on and off, and `when` says how that looks.

```toml
format = 2
name = "Blink"
kind = "widget"

[colors]
paper = "#1b1d23e6"
ink = "#ffffff"
quiet = "#ffffff40"
call = "#ff5d5d"

[panel.light]
place = "top right"
margin = 40
layer = "desktop"
direction = "row"
padding = [12, 20]
radius = 20
background = "paper"
text_color = "ink"
content = ["dot", "words"]

[part.dot]
type = "shape"
shape = "circle"
size = 12
background = "quiet"
on.timer = { every = 0.6, do = "flip lit" }
when."cpu > 80" = { background = "call" }
when."cpu > 80 and lit" = { opacity = 0.2 }

[part.words]
text = "{cpu}% busy"
```

A timer runs only while its panel can be seen.

### It grows under the mouse

```toml
format = 2
name = "Swell"
kind = "bar"

[springs]
swell = { speed = 30, damping = 0.6 }

[colors]
paper = "#1b1d23e6"
ink = "#ffffff"
accent = "#ffd166"

[panel.bar]
place = "bottom"
height = 52
padding = [0, 22]
gap = 18
radius = 26
clip = false
background = "paper"
text_color = "ink"
content = ["day", "time", "load"]

[part.day]
text = "{time:ddd d}"
near = { reach = 110, zoom = 1.5 }
move = "swell"

[part.time]
text = "{time:HH:mm}"
text_weight = 700
near = { reach = 110, zoom = 1.5 }
move = "swell"
when.hover = { color = "accent", y = -6 }

[part.load]
text = "{cpu}%"
near = { reach = 110, zoom = 1.5 }
move = "swell"
```

### Glass

```toml
format = 2
name = "Glass clock"
kind = "widget"

[colors]
paper = "#10131a99"
ink = "#ffffff"
glint = "#ffffff80"
shade = "#ffffff12"

[panel.clock]
place = "free"
x = 80
y = 80
layer = "desktop"
drag = true
padding = [18, 32]
radius = 30
background = "paper"
backdrop = "frost"
border = ["glint", "shade"]
text_color = "ink"
content = ["time"]

[part.time]
text = "{time:HH:mm}"
text_size = 56
text_weight = 300
```

- A `border` with two colours is brighter at the top, like light on an edge.
- `backdrop` can also be "blur", "bent" or "none": see [panels](SKIN-SETTINGS.md#panels). What the frost is made of is in [frosted glass](FROST.md).

## Screens and windows

### A bar on every screen

Each shows the windows of its own screen. A click brings a window to the front, or puts it away.

```toml
format = 2
name = "Windows here"
kind = "bar"

[colors]
paper = "#1b1d23e6"
ink = "#ffffff"
lit = "#ffffff26"
accent = "#7aa2f7"

[panel.bar]
place = "bottom"
screens = "all"
height = 48
padding = [0, 10]
radius = 16
reserve = true
background = "paper"
text_color = "ink"
content = ["windows"]

[part.windows]
type = "list"
of = "apps.here"
each = "window"
none = "nothing"
gap = 4

[part.window]
type = "icon"
of = "item"
size = 26
padding = 7
radius = 10
label = "{item.title}"
on.click = "switch item"
when.hover = { background = "lit" }
when."item.active" = { border = "accent" }
when."item.minimised" = { opacity = 0.45 }

[part.nothing]
text = "No windows here"
```

`reserve = true` keeps room for the bar, so maximised windows end above it.

### Only on the other screens

Write `screens` in the panel. Count the screens from left to right:

| Write | Where |
|---|---|
| `screens = "primary"` | On the main screen. This is so without the setting too |
| `screens = "all"` | On each |
| `screens = "others"` | On each but the main one |
| `screens = [1, 3]` | On the first and the third |

```toml
format = 2
name = "Clock on the others"
kind = "bar"

[colors]
paper = "#1b1d23e6"
ink = "#ffffff"

[panel.clock]
place = "top right"
screens = "others"
margin = 12
padding = [8, 16]
radius = 16
background = "paper"
text_color = "ink"
content = ["time"]

[part.time]
text = "{time:HH:mm}"
```

### A bar that slides away

It leaves when nobody needs it, and comes back when the mouse goes to the edge.

```toml
format = 2
name = "Hides itself"
kind = "bar"

[colors]
paper = "#1b1d23e6"
ink = "#ffffff"

[panel.bar]
place = "top"
slide_away = true
padding = [10, 22]
gap = 20
radius = 18
background = "paper"
text_color = "ink"
content = ["date", "time"]

[part.date]
text = "{time:ddd d MMM}"

[part.time]
text = "{time:HH:mm}"
text_weight = 700
```

### Open it with a shortcut

The skin only says which panel it is. You choose the keys: "Keys of its own..." on its page in the control panel, or "Shortcut" in the settings.

```toml
format = 2
name = "Quick look"
kind = "panel"

[colors]
paper = "#1b1d23f0"
ink = "#ffffff"
quiet = "#ffffff99"

[panel.look]
place = "center"
open = false
shortcut = true
keys = true
padding = 36
gap = 8
radius = 28
background = "paper"
text_color = "ink"
content = ["time", "date", "network_name"]
on.click_outside = "close look"
when.closed = { opacity = 0, scale = 0.94 }

[part.time]
text = "{time:HH:mm}"
text_size = 64
text_weight = 600

[part.date]
text = "{time:dddd d MMMM}"
text_size = 18

[part.network_name]
text = "Network: {network}"
color = "quiet"
```

`keys = true` gives it the keyboard, so Esc closes it.

## More to copy

The skins that come with Reshell are recipes too, only longer. [Skin settings](SKIN-SETTINGS.md) says what each one shows. These ideas are in them:

| Idea | Skin |
|---|---|
| A search with the arrows and Enter | [launcher](../skins/launcher/skin.toml) |
| A menu for a file, and a look into it | [files](../skins/files/skin.toml) |
| Live pictures of the open windows | [overview](../skins/overview/skin.toml) |
| A look at a window while the mouse rests on its button | [dock](../skins/dock/skin.toml) |
| A widget to throw | [toss](../skins/toss/skin.toml) |
| One pill whose content changes | [island](../skins/island/skin.toml) |
| Places to drop windows into | [zones](../skins/zones/skin.toml) |

Do you have a good one of your own? [Tell us](https://github.com/Jeremy8776/reshell/issues), or [add it here](../CONTRIBUTING.md).
