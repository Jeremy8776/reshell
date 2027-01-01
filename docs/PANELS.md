# Panels: the design of the skin format

**Agreed with Jeremy on 26/12/2026, and built.** This page is the idea, and much was added since. The reference with every setting is [skin settings](SKIN-SETTINGS.md). Examples to
read along: [the bar](../skins/starter/skin.toml), [a bubble out of the bar](../skins/bubble/skin.toml),
[a widget you throw](../skins/toss/skin.toml).

## The idea in six lines

1. A skin is **panels** made of **parts**. `[panel.clock]` and `[part.time]` give each a name.
2. `content = ["time", "date"]` says what is inside, in order. Parts can hold parts. To move one, move its name.
3. **`when`** changes any setting while something is true: `[part.time.when.hover]`.
4. **`on`** does something when something happens: `on.click = "toggle calendar"`.
5. The way from one look to the next is always a **spring**, and can always be interrupted.
6. A **script** is only needed for sums and memory. Most skins do without.

Every name is written flat, so nesting never makes the file harder to read. The same part can be used twice.

## Panels

| What | How |
|---|---|
| Place | `place`: an edge, a corner, "center", "mouse", "free", or "beside bar.clock" (panel, or part in it) |
| Size | `width` and `height`: a number, "fit" (the content) or "fill" (the screen edge) |
| Shape | `radius`, `background`, `border`, `shadow`, `backdrop` |
| Layer | `layer`: "desktop" (below windows), "normal", or "top" |
| Screens | `screens`: "primary", "all", "others" or numbers such as `[1, 3]` |
| Open | `open = false` starts closed. The look of `when.closed` is where it comes from and goes to |
| Free | `drag = true` lets the mouse move it (a bar at an edge can be dragged without it), `throw` lets it fly on and bounce off the screen edges |

`reserve = true` keeps room for a panel at an edge, whether the Windows taskbar is hidden or not.
Hiding it is no setting of a skin, and no script can ask for it.

`[windows.name]` is not about panels but about the windows of your programs: zones to drop them into, or a layout that arranges
them. The design is in [WINDOWS.md](WINDOWS.md).

`slide_away = true` is for a bar that keeps no room: it slides out when nobody needs it, and the edge calls it back.

Came later:

| Setting | What it is |
|---|---|
| `window = true` | [An ordinary window](SKIN-SETTINGS.md#an-ordinary-window) with a button on the taskbar, for a file window |
| `keys = true`, `on.key` | The panel has the keyboard, and [keys of its own](SKIN-SETTINGS.md#keys-of-your-own) |
| `shortcut`, `windows_key`, `alt_tab` | The panel can open with a shortcut, the Windows key or Alt+Tab. The person decides whether it does |
| `peek`, `of = "item"` | A panel about one entry of a list: [a look at a window](SKIN-SETTINGS.md#a-look-at-a-window), or [a menu for a file](SKIN-SETTINGS.md#a-menu-for-a-file) |
| `handle` | Only this part of the panel moves it |

## Parts

| `type` | What it is |
|---|---|
| `text` | Text with live values. The type when there is only `text` |
| `row`, `column`, `grid`, `stack` | Hold other parts: beside, below, in a grid, on top of each other |
| `list` | One copy of a part for every entry in data, such as the open windows. In a row, column or grid |
| `window` | In a list of windows: a live picture of it |
| `icon`, `image` | The icon of a window, a symbol from Windows' icon font, or a picture beside the skin file. A drawing, `.svg`, is sharp at any size and can take a colour |
| `preview` | In a list of files: [what is in the file](SKIN-SETTINGS.md#what-is-in-a-file-preview) |
| `shape` | A box, circle, or a figure from points |
| `meter` | A bar, a ring or an arc that shows a value from data |
| `graph` | How values went over time: a line, an area or bars |
| `slider`, `field` | Set a value of your own by hand: a number, or text |
| `space` | Empty room, or "flex" for all that is left |

## States: `when`

    [part.app.when.hover]
    [part.app.when."item.minimised"]
    [part.cpu.when."cpu > 80"]
    [part.clock.when."calendar.open and not hover"]

- Built in: `hover`, `pressed`, `dragged`, `open`, `closed`, `focus`, `first`, `last`. Later came `picked`, `chosen`, `undoable`, `receiving`, `maximised` and `takes_folders`, see
  [states](SKIN-SETTINGS.md#states-when).
- Your own: any other name. Switch it with `on.click = "flip loud"` or from a script.
- `name.state` looks at a panel, or at a part around this one.
- When two apply, the later one in the file wins.
- `when.new` is where something comes from as it appears, `when.gone` where it goes as it leaves.
  A `move` in there is for that way only.

## Movement

- `move` names a spring from `[springs]`, or gives one on the spot. It can differ for each state, so the way
  there can bounce and the way back can be calm.
- These glide: place, size, `x`, `y`, `scale`, `rotate`, `opacity`, `radius` and colours. Text changes at once,
  and a new text size grows into place.
- `delay = 80` waits. `stagger = 40` on a holder lets its children set out one after the other.
- `near = { reach = 120, zoom = 1.6 }` grows a part as the mouse comes closer, and its neighbours make room.
- `glide` is one highlight that travels between children.

Everything runs in the Windows compositor. At rest nothing runs. With animation effects off in Windows,
everything arrives at once.

## Triggers and actions: `on`

`click`, `right_click`, `middle_click`, `scroll_up`, `scroll_down`, `hover`, `leave`, `drag`, `drop`, `wall`, `slide`, `enter`,
`open`, `close`, `click_outside`, `space`, `made`, `key`, `timer = { every = 5, do = "..." }` and `change = { of = "cpu", do = "..." }`.

Each does one action or a list of them, one after the other: `["set shaking", "wait 300", "clear shaking"]`. These are the ones of the first design. All of them, with those for files, tasks,
notifications and music, are in [triggers](SKIN-SETTINGS.md#triggers-on).

| Action | Does |
|---|---|
| `open`, `close`, `toggle` and a panel | Opens or closes it |
| `set`, `clear`, `flip` and a state | On this part or panel, or on `other.state` |
| `switch item` | Brings the window of this list entry to the front, or minimises it |
| `show item` | Brings the window of this list entry to the front, and leaves it there |
| `start item` | Starts the program of this list entry, if the person allows it |
| `start notepad` | Starts a program. Needs permission, see below |
| `run name` | Calls that function of the panel's script |
| `wait 200` | Waits that many milliseconds |
| `mute item`, `use item`, `next output` | The sound of one program, and which speakers are in use. Needs permission |
| `volume +5`, `flip wifi`, `settings sound` | Changes something on the computer. Needs permission |

Shift and right click always opens Reshell's own menu, whatever a skin does with the right button. The control panel is
Reshell's own as well: a skin can neither open nor change it. The skin editor is a page of the control panel.

## Data

`{cpu}`, `{memory}`, `{time:HH:mm}`, `{volume}`, `{network}`, the list `apps`, and `item.` for the entry of a list. `my.` values belong to
the skin: sliders, fields and scripts write them. A value can be used in text, in conditions, and for any number
or colour that glides: `rotate = "{my.angle}"`. Only what a skin uses is read from the system. What Reshell does not have by itself comes from
[data sources](SOURCES.md), such as `{data.weather.temp}`, and what the person fills in is `{ask.town}`.

## Scripts

A panel can name one: `script = "toss.luau"`. It is written in Luau. It can read `data`, read and write `my`,
switch states, open panels, and set a timer with `after`.

- **Nothing else is within reach**: no files, network, programs or other parts of Windows.
- **Limits**: 50 ms for each call and 16 MB of memory for each panel. A script that goes over them is stopped. Its panel
  shows the last good content with a small warning, the message names file and line, and all others carry on.
- **Permissions**: `[permissions] programs = ["notepad"]` asks for exactly those. The person is asked once by
  Reshell itself, not by the skin. Another list means another question. Folders, web
  addresses, tasks and the clipboard history are asked for in the same way.

## What stays as it is

Save and it changes. A mistake keeps the last good version and names file and line, now for scripts as well.
Unknown names are errors with a suggestion. Files in format 1 have to be rewritten; the starter skin is.
