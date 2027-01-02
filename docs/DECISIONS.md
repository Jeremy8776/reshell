# Technical decisions

Choices made since December 2026. The goal and Jeremy's own decisions are in `BRIEF.md`.

## Structure

- `crates/skin`: the panel format (step 3): validation, states, actions, layout and movement. No Windows code.
- Text sizes come in through a trait, so tests need no window.
- `crates/script`: runs the scripts of a skin and holds them to their limits. No Windows code.
- `crates/sources`: performance counters, what is playing, folders, files by a part of their name, notifications, the clipboard history and the web, for the data sources. Nothing else goes online. It knows nothing about skins.
- `crates/address`: web addresses: which ones a skin may name, and which numbers may be behind a name. `skin` checks with it and `sources` asks with it, so both have the same rules. No Windows code.
- `crates/files`: changes files through Windows, and takes that back. It knows nothing about skins or permissions. See [Files and menus](FILES.md).
- `crates/taskbar`: hiding the taskbar and the icons on the desktop, giving them back, and keeping room for the bar.
- `crates/tray`: finds the icons beside the clock and passes clicks on to their programs.
- `crates/reshell`: windows, drawing, system readings and input.
  Windows and menus of Windows about files, such as the properties, are in a process of their own (`helper/`), because they load code of other programs. A bad one takes only that process with it.
- `crates/reshell/icon`: our own icon, the coil: a shell in three half discs with something soft inside, after the hermit crab.
  Jeremy chose it on 27/12/2026. `files.ico` is a folder in the same colours, for the window with files. `package.ico` is the coil with a green plus on it, for `.reskin` files
  (Jeremy, 30/12/2026: "similar to how rainmeter do their icon and icon for packages"). `tools/make-icon.py` draws all three, so change them there. `build.rs` puts them into `reshell.exe`.
- `vendor`: three unchanged crates from Smooth. See `vendor/README.md`.

## Skin format

- One folder per skin with one `skin.toml`, and beside it scripts and pictures. The design is in `PANELS.md`.
- Settings are read by hand from the parsed file, not with derived code. That way every mistake is
  reported at once with its line, and a typo gets a suggestion.
- **A part can simply be deleted.** A name in a `content` that no part has is left out, and the rest of the skin counts. The control
  panel says so. A message on the screen comes only when a part that nothing holds has nearly that name, because then it is a slip.
  A similar part with a place of its own does not count: without `clock`, `start` still has its `lock`. What needs the part
  to mean anything, such as `each` of a list or a place beside it, is still a mistake.
- Unknown settings are errors. Every number has a range. Files over 256 KiB are refused.
- Limits: 32 panels and 400 parts for each skin. The control panel comes inside Reshell and may have more parts.

## Letters

- **What changes the room of a text is kept apart from what does not** (`lettering.rs`). A font, italic, spacing and capitals count when a text is measured. A shadow and an outline lie around it and move nothing, so
  they can come under the mouse without the panel jumping.
- **Plain text goes the old way.** The painter of the vendored crate does it, with one question more. Only text that needs something else goes to `crates/reshell/src/fonts`, which sets it with DirectWrite and
  hands the pixels over. That crate is an unchanged copy, and it keeps to itself what it paints on.
- **A shadow and an outline are stencils with a colour, as the letters are** (`draw/below.rs`), so their colours glide in the compositor and nothing is painted again. They are larger than the part, so nothing is cut off there.
  They are worked out from the pixels of the letters: that works the same for every font and for emoji.
- **The outline lies behind the letters.** One that eats into them makes small text hard to read, and that is what it is for.
- **Default: a soft dark shadow close by**, 1 down and 4 soft. The colour alone is enough to say. None of the default widgets uses it: all of their text has a ground of its own.
- **A font belongs to the skin that brings it.** It is in memory for that skin alone (an in-memory loader of DirectWrite), and never in Windows. So two skins can bring different fonts of one name, nothing stays behind, and no
  administrator is asked. The price: two skins with the same font have it in memory twice.
- **One rule for where fonts lie:** beside `skin.toml`, as pictures and scripts do, and in the folder `fonts` of a pack for all of its skins. A second place inside a skin would only be one more thing to look up.
- **A font is a stranger's file that Windows reads.** So its beginning and its table of contents are checked first (`shape.rs`): a known kind, every table inside the file and none twice, all that letters need, and at most 16 MB.
  Collections and fonts for websites are refused. What is inside the tables is checked by DirectWrite.
- **A font that is not there is no mistake.** The skin works with the Windows font. `--check`, the message on the screen and the page of a package say so.
- **A skin that names no font reads none**, also when there are font files beside it.

## Several skins at once

Any number of skins can be on together, up to 12. Each has a desk of its own: its files, mistakes, scripts, values,
answers, panels and timer. So a skin that breaks takes nothing else with it, and one skin cannot reach another.

- **Switching on is not the same as choosing.** The switch beside a skin decides what is on the screens. A click on the
  skin only turns the page of the control panel to it. The page can be about a skin that is off.
- **One rule for everything that two skins can fight about: the skin that was switched on first keeps its place.** The
  page of a skin says when it had to give way, and to which one. To change who is first, switch the first one off and on.
  - **Bars at one edge stand side by side**, 8 apart and centred as a group, in the order they were switched on. Only a
    full edge opens a second row, further in, and the skin that was switched on first chooses first. Only bars that are
    open from the start count, in their size at rest. A popup at an edge pushes nobody away.
  - **Room in place of the taskbar** reaches from the edge as far as the last bar that asks for it.
  - **The shortcut, the Windows key and Alt+Tab** open the panel of the first skin that has one for them. A skin with keys of its own leaves the shortcut
    to the next one.
- **What lies on top is the skin that was used last**, by a click or because a panel of it came up, within the layers that
  the skins ask for. A panel that only moves or grows stays where it is in the pile. The control panel stays above them.
- **The keyboard** is with the panel that was opened or clicked last, as with ordinary windows. When it closes, the
  keyboard goes back to the program the person was in, also when it went from one skin to another in between.
- **A click on another skin** is a click beside, so an open panel closes.
- **Bars can be dragged** unless the skin says `drag = false`. They slide along their edge, go to the opposite edge when
  the mouse is in that half of the screen, and to another screen. A flat bar never becomes an upright one: its skin was
  not made for that. A bar that is shown on several screens stays on them.
  - A dragged bar gets exactly its place, and the others make way while it moves. Each stands as near as it can to where
    it wants to be (`line.rs`: a least squares fit that keeps the order, in which the dragged bars weigh most).
  - **All bars of a line have one middle**, that of the one that reaches furthest in, because a thin bar and a thick one
    with their own margins looked crooked beside each other. A bar with `margin = 0` still touches the edge.
  - **Dragged panels snap to a grid** (`grid.rs` in `reshell-skin`) of 16 from both ends, 8 in from the edge. The ends and
    the middle pull harder. The place where a panel was dropped is what is kept, and it snaps when it is drawn, so
    switching the grid off brings back exactly that place. Close to another bar the hand decides, not the grid. A panel
    with `throw` does not snap. Nor does an ordinary window (`window = true`), which cannot be pinned either: it is moved and
    pulled like those of other programs.
  - **The lines of the grid** can be shown on every screen: above programs, below the panels, and clicks go through. They
    come from the same numbers, so what snapped touches a line.
  - **Guides like those of a drawing program** (`guides.rs`), also without the lines of the grid: with all of them on the screen nobody sees which one counts. Jeremy asked for them with the grid on, and for guides as in Photoshop with
    the spacing in pixels. A line to another widget goes only from one to the other, and one of the grid across the screen. They come from the same sums as the snapping. They are pink, so that they stand out among the blue lines of the grid.
  - **The distances** (`widgets/spacing.rs`) count pixels of the screen, because that is what a picture of it shows, and not those of a skin. On each side only the nearest widget counts, and the screen only where there is none, or numbers
    would cover everything. With Shift they stay, because then the person places by eye. A bar that reaches out for another one has neither.
  - **Equal gaps** pull a widget too, but never nearer than 8, where others would have to make way.
  - **Pinned** means that the mouse cannot drag it and no other bar pushes it. What it is joined to is pinned with it.
  - **Bars that are dropped close to each other are joined** (`bonds.rs`): no gap, as thick as the thickest and in its
    colours, unless its text could not be read on those. From 32 apart they reach out for each other, from 22 they are
    joined when the hand lets go. They are dragged as one. Shift keeps a bar apart or pulls it out. Only bars at an edge
    join, not widgets, bars that slide away or bars with `drag = false`. Each stays the panel of its own skin: its window,
    script and permissions are its own.
  - **Joined bars keep one middle** (`middle` in `places.toml`), since 02/01/2027. It is worked out when they are dropped or pinned. Before, the one dragged last said where all of them are, so with a
    dock among them they slid to one side with every program that closed. At an end of the screen that end stays and not the middle. A file without it works as before until the next drag: at the start of Reshell nobody knows how long the dock was back then.
  - **Joined bars lie on one sheet of glass** (`merged.rs`), since 30/12/2026. The longest paints it, below the windows of the others,
    which show only their parts. Before, Windows blurred what is behind each bar alone,
    so a joined bar of Frosted Glass looked like pieces beside each other. While two still grow together each has its own sheet, and so
    has a bar whose text could not be read on that of the others.
  - **Blurred glass has no shadow below it**, only around it (`draw/hollow.rs`). Windows now and then took the shadow into the blur
    when a neighbour was painted anew, so whole bars of a joined one changed their shade under the mouse. Measured over a plain
    window on 29/12/2026: up to 12 of 255 before, up to 4 after.
  - Popups go with their bar. The room in place of the taskbar changes when the bar is let go, not on the way, so that
    windows do not jump about.
- **Places made by hand are kept** in `places.toml` beside `settings.toml`, for bars and widgets: by skin file, panel and
  screen. A screen is known by a number made from its Windows device name, not by its position. When it is not there, the
  panel goes back to where its skin has it. "Put it back" on the page of the skin forgets them. A copy of a skin takes
  them along.
- **Widgets know of each other** (`widgets/`, 01/01/2027), but their skins do not. It belongs to the person, like the place itself, so no skin had to change. Until then two of them could lie on each other.
  - **The others make way at once**, and not only when the hand lets go. The other way was that the dragged one goes to the nearest free place at the end. Then a person sees only after letting go what they get.
    Bars make way at once too. Those that make way are on a soft spring, so a hand that only passes by hardly stirs them, and all is worked out from where they were at first, so they go home exactly.
  - Only those that are in the way move, and they push nobody else. A chain could stir the whole desktop for one small step.
  - One that is pinned, has `drag = false` or lets clicks through stays. What is let go on it goes to the nearest free place. So does one for which the others find no room.
  - **A widget beats the grid.** What people see is the gap between two widgets, not their distance from the edge of the screen. Such a place is kept as exact (`exact = "yes"` in `places.toml`), and the grid leaves it alone. Older versions
    do not know that word and put the widget on the grid.
  - **Groups are the ties of bars** (`joined` and `order` in `places.toml`), so an old file still works and there is one way to keep them. The offer needs a rest of 0.6 seconds: widgets stand side by side much more often than they belong together.
  - One that flies (`throw`) does not snap, because it goes where the hand throws it. Others make way where it lands. If something pinned is there, it is thrown a little stronger or weaker.
  - **Choosing takes the keyboard** to the widget that was clicked, as with any window. So Esc needs no hook and is taken from no other program, and goes back where it was after that. Shift does nothing new in text fields and in lists of
    files, where it had a meaning already.
  - Movement: the one in the hand goes with it, and only the last bit to where it snaps is on a spring. Those that go along follow a little later the further away they are.
  - **Without a hand they step aside, but their home stays** (`widgets/aside.rs`). Jeremy showed a calendar that had grown over the notes below it. Of two, the lower one goes, so the one that grows does not jump away under the mouse, and a
    whole column moves down. Only home is kept on the disk, and the rest is worked out from there, so nothing creeps away over the days. Places from before count as in the way only where they really lie on each other. What was laid on
    another one with Shift has `over = "true"` in `places.toml` and is left alone. So are two panels of one skin that the person has not dragged, because its author wanted them so.
  - **A pinned one shows a pin** (`draw/badge.rs`, `widgets/pin.rs`). Jeremy: there should be a difference between pinned and draggable. It is there only under the mouse, because at rest it would be one more thing on the desktop. It swells when
    somebody pulls, so the pull has an answer. Bars do not have it. It is no button: a click there is meant for the widget.
  - Nothing of this runs at rest. It is worked out anew only when a widget has another size or place, or comes or goes.
- **When nothing works**, and only then, the starter skin that is built in is shown. Otherwise a skin that has never
  worked shows nothing but its message. Messages about several skins stand one above the other.
- **Readings are shared.** The clock, the load, the volume and so on are read once for all skins, and only what an open
  panel shows. The load is read as often as the skin wants it that asks most often. News is drawn only by skins that
  show it.
- The limit of 12 is there so that a slip cannot fill the screens. It is no technical bound.
- The skins that are on are kept in `settings.toml` as `skins`, in their order. A file from before, with one `skin`, still
  counts. The next change writes the list.
- `reshell dock notes` shows these two and no others. That is remembered only when something is switched after that.
- "Make a copy" puts the copy in the place of the original, or there would be two that look the same.

### Size, and clicks that go through

- **The size of a skin belongs to the person** (`zoom.rs`), so no skin can set or read it. It multiplies with the scale of the screen: a desk sees each screen
  through `Screen::zoomed`, with larger pixels and fewer of them. Nothing is stretched, so text stays sharp, and hit testing, menus "beside" a part and
  snapping need no sums of their own.
- **What skins have in common is counted in pixels of the screen**: the bars at an edge, joins, the grid and the places that were made by hand. So bars of
  two sizes can stand side by side and join, and a panel stays where it is when its size changes.
- The windows of Reshell itself do not follow it, so the way back can always be read.
- Icons of programs come from Windows with 48 pixels, so they are soft from about 200% on, as they are on a screen at 200%.
- **Clicks go through** (`through.rs`) with a window for the mouse that is layered and transparent. Windows then gives the mouse to the window below, also to
  one of another program, and screen readers still find the panel. We see no mouse there at all, so Shift and right click do nothing either.
- **It is not offered where the person would be stuck**: a bar with buttons, a bar that slides away, an ordinary window. The file of the skin says so, without a guess.
  Other skins with buttons get a warning. The page names the way back before and after.

## Reshell's own files

`settings.toml`, `permissions.toml`, `answers.toml`, `places.toml`, `recent.txt`, `pinned.txt` and `pinned-bar.txt`, all in one folder (`store.rs` writes them).

- **One mistake takes nothing else with it.** A wrong or unknown setting has its default, the others count. The person is told
  the line at the start. So a file of a newer Reshell also works in an older one. The same holds for each answer about a skin (one that
  makes no sense allows nothing, and the question comes again) and for each place of a panel.
- **Reading never changes a file**, so a mistake can still be put right.
- **Nothing is lost by writing.** Before Reshell writes over a file with a mistake in it, it keeps that one as
  `settings.toml.broken`. A file that Windows does not let us read is not written over by switching something.

## Live reload

- The rule "accept completely or change nothing" and the check for unchanged bytes follow `LiveFile` in
  Rust UI Live. No code was taken: that project checks its file ten times a second, reads JSON with a fixed
  schema and includes a network endpoint, none of which fits here.
- Windows wakes our thread when the folder changes. The file is read after 60 ms of quiet.
- A mistake in the grammar of a script refuses the save like a mistake in the skin.
- The error message is drawn by the program with its own font and colours. A skin cannot hide it.

## Control panel

- **Drawn by our own engine.** It is a panel like any other, from a skin file that is built into the program
  (`panel.toml`, `home.toml`, `gallery.toml`, `page.toml`, `layouts.toml`, `connections.toml`, `settings.toml`, `version.toml`, `editor.toml` and others in `crates/reshell/src/own`). So there is one way of
  drawing, one keyboard, one screen reader.
- **A desk of its own.** Everything that belongs to one running skin (its panels, values, scripts, answers) is in a `Desk`,
  and the control panel has one as well. A broken skin cannot take the control panel with it.
- **Made for the first five minutes** (Jeremy, 30/12/2026: "still a little complicated for first time users"). Somebody new wants to see what there is and switch it on, so:
  - The first page is "Home": what is on now, with its switch, then the packs, then up to three next steps (colours, the Windows taskbar, starting with Windows). A step goes away when it is done, and "Do not show these" puts all of them away for good (`next_steps` in `settings.toml`).
  - A pack opens on all of its skins at once, each with a picture and a switch. That is two clicks to a skin that runs, and it was four. The folders are buttons above the pictures, and still a list on the left.
  - A setting is a switch that says what it does when it is on, such as "Hide the Windows taskbar". Before, it was a button whose words changed with its state. `setting_facts.rs` has all of them, so a new one is one line there.
  - The page of a skin begins with its picture. What it still waits for comes before its looks, and its file is folded away under "For makers of skins".
  - It opens at 1240 by 820. A size that somebody has chosen stays.
- **The pictures are files, `preview.png` beside the skin**, and not painted live: 24 running skins would cost time and memory, and ask for what they may see. `tools/make-previews.py` paints them with made-up data, so nothing of a person is in them.
  A skin that arranges windows gets made-up ones in its picture (`flat/arranged.rs`): empty boxes said nothing to somebody new (Jeremy, 30/12/2026). Zones have one in the hand with the key to hold, a layout has one in every place.
  Only the control panel can show a picture by the name of its file. A skin that tries is refused, because it could reach every file that way.
- **A pack can have an icon** (Jeremy, 30/12/2026: "we should have icons for our custom bundels"). It is a file, `icon.png` beside `pack.toml`, as the picture of a skin is, and no line in `pack.toml`. A pack without one looks as before.
  "Default" and "Your own" have none: the icon is for what somebody has put together. In a package it has to be a PNG, like every picture there. On the disk a broken one only leaves its place empty.
- **It opens with folders** (Jeremy, 29/12/2026). First a card for each pack or folder of skins, a click opens it, and another click opens the page of a skin.
  On the left the same folders open and close below each other, so the list is short. The menu of a panel leads straight to the page of its skin.
- **All that comes with Reshell is under one roof** (Jeremy, 29/12/2026): one folder with folders in it. The person's own skins and packs stand beside it.
  On the left the roof is open at first. The first page has one card for it, also while nothing stands beside it (Jeremy, 30/12/2026). So it looks the same before and after the first pack is added.
- **That roof is the pack "Default"** (Jeremy, 30/12/2026): all 24 skins that come with Reshell are one pack, the base that others build on. It is a pack by its name only.
  The skins stay in `skins/dock` and so on, without a `pack.toml`, because what is switched on, allowed and picked is kept by those paths, also in layouts. An update by ZIP file would leave the old folders behind too.
- **Those folders are by what a skin is for**, which it says itself with `kind`. Demos are in the last one and carry a mark, so nobody takes one for something to use every day.
  A copy is in "Your own", whatever it is for, and keeps the mark of a demo.
- **What belongs together stands together.** On the right one page about the
  chosen skin, with a row for each question: which colours, how do I change it, what may it do, which keys open it,
  where is its file. A row that has nothing to say is not there.
- **Reshell's own settings are a page of their own**, one list of switches under four headings, reached from the bottom left: the shortcut, the Windows key, Alt+Tab, the Windows taskbar, the icons on the
  desktop, starting with Windows, new versions and quitting. They hold for every skin, and two of them are rare and have consequences, so they no longer stand below every
  page. A hidden taskbar is named beside "Settings", so whoever misses it finds the way.
- **A mistake turns the page round**: the mistakes first, then the file they are in, then the rest.
- **Skins can be told apart.** Each has a small tile in its own colours: the ground of its first panel, its text, and the
  most colourful colour it has a name for. The skins stand under the name of their place when there is more than one.
  The folder is named only when two skins of one place have the same name.
- **A pack has a folder of its own**, after the person's own skins. A pack is a folder of skins, so adding one is copying a folder or installing a [package](#packages),
  and removing it is deleting that. A copy of a skin in a pack goes beside the pack, because it is the person's own.
- **It is a window with a button on the taskbar.** So it can be found, minimised and closed like any other, and the skins that list windows have it too.
  Closing it there closes only the control panel. Reshell goes on.
- **It can be resized, maximised, minimised and closed**, and remembers its size and place. All of that is what `window = true` gives any skin.
  Below 720 by 420 its two sides get in the way of each other, so it goes no smaller. A test goes through all pages at that size.
- What a skin says about itself (`about`) stands under its name. It is a setting of the format and may be left out.
- A long path loses its middle, not its end. A screen reader gets all of it.
- **Orders, not scripts.** A button of the control panel leaves an order such as `taskbar`, and `own/mod.rs` carries it out.
  Only the desk of the control panel can leave one. In a skin the same words call a function of its own script, no more.
- A skin can draw something that looks like the control panel. It can do nothing with it that a skin cannot do anyway.
- **It is made when it opens and thrown away when it closes**, so it costs nothing while nobody uses it.
- The list has the skins beside those that are on, and those in the nearest `skins` folder. A place stays in the list until
  Reshell ends, also when a skin of another place is chosen, so nothing moves under the mouse. All of
  the skins are read when the panel opens, which is how it knows about their mistakes.
- A click on the icon beside the clock opens it, a right click opens the menu. Starting Reshell again does it as well.
- When it closes while a skin is chosen that is off, that choice is forgotten.
- **The menu is a panel of Reshell's own** (`menu/`), on a desk of its own like the control panel, so it looks the same and works when
  every skin is broken. A menu of Windows cannot be drawn in our colours without tricks that Windows does not promise. No skin
  and no theme can change it. The layouts take the place of the rows, because a second panel beside it would need more room.
- The menu names the skin whose panel was clicked, and can open its file or switch it off.

### Another language

`crates/reshell/src/words`, with the texts in `crates/reshell/languages`. How to write one is in [translate the control panel](TRANSLATING.md).

- **The English text is the key.** The code says `say!("{keys} opens it", keys = k)`, so whoever reads the code reads what the person reads, and English needs no file. The price: who changes an English text changes `de.toml` as well, and a test says so.
- **The files of the panel know nothing of it.** The texts in `own/*.toml` are replaced in the one text that they make together, just before it is read as a skin. The parts stay the same and in the same order, so a change of the language is a new skin for the same session, like a theme: what is open, typed or scrolled stays. The button that was clicked is brought into sight again, because the texts above it have another length.
- **Sentences of other parts are known by their words** (`[sentences]`). Why a package cannot be used is said in the terminal, in questions and in the panel. The parts that say it know nothing of languages, and only the panel looks the finished sentence up, with places for what changes in it.
  The other way would be a number for each message in five crates, for one place that shows them in another language. What is not found stays in English, so a miss is never worse than before. A test finds the sentences in the code of these parts, so a changed one is noticed.
- **The language belongs to the thread, and only while the panel is open.** Everything else speaks English at any time: tests do not depend on the PC, and `--check` and `--render` say the same everywhere.
- **Questions, menus and notices stay in English.** A question about permissions has to be exact, and nobody who speaks German has checked the translation yet. The sentences in it are the same as on the page of the skin, so they are ready for it.
- **A file is only text.** An entry with other places than the English is not used, so no file can show another value or hide one. Its name has only letters, digits and `-`, so it is no path. The folder is looked at when the panel opens and after a click in it, and not watched.
- **One and many are two texts,** chosen in the code. That is right for English and German. A language with more forms needs words that fit every number, or a rule in the code when somebody brings one.
- **Mistakes in a file that somebody writes stay in English,** because they name settings and values of that file.

## New versions

`crates/reshell/src/update`. It tells the person and opens a page. It downloads and replaces nothing.

- **Nothing goes out before a yes.** The question comes 20 seconds after the start, in a window of our own and not in a box of Windows, because such a box takes the
  keyboard. It stays until it is answered, and comes again with the next start if it was not. "Check now" is a yes for that one time.
- **One question to `api.github.com`**, `releases/latest`, over the same WinHTTP code as the web sources of skins, with the same limits. It is the same from
  everybody and does not name the version that asks. The comparing is done here.
- **Nothing of the answer is shown or opened but a version of three numbers.** The address of the page is made from it, so an odd answer cannot lead anywhere else.
- `releases/latest` leaves out drafts and pre-releases. When there is no release it says 404, which counts as "nothing new" and not as a failure.
- Once a day while it runs. After a failure an hour, or as long as GitHub says, a day at most. Nobody hears of a failure, unless they have just clicked "Check now".
- **The window is on the "top" layer.** Tried on the "normal" one on 28/12/2026: a window that does not take the keyboard then comes up behind a maximised one, where nobody sees it.
  A full-screen program hides it. It cannot be used with the keyboard, so the control panel has the same buttons.
- It is a desk like the control panel, with a number of its own and no button on the taskbar.
- "Not now" is not written down. "Skip this version" is `skip_version` in `settings.toml`, the answer to the question is `look_for_updates`.
- An update replaces the skins that come with Reshell, so the window and the page both say what to do first. What was changed is kept, see below.

## Skin editor

- **It changes the text, not a copy of the skin in memory.** The parser says where each value stands (`write.rs`), and only
  that piece is replaced. So comments, order and layout stay. Afterwards the text is read again as a proof.
- **Read first, then shown, then saved.** Each change goes through the same reader as a saved file. What it refuses changes
  nothing, neither on the screen nor in the file, and the message says why.
- **The file is never half written.** The new text goes to a file beside it (`skin.toml.new`) and takes the name of the old
  one in a single step. It is saved 0.4 seconds after the last change, when the editor closes and when Reshell quits.
- **Another program's version counts.** If the file is not what we wrote last, nothing is written over it. The page says
  that the last change was not saved, and the steps back are forgotten.
- **Scripts, states and open panels go on** while the look changes. Saving the file by hand starts them again.
- **Questions instead of one long list.** The left has six topics: colours, text, shape, size and place, movement, and
  everything (`topics.rs`). One is open at a time, with the things that have such a setting in the file. The parts of a panel
  are listed only while that panel is chosen. The right shows the settings of one thing for that topic, and those of a state,
  such as "When hover", are folded away with their number.
- **The colours have two levels** (Jeremy, 30/12/2026: "overall theme colours and then like the fine tune but they should both bring
  the preview in"). "Theme colours", those that the whole skin shares, are first and chosen whenever the topic opens. "Fine tune" below
  them is closed until somebody opens it, and has the panels and parts. "Point at it" opens it too. A skin without named colours has no
  first level, so its panels are listed at once. The other topics have nothing for the whole skin to begin with, so their lists stay as
  they are.
- **The editor says "Background", the file says `paper`** (Jeremy, 30/12/2026: "people expect background, text or headings, body etc.").
  `words.rs` has the everyday name of each usual colour and what it is seen on, and writes the names of parts as a person would. The files
  and all themes keep the short names, so nothing that people have made breaks. In a field for a colour both can be typed. Headings and
  body text share `ink`, so they are one line.
- **The settings get no wider than 720.** On a screen of 2560 a value was a hand's width away from its name. What is left belongs to the
  panel that is worked on, which stands in the middle of it.
- **"Point at it"** is quicker than looking for a name: the part under the mouse has an outline, and the click that chooses
  it does nothing else. On another skin it takes that one into the editor. The outline is a text that is shown and never
  saved, like the hop of a spring. A thing that is chosen in the list has it for a moment too.
- A closed panel opens while something in it is worked on, and closes afterwards. One that was open stays open.
- **What counts for the whole skin has a panel as its preview** (`preview` in `own/pointing.rs`), so a colour of the theme is seen at once.
  It is the panel that was worked on last, or else the first that is no bar, one that is always open before one that is closed. Menus at
  the mouse and panels about an entry of a list are never taken, because they would be empty. A bar is only taken when the skin has
  nothing else, and stays where it is.
- **That panel comes out at the side of the editor and belongs to it** (Jeremy, 30/12/2026: "should be like a side panel that
  comes out to the side of the app either inside if maximised or to the side if the default size"). It is at the right, level
  with the editor's top, and at the left when only that has room. It stays at its side until there is no room there. It goes
  along when the editor is dragged, pulled at an edge or sent to the taskbar, and to another screen (`own/room.rs`,
  `own/dock.rs`).
- The editor keeps its size and place when there is room. Otherwise it goes sideways as little as it can, and gets narrower
  only when that is not enough. The panel is never above or below it. When the panel or the editor closes, the editor is as
  large as before and where it was, unless the person has put it somewhere else meanwhile.
- **An editor that fills the screen stays that way.** The settings get narrower and the panel stands beside them, below the
  buttons of the window, which stay in their corner.
- While the editor is in the hand, the panel only goes along, even over the edge of the screen. Whether there is room is looked
  at when the hand lets go, or the two would jump about.
- What is always there, such as a bar, stays in its place. So does every panel while the topic "Size and place" is open: at the
  side of the editor nobody would see what a change of its place does. Then the editor makes way, once, and an editor that
  fills the screen gets smaller for as long as that topic is open.
- A panel that is too wide to stand beside an editor of 600 on this screen, such as a large `overview` on a small one, stays in
  its place, and so does the editor. A smaller picture of it would show sizes that are not true.
- The panel cannot be dragged while it stands there. It would be somewhere else afterwards, and nobody would know why.
- "Change its look" switches the skin on when it is off. Nobody can change a look that cannot be seen.
- Which settings a kind of part has, the editor asks the reader itself, so it never offers one that is refused. A test turns
  every one of them in every skin of this folder.
- One pull of a slider is one step back. There are 100 of them, until the editor closes.
- A slider covers what is usual. The text box takes all that the reader accepts, and the slider grows with it.
- **A changed spring is shown**: everything that moves by it hops up 16 pixels and settles. That is never saved.
- While the editor is open, a click beside a panel does not close it. Otherwise it would go with the first click on a
  slider.
- A place that was dragged by hand is forgotten when the place is changed in the editor. Otherwise nothing would be seen.
- "Make a copy" is there because the skins of this folder are under version control. A copy is called `bubble-mine`.
- That copy knows what it was made from: see [following a base](#following-a-base).
- Contents, actions and texts are not in the editor. Those are easier to write than to click together.
- **Contrast is counted while colours change**, as WCAG 2 does at level AA: 4.5 to 1 for text, 3 to 1 for large text, symbols and the
  filled part of a meter. The picker says it about the colour in it, and the topic "Colours" lists the worst of the whole skin. It only
  tells and never refuses a colour. `legible.rs` finds it from the skin alone, so it also knows states that are not on the screen now.
- The skins of this project pass it in their own colours, in the themes that they bring, and in the ten for all skins, and a test keeps it so.
  For that `calendar` and `tasks` let less of the wallpaper through, as much as `weather`. A colour that no theme knows clashes with one
  sooner or later, so the skins use the usual names wherever text is involved, and text on `accent`, `glow` or `call` has the colour `paper`.
- It pairs a text only with a ground that it can really have: a chosen entry has its dark text and its light ground at the same time. What
  is behind a panel is tried in black and in white. Left out are colours that come from a value, text on a picture or on another part of a
  stack, outlines, hints in empty fields, and parts that another state makes less faint, because those count as switched off.
- For this, sliders and fields can also set a value of a list entry (`item.`), which every skin can use.

## Layouts

- A layout is a name for how it all stands: the skins that are on, where they were dragged to, and the theme. `layouts.rs` keeps them in `layouts.toml`, 24 at most.
- What a skin looks like is not in it. That is in the files of the skin, and a second copy would go out of step with them.
- Switching keeps how it was, so one press goes back, also after a restart. Going back can be undone the same way.
- A skin of a layout that is gone or broken is left out, and the page says which one. The rest still comes.
- A skin that is in both layouts is not started again unless it has to move, so its script keeps what it knows.
- The control panel has a page for them, and the menu beside the clock a list, because switching should not need the panel.
- **What a layout also does** (`also/`, after Scenes, 01/01/2027): the sound output with its volume, the brightness of each screen, and programs to open and to close. Nothing of it is on until the person adds it.
  - It is taken over from how things are at that moment. So there is no list of outputs to choose from and no number to type, and nothing can be chosen that does not work here.
  - The volume is set before the output changes, so nothing is too loud for a moment. How it was is read first, and "Go back" has it. The screens answer later, so their part of the way back is added when it comes.
  - Programs have no way back: what a layout closed may have been finished with. They are asked to close as by their own cross, and never ended.
  - A command from outside sets the sound and the brightness of a layout, which any program can do by itself anyway, but opens and closes no programs. See "Commands from outside".
  - A layout with any of this can always be chosen again, because nobody looks all the time whether the sound still is as it says.

## Scrolling and the keyboard

- **Something that scrolls lays out all of it** and shows the part in sight. With a few hundred entries that is quick
  enough. A list of thousands would need to leave out what is far away.
- **The entries of a long list are used again** (01/01/2027). One that is scrolled out of sight becomes the one that comes into sight, with other content. A visual is made of 34 numbers and many formulas,
  and to make those anew for each row was most of the work of a step of the wheel. Movements in such a row end at once, so none goes on in the next one. What an entry says is there together with it
  and no longer fades in. Only what changes its place among the others is taken out of its holder and put back (`draw/pile.rs`).
  Those that left are kept for later steps, at most half as many as can be seen. A step of the wheel is less than a row of files, so one often comes when none goes, and without that the file window gained almost nothing.
- **A file without a picture is no news for a skin** (01/01/2027). Each answer of the helper that makes thumbnails had the whole window worked out again, also when there was no picture, and each time the folder was opened anew
  for every file that still waited. Now only a picture that is there does that, and a folder is looked at once in each round of asking (`paths.rs`).
  Both together, in the file window with 1,000 files and for each step of the wheel: rows never seen before took 14 ms of the main thread and now take 6, rows seen before took 5.5 and now take 4.
- The nearest thing under the mouse that scrolls gets the wheel. A slider inside it does not, or lists with sliders in
  them could not be scrolled without changing something.
- Of several things in a column, those that scroll are measured last, so they leave room for the rest.
- `keys = true` uses the ordinary focus of Windows, which decides whether we may have it. So a panel that a timer opens
  does not take the keyboard away from the program in front.
- What is open from the start does not take the keyboard. Esc leaves it open as well, because nothing would bring it back.
- When a panel with the keyboard closes, a panel of the same skin that had it before gets it back, and else the program that did.

## Windows side

- Two windows for each panel and screen: one shows, one takes the mouse and is cut to the shape of the panel. A panel
  at an edge has a strip that is large enough for all its states. All others have the usable part of the screen.
- **The window that takes the mouse may be a little larger than the panel while the mouse is on it** (01/01/2027, `room.rs`). A dock that swells has another shape after each movement, and to cut the window
  for each of them cost half of all the work. Now it grows in steps of 8 pixels and is cut exactly as soon as the mouse is beside the panel, so a click there still goes to what is below. In a test with the
  `dock` skin it is cut 14 times in 500 movements, and before 500 times. A movement took 0.9 ms and now takes 0.4, and with the dock of Frosted Glass 1.1 ms and now 0.8. It is never more than 64 pixels larger, and the window of an ordinary window is always exact.
- Panels keep to the usable part of the screen, so they never lie over the taskbar. A bar with
  `reserve = true` has room of its own, beside the taskbar as well as in its place, so maximised windows end where it begins
  (Jeremy, 27/12/2026). Before that it had room only while the taskbar was hidden, and lay over maximised windows.
- **A bar that slides away** leaves a strip of 4 pixels in its input window, no wider than the bar. The mouse stays "on the
  bar" from the edge up to it, or it would lose the bar on the way. It also fades, because its window ends at the usable
  area. While Reshell hides the taskbar our cover lies on the last 2 pixels, so the cover passes on that the mouse is there.
  The setting is not called `hide`: a test makes sure that no setting of a skin sounds like hiding the taskbar.
- **The desktop** is shown by Explorer (`IShellDispatch4.ToggleDesktop`), on a thread of its own because Explorer may hang.
- **Panels on the desktop stay in sight with Win+D.** Explorer then lifts its window with the wallpaper above all others. A
  window of ours that is never shown lies right above the wallpaper, and while the wallpaper is above that one, the panels go up as
  well, below everything that is always on top (`desktop.rs`). It is looked at only with news about windows, and only while a panel lies on
  the desktop. Windows refuses a plain "to the top" while another program is in front (tried on build 26300), so the panels are
  put always on top and at once not any more, which leaves them above all others.
- **Panels that another program has hidden come back when the person asks** (Jeremy, 30/12/2026): with the Windows key, if it is Reshell's, or a second start of Reshell
  (`come_back.rs`). Claude's desktop control had hidden the bars while the taskbar was hidden too, so nothing was left to click. Never by itself: the panels would be in the
  way of the program that hid them. An ordinary window that is minimised stays down. If the panel of the Windows key was hidden while it was open, that press leaves it open.
- **The language of the keyboard** belongs to each program. It is looked up twice a second and with each change of window,
  only while a skin shows it. To change it we ask the program in front (`WM_INPUTLANGCHANGEREQUEST`). One that runs as
  administrator does not hear us.
- A click beside an open panel is heard through raw mouse input, only while such a panel is open. It is no hook.
- News about windows comes from the shell message Windows sends to registered windows, and from
  out-of-process window events. Neither is a hook in other programs. Neither sees keys.
- **Windows of other programs are moved with `SetWindowPos`, without waiting for them**, so one that hangs holds nobody up. Windows refuses at
  once when a program runs as administrator. A drag is heard as a window event, and only while it lasts Reshell looks about 60 times a second
  where the mouse is and whether the key is held (`tiling/`). More in [WINDOWS.md](WINDOWS.md#2-tiling).
- There are two real hooks, each only while the person has switched it on: one for the Windows key, see [the recovery page](TASKBAR-RECOVERY.md#the-windows-key),
  and one for Alt+Tab, see [WINDOWS.md](WINDOWS.md#3-alttab). They are apart because the first never holds a key back and the second does.
- Panels hide on a screen whose topmost window fills it. While all are hidden, the clock and load
  readings stop.
- Load is shown in whole per cent. Smaller changes are not painted.
- Processor load is busy time as Windows counts it. Task Manager also weighs clock speed, so its number can
  differ.
- Windows settings for animation effects and transparency are followed.
- Screen readers get the texts, buttons, sliders and fields of each panel, made from the same tree as painting
  and clicking. Sliders and fields can be set from there.
- A text field takes the keyboard after a click on it, or when a panel with `keys` opens, by the ordinary focus of
  Windows.

## Bent glass

`backdrop = "bent"`, since 28/12/2026 (`draw/bent.rs`, `wallpaper.rs`).

- **It bends our own copy of the wallpaper**, not the screen. Microsoft's list of effects for the compositor has none that moves
  pixels, and Windows gives no picture of what is behind a window that we could bend. On the desktop only the wallpaper is behind a
  panel, so a skin may only use it there.
- **13 rings, one on the other**, each with the wallpaper a little less enlarged. Their places are formulas about the panel, so
  they follow it without work of ours. The rings are closer together outside, or lines in the wallpaper look doubled.
- **One copy for each screen, at half its size**, and only while a skin shows bent glass. It is made again when Windows says that settings
  have changed and the wallpaper is another one.
- It does not see moving wallpapers of other programs, or icons and other panels behind it. If Windows cannot tell the wallpaper, or it cannot be
  read, the panel is blurred as usual.
- Measured on the screen: straight lines in the flat part were at the expected pixel, also after another picture had come.
  At rest it used no processor time in 2 seconds.

## Frosted glass

`backdrop = "frost"`, since 30/12/2026 (`frost.rs`, `draw/frost.rs`). Why it looks as it does, and the sources, are in [Frosted glass](FROST.md).

- **In the program, not in a skin.** A skin cannot reach what is behind its panel, and only there can the light be evened. So one word gives
  every skin the same glass.
- **The live picture of what is behind the window**, not our copy of the wallpaper as for bent glass. So moving wallpapers are in it.
- **The numbers are in one place**, and `--render` counts with the same ones as the compositor.
- **Values are cut off at 0 and 1 before the light is evened.** The compositor does not do that from one effect to the next. Without it a strong red was
  brighter than `faint` counts with.
- **No grain** (Jeremy, 30/12/2026): the blur is the frosting. See [why](FROST.md#why-there-is-no-grain).
- The effects are Direct2D's saturation, linear transfer and gamma transfer. The last two are not in `smooth_compose`, and what is in `vendor`
  stays as it came, so `draw/frost.rs` describes them itself.

## Hiding the taskbar

The design and its tests are in `TASKBAR-RECOVERY.md`. The choices behind it:

- **Windows' own automatic hiding, not hiding the window.** It is the only way in which the taskbar stays within
  reach when nothing of ours is left. It uses one documented call, which may also look less suspicious to
  Defender.
- **The guard waits on a pipe**, not on a process number. Windows closes the pipe however Reshell ends.
- **The guard has no parent.** A process in between starts it and ends. Naming another program such as Explorer as its parent would
  do the same, but harmful programs do that to hide, so Defender might object.
- **One thread asks Explorer**, and nobody waits for it without an end. See
  [the recovery page](TASKBAR-RECOVERY.md#when-explorer-hangs).
- **The icons on the desktop go by a flag of Explorer's own view**, not by hiding its list. It is documented, and it is what "Show desktop icons" in Explorer's menu
  does, so the person has a way back without us. It needs no question first, because of that and because no file is harder to reach: the folder is still there.
  The view does not tell its window to a thread like ours (`RPC_E_CANTCALLOUT_ININPUTSYNCCALL`), so the one from `FindWindowSW` tells a new Explorer.
- **Room comes from Windows' application bars.** Measured: Windows gives the room back as soon as the process
  that holds it is ended by force.
  A room taken next to another bar does not follow when that one leaves, and the taskbars of side screens leave up to a second
  after the main one. So Reshell asks for the place again with every news from Windows, and once more 2 s after making rooms.
  It takes only a place that differs from the last, or two copies would answer each other for ever.
- **Reserved room** is the bar with its margin on both sides, and never more than a quarter of the screen.
- **Starting with Windows is one line in the person's own startup list** (`Run`), not a task or a service. It needs no administrator, Windows shows it and has a
  switch for it, and that switch wins. The line itself is the setting, so nothing of ours can say something else. See [the recovery page](TASKBAR-RECOVERY.md#starting-with-windows).
- **After signing in, nothing that is not there yet is a mistake.** Reshell can be faster than Explorer. So the settings from before wait for the taskbar and for the desktop
  without a message, both to hide them and to give back what a power cut has left. Only a click is answered at once.
- **The switch is in the program**, in its menu, its control panel and its own `settings.toml`. Switching it on asks first.

## Script language: Luau

Chosen on 26/12/2026 for step 3, from the current documentation of Rhai 1.27, Lua 5.4 and Luau (through `mlua` 0.12),
and a trial of Rhai and Luau. In the trial both ran the script of one panel, a list of 20 open windows, without a
window on screen. Then each got scripts made to do harm, with 50 ms and, for Luau, 8 MB.

| | Rhai | Lua 5.4 | Luau |
|---|---|---|---|
| Licence | MIT or Apache | MIT | MIT |
| Sandbox | Yes | To be built by hand | Built in: no files, programs or bytecode, libraries locked |
| Limit on memory | Only for each value, not in total | In total | In total |
| Limit on time | Checked at each operation | Not inside library functions | Also inside the slow library functions tried |
| Added to the program | 3.5 MB | not tried | 1.6 MB |
| First build | 26 s with download | not tried | 58 s with download, needs the C++ compiler we have |
| The panel's script | 107 µs | not tried | 8 µs |

- Luau stopped all 18 harmful or faulty scripts: endless loops, also inside `pcall`, endless recursion, memory
  eaten in five ways, and slow searching, replacing and sorting. The latest stop came after 53.6 ms.
- Files, programs and loading code were out of reach, and the libraries could not be changed.
- Syntax and running errors name file and line. A script stopped for time or memory gives no line by itself.
- Rhai stopped its endless scripts too, but has no limit on total memory.
- The Luau page warns that a slow function of ours cannot be interrupted, so what we hand to scripts must be quick.

As built: 50 ms for each call and 16 MB for each panel. The harmful scripts of the trial are tests in
`crates/script/tests/harm.rs`.

- Luau does not look at the clock inside most of its library functions, and a few could be made to run for minutes. So
  `crates/script/src/guard.rs` stands in front of `string`, `table` and `utf8`. The trial had missed this.
- Data goes in as a copy and a list of orders comes out. A script never holds anything of the program.
- A script that breaks a limit or makes a mistake is stopped until the next save, and nothing of that call counts.

## Quick settings

- **Volume, brightness, network, Wi-Fi and Bluetooth are ordinary values**, such as `{volume}`. Sliders can set the
  first two, and `set`, `clear` and `flip` work on the switches as they do on states.
- **Changing them needs permission, showing them does not.** The person is asked once, together with the
  programs. A script cannot change them at all.
- Windows Settings opens on pages from a fixed list only, so a skin cannot hand Windows an address of its own.
- **A connection counts only with the internet behind it**, except Wi-Fi and mobile. Without any, Windows names one that reaches only this computer, such as
  Tailscale or the switch of Hyper-V. A cable to a router without internet says "none" as well.
- They are read only while an open panel shows them. Sound, network and radios tell us when they change. Screens do
  not, so they are asked each time such a panel opens.
- Sound, screens and radios each have a thread, because a screen took 0.1 seconds to answer here. Of the many places
  of a slider only the last one is sent.
- One brightness for all screens, until the person picks one in a list of the screens (29/12/2026). A panel on one screen
  that dims only that one without a word would surprise people more, so what was picked counts in all skins and has a name to show.
- News about our own changes to the volume is left out. It would come late and pull the slider back.

## Values of the computer

- **The address is read from Windows and nobody outside is asked**, so it is the one in the home network. What the internet sees would need a server, and a skin can ask one with a web source and a yes. Of the
  newer kind the one that others can use is shown, then the one of the home network. One that only counts on one cable is as good as none.
- `uptime` and `battery.left` go on with the clock, once a minute, and only while they are shown.
- **A new value cannot take the word of an old skin.** `uptime` alone in a condition was a state until now and still is, and `battery.left` could be a part `left` of a panel `battery`. So a name with a dot is only a
  value when the skin has nothing of that name, and the plain ones need a comparison. A source called `[data.user]` stays the source.
- **The names of days and months are those of the "Regional format"**, not of the display language, because the clock of Windows takes them from there. `crates/skin` has no Windows code: the names are handed in,
  and without that they are English. Languages with another form beside a number get it: "1 stycznia", and "styczeń" alone.
- Every kind of English gives our own names. Windows writes "Sept" for the United Kingdom, and skins were made with "Sep".
- A tag of a language that Windows does not know is no mistake, because the next Windows may know it. One that cannot be a tag is.
- The names of the computer and of the person and the addresses are named in the question of a skin that goes online, as the titles of windows are. No web address can hold them.
- **The skins in `packs` do not use any of this yet.** They are given to people with older versions of Reshell, which would refuse them.

## Launcher

- **The installed programs are a list like any other**: `of = "programs"`. The search is a setting of every list,
  `find`, so a skin can search its own lists in the same way.
- They come from the same list as "All apps" in the Start menu (`shell:AppsFolder`), so Store apps are there too.
  That list is read again on a thread of its own each time a panel shows it. Nothing watches it in between.
- **A skin sees names, never paths.** `start item` starts the entry that was clicked and works only in `on.click`,
  so a skin cannot start one by a timer. It needs `launch = true` and the person's answer.
- What fits best: the name begins like this, then a word in it does, then the first letters of its words, then
  letters anywhere. Within the same kind the order stays, which is last used first.
- The last 30 programs started here are kept in `recent.txt` beside the settings. No skin or script can read it.
- An icon is read when its entry is shown for the first time.
- **Icons are asked for with 48 pixels.** Windows (`IShellItemImageFactory`) keeps every icon it has read, and from 49 pixels
  on it keeps a picture with 256. Reading them from the files of the programs instead was tried as well. Measured on
  26/12/2026 in a small program of its own, as memory that is not shared, list of programs included:

  | | 40 icons | All 274 |
  |---|---|---|
  | From Windows with 64 pixels, as before | 16.6 MB | 65 MB |
  | **From Windows with 48 pixels** | 7.2 MB | 11 MB |
  | From the files where there is one, 204 of 274, the rest from Windows with 48 | 6.7 MB | 9 MB |

  The files save little on top. They need a guess for many programs, and a wrong guess is a wrong icon.
- **The keyboard goes to the program that was started.** When the panel closes, the keyboard first goes back to the program
  from before, or it would be nowhere if nothing starts. The first new window within 15 seconds then comes to the front. That
  ends as soon as the person uses another window, and Windows refuses it as well after a click or a key elsewhere. This holds for
  all that a skin starts, also `start notepad` and the pages of Windows Settings.
- **After a question of Reshell the keyboard goes back.** Windows gives it to the window that the box belongs to, and nobody can
  see that one: after a No, what was typed next went nowhere (seen on 27/12/2026). All boxes go through `question.rs`, which gives it
  back to the window from before, unless the person has gone to another one.
- **The shortcut belongs to the person, not to the skin.** It is off at first. In the settings of the control panel four are
  ready to click, and "Your own..." takes the keys that are pressed next. A skin only says which panel it opens. It is
  registered with Windows (`RegisterHotKey`), so no hook, and only while a skin that is on has such a panel. A taken shortcut
  is reported and the one before stays.
- **A skin can also have keys of its own**, since 28/12/2026, because `launcher` and `overview` wanted the same shortcut. The person sets them on the page of
  the skin, off at first. They are kept in Reshell's settings under the path of the skin's file, so a skin cannot bring any, and a copy or a moved folder has none.
  They are registered only while that skin is on. A skin with keys of its own no longer answers to the shortcut in the settings, so the next skin gets that
  one. The same keys cannot open two skins: the page says who has them. Tried on the same day with real keys from a script, also after an end by force.
- **Your own shortcut can be nearly any key** with Ctrl, Alt or the Windows key. Refused are Escape and Tab (Ctrl and Esc brings the
  taskbar back), Ctrl with A, C, V, X or Z, and Alt+F4, because taking them would break every other program. While the control panel
  waits, its window keeps all keys to itself, still without a hook. So keys that another program has never get there, and nothing
  happens. The page says so. Signs such as `;` are written by their number (`ctrl+key186`), because they differ between keyboards.

- **What was copied stands behind a `;`**, since 28/12/2026. The script tells the two apart, and the list is an ordinary one with `find`. Without the sign, a search for a
  program would show copied texts to everybody who looks at the screen. Enter puts one on the clipboard and closes the panel, and the person pastes it. Reshell presses no Ctrl+V
  for them, because it cannot know where that would land.
- **Files stand behind a `/`**, since 28/12/2026, for the same reason and one more: without a sign every search for a program would read through the folders of the person.

## Start panel

- **It is a skin like any other**, made of the same programs in four lists. So a person can take it apart, and the launcher stays
  as small as it is.
- **Pins belong to the person**, as the last programs do. They are in `pinned.txt` beside the settings, and every skin that shows
  them shows the same. A skin can only pin what the person clicks, so none can put its own programs there.
- **Leaving the computer always asks**, each time and in Reshell's own window, also after the permission was given. A skin
  could call its button anything. Windows' own way of asking programs to close is kept, so unsaved work can stop it.
- With `RESHELL_HOME` set, nothing is really locked, put to sleep or shut down. The question says so. This is for trying things out.

## Buttons of windows on a bar

- **Pinned to the bar is not pinned to Start.** Windows keeps the two apart as well. The bar has `pinned-bar.txt` (`bar_pins.rs`), with
  what Windows calls each program, or its file when it is not in the Start menu. One that is gone stays in the file and is not shown.
- **Which program a window belongs to** is worked out from hints (`owners.rs`): the name that the window gives, else that of its process,
  else the file that runs. The file is compared with what the entries of the Start menu start. When several start the same file, the
  one with the shortest name counts. The hints are read together with the icon, on that thread, and again while the icon settles.
- **The button of a pinned program is that of its first window**, so it stays where it is when the program starts or ends.
- **A number counts the new notifications of a program** (`unread.rs`), as chat programs do: those that came since it was last in front.
  Windows keeps old ones until somebody dismisses them, so counting all gave numbers that never went away. Those from before Reshell
  started count as old, and nothing about it is written down. Nothing is dismissed either: `notices` still lists all of them.
- **Each counts once**, at the first window of the program. Windows does not tell other programs
  what a program paints on its own taskbar button. The numbers go only to a skin that may see notifications.
- **A look at a window** (`peek`, `peek.rs`) opens after 400 ms and closes 250 ms after the mouse has left, which is enough for the way
  from the button to the panel. A press, or another panel at the same bar, keeps it shut until the mouse has left the button.
- `dock` and `starter` have the look only, because it needs no permission. `stack` has all of it, so it asks once more.

## Another order by hand

- `drag = true` in a list of `tray`, `apps.pinned` or `programs.pinned` lets a person pull an entry to another place (`order.rs` in both
  crates). The same word as for files, because it is the same thing to a hand. Lists of other things have no order to keep.
- **One order for all skins and screens.** All panels follow while the hand moves. It is written down when the hand lets go, in
  `tray-order.txt`, `pinned-bar.txt` or `pinned.txt`. When Windows takes the mouse away, all goes back.
- **An icon beside the clock is known by the name of its program file and its number**, not by its window or folder. Those are new with each
  start or each version. If the number is new as well, the place of the program counts. What has no place yet comes last.
- **An entry gives way when the hand has passed its middle.** Else a small one and a wide one would change places again and again.
- The windows of a pinned program move together. A window that is not pinned has no place that could be kept, so pulling it moves the bar.
- Alt, Shift and an arrow do the same from the keyboard, as in the Start menu of Windows.

## Icons beside the clock

Decided on 26/12/2026. Windows has no official way to use the tray icons of other programs. Three ways were tried on this
PC, with Windows build 26300:

| Way | Gives | Price |
|---|---|---|
| Read what Windows writes down (`Control Panel\NotifyIconSettings` in the registry), and ask `Shell_NotifyIconGetRect` which icons are there now | Which icons there are, their order, a picture, sometimes a text. Changes nothing | No clicks. Picture and text can be old. The registry part is not documented |
| Read the arrow's window with UI Automation | Names, and a press | Empty while that window is closed, so it has to flash open. No pictures, and a double click is doubtful |
| Stand in for the taskbar: a window of the same class, to which programs announce their icons | Everything: live picture and text, and how the program wants its clicks | For that time, messages of all programs to the taskbar come to us. We have to pass them on |

**Chosen: the first for looking, and the third for about one second to learn the clicks.** Jeremy agreed to the short
stand-in on 26/12/2026. One that stays longer was not agreed. Reading or changing Explorer from inside was never an
option, as that needs code in another program.

- **Looking** happens once a second, and only while an open panel shows the icons. One look takes 6 to 25 ms, so it costs
  about 1% of one processor core for as long as the popup is open, and nothing afterwards.
- **Asking** needs the permission `tray` of the skin. Only programs that have an icon are asked, with the message
  `TaskbarCreated` that Windows sends after a restart of Explorer, and each only once. One that
  did not answer is asked again by a click on its icon. The stand-in is there for 1 second
  at most and ends sooner when all have answered. Everything it gets goes on to the real taskbar, and the answer goes back.
- **Clicks** are the messages that the documentation of `Shell_NotifyIcon` describes, sent straight to the program. Two
  quick left clicks are a double click. The program may come to the front, so that its menu works.
- **It is never in the way of the taskbar.** Without a real taskbar no stand-in is made, and it ends at once when the
  real one goes, as Explorer makes no taskbar while it sees another. The code that hides the taskbar and gives it back
  skips the stand-in by its title.
- **What is left as a risk:** if all of Reshell froze in exactly that second, programs that tell the taskbar something
  would wait for it. When Reshell ends in any way, Windows removes the stand-in with it.

Measured with real icons: 17 programs. 16 of them answer, nearly all within 1 second. EarTrumpet does not: its icon is
shown, and clicks on it do nothing. Menus opened 0.05 to 0.15 s after the click. An icon came and went in the popup within
about 1 second.

## Data sources

The design is in `SOURCES.md`. Steps 1 to 3 are built: counters, what is playing, the names in a folder, and the web. Notifications came in between.

- Each kind has a thread of its own, which starts with the first source and sleeps while nobody shows one. Skins with the same counter and the
  same `join` share one reading, as often as the one that wants it most often.
- **Showing a song costs nothing between two songs**, because Windows says when something changes. Only `position` needs news every second. A
  skin that does not show it is not painted for it, also when another skin does.
- Players say how far they are only now and then, so Reshell counts on from the last time they did.
- **What goes out does not hang on what a skin sees.** Addresses are fixed, but a script opens and closes panels, and only what an open panel shows is read. So by its choice of panels a skin could have
  told a server a few letters a minute. A skin that goes online and sees something of the person's own therefore asks all its addresses for as long as any of it can be seen, open panels or not
  (`shown_sources`). What is left is when the whole skin is on the screen, and that the person allowed it.
- **A button goes to the player that is shown**, also when another one began a moment ago. If nobody shows one, it goes to the one that Windows has in use.
- Two windows of one player have the same name for Windows, and it hands out a new object for them each time. So Reshell tells them apart by whether they play, and
  then by title, artist and album. If all of that is the same, the first one is shown, and the buttons are for that one.
- A player that does not answer within two seconds is left alone until it has news. A counter that failed is tried again after a minute.
- A processor core that only rested has a load of 0. Windows counts rest in steps of 15.6 ms, so within 0.4 seconds it can find more rest than
  time, and it calls the load invalid then. Leaving such a core out made lists shorter and averages too high.
- A cover is made smaller than 512 pixels when it arrives, and forgotten with its song. A cover over 8 MB is left out.
- A name in `data` that a script already has, such as `cpu`, cannot be a source.
- No title gets into a message, `crash.txt` or a picture of a skin.

Measured on 27/12/2026 on Jeremy's PC in use, for 20 seconds each, with the processor's own counter. In thousandths of a second for each second:

| Shown | Cost |
|---|---|
| The load of the graphics card every 2 seconds, in a text or a ring | 1.4 |
| The same, read and not shown | 1.3 |
| The ring with `cpu`, which was there before, to compare | 0.7 |
| The title of a song that plays | 0.05 |
| The seconds of a song that plays | 1.2 |
| The whole `player` skin, nothing playing | 1.5 |
| The whole `player` skin, with a song | 3.6 |

- So the graphics card needs no longer minimum than one second. It had 508 entries, and one reading took 1.7 ms, 6 at the worst.
- `\Process(*)\...` took 20 ms with 937 entries. The guide says to give it 5 seconds or more.
- The first counter costs 0.5 to 1 second of processor time once, because Windows reads the names of all counters. It happens on the thread of
  the counters, so nothing waits for it. The question stays open after that.
- Memory of its own: 14 MB with the `player` skin, 23 MB with a song and its cover, 7 MB for a skin without a source.

### Graphs

- **What went on while nobody looked is a hole.** A graph samples only while its panel can be seen, so it wakes nothing in the background. A line across the hole would show something that nobody measured.
- **The samples belong to the skin, not to a part** (`crates/skin/src/trail.rs`). So two graphs of one value, or one graph on two screens, share them. In a list they are kept by the `id` of the entry, so
  they stay with it when the order changes. All samples are taken in steps from one start, so graphs that are due together share one update.
- **It does not slide between two samples.** That would make the graphics card compose the desktop all the time, for a movement that says nothing.
- **A curve never goes higher or lower than its samples.** The usual smooth ones do, and show a load of 104 per cent.
- **A sample changes the path of a shape, and paints nothing.** The compositor draws the line, as it does with a ring. Measured on 31/12/2026 on Jeremy's PC for one new sample:
  0.01 ms for the path of a smooth line with 60 samples, 0.08 ms with 600, and 0.06 ms to lay out the whole `system` skin once. It has a sample every 2 seconds. What the compositor needs for that one frame is not measured.
- **Pictures of it are made up from the name of the value**, so they are the same each time and the graphs in one picture differ.

### Folders

- **The question comes as soon as the panel is there**, not at a click as for everything else, because the panel would be empty without an answer. Until then
  nothing is read. A listing that was read for one skin never reaches another without leave of its own.
- **A skin gets a name and a number for each file.** The path stays in Reshell, and the numbers are others after each start.
- The way into a folder is checked each time by where Windows says that it really ends, so `..`, a link and a folder that turns into a link lead nowhere.
- Windows says when a folder changes. It is read again 0.15 seconds later, once a second at most, and a slow one never for more than a twentieth of the time.
- Names, sizes and dates come from the listing alone, so files that are only online are not fetched. Icons come from the kind. Only programs, shortcuts,
  icon files and folders with an icon of their own are looked at, and never for an icon on another computer.
- A click opens a file by the file itself and not by its name, or Windows would also look in other places. Two quick clicks open it once.
- A folder that goes away leaves the last names, as every source does. The two skins make them pale and say so.
- Each panel has its own place in a folder. Copies of a panel on several screens share theirs.

Measured on 27/12/2026 with made-up files, for 20 seconds with a still mouse, in thousandths of a second for each second:

| Shown | Cost | Memory of its own |
|---|---|---|
| `files` with 10 files | 0.002 | 27 MB |
| `stack`, closed | 0.002 | 20 MB |
| `stack`, open with 10 files | 0.002 | 26 MB |
| `notes`, without a source, to compare | 0.001 | 10 MB |
| `files` with 10 files, one of them written ten times a second | 1.2 | 28 MB |
| `files` with 2,000 files, one of them written ten times a second | 17 | 99 MB |

- So nothing is left running, open or closed. Only a large folder that changes all the time costs something, and for as long as it does.
- The memory of a large folder is that of the 300 files that the skin shows at most. A smaller `most` needs less.
- One reading of 100,000 entries took 0.06 seconds.

### Looking for files

Built on 28/12/2026, after an idea of Jeremy's inspiration, lickintosh (ideas only, none of its code).

- **A source of its own, `from = "search"`, and not a setting of `folder`.** A folder source shows one folder and follows its changes. A search goes through all folders below, and only
  while there is something to look for. Any skin can use it. The launcher has no special right.
- **Windows' own index is not used.** It covers only what the person has chosen in Windows Settings, it can be off or behind, and it would also answer with what is in the files.
  Reading the names from the disk is quick enough: 20,000 files in 400 folders took 0.07 seconds in a test, right after they were made, so with the disk's own memory warm.
- **A walk begins with the second letter.** One letter fits nearly everything. The names stay in memory while somebody searches, so more letters only pick among them. After 60 seconds a
  new word reads them again, and when nobody searches they are forgotten. Nothing is written to the disk.
- **Folders near the top come first**, all of one depth before the next. So when an end is reached, what is missing lies deep. The ends: 200 hits, 200,000 names, 10 seconds and 40 folders
  deep. The source says so with `whole`, because a list that is silently short would look like "there is no such file".
- What was found is shown after 150 milliseconds and then every 400, so a large folder does not look like a stuck one.
- **It leaves out what belongs to programs**: hidden files, folders that begin with a dot, and `node_modules`. Links to folders are not followed, so it never leaves the allowed
  folders and never goes round in a circle.
- **Files that are only online are found by the name that Windows keeps here**, and not opened. A folder whose names are only online is found but not gone into, because Windows would ask
  the service for them. A test makes both, with nobody there to deliver them.
- The order is the one of the programs in the launcher, from the same code: a name that begins with the letters is before one that has them in the middle.
- **A skin gets the name and the name of the folder around it.** Two files can have one name, so without the folder nobody could choose. The way to it stays in Reshell, and a click
  names the file by a number.
- **It is only for finding**: open, show in Explorer, copy. Renaming and deleting belong to a folder that the person sees, not to a list that changes with each letter.

### The web

- **WinHTTP, one request at a time and no session kept.** Cookies, redirects and signing in are switched off in it, and there is no client certificate. Reshell follows
  a redirect itself, five at most, so it can look at each host. Headers go to the host that they were written for and to no other, also when the way leads back.
- **Where a name leads is looked at twice**: before anything connects, and again when Windows does, because the answer of a name server can change in between.
  In that second case the other side may notice that somebody knocked. It gets no request.
- **Servers are offered `gzip` and never `deflate`.** Found out live on 28/12/2026: when both are offered, Open-Meteo picks `deflate` in the zlib form that the standard
  names, and WinHTTP ends the request with E_ABORT (0x80004004) when it unpacks that. So no answer came at all. A server that sends `deflate` without being asked still fails.
- A picture that has come is remembered until nobody wants it any more. An order that already waits in the line can still name it, and would ask for it a second time.
- WinHTTP runs with callbacks, because only then can a request be ended at any moment. So 10 seconds are 10 seconds, also with a server that sends one letter now and then.
- The answer is measured before it is read: 1 MB, 64 things inside each other, 200,000 values. `Windows.Data.Json` reads it, and only what `pick` and `row` name is kept.
- **The time of the last question outlives the panel.** Opening and closing a panel ten times is one question for each `every`.
- After a failure: one minute, then twice as long up to an hour, or as long as the server says, a day at most.
- A page is known by everything that is asked: address, headers and paths. So two skins with the same source share one, and a new answer of the person is another page
  whose old values are forgotten at once.
- **A secret is encrypted by Windows for the account** (DPAPI), together with the skin file, the question and the host. If the skin names another host in `to`, or somebody moves the
  line in `answers.toml`, it does not open. It is pasted in the control panel, never typed where a field would show it.
- A copy of a skin gets the answers but not the secrets.
- A page and what is asked have no way of being printed that shows more than the host. Messages about them name the host only.
- Pictures are only read when they begin like a PNG, JPEG, GIF, BMP or WebP. Windows can have readers for other kinds from anybody. More than 64 million pixels are refused.
- **News has names of its own** (30/12/2026). `read = "feed"` takes RSS, Atom and RDF, and a skin gets title, text, when, link and picture from all of them. Paths as for JSON would need
  a second language for XML, and each skin would have to know how each site writes.
- **The reader for XML is our own**, about 200 lines in `feed/xml.rs`. A feed needs elements, values and text. What makes XML dangerous are entities and descriptions that lie elsewhere, and
  ours has neither: a file with rules of its own is refused, and a description that is only named is never loaded. It has bounds for elements (100,000), depth (64) and what an element
  says about itself, on top of the 1 MB.
- A feed says itself how it is written. What it says beside that in the header of the answer is not looked at, because it is wrong more often than the file. One that claims UTF-8 and is not
  is read as windows-1252, as old programs write.
- `when` is changed to the clock of this computer in one form, so a skin can show it like any other time.
- **A proxy is a choice of the person, off at first** (30/12/2026). Reshell looks at the number behind each name before and while it connects, so no name on the internet leads into the home network. A proxy looks
  for the name itself, and that protection is gone. So the person switches it on, in the settings of Reshell and for everything that goes online, and the sentence there says what is given up. Until then
  a source that meets a proxy has `failed` with the name of the setting.
- With it on, Windows says which way to take: it looks for a script in the network, then takes the script it was given, then the fixed one with its list of exceptions, as other programs do. WinHTTP runs the script, in a process of Windows. When a script
  that is set cannot be read, nothing goes out: going past a proxy that somebody wants is worse than no news. That Windows looks for one is on in nearly every Windows, so finding none counts as none, for ten minutes.
- What is left of the protection: a name that leads home as far as this computer knows is refused, after 2 seconds at most, and devices at home are always asked straight. Hosts of a home network cannot be written as names anyway.
- **A proxy never gets a name and a password.** Signing in is switched off in WinHTTP, and for the script as well, so a proxy that asks for the Windows account gets no answer to that and the source says why. A test has one that offers Negotiate, NTLM and Basic.
- **The person may fill in a whole address, and only a whole one** (30/12/2026). Before, a host always had to stand in the skin. A skin for news is no use without this. It works as folders do:
  `web = ["{ask.feed}"]` becomes the real host before anybody is asked, so the question names it, and another host is another question. It needs a kind of its own, `address`, because then no
  skin can ask for "your town" and use the answer as a host. No such answer can stand in a header, in a part of an address or in one with another host, and a secret cannot go to a host that is filled in.
  A name that leads into the home network is still refused, and a device at home is named in the question with its port.
- `ask.` works in text and conditions. Scripts do not see it: the skin can show an answer, and no script has needed one yet.

### Pings

- **Leave to ping is a thing of its own**: `"ping 192.168.1.1"` in `web`. Asking whether a computer is there is much less than getting something from it, and the question to the person says which one it is.
- The number that a name leads to is looked at, and the ping goes to that very number, so nothing can change in between. The rules for home and internet are those of web addresses, in the same crate.
- **A ping that fails clears the time.** Other sources keep their last answer. Here "12 ms" beside a router that is off would be wrong.
- Each ping waits on a small thread of its own, 8 at once and 2 seconds at most. Windows can call us instead, but only with an event or a thread that waits as well.
- The time of the last ping outlives the panel, as with web sources.

### How loud it is

Built on 31/12/2026, with a Fourier transform of our own of 40 lines, tested with known tones.

- **No question to the person.** A skin gets a few numbers in hundredths, and what a skin sees stays on the computer (see [data sources](#data-sources)). What is playing needs no question either, and says more. Its page in the control panel
  says it, and so does the question of a skin that goes online.
- **The sound is let go after two seconds of silence.** Windows counts everybody who holds the output, also a listener, and does not go to sleep. After that Windows calls us when a program begins to play. Some
  programs hold the output for hours and play nothing. Then the meter of Windows is looked at three times a second, which holds nothing.
- **Only the newest reading waits for the painter.** 30 a second could pile up on a slow computer.
- Bars rise at once and fall slowly, in the thread that listens, so a skin needs no script for it. A reading in hundredths that is the same as the last is not told.
- Only meters and shapes change with it, and those glide on the graphics card without being painted again.
- **What comes back from Windows can be much quieter than what is played.** Here it was 13.5 dB less at full volume (tried with a tone on 31/12/2026). Why is not known: an effect of the output is a guess. So the loudest of the last second
  is compared with the meter of Windows, which is before that, and the difference is made up.
- High tones get 3 dB more for each octave. Music has about so much less of them, and without it the right half of the bars hardly moves.

### Notifications

Found out on 27/12/2026 with small programs of our own on Windows 11, build 26300:

- **A program without package and signature can read them** with `UserNotificationListener`, and Windows asks nothing. Microsoft's pages ask for a
  capability in a package and say nothing about other programs. So it works and is not promised: a later Windows may end it.
  Then the source has `failed`, and the rest of Reshell goes on.
- **It is not told when one comes.** `NotificationChanged` fails with 0x80070490 without a package. The folder and the registry key of the notifications gave
  no sign within 4 seconds either. So Reshell looks every 3 seconds, only while a panel shows them.
- **Most looks do not ask Windows** (01/01/2027). Windows writes each notification into its own store, `wpndatabase.db` and the `-wal` file beside it, and the time of those files says that something is new. Only an
  open file tells the right time. The folder has the old one, which is why it gave no sign before. Of 22 changes to the list that were watched on one morning, all had changed the time within half a second.
  Nobody promises that, so Windows is asked every 30 seconds in any case, and every 3 seconds as before when there is no such file.
  A dock with a counter of notifications, at rest for 45 seconds, took 10.5 ms of processor in each second and now takes 0.9.
- It can dismiss any of them. They were gone within 0.05 seconds.
- **Reshell never asks Windows for access**, because that could show a question or change a setting. It only looks whether there is access.
- When a program has no entry in the Start menu, Windows does not say who sent the notification. It is listed without name and icon.
- They are private, so nothing is read before the yes. What they say is only in memory, and dropped when nobody shows it.
- The question has two lines, one for seeing and one for dismissing. A skin that does not dismiss has only the first.
- **A click goes to the window that is there** (30/12/2026). Before, it started the program again, and a browser answered with one more window. Now its last used window comes to the front, and then the program is
  told of the click through the object that it has named to Windows, as with [a button](#questions). So a program with several windows can choose the right one. Where a program has named no such object,
  it is only the window.
- **Old ones go by themselves when the person wants that** (02/01/2027). It is a setting of Reshell and not of a skin: it takes notifications out of Windows, and the numbers on a dock, the island and the
  bell have to agree. It is off at first, because nothing brings them back. While a skin shows them, one goes within 3 seconds after its time, as its age is known without asking Windows. While nobody does,
  Reshell looks once a minute, and only at when each one came.
- "Dismiss all" is made of the ones that the panel was told of. Windows' own order to clear all would also take one that nobody has seen yet.

Measured on that day with the `notices` skin and its panel closed, 19 notifications, 20 seconds each, from the cycles of the processor. In thousandths of a second for each second:

| | Reshell | Service of Windows | Together |
|---|---|---|---|
| Not allowed, so nothing is read | 0.2 | 0.0 | 0.2 |
| A look every 2 seconds | 12.4 and 13.8 | 8.1 and 8.6 | 21 |
| A look every 3 seconds | 6.8 and 8.5 | 5.6 and 6.2 | 14 |

- One look costs about 40 of these, because Windows hands over all of them with all they say each time. This is the most expensive source, so it is 3 seconds and not 2.
- The usual times of a process count in steps of 15.6 thousandths. That was too coarse here and made 2 and 3 seconds look the same.

### Questions

Decided and found out on 29/12/2026, on Windows 11, build 26300. How to use it: [answer programs](ASK.md).

- **One list for two kinds.** Notifications with buttons and programs that ask directly come as the same source, so a skin needs to know nothing about either. No program is named in Reshell itself. What
  belongs to Claude Code is a script in `tools/claude-code`.
- **Windows tells nobody which buttons a notification has.** They are in its own store, a file of SQLite, which can be read and is not documented. When something in it does not fit, the notification has no buttons.
- **A press reaches the program through the object that it has named to Windows** (`ToastActivatorCLSID`), as in Windows itself. Without such an object there is no button. Proved with notifications of our own.
- **A program asks through `reshell --ask`** and not through a pipe of its own, so any language can do it and the pipe can change. Both ends check that the other belongs to the same person.
- The question ends with whoever asks: `--ask` ends with the program that has started it. So nothing old stays when a hook runs out of time.
- **Too long is refused and not cut.** A cut command looks harmless. The hook for Claude says how long it is and leaves out "Allow".
- **The hook reads what Claude writes down** to see that a question was answered there, because its pages do not say whether a waiting hook is told. That form is not promised.
- **The buttons at the end of a turn are no request for permission** (30/12/2026). The desktop app draws them from its own tool `wrap_up`, so they never came to the island. The hook now also takes `PostToolUse` of that
  tool. It runs beside Claude with `asyncRewake`, and its exit code 2 wakes Claude with the answer. Tried with the real Claude Code 2.1.341 in a terminal, a tool of the same name and a stand-in for Reshell: the answer came
  12 seconds after the turn began to wait, and Claude went on with it. Not tried: the desktop app itself, and whether its own box goes away after a press in Reshell.
- `most_height` came with this: a request of 60 lines made the island as high as the screen.
- **A question that waits is only a number on the island** (30/12/2026). Before, it rested there as one line until it was answered, and that line came before everything else. So a screenshot, whose
  notification has buttons, hid every notification after it: Snipping Tool stood there and not the new one. Now a question shows its buttons for 15 seconds, then a number stands beside the time, and the
  mouse brings it back. A newer notification ends the 15 seconds of an older one, but not those of a program that asks.
- **A notification with buttons waits for one minute** (31/12/2026). Windows keeps them for three days, and one counted as waiting until its program came to the front, which Snipping Tool never does. So the
  number stayed for hours, and the mouse on the island brought back a screenshot of 14 minutes ago. The log of Windows and the time of Jeremy's picture show it. The minute counts from when it came, so
  nothing old comes up after the screen was locked either. A look every 3 seconds ends it, also under the mouse. Programs that ask through `reshell --ask` still wait until they have an answer.
- When a question is answered, an older notification no longer takes the rest of its 15 seconds.
- One that was dismissed and stayed came back as new when it was the newest. Now the time of the newest that was ever there is kept.
- The list of programs is read as soon as a skin shows questions. Before, the icon was missing when no other skin had a list of programs.

Tried by a script on 29/12/2026, with made-up questions in a separate copy: one, three on top of each other, spread by the mouse, back to one line, choices one after the other, 30 lines that scroll, a press that
comes too early, put away, the asker ended, the hook ended, and no skin that may show it. The hook also has tests with a stand-in: `python tools/claude-code/test_permission.py`.

### Commands from other programs

`reshell --do` and `reshell --list`, for scripts, macro keys and assistants. How to use them is in [COMMANDS.md](COMMANDS.md).

- **They take the way that a package takes** (`passed_on.rs`): a `WM_COPYDATA` to the hidden window. So there is no server, no port and nothing that waits.
- **Any program of the person can send one**, so a command can do only what is harmless when a stranger sends it: open and close panels, skins, a layout, a theme. It gives no
  permission, answers no question, starts no program, presses no button, calls no function of a script and reads nothing. A new command has to keep to that.
- **A panel that reaches outside as it opens, or by itself after that, stays closed** (`opens_quietly` in `reshell-skin`), also by way of other panels. Else a command could start the program that the person has allowed for a click.
  The script of a panel may run as it opens. It can do nothing outside of its skin.
  A helper is the exception: one that the person has allowed runs while a panel shows it, whoever opened that. Else no command could open a panel with temperatures.
- **Who sends it.** Windows keeps programs with fewer rights and other desktops away from our window, and we never open that filter. The window that the answer goes to has to belong to the same person with the same rights.
  Windows does not say who sent a message, so a program of another person on the same desktop could name a window that is not its own. It would get no answer, and could do no more than the list above.
- **Bounds**: 200 letters, ten at once and five a second after that. The answer is brought by a thread of its own, so nobody can hold up the main loop by not taking it.
- **Names are looked up among what is there** and are never a path. When one can mean several, nothing happens. Mistakes come back as text and an exit code, never as a dialog on the screen.

### Clipboard history

Found out on 28/12/2026 with small programs of our own and with tests on Windows 11, build 26300:

- **Windows' own history is enough, so Reshell keeps nothing but what is pinned** (see below). A program without a package can read it with `Clipboard.GetHistoryItemsAsync`, put an entry back, take one out and
  clear it. No file, no encryption and no limit in time were needed. After a restart there is what Windows still has.
- Microsoft's pages say that a program may use the clipboard only while it is in front. The history could be read without that, also in the background. So it works and is not
  promised, as with the notifications: if a later Windows ends it, the source has `failed` and the rest goes on.
- **It needs a thread with messages** (a single-threaded apartment). From another one it fails with 0x8000001D. So this source has a thread of its own kind, and
  `HistoryChanged` wakes it: nothing looks again and again.
- **What a program marks as not for the history never gets there.** Windows itself leaves out `ExcludeClipboardContentFromMonitorProcessing` and
  `CanIncludeInClipboardHistory` with 0, both tried with made-up text. Reshell looks for both marks once more before it reads an entry.
- **The old mark "Clipboard Viewer Ignore" is not honoured by Windows.** It keeps the copy and drops the mark, so Reshell cannot know of it. A program that sets only this one is
  shown, as it is with the Windows key and V.
- At most 100 entries, and 1000 characters of each text are shown. Putting one back gives the whole of it, with its formats, because Windows does that by the entry.
- What was copied is only in memory, but for what is pinned, only after the yes, and is dropped when nobody shows it. The type that holds it prints no text, so none can get into a message or `crash.txt`.
- **Pinned texts are kept by Reshell** (01/01/2027, for the skin `clips`). Windows has no call for pinning an entry of its history, and none that says which are pinned. So a pin is a text in `pins.toml`, encrypted by Windows for the account (DPAPI),
  as the sign-ins are. Only a click of the person puts one there. Pictures are not pinned: that would be a store of screenshots on the disk.
- **Pictures and pins are words of their own under `[permissions]`.** Who said yes to texts said nothing about screenshots, nor about keeping something. It stays one question, because three in a row are not read. The kept answer says which of them it covered.
- **A skin without leave for pictures does not get them**, also while another one shows them: each kind of leave is a source of its own (`About::Clips`). Pictures are read and made smaller on the thread of the history, and only while such a skin is open.
- `ClearHistory` leaves what is pinned with the Windows key and V, and Reshell shows what is left.
- If the history is switched off, the source has `failed`. Reshell never switches it on. A skin can open the page with `"settings clipboard"`.

### Looking into files

Jeremy chose it on 29/12/2026, after a look at [PixelPerch](https://github.com/Rover1218/PixelPerch). It is in `crates/reshell/src/preview`.

- **A part and not a finished window**: `type = "preview"`, so a skin decides what is around it. It works in a panel with `of = "item"`, which knows its file already.
- **No question of its own.** Neither the skin nor its script gets anything of the file, so the leave to show the folder is enough.
- **Windows' preview handlers** show the file, the documented way that Explorer's preview pane works. Each runs in a process of its own (`CLSCTX_LOCAL_SERVER`). One that cannot
  is not used.
- The handler draws in a window of its own above the panel, because it cannot draw in our visuals. So that window is only there while its part is to be seen in full and stands still. Below it lies the picture that Windows
  has of the file, which moves and fades with the panel.
- **Every file has a thread of its own**, at most four at work, and the main thread never waits for one. It begins after 0.08 seconds, so that going through a folder with an arrow held down starts nothing.
- **A file marked as from the internet gets no handler**, as in Explorer since October 2025, because a handler that reads a false file can send the name and password of the person elsewhere. Neither does a file on another
  computer that is reached by its name. Shortcuts and other files that only point somewhere are not looked into at all, and a file that is only online is not fetched.
- **The window comes only once the handler has put something into it.** `DoPreview` can be back long before that. PowerToys, which shows texts on this computer, starts a program with a web page in it: about a second until
  anything is there, and up to three until the text is. An empty window was to be seen in between (measured on 29/12/2026). Now the icon stays until then. Windows does not tell when a window that exists already is moved into
  ours, so the thread of the file looks every 30 ms.
- **The keyboard goes back to where it was.** A panel that loses the keyboard forgets what that was at, so the program keeps it for as long as the preview is open, moves it on with the arrows, and puts it back. A click that
  chooses a file ends typing in a field of the same panel, or the Space would go into the field.
- The way to find a handler and to hand it the file is adapted from PixelPerch (MIT). Its licence lies beside the code and goes into the release.

### Events, tasks and notes

Jeremy asked for it on 29/12/2026: a calendar that can be connected to Google and others, and lists of tasks and notes that skins share. How to use it is in [Connect anything](CONNECTIONS.md).

- **One general item, not one for each service.** An event, a task and a note have the same 13 fields, whatever they come from. So each skin works with each source, and
  something new needs a file and no change in Reshell.
- **A connection is a place and a name.** What it is, what is in it says: iCalendar or Reshell's JSON. Nobody has to choose a kind.
- **The person connects, not the skin.** A skin names kinds, such as "event", and never a place. So one connection serves all skins, and none of them learns an address.
- **An address of a calendar is a secret**, because whoever has it can read the calendar. It is sealed like a key in `answers.toml`, tied to its connection and its host. If somebody changes
  the host in the file, Windows does not open it. No message, page or log has more than the host. A server that sends Reshell on to another host is not followed.
- **What Reshell keeps belongs to the person**, in `items.toml`, and not to a skin. The file is read again before each change, so another program can write there too.
- **Only a click or Enter changes something**, with a permission of its own, `keep`. A script and a timer cannot, and an entry that a script made up is not taken for a real one.
  Removing needs no question, because the last one can be put back.
- **What is connected is only read.** Changing it would need more rights in an account than a widget should have.
- **Read by our own code** (`crates/items`), without a new dependency and without Windows. The time zones come from the calendar file itself, so there is no table that gets old.
- **A file made to do harm cannot hold anything up.** Size, entries, dates and the steps to work out what repeats are all limited, and what is cut off is said on the page.
- Skins that show the same days share one list. It is worked out again only when something has changed, and at midnight.
- Links in events are left out: an invitation can come from a stranger.
- **Reading at once is for a click only** (01/01/2027, Jeremy asked for it). `"read items"` reads all connections and not only those of one skin, because a skin does not know which there are. A timer or a script cannot do it, and a click while
  something has still to answer asks nobody twice. A connection that is being read at the time of the click is read once more, because its answer can be from before the change that the person waits for.

### Signing in

Jeremy asked for it on 29/12/2026, and chose Google as the first service. How to use it is in [Connect anything](CONNECTIONS.md#sign-in-with-google), and the form of a description in [Describe a service](SERVICES.md).

- **A service is a file, not code.** The core knows OAuth 2.0 and lists in JSON. Addresses, scopes, pages and names of fields stand in a description, and the one for Google has nothing that another could not have.
  A person can add one, so it works for a service that we have never heard of.
- **The normal browser, with a way back to this computer.** Google refuses windows inside of a program, and it is better so: the person sees the real address, and is often signed in there already.
- **Each sign-in has its own port, its own `state` and its own PKCE text** (S256). What does not have the right `state` gets a page that says nothing, and the wait goes on.
- **Each person brings a client of their own.** Google wants clients kept out of public code. One for everybody would need Google's review, with a home page and a video, or stop at 100 people.
  In Google's "Personal" mode none of that counts, and the sign-in does not end after 7 days as it does while an ordinary project is in testing.
- **The key is tied to all hosts of its description**, not only to its name. A changed description cannot send it elsewhere. The price: when Google's file gets another host in a later version, everybody signs in again.
- **Only the long key is on the disk.** The short one is in memory, and is asked for again after a start.
- **A part that is shut takes nothing from the rest.** When the service says 403 or 404 to one part, the others are shown and the page says what is missing. Anything else, such as no connection or that it was asked too often, fails as a whole, so that
  the last answer stays.
- **The reason comes from the service, not from a guess** (30/12/2026). Google says 403 for three different things: an API that is switched off, a permission that is missing, and too many questions. Where its reason stands and
  what it means is in its description, and so are the hosts to which its link may lead. The answer of a server is read in this case only, up to 64 KB and 5 seconds, and what is shown of it is short and has no address in it.
  The form of Google's answer for an API that is switched off is from answers that others have published, because its own guide does not have that one.
- **Reshell reads everything again each time.** Google can send only what has changed, but then a second way has to be right as well. A person has few enough entries.
- **Each question to the web has a connection of its own.** Windows uses an open connection again, even one of another session, and then does not say where it goes. Our check of the place then refused the second question to
  one host. Found on 29/12/2026 in the live try of this. It was there before, for web sources that ask one host twice in a row.

Tried on 29/12/2026 in a separate copy, with a made-up service that has Google's paths and shapes: signing in, pages, several calendars, saying no, a part that is shut, a sign-in that has ended, signing in again, a restart, and
giving the key back. **Not tried with Google itself**, because that needs a project of a real person.

### Helpers

Built on 31/12/2026 as [agreed](SOURCES.md#helper). The process is in `crates/sources/src/helper`, what the person says in `crates/reshell/src/helpers.rs`, and how to make one in [helpers](HELPERS.md).

- **A skin has only a name for it.** `helper = "gpu"` is letters, digits, _ and -, so it can never be a path, and there is no setting through which a value could reach the program. `rules::belongs` knows neither
  `helper.toml` nor any kind of program, so no package has one.
- **The question about the program is one for all skins**, and "Allow all" leaves it out. It shows the path that `run` led to and all arguments. Letters that nobody can see are a mistake in the file, and the
  command has a longest length, so nothing in it can hide from the person.
- **The yes is for a SHA-256 of the file and of the path that it led to**, `[[helper]]` in `permissions.toml`. Another Python that comes earlier in `PATH` is another question. What is in the program is not part of it:
  we could not see what a script loads, and a mark that covers half would promise too much.
- **Reshell finds the program itself**, and gives Windows the whole path. Left to Windows, `CreateProcess` looks in the current folder as well. A name alone means a folder in `PATH` that is a whole path on a disk of this computer. A file beside `helper.toml` needs
  `./`. The empty files of the Store are passed over, because the one called `python.exe` may only open the Store.
- **Only an `.exe`.** Windows starts a `.bat` through `cmd`, which reads the arguments a second time with rules of its own, and no quoting is right for both.
- **It is born in its job.** The job is given to `CreateProcessW` itself, so there is no moment in which the program or a child of it is outside. The job ends everything when its last handle is closed, and only Reshell has one, so it also works
  when Reshell is ended by force. A test does that. Only three handles are inherited, by a list.
- **Nobody reads for a tenth of a second after a line.** That is the whole limit of speed: the pipe fills up, and a program that floods has to wait. Nothing is counted and nothing piles up.
- When the program has ended, its children are ended at once, also because one of them can hold the pipe open for ever.
- After five failures it waits for the person, and opening the panel again does not count as one. A run of a minute with something to say makes up for the failures before.
- **It does not run when Reshell runs as administrator**, because then it would as well. Taking rights away from a token leaves a kind of account that nobody has tested programs with.
- The program costs what it costs. Reshell adds three threads that Windows wakes, and one for all helpers. With no panel that shows one, nothing runs.
- The skin's question names the folder, such as "gpu", not the name in `helper.toml`. The first is what the skin asks for, and it is there when the helper is not.

### Live pictures of windows

- `DwmRegisterThumbnail`, documented, in `mirror.rs`. The design and what was tried is in `WINDOWS.md`.
- They are no visuals of the compositor, so `draw/windows.rs` works out where each one is from the numbers that the movements keep. While a panel
  moves they are placed again about 60 times a second, and never at rest.
- The order of use is kept in `open_windows.rs`. At the start it is the order in which the windows lie on top of each other.

## Permission

- One list for each skin with its programs, what it controls and whether it may start installed programs. One question,
  one answer.
- Switching radios and opening pages counts with starting programs: at most 5 in 10 seconds. So a skin with a timer
  cannot flicker Bluetooth.

- **What was copied has a question and an answer of its own**, `[[clipboard]]` in `permissions.toml`. It can hold passwords, so it does not hide in a list of other things. A No there
  does not stop the skin from starting programs, and an answer from before `launcher` had it still counts. It comes when the skin is switched on, not while someone types,
  because a letter could answer the box.
- **Looking for files has a question of its own too**, `[[search]]`, for just the folders that the skin names. To show the names in the Desktop folder is not to look through everything
  in Documents, so a yes for `folders` does not count here. Other folders are another question. It comes when the skin is on, after the one about copied texts.

### The window that asks

- **Reshell draws the question itself** (`crates/reshell/src/leave`), from a skin that is built into the program and on a desk of its own. No skin, script or theme can
  draw it, change it, or answer it. A skin can still paint something that looks like it, but a click there does nothing: only this desk can give the orders.
- **Nothing waits for the window.** What needs a yes that nobody has given does not happen. The click is remembered, and done once after a yes. Only the last click of each skin is.
- When a skin asks without a click, as after the start, the window has **everything that the skins that are on may ask for**, so it is answered once. After a click it has only what that skin wants.
- **"Allow all" covers what is on the screen and nothing else.** Each row holds the very list its text was made of. A skin that asks for more later has another list, so it asks again.
- **What goes online stands apart**, with its hosts, what it sends of yours, and what else it sees. Titles of windows and what is playing need no permission, so they are named here. "Allow all"
  leaves these out. `ALL_COVERS_ONLINE` in `leave/mod.rs` is the one place that says so, and the button and the text follow it.
- **A yes counts only when the rows have stood still for half a second**, also after a panel of a skin came up. Otherwise a row that moves up after an answer, or a panel that opens just
  then, could get a click that was meant for something else. A no counts at once.
- Closing the window is a no to what was asked for. What only stood there because it might be asked later stays open.
- The name that a skin gives itself is cut to 40 letters, on one line, without quotation marks and without letters that cannot be seen or turn the direction of writing round.

### What a skin with web addresses can do

Looked at on 29/12/2026, with a test for each refusal. Where the tests are: `crates/skin/tests/web.rs`, `crates/address/src/tests.rs`, `crates/sources/src/fetch_tests.rs` and `wire.rs`.

- An address and a header hold only fixed text and what the person filled in. Every other kind of value is an error when the skin is read. A script can neither make nor change a source.
- Only the hosts that were allowed, also when a server sends us on. A name on the internet that leads into the home network is refused before anything is sent.
- A secret goes to one host. It is tied to the skin, the question and the host, so a skin that names another host has none.
- **Two gaps were closed.** A "program" could be a web address, so a script could have chosen among 20 of them and told somebody something that way. And `\/name` or `/\name` got past the check for
  other computers. Now a program has no `:` but behind the letter of a disk, and does not begin with two strokes of any kind.
- What remains is written down in [data sources](SOURCES.md#why-nothing-gets-out): a server that is allowed can see when a panel is open.

## Programs that a skin starts

- The skin lists them, and Reshell asks with its own dialog and in its own words.
- The answer counts for this folder with this list. A changed list means a new question.
- Programs start without arguments, at most 5 in 10 seconds. A program on another computer is refused.

## Checked by measurement

- **Spring `Period`.** Smooth's claim holds: it behaves as 1/ω, not as the time of one oscillation. The bar's
  edge was sampled on screen and compared with the exact spring. At speed 8 and damping 0.5 the difference
  was 1.6 pixels over a move of 730. At speed 12 and damping 1 it was 1.5 pixels.
- **Idle.** Measured on 26/12/2026 with the finished panel engine, 10 seconds for each skin with the processor's own
  counter, on a PC in use. In thousandths of a second for each second: starter 0.42, bubble 0.30, notes 0.08, dock and
  toss less than 0.01. What is left in the starter and the bubble is the load reading that they show. Each needs 30
  to 35 MB of memory.
- **Idle with five skins on** (starter, notes, toss, quick and launcher), on 26/12/2026: 0.5 thousandths of a second for
  each second with a still mouse. It is nothing in one second and 1.1 in the next, when the starter reads the load. So
  more skins cost no more than the readings they show. With a mouse moving near the panels it was up to 9. The program's
  own memory was 20 MB, with what it shares 44 MB.
- **Idle with the skin editor open**: between 0 and 1.2 thousandths of a second for most seconds, with the `bubble` skin.
  With a moving mouse over the panels it was up to 60. About 45 MB of memory.
- **After the launcher was open** nothing is left running, but Windows keeps parts of its own that read the list of
  programs and their icons: 32 MB of the program's own memory instead of 9.
- **Volume and brightness**, on 26/12/2026 with the `quick` skin, compared with what Windows itself says. Pulls and the
  wheel gave the same number in the panel, in Windows and on both BenQ EW2440L screens. The MSI MAG272CQR, the main
  screen here, refuses the question about brightness (error 0xC0262589) and answered once in about 250 tries. So
  Reshell leaves it alone, and the panel shows the brightness of the next screen.
- `SetTimer` goes off again and again until it is stopped. Forgetting that cost 2.7 ms for each second after a panel
  had closed. When idle use goes up, count the messages first.

## Free panels when a screen changes

- A place is kept in pixels of the skin, so at a higher scale it lies further to the right and further down. `place::on_screen` keeps
  a panel that was left somewhere on the screen each time it is drawn. The place itself is not changed, so the panel is back
  where it was when the screen is as before. It does not count while the panel is in the hand or where the skin put it.
- The control panel also keeps its share of the free room, so in the middle it stays in the middle.

## Full-screen windows

- A window that fills a screen is heard of in two ways: it moves while it is in front, or Windows says so itself (shell messages 53 and 54,
  which are not in the documentation and also come for windows that are not in front). Both only lead to a look at all windows.
- A move counts when this window fills another screen than is known. Whether other screens are covered does not matter.
- The look comes 0.03 s after the first news, not after the last. Some windows never stop moving, and the bar stayed over them.
- A maximised window does not count, so the bar and its room stay.

## When something goes wrong

- A panic, a fault such as a wrong address, and an error of Windows that ends the main loop are written to `crash.txt` beside
  the settings, the newest five. It has the time, the version, the thread, the place in the source and the calls.
- It is meant to be handed on, so nothing private may be in it. Text that is part of the program is written down. A message
  put together while running is left out, apart from a few of Rust itself, and those only up to the first quotation mark:
  after it comes the text that was being worked with. Folders are cut off, because they can hold the person's name.
- Nothing is sent anywhere. The guard gives the taskbar back as before.
- **After two crashes within five minutes the next start is a safe one** (`crashes.rs`, `safe.rs`), or by hand with `reshell --safe`. No skin is on, the taskbar, the desktop icons,
  Windows' folders and the wallpaper are as without Reshell, and no keys are taken. The control panel opens and says why, with a switch for each skin that was on.
  - **Only what is known to be a crash counts**: a panic that ends the program, a fault, and an error of Windows that ends the main loop. While something is hidden the guard also looks at the number that Reshell
    ended with, which shows the few faults that a process cannot see itself. Without a guard those do not count.
  - **Not the way round**, with a mark at the start that is taken away at the end: then a power cut, Task Manager and signing out would look like crashes. Task Manager ends a program with the number 1, which says nothing.
  - Nothing is lost. The settings stay as they are, also the list of skins, so whoever does nothing finds all of it at the next start. When nothing waits any more, everything that was held back comes too.
  - The count is in `crashes.txt`: a time and a number of a process for each. What cannot be read there is not there, and then Reshell starts as ever.

## In place of Explorer

Chosen by Jeremy on 28/12/2026. The routes, the measurements and the stages are in [EXPLORER.md](EXPLORER.md).

- **Our own window, not a changed Explorer.** From outside only the frame of Explorer can be changed, and code inside it breaks with updates, can take the taskbar down and looks like malware.
- **It opens by news about windows, not by the registry.** An entry in the registry would outlive Reshell, and folders would no longer open. This way everything is as before as soon as Reshell ends.
- **Explorer keeps what is no folder on a disk**, and is always one click away.
- **"Computer" is a folder like any other for a skin**, with the disks as the first names on the way. So the rule that nobody gets out of the allowed folder holds without an exception.

## Themes

- **A theme goes in where the names of the colours are read**, before anything uses them. So it reaches every place where a skin says
  that name, also colours that refer to another one, and no other part of the program knows about themes.
- **It cannot break a skin.** It only gives another value to a name that is there. A mistake in the skin is reported as before,
  also in a colour that the theme lies over.
- **The skin goes on.** After a change of its file a skin begins again: its scripts start, and what was chosen is forgotten. A
  theme changes nothing but colours, so none of that happens. The last good text of the skin is kept and read again with the new colours.
- **The skin in the editor is without the theme.** The editor writes the colours of the file. Under a theme one would pull a
  slider and see nothing happen.
- **The tiles in the list of skins show the skin's own colours**, because they are there to tell skins apart. Under a theme all would look the same.
- **The control panel goes with what most of the skins that are on have** (Jeremy, 30/12/2026: "control panel should adopt the themes"): the theme of a pack, the colours that its skins have by themselves, or the theme for all, which wins a tie.
  At first it knew only the theme for all, so with ten skins of one pack in Black Ice it stayed in Obsidian. It takes the paper, the ink and the strong colours, and makes the rest from those. It is where one gets rid of a theme again,
  so it has to be readable when a theme is not: a colour that is too faint gets as much of the ink as it needs, and with a paper and an ink that are too close, or missing, the control panel keeps its own colours.
  The menu, the questions of Reshell and its messages keep theirs.
- **A theme is colours only** (Jeremy, 29/12/2026): ready-made or saved, for widgets and shells, and a skin can bring its own. A set of skins is a pack.
- **A pick for one skin counts for more than the theme for all**, and takes its place whole. Colours of two themes on one skin would fit neither. "Its own colours" is a pick too, so that one skin can stay out of it.
- **Picks are kept by the file of the skin, or by the folder of the pack**, also while it is off, in `settings.toml` and in each layout. A skin that is not in a layout keeps its pick when that one is chosen.
- **The page "Themes" is in groups by what a click changes** (Jeremy, 30/12/2026: "where themes get complicated we need to organise it better"): first each pack that is on and brings themes, then all skins, then the
  single skins with a choice of their own. Before, the themes of a pack were only on the pages of its skins, so a pack of ten needed ten clicks, and nothing on the page said that the theme for all lay over it.
- **A pack has a pick of its own**, between that of a skin and the theme for all. It is kept under the folder of the pack in the same table as the picks of skins, so a skin of it that is switched on later has it too, and layouts keep it.
  An older Reshell takes it for a skin that is off and leaves it alone.
- **A click on a theme for all skins means all that are on** (Jeremy, 30/12/2026), also those with a pick of their own or of their pack. With picks that stay, one click would leave some widgets as they were, and
  the person would have to go through their pages. "Go back" on the same page brings the theme and those picks back. It is kept until Reshell quits. Skins that are off keep their picks.
- **Themes for all skins are in one folder**, beside the skins that are near the program, or else beside the first folder with skins that is in use. The page opens that folder. There is no button to
  delete one, because one that is in use, or that comes with Reshell, would need questions of its own.
- **Saving as a theme moves the colours out of the skin.** The editor writes into the file of the skin while one works. If they stayed there too, the first colours would be lost, and "Its own colours" would look like the new theme.
- **The theme is read before the skins** when Reshell starts, so no skin shows up in other colours first.
- **`--render` paints a skin in its own colours**, whatever theme is chosen, so the same skin still gives the same picture. `--theme` says otherwise.
- **An unknown setting is a mistake**, as in a skin. So a font and other things can come later without an older version
  passing over them in silence.
- **Ten themes come with Reshell** (Jeremy, 30/12/2026): four light and six dark ones, some neutral and some coloured. The themes of
  chat programs and editors showed which moods people like. The names and the colours are our own. `glow` fills whole buttons in `quick`, so
  it has to suit the ground as well as `accent` does, and in `Obsidian` it is white.
- **The wallpaper needs a yes of its own**, and is the only thing that a theme changes in Windows. It is a setting of the program, so neither a skin nor a theme can give that yes.
  What was there is written down before anything is changed, and what could not be given back is not replaced. See [the wallpaper](THEMES.md#the-wallpaper).
- **It is not given back when the session ends**, unlike the taskbar: a wallpaper is in nobody's way, and it would change twice with every signing in.
- **Whether Windows shows Spotlight** is read from a value in the registry that is not documented (`BackgroundType`). It is only read, and only to leave Spotlight alone.
- **Light and dark stay with Windows** (Jeremy, 28/12/2026). There is only a button to that page.
- **The `controls` skin shows the sound output and the power mode, and does not change them.** Windows documents no call for either (looked up on 28/12/2026). Others use an interface that is not
  documented, which can stop working with an update. Windows does document how to change screens, but a wrong choice can leave a screen black, so that stays with its own page, which asks and goes back.
- **The battery, the plug and the power mode are not asked for again and again:** Windows calls us when they change, and only while a skin shows them.
- Some of our skins were changed to take part: `bubble`, `dock`, `notes`, `starter` and `tuck` use the usual names now. Without a theme they look
  the same, apart from text that was pure white and has the `ink` of its skin now.

## Packages

How to use them is in [pass on a skin](SHARING.md).

- **One file and no place of our own** (Jeremy, 30/12/2026: "Package file only"). People should submit skins much as they do for Rainmeter, whose skins are single files that are passed on in forums and on art sites. It has no
  gallery of its own either. A gallery can come later without another format, because `--check` says by itself whether a package is sound.
- **A strict ZIP file called `.reskin`.** Windows and every other system can look into it. Our reader (`crates/files/src/unzip.rs`) is small on purpose: only stored and deflated files, where the list at the end and the head
  of each file say the same, nothing overlaps, and nothing is encrypted. Whatever can be read in two ways is refused.
- **Everything is looked at in memory before a byte is written.** One wrong thing refuses the whole package. Leaving out only the wrong part would install something that nobody has made.
- **A list of what may be in it, not of what may not** (`package/rules.rs`). Each name has a place where it belongs, so `../`, a drive, a stream or a device never fits. Pictures also have to begin like
  pictures, since Windows chooses a reader by what is in a file.
- **What we make goes through the same reader**, so nobody can make a package that others cannot install.
- **"Install" always gets a folder that never was there.** Permissions, answers, layouts and what is switched on are kept by the path of a skin. So a name that stands in any of Reshell's own files counts as taken,
  also when its folder is gone. Otherwise a stranger's `neon` could have the permissions of the `neon` that was deleted.
- **A new version can take the place of the old one** (Jeremy, 30/12/2026: "Build it"). It goes into the same folder, so everything that is kept by the path of a skin goes on (`package/renew.rs`).
  - **`packages.toml` has a mark of each file as it was installed.** So Reshell knows what somebody has changed since, says so before, and keeps the old files in `replaced`. Only a folder that is in there is offered,
    so nobody's own work is ever taken for an old version. The marks tell changes apart and prove nothing.
  - **The same name and author make it the same skin.** Nobody signs a package, so a stranger can use both. The page says that nobody has checked it, and the person clicks. What a forged one can get is small: an answer
    counts for exactly the wish it was given to, and a key only goes to the host it was given for.
  - **Files are replaced one by one, the skin files after the others,** and all get back what was in them when one fails. A new folder in the place of the old one would be a single step, but Windows does not rename a
    folder in which something is being watched, and every skin that is on is watched.
  - **Changes are not merged into the new version.** Known limit: a merge can give a skin that nobody has made or tried.
- **What it wants is said before installing, and asked when it is on.** The first is worked out from the skin, in the same words as the question. It is no answer: "Install" allows nothing.
- **Pictures of a package are painted by Reshell only up to 64 million pixels**, as in every skin. A small file can say that it is huge.
- **One skin out of a pack keeps the author and the licence of the pack**, until its own folder says something else. So credit is not lost by accident.
- **A double-click opens a package only when the person has switched that on** (Jeremy, 30/12/2026: "Build it"). It changes the computer, so it is off at first, like starting with Windows (`file_type.rs`).
  - **It is an ordinary file type in the person's own account.** What stands in the registry is the setting. Whoever had the files before is noted there, and gets them back.
  - **What the person has chosen in Windows counts more.** Windows guards that choice, so we ask Windows which program it would start, say so, and lead to Windows Settings.
  - **It only shows the page.** The second Reshell gives the path to the first one with `WM_COPYDATA` (`passed_on.rs`). Any program of the person could send one, and all it gets is a page on which nothing happens without a click.
  - **Explorer starts us in the folder of the package.** So skins are looked for from the folder of the program then, or a folder `skins` beside a download could bring the first skin.

## Following a base

How to use it is in [keep a skin up to date with its base](BASES.md). `crates/reshell/src/base` and `crates/skin/src/merge.rs`.

- **Jeremy asked for it:** "if a skin uses a default base and a default base gets updated we should provide a path for skin makers to update their skins accordingly".
- **There is no live `extends`.** A skin that takes parts from another while it runs would look different after an update of that one, and nobody would have seen it before. It could also break, or want something new.
  A skin that is passed on would need its base on every other computer, in the right version. So a skin stays whole and a copy, and following is something that its maker does and looks at.
- **The base as it was lies in the skin**, as plain files in `base`. Without it nobody can tell what the base has changed from what the maker has. Marks alone would not do, because a merge needs the old text. As files it works with git and on
  another computer, and a person or a language model can read it. Of pictures there is only a mark: two versions of one cannot be made into one.
- **A copy of a copy follows the base of the first copy**, not the first copy. The person's own skins change with every try, and a chain of bases would have to be updated in the right order. For the same reason a skin of one's own is no base.
- **The merge is of lines, and knows the sections of the file** (`merge.rs`). Merging the settings themselves would lose comments, order and spaces, which are the maker's too. Lines alone would put a setting into the wrong section or write
  one twice. What comes out is read as a skin before anything is written, so what the merge cannot see is caught there.
- **The maker's change wins, always**, and the place is told. Signs of a collision in the file, as git makes them, would break the skin until each is solved.
- Two additions at the same place collide, even when they do not touch each other. A merge that guesses their order is wrong half of the time.
- **A file that the base has deleted stays as long as the skin still uses it.** Otherwise the update would fail, and the maker could do nothing about it.
- **All files or none, and the old ones are kept first**, in `replaced`, with the same code as an update of a package (`swap.rs`).
- **Packages are still not merged** when a newer version is installed. There the person did not write the changes to look at, and wants what the maker has made. Here the maker is the one who presses, sees each place, and tries the skin after it.
- **No new permission comes with it.** What a skin may do is asked when it wants it, as ever. The page only says it before.
- The folder is left out of packages without a word. Who installs a skin follows its maker, and a Reshell from before it would refuse the package. A skin that lies in a folder `base` itself is still a skin: only `base.toml` makes the difference.
- A pack that calls itself "Default" cannot be a base, because a record could not tell it from ours.
- **"Not now" is kept in Reshell's own folder** (`bases.toml`), with the state that the base had. So another change is news again, and the wish of one person does not travel with the skin.
- The base is read when the page of a skin opens, and never in between. So it costs nothing while Reshell only runs.
- The list of skins has no mark for it. The marks there are for mistakes and for what is on, and a new version of a base is neither.
- `--base` has three exit codes, so a script can tell "there is something new" from a fault.

## Live values

The page "Live values" of a skin, for its maker. `crates/reshell/src/own/live_page.rs`.

- **It only looks.** It reads nothing that the open panels of the skin do not read anyway, so what a maker sees is what the skin gets. A source that no open panel shows is "not read", which is often the answer to the question.
- **Twice a second, and only while the page can be seen.** The timer stops with the page, also when a window lies over it.
- **What is the person's own is counted and not shown**: files, notifications, copied texts, searches, calendars, what helpers say, and the names and addresses of the person and the computer. The skin may see them, but this page is what people show others when they ask for help. Secrets are not in it at all, because a session never has them.
- **Nobody can follow what a script does with such a word**, and half a file name is still one. So in a skin that reads anything of the kind, values and printed lines show only the words that are written in the skin itself, and "…" for all others (`withheld.rs`).
  A skin that reads nothing of the kind shows everything.
- The last 50 lines that its scripts printed are kept in memory and go with the scripts.
- The control panel may have four times the 2000 parts that one panel of a skin may have. The limit counts all states together, and the pages of the control panel are such states: only one is there at a time.

## Drawings in a skin

- **An SVG file is written anew before Windows sees it** (`crates/skin/src/svg.rs`). The format can hold scripts, addresses, other files and letters, and a list of what is forbidden always misses something. So there is a short
  list of shapes and settings that are kept, and the reader makes a new text of them. Notes of drawing programs are left out. What would change the picture and is not in the list refuses the file, with the line.
- **No `use`, patterns, masks or filters.** With them a small file can ask for endless work. A test paints the slowest file that gets through.
- **A mistake in a drawing is a mistake in the skin.** The last good version stays, as with a script. In a package it refuses the package, also when no skin shows it, because the file would lie on the disk.
- **Direct2D's own SVG support paints it**, on the processor, once for each size. So it is sharp at any size, and a drawing that upsets a driver cannot take the panels with it.
- **`color` makes a stencil of it**, as for a symbol. So it follows the theme, and glides to another colour without being painted again.
- **No animated GIF.** It would keep the computer busy for as long as it is seen, cannot follow a theme, and has edges that are not smooth. Movement in a skin comes from springs and scripts.

## Installing, updating, removing

How to do each of them is in [install, update, remove](INSTALL.md). The installer is `packaging/reshell.iss`, and what needs to know Reshell is in `crates/reshell/src/setup`.

- **For one person, without administrator rights.** Reshell saves changes to skins in its own folder, so that has to be one that the person may write to. The ZIP file stays, for those who want no installer.
- **Inno Setup, unpacked by the workflow from one file that we know by its SHA-256.** The machines of GitHub have some version of it, and that can change any day. The installer is made out of the ZIP file, so both bring
  the same files.
- **The installer asks `reshell.exe` to do what needs to know Reshell.** `--before-update` and `--remove` are the same code for the installer and for a person with the ZIP file, with tests. When it says no, nothing is
  replaced or removed. The new version runs before an update, from a folder of its own, because the old one may not know how.
- **It never stops Reshell by force.** It asks the window to close, as the menu does, and waits for all processes of that program, 45 seconds at most. One of them is the guard, and it may be just giving the taskbar back.
- **It cannot delete a folder that it did not make.** There is no line in the script that deletes a folder or a pattern of files. It goes only into a folder that is new, empty, already Reshell's, or has nothing but skins
  left in it. Windows' folders, "Program Files" and the folder with the settings are refused. The same rules hold without windows, where somebody can name any folder.
- **`shipped.txt` in a package has a mark of each file in `skins` and `themes`.** So Reshell knows which of its own skins somebody has changed. Without that list, as in 0.2.1 or a program that was just built, everything that
  differs from the new version counts as changed in the installer, and nothing at all happens at a start.
- **What was changed is kept in `replaced`, the whole skin, and not merged.** That is what an update of a package does as well.
- **The ZIP file is written over the old files before any of our code runs.** So Reshell remembers the changed files beforehand, at each start and end, in its own folder `changed`, and the first start of a new version puts
  them into `replaced`. Known limit: a change that is made and replaced while Reshell does not run is lost. Nobody but the person who does both can prevent that.
- **`--remove` gives back what Reshell has changed, by its notes, and is not the same as `--restore`.** That one shows the taskbar whoever hid it, and switches our own setting off. Somebody who hides the taskbar in Windows
  themselves would lose that when they remove Reshell, and whoever installs it again would have other settings than before.
- **It takes away only lines that are ours**, or whose program is gone. With two copies of Reshell, the other one keeps its start with Windows and its `.reskin` files, and is left running.
- **Everything of the person stays, unless they say otherwise, and then it goes to the Recycle Bin.** Deleting for good would be the only thing in Reshell that cannot be undone.
- **The workflow installs, updates and removes for real**, on a machine that is thrown away. `tools/try-installer.py` refuses to run anywhere else.
- **winget gets files that a script fills in.** Nothing is sent there by itself. A person looks at them and submits them.
- **The uninstaller is not signed.** Inno Setup makes it while it packs, and can only sign it with a program that signs at once. SignPath waits for a person. Windows shows no warning for it, because it does not come from the
  internet. The installer and `reshell.exe` are signed once SignPath has said yes.

## A picture of a skin

- What web sources say comes from `sample.json` beside the skin, in the shape that the server sends. It goes through the same reading as a real answer, so a picture also shows whether the paths are right.
- `--render` paints a skin into a .png file without a window. The compositor's own result cannot be read back without one, so
  `flat.rs` lays the same pieces with Direct2D: the same text, symbols and places, at rest.
- The wallpaper, the windows, the programs, the time and the readings are made up. So nobody's titles get into a picture,
  and the same skin always gives the same picture.
- Known difference: bent glass is painted as plain glass, since there is no wallpaper to bend.
- Known difference: the shadow and the colours behind a blurred panel are close to the real ones, not the same.
- With `--zoom 150` it is painted as the person would have it at that size. The picture keeps its 1920 by 1080 pixels.
- With `--wallpaper` it lies on a picture of yours, which is then softened behind blurred and frosted panels. Other panels are not in that.

## Which DLLs it loads

- **Only Windows' own, from System32.** A false `dwmapi.dll` in the folder of `reshell.exe`, for example in Downloads, did get
  loaded before. Now `build.rs` sets this for the DLLs the program is linked to, and `main` for all that come later.
- **Direct3D is loaded late** for the same reason: Windows' own `d3d11.dll` took a `dxgi.dll` from our folder before `main` could
  forbid it. A test puts a false file for every DLL name of System32 beside the program and starts it.
- Shell extensions of other programs still find what lies beside them, but not what is only in `PATH`. Measured on 27/12/2026: the
  icons of all 273 programs here are the same with and without this.
- **The C runtime is built in** (`.cargo/config.toml`), so no PC needs the Visual C++ runtime. It adds about 0.3 MB.

## Finding the way back, and sides that can be pulled

- The control panel remembers the pages that were seen. Two arrows, Alt with the arrow keys and the side buttons of the mouse go through them, and the path above a page
  leads to every folder that it is in.
- A side button of the mouse is the same as Alt with the left or right arrow, in every panel. So a skin that answers those keys has the buttons too.
- A side with `pull = true` can be made wider or narrower at its edge. The width that the person wants is kept in pixels of the skin, so it is right on a screen with another
  scale. What the side gets is worked out for each picture: what fills the row always keeps 280 pixels, or half of the row when that is less. So a small window or
  screen makes the side narrower for as long as it lasts, and nothing is lost.
- The edge is a slider for the keyboard and for screen readers. A part that nobody can reach without a mouse would be no answer.

## Trying things out

- `RESHELL_HOME` moves the settings to another folder. Use a scratch folder. Copies with different folders run side by side:
  the names of their windows and of the lock end with a mark made from the folder, such as `Reshell.Input.d423dc2b5a9a1374`.
  With the usual folder there is no mark. See `home.rs`.
- Only one copy can hide the taskbar. Another one says so and leaves it alone. The Windows key is not shared either, so use it
  in one copy only. Two that read the icons beside the clock in the same second may each miss some.
- A new `RESHELL_HOME` brings the question about new versions after 20 seconds. `look_for_updates = false` in its `settings.toml` keeps it away.
- `RESHELL_RELEASES = "http://localhost:8099"` lets a server on this computer stand in for GitHub: it is asked for `/latest`, and `/tag/v0.2.0` is opened. It counts
  only together with `RESHELL_HOME`.
- A copy with its own `RESHELL_HOME` cannot start with Windows and leaves the entry of the real one alone.
- Post `WM_MOUSEMOVE`, `WM_LBUTTONDOWN` and `WM_LBUTTONUP` to the window whose class begins with `Reshell.Input` to use a panel
  without the real mouse, and `WM_CLOSE` to `Reshell.Control` to quit.
- `cargo build -p reshell --features fake-mouse` leaves out the news that the mouse left, so messages alone can hover.
  Build without it afterwards. When the part under the mouse goes away, Reshell looks where the real mouse is. So send another move right after one that changes what is shown.
- A closed panel keeps an input window without a size for about a second. Do not count it as open.
- Windows can say that a window came to the front up to 15 ms before `GetForegroundWindow` names it (seen on 27/12/2026). So Reshell asks once more after 0.1 seconds
  when the two do not agree. Without that, a panel that closes on a click beside it sometimes stayed open.
- Only windows that deserve a button on the taskbar count as full-screen. A tool window that fills a screen does not.

## Borrowed from taskbar.cc

Jeremy asked on 01/01/2027 to borrow some of [taskbar.cc](https://taskbar.cc/), nine small programs by Matisse Duffield (MIT), and chose four: Mixer, Charge, Scenes and Clips.

- **Sources and actions, not four programs.** A skin decides how it looks, so any bar can show a mixer, and the skins `mixer`, `charge` and `clips` are only the first ones that do.
- **Mixer: a permission of its own** (`"mixer"`), and not more under `"volume"`. Who said yes to that one said yes to the volume, not to muting a call.
- **Seeing needs none**, as with what is playing. Names of programs cannot leave the computer, and a skin that goes online has to say that it sees them.
- **Choosing an output needs `IPolicyConfig`**, which Microsoft has not written down. Every mixer does it that way, and so did Mixer, from which the few lines in `crates/sources/src/mixer/policy.rs` are. If it ever goes, `"use item"` does nothing and
  the rest works on. Mixer also sends single programs to other outputs. That is a second unwritten way, and Windows Settings has it, so it is left out.
- **Charge: its questions are copied, not written again.** Each maker has a language of its own, and a wrong byte to a mouse is worse than no answer. So its files lie unchanged in `vendor/charge`, with its test that lists every question. What is ours is
  when to ask, what to keep and what a skin sees (`crates/sources/src/batteries`).
- **It brought a dependency**, `hidapi` (MIT), with its part that is written in Rust for Windows. Without it we would write the finding and opening of devices ourselves.
- **Every five minutes, and only while a skin shows it.** A battery lasts for days, and each question wakes the device a little. A mouse that sleeps does not answer, so its last level stays for an hour. Nothing is written down.
- **Keyboards by Bluetooth are ours.** Charge leaves them out. Windows knows their level, so nobody has to be asked.
- **Clips: only what Windows' history has not.** That program keeps up to some hundred entries in a file of its own. Ours stays with the 25 of Windows, and adds the search, the pictures and the pins. It also presses Ctrl and V for you. Reshell does not:
  keys that are pressed for somebody can land in the wrong window.
- **Windows rings, nobody asks.** That is about the mixer. The calls come on threads of Windows, so they only leave a note (`ear.rs`), and one thread looks (`held.rs`). Our own changes carry a mark and are not told back, or a slider would jump under the hand.

## Documentation

- **The pages in `docs` are the one source.** They read well on GitHub, and [mdBook](https://rust-lang.github.io/mdBook/) makes a site with a search from the same files. A site with files of its own would soon say something else.
  mdBook is one program of the Rust project without further parts, and the site needs no server and nobody's service but GitHub's.
- **It is put online by hand only.** Pages about something that no release has yet would confuse people. So the workflow builds the site for each pull request and publishes when somebody starts it.
- **mdBook is fetched with a fixed version and a known hash**, so nobody can slip another program into the build.
- **Links are written for GitHub.** `tools/site-links.py` changes those that leave the folder while the site is built. The files stay as they are.
- **What a page says is run, where that is possible.** `tools/check-recipes.py` gives every whole skin in the pages to `--check`, and `tools/check-docs.py` follows every link and anchor. Both are in CI, need only Python, and never go online.
  The scripts of three recipes have [tests](../crates/script/tests/recipes.rs) as well, because `--check` presses no button. Links to other websites are not followed: a site that is down would stop our build.
- **A guide for people and a page for makers are apart.** `START HERE.md` had been both, and what was tested as well. Now they are [everyday use](GUIDE.md), [START HERE](../START%20HERE.md) and [what is tested](TESTED.md).

## Known limits

- A colour that a skin writes out in place of a name does not follow a theme. Of ours that is the violet at the top of `bubble`, the folded
  papers of `stack`, and the thin outline of a few buttons.

- **A proxy only sees to it that things work, not that they are as safe.** With "Use the proxy of Windows" on, Reshell cannot see where a name leads behind it. No SOCKS proxy, and none that wants a sign-in.
- A helper that asks another program to start something, such as the task scheduler or WMI, has it outside of the job. It is ended without a warning, because Windows has none for a program without a window.
- After a change of `PATH` a helper is looked for in the old folders until Reshell starts again.
- An answer from the web is not kept on the disk, so after a start a panel waits for the first one.
- What was filled in stays in `answers.toml` when a skin is deleted.
- A calendar is not kept on the disk either, so after a start its events come a moment later than the tasks of Reshell.
- A task that comes again and again in a connected calendar is there once. Rules for hours, numbered weeks and days of the year count for the first day only.
- `"undo remove"` knows one item, and only until Reshell quits.

- The picture of a file in a preview is made by Windows, in our process where a program has asked for that. Explorer does the same.
- A click into a preview handler left the keyboard with the panel, with those of PowerToys for texts and of Acrobat for PDF (tried on 29/12/2026). Another handler could still take it. A click on the panel would bring it back.
- A few programs, such as EarTrumpet, do not say again how they want their clicks. Their icon beside the clock is shown and
  does nothing.
- The picture and text of an icon beside the clock are from the last time its program told Reshell, so a counter or a
  warning in it can be old. Only a stand-in that stays as long as the popup is open would make them live.
- The menu of such an icon opens at the mouse, also when the icon was pressed with the keyboard.
- The keyboard can only do what a left click does on such an icon. There is no key for its menu yet.
- While a question of Reshell is open, a request to quit waits for the answer. The taskbar does not wait when the session ends.
- A window that runs as administrator can be brought to the front but may refuse to be minimised.
- Screens with a different brightness all get the same one with the first pull. The panel shows only one of them. When
  someone uses the buttons of a screen, an open panel does not see it until it is opened again.
- The brightness of built-in laptop screens cannot be read or set yet: they have another way than DDC/CI.
- If the skin's folder is deleted, the program looks for it once a second until it is back.
- Only a panel with `keys = true` can be used with the keyboard, and it has to be opened first.
- A popup beside a bar covers a bar in the second row for as long as it is open.
- A state that moves a part or a bar by `y`, such as the hop in `dock`, goes the same way at the opposite edge. So there
  it moves towards the edge.
- Win+D covers panels on the "normal" layer, as it does ordinary windows.
- A notification can be three seconds old before a skin shows it, and a click opens its program, not the message.
- `on.change` can watch `item.` values of windows, not those of your own lists.
