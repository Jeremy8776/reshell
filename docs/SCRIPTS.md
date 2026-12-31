# Scripts

Most skins need none. A script is for sums, for remembering things, and for lists of your own.

A panel names its script: `script = "toss.luau"`. The file is beside `skin.toml` and written in
[Luau](https://luau.org), a friendly kind of Lua. Save it and it starts again. To read along:
[toss.luau](../skins/toss/toss.luau), [calendar.luau](../skins/calendar/calendar.luau) and [player.luau](../skins/player/player.luau).

```lua
my.count = 0

function add(event)
	my.count += 1
	if my.count == 10 then
		set("proud")
		after(2000, function() clear("proud") end)
	end
end
```

With `on.click = "run add"` on a part, each click counts one more. `{my.count}` shows it.

## What it has

| Name | What it is |
|---|---|
| `my` | Values shared with the skin: numbers, text, true or false, and lists of entries. Sliders and fields write here too. |
| `data` | What the system reports. It can be read and not changed. |
| `set("loud")`, `clear("loud")`, `flip("loud")` | Switches a state of its panel. `set("clock.loud")` of a part or another panel. |
| `open("today")`, `close("today")`, `toggle("today")` | Opens or closes a panel. |
| `after(500, function() ... end)` | Calls the function after so many milliseconds, also while the panel is closed. |
| `print("hello")` | Writes to the terminal that Reshell was started from. The last 50 lines are also in "Live values" on the page of the skin. |
| `math`, `string`, `table`, `bit32`, `utf8` | The usual libraries. |

`data` has `cpu`, `memory`, `memory_used`, `memory_free`, `memory_total`, `year`, `month`, `day`, `weekday`, `hour`,
`minute`, `second`, `volume`, `muted`, `sound_output`, `battery`, `battery_charging`, `power_plugged`, `power_mode`, `brightness`, `brightness_screen`, `battery_left`, `network`, `network_kind`, `network_address`, `network_address6`, `uptime`, `computer`, `user`, `week_first`, `wifi`, `bluetooth`, `language`, `language_name`, `apps` (each with `id`, `title`, `minimised`, `active` and `attention`) and `seconds`, which counts from the
start of Reshell. A reading that is not there yet is `nil`, so write `(data.cpu or 0)`.

`uptime` and `battery_left` are minutes. `week_first` is the day a week begins with in Windows, counted as `weekday` is: 0 is Sunday. Write `data.user` and `data.computer` out:
they are only read for a script that names them so. A source of yours that is called `uptime`, `computer`, `user`, `week_first`, `battery_left`, `network_address` or `network_address6` is meant in place of the value.
For the names of days and months, keep a date such as `"2026-12-27"` in a value of your own and let a text show it: `{my.day:dddd}`. That is in the [language of the person](SKIN-SETTINGS.md#days-and-months-in-your-language).

### Data sources

A [source](SKIN-SETTINGS.md#data-sources) of the skin is in `data` too, under the name that the skin gave it:

```lua
function tick()
	local song = data.song
	if song.position and song.length then
		my.done = song.position / song.length
	end
end
```

- Call it with `on.change = { of = "data.song.position", do = "run tick" }` on a part.
- What the source has not said is `nil`. `data.song.waiting`, `data.song.failed` and `data.song.age` are always there.
- One that is a list has its entries by number: `data.cores[1].name`. `for i, core in data.cores do` goes over them, and `#data.cores` counts them.
  Each entry has an `id`, so a copy of it in a list of your own glides.
- A cover is only `true`, or `nil` when there is none.
- Of a folder you get `data.desk.here`, `data.desk.count`, `data.desk.more` and the first 2,000 files: `data.desk[1].name`. It is the folder that the panel of the script shows.
  A script sees names and never paths. It cannot open or change a file or go into another folder: only a click does that.
  Copying all of them into a list of your own can be too much, because that has at most 500 entries.
- Of a search for files you get `data.hits.count`, `data.hits.busy`, `data.hits.whole`, `data.hits.idle` and the files: `data.hits[1].name` and `data.hits[1].folder`. A script cannot open one.
- Of notifications you get `data.news.count`, `data.news.fresh` and the entries: `data.news[1].title`. A script cannot open or dismiss one.
- Of [questions](SKIN-SETTINGS.md#questions-from--questions) you get `data.asks.count` and the entries: `data.asks[1].title`. A script cannot answer one.
- Of what was copied you get `data.copied.count` and the entries: `data.copied[1].text`. A script cannot put one back or take one out.
- Of a ping you get `data.home.ms`, and `data.home.failed` when nothing answers. A script cannot say what is pinged.
- Of the sound you get `data.sound.level` and the bands: `data.sound[1].value`. They change up to 30 times a second, and so often runs what is called by `on.change` of them.
- Of a source from the web you get the names in `pick`, and the entries of `rows` by number: `data.weather.temp`, `data.weather[1].high`. What the person filled in
  (`ask`) a script does not get.
- **Write the name out in the script**, as `data.song`. A source that is only reached through `data[name]` is not read, and the script stops with a message.
- A name that is not in the source, such as `data.song.titel`, is a mistake and stops the script.

A function called by `run` gets an `event`:

| From | It has |
|---|---|
| Something in a list | `event.item`, the entry |
| `on.wall` | `event.speed`, and `event.upright`: 1 for a wall at the side, 0 for the top or bottom |
| `on.drop` | `event.speed` |
| `on.slide`, `on.change` | `event.value` |
| `on.enter` | `event.text` |

## Lists

A list is a table of entries: `my.notes = { { id = 1, text = "tea" }, { id = 2, text = "milk" } }`.
Give every entry an `id`, and it glides when the order changes. Keep anything else in a `local` variable.

## What it cannot do

- There are no files, programs, network, or other parts of Windows within its reach.
- Each call may take 50 ms, and each panel's script may use 16 MB of memory.
- A long set in a pattern, such as `[abc]`, does not go with a huge text: the letters of the text times those of the set may be 16 million.
- At most 100 functions may wait with `after`, and a list may have 500 entries.

A script that makes a mistake or goes over a limit is stopped. Its panel keeps what it last showed, a message names
the file and the line, and everything else goes on. A spelling mistake is found when you save, and then the last
good version stays.
