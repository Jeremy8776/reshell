# Reshell: project brief

Working name. Written 26/12/2026 and widened the same day from a bar to a whole desktop. Jeremy can rename it.

## Goal

A whole desktop for Windows 11 that Jeremy can shape in any way, with the freedom of a customised Linux desktop
and playful movement everywhere. Bar, launcher, menus, quick settings, notifications, widgets, window
switching, files and settings. A small, fast Rust core does the system work. Skin files decide what is on
screen, how it looks, how it moves and what it does, and reload when saved.

The bar is one thing you can make with it. It is not the thing itself.

## Decisions already made by Jeremy

- Replace the Windows shell as far as is sensible, not just add a bar.
- Build a skinnable engine. Not one fixed design, and not a fork of Smooth.
- 26/12/2026: go for the whole desktop, built on free panels and safe scripts, in the order below.
- 27/12/2026: it is a replacement for people who want to reskin their Windows entirely. Hiding the Windows taskbar for good and
  using only our own panels has to be a full choice. Keeping the taskbar beside them stays possible.
- 28/12/2026: File Explorer is reskinned with a window of our own, which can open in place of Explorer's. No code goes into Explorer and no
  setting of Windows is changed. See `docs/EXPLORER.md`.
- 29/12/2026: what comes with Reshell is a start. It has to be a strong foundation for people who build their own skins and themes. What the
  words widget, shell, skin and theme mean, and what is missing for that, is in `docs/TERMS.md`.

## Principles

- **Everything on screen is a panel.** A panel has a shape, a place, states, triggers, content and movement, all
  from skin files. If a feature needs its look written in Rust, the engine is missing something.
- **The core offers, the skin decides.** The core supplies data (windows, volume, files, network) and actions
  (open, focus, set volume). It has no opinion on how they look.
- **Simple things stay simple.** Colours, sizes and springs are plain TOML. Scripts are for behaviour, and a good
  skin can do without.
- **Movement can always be interrupted** and follows Windows' setting for animation effects. Idle costs nothing.
- **Rust, drawn by the Windows compositor.** No browser engine.
- **Overlay first.** Explorer keeps running underneath. Replacing it at sign-in is a late, optional mode, tried
  only on a spare Windows account or a virtual machine.

## Safety

People download skins, so these hold for every skin and script:

- **The skin never owns safety.** It cannot hide the taskbar, take over the Windows key or switch on anything in
  the program's own settings. See `docs/TASKBAR-RECOVERY.md`.
- Validate first, then swap. A mistake keeps the last good version on screen, with its file and line.
- A script runs inside our program with nothing in reach but what we hand it. Opening programs, files and the
  network each need a permission that the skin asks for and the person grants. No DLLs.
- A script has a limit on time and memory. One that hangs or fails takes down its own panel and nothing else.
- Our own way out (menu, error message, giving the taskbar back) is drawn by the program and works without a skin.

## What Windows does not allow

- Menus, title bars and open or save dialogs inside other programs stay theirs. Changing them means putting code
  into those programs. We do not do that: it breaks with updates and game anti-cheat can ban for it.
- Other programs' windows can glide, bounce, tile and get gaps. Bending them, as wobbly windows on Linux do, can
  only be imitated with a live picture of the window. Try it, do not promise it.
- Lock screen, admin prompts and Ctrl+Alt+Del are out of scope.

## Build order

Done: **1. Bar and live skin file. 2. Hiding the taskbar and always giving it back. 3. Panel engine**, with the
acceptance list below. **4. Control panel, quick settings, launcher, skin editor**, on 26/12/2026:

- Control panel: choose skins, see mistakes, answer for programs, and Reshell's own settings on a page of their own.
- Quick settings: volume, brightness, network and Bluetooth, for any skin that asks.
- Launcher: search for and start programs, with a shortcut if you choose one.
- Start panel: pinned, recent and all programs, and power. The Windows key opens it if you choose so.
- Skin editor: change colours, sizes, places and movement with sliders and colour pickers, saved into the skin file.

Built after that:

5. **Tray and notifications.** Done: the tray icons (26/12/2026) and the notifications (27/12/2026). Daily use without the Windows taskbar is possible.
6. **Windows.** Tiling, gaps, movement, our own Alt+Tab and overview. Agreed on 27/12/2026, see `docs/WINDOWS.md`. Done: the overview, tiling with gaps, Alt+Tab and windows that glide (28/12/2026).
7. **Files and menus.** Our own file manager and the menus in it and on the desktop. Done: files in a skin, the desktop, and a window in place of Explorer's, see `docs/FILES.md` and `docs/EXPLORER.md`. For later:
   entries of other programs inside our own menu. Windows' menu with all of them opens from it.
8. **Settings and themes.** Our own app for the everyday settings, links to Windows for the rest, and a switch
   that changes everything at once. Done: the settings page, the editor, themes and layouts (29/12/2026), see `docs/THEMES.md`.

Beside the steps, all built by 31/12/2026: packages (`docs/SHARING.md`), connections to calendars and services (`docs/CONNECTIONS.md`), questions of programs (`docs/ASK.md`), asking for new versions, copies that follow their base (`docs/BASES.md`), helpers (`docs/HELPERS.md`), commands from outside (`docs/COMMANDS.md`), and an installer (`docs/INSTALL.md`).

Next:

- What a skin maker coming from Rainmeter misses, see "What is missing" in `docs/FROM-RAINMETER.md`. Going on since 30/12/2026.

9. **True shell mode.** Optional, and last.

Each step ends with something Jeremy uses daily, made of skin files he can open and change.

### Step 3 is done when

Gone through point by point on 26/12/2026: every point holds. What only Jeremy can test is in `docs/TESTED.md`.

- A skin holds any number of panels. Each has a shape, a place (screen edge, corner, free, next to another
  panel, at the mouse), a layer (desktop, normal, on top) and a choice of screens.
- Content nests: rows, columns, stacks, grids, text, images, icons, drawn shapes, sliders, text fields and
  repeated lists over data such as the open apps.
- A panel and its parts have named states (open, hover, pressed, dragged and own ones). Each state may change any
  property, and the engine springs between them. Movement can be chained, delayed and staggered.
- Triggers: click, right click, scroll, drag, hover, timer, change of data, and opening or closing a panel.
- Scripts can read data, set states, calculate content and answer triggers, under the safety rules above.
- The current bar is made only of this, looks and behaves as before, and its own Rust layout code is gone.
- Four playful examples ship as skins: a panel that bubbles out of the bar, a dock that swells under the mouse, a
  widget that can be thrown across the desktop, and a list whose items fall into place.
- Existing guarantees still hold: live reload, errors with file and line, screen readers, no work while idle,
  hiding on full-screen programs, and every taskbar recovery test.
- Validation, layout, states and scripts have tests that need no window.

### To find out early

- **Script language.** Compare Rhai, Lua and Luau on sandboxing, limits on time and memory, build weight, licence
  and how pleasant they are for Jeremy. Try them on one real panel before choosing.
- **Tray icons** (step 5). There is no official way to read another program's icons. Decided on 26/12/2026:
  see `docs/DECISIONS.md`.
- **Notifications** (step 5). Found out on 27/12/2026: a program without package and signature can read and dismiss them, but is
  not told when one comes. See `docs/DECISIONS.md`.
- **Keys** (steps 4 and 6). Ordinary shortcuts can be registered without a hook. The Windows key and Alt+Tab
  cannot. The Windows key has a hook since 26/12/2026, off by default, as a setting of the program. See
  `docs/TASKBAR-RECOVERY.md`. Alt+Tab has one of its own since 27/12/2026, off by default as well, see `docs/WINDOWS.md`.

## Reuse and licensing

Reference project: https://github.com/fursonek/smooth, read at commit `54532c4` (v0.5.0).

- `crates/motion`, `crates/shapes` and `crates/compose` are **MIT or Apache-2.0**. They can be vendored.
  Keep both licence files and record the source commit. `compose` pins `windows` to `=0.62.2`.
- `crates/core`, `crates/platform` and `crates/shell` are **GPL-3.0-only**. Do not copy or translate code
  from them. Write those parts from Microsoft's documentation and the notes below.
- Reshell itself is under MIT or Apache-2.0, at the user's choice, and public on GitHub (Jeremy, 27/12/2026).
- **PixelPerch**, https://github.com/Rover1218/PixelPerch, is **MIT**. Read at commit `c466f14` (v1.4.2). Code of it may be adapted: say so in the file, with the commit, and keep its licence beside it.
  So far that is a part of `crates/reshell/src/preview/handler.rs`.
- Related work of Jeremy's own: `E:\RLiveUI` (Rust UI Live, MIT). It already has file watching, validated
  live reload and fallback to the last good state. Check it for reusable parts before writing new ones.
  It has its own `AGENTS.md`; do not change that repository.

## Techniques worth using

- **One shape, five numbers.** Each glass panel is x, y, width, height and radius in one compositor
  property set. Backdrop, tint, border and shadow are expressions of those, so they cannot drift.
- **Interruptible springs.** Keep an exact model of each running spring. On interruption, start the next
  from the modelled position and velocity, not from a value read back from the compositor.
- According to Smooth's notes, a Windows spring animation's `Period` behaves as 1/ω, not as the time of
  one oscillation. Verify it.
- **Two windows per screen.** One shows everything and lets clicks through. One is invisible, takes input,
  and is cut to the shape of the panels. Panels can then grow without resizing a window.
- **One pass draws and records.** The same pass that paints a view records its clickable areas, names and
  actions. Mouse, keyboard and screen readers all use that record.
- **Event loop.** Window procedures only queue events. Slow work runs on other threads and posts results.

## Lessons from Smooth's bug reports

- **A watchdog process is not enough.** Users report that Defender quarantined v0.5.0 and stopped the main
  process and its watchdog together, leaving no taskbar. Recovery must work when our executable
  is gone. Solved in step 2, see `docs/TASKBAR-RECOVERY.md`. Keep it that way.
- Unsigned, new, hides the taskbar and hooks keys: that mix probably looks suspicious to Defender. Take keys and
  startup entries late and only when switched on. Plan code signing before sharing builds.
  Never ask people to turn Defender off.
- One user with three screens at different refresh rates and an NVIDIA card reports black screens in
  full-screen video and games. Jeremy's PC is a similar setup, so test full screen early.
- Smooth keeps login codes and clipboard history in plain text on disk. If we add either, keep codes in
  memory only and encrypt history for the current user.
- Apps that ask Explorer's taskbar window for things can break when another window poses as it.

## Second reference: GoliDeck

https://github.com/enegoli/GoliDeck, a dock in Rust, read at commit `4fc6d75` (v0.2.1) on 27/12/2026. All of it is **MIT**, so code may be
taken if its licence file and the source commit are kept. It uses `windows` 0.101 and we are pinned to 0.62.2, so calls may need changes.
It draws with the processor and has one fixed design, so its drawing is no model for us. No code has been taken yet.

Done after its example on 27/12/2026, in our own code: the C runtime is built in, and DLLs come from System32 only. Its way leaves a gap
where Direct3D is used, see "Which DLLs it loads" in `docs/DECISIONS.md`. The hidden window that tells when Win+D shows the desktop is its idea as well.

Worth taking:

- **Brightness of a built-in screen** (`src/live/display.rs`), a known limit: `\\.\LCD` with the documented brightness IOCTLs. Needs a
  laptop to test.
- **A list of the Windows functions the program may import** (`security/allowed-imports.txt`), checked by a test, with a few such as
  `CreateRemoteThread` always refused. It would show at once when a library brings in something that may upset Defender. Our list
  must allow the hooks for the Windows key and Alt+Tab.
- For quick settings: what is playing (`src/live/media.rs`), and volume by program and choice of output (`src/live/audio.rs`). Windows has no
  documented call for choosing the output. They use `IPolicyConfig`, as other tools do.
- For step 6: live pictures of windows with `DwmRegisterThumbnail` (`src/dock/window_list.rs`), never copied or saved.
- For step 7: folders read in the background with a limit on threads, late answers dropped (`src/dock/stack`), and their test points for OneDrive
  files that are only online: looking at a folder must not download them.

Not for us: glass that bends what is behind it. Windows' compositor refuses to bend a backdrop, so they read the screen about 20 times a
second, which breaks "idle costs nothing", and the dock is then missing from screenshots and screen sharing.

## Jeremy's PC

- Windows 11 build 26300. Rust 1.98.1 (MSVC). Visual Studio 2022 and 2019 folders are present.
- NVIDIA RTX 3090 and AMD integrated graphics, both driving screens.
- Three screens: 2560x1440 main at 164 Hz, 1080x1920 portrait on its left, 1920x1080 on its right.
- D: has under 9 GB free, so build output stays on E:.
- Heavy builds have crashed this PC. One cargo process at a time, `-j 8`, targeted packages and tests
  only. Use a light profile for daily work, not full link-time optimisation.

## Open questions for Jeremy

- What his own desktop should look like and how it should move. Do not block on this: ship plain examples, then
  let him shape them live. Pictures or videos of Linux desktops he likes would help from step 3 on.
- The final name. It is public as Reshell, which some reverse shells on GitHub are called too.
