# Skin settings

**New to this? Begin with [your first widget](FIRST-WIDGET.md).** This page is for looking things up. Small whole skins to copy are in the [recipes](RECIPES.md).

| You want to | Look at |
|---|---|
| Begin a file, or change one without writing | [Top of the file](#top-of-the-file), [without writing](#changing-a-skin-without-writing) |
| Put a panel somewhere, on some screens | [Panels](#panels), [an ordinary window](#an-ordinary-window), [beside other skins](#beside-other-skins) |
| Show a text, picture, ring, slider or list | [Kinds of parts](#kinds-of-parts-type), [what all parts have](#settings-that-all-parts-have) |
| Change the look when something is so | [States](#states-when), [movement](#movement) |
| Do something at a click, a key or a time | [Triggers and actions](#triggers-on) |
| Show the time, the load, the battery or the network | [Live values](#live-values) |
| Change the volume, Wi-Fi or power | [The computer itself](#the-computer-itself) |
| Show music, files, notifications, tasks or the web | [Data sources](#data-sources) |
| Show, arrange or picture open windows | [Lists](#list-list), [live pictures](#live-picture-of-a-window-window), [the windows of your programs](#the-windows-of-your-programs) |
| Let people fill something in | [Ask](#what-the-person-fills-in-ask) |
| Colours for all skins, or several for one | [Themes](#themes), [the usual names](#the-usual-names) |

A skin is a folder with a file called `skin.toml`. Save the file and the screen changes at once.
It is a widget on the desktop, or a shell for a part of Windows such as the taskbar. See [the words we use](TERMS.md).

If the file has a mistake, the last good version stays and a message shows the line to fix.
To be rid of a part, delete it, or only its name in `content`. A name in `content` without a part is left out, and the rest is shown.
Reshell's control panel shows it as well. Check a skin without showing it: `cargo run -p reshell -- --check starter`.
A picture of it, with made-up windows and programs: `cargo run -p reshell -- --render starter starter.png --open`.
Glass says little on the plain ground of that picture. `--wallpaper lake.jpg` puts one of yours behind it.
It also says which texts do not fit where they stand.

A pack is a folder in `skins` that holds skins, such as `skins/neon/clock` and `skins/neon/dock`. The control panel lists it under its own name,
apart from the skins that come with Reshell and from your own. What is in it is up to whoever made it: a skin is a set of panels, and those can be anything.
A file `pack.toml` in the folder of the pack may say more, and nothing else can be in it:

```toml
name = "Neon"
author = "Ann"
version = "1.0"
licence = "MIT"
```

A skin that is alone in its folder can have one too.

**An icon for the pack:** put `icon.png` beside `pack.toml`, square, 256 by 256 for the best fit. The control panel shows it wherever it shows the pack: in the list on the left, on the first page, above its skins, and in "Add skins".
It is 20 pixels wide in the list, so use a few large shapes, and look at it on a dark and on a light ground. A pack without one, or with a file that is no picture, shows only its name.

To pass a skin or a pack on as one file, see [packages](SHARING.md).

The skins that come with Reshell are a pack too. The control panel calls it "Default". They lie in `skins` itself, such as `skins/dock`, and have no `pack.toml`.

**A picture for the control panel:** put `preview.png` beside `skin.toml`, 640 by 400 for the best fit. The card and the page of the skin show it whole, and a skin without one shows its colours.
A copy of a skin takes the picture along, so take a new one when it looks different. `python tools/make-previews.py starter` paints one of a skin in `skins`, with made-up windows and files and nothing of yours.

"Add skins" in the control panel installs a [package](SHARING.md#install-a-package), and opens the folder where packs and skins go. Each skin of a pack asks for what it may do like any other.

To start your own, copy a folder in `skins` and change it. "Make a copy" in the control panel does that for you, and puts a folder `base` into the copy. With it you can take over later what the original has got since: see [keep a skin up to date with its base](BASES.md).
"Live values" on its page, under "For makers of skins", shows what the skin reads while it runs.

What each one shows:

| Skin | Shows |
|---|---|
| [starter](../skins/starter/skin.toml) | A bar: list of windows, meters, clock |
| [bubble](../skins/bubble/skin.toml) | A second panel that bubbles out of the bar |
| [dock](../skins/dock/skin.toml) | Buttons that swell under the mouse, and windows that drop in |
| [toss](../skins/toss/skin.toml) | A widget you throw across the desktop, with a script |
| [notes](../skins/notes/skin.toml) | Your notes, in a list whose items fall into place, with a text field |
| [quick](../skins/quick/skin.toml) | Quick settings: volume, brightness, network and Bluetooth |
| [tray](../skins/tray/skin.toml) | The icons of programs beside the clock, with tooltips |
| [launcher](../skins/launcher/skin.toml) | A search for programs and in what you have copied, with the arrows and Enter, and a script that does sums |
| [start](../skins/start/skin.toml) | A Start panel: pinned, recent and all programs, search and power |
| [sound](../skins/sound/skin.toml) | Bars on the desktop that move with whatever plays |
| [charge](../skins/charge/skin.toml) | The batteries of your mouse, headset and so on, with a card when one is low |
| [mixer](../skins/mixer/skin.toml) | The volume of each program, your speakers and headphones, and the microphone |
| [player](../skins/player/skin.toml) | What is playing, with its cover and buttons, and the load of the graphics card |
| [files](../skins/files/skin.toml) | The files of your desktop in a panel, and the way into a folder and back |
| [desktop](../skins/desktop/skin.toml) | The files of your desktop on the wallpaper, in place of Windows' own icons |
| [stack](../skins/stack/skin.toml) | A dock with a stack of your newest downloads that opens from it |
| [island](../skins/island/skin.toml) | One pill whose content changes with what goes on: a song, a notification, the volume |
| [tasks](../skins/tasks/skin.toml) | What is on today and what there is to do, from Reshell and from connected calendars |
| [calendar](../skins/calendar/skin.toml) | The day and its month on the desktop, from a script, with what is on each day |
| [weather](../skins/weather/skin.toml) | The weather of your town on the desktop, from the web |
| [system](../skins/system/skin.toml) | Processor, memory, graphics card, network and disk on the desktop, with graphs of the last minutes |
| [news](../skins/news/skin.toml) | The newest from a site of your choice, whose address you fill in, and a click that opens a page |
| [notices](../skins/notices/skin.toml) | Your notifications behind a bell on the bar, to open or dismiss |
| [zones](../skins/zones/skin.toml) | Zones that you drop the windows of your programs into |
| [tiles](../skins/tiles/skin.toml) | Windows of your programs that arrange themselves |
| [tuck](../skins/tuck/skin.toml) | A bar on every screen that hides itself, with the windows of that screen, the keyboard language and a button for the desktop |

Several skins can be on together, such as the bar of `starter` with `notes` and `launcher`. Switch them on in the control
panel. See [Beside other skins](#beside-other-skins).

- Sizes are pixels at 100% display scale. Windows scaling is applied for you.
- Text goes in quotes. Numbers and true/false do not.
- Almost every setting is optional. The value in the Default column is used when you leave it out.
- A name that does not exist is an error, so a typo never fails silently.

## Changing a skin without writing

"Change its look" in the control panel shows the colours, sizes, places and movement of everything in the skin, with
sliders and colour pickers. What you change is written into this same file, so you can go back and forth between the
two. Your comments, the order and the layout of the file stay as they are.

- A name in grey is a setting that is not in the file. It shows what counts without it.
- The cross behind a setting takes it out of the file again.
- The text box takes everything that this page allows, also what the slider does not reach.
- While you choose a colour, a line in the picker says whether something with it gets hard to read, such as "2.9 to 1, needs 4.5". Below the
  colours of the skin is a list of the worst ones, and a click goes there. Text needs 4.5 to 1. Large text, symbols and the filled part of a
  meter need 3 to 1. "On a light wallpaper" means that the panel lets the wallpaper through: make its ground more solid, or use `backdrop = "frost"`.
- What a skin contains, what it does when clicked, and its texts are changed in the file.

## How a skin is made

A skin has **panels**, and panels hold **parts**. Each has a name. `content` says what is inside, in order.

```toml
format = 2
name = "Small"

[panel.bar]
place = "bottom"
content = ["hello", "clock"]

[part.hello]
text = "Hello"

[part.clock]
text = "{time:HH:mm}"
on.click = "flip big"

[part.clock.when.big]
text_size = 30
```

- To move a part, move its name in `content`. The same part can be used twice.
- `when` changes settings while something is true.
- `on` does something when something happens.
- The way from one look to the next is a spring.

## Top of the file

| Setting | Meaning | Default |
|---|---|---|
| `format` | Version of this format. Always 2. | 2 |
| `name` | Name of the skin. | "Unnamed" |
| `about` | What it is and what to do with it, in a sentence or two. The control panel shows it. | "" |
| `kind` | What it is for: "bar", "panel" (a button with a panel), "widget" (on the desktop all the time), "window", or "demo" for one that only shows what a skin can do. The control panel puts the skins of the pack "Default" into folders by it, and marks demos wherever they are. | none |
| `font` | Name of a font for all text: one that is installed, or one that the skin [brings](#fonts-that-a-skin-brings). Empty for the Windows font. | "" |
| `language` | The language of the names of days and months, such as "en", "de" or "pt-BR", for a skin whose own texts are in it. See [below](#days-and-months-in-your-language). One that Windows does not know gives English. | that of the person |
| `remember` | Names in `[my]` that are there again after a restart, such as `["view"]`. At most 30, a text of 2,000 characters, and a list of 200 entries. Reshell keeps them in `remembered.toml` beside your settings. A skin that sees your notifications or what you have copied cannot have any. | none |

| Section | Holds |
|---|---|
| `colors` | Colours with names of your own, such as `accent = "#7aa2f7"`. With the usual names a skin takes part in [themes](#themes). |
| `springs` | Movements with names of your own, such as `soft = { speed = 12, damping = 1 }`. |
| `my` | First values of your own, such as `size = 0.5` or `notes = ["one", "two"]`. Use them as `my.size`. |
| `data` | `load_every`: seconds between two readings of the load (0.5 to 60). Default 2. A group in it, such as `[data.song]`, is a [source](#data-sources) of more values. |
| `ask` | What the person fills in, such as a town or a key: `[ask.town]`. Use it as `ask.town`. See [What the person fills in](#what-the-person-fills-in-ask). At most 20. |
| `permissions` | `programs`: the programs that `start` may open, such as `["notepad"]`. At most 20. `control`: what it may change on the computer, see [below](#the-computer-itself). `launch`: true lets it start the installed programs that you choose in it. `tray`: true lets it pass your clicks on to the [icons beside the clock](#the-icons-beside-the-clock). `folders`: the [folders](#files-from--folder) whose names it shows, such as `["Desktop"]`. At most 20. `search`: the folders in which it [looks for files](#files-by-a-part-of-their-name-from--search), such as `["Documents"]`. At most 20. `change`: those of them in which it [changes files](#changing-files) when you say so, such as `["Desktop"]`. `web`: the [web addresses](#web-from--web) it gets data from, such as `["api.open-meteo.com"]`, and what it may [ping](#whether-something-answers-from--ping), such as `"ping 192.168.1.1"`. At most 20 together. `helpers`: the [programs of yours](#helpers-from--helper) whose answers it shows, by their names, such as `["gpu"]`. `notifications`: true lets it show your [notifications](#notifications-from--notifications). `clipboard`: true lets it show [what you have copied](#what-you-have-copied-from--clipboard), with `clipboard_pictures` the pictures as well, and with `clipboard_pins` it can pin texts. `windows`: true lets it [arrange the windows](#the-windows-of-your-programs) of your programs. `items`: the kinds of [events, tasks and notes](#events-tasks-and-notes-from--items) that it shows, such as `["event", "task"]`. `keep`: those of them that it may add, tick off and remove, such as `["task"]`. |
| `windows` | How it [arranges the windows](#the-windows-of-your-programs) of your programs: `[windows.main]`. At most 16. |
| `panel` | The panels: `[panel.bar]`. At most 32. |
| `part` | The parts: `[part.clock]`. At most 400. |

A colour is `"#rrggbb"` or `"#rgb"`, `"#rrggbbaa"` where the last two digits are the opacity (`00` clear, `ff`
solid), `"none"`, or a name from `[colors]`.

## Panels

| Setting | Meaning | Default |
|---|---|---|
| `content` | The parts in it. | empty |
| `place` | "top", "bottom", "left", "right", "center", a corner such as "top left", "mouse", "free", or "beside bar.clock" for a place next to a panel or a part in it. | "center" |
| `x`, `y` | With "free": where it is. Otherwise: how far it is moved from its place. | 0 |
| `width`, `height` | A number, "fit" for the size of the content, or "fill" for all there is. | "fit" |
| `margin` | Space to the screen edge, to the bar of a skin that is nearer to the edge, or to what it is beside. | 8 |
| `padding` | Space inside. One number, two (above and below, left and right) or four (clockwise from the top). | 12 |
| `gap` | Space between the parts. | 10 |
| `direction` | "row", "column", "grid" or "stack". | "row" at the top or bottom edge, else "column" |
| `columns` | How many columns a grid has, or "fit" for as many as there is room for. With "fit" and `align = "fill"` the parts in it share the room, and their `width` is the least that they get. | as square as it gets |
| `layer` | "desktop" below all windows, "normal" among them, "top" above them. | "top" |
| `screens` | "primary", "all", "others", or numbers from left to right such as `[1, 3]`. | the main screen |
| `open` | false starts with the panel closed. | true |
| `drag` | true lets the mouse move it: with "free" anywhere, at an edge along it, to the opposite edge and to other screens. | true for a bar at an edge that is open from the start, else false |
| `mouse` | false lets the mouse through to what is below, for a panel that only decorates. Nothing in it can be pressed, and `hover` does not come on. Screen readers still find it. It cannot have `drag`, `slide_away` or `window`. The person can choose the same [for a whole skin](#how-the-person-sees-it). | true |
| `handle` | The name of a part in the panel, such as `"strip"`: only pulling there moves the panel. Buttons in it still work. In a list with `choose = "click"` pulling beside the files then [draws a box](#several-files-at-once) that chooses them. | none: any place that does nothing else |
| `throw` | true lets it fly on when you let go. Or `{ friction = 1.6, bounce = 0.6 }`: `friction` 0.2 to 20 slows it down, `bounce` 0 to 1 is the speed it keeps at a wall. | false |
| `of` | "item" makes the panel about the entry of a list that opened it, such as a menu for a file. See [a menu for a file](#a-menu-for-a-file). | none |
| `peek` | true opens the panel by itself while the mouse rests on the button of a window, and closes it a moment after the mouse has left. It needs `of = "item"` and a place beside the entries of a list of windows. See [a look at a window](#a-look-at-a-window). | false |
| `keys` | true gives it the keyboard when you open or click it, and takes it away again when it closes. Its first text field is ready to type in. Tab and the arrows go from one button, slider or field to the next, Enter or Space uses it, Esc closes the panel. One that is open from the start stays open. | false |
| `shortcut` | true lets the shortcut of your choice open and close this panel. One panel at most. You choose the keys in the settings of the control panel, or on the page of the skin for this skin alone. They are off until then. | false |
| `windows_key` | true lets the Windows key, pressed alone, open and close this panel. One panel at most. The person has to switch it on in the settings of the control panel, and it is off until then. | false |
| `alt_tab` | true lets Alt+Tab open this panel in place of Windows' own. It needs a list with `of = "apps.recent"`. One panel at most. The person has to switch it on in the settings of the control panel, and it is off until then. | false |
| `reserve` | true keeps room at the edge, so maximised windows end where it begins, whether the Windows taskbar is hidden or not. | false |
| `window` | true makes it [an ordinary window](#an-ordinary-window): with a button on the taskbar, in Alt+Tab, and with a size that you change at its edges. | false |
| `explorer` | The name of a source with `folder = "Computer"`, such as "files". This window then opens in place of Explorer and shows the folder there, if you have [switched that on](#in-place-of-explorer). One panel at most, and only with `window = true`. | |
| `slide_away` | true lets a bar at an edge slide out when nobody needs it, and come back when the mouse goes to that edge. It stays while the mouse is on it, while it has the keyboard, and while a panel "beside" it is open. It lies over windows, so it cannot have `reserve`. | false |
| `shadow` | Strength of the shadow, 0 to 1. | 0.5 |
| `backdrop` | "blur" blurs what is behind it, "none" does not. "frost" is [frosted glass](FROST.md): the colours behind it stay strong. Give it a thin `background`, about 60% opaque: Reshell evens the light behind it, so text can still be read. "bent" is glass with a thick round edge that bends the wallpaper. It needs `layer = "desktop"`, and does not see moving wallpapers or icons behind it | "blur" |
| `clip` | false lets parts stick out of the panel. | true |
| `text_color` | Colour of the text in it. | "#f4f4f6" |
| `script` | Name of a `.luau` file beside the skin. See [scripts](SCRIPTS.md). | none |

A panel has a dark see-through `background` and a `radius` of 14 unless you say otherwise.

### How the person sees it

Two things are not in the skin, because they belong to whoever uses it. Both are on the page of the skin in the control panel, take effect at once
and are kept in Reshell's `settings.toml`.

- **Size**, 50% to 300%, on top of the scale of the screen. It is also in Reshell's own menu, with Shift and a right click on a panel. The settings have one size
  for all skins, and a skin with a size of its own does not follow it. Your skin sees a smaller or larger screen: 1920 by 1080 pixels are 1280 by 720 at 150%.
  So let wide things use `"fill"`, and look at it once in another size: `cargo run -p reshell -- --render starter starter.png --zoom 150`.
- **Clicks go through** to what is below, off by default. It is not offered for a skin that has a bar with something to press, a bar with `slide_away`, or a window with `window = true`.
  The way back is the icon beside the clock, and then the page of the skin.

### An ordinary window

```toml
[panel.files]
window = true
label = "My files"
width = 900
height = 600
content = ["down", "shut"]

[part.down]
text = "Minimise"
on.click = "minimise files"

[part.shut]
text = "Close"
on.click = "close files"
```

- It has a button on the taskbar and is in Alt+Tab, under the name in `label`. Other windows lie over it and it over them, whichever was used last.
- You move it by any place in it that does nothing else, or only by the part in `handle`, and pull its edges and corners to change its size. Reshell keeps both. `width` and `height` are what it has at first.
  "Put it back" on the page of the skin in the control panel forgets them.
- It starts out with `place = "free"` in the middle of the screen, `layer = "normal"`, `drag = true`, `keys = true` and `margin = 0`. `x` and `y` give it another place at first.
- Give the parts inside `width = "fill"` or `height = "fill"`, or they do not follow when its size changes.
- Esc does not close it. `"open files"` also brings it back from the taskbar.
- There is no title bar and no button to close it, unless the skin has them, as above. Windows' own snapping does not work, but Reshell has the same:
  drop it at the left or right edge of the screen for that half, near a corner for a quarter, and at the top to fill the screen. Pulling it away gives it its old size back.
  `"snap left files"` and `"snap right files"` do it by a key or a button, and once more puts it back.
- `"maximise files"` lets it fill the screen without the taskbar, or go back to the size from before. A double click on a free place at its top does the same.
  Pulling it away from there gives it its old size back. `maximised` is a state of its panel and of all parts in it, such as for a button with another symbol.

### In place of Explorer

A panel with `window = true` and `explorer = "files"` can open wherever Windows would open a folder in Explorer: from the desktop, from another program, or with Windows and E.
`files` is the name of a source with `folder = "Computer"`. The skin `explorer` does this.

**A skin only says which panel it is. You switch it on**, in the settings of the control panel with "Open folders in Reshell", or with a button in the skin: `on.click = "take folders"`.
That is `replace_explorer = true` in `settings.toml`, and it is off until then.
The skin also needs your permission to see the names of all files and folders.

- The button alone changes nothing: Reshell asks in a window of its own, says what still opens in Windows Explorer, and waits for a yes. No timer, script or key press of a program can give it.
- While folders open in a window of this skin, the state `takes_folders` is on, and the same action gives them back to Windows at once: `when.takes_folders = { text = "Back to Windows Explorer" }`.
- A folder that opens while the window is there gets a new [tab](#tabs-and-more-windows) in it. With several windows, in the one that you used last.
- Home and This PC open as "Computer".
- The Recycle Bin and the folders of a computer that you have allowed open here as well, if the skin has the [permission for them](#other-computers).
- What stays with Explorer: the Control Panel, a phone, a ZIP file, the list of computers under "Network", and any computer that you have not allowed yet.
- "Show in Explorer" of another program opens the folder here, with the file chosen. `"reveal item"` in this window itself still goes to Explorer.
- With the switch on, the window does not open by itself when Reshell starts, also with `open = true`.
- The window has an icon of its own that looks like a folder, and stands in lists of `programs` as "Explorer (Reshell)", with the name of the skin. While folders open in it, "File Explorer" there has that icon and opens it.
- With several such skins, the one that was switched on first opens the folders.
- Nothing in Windows is changed. When Reshell quits or crashes, folders open in Explorer again.

### Beside other skins

A skin knows nothing of others and needs nothing for them. When two want the same thing, **the one that was switched on
first keeps its place**:

- **An edge**: bars at one edge stand side by side, in the order they were switched on. That holds for panels at "top",
  "bottom", "left" and "right" that are open from the start. When there is no more room, a bar stands in a second row,
  further in. A person can drag bars to other places, and the others make way. `drag = false` keeps yours from being
  dragged. All bars at an edge have one middle, except those with `margin = 0`, which touch the edge. A person can join
  bars. Then yours may get as thick as another one, in its colours, with straight ends where they meet.
- **The desktop**: panels with `place = "free"` line up with each other while a person drags one, and make way for it. The person can also choose several and put them in a group. Your skin needs nothing for that and does
  not learn of it. One with `drag = false`, `screens` or `window = true` is never moved for another one. When your panel gets larger, or opens where another one is, the lower one steps aside until there is room again. Two panels of your own skin that lie on each other stay so until the person drags one.
- **`shortcut`, `windows_key` and `alt_tab`**: the first skin with such a panel gets the keys. One with keys of its own leaves the shortcut to the next.
- **`reserve`**: windows leave room as far as the last bar that asks for it.

Which panel lies on top is another matter: the skin that was used last, within its `layer`. A switched-off skin forgets
its values under `my` and its states. Where its panels were dragged to is remembered, until someone presses "Put it back"
in the control panel.

## Settings that all parts have

They also count for panels, except `align`, `near` and `mouse`.

| Setting | Meaning | Default |
|---|---|---|
| `type` | What it is, see below. A part with only `text` needs none. | "text" |
| `width`, `height` | A number, "fit" or "fill". | "fit" |
| `x`, `y` | Moves it without making room. | 0 |
| `scale` | Size from its middle, 0 to 10. | 1 |
| `rotate` | Degrees, clockwise. | 0 |
| `opacity` | 0 to 1. | 1 |
| `radius` | Roundness of the corners. | 0 |
| `background` | One colour, or two for top and bottom: `["#223", "#112"]`. | none |
| `border`, `border_width` | Colour and thickness of the outline. Two colours are for top and bottom, like light on glass: `["#ffffff70", "#ffffff10"]`. With one colour a panel fades to a third of it at the bottom, and a part does not. | none, 1 |
| `padding` | Space inside. | 0 |
| `align` | Its place across the row or column, or in the stack: "left", "center", "right", "top", "bottom", a corner, "start", "end" or "fill". | "center" |
| `label` | What a screen reader says. | its text |
| `move`, `delay` | How it moves, see below. | |
| `near` | Grows as the mouse comes closer: `{ reach = 120, zoom = 1.5 }`. `reach` is how far away it feels the mouse, `zoom` how large it gets. | none |
| `mouse` | false lets the mouse through to what is behind, for tooltips and decoration. | true |

`x`, `y`, `width`, `height`, `scale`, `rotate`, `opacity`, `radius`, `shadow` and colours also take a live value:
`rotate = "{my.angle}"`.

## Kinds of parts: `type`

### Text: `"text"`

| Setting | Meaning | Default |
|---|---|---|
| `text` | What to show. `\n` starts a new line. Can contain live values. | required |
| `text_size` | 6 to 400. | 13 |
| `text_weight` | 100 to 900. 400 is normal, 700 bold. | 400 |
| `color` | Colour of the text. | the panel's `text_color` |
| `text_align` | "left", "center" or "right". "justify" lets all lines of wrapped text end at both sides, except the last one of a paragraph. | "center" |
| `font`, `italic`, `text_shadow` and more | [How letters look](#how-letters-look). | |
| `wrap` | true breaks long text into lines. With a `height` it gets as many lines as fit, and then dots. With false and `width = "fill"` one line takes what the others leave, and ends in dots when that is too little. | true in a column |
| `pull` | true lets the person pull the edge of this part to make it wider or narrower, such as the side of a window. It is for something with a `width` in a row, and the edge is the one towards what fills the row (`width = "fill"`). Reshell keeps the width for the next time, and a double-click brings back yours. When the window or the screen gets smaller, the part gets narrower by itself, so that what fills the row keeps some room. Tab goes to the edge as well, and the arrows move it. | false |
| `least_width` | The part with `pull = true` gets no narrower than this by hand, 20 to 800. Without `pull`, a part or a field with a `width` gets narrower by itself, down to about this, when the row that it is in has something that fills it and too little room. | 120 |
| `shrink` | true shortens the text when a list runs out of room. A row or column with a `width` can have it too: then it gets narrower, such as tabs. | false |

`text_size`, `text_weight` and `color` on a holder count for everything in it.

#### How letters look

These work on text, on text fields, and on panels and holders, where they count for everything inside. They also work in states.

| Setting | Meaning | Default |
|---|---|---|
| `font` | Name of a font for this text. | the `font` of the skin |
| `italic` | true for slanted letters. A font that has none is slanted by Windows. | false |
| `letter_spacing` | More room between letters, or less: -5 to 50. | 0 |
| `text_case` | "upper" or "lower" shows all of it in capitals or in small letters. A screen reader says the words as you wrote them. "none" in something that has another one from its holder. Not for text fields. | "none" |
| `text_shadow` | A colour for a soft shadow that keeps text readable on a wallpaper, or more: `{ color = "#000000c0", x = 0, y = 1, blur = 4 }`. `x` and `y` move it, -20 to 20. `blur` is how soft it is, 0 to 20. | "none" |
| `text_outline` | Colour of a line around the letters. It lies behind them. | "none" |
| `text_outline_width` | How thick that line is, 0.5 to 8. | 1 |

- **For text on the wallpaper** a dark shadow helps light letters: `text_shadow = "#000000c0"`.
- A shadow and an outline take no room, so nothing moves when they come and go. Their colours glide, as `color` does. The rest of them changes at once.
- With only a colour, a state keeps the softness and the place that the part gave its shadow.
- A panel cuts off what is outside of it. A shadow that is to stick out needs `clip = false` there, or some `padding`.

#### Fonts that a skin brings

Put the `.ttf` or `.otf` file beside your `skin.toml`, as you do with a picture. Then use the name of the family, as Windows shows it when you open the file: `font = "Inter"`.
In a pack, fonts for all of its skins go into a folder called `fonts`, beside the folders of the skins.

- Only this skin sees them. Nothing is installed in Windows, and two skins can bring different fonts with the same name.
- The nearest one counts: a font beside the skin, then one of the pack, then one that is installed.
- Save the file again and the text changes. Switch the skin off and the font is gone.
- A file has at most 16 MB, and all fonts of a skin together 64 MB. There can be 40 of them. A file with several fonts in it (`.ttc`) or one made for websites (`.woff2`) does not work.
- `reshell --check` says when a font is neither with the skin nor installed. The Windows font takes its place then.
- You need the right to pass a font on. Many free ones have it in their licence, such as the SIL Open Font License. The fonts of Windows do not.

### Holders: `"row"`, `"column"`, `"grid"`, `"stack"`

They hold other parts in `content`: beside each other, below each other, in a grid, or on top of each other.
`gap` is the space between them (default 6), `columns` belongs to a grid (in a wide one, places that are not taken stay free), and `stagger` lets them move one after
the other.

`scroll` set to true on a row, column, grid or list keeps it inside the room there is. The mouse wheel moves what does not
fit, and a thin line at the right shows how far you are. `bar` is the colour of that line, "none" hides it. Such a list
needs no `more`. A slider in there does not turn with the wheel. `most_height` is a number: with it, it gets no higher than
that, and what does not fit scrolls.

### List: `"list"`

One copy of a part for every entry.

| Setting | Meaning |
|---|---|
| `of` | "apps" for the open windows, "apps.here" for those on the screen of this panel, "apps.recent" for all with the one used last first, "apps.pinned" for the [programs that you pinned](#pinned-programs-and-numbers-on-buttons) and then all other windows, "programs" for the installed programs (see below), "tray" for the icons beside the clock, "screens" for the [screens](#the-screens), a list of your own such as "my.notes", or a [source](#data-sources) such as "data.song". |
| `each` | The part to repeat. In it, `item.` is the entry: `{item.title}`. |
| `more` | The part that stands for the entries that do not fit. `{more}` is their number. |
| `find` | A text of your own, such as "my.search". Only entries that fit it are shown, the best first. The arrows and Enter work from the field with this text. When the panel has only one field, they do so too if a script makes this text from what is typed, as in the `launcher` skin. |
| `most` | Never more entries than this, 1 to 500. Default 200. |
| `indent` | In a [tree](#a-tree-of-folders): how much further to the right each level stands. Default 14. |
| `choose` | true lets you choose several files with Ctrl and Shift. `"click"` does the same, and a click alone chooses too: only a double click does what the skin says. Only for a source with `from = "folder"`. See [several files at once](#several-files-at-once). Default false. |
| `drag` | true lets you pull entries of the list. With `of = "tray"`, "apps.pinned", "programs.pinned" or the tabs of a folder source they go to [another place in it](#putting-entries-in-another-order). Of a source with `from = "folder"` files go to another panel or program, see [dragging files](#dragging-files). Default false. |
| `drop` | true lets you drop files into it. That needs `change` in the permissions. Default false. |
| `none` | The part to show when there are no entries. |
| `heads` | The part that stands above each group, when a source with `from = "folder"` has a `group`. See [groups](#groups-of-files). In a list of your own those with the same `item.group` one after the other are a group. It does not go together with `find` there. |
| `direction` | "row", "column" or "grid". Without it the one of the holder. |

A window has `item.title`, `item.minimised`, `item.active` and `item.attention`, which holds from when the window asks for attention until someone looks at it. It also has `item.open`, `item.pinned` and `item.notices`, [explained below](#pinned-programs-and-numbers-on-buttons). An entry of your own has the fields the script gives
it, or `item.text` when you write the list in `[my]`. A program has `item.name` and `item.pinned`, and an icon beside the clock `item.name` and `item.tip`. With a field `id` an entry glides when the order changes.

The installed programs come in several lists:

| `of` | Shows |
|---|---|
| "programs" | All of them, those you started last first. The one for a search |
| "programs.names" | All of them by name |
| "programs.recent" | Those you started last from Reshell |
| "programs.pinned" | Those you pinned, in that order. `"pin item"` pins one, and does it again to let it go |

The pins belong to you, not to the skin, so each skin with such a list shows the same ones.

Together with a field, `find` makes a search, as in the `launcher` skin:

```toml
[permissions]
launch = true

[my]
search = ""

[panel.start]
keys = true
content = ["search", "found"]
on.open = "empty my.search"

[part.search]
type = "field"
value = "my.search"
width = 300

[part.found]
type = "list"
of = "programs"
find = "my.search"
most = 8
each = "program"
direction = "column"

[part.program]
text = "{item.name}"
on.click = ["start item", "close start"]
when.picked = { color = "#8ab4f8" }
```

One entry of such a list is `picked`, the first one to begin with. The up and down arrows in the field pick another,
and Enter clicks it unless the field has an `on.enter` of its own. The programs you started last come first until
something is typed.

### Putting entries in another order

With `drag = true` a person can pull an entry of `tray`, "apps.pinned", "programs.pinned" or [tabs](#tabs-and-more-windows) to another place in its list. The order of tabs is only kept while their window is there. The others
make way, and the new order stays, also after a restart. It is one order for all skins.

- `when.dragged` of the entry is how it looks in the hand, such as `when.dragged = { scale = 1.1 }`.
- Pulling an entry does not move the panel. Leave some room beside the entries to pull the panel by.
- Of "apps.pinned" only the pinned programs can be moved, each with its windows.
- With the keyboard it is Alt, Shift and an arrow, in a panel with `keys = true`.

### Pinned programs and numbers on buttons

With `of = "apps.pinned"` a list begins with the programs that you pinned to the bar, in their order, each with its windows. Then come all
other windows. A pinned program that is not open is there too, so its button stays in its place.

```toml
[permissions]
launch = true                               # a click starts a pinned program that is not open
notifications = true                        # for item.notices

[part.apps]
type = "list"
of = "apps.pinned"
each = "app"

[part.app]
type = "stack"
content = ["icon", "number"]
on.click = "switch item"
on.right_click = "pin item"
when."not item.open" = { opacity = 0.6 }

[part.icon]
type = "icon"
of = "item"

[part.number]
text = "{item.notices}"
align = "top right"
opacity = 0
when."item.notices > 0" = { opacity = 1 }
```

- `"pin item"` pins the program of a window, or lets it go. It works in every list of windows and in a panel about a window. What is
  pinned belongs to you, not to the skin, so all such lists show the same. The Start menu has pinned programs of its own.
- `item.open` holds when there is a window. `item.pinned` holds when its program is pinned. For a program without a window
  `item.title` is its name.
- `item.notices` is how many new notifications its program has: those that came since it was last in front. Go to the program, and it is 0.
  Those from before Reshell started do not count. Each counts once, at the first window of the program. A skin gets only the numbers, and only when you allow it to see notifications. Windows does not know the numbers that some programs paint
  on their own taskbar button.

### The screens

A list with `of = "screens"` has one entry for each screen, from left to right. It needs no permission. `on.click = "pick item"`
in it picks that screen for the brightness, and the same click again or `"pick all"` anywhere lets it go.

| Write | Shows |
|---|---|
| `{item.name}` | Its name, such as "MSI MAG272CQR", or "Screen 2" when it does not say |
| `{item.number}`, `{item.main}` | Its number as in `screens`, and whether it is the main one |
| `{item.width}`, `{item.height}` | Its size in pixels |
| `{item.brightness}`, `{item.picked}` | Its brightness in per cent, a dash when it does not answer, and whether it was picked |
| `{item.scale}`, `{item.hertz}` | The scale in per cent, and how often it draws in a second |

### The icons beside the clock

A list with `of = "tray"` has the icons that programs keep beside the clock, also those that Windows hides behind its
arrow. They come and go as the programs do.

```toml
[permissions]
tray = true

[panel.icons]
content = ["all"]

[part.all]
type = "list"
of = "tray"
each = "one"
direction = "grid"
columns = 5

[part.one]
type = "icon"
of = "item"
size = 16
label = "{item.name}"
on.click = "press item"
on.right_click = "press item"
```

- `item.name` is the first line of what the program says about its icon, `item.tip` all of it.
- `"press item"` does what the same click does in Windows. In `on.click` that is a left click, and two quick ones are a
  double click. In `on.right_click` it is a right click, so the menu of the program opens. It works nowhere else.
- Showing the icons needs no permission, clicking them does. Once you have allowed it, Reshell asks each program how it
  wants its clicks. A few programs do not answer. Their icon is shown and does nothing.
- A name or picture is from the moment the program last told Reshell. It can be a little old.

### Icon: `"icon"`

Write `of = "item"` for the icon of the window, program, tray icon or file in a list. Or give `symbol` a character of the Windows icon font by its
code, such as "E713". `size` sets width and height together, `color` the colour of a symbol. Default size: 24, a
symbol 16.

`thumbnail = true` beside `of = "item"` shows what is in a file instead: a picture, a film, a PDF, whatever Windows has a picture of. It is for lists of files. Until
the picture is there, and for files that have none, it is the icon.

- Reshell makes one only for what can be seen, in a small process of its own. A file that breaks it takes nothing else with it.
- Files that are only online are not fetched for it.
- The skin cannot see the picture, only show it.

### Picture: `"image"`

`file` is a .png, .jpg or .svg picture in the folder of the skin, such as "cat.png". `size`, or `width` and `height`. Default 64.

`of = "data.song.cover"` shows the picture that a [source](#data-sources) gives, or `of = "item.cover"` in a list of one. So do the `pictures` of a source from the [web](#web-from--web). A `file`
beside it stands in while there is none.

**A drawing**, a file that ends with .svg, is painted for the size that it has on the screen, so it is sharp however large it gets. `color = "ink"` paints all of it in one colour, and follows
the theme. That is for drawings of one colour, such as icons. Without `color` a drawing keeps its own colours. For .png and .jpg there is no `color`.

- It can be made of `path`, `rect`, `circle`, `ellipse`, `line`, `polyline`, `polygon`, `g`, `defs`, `linearGradient`, `radialGradient` and `clipPath`, with colours, lines and opacity.
- Not supported: text, `<style>`, `use` and `symbol`, patterns, masks, filters, markers, dashed lines, movement and other pictures inside it. Reshell then keeps the last good version of the skin and
  names the file, the line and what to do. `reshell --check` says the same. In Inkscape "Plain SVG" helps, and in Illustrator "Presentation Attributes". Turn letters into paths first.
- Scripts, links, a DOCTYPE and entities are refused, because a drawing can come from anybody. Titles and the notes of drawing programs are left out.
- It can have 1 MB, 2,000 shapes that are 32 deep inside each other, 200 settings for each, and 50 uses of a `clipPath`.

Animated GIFs are not supported, and will not be: one that moves keeps the computer busy as long as it can be seen, and looks the same in every theme. Use [movement](#movement) or a [script](SCRIPTS.md) with shapes, drawings and symbols.

### Live picture of a window: `"window"`

In a list of "apps", or in a panel about one of its entries, it shows what that window looks like right now. `width` and `height`, by default 240 by 150. The window keeps its
shape, in the middle of the part.

```toml
[panel.all]
content = ["windows"]

[part.windows]
type = "list"
of = "apps.recent"
each = "one"
direction = "grid"
columns = 3

[part.one]
type = "column"
content = ["picture", "title"]
on.click = "show item"

[part.picture]
type = "window"

[part.title]
text = "{item.title}"
```

- It needs no permission. Windows itself paints the picture: neither Reshell nor a skin or script ever has it.
- **It lies above everything else in the panel**, so put titles and buttons beside it. An icon behind it is seen for as long as there is
  no picture.
- It has no round corners and does not turn. `radius`, `background` and `border` belong to the part behind it.
- A minimised window shows what it looked like last.

### A look at a window

A panel with `peek = true` shows itself while the mouse rests on the button of a window. It goes along when the mouse goes to the next button,
and stays while the mouse is on it. A click on the button, or another panel that opens there, puts it away.

```toml
[panel.bar]
place = "bottom"
content = ["apps"]

[part.apps]
type = "list"
of = "apps"
each = "app"

[part.app]
type = "icon"
of = "item"
on.click = "switch item"

[panel.look]
peek = true
of = "item"                                 # item is that window
place = "beside bar.app"                    # app is the part that the list repeats
content = ["title", "live"]
on.click = "show item"

[part.title]
text = "{item.title}"

[part.live]
type = "window"
```

A menu about a window works the same way without `peek`: `of = "item"`, `open = false`, and `on.right_click = "open menu"` on the button.

### What is in a file: `"preview"`

In a panel with `of = "item"`, or in a list of the [chosen files](#what-is-chosen), it shows the file that this is about: pictures, PDF, text, and whatever else the preview of Explorer can show on
your computer. `width` and `height`, by default 480 by 360.

```toml
[permissions]
folders = ["Desktop"]

[data.desk]
from = "folder"
folder = "Desktop"

[panel.files]
content = ["all"]
keys = true

[part.all]
type = "list"
of = "data.desk"
each = "file"
choose = true

[part.file]
text = "{item.name}"
on.space = "open look"

[panel.look]
of = "item"
open = false
keys = true
content = ["title", "inside"]
on.space = "close look"
on.click_outside = "close look"

[part.title]
text = "{item.name}"

[part.inside]
type = "preview"
width = 700
height = 500
```

- Click into the list, go to a file with the arrow keys or choose it with Ctrl and a click, and press Space. In the panel with the preview the arrow keys go to the next file of the list and
  the one before. Tab goes from button to button there. Space or Esc closes it.
- **The skin never learns what is in the file**, and neither does a script. The leave to show the folder is all it needs.
- First comes the picture that Windows has of the file, or its icon. When Windows has a preview handler for that kind of file, that follows in its place as soon as it has something to show, and you can scroll in it. Some take a few seconds.
- **A file from the internet shows only its picture**, as in Explorer. "Unblock" in the properties of the file changes that.
- A file that is only online is not downloaded for it. That one, a folder and a shortcut show their icon.
- **It lies above everything else in the panel**, as the picture of a window does, and it has no round corners. The panel needs `layer = "top"`, which is the default, or `window = true`.
- The [files](../skins/files/skin.toml) skin has one.

### Shape: `"shape"`

`shape` is "box", "circle" or "figure". A figure has `points`, such as [[0, 0], [20, 0], [10, 15]]. It is filled with
`background`, or drawn as a line when `line` gives its thickness. `size` sets width and height together.

### Meter: `"meter"`

| Setting | Meaning | Default |
|---|---|---|
| `value` | "cpu", "memory", a value of a [source](#data-sources) from 0 to 100 such as "data.gpu.value", or a value of your own from 0 to 1. | required |
| `shape` | "bar", "ring" or "arc", a part of a ring. | "bar" |
| `fill` | Colour of the used part. `background` is the rest. | "#7aa2f7" |
| `direction` | Where a bar gets longer to: "right", "left", "up" or "down". | "right" |
| `thickness` | Of the line of a ring or an arc. | 3 |
| `from`, `to` | Where an arc begins and ends, in degrees from -360 to 360. 0 is the top, 90 the right side. When `to` is the smaller one, it goes the other way round. They can be 360 apart at most. | -135, 135 |

A bar is 48 by 4 unless you give a size, or 4 by 48 when it goes up or down. A ring and an arc are 20 by 20.

### Graph: `"graph"`

It shows how a value went over time:

```toml
[part.load]
type = "graph"
value = "cpu"
shape = "area"
width = 200
height = 40
fill = "#7aa2f7"
```

| Setting | Meaning | Default |
|---|---|---|
| `value` | What to follow, as in a meter: "cpu", "memory", a value of a [source](#data-sources), or one of your own. | required, or `values` |
| `values` | Up to 4 of them in one graph, such as `["data.down.value", "data.up.value"]`. | none |
| `shape` | "line", "area", which also fills what is below the line, or "bars". The bars of several values stand beside each other. | "line" |
| `keep` | How many samples it shows, 10 to 600. | 60 |
| `every` | Seconds between two samples, 0.5 to 3600. | as often as the value is read, or 2 |
| `least`, `most` | The values at the bottom and at the top. `most = "fit"` makes the largest one that is shown the top, for a value without a limit, such as network traffic. | 0, and 100, or 1 for `my.`, `item.`, `ask.` and the values of `sound` |
| `direction` | Where new samples come in: "right" or "left". | "right" |
| `smooth` | true draws a curve in place of straight lines. It never goes higher or lower than the samples. | false |
| `line` | Thickness of the line, 0 to 100. An area with 0 has no line, and then its colour is as you wrote it. With a line it has a quarter of its strength. | 1.5 |
| `fill` | The colour. | "#7aa2f7" |
| `fills` | A colour for each of the `values`. Without it each one is fainter than the one before. | none |

It is 120 by 40 unless you give a size. `background`, `border` and `radius` are for the box behind it, and `padding` is the room between the box and the lines.
With round corners give it some `padding`, because the lines are not cut off at them.

- **It remembers only what could be seen.** While its panel is closed, covered or minimised, or a full-screen program is in front, nothing is sampled and
  nothing wakes the computer. That time is a hole in the graph afterwards, as long as it was. It is not filled with a line that nobody measured. After a restart, or a change of the skin, a graph begins again.
- A reading that is missing is a hole as well, and not a zero.
- Graphs of the same value share their samples, on all screens, and nothing is read twice for them. One that asks more often than the value is read shows
  the same reading again. For the processor and the memory that is `load_every` under `[data]`.
- It is painted again only for a new sample. For a line of 60 samples that took 0.01 milliseconds on the PC it was tried on, and 0.08 for 600, besides laying out the panel.
  It does not slide in between: that would keep the graphics card busy all the time.
- In a list, `value = "item.value"` gives each entry a graph of its own, such as one for each processor core. It works in a list of a source, of "screens" and of your own. In a list of
  your own give the entries an `id`, so that each keeps its past when their order changes. A skin can follow 512 values at a time.
- A screen reader says the `label`, or else the newest sample.
- `--render` paints a past that is made up from the name of the value and always the same.

### Slider: `"slider"`

`value = "my.volume"` is the value it sets, 0 to 1. `knob` is the size of the button (default 16), `fill` its
colour. It takes all the width there is. The mouse wheel moves it as well.

In a list of your own, `value = "item.level"` sets that field of the entry. A text field can do the same.

`value = "volume"` or `value = "brightness"` sets the one of the computer. That needs permission, see
[below](#the-computer-itself).

### Text field: `"field"`

`value = "my.name"` is the text that is typed. `placeholder` is a faint hint while it is empty. Click it to
type. Esc leaves it. Enter does `on.enter`, or leaves when there is none. Text settings work as for text, except `text_case` and "justify".

### Room: `"space"`

`size` is a number, or "flex" for all the room that is left. A flex space on both sides puts a part in the middle.

## States: `when`

```toml
[panel.bar]
content = ["cpu"]

[part.cpu]
text = "{cpu}%"

[part.cpu.when.hover]
scale = 1.1

[part.cpu.when."cpu > 80 and not hover"]
color = "#ff7a90"
```

- Built in: `hover`, `pressed`, `dragged`, `open`, `closed`, `focus` for what has the keyboard, `first` and `last` in a
  list, `picked` in a list with `find`, `chosen` in a list with `choose`, and `undoable` while there is a
  [change of files](#changing-files) to take back. `receiving` for a list, or a folder in it, while you hold
  [files](#dragging-files) over it that would go there. `maximised` in [an ordinary window](#an-ordinary-window) that fills the screen.
  `takes_folders` while folders open [in this skin](#in-place-of-explorer) and not in Explorer.
- Your own: any other name, switched by an action or a script.
- `today.open` looks at another panel, `app.hover` at a part around this one.
- Values: `item.minimised`, `cpu > 80`, `my.name == "Bo"`. Use `<`, `<=`, `>`, `>=`, `==`, `!=`, `and`, `or`, `not`
  and brackets. Put anything with more than a name in quotes.
- When two apply, the later one in the file wins.
- A panel that gets out of the way when the mouse comes: `when.hover = { opacity = 0.1 }`. It still takes the clicks. For one that never does, use `mouse = false`.
- `when.closed` of a panel is where it comes from as it opens, and where it goes as it closes.
- `new` is where a part comes from as it appears, `gone` where it goes as it leaves: `[part.app.when.new]`.

`glide` on a panel, holder or list is one highlight that travels to the child for which the condition holds:
`[part.apps.glide.hover]`. It takes `background`, `border`, `border_width`, `radius`, `opacity` and `move`.

## Movement

| Setting | Meaning | Default |
|---|---|---|
| `move` | A name from `[springs]`, a spring such as `{ speed = 20, damping = 0.5 }`, or "none". | a gentle one |
| `speed` | 1 to 200. 5 is slow, 40 very quick. | 18 |
| `damping` | 0.1 to 4. Below 1 it bounces, 1 stops cleanly, above 1 it creeps in. | 1 |
| `delay` | Milliseconds to wait before it sets out. | 0 |
| `stagger` | On a holder: milliseconds between one child and the next. | 0 |

A `move` in a state counts for the way into that state. If animation effects are off in Windows Settings,
everything moves at once.

## Triggers: `on`

```toml
[permissions]
programs = ["notepad"]

[panel.bar]
content = ["button"]
on.timer = { every = 60, do = "flip blink" }

[part.button]
text = "Notes"
on.click = ["set busy", "start notepad", "wait 500", "clear busy"]
on.change = { of = "cpu", do = "flip blink" }

[part.button.when.busy]
opacity = 0.5
```

| Trigger | When |
|---|---|
| `click`, `right_click` | The mouse clicks it. Shift and right click always opens Reshell's own menu. |
| `middle_click` | The mouse wheel is pressed on it. |
| `scroll_up`, `scroll_down` | The mouse wheel turns on it. |
| `hover`, `leave` | The mouse comes and goes. |
| `timer` | Again and again: `every` is the number of seconds (at least 0.1), `do` the action. Only while it can be seen. |
| `change` | The value in `of` is different: `do` is the action. |
| `open`, `close` | Panel only: it opens or closes. When it then does something outside of the skin, such as starting a program, [commands from other programs](COMMANDS.md) cannot open it. |
| `click_outside` | Panel only: a click somewhere else while it is open. |
| `drag`, `drop`, `wall` | Panel only: it is picked up, let go, or hits the edge of the screen in flight. |
| `slide` | Slider only: its value changes. |
| `enter` | Field only: the Enter key. |
| `space` | The Space key, in a panel with `keys = true`: at what the keyboard is at, or else at the entry that was [chosen](#several-files-at-once) last, or in the panel. Without it Space does what a click does, and so it does on a button inside the part that has it. |
| `made` | The person has just made this new file or folder here. `on.made = "open naming"` asks for its name at once. |
| `key` | Keys that are pressed together, such as `on.key."ctrl+c" = "copy item"`, in a panel with `keys = true`, at the same place as `space`, or in the panel. See [keys of your own](#keys-of-your-own). |

An action is one of these. A list of them is done one after the other.

| Action | Does |
|---|---|
| `"open today"`, `"close today"`, `"toggle today"` | Opens or closes a panel. |
| `"minimise files"` | Sends [an ordinary window](#an-ordinary-window) down to the taskbar. |
| `"maximise files"` | Lets it fill the screen, or gives it back the size from before. |
| `"snap left files"`, `"snap right files"` | Gives it that half of the screen, or the place and size from before when it is there already. |
| `"set loud"`, `"clear loud"`, `"flip loud"` | Switches a state on this part or panel. `"set clock.loud"` on another. |
| `"switch item"` | Brings the window of this list entry to the front, or minimises it. Starts a pinned program that has none. |
| `"show item"` | Brings the window of this list entry to the front, and never minimises it. Only in `on.click`. |
| `"start notepad"` | Starts a program from `programs`. |
| `"start item"` | Starts the program of this list entry. Only in `on.click`. |
| `"press item"` | Clicks the icon beside the clock of this list entry. Only in `on.click` and `on.right_click`. |
| `"pin item"` | Pins the program of this list entry, or lets it go. In a list of windows, or a panel about one, it is pinned to the bar. In a list of [what you have copied](#what-you-have-copied-from--clipboard) the text stays, also after a restart. Only in `on.click` and `on.right_click`. |
| `"open item"` | Opens the file or folder of this list entry, as Explorer would, also one that a [search](#files-by-a-part-of-their-name-from--search) has found, or goes to the window of the program that sent this [notification](#notifications-from--notifications). Only in `on.click`. |
| `"reveal item"` | Shows the file or folder of this list entry in Explorer, marked. Only in `on.click` and `on.right_click`. |
| `"copy item"` | Puts the file or folder of this list entry on the clipboard, as Explorer does. Paste it wherever files can go. A text of the [clipboard history](#what-you-have-copied-from--clipboard) is put back on the clipboard. Only in `on.click` and `on.right_click`. |
| `"copy_path item"` | Puts the path of the file or folder on the clipboard as text, in quotes, as "Copy as path" in Explorer does. Only in `on.click`, `on.right_click` and `on.key`, as the next four. |
| `"properties item"` | Opens Windows' own window with its properties. |
| `"windows_menu item"` | Opens Windows' own menu for it, at the mouse, with what other programs have added, such as 7-Zip, Git, "Open with" and "Send to". Delete, cut, copy, rename and shortcuts are left out, because the actions here do that with "Undo" and without deleting for good. |
| `"choose all"`, `"choose none"`, `"choose others"` | Chooses files in a list with [choose](#several-files-at-once) in this panel. |
| `"type find"` | The keyboard goes to the text field `[part.find]`. `"type none"` ends typing, so the keys are for the files again. |
| `"add task my.line"`, `"add note my.line"` | Keeps what is in this text of your own as a new [task or note](#events-tasks-and-notes-from--items). With `on my.day` after it, it is for the day in that text. Only in `on.click`, `on.right_click` and `on.enter`, and not after a `wait`. The next three are for the two clicks only. |
| `"finish item"` | Ticks off the task of this list entry, or takes the tick away again. |
| `"remove item"` | Removes the task or note of this list entry. |
| `"undo remove"` | Puts back the one that was removed last. |
| `"read items"` | Reads everything that is [connected](CONNECTIONS.md) again at once, for all skins. By itself Reshell reads the web every 15 minutes. Only in `on.click` and `on.right_click`, and only in a skin with a source that has `from = "items"`. |
| `"visit item"` | Opens the page of this list entry from the [web](#web-from--web) in the browser. Only in `on.click`. |
| `"link item"` | Makes a shortcut to the file or folder, beside it. |
| `"cut item"` | Puts it on the clipboard to be moved to where you paste it, here or in another program. This one, the one above and the eight below [change files](#changing-files). |
| `"rename item"` | Gives the file of this panel the name that you typed. Also in `on.enter` of the field. |
| `"recycle item"` | Puts the file or folder of this list entry into the Recycle Bin. |
| `"restore item"` | Puts this list entry of the [Recycle Bin](#the-recycle-bin) back to where it was. |
| `"paste desk"` | Brings the files on the clipboard into the folder that the [source](#files-from--folder) `desk` shows here. |
| `"new_folder desk"` | Makes a new folder there. |
| `"new_file desk txt"`, `"new_file desk item"` | Makes a new file there with this ending, or of the kind of this entry of a list of [new files](#new-files). |
| `"compress item"` | Puts the file or folder, or all that are chosen, into a new ZIP file beside it, which then asks for its name (`on.made`). |
| `"extract item"` | Takes everything out of a ZIP file into a new folder beside it. Nothing is written over. |
| `"undo change"` | Takes the last change of files by this skin back. |
| `"enter item"` | Shows what is in the folder of this list entry. Opens it when it is no folder. Only in `on.click`. |
| `"unfold item"`, `"fold item"`, `"toggle item"` | Shows what is in the folder of this entry of a [tree](#a-tree-of-folders) below it, or not any more. `toggle` does either. Only by a click or a key. |
| `"up desk"` | Goes back out of a folder of the [source](#files-from--folder) `desk`. |
| `"back desk"`, `"forward desk"` | To the folder that this panel showed before, and forward again. See [the whole computer](#the-whole-computer). |
| `"go files item"` | To the folder of this list entry, or to this part of the way in an address bar. In a list of your own it goes to the `path` of the entry. Only in `on.click`, `on.right_click` and `on.enter`, as the next two. |
| `"go files Downloads"` | To one of Windows' own folders, to "Computer" or to the ["Recycle Bin"](#the-recycle-bin). Only for a source with `folder = "Computer"`. |
| `"go files around"` | To the folder that this file was [found in](#finding-files-in-the-folders-inside). |
| `"go files my.path"` | To the folder whose path is in this text, such as one that you have typed. Only for a source with `folder = "Computer"`. |
| `"explorer files"` | Opens the folder that is shown in Windows' own Explorer. Only for a source with `folder = "Computer"`, and only by a click or a key. |
| `"take folders"` | Lets folders open [in this skin](#in-place-of-explorer) in place of Windows Explorer, after a question by Reshell, or gives them back. Only in `on.click`. |
| `"tab files new item"` | The folder of this list entry in a new tab. There is more, see [tabs](#tabs-and-more-windows). Only by a click or a key, as the next one. |
| `"another window"` | The panel `window` once more, in a [window of its own](#tabs-and-more-windows). |
| `"dismiss item"` | Dismisses the notification of this list entry, or takes this text out of the clipboard history, or puts this question away without an answer. Only in `on.click` and `on.right_click`. |
| `"dismiss news"` | Dismisses all notifications that the [source](#notifications-from--notifications) `news` has. With a source of [what you have copied](#what-you-have-copied-from--clipboard) it empties the history. Only in `on.click` and `on.right_click`. |
| `"answer 1"` | Presses the first button of the [question](#questions-from--questions) of this list entry. Up to `"answer 5"`. Only in `on.click`. |
| `"windows start"` | Opens Windows' own Start, as Ctrl and Esc do. A hidden Windows taskbar comes out with it. Only in `on.click`. |
| `"show desktop"` | Puts all windows down, or brings them back. Only in `on.click`. |
| `"next language"` | Asks the program in use to take the next keyboard language that Windows has. Only in `on.click`. |
| `"mute item"` | Mutes the program, output or microphone of this list entry, or lets it be heard again. See [each program by itself](#each-program-by-itself-from--mixer). Only in `on.click`, `on.right_click` and `on.middle_click`, as the next three. |
| `"use item"` | Uses this output or microphone from now on. |
| `"next output"` | Goes on to the next output, such as from the speakers to the headphones and back. |
| `"mute microphone"` | Mutes the microphone in use, or lets it be heard again. |
| `"empty my.search"` | Makes a text of your own empty. |
| `"run add"` | Calls this function of the panel's script. |
| `"wait 300"` | Waits so many milliseconds. |
| `"volume 50"`, `"volume +5"`, `"flip muted"` and others | Changes something on the computer, see below. |

The first time a skin wants to start a program or change something on the computer, Reshell asks you once for
everything in `permissions`. Another list means another question. In `programs` stands the name of a program, such as `notepad`, or the full path of its
file. A web address, an address such as `ms-settings:`, or a program on another computer is refused. To change your answer, open Reshell's control panel: click its icon beside the clock.

### Keys of your own

```toml
[permissions]
folders = ["Desktop"]
change = ["Desktop"]

[data.desk]
from = "folder"
folder = "Desktop"

[panel.files]
window = true
content = ["list"]
on.key."ctrl+v" = "paste desk"
on.key."ctrl+a" = "choose all"

[part.list]
type = "list"
of = "data.desk"
each = "file"
choose = "click"

[part.file]
text = "{item.name}"
on.click = "open item"
on.key."delete" = "recycle item"
```

The two side buttons of a mouse press `alt+left` and `alt+right` in the panel under the mouse, so a skin that goes back and forward with these keys does so with the buttons too.

- They work only while the panel has the keyboard. For keys that open a panel from anywhere, see `shortcut`.
- What a part says goes for what the keyboard is at in it, or else for the entry that was [chosen](#several-files-at-once) last. What the panel says always goes.
- Write `ctrl`, `alt` and `shift` with a `+`, then a letter, a digit, `f1` to `f12`, `enter`, `tab`, `backspace`, `delete`, `insert`, `home`, `end`, `pageup`, `pagedown`, `left`, `right`, `up` or `down`.
- A letter, a digit and what moves through a panel need `ctrl` or `alt`. Not both, because on many keyboards that types a sign. Alt and F4 always closes.
- While somebody types in a field, Ctrl and A, C, V, X or Z, Delete, Backspace and the arrows belong to the field.
- A key that is held down does it once. Everything that needs a click works here as well.

## The computer itself

```toml
[permissions]
control = ["volume", "wifi"]

[panel.sound]
content = ["loud", "wifi"]

[part.loud]
type = "slider"
value = "volume"
width = 200

[part.wifi]
text = "Wi-Fi"
on.click = "flip wifi"
when."not wifi" = { opacity = 0.5 }
```

| In `control` | Allows |
|---|---|
| `"volume"` | `"volume 50"`, `"volume +5"`, `"volume -5"`, `"flip muted"`, and a slider with `value = "volume"` |
| `"mixer"` | `"mute item"`, `"use item"`, `"next output"`, `"mute microphone"`, and a slider with `value = "item.volume"`, for [each program by itself](#each-program-by-itself-from--mixer) |
| `"brightness"` | `"brightness 80"`, `"brightness +10"`, and a slider with `value = "brightness"` |
| `"wifi"` | `"set wifi"`, `"clear wifi"`, `"flip wifi"` |
| `"bluetooth"` | `"set bluetooth"`, `"clear bluetooth"`, `"flip bluetooth"` |
| `"settings"` | `"settings wifi"` opens that page of Windows Settings. The others: `network`, `bluetooth`, `sound`, `display`, `power`, `notifications`, `notification_access`, `clipboard`, `colors` for light and dark, `background` for the wallpaper, and `home` for its first page |
| `"power"` | `"power lock"`, `"power sleep"`, `"power sign_out"`, `"power restart"`, `"power shut_down"`. Only in `on.click` |
| `"media"` | `"media play"`, which also pauses, `"media next"` and `"media previous"`, for the player that is in use |
| `"notifications"` | `"dismiss item"` and `"dismiss news"`, for your [notifications](#notifications-from--notifications) |
| `"answers"` | `"answer 1"` to `"answer 5"`, and `"dismiss item"`, for [questions](#questions-from--questions) |

- Showing a value needs no permission.
- Before each `power` action Reshell asks the person, in its own window and words. No skin can leave that out.
- `brightness` shows the one of the main screen, or of the first other screen that answers when the main one does not. It
  sets every screen that answers to the same level, until one is picked in a list of the [screens](#the-screens): then it
  is the one of that screen alone, in all skins. Screens do that over their cable. Some do not, and the built-in
  screen of a laptop does not yet.
- What the computer does not have, or does not say, shows as a dash. `wifi >= 0` is true when there is Wi-Fi, on or off.
- Turning the volume up ends muting. Switching things on and off and opening pages works 5 times in 10 seconds at most.

## Live values

| Write | Shows |
|---|---|
| `{cpu}`, `{memory}` | Processor load and memory in use, in per cent |
| `{memory.used}`, `{memory.free}`, `{memory.total}` | Memory in GB |
| `{volume}`, `{muted}` | Volume in per cent, and whether the sound is off |
| `{sound.output}` | The name of the output for sound that is in use, such as "Speakers (USB Audio)" |
| `{brightness}` | Brightness in per cent, of the main screen if it answers, or of the one that was picked |
| `{brightness.screen}` | The name of the screen that was picked for it. Empty while it is for all of them, so `not brightness.screen` is true |
| `{battery}`, `{battery.charging}` | The battery in per cent, and whether it is charging. A dash without one, so `battery >= 0` is true when there is one |
| `{battery.left}` | How many minutes the battery lasts, as Windows reckons. A dash while it charges and when Windows does not say. `{battery.left:span}` shows "1 h 35 min" |
| `{power.plugged}`, `{power.mode}` | Whether the computer is plugged in, and the power mode: "battery saver", "best power efficiency", "balanced", "better performance", "best performance", "game mode" or "mixed reality" |
| `{network}`, `{network.kind}` | The name of the connection, and "wifi", "cable", "mobile", "other" or "none". Without the internet behind it, only "wifi" and "mobile" count as a connection |
| `{network.address}`, `{network.address6}` | The address of this computer in the network that is in use, such as 192.168.1.20, and the one of the newer kind. A dash without one. It is not the address that the internet sees |
| `{wifi}`, `{bluetooth}` | Whether it is switched on |
| `{time:HH:mm}` | The time or date in a format of your choice |
| `{hour}`, `{minute}`, `{weekday}`, `{day}`, `{month}` | Numbers, for conditions. Sunday is weekday 0 |
| `{week.first}` | The day that a week begins with in Windows, as a number like `{weekday}`: 1 is Monday |
| `{uptime}` | Minutes since Windows started, with the time asleep. `{uptime:span}` shows "3 h 12 min" or "2 d 4 h". With "Fast startup", shutting down does not begin it again, a restart does |
| `{computer}`, `{user}` | The name of this computer, and the name that you sign in to Windows with |
| `{apps}` | How many windows are open |
| `{language}`, `{language.name}` | The keyboard language of the program in use, such as "EN" and "English (United Kingdom)" |
| `{system.light}`, `{system.accent}` | Whether programs are light, and the accent colour, as chosen in Windows Settings under Colours. Such as `when."system.light" = { background = "white" }` and `border = "{system.accent}"` |
| `{item.title}`, `{my.size}`, `{more}` | The entry of a list, a value of your own, entries that do not fit |
| `{data.song.title}` | What a [source](#data-sources) says |
| `{ask.town}` | What the person [filled in](#what-the-person-fills-in-ask). Empty until then |

Time codes: `HH` `H` 24-hour, `hh` `h` 12-hour with `tt` for AM or PM, `mm` minutes, `ss` seconds,
`dddd` Saturday, `ddd` Sat, `dd` `d` day, `MMMM` December, `MMM` Dec, `MM` `M` month, `yyyy` `yy` year.
Put words inside a time in single quotes: `{time:'week of' d MMM}`. Write `{{` or `}}` to show a brace.

A colon after any other value says how to write it:

| Write | Shows |
|---|---|
| `{data.gpu.value:0}`, `{memory.used:0.00}` | A number with so many digits after the point, 6 at most |
| `{item.value:size}` | Bytes as KB, MB, GB or TB |
| `{uptime:span}` | Minutes as a length of time: the two largest of days, hours and minutes |
| `{item.day:ddd d MMM}` | A date in the time codes above, for a text such as `2026-12-27` or `2026-12-27T12:30` |

A value that does not fit, such as a word where a number should be, is shown as it is.

`uptime`, `computer` and `user` alone in a condition are states of a skin, as any word there is: write `uptime >= 60`, or `computer == "Desk"`.
One with a dot, such as `battery.left`, is a value, unless the skin has a panel or a part of that name.

### Days and months in your language

`{time:dddd d MMMM}` and `{item.day:ddd}` name days and months in the language of the "Regional format" in Windows, as the clock of Windows does.
The order and the other words are those of the skin. A skin whose texts are English can stay English throughout with `language = "en"` at the top of the file.
In every kind of English, the short names are those above. `tt` is always AM or PM. Pictures of `--render` are in English.

For a calendar, `{week.first}` says which day comes first. The [calendar](../skins/calendar/calendar.luau) shows how a script lines up its days with it.

Only what the skin shows is read. Showing seconds costs a little work every second instead of every minute.

## Data sources

A source gives a skin values that Reshell does not have by itself. This one shows what is playing, and how busy the graphics card is:

```toml
[permissions]
control = ["media"]

[data.song]
from = "media"

[data.gpu]
from = "counter"
counter = '\GPU Engine(*engtype_3D)\Utilization Percentage'
join = "sum"
every = 2

[panel.bar]
content = ["song", "gpu"]

[part.song]
text = "{data.song.artist}: {data.song.title}"
on.click = "media play"
when."not data.song.playing" = { opacity = 0.5 }

[part.gpu]
text = "Graphics {data.gpu.value:0}%"
```

`from` says what kind it is. The name is yours, except that `data` has names of its own in scripts, such as `cpu`, and those are taken.

| `from` | Reads | New reading |
|---|---|---|
| "media" | What is playing | When it changes |
| "counter" | A performance counter of Windows: graphics card, disks, network traffic | `every` so many seconds, 1 to 3600. Default 2 |
| "folder" | The names in a folder, never what is in the files | When it changes |
| "search" | The names of files in some folders and in all folders inside them | When other letters are typed |
| "notifications" | The notifications that Windows has kept, with all they say | Every 3 seconds |
| "questions" | What waits for your answer: new notifications with buttons, and programs that ask | When it changes. Notifications as above |
| "clipboard" | The texts in Windows' clipboard history, and the pictures | When it changes |
| "new_files" | The kinds of files that Windows and the programs offer to make, see [new files](#new-files) | Once, when a panel that shows it opens |
| "items" | Events, tasks and notes, those in Reshell and those in everything that you have connected | When something in them changes, and at midnight |
| "web" | JSON or [news](#news-read--feed) from one web address | `every` so many seconds, 60 to 86400. Default 900 |
| "ping" | Whether something answers in the network, and how fast | `every` so many seconds, 5 to 3600. Default 30 |
| "sound" | How loud the sound of the computer is now, from low to high tones | About 30 times a second while something plays |
| "mixer", "outputs", "microphones" | The volume of each program, and your speakers, headphones and microphones | When something about them changes |
| "batteries" | How full the batteries of your mouse, headset, keyboard and controllers are | Every 5 minutes, and when something is plugged in |
| "helper" | What a [program of yours](HELPERS.md) says | When it says something new, 10 times a second at most |

A source is read only while a panel that shows it is open. Skins with the same source share one reading. A skin can have at most 20 sources.

Every source also has these:

| Value | Meaning |
|---|---|
| `data.song.waiting` | There is no answer yet |
| `data.song.failed` | The last try went wrong. The last answer stays. The page of the skin in the control panel says why |
| `data.song.age` | Minutes since the last answer |

### What is playing: `from = "media"`

- Values: `title`, `artist`, `album`, `app` for the name of the player, `playing`, `position` and `length` in seconds, and `cover`, a picture for
  `type = "image"`.
- They are those of the player that Windows thinks is in use. A list with `of = "data.song"` has all players, and each entry has the same values.
- Not every player says everything. What it leaves out is a dash.
- `position` changes every second, so showing it costs a little. The others cost nothing between two songs.
- Showing it needs no permission. The buttons need `control = ["media"]`.

### Counters: `from = "counter"`

`counter` is the English name of the counter, on every Windows. Write it in single quotes. `join` says what to do when a `*` in it finds several:

| Written | Gives |
|---|---|
| No `*` | `{data.gpu.value}` |
| A `*` and `join` set to "sum", "max" or "average" | `{data.gpu.value}`, one number made of all |
| A `*` and no `join` | A list for `of = "data.gpu"`. An entry has `item.name` and `item.value`. At most 500 |

| Counter | Is |
|---|---|
| `\GPU Engine(*engtype_3D)\Utilization Percentage` with "sum" | Load of the graphics card in per cent |
| `\PhysicalDisk(_Total)\Disk Bytes/sec` | What all disks read and write. Show it with `:size` |
| `\Network Interface(*)\Bytes Total/sec` with "sum" | Network traffic. `Bytes Received/sec` is what comes in, `Bytes Sent/sec` what goes out |
| `\LogicalDisk(C:)\% Free Space` | How much of a disk is free, in per cent. `every = 60` is often enough |
| `\LogicalDisk(C:)\Free Megabytes` | The same in megabytes, as a plain number. `:size` counts bytes, so it does not fit here |
| `\Processor(*)\% Processor Time` | Load of each processor core, as a list |
| `\System\Processes` | How many programs and services run |

- To find others, run `typeperf -q` in a terminal. It lists them in the language of your Windows, and a skin needs the English names.
- With a `*`, Windows' own total `_Total` is left out, because it would count everything twice.
- A counter for every process, `\Process(*)\...`, is slow to read. Give it an `every` of 5 or more.
- Windows has no counter for temperatures that works on every computer.

### Files: `from = "folder"`

This shows the desktop, the newest first. A click goes into a folder, or opens a file:

```toml
[permissions]
folders = ["Desktop"]

[data.desk]
from = "folder"
folder = "Desktop"
sort = "changed"

[panel.files]
content = ["here", "list"]

[part.here]
text = "{data.desk.here}"
on.click = "up desk"

[part.list]
type = "list"
of = "data.desk"
each = "file"

[part.file]
type = "row"
content = ["icon", "name"]
on.click = "enter item"

[part.icon]
type = "icon"
of = "item"

[part.name]
text = "{item.name}"
```

| Setting | Meaning | Default |
|---|---|---|
| `folder` | "Desktop", "Documents", "Downloads", "Pictures", "Music", "Videos", "Recent" for [what was opened lately](#places-of-your-own), or a full path on this computer in single quotes, such as `'D:\Photos'`. "Computer" has [all disks](#the-whole-computer) in it, and "Recycle Bin" [what was deleted](#the-recycle-bin). Write the same in `folders` under `permissions`. | required |
| `sort` | "name", "changed" for the newest first, "size" for the largest first, or "kind". Or a text of your own, such as "my.sort", that says one of them. With a `-` before it, as in "-name", it is the other way round. | "name" |
| `only` | Only files with these endings, such as `["png", "jpg"]`. Folders stay. At most 50. | all |
| `hidden` | true shows what Windows hides as well. Or a value of your own, such as "my.hidden", that says so. | false |
| `find` | A text of your own, such as "my.find". Only files whose names fit it are shown. | all |
| `deep` | true looks for that text in all folders inside as well. Or a value of your own, such as "my.deep". Needs `find`. See [finding files](#finding-files-in-the-folders-inside). | false |
| `filter` | Only some kinds of files, such as `["pictures", "today"]`. Or a text of your own, such as "my.filter", that has them with spaces between. See [filters](#filters). | all |
| `group` | Files that belong together stand together: by "name", "kind", "changed" or "size", or a text of your own. With a `-` before it the last group comes first. See [groups](#groups-of-files). | none |

| An entry has | |
|---|---|
| `item.name` | Its name. A shortcut has no ending, as in Explorer |
| `item.short` | The same without its ending, as Windows shows it to those who want none |
| `item.hidden` | Whether Windows hides it. Good for `when."item.hidden" = { opacity = 0.5 }` |
| `item.online` | Whether what is in it is not on this computer |
| `item.kind` | "folder", "file" or "link". A link is a shortcut, or a folder that really is somewhere else |
| `item.ending` | Such as "png", in small letters |
| `item.size` | Bytes. Show it as `{item.size:size}`. A folder has none |
| `item.changed` | When, for codes such as `{item.changed:dd/MM HH:mm}` |
| `item.folder` | Where a file that was found in a folder inside lies, such as "2026\Rome". Empty for one that is right here |
| `item.from` | The folder that something in the [Recycle Bin](#the-recycle-bin) was in. Only in "Computer" and "Recycle Bin" |
| `item.group`, `item.group_count` | The name of its group, and how many are in that |
| `item.chosen` | How many files a menu is about. Only in a panel with `of = "item"` |

- **Reshell asks you first**, once for the skin. Until you have said yes, the source stays `waiting`.
- A skin sees names and never paths, but for ["Computer"](#the-whole-computer). Files that are hidden are left out, unless `hidden` says otherwise. The files of Windows itself, which are "hidden" and "system", never show.
- `{data.desk.here}` is the name of the folder that is shown. Each panel has a place of its own, so two panels can show two folders. A panel
  that opens begins at the folder that you allowed, and `"up desk"` never goes above it.
- `{data.desk.depth}` is how many folders below that one it is, so 0 for the first. It is good for a button that goes back:
  `opacity = 0` and `when."data.desk.depth > 0" = { opacity = 1 }`.
- `{data.desk.count}` is how many entries there are.
- `"open item"` does what a double click in Explorer does, with all of Windows' own warnings. A folder that really is somewhere else opens in Explorer.
- At most 20,000 entries are kept, the first ones by `sort`. Of a long list only what is near the part that can be seen is made, so `most = 20000` is fine. `{data.desk.more}` is how many were left out. A list shows as many as its `most` says.
- **Files that are only online stay there** until somebody opens one, as OneDrive has them. They have the icon of their kind. For a picture of what is in a file see [`thumbnail`](#icon-icon).
- When a folder inside goes away, the panel shows the one around it. When the first one does, the names from before stay and the source has `failed`.
- Nothing is read again until something changes, and a folder that changes all the time is read once a second at most.
- While a panel shows a folder inside another one, Windows does not let anybody rename the outer one. A USB stick can only be taken out safely when no open panel shows it.
- What Windows puts on the desktop for all users is in a folder of its own, `'C:\Users\Public\Desktop'`. The `desktop` skin shows both.
- A skin cannot hide Windows' own icons on the desktop. The person does that in the settings of the control panel.

#### Finding files in the folders inside

With `find` and `deep` the list shows what fits in this folder and in all folders inside it, and `find` in the list itself shows at once what is there already.
Give both the same text:

```toml
[permissions]
folders = ["Documents"]

[my]
find = ""

[data.docs]
from = "folder"
folder = "Documents"
find = "my.find"
deep = true
group = "changed"

[panel.docs]
content = ["seek", "all", "said"]
width = 400
height = 300

[part.seek]
type = "field"
value = "my.find"

[part.all]
type = "list"
of = "data.docs"
each = "doc"
heads = "when"
find = "my.find"
choose = "click"
direction = "column"
width = "fill"
height = 200
scroll = true

[part.doc]
text = "{item.name}  {item.folder}"
height = 24
on.click = "enter item"
on.right_click = "go docs around"

[part.when]
text = "{item.group}"
height = 28

[part.said]
text = "{data.docs.count} found, {data.docs.chosen} chosen, {data.docs.chosen_size:size}"
when."data.docs.busy" = { text = "Still looking" }
```

- It begins with two letters. Until then, and when the text is empty, the folder is shown as ever.
- `{data.docs.busy}` holds while it looks, and what it has found so far is shown meanwhile. `{data.docs.deep}` holds while the list is what was found below.
- It finds up to 5,000 files and looks for a minute at most. `{data.docs.whole}` holds when it has seen everything.
- `"go docs around"` goes to the folder that the file lies in, as "Open file location" does. Only in a list of this source, and in a panel about a file of it.
- Everything else works on a file further down as on any other: opening, renaming, copying, the Recycle Bin and Undo.
- It does not go into folders that really are somewhere else, nor into those that Windows hides, unless `hidden` says so.

#### Filters

| Words | |
|---|---|
| `folders`, `documents`, `pictures`, `films`, `music`, `archives`, `programs`, `shortcuts`, `others` | What it is |
| `today`, `yesterday`, `week`, `month`, `year`, `older` | When it was changed. "week" is this week without the two days, and so on |
| `empty`, `tiny`, `small`, `medium`, `large`, `huge`, `gigantic` | How large: nothing, up to 16 KB, 1 MB, 128 MB, 1 GB, 4 GB, and more |

Words of one row mean either of them, and words of different rows have to be true together. So "pictures films today" shows the pictures and films of today.

#### Groups of files

With `group` the files that belong together stand together, and each has `item.group`, such as "Last week" or "Pictures". `heads` in the list names a part that stands above each group.
`item` in it is the first file of the group.

- The list needs `scroll = true`, and the part under `each` a `height` in numbers.
- While the list shows the best fits for a text first, there are no groups. They come back as soon as the source has looked for the text itself.

#### What is chosen

`{data.docs.chosen}` is how many files are chosen in this panel, and `{data.docs.chosen_size:size}` their size together. That is a dash while a folder is among them, because Windows does not say how large a folder is.
`of = "data.docs.chosen"` is a list of them. With `most = 1` it is a pane beside the files that says more about one, and it can have a [preview](#what-is-in-a-file-preview) in it.

#### The whole computer

With `folder = "Computer"` the first folder has the disks of this computer in it, and everything on them can be reached from there. This is
a small file window with an address bar:

```toml
[permissions]
folders = ["Computer"]

[my]
path = ""

[data.files]
from = "folder"
folder = "Computer"

[panel.window]
content = ["back", "way", "path", "list"]

[part.back]
text = "Back"
opacity = 0.4
when."data.files.back" = { opacity = 1 }
on.click = "back files"

[part.way]
type = "list"
of = "data.files.way"
each = "step"
direction = "row"

[part.step]
text = "{item.name}"
on.click = "go files item"

[part.path]
type = "field"
value = "my.path"
on.enter = "go files my.path"

[part.list]
type = "list"
of = "data.files"
each = "file"

[part.file]
text = "{item.name}"
on.click = "enter item"
```

- **The permission is larger than for one folder**, and the question says so: the skin sees the names of all files and folders and where they
  are. It never sees what is in a file.
- `data.files.way` is a list of the folders from "Computer" down to the one that is shown. An entry has `item.name`, and `item.last` for the one that is
  shown. Any folder source has it.
- `{data.files.path}` is the same as a path, such as `C:\Users`. Only "Computer" has it.
- `data.files.back` and `data.files.forward` hold when there is a folder to go back or forward to. Any folder source has them. Each panel has a
  way of its own, and forgets it when it closes.
- A disk is an entry with the kind "disk". `item.size` is how large it is, `item.free` how much is free, and `item.used` how full it is, from 0 to 1, as a
  meter wants it.
- What is typed can be a path, `%TEMP%` and the like, or the name of one of Windows' own folders. For a file it is the folder where the file is. When
  there is no such folder, Reshell says so.
- A drive with nothing in it is left out. A disk that comes or goes shows after 5 seconds at most.
- `data.files.going` holds while Reshell looks for a folder that was named or typed. Another computer can take long to answer.
- For other computers and the Recycle Bin the skin needs [more than this permission](#other-computers).
- No [search](#files-by-a-part-of-their-name-from--search) looks through all of "Computer".

#### Other computers

```toml
[permissions]
folders = ["Computer", "Network"]
change = ["Computer", "Network"]
```

- With `"Network"` beside `"Computer"`, what is typed can be a path such as `\\nas\Photos`, and `\\nas` alone has all folders that this computer shares.
- **Reshell asks you once for each computer**, before anything is asked there. Windows signs in there with your account, and that computer sees which folders are
  opened. So no skin can go to a computer that you have not named and allowed. You can take that back in the control panel.
- Disks that are such a folder, with a letter that you have given them in Explorer, stand among the others. They have no `item.size` and no `item.free`.
- Changing files there is a question of its own, `change = ["Network"]`. Most of these folders have no Recycle Bin. Then Reshell deletes nothing and says so.
- A computer that is slow or switched off holds up nothing else: the window goes on, and `data.files.going` or `data.files.waiting` holds meanwhile.
- Files there have the icon of their kind and no thumbnail. A list is read again every 10 seconds, because other computers do not always say when something changes.
- Reshell does not ask for a name and a password. When a computer wants one, open it in Explorer once: `"explorer files"` is the way there.
- Reshell does not look for the computers around you. Explorer has them under "Network".

#### The Recycle Bin

```toml
[permissions]
folders = ["Recycle Bin"]
change = ["Recycle Bin"]

[data.bin]
from = "folder"
folder = "Recycle Bin"
sort = "changed"

[panel.bin]
content = ["all"]

[part.all]
type = "list"
of = "data.bin"
each = "one"

[part.one]
text = "{item.name}, was in {item.from}"
on.right_click = "restore item"
```

- It has what you have deleted on all disks of this computer. `item.changed` is when it was deleted, and `item.from` the folder that it was in.
- With `folder = "Computer"` and both names in `folders`, `"go files Recycle Bin"` shows the same in a file window. Putting back then needs `change = ["Computer"]`.
- `"restore item"` puts it back, with all that are chosen. A folder that is gone is made again, and when the name is taken it gets another one. "Undo" takes it back.
- Nothing in it can be opened, copied or changed before it is back. A preview shows what is in a file.
- Reshell does not empty it and deletes nothing in it. `"explorer files"` opens it in Windows' own Explorer, which can.

#### A tree of folders

`of = "data.places.tree"` is a list of the folders of a source with those that are inside them, as at the left side of Windows' own Explorer:

```toml
[permissions]
folders = ["Computer"]

[data.files]
from = "folder"
folder = "Computer"

[data.places]
from = "folder"
folder = "Computer"
filter = ["folders"]

[panel.window]
content = ["tree"]

[part.tree]
type = "list"
of = "data.places.tree"
each = "branch"
indent = 14

[part.branch]
type = "row"
content = ["turn", "name"]
on.click = "go files item"
when."item.path == data.files.path".background = "#ffffff22"

[part.turn]
text = ">"
on.click = "toggle item"
when."item.open".text = "v"
when."item.empty".opacity = 0

[part.name]
text = "{item.name}"
```

- Give the tree a source of its own, as here. It begins at the folder of that source wherever the files are, and `filter = ["folders"]` leaves the files out.
- An entry has all that a file in a list has, and `item.level`, from 0 for the first ones, `item.open` while it is unfolded, and `item.empty` when it is unfolded and
  nothing is in it. In a tree of "Computer" it also has `item.path`, the full path.
- `indent` is how much further to the right each level stands. Without it that is 14.
- In a panel with `keys = true` the right arrow unfolds the folder that the keyboard is at, or goes into it. The left arrow folds it, or goes to the folder around it.
- All that can be done with a file in a list works here: a menu, `drag`, `drop` onto a folder. Only `choose` does not.
- What is not unfolded is not read. News in a folder further in shows after 2 seconds, because Reshell does not hold these folders open.

#### Places of your own

- **Pinned folders** are a list of your own with a `path` in each entry, such as `pins = []` under `[my]`. `"go files item"`, `"tab files new item"` and `"another window files item"` go to that path. Reshell looks at it as if
  you had typed it, so it is not a way around a permission.
- In a panel with `of = "item"` about a file of "Computer", `item.path` is its full path. A function of the script can keep it: `table.insert(all, { id = event.item.path, name = event.item.name, path = event.item.path })`.
  With `remember = ["pins"]` it is there after a restart.
- **What was opened lately** is in the folder "Recent", where Windows keeps a shortcut to each file and folder: `folder = "Recent"`, `sort = "changed"`, `filter = ["shortcuts"]`. It is asked for by its own name, because it says what you did in all programs.
  `"open item"` opens the file, and `item.short` is its name.
- The skin [explorer](../skins/explorer/skin.toml) has both.

#### Tabs and more windows

```toml
[data.files]
from = "folder"
folder = "Computer"

[permissions]
folders = ["Computer"]

[panel.window]
window = true
content = ["tabs", "plus", "list"]
on.key."ctrl+t" = "tab files new"
on.key."ctrl+w" = "tab files close"
on.key."ctrl+n" = "another window files here"

[part.tabs]
type = "list"
of = "data.files.tabs"
each = "tab"
direction = "row"

[part.tab]
text = "{item.name}"
on.click = "tab files show item"
on.middle_click = "tab files close item"
when."item.shown".background = "#ffffff22"

[part.plus]
text = "+"
on.click = "tab files new"

[part.list]
type = "list"
of = "data.files"
each = "file"

[part.file]
text = "{item.name}"
on.click = "enter item"
on.middle_click = "tab files behind item"
```

- `data.files.tabs` is the list of the tabs in this panel. An entry has `item.name`, and `item.shown` for the one that is shown. Any folder source has it.
- With `drag = true` the person can put the tabs in another order. With `drop = true` files go into the folder of the tab that they are dropped on, which needs `change` like any other list.
- A tab keeps how far its files were scrolled and which of them were chosen.
- Each tab has its own folder and its own way back and forward. Values in `my` belong to the panel. At most 50 tabs.

| Action | What it does |
|---|---|
| `"tab files new"` | A new tab with the first folder of the source. |
| `"tab files new item"` | With the folder of this list entry. In place of `item` also `here`, `Downloads` or `my.path`, as after `go files`. |
| `"tab files behind item"` | The same, but the tab from before stays in front. |
| `"tab files show item"` | Shows the tab of this list entry. Also `"tab files next"`, `"tab files previous"`, `"tab files last"` and `"tab files 3"`. |
| `"tab files close"` | Closes the tab that is shown. The last one closes the panel. `"tab files close item"` is for the tab of this list entry, or of a [menu](#a-menu-for-a-file) about it. |
| `"tab files close others"` | All but this one. |
| `"tab files again"` | Brings the one back that was closed last. |
| `"another window"` | One more window of the panel `window`, which needs `window = true`. |
| `"another window files item"` | The same, where the source `files` begins with this folder. Also `here`, `Downloads` and `my.path`. |

- Each window has values, tabs and a size of its own, and up to 15 can be added. When it closes it is forgotten. A list in `remember`, such as pins, is the same in all of them.
- The shortcut and "Put it back" are about the first window.

#### A menu for a file

```toml
[permissions]
folders = ["Desktop"]

[data.desk]
from = "folder"
folder = "Desktop"

[panel.files]
content = ["all"]

[part.all]
type = "list"
of = "data.desk"
each = "file"

[part.file]
text = "{item.name}"
on.right_click = "open menu"

[panel.menu]
of = "item"
open = false
place = "mouse"
content = ["show"]
on.click_outside = "close menu"

[part.show]
text = "Show {item.name} in Explorer"
on.click = ["close menu", "reveal item"]
```

- With `of = "item"`, `item` works everywhere in the panel as it does in the list, and so do `"open item"`, `"reveal item"` and `"copy item"`. Write `"open item"` there and not `"enter item"`,
  because each panel has a place of its own.
- It works for entries of every source under `data`, so also for notifications. Not for windows, programs or a list of the skin's own.
- The panel keeps the entry that was clicked, also when the list shows something else by then. When the file is gone, nothing opens.
- Opened in another way, such as by a shortcut, it is about nothing, and `item` is empty.
- The [files](../skins/files/skin.toml) skin has such a menu.

#### Several files at once

With `choose = true` in the list, a click with Ctrl chooses a file or takes it out again, and a click with Shift chooses all from the last one to this one.
Neither opens anything. Show what is chosen with `when.chosen` in the part that the list repeats.

- `"copy item"` and `"reveal item"` on a chosen file are about all of them, also from a menu. `"open item"` and `"enter item"` open all of them, up to 15 files. With more than that only the one that was clicked opens.
- A click without Ctrl and Shift does what it always does, and nothing is chosen any more. The same goes for a right click on a file that is not chosen, and for going into another folder.
- `choose = "click"` is the way of Explorer: a click alone chooses that file and lets go of the others, and only a double click does what the skin says under `on.click`.
  That goes for everything inside the entry, so a button in there waits for the double click, too. Enter and screen readers open at once.
  The arrows, Home, End, Page Up and Page Down go through the files as in Explorer, with Shift they choose all on the way, and letters go to a name that begins with them.
- **A box around files chooses them**, in a panel with `handle` and a list with `choose = "click"`: press the mouse in the empty space in or around the list and pull. With Shift the files from before stay chosen, with Ctrl those in the box change sides.
  Above or below the list it scrolls. Where the entries are rows (`type = "row"`), the box can begin in the empty space of a row too, and a pull at its picture or its text carries the file. A chosen one is carried from any place in it.
  The box has the colour `accent` of the skin.
- At most 2,000 files at a time.

#### Changing files

```toml
[permissions]
folders = ["Desktop"]
change = ["Desktop"]

[data.desk]
from = "folder"
folder = "Desktop"

[panel.files]
content = ["all", "undo"]

[part.all]
type = "list"
of = "data.desk"
each = "file"

[part.file]
text = "{item.name}"
on.right_click = "open naming"

[part.undo]
text = "Undo"
opacity = 0
on.click = "undo change"
when.undoable = { opacity = 1 }

[panel.naming]
of = "item"
open = false
place = "mouse"
keys = true
content = ["name", "bin"]
on.click_outside = "close naming"

[part.name]
type = "field"
value = "item.name"
on.enter = ["rename item", "close naming"]

[part.bin]
text = "Move to Recycle Bin"
on.click = ["close naming", "recycle item"]
```

- **Each folder in `change` is a question of its own**, when you first click something that changes a file in it. The folder has to be in `folders` as well. Your answer is in the control panel, apart from the one about seeing the names.
- **Only you change files**, with a click, or Enter in the field with the name. These actions work in `on.click` and `on.right_click` and nowhere else, not after a `wait`, and no script can use them.
- **Nothing is deleted for good.** What cannot go into the Recycle Bin stays where it is, and you are told: on a USB stick, when the bin is switched off or too small, and files that are only online.
- **Nothing is written over.** When a name is taken, what you paste gets another one. A new name that is taken is refused.
- **It is about the file you saw.** When its name belongs to another file by now, nothing happens and you are told.
- A field with `value = "item.name"` works in a panel with `of = "item"`. It changes only what stands in the field, until `"rename item"` uses it. The ending of a shortcut is not shown and stays. Another ending is asked about first.
- A panel that is opened from a menu is about the same file as the menu. So "Rename" in a menu can open a panel for the name.
- `"recycle item"` and `"cut item"` on a chosen file are about all that are chosen. `"rename item"` is about one.
- `"paste desk"`, `"new_folder desk"` and `"new_file desk txt"` go into the folder that the panel shows, and in the menu of a file into the folder of that file. In a menu that shows no files, it is the folder of the window which it was opened from.
- `"undo change"` takes the last change back, then the one before, up to 20 while the skin is on. Copies, new files and new folders go into the Recycle Bin. Nothing can be taken back while another change is still going on.
- Windows does the work, so its own window shows the progress, and its messages say when a file is in use or you do not have the right. When something has to be downloaded first, Reshell asks you.
- The [files](../skins/files/skin.toml) skin has all of it.

#### New files

```toml
[permissions]
folders = ["Desktop"]
change = ["Desktop"]

[data.desk]
from = "folder"
folder = "Desktop"

[data.kinds]
from = "new_files"

[panel.files]
content = ["all", "new"]

[part.all]
type = "list"
of = "data.desk"
each = "file"

[part.file]
text = "{item.name}"

[part.new]
text = "New"
on.click = "open menu"

[panel.menu]
open = false
place = "mouse"
keys = true
content = ["folder", "kinds"]

[part.folder]
text = "Folder"
on.click = ["close menu", "new_folder desk"]

[part.kinds]
type = "list"
of = "data.kinds"
each = "kind"

[part.kind]
text = "{item.name}"
on.click = ["close menu", "new_file desk item"]
```

- An entry has `item.name`, such as "Text Document", and `item.ending`, such as "txt". They are the ones in the menu "New" of Explorer, but for those that a program makes itself.
- What a new file has in it comes from Windows and the program it belongs to, never from a skin. Its name is the name of its kind, and a part of the list can ask for another one with `on.made`.
- The list needs no permission. Making a file needs the one to change files.

#### Dragging files

```toml
[permissions]
folders = ["Desktop"]
change = ["Desktop"]

[data.desk]
from = "folder"
folder = "Desktop"

[panel.files]
place = "free"
drag = true
content = ["head", "all"]

[part.head]
text = "Pull here to move the panel"

[part.all]
type = "list"
of = "data.desk"
each = "file"
none = "empty"
drag = true
drop = true
width = "fill"
border = "none"
when.receiving = { border = "#ffffff" }

[part.file]
text = "{item.name}"
when.receiving = { background = "#ffffff33" }

[part.empty]
text = "Drop files here"
```

- **Pulling a file carries the file, and pulling anything else moves the panel**, unless it has a [`handle`](#several-files-at-once). So leave some room in the panel beside the files, such as a line at its top. In a list without `drag` pulling a file moves the panel as well.
- **Files land in a list only where the list is.** It is no wider than its files, so give it `width = "fill"`, or nothing can be dropped beside them.
- A file that is [chosen](#several-files-at-once) takes all the others with it that are chosen. Esc stops it. Reshell has the keyboard meanwhile, and gives it back.
- **It moves on the same disk and is copied to another one**, as in Explorer. Ctrl copies, Shift moves. The sign at the mouse says what will happen. No shortcuts are made.
- Files that you drop go into the folder that the list shows, or into the folder in it that is under the mouse. All rules for [changing files](#changing-files) hold: nothing is written over, and `"undo change"` in the panel that got them takes it back.
- `drop` needs the folder in `change`, and your yes. Until you have answered, dropping asks. After a No the sign at the mouse says that nothing can be dropped.
- **Without `change`, or after a No, other programs can only copy the files that you pull out.** With it they can move them too, so the first pull asks you. After your answer, pull again.
- **What another program moves, only that program can bring back**, such as Explorer with Ctrl and Z. Reshell cannot undo it.
- Some programs take a copy and expect the original to be deleted. Reshell does not do that, so it stays.
- Only files that are on a disk can be dropped. An attachment in a mail or a picture in a web page may not be one yet: save it first. Programs for ZIP files may take a file away again too soon, and then you are told.

### Files by a part of their name: `from = "search"`

This looks for what is typed, in the folders that you name and in all folders inside them. A click opens the file, a right click shows it in Explorer:

```toml
[permissions]
search = ["Documents", "Downloads"]

[my]
search = ""

[data.hits]
from = "search"
folders = ["Documents", "Downloads"]
find = "my.search"

[panel.search]
keys = true
content = ["field", "list"]

[part.field]
type = "field"
value = "my.search"
placeholder = "Two letters or more"

[part.list]
type = "list"
of = "data.hits"
find = "my.search"
each = "one"
none = "nothing"

[part.one]
text = "{item.name}, in {item.folder}"
on.click = "open item"
on.right_click = "reveal item"

[part.nothing]
text = "No file with these letters"
when."data.hits.idle" = { text = "Type a part of the name" }
when."data.hits.busy" = { text = "Looking..." }
```

| Setting | Meaning | Default |
|---|---|---|
| `folders` | Where to look, up to 20, written as `folder` of a [folder source](#files-from--folder). Write the same in `search` under `permissions`. | required |
| `find` | The text of your own to look for, such as "my.search". Give the list the same `find`, so that Enter opens the first one. | required |

| Value | Meaning |
|---|---|
| `data.hits.count` | How many were found, at most 200 |
| `data.hits.idle` | Fewer than two letters are typed, so nothing is looked for |
| `data.hits.busy` | It is still looking. What is found so far is there already |
| `data.hits.whole` | Every folder was looked into and every hit is in the list |

An entry has what a [file in a folder](#files-from--folder) has, and `item.folder`: the name of the folder that it is in, and never the way to it.

- **Reshell asks you first**, once for the skin. This question stands apart from all others that the skin has: after a no the rest of it goes on.
- **Nothing is read while nobody searches.** It begins with the second letter. The names are kept while you search, so that the next letter
  is quick, and forgotten when the panel closes or the field is empty.
- Only names are looked at, never what is in a file. The names of folders are found too.
- The best names come first, in the same order as the programs in a list with `find`. Folders near the top are looked into first.
- **A search has an end**: 200 hits, 200,000 names or 10 seconds. `whole` is false when something was left out, so say it in the skin.
- **Files that are only online are found and stay there** until you open one. A folder whose names are only online is not looked into, because that would fetch them.
- Left out are hidden files and folders, folders that begin with a dot or are called `node_modules`, and what a link leads to.
- `"open item"`, `"reveal item"` and `"copy item"` work here. To rename, move or delete, show the file in Explorer, or use a folder source.
- The [launcher](../skins/launcher/skin.toml) does this after a `/`.

### Notifications: `from = "notifications"`

This shows them, the newest first. A click opens the program, a right click dismisses:

```toml
[permissions]
notifications = true
control = ["notifications"]     # only for dismissing

[data.news]
from = "notifications"

[panel.news]
content = ["count", "list"]

[part.count]
text = "{data.news.count} notifications"

[part.list]
type = "list"
of = "data.news"
each = "one"

[part.one]
type = "row"
content = ["icon", "words"]
on.click = "open item"
on.right_click = "dismiss item"

[part.icon]
type = "icon"
of = "item"

[part.words]
text = "{item.time:HH:mm} {item.title}: {item.text}"
```

| Value | Meaning |
|---|---|
| `data.news.count` | How many there are |
| `data.news.fresh` | True for about six seconds after a new one came while the source was shown |

| An entry has | |
|---|---|
| `item.app` | The name of the program that sent it. A dash when Windows does not know it |
| `item.title` | Its first line |
| `item.text` | The other lines, up to 1,000 characters |
| `item.time` | When it came, for codes such as `{item.time:d MMM HH:mm}` |

- **Reshell asks you first**, once for the skin, and says that private messages and login codes are among them. Until you have said yes, the
  source stays `waiting`.
- What they say is never saved, never in a message or `crash.txt`, and never in a picture of a skin. Reshell forgets it when no panel shows it.
- `"open item"` brings the window of the program to the front, also when it is minimised, behind others or on another desktop of Windows, and tells the program which
  notification it was, as a click in Windows does. Many programs then show the very message: a browser goes to the page that sent it. A program without a window is
  started, without the message. The notification stays. For both write `on.click = ["open item", "dismiss item"]`. When Windows does not know the program, nothing opens.
- Dismissing takes it out of Windows' own notification centre too, and it cannot be brought back. `"dismiss news"` takes only those that the
  panel has been told of, not one that came a moment later.
- The person can have old ones dismissed after a time, in the settings of Reshell. Then they are gone for every skin. A skin needs nothing for that, and cannot change it.
- Windows can switch this off for all programs. Then the source has `failed`. `"settings notification_access"` opens the right page of Windows Settings.
  It needs no more than `notifications = true`. Reshell never changes that setting itself.
- A new one shows up within three seconds. Reshell looks all the time for a counter on a bar that is always there, but asks Windows only when something has
  changed. A panel that you open costs nothing while it is closed.
- For a pop-up of your own, give a panel that is always open `opacity = 0` and `when."data.news.fresh" = { opacity = 1 }`. Windows' own pop-ups come as well,
  until you switch them off in Windows.

### Questions: `from = "questions"`

What waits for an answer, the newest first: new notifications with buttons, and programs that [ask Reshell](ASK.md). A click on a button answers:

```toml
[permissions]
notifications = true
control = ["answers"]

[data.asks]
from = "questions"

[panel.asks]
content = "list"

[part.list]
type = "list"
of = "data.asks"
each = "one"
direction = "column"

[part.one]
type = "column"
content = ["what", "yes", "no"]
when."item.buttons == 1" = { content = ["what", "yes"] }

[part.what]
text = "{item.app}: {item.title}. {item.text}"

[part.yes]
text = "{item.button_1}"
on.click = "answer 1"

[part.no]
text = "{item.button_2}"
on.click = "answer 2"
```

| Value | Meaning |
|---|---|
| `data.asks.count` | How many wait |

| An entry has | |
|---|---|
| `item.app` | Who asks. A dash when nobody knows |
| `item.title` | The question |
| `item.text` | The rest, up to 1,000 characters |
| `item.time` | When it came |
| `item.buttons` | How many buttons it has, 1 to 5 |
| `item.button_1` to `item.button_5` | The words on them. A dash when there is no such button |

- **Show all of the text.** Nobody should allow what they cannot read. A long one can [scroll](#holders-row-column-grid-stack).
- Show every button that there is, as the [island](../skins/island/skin.toml) does with `item.buttons`.
- **A notification waits for one minute.** After that it is only in the list of [notifications](#notifications-from--notifications). A program that asks waits until it has an answer or ends.
- `"open item"` goes to the program that asks. `"dismiss item"` puts the question away: a program that asked directly hears that nobody has answered, and a notification is dismissed.
- A press in the first 0.6 seconds of a question does not count, so that nobody answers what has only just come under the mouse.
- Reshell asks you once for the skin, as for notifications.

### What you have copied: `from = "clipboard"`

This shows the texts in Windows' own clipboard history, the one of the Windows key and V. The newest comes first. A click puts one on the
clipboard again, and Ctrl and V pastes it:

```toml
[permissions]
clipboard = true

[data.copied]
from = "clipboard"

[panel.copied]
content = ["list", "clear"]

[part.list]
type = "list"
of = "data.copied"
each = "one"

[part.one]
text = "{item.time:HH:mm} {item.text}"
on.click = "copy item"
on.right_click = "dismiss item"

[part.clear]
text = "Clear all {data.copied.count}"
on.click = "dismiss copied"
```

`data.copied.count` is how many there are. An entry has `item.text`, up to 1,000 characters, and `item.time`. A search with `find` looks at the text.

**Pictures and pins** are more than that, so each needs a line of its own:

```toml
[permissions]
clipboard = true
clipboard_pictures = true
clipboard_pins = true
```

| With | An entry also has | |
|---|---|---|
| `clipboard_pictures` | `item.picture`, `item.width` and `item.height` | A screenshot, for example. Show it with `type = "image"` and `of = "item.picture"`. The size is its real one, and the skin gets a small copy. It has no `item.text` |
| `clipboard_pins` | `item.pinned` | `"pin item"` pins a text, and lets it go again. What is pinned comes first and is there after a restart. Pictures cannot be pinned |

The skin `clips` does all of it. A part can look different for each kind: `when."item.picture" = { content = ["picture"] }`.

- **Reshell asks you first**, once for the skin, and says that passwords and codes can be among them. This question stands apart from all others
  that the skin has: after a no the rest of it goes on. Until you have said yes, the source stays `waiting`. That one yes is for showing, putting back, taking out and clearing. Pictures and pins are in the same question, each on a line of its own, and a skin that wants them later asks again.
- **Reshell keeps nothing of it, but for what you pin.** Windows has the history. Reshell reads it while an open panel shows it, and forgets it after that. What you copy is never in a message, in `crash.txt`
  or in a picture of a skin.
- **What a program marks as not for the history is not there**, as password managers do. Windows leaves it out, and Reshell looks for the marks once more. A program that only uses the old mark
  `Clipboard Viewer Ignore` is not known to Windows. What you copy there is in the history, here and with the Windows key and V.
- **What you pin is kept by Reshell**, because Windows lets no program pin something in its history. It is in `pins.toml` beside your settings, and Windows encrypts it for your account. At most 50 texts of up to 100,000 characters,
  without their formatting. All skins with `clipboard_pins` show the same ones. What you pin with the Windows key and V is another list, and Windows tells nobody what is in it.
- Files are left out. A long text is cut off in the list, and all of it is put back.
- `"dismiss item"` takes one out of Windows' history, also when it is pinned there. One that is pinned here is let go, and taken out of the history as well. `"dismiss copied"` empties it as "Clear all" in Windows does: pictures go too, and what
  is pinned stays. Neither can be taken back.
- Windows keeps the last 25, and those that you pin with the Windows key and V. After a restart only the pinned ones are left.
- The history can be off in Windows Settings, System, Clipboard. Then the source has `failed`, also for what is pinned. Reshell never switches it on. A skin with `control = ["settings"]` can open that page
  with `"settings clipboard"`.

### Events, tasks and notes: `from = "items"`

One list for everything that has a day or has to be done. Reshell keeps tasks and notes itself. The person can [connect more](CONNECTIONS.md) in Reshell's
control panel, under "Connections": a calendar of Google, Outlook or iCloud, or any file that a program writes. A skin sees them all in the
same way, and all skins show the same ones: a task that was written in one stands in the others too.

This shows what is on today, with a field for a new task:

```toml
[permissions]
items = ["event", "task"]
keep = ["task"]

[my]
line = ""

[data.agenda]
from = "items"

[panel.agenda]
content = ["list", "new"]

[part.list]
type = "list"
of = "data.agenda"
each = "entry"
direction = "column"

[part.entry]
text = "{item.time} {item.title}"
on.click = "finish item"
on.right_click = "remove item"
when."item.done" = { opacity = 0.5 }

[part.new]
type = "field"
value = "my.line"
placeholder = "Add a task"
on.enter = ["add task my.line", "empty my.line"]
```

In `permissions`:

| Setting | Meaning |
|---|---|
| `items` | The kinds that the skin sees: "event", "task" and "note". |
| `keep` | The kinds that it may add, tick off and remove: "task" and "note". They have to be in `items` too. Reshell only reads events. |

In the source:

| Setting | Meaning | Default |
|---|---|---|
| `kinds` | Only these. They have to be in `items`. | all in `items` |
| `day` | The text of your own that has the day, such as "my.day" with `2027-01-03` in it. When it has another day, the list is another one. | today |
| `back`, `ahead` | So many days before and after that day as well, up to 366. | 0 |
| `undated` | Also what is on no day. | true, and false with a `day` |

| Value | Meaning |
|---|---|
| `count` | How many there are |
| `more` | How many of them are not in the list, because it ends at 500 |
| `today` | The day it is, written as the entries have it |
| `removed` | There is one that `"undo remove"` can put back |
| `reading` | `"read items"` was clicked, and not everything has answered yet. Another click does nothing until then |
| `version` | Another number whenever something in the list is different, for `on.change` |

| In the list | Meaning |
|---|---|
| `item.kind` | "event", "task" or "note" |
| `item.title`, `item.text`, `item.place` | What it is called, what else it says, and where |
| `item.day`, `item.last` | Its first and its last day, such as `2027-01-03`. `{item.day:ddd d MMM}` writes them in another way |
| `item.time`, `item.until` | When it begins and ends, such as `14:30`. Empty: all day |
| `item.done` | A task that is ticked off |
| `item.late` | A task from before today that is not done. It stands in the list of today until it is |
| `item.source` | "Reshell", or the name that the person gave the connection |
| `item.own` | Reshell keeps it, so it can be changed here |

- **They come in the order of time**: first by day, and on a day those without a time before the others. What is on no day comes last.
- What happens again and again stands on each of its days, and what lasts several days is there once, with `last`.
- **What is connected is only read.** `"finish item"` and `"remove item"` do nothing with it, so show the difference with `when."item.own"`.
- Only the person changes something, with a click or Enter. A script and a timer cannot.
- `failed` says that a connection did not answer. What it said last stays, and everything else is there as usual. The control panel says which one it is.
- A skin never learns an address or where a file is. Links in events are left out, because anybody can send an invitation.
- A text that is no day, such as an empty one, gives an empty list.
- **`--render` shows made-up ones.** In a picture it is 18/06/2026.

### Web: `from = "web"`

This shows the temperature and the next days, from the free service Open-Meteo:

```toml
[permissions]
web = ["api.open-meteo.com"]

[ask.latitude]
label = "Latitude"
kind = "number"

[ask.longitude]
label = "Longitude"
kind = "number"

[data.weather]
from = "web"
address = "https://api.open-meteo.com/v1/forecast?latitude={ask.latitude}&longitude={ask.longitude}&current=temperature_2m&daily=temperature_2m_max&timezone=auto"
every = 900
pick = { temp = "current.temperature_2m" }
rows = "daily"
row = { day = "time", high = "temperature_2m_max" }

[panel.weather]
content = ["now", "days"]

[part.now]
text = "{data.weather.temp:0}°"

[part.days]
type = "list"
of = "data.weather"
each = "day"

[part.day]
text = "{item.day:ddd} {item.high:0}°"
```

| Setting | Meaning | Default |
|---|---|---|
| `address` | What is asked, beginning with `https://`. Its host has to be in `web` under `permissions`. It can have `{ask.town}` in it, after the host. | required |
| `every` | Seconds between two times. | 900 |
| `read` | What the answer is: "json", or "feed" for news in RSS or Atom. See below. | "json" |
| `pick` | Names of your own, and where each value is in the answer: `{data.weather.temp}`. | |
| `rows` | Where a list is in the answer. | |
| `row` | The same as `pick` for each entry of it: `{item.high}`. An `id` lets an entry glide when the order changes. | |
| `pictures` | Those of these names that are the address of a picture, such as `["icon"]`. Show one with `type = "image"` and `of = "item.icon"`. | |
| `link` | The name in `row` that is the address of a page. `"visit item"` opens it. | |
| `header` | More that the server wants to be told, such as `{ Authorization = "Bearer {ask.key}" }`. At most 10. | |

- **Where something is** in the answer is written from the outside in, with points: `current.temperature_2m`, or `items.0.name` for the first
  of a list. `"."` is the answer or the entry itself. What is not there shows as a dash.
- **`rows`** leads to a list. If it leads to a group of lists instead, as `daily` above does, entry 3 has the third of each.
- **Reshell asks you first**, once for the skin, with the name of every host. Until you have said yes, the source stays `waiting`, and
  nothing goes out. Another host is another question.
- **Nothing else goes out.** An address and a header can only have fixed text and what you filled in. Anything else in them, such as `{cpu}` or a value
  of a script, is a mistake with its line.
- **A skin that also sees something of the person's own**, such as titles of windows or `{user}`, asks all its web sources and pings while it is on the screen, also those of closed panels. Otherwise it could tell others what it sees
  by opening panels.
- An answer that sends Reshell on to another host is followed only when that one is in `web` too. Headers never go along to another host.
- Pictures come from hosts in `web` only, without the headers. A page opens only when it begins with `https://`.
- Reshell sends no cookies and no Windows sign-in. It calls itself `Reshell`. The server sees your internet address, as with any page.
- **This computer and devices at home** need their number and port, such as `web = ["localhost:8085"]` or `["192.168.1.5:80"]`, and may use `http://`.
  A name on the internet that leads into the home network is refused.
- Limits: 1 MB and 10 seconds for an answer, 500 entries, 5,000 characters for a text, 40 names in `pick` and in `row`, 100 pictures. After a failure
  Reshell waits a minute, then twice as long each time, up to an hour, or as long as the server says.
- When Windows is told to use a proxy, sources on the internet have `failed` until "Use the proxy of Windows" is on in the settings of the control panel. The page of the skin says so.
- **A whole address can be filled in** instead: `address = "{ask.feed}"` with `kind = "address"`, and `web = ["{ask.feed}"]` under `permissions`. Reshell
  then asks you about the host of that address, by its name, and asks again when you fill in one at another host. Nothing else can stand
  beside it, and no other kind of answer can be an address or a host.
- **`--check` and `--render` never go online.** For a picture, put an answer in `sample.json` beside the skin: a group with the name of each source, and
  in it what the server would say. What is filled in goes under `ask`:

```json
{
  "ask": { "latitude": 51.5, "longitude": -0.1 },
  "weather": { "current": { "temperature_2m": 11.4 }, "daily": { "time": ["2026-12-28"], "temperature_2m_max": [12.1] } }
}
```

#### News: `read = "feed"`

Many sites offer their news as a feed. Reshell reads RSS (0.9 to 2.0), Atom and RDF, and gives all of them the same names:

```toml
[permissions]
web = ["{ask.feed}"]

[ask.feed]
label = "Address of the feed"
kind = "address"

[data.news]
from = "web"
read = "feed"
address = "{ask.feed}"

[panel.news]
content = ["name", "list"]

[part.name]
text = "{data.news.title}"

[part.list]
type = "list"
of = "data.news"
each = "entry"

[part.entry]
text = "{item.when:d MMM} {item.title}"
on.click = "visit item"
```

| Value | Meaning |
|---|---|
| `{data.news.title}` | What the feed calls itself, up to 300 characters |
| `{item.title}` | Up to 300 characters. An entry without one gets the beginning of its text |
| `{item.text}` | What it is about, up to 1,000 characters. Empty when it only says the title again |
| `{item.when}` | When it came out, on the clock of this computer: `{item.when:ddd d MMM, HH:mm}` |
| `{item.link}` | Its page, for `"visit item"`. Only with `https://`, otherwise empty |
| `item.picture` | A picture that the feed names for it, for `type = "image"`. Only from a host in `web` |
| `{item.id}` | Its own mark, so it glides when the order changes |

- These names are always the same, so `pick`, `rows`, `row`, `pictures` and `link` do not go with it. Everything else is as for JSON: the permission,
  `every`, `header`, the limits, and up to 500 entries.
- All texts are plain. Tags, scripts and pictures in a text are left out.
- A feed can be in UTF-8, UTF-16 or windows-1252. One that brings rules of its own for its text (a DTD) is refused.
- In `sample.json` the source has `title`, and `entries` with these names. See the skin [news](../skins/news/sample.json).

### Helpers: `from = "helper"`

What no other source knows, a small program of your own can find out, such as a temperature. How to make one and what to know before: [helpers](HELPERS.md). A skin
names it, and says what to take out of each line that it writes:

```toml
[permissions]
helpers = ["gpu"]

[data.card]
from = "helper"
helper = "gpu"
pick = { heat = "temperature", name = "card.name" }
rows = "fans"
row = { id = "id", speed = "rpm" }

[panel.card]
content = ["heat", "fans"]

[part.heat]
text = "{data.card.name} {data.card.heat:0}°"
when."data.card.waiting" = { text = "Waits for the helper" }

[part.fans]
type = "list"
of = "data.card"
each = "fan"

[part.fan]
text = "{item.speed} rpm"
```

| Setting | Meaning | Default |
|---|---|---|
| `helper` | The name of its folder in `%LOCALAPPDATA%\Reshell\helpers`: letters from a to z, digits, _ and -, up to 40. It has to be in `helpers` under `permissions`. | required |
| `pick` | Names of your own, and where each value is in the line, as for the [web](#web-from--web). | |
| `rows` | Where a list is in the line. | |
| `row` | The same as `pick` for each entry of it. | |

- **A skin only names a helper.** What is run stands in the `helper.toml` of the person. A skin cannot bring a program along, choose it, start it at another time or tell it anything.
- Reshell asks two questions. Whether the program may run is asked once, with the whole command. Whether this skin may read it is asked with the other permissions of the skin.
- Until then, and when there is no such helper, the source is `waiting` or has `failed`. The page of the skin says why. So say in `about` which helper your skin needs.
- It has no pictures, no `link` and no `every`. Limits: 256 KB for a line, 500 entries, 5,000 characters for a text.
- `--check` and `--render` run no helper. For a picture, put a line of it in `sample.json`, under the name of the source.

### Whether something answers: `from = "ping"`

```toml
[permissions]
web = ["ping 192.168.1.1"]

[data.home]
from = "ping"
host = "192.168.1.1"
every = 30

[part.router]
text = "Router: {data.home.ms} ms"
when."data.home.failed" = { text = "The router does not answer" }
```

| Setting | Meaning | Default |
|---|---|---|
| `host` | A number such as "192.168.1.1", or a name such as "example.org". Nothing else, and no live values. | required |
| `every` | Seconds between two pings, 5 to 3600. | 30 |

- It has one value: `ms`, the milliseconds until the answer came. After 2 seconds without one, `data.home.failed` is true and `ms` is a dash.
- **It needs permission**: `web = ["ping 192.168.1.1"]`, with the word `ping` before the host. Leave to ping says nothing about getting data from there, and the other way round.
- As with [web addresses](#web-from--web), something in the home network is only reached by its number. A name on the internet that leads home is refused.
- A ping carries nothing. The other side sees that this computer asked, and it does not have to answer: many servers and most Windows computers do not.
- It works with addresses of the usual kind (IPv4) only. Closing and opening a panel does not make it ask more often.

### How loud it is: `from = "sound"`

```toml
[data.sound]
from = "sound"
bands = 24

[part.bars]
type = "list"
of = "data.sound"
each = "bar"
direction = "row"

[part.bar]
type = "stack"
width = 8
height = 60
content = ["level"]

[part.level]
type = "meter"
value = "item.value"
width = 60
height = 8
rotate = -90
```

| Setting | Meaning | Default |
|---|---|---|
| `bands` | Into how many bands the tones are divided, 1 to 64. | 16 |

- `level` is how loud all of it is, 0 to 1. A list with `of = "data.sound"` has an entry for each band, from low to high tones, with `item.value` from 0 to 1.
- It is the sound of the output that is in use, whatever plays it, and it follows you to another one. How the volume stands should make little difference, but an output that is muted can show nothing.
- **It needs no permission.** The skin gets these numbers and never the sound. Nothing is recorded or kept, and as with everything that a skin sees, nothing of it can go online. The page of the skin in the control panel says that it shows this.
- It costs work only while something plays and an open panel shows it. After two seconds of silence it stops, so it does not keep the computer awake.
- Bars made of meters or shapes only change their size, which is cheap. A text such as `{data.sound.level}` would be painted again 30 times a second.
- A meter that stands upright is one that is turned: `rotate = -90` in a stack that is as narrow as the bar. The skin [sound](../skins/sound/skin.toml) does that.

### Each program by itself: `from = "mixer"`

Three sources about the sound: `"mixer"` has an entry for each program that has opened it, `"outputs"` one for each of your speakers and headphones, and `"microphones"` one for each microphone.

```toml
[permissions]
control = ["mixer"]

[data.programs]
from = "mixer"

[part.programs]
type = "list"
of = "data.programs"
each = "program"
direction = "column"

[part.program]
type = "row"
gap = 10
content = ["icon", "name", "level"]
on.click = "mute item"
when."item.muted" = { opacity = 0.5 }

[part.icon]
type = "icon"
of = "item"
size = 20

[part.name]
text = "{item.name}"
width = 120

[part.level]
type = "slider"
value = "item.volume"
width = 140
```

| Value of an entry | Meaning |
|---|---|
| `item.name` | What the program or the device is called. |
| `item.volume` | How loud it is, 0 to 1. A slider with this value sets it. |
| `item.percent` | The same from 0 to 100, for a text. |
| `item.muted` | It is muted. |
| `item.playing` | Programs only: it plays something now. |
| `item.used` | Outputs and microphones only: it is the one in use. |

- `data.programs.count` says how many there are. For outputs and microphones the source also has `name`, `volume`, `percent` and `muted` of the one in use.
- **Showing it needs no permission. Changing it needs `control = ["mixer"]`**, which is another question than the one for `"volume"`: that one is about the sound as a whole.
- The volume of a program is a part of the whole volume, as in the mixer of Windows. Windows remembers it, and the program has it again next time.
- Pulling the slider of a muted entry up lets it be heard again.
- `"use item"` also takes calls along, unless you have set another device for calls in Windows. It uses a way of Windows that Microsoft has not written down, as other mixers do. If Windows refuses, nothing changes.
- An output for a single program cannot be chosen here. Windows Settings has that under System, Sound, Volume mixer.
- Names are short: "Headphones (HyperX Cloud Alpha)" is shown as "HyperX Cloud Alpha". Two that would have the same name keep the long one.
- Windows' own sounds are not in the list. The icon of a program is its own, with `type = "icon"` and `of = "item"`.
- Windows says when something changes, so an open mixer costs no work while nothing does. The skin [mixer](../skins/mixer/skin.toml) shows all three.

### Batteries of your devices: `from = "batteries"`

An entry for each mouse, headset, keyboard, controller and so on that has a battery and says how full it is. The battery of a laptop is not here: that is the [live value](#live-values) `{battery}`.

```toml
[data.power]
from = "batteries"

[part.all]
type = "list"
of = "data.power"
each = "device"
direction = "column"

[part.device]
type = "row"
gap = 8
content = ["ring", "name"]

[part.ring]
type = "meter"
shape = "ring"
value = "item.level"
when."item.low" = { fill = "#ff9d76" }

[part.name]
text = "{item.name}: {item.percent}"
```

| Value of an entry | Meaning |
|---|---|
| `item.name` | What the device is called, such as "G Pro". |
| `item.kind` | "mouse", "keyboard", "headphones", "controller" or "other", such as a speaker. |
| `item.level` | How full it is, 0 to 1. For a meter. |
| `item.percent` | The same from 0 to 100, for a text. A dash while it charges and has not said it. |
| `item.charging` | It charges. |
| `item.low` | It has 15 per cent or less and does not charge. |
| `item.rough` | It only knows four steps, as many controllers do, so the number is about right at most. |
| `item.away` | It is asleep or switched off, and the rest is what it said last. After an hour it leaves the list. |

- The list has the emptiest one first. `data.power.count` says how many there are. `name`, `kind`, `level`, `percent`, `charging` and `low` of the source are those of the emptiest one, or of the emptiest that needs charging when another one hangs on its cable already.
- **It needs no permission.** Names and levels cannot leave the computer, and the page of the skin says that it shows them.
- **They are only asked.** Each maker has a question of its own for this, which goes to the device or its receiver by USB. Nothing in them is changed. A test fails when anything else would be sent.
- Two programs can ask at the same time. If the program of the maker has a device to itself, its last level stays.
- Keyboards and speakers are there when they are connected by Bluetooth and tell Windows their level. Keyboards with a receiver of their own are not.
- While a device charges, many say too much, because the cable lifts the voltage. It is right again some minutes later.
- `on.change = { of = "data.power.low", do = "run look" }` in a panel tells its script when one gets low. The skin [charge](../skins/charge/skin.toml) shows a card then.

## What the person fills in: `ask`

A town, an address or a key does not belong in a skin that is passed on. Each `[ask.name]` is a line on the page of the skin in Reshell's control
panel.

| Setting | Meaning | Default |
|---|---|---|
| `label` | What the person reads, up to 60 characters. | the name |
| `kind` | "text", "number", "choice", "folder", "address" or "secret". | "text" |
| `of` | Choice only: what there is to choose from, such as `["celsius", "fahrenheit"]`. 2 to 50. | |
| `default` | Until somebody says otherwise. Not for a secret. | none |
| `to` | Secret only: the one host that gets it. | required |

- `{ask.town}` works wherever a value works, also in conditions such as `when.'ask.unit == "celsius"'`. No slider, field or script changes it.
- The answers are not in the folder of the skin, so sharing the skin does not share them.
- A source that needs an answer that is not there does not run. The control panel says what is missing.
- A folder can stand in a source and in the permission: `folder = "{ask.place}"` and `folders = ["{ask.place}"]`. Reshell asks you about the
  folder that you chose.
- **An address** is a whole one on the web, such as `news.example.org/feed.xml`. `https://` may be left out. It stands in a source and in the permission:
  `address = "{ask.feed}"` and `web = ["{ask.feed}"]`. Reshell asks you about the host that is in it. One at home needs `http://` or `https://` and the number
  of the device, and the question says so.
- **A secret**, such as a key, works only in `address` and `header` of a source whose host is the one in `to`. No text, condition or script can have it. Reshell keeps it
  encrypted for your Windows account, and never shows it again.

## The windows of your programs

A skin can say where the windows of your programs go on a screen. There are two ways, one for each `[windows.name]`:

- **Zones**, for your own hand: drag a window, hold Shift, and the zones light up. Let go over one, and the window fills it.
  Without Shift nothing is different from before.
- **A layout**, which places the windows by itself, also when one opens or closes.

```toml
[permissions]
windows = true

[windows.wide]
screens = "primary"
zones = [
    "list  work  work",
    "list  work  work",
    "list  chat  .",
]
wide = [1, 2, 1]
gap = 10

[windows.side]
screens = "others"
layout = "main"
share = 0.65
```

`zones` is a small drawing of the screen: a text for each row, with the names of the zones in it. A zone whose name stands in
several places covers all of them, and they have to make one box. A point is an empty place.

| Setting | Meaning | Default |
|---|---|---|
| `screens` | "primary", "all", "others" or numbers such as `[1, 3]`, from left to right. When two are for one screen, the first in the file counts. | "primary" |
| `zones` | The drawing. At most 12 columns and 12 rows. | |
| `wide`, `high` | With zones: how wide the columns and how high the rows are, as shares, such as `[1, 2, 1]`. | all the same |
| `layout` | "columns", "rows", "grid", or "main" for a large window with the others beside it. On an upright screen "main" has them below it. | |
| `share` | With "main": how much of the screen the large window gets (0.1 to 0.9). | 0.6 |
| `most` | With a layout: how many places there are (1 to 16). More windows than that lie on each other in the last one. | 4 |
| `gap` | Space between two windows. | 8 |
| `margin` | Space to the edges of the screen and to bars that keep room for themselves. | 8 |
| `hold` | "shift", "ctrl" or "none". With zones: the key to hold to drop a window into one. With "none" they take every window that you drag. With a layout: the key to leave a window out. | "shift" |
| `move` | How windows glide to their places: a name from `[springs]`, or a spring such as `{ speed = 18, damping = 1 }`. Longer than 1.5 seconds it never takes. When Windows is set to show no animations, windows are there at once. | "none" |
| `color`, `radius` | How the places look while you drag a window. | "#7aa2f7", 8 |

- **Reshell asks you once** before the skin may move windows. Until then, and after a No, nothing moves.
- **The first skin that was switched on arranges a screen.** The page of another one says so.
- **Switched off, and when Reshell quits, the windows go back** to where they were. One that you have moved since stays.
- Drag a window of a layout onto another, and the two change places. On another screen with a layout it joins the windows there.
  With the key held it stays where you drop it. Drag it again without the key, and it is back in the layout.
- A layout leaves alone what is minimised, maximised, full screen or always on top, and windows that have only one size. A zone
  takes those as well, in the size they have.
- Pulling the edge of a window in a layout does not last. Change `share` instead.
- Windows of programs that run as administrator stay where they are. Windows does not let us move them.
- FancyZones of PowerToys also places windows that are dragged with Shift. Use `hold = "ctrl"` beside it, or switch it off.
- "Change its look" does not have these settings yet. Change them in the file.

## Themes

A theme is a set of colours for widgets and shells. It changes how a skin is coloured, and nothing else about it. There are three ways to use one:

- **For all skins that are on.** Click it on the page "Themes" of the control panel. It also goes over the packs and skins that have a choice of their own, and "Go back" brings that back.
- **For one pack.** Click it on the same page, in the group with the name of the pack. A pack has a group when one of its skins is on and it [brings themes](#themes-of-a-skin). It counts for more than the one for all, also for skins of the pack that you switch on later.
- **For one skin.** Choose it on the page of that skin, under "Theme". From then on it counts for more than both, until you click one on the page "Themes" that goes over this skin too. That page has the skins with a choice of their own at its end, and a click on one takes the choice back. A skin can [bring themes of its own](#themes-of-a-skin).

Ten for all skins come with Reshell, each with a wallpaper of its own:

| Light | | Dark | |
|---|---|---|---|
| [paper](../themes/paper/theme.toml) | off-white with blue | [obsidian](../themes/obsidian/theme.toml) | hard black with white |
| [ivory](../themes/ivory/theme.toml) | warm cream with brown | [graphite](../themes/graphite/theme.toml) | dark grey with light blue |
| [frost](../themes/frost/theme.toml) | pale blue with deep teal | [harbour](../themes/harbour/theme.toml) | deep blue with cyan |
| [petal](../themes/petal/theme.toml) | light pink with berry red | [fig](../themes/fig/theme.toml) | dark violet with lilac |
| | | [ember](../themes/ember/theme.toml) | dark brown with orange |
| | | [moss](../themes/moss/theme.toml) | dark green with lime |

A theme is a folder in `themes`, beside `skins`, with a file called `theme.toml`. This is a whole one:

```toml
name = "Evening"

[colors]
paper = "#2b1d2ef0"
ink = "#ffeede"
quiet = "#ffeedea0"
accent = "#ffa45c"
```

- **A theme changes the colours that a skin has under the same name** in its own `[colors]`, and adds none. A colour that is written
  out in a part, such as `background = "#ffffff"`, stays as it is.
- A colour of a skin that refers to another one, such as `soft = "ink"`, goes with it.
- The files of the skins stay as they are. Without the theme everything is as before.
- Each part goes to its new colour with its own `move`. What is open, typed or running in a skin goes on.
- Save the file of the chosen theme, and the skins follow. With a mistake in it the last good version stays, and a message names the line.
- The theme for all skins can bring a wallpaper: `wallpaper = "evening.jpg"` above `[colors]`, a .png or .jpg picture beside its file. It gets on the desktop only when
  you say so in the control panel, under Themes, with "Themes change the wallpaper", and fills each screen. Yours comes back with another theme, when you take that back, and when Reshell quits.
- It has a name, colours and that picture, and nothing else: no scripts and no permissions.
- While you change a skin in the control panel, that skin shows its own colours, because those are what you change.
- The control panel has the colours that most of the skins that are on have, from the theme for all or from that of a pack, as far as text can be read in them. A theme without `paper` or `ink` leaves it as it is.
- A picture of a skin in a theme: `cargo run -p reshell -- --render starter starter.png --theme paper`. A theme of the skin
  goes in the same way.

### Themes of a skin

Put them into a folder `themes` beside its `skin.toml`. A pack can have such a folder too, beside its skins. Then each of them offers those, and the page "Themes" has them in a group for the whole pack:

```
skins/glass/skin.toml
skins/glass/themes/smoked/theme.toml
skins/glass/themes/rose/theme.toml

skins/neon/clock/skin.toml             clock, of the pack neon
skins/neon/themes/dusk/theme.toml      for every skin of the pack
```

- The file is the same as above. It can use every name in the `[colors]` of the skin, not only the usual ones.
- The skin without a theme has the colours of its own file, so those need no theme.
- A `wallpaper` in it counts only for a theme that is chosen for all skins.
- **To make one without a text editor:** "Change its look", change the colours, give them a name and click "For this skin" or "For all skins". The new theme is in the folder of the
  skin, or among those for all skins, and chosen for this one. The skin itself gets back the colours that it had when you opened the editor. Colours that are written out in a part stay changed.
- "Make a copy" copies the themes too. To delete a theme, delete its folder.
- `calendar`, `launcher` and `start` bring three each, to look at and to copy.

### The usual names

These names are the usual ones. Use them in your skin, and it fits every theme:

| Name | What it is for |
|---|---|
| `paper` | The ground of a panel |
| `ink`, `quiet` | Text and symbols, and those that matter less. Without a colour text is white, so give the panel `text_color = "ink"` |
| `raised`, `lit` | Something on the ground, such as a button, and the same with the mouse on it |
| `line` | Outlines and lines between things |
| `accent` | The one strong colour |
| `glow`, `call` | A dot that says that something is there, and one that wants you |
| `tip` | The ground of a small text beside something |
| `behind` | The ground of names that stand on the wallpaper |

The skin editor shows them by everyday names: `paper` is "Background", `ink` "Text", `quiet` "Secondary text", `raised` "Buttons", `lit` "Highlight" and `line` "Outlines".

Text on `accent`, `glow` or `call` is easy to read in every theme when it has the colour `paper`.

## What a skin cannot do

It cannot hide the Windows taskbar, take over keys or read what is in your files. It cannot delete them for good, or write over one. Nothing it sees on your computer can go online. Without your permission it cannot get anything from the web, read what a [helper](HELPERS.md) of yours says, see
their names or look for them, rename or move them, put them into the Recycle Bin, see your notifications or what you have copied, move the windows of your programs, start programs, click icons beside the clock, shut the computer down, or change the volume and the like.
It never brings a program along, and it can tell one nothing.
Hiding the taskbar, giving the Windows key or Alt+Tab to Reshell and starting with Windows are in the settings of Reshell's own control panel, which no skin can change or use.
