# Skin settings

A skin is a folder with a file called `skin.toml`. Save the file and the bar changes at once.

If the file has a mistake, the bar keeps the last good version and a message shows the line to fix.
Check a skin without showing it: `cargo run -p reshell -- --check skins/starter`.

- Sizes are pixels at 100% display scale. Windows scaling is applied for you.
- Text goes in quotes. Numbers and true/false do not.
- Every setting is optional. The value in the Default column is used when you leave it out.
- A name that does not exist is an error, so a typo never fails silently.

## Top of the file

| Setting | Meaning | Default |
|---|---|---|
| `format` | Version of this format. Always 1 for now. | 1 |
| `name` | Name of the skin. | "Unnamed" |

## Colours: `colors`

Under `[colors]` you give colours names of your own, such as `accent = "#7aa2f7"`. A name can be used
wherever a colour is expected, also for colours further down the list.

A colour is one of:

- `"#rrggbb"` or the short `"#rgb"`
- `"#rrggbbaa"`, where the last two digits are the opacity: `00` clear, `80` half, `ff` solid
- `"none"` for nothing at all
- a name from `[colors]`

## The bar: `bar`

| Setting | Meaning | Default |
|---|---|---|
| `edge` | Screen edge: "top", "bottom", "left" or "right". | "bottom" |
| `screens` | "primary" for the main screen, or "all". | "primary" |
| `length` | "fit" follows the content, "fill" takes the whole edge, or a number (40 to 16000). | "fit" |
| `align` | Place along the edge: "start", "center" or "end". | "center" |
| `thickness` | Height of a horizontal bar, width of a side bar (16 to 400). | 44 |
| `margin` | Space between the bar and the screen edge (0 to 400). | 8 |
| `padding` | Space inside, before the first and after the last item (0 to 200). | 10 |
| `gap` | Space between items (0 to 200). | 10 |
| `radius` | Roundness of the corners (0 to 200). Half the thickness makes a pill. | 14 |
| `background` | One colour, or two for top and bottom: `["#223", "#112"]`. | "#16161ccc" |
| `backdrop` | "blur" blurs what is behind the bar, "none" does not. | "blur" |
| `border` | Colour of the thin outline. | "#ffffff29" |
| `shadow` | Strength of the shadow (0 to 1). | 0.5 |
| `font` | Name of an installed font. Empty for the Windows font. One font for the whole bar. | "" |
| `text_size` | Size of text (6 to 96). | 13 |
| `text_weight` | 100 to 900. 400 is normal, 600 semibold, 700 bold. | 400 |
| `text_color` | Colour of text. | "#f4f4f6" |

`text_size`, `text_weight` and `text_color` can also be set on a text, meter or apps item. Then they
count for that item only.

The bar stays clear of the Windows taskbar. It does not reserve room: maximised windows go under it.

With `backdrop = "none"` and a see-through background, the shadow shows through. Set `shadow = 0`.

If transparency effects are off in Windows Settings, "blur" becomes a solid background.

## Movement: `springs`

Each of these takes a `speed` and a `damping`, such as `bar = { speed = 15, damping = 0.78 }`.

| Setting | What moves | Default speed, damping |
|---|---|---|
| `bar` | The bar when its size, place or roundness changes. | 15, 0.78 |
| `items` | Items when they move along the bar. | 18, 0.8 |
| `highlight` | The highlight gliding between app buttons. | 22, 0.82 |
| `press` | A button giving way under a click. | 32, 0.6 |

- `speed`: 1 to 200. Higher arrives sooner. 5 is slow and 40 is very quick.
- `damping`: 0.1 to 4. Below 1 it overshoots and bounces. 1 stops cleanly. Above 1 it creeps in.

If animation effects are off in Windows Settings, everything moves at once and springs are not used.

## Readings: `data`

| Setting | Meaning | Default |
|---|---|---|
| `load_every` | Seconds between two readings of processor and memory load (0.5 to 60). | 2 |

Only what the skin shows is read. Without a meter or `{cpu}` or `{memory}`, load is not read at all.

## What is on the bar: `items`

Each item starts with a line `[[items]]` and needs a `type`. Items appear in the order of the file, from
left to right or from top to bottom. A bar can have up to 64.

| Setting | Meaning |
|---|---|
| `type` | "text", "meter", "apps", "line" or "space". |
| `id` | A name of your own. Optional. Give one to each of two similar items that you swap, and they glide past each other instead of changing their content. |

### `type = "text"`

| Setting | Meaning | Default |
|---|---|---|
| `text` | What to show. Can contain live values, see below. `\n` starts a new line. | required |
| `min_width` | Least width (0 to 4000). Stops the bar changing size with the text. | 0 |
| `align` | "start", "center" or "end" within that width. | "center" |

### `type = "meter"`

| Setting | Meaning | Default |
|---|---|---|
| `value` | "cpu" or "memory". | "cpu" |
| `shape` | "bar" or "ring". | "bar" |
| `label` | Text before the meter. Can contain live values. | none |
| `label_width` | Least width of the label (0 to 1000). | 0 |
| `length` | Length of a bar or diameter of a ring (4 to 1000). | 48, ring 20 |
| `thickness` | Thickness of the bar or the ring's line (1 to 200). | 4, ring 3 |
| `fill` | Colour of the used part. | "#7aa2f7" |
| `track` | Colour of the rest. | "#ffffff24" |

### `type = "apps"`

One button for each open window on the current desktop. Click a button to bring the window to the front.
Click it again to minimise the window. A bar can have one apps item.

| Setting | Meaning | Default |
|---|---|---|
| `icon_size` | Size of the icons (8 to 256). | 24 |
| `padding` | Space around the icon inside a button (0 to 100). | 6 |
| `gap` | Space between buttons (0 to 100). | 2 |
| `radius` | Roundness of the highlight (0 to 200). | 8 |
| `labels` | true shows window titles. Not on a side bar. | false |
| `label_width` | Width of a title (20 to 1000). Shrinks when many windows are open. | 120 |
| `hover` | Colour of the highlight under the pointer. | "#ffffff1a" |
| `active` | Colour of the highlight behind the window in use. | "#ffffff24" |
| `indicator` | Colour of the small line under the window in use. "none" hides it. | "#7aa2f7" |
| `minimised_opacity` | How visible a minimised window's button is (0.05 to 1). | 0.5 |

When there is no room for every window, titles go first, then the last buttons are replaced by a count
such as "+3".

### `type = "line"`

| Setting | Meaning | Default |
|---|---|---|
| `length` | Length of the line, across the bar (1 to 400). | 18 |
| `thickness` | Thickness of the line (0.5 to 40). | 1 |
| `color` | Its colour. | "#ffffff29" |

### `type = "space"`

| Setting | Meaning | Default |
|---|---|---|
| `size` | A number (0 to 4000), or "flex" to take all the room that is left. | "flex" |

"flex" needs a bar that is longer than its content, so use it with `length = "fill"` or a number. A flex
space on both sides of an item puts it in the middle.

## Live values in text

| Write | Shows |
|---|---|
| `{cpu}` | Processor load in per cent |
| `{memory}` | Memory in use in per cent |
| `{memory.used}`, `{memory.free}`, `{memory.total}` | Memory in GB |
| `{time:HH:mm}` | The time or date in a format of your choice |

Time codes: `HH` `H` 24-hour, `hh` `h` 12-hour with `tt` for AM or PM, `mm` minutes, `ss` seconds,
`dddd` Saturday, `ddd` Sat, `dd` `d` day, `MMMM` December, `MMM` Dec, `MM` `M` month, `yyyy` `yy` year.
Put words inside a time in single quotes: `{time:'week of' d MMM}`. Showing seconds makes the bar repaint
every second instead of every minute.

Write `{{` or `}}` to show a brace.
