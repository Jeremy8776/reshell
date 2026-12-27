# Scripts

Most skins need none. A script is for sums, for remembering things, and for lists of your own.

A panel names its script: `script = "toss.luau"`. The file is beside `skin.toml` and written in
[Luau](https://luau.org), a friendly kind of Lua. Save it and it starts again. To read along:
[toss.luau](../skins/toss/toss.luau) and [notes.luau](../skins/notes/notes.luau).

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
| `print("hello")` | Writes to the terminal that Reshell was started from. |
| `math`, `string`, `table`, `bit32`, `utf8` | The usual libraries. |

`data` has `cpu`, `memory`, `memory_used`, `memory_free`, `memory_total`, `year`, `month`, `day`, `weekday`, `hour`,
`minute`, `second`, `volume`, `muted`, `brightness`, `network`, `network_kind`, `wifi`, `bluetooth`, `language`, `language_name`, `apps` (each with `id`, `title`, `minimised`, `active` and `attention`) and `seconds`, which counts from the
start of Reshell. A reading that is not there yet is `nil`, so write `(data.cpu or 0)`.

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
- At most 100 functions may wait with `after`, and a list may have 500 entries.

A script that makes a mistake or goes over a limit is stopped. Its panel keeps what it last showed, a message names
the file and the line, and everything else goes on. A spelling mistake is found when you save, and then the last
good version stays.
