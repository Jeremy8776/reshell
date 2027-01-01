# Data sources: a design

**This page is the design: what was decided on 27/12/2026, and why.** To make a skin, use [skin settings](SKIN-SETTINGS.md#data-sources). It is the reference, and where the two differ, it is right.

What is built, and where each is described:

| `from` | Built | How to use it | Why it is as it is |
|---|---|---|---|
| `"counter"` | 27/12/2026 | [Counters](SKIN-SETTINGS.md#counters-from--counter) | [Below](#counter) |
| `"media"` | 27/12/2026 | [What is playing](SKIN-SETTINGS.md#what-is-playing-from--media) | [Below](#media) |
| `"folder"` | 27/12/2026, and much since | [Files](SKIN-SETTINGS.md#files-from--folder) | [Below](#folder), then [files and menus](FILES.md) and [in place of Explorer](EXPLORER.md) |
| `"web"`, with `ask` | Yes | [Web](SKIN-SETTINGS.md#web-from--web), [ask](SKIN-SETTINGS.md#what-the-person-fills-in-ask) | [Below](#web), then [decisions](DECISIONS.md#the-web) |
| `"search"` | Yes. Not in this design | [Files by a part of their name](SKIN-SETTINGS.md#files-by-a-part-of-their-name-from--search) | [Decisions](DECISIONS.md#looking-for-files) |
| `"notifications"` | Yes. Not in this design | [Notifications](SKIN-SETTINGS.md#notifications-from--notifications) | [Decisions](DECISIONS.md) |
| `"questions"` | Yes. Not in this design | [Questions](SKIN-SETTINGS.md#questions-from--questions) | [Answer programs](ASK.md) |
| `"clipboard"` | Yes. Not in this design | [What you have copied](SKIN-SETTINGS.md#what-you-have-copied-from--clipboard) | [Decisions](DECISIONS.md) |
| `"items"` | Yes. Not in this design | [Events, tasks and notes](SKIN-SETTINGS.md#events-tasks-and-notes-from--items) | [Connect anything](CONNECTIONS.md) |
| `"new_files"` | Yes. Not in this design | [New files](SKIN-SETTINGS.md#new-files) | [Files and menus](FILES.md) |
| `"helper"` | 31/12/2026 | [Helpers](HELPERS.md) | [Below](#helper) |
| Feeds, with `"web"` | 31/12/2026. Not in this design | [News](SKIN-SETTINGS.md#news-read--feed) | [Decisions](DECISIONS.md) |
| `"mixer"`, `"outputs"`, `"microphones"` | 01/01/2027. Not in this design | [Each program by itself](SKIN-SETTINGS.md#each-program-by-itself-from--mixer) | [Decisions](DECISIONS.md#borrowed-from-taskbarcc) |
| `"batteries"` | 01/01/2027. Not in this design | [Batteries of your devices](SKIN-SETTINGS.md#batteries-of-your-devices-from--batteries) | [Decisions](DECISIONS.md#borrowed-from-taskbarcc) |
| `"ping"`, `"sound"` | 31/12/2026. Not in this design | [Ping](SKIN-SETTINGS.md#whether-something-answers-from--ping), [sound](SKIN-SETTINGS.md#how-loud-it-is-from--sound) | [Decisions](DECISIONS.md) |

Before there were sources, a skin could only show what is written into Reshell: a fixed set of values and seven lists. A source lets a skin show
anything: the weather, the song that is playing, the load of the graphics card, a folder, or what a program of your own says.

## The idea in six lines

1. A skin names a source: `[data.weather]`. `from` says what kind it is.
2. `pick` gives names to the parts of the answer that you want. The rest is thrown away.
3. Then it is a value like any other: `{data.weather.temp}`, in text, in `when`, in meters and in scripts.
4. `rows` makes a list of it: `of = "data.weather"`, with `{item.high}` in it.
5. Reshell does the reading. A skin and its script never touch a file, a connection or a program.
6. **What a skin sees can never leave the computer through a source.** That one rule shapes most of what follows.

A whole one:

```toml
[permissions]
web = ["api.open-meteo.com"]

[ask.latitude]
label = "Latitude of your town"
kind = "number"

[ask.longitude]
label = "Longitude of your town"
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
when."data.weather.failed" = { opacity = 0.5 }

[part.days]
type = "list"
of = "data.weather"
each = "day"

[part.day]
text = "{item.day:ddd} {item.high:0}°"
```

## The five kinds

These five were agreed. The table above has the ones that came later.

| `from` | Reads | Asks the person | New reading |
|---|---|---|---|
| `"counter"` | A performance counter of Windows: graphics card, disks, network traffic | No | `every`, 1 second or more |
| `"media"` | What is playing | No, but to press play or next | When it changes |
| `"folder"` | The names in a folder, never what is in the files | Yes | When it changes |
| `"web"` | JSON from one web address | Yes | `every`, 60 seconds or more |
| `"helper"` | JSON from a program of your own | Yes, twice: see below | When the program says something |

Like all readings, a source is read only while an open panel shows it. Two skins with the same source share one reading.
A skin can have at most 20 sources.

### Counter

```toml
[data.gpu]
from = "counter"
counter = '\GPU Engine(*engtype_3D)\Utilization Percentage'
join = "sum"
every = 2
```

- It gives `{data.gpu.value}`. Counters have their English names on every Windows.
- A `*` finds several. `join` makes one number of them: "sum", "max" or "average". Without `join` it is a list, and each entry has
  `item.name` and `item.value`.
- Windows has no counter for the temperature of the processor or the graphics card that works on every computer. Those come from a tool that
  offers them as JSON on this computer (`web`), or from a helper.

### Media

```toml
[permissions]
control = ["media"]

[data.song]
from = "media"

[part.song]
text = "{data.song.artist}: {data.song.title}"
on.click = "media play"
when."not data.song.playing" = { opacity = 0.5 }
```

- Values: `title`, `artist`, `album`, `app`, `playing`, `position` and `length` in seconds. `cover` is a picture:
  `type = "image"` with `of = "data.song.cover"`.
- It is the player that Windows thinks is in use. As a list (`of = "data.song"`) it has all of them.
- Actions: `"media play"` (which also pauses), `"media next"`, `"media previous"`. They need `control = ["media"]`.

### Folder

```toml
[permissions]
folders = ["Desktop"]

[data.desk]
from = "folder"
folder = "Desktop"
sort = "changed"

[part.files]
type = "list"
of = "data.desk"
each = "file"
direction = "grid"

[part.file]
type = "icon"
of = "item"
label = "{item.name}"
on.click = "open item"
```

- `folder` is "Desktop", "Documents", "Downloads", "Pictures", "Music", "Videos", "Recent", a full path on this computer, or `"{ask.place}"`.
- An entry has `name`, `kind` ("folder", "file" or "link"), `ending`, `size` and `changed`. A skin sees names, never paths, as with programs.
- `sort` is "name", "changed", "size" or "kind". `only = ["png", "jpg"]` keeps some endings. Hidden files are left out unless `hidden` says otherwise. `find`,
  `deep`, `filter` and `group` find files in all folders inside, keep some kinds, and put them together, see [the settings](SKIN-SETTINGS.md#finding-files-in-the-folders-inside).
- `"open item"` opens it as Explorer would, with all of Windows' own warnings. Only in `on.click`.
- `"reveal item"` shows it in Explorer, marked, and `"copy item"` puts it on the clipboard. In `on.click` and `on.right_click`.
- `"enter item"` goes into a folder and `"up desk"` back out, never above the folder that was allowed. `{data.desk.here}` is the name of the
  one that is shown, and `{data.desk.depth}` how many folders below the allowed one it is. Each panel has a place of its own, so two panels can show two folders.
- **OneDrive files that are only online stay there** until somebody opens one. Names and sizes come from the listing alone. Such files get the icon of their kind,
  and no preview is made.
- At most 20,000 entries are kept. `{data.desk.more}` says how many are left out.

Moving, renaming, deleting and dragging files was left out of this design. It is built since, with undo and questions of its own, see [files and menus](FILES.md).

### Web

- **JSON only, and only asking** (GET). There is no sending. Always `https`, except for this computer and devices at home, see below.
- `pick` and `row` are paths: `current.temperature_2m`, or `items.0.name` for the first of a list. A path that finds nothing gives a dash,
  as every reading does that is not there.
- `rows` is the path to a list. If it leads to a group of lists of the same length instead, as the `daily` above does, entry 3 has the third of each.
- `pictures = ["icon"]` in the source says that this field is the address of a picture. Reshell gets it, from allowed hosts only.
  Then `type = "image"` with `of = "item.icon"`.
- `link = "url"` says which field is a page. `"visit item"` opens it in the browser. Only `https`, only in `on.click`.
- A host is allowed by its full name. An answer that sends us on to another host is followed only if that one is allowed too.
- **This computer and devices at home** need their exact number and port, such as `web = ["localhost:8085"]`, and may use `http`. The question
  names them as such. A public name that turns out to lead into the home network is refused.
- Limits: 1 MB for an answer, 500 entries of a list, 5,000 characters for a text, 10 seconds, 4 requests at once. After a failure the wait doubles, up to an hour, and a server that names a
  time to wait gets it.
- Reshell sends no cookies, no Windows sign-in and nothing about the person. It calls itself `Reshell`. The server sees the internet address of
  the computer, as with any page, and the question says so.

### Helper

A helper is a program or script of your own that writes lines of JSON. It can be in any language.

**A skin never contains one.** Helpers are in `%LOCALAPPDATA%\Reshell\helpers`, one folder each. A skin only names it, so a downloaded skin
stays as harmless as it is today. The skin says in `about` which helper it needs and where to find it.

```toml
# helpers\gpu\helper.toml
format = 1
name = "Graphics card"
run = "python"
args = ["gpu.py"]
```

```toml
# in the skin
[permissions]
helpers = ["gpu"]

[data.card]
from = "helper"
helper = "gpu"
pick = { heat = "temperature" }
```

- Each line is one whole answer, such as `{"temperature": 61}`. A new line takes the place of the last.
- `every = 60` in `helper.toml` is for programs that say one thing and end. Without it the program runs on and writes when it has news.
- **Two questions.** First Reshell shows the command and says plainly that this program can do everything that you can do on the computer. That
  is asked once for the helper. Then once for each skin that wants to read it. A changed `helper.toml` is a new question. A changed
  program is not: we cannot see all the files that a program loads.
- It starts when a panel shows it and is ended 10 seconds after the last one closes. Windows ends it with Reshell, also after a crash.
- It never runs as administrator. It gets nothing from the skin, not even which one asks.
- Limits: 256 KB for a line, 10 lines a second. One that fails is started again after 5 seconds, then later each time. After five failures
  it waits for the person. What it writes as errors is on its page in the control panel.

## What the person fills in: `ask`

A town, an address or a key does not belong in a skin that is passed on. `[ask.name]` puts a field on the page of the skin in the control panel.

| Setting | Meaning |
|---|---|
| `label` | What the person reads. |
| `kind` | "text", "number", "choice" (with `of = ["a", "b"]`), "folder" or "secret". |
| `default` | Until somebody says otherwise. Not for a secret. |
| `to` | Secret only: the one host that gets it. |

- `{ask.town}` works wherever a value works. The answers are Reshell's, in `answers.toml`, so sharing a skin does not share them. Only the person can
  change them, no slider, field or script of the skin.
- **A secret works only in `address` and `header` of a web source** whose host is the one in `to`. No text and no script can read it. It is
  encrypted for the Windows account, and never in a message or in `crash.txt`.
- `header = { Authorization = "Bearer {ask.key}" }` is for services that want the key there.
- A source with an empty `ask` does not run. The control panel says what is missing.

## States of a source

Every source also has `waiting` (no answer yet), `failed` (the last try went wrong) and `age` (minutes since the last answer). `pick` cannot use these
names. After a failure the last answer stays, so a panel does not go empty when the connection does. Why it failed is on the page of the
skin, with the line.

## Two additions to text

These are needed or a source looks raw. They work for every value.

| Write | Shows |
|---|---|
| `{data.weather.temp:0}`, `:0.0` | A number with no digit after the point, or one |
| `{item.day:ddd}` | A date in the codes that `{time:...}` has. For text such as `2026-12-27` or `2026-12-27T12:30` |
| `{item.size:size}` | Bytes as KB, MB or GB |

## Why nothing gets out

Skins show window titles without asking, because until now they had nowhere to send them. With web sources they would have. So:

- **An address and a header hold only fixed text and `ask`.** A live value, `my.` or `item.` in them is an error when the skin is read.
- A script reads `data.weather.temp` and no more. It cannot make a source, change one or ask for a new reading.
- Pictures and links come only from what the server itself said, never from a `my.` value.
- There is no action to read again at once. `every` decides.
- A helper gets nothing from a skin.

**What remains.** A source is read only while it is shown. A bad script could open and close a panel in a pattern, and an allowed server
could see that. With 60 seconds between readings that is a few signs a minute, to a host that the person allowed. Reading all the time would close
the gap and break "idle costs nothing", so it stays and is written down here. A server that is allowed also decides what the
skin shows, as any web page does.

## Permission

`web`, `folders`, `helpers` and `"media"` under `control` join the same list and the same single question. Its lines say what is meant:

    Get data from api.open-meteo.com. It will see your internet address
    See the names of files on your Desktop, and open those you click
    Read what the helper "Graphics card" says

- A source whose host, folder or helper is not in `permissions` is an error, with the line to add.
- The question comes when the skin is switched on. Until it is answered, and after a no, the skin runs and its sources stay `waiting`.
- An answer from before this counts as before: it allows none of the new things.

## How it is built

- **One new kind of name.** `Name::Data(source, field)` in `crates/skin`, beside `My` and `Item`. After that, a new thing to show needs
  no change to the format. `data` can then be no name of a panel or part, because
  `data.open` in a condition would mean its state.
- **Entries are ordinary records**, as the lists of a script are. Lists, search with `find`, gliding by `id` and `most` work at once. Files also have an
  icon, so they join windows and programs as things that have one.
- Scripts get only the sources whose names they contain, as they do with readings now. The names that `data` has today, such as `cpu`, are taken.
  When Reshell adds one later and a skin already uses it, the skin's own counts, so old skins go on working.
- **A crate of its own, `crates/sources`**: a thread for each kind, a sender for news, no knowledge of skins. `crates/skin` stays without Windows code and does
  the checking.
- Nothing new to download for it: WinHTTP for the web, PDH for counters, `Windows.Media.Control` for media, `Windows.Data.Json` for JSON, and
  a Windows job object that ends helpers.
- `--check` tells about sources without reading them. `--render` shows made-up answers from `sample.json` beside the skin, so no real data gets into a
  picture.

### Checked on 27/12/2026, on this computer

- An ordinary program without a package may ask Windows for the media players, and gets everything from a real one: title, artist, album, times and cover.
- The counter for the graphics card works. It had 476 entries at that moment, so `join` is needed. What it costs is in the [decisions](DECISIONS.md#data-sources).
- The answer of Open-Meteo has the shape that the example uses.
- From Microsoft's pages: `PdhAddEnglishCounter` takes English names everywhere. Windows sign-in is **not** held back for `localhost` and number addresses by the
  usual WinHTTP setting, so signing in has to be switched off altogether.

### Order, each with a skin to use

1. **Built.** The name, the states and the text codes, with **counter** and **media**. No new question to the person except for the media buttons.
   Skin: a player with the graphics card's load beside it.
2. **Built.** **Folder.** Skins: `files`, the files of the desktop, and `stack`, which opens from a dock.
3. **Built.** **`ask` and web**, with `pick`, `rows` and `sample.json`. Skin: `weather`.
4. **Built.** **Helper.** It has [a page of its own](HELPERS.md). Example: `examples`, with temperatures.

Step 4 is not in a release yet. Signing should come before it reaches other people: an unsigned program that starts hidden programs looks bad to virus scanners.

### Tests that must be there

- Every way to get a live value into an address, a header, a picture or a link is refused, with its line.
- Answers made to do harm: deeply nested, 1 MB and one byte, broken text, endless, slow, sent on to a host that is not allowed, a public
  name that leads home.
- Folders: a way out with `..` or a link, a folder that goes away, 100,000 entries, files that are only online.
- Helpers: one that hangs, floods, ends at once, starts others, and one whose Reshell is ended by force.
- A secret in no message, no file and no picture.

## Left out on 27/12/2026

RSS, which has come since. Sending data (POST), orders to a helper, and reading what is in a file are still left out. Calendars, and files with events, tasks and notes, are in: the person
[connects](CONNECTIONS.md) them, and a skin sees only what is in them.

## Decided by Jeremy on 27/12/2026

1. **Reshell may go online, only to addresses that the person allowed.** Step 3 is built, so the README changed from "no code that goes online" to
   "only to addresses you allow".
2. **Skins never bring a program along.** Rainmeter lets them, which is easier for people who install a skin, and less safe.
3. **Showing what is playing needs no question**, as with window titles, since nothing can get out.
