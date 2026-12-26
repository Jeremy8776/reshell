# Reshell: project brief

Working name. Written 26/12/2026. Jeremy can rename it at any time.

## Goal

A skinnable shell for Windows 11, in the spirit of Rainmeter. A small, fast Rust core does the
system work. Skin files decide what is on screen and how it looks, and reload when saved.
Jeremy's own design is the first skin.

## Decisions already made by Jeremy

- Replace the Windows shell as far as is sensible, not just add a bar.
- Build a skinnable engine. Not one fixed design, and not a fork of Smooth.

## Working defaults (proposed, change them if evidence says so)

- **Rust, drawn by the Windows compositor.** No browser engine.
- **Overlay first.** Explorer keeps running underneath. Replacing Explorer as the sign-in shell is a
  late, optional mode, tried only on a spare Windows account or a virtual machine.
- **Skins are data, not code.** Layout, style, animation choices and data bindings in TOML. No
  scripts, DLLs or shell commands from a skin at first, because people download skins.
- **The skin never owns safety.** A broken skin must not be able to hide the taskbar, take keys or
  crash the core. Validate first, then swap. If a save is invalid, keep the last good skin on
  screen and show the error with its file and line.
- Lock screen, admin prompts, Ctrl+Alt+Del and other apps' title bars are out of scope.

## Build order

1. **Core and one skin.** See the acceptance list below.
2. **Safe takeover.** Hide the taskbar and always be able to give it back.
3. **Daily use.** Launcher, Alt+Tab, tray icons, volume, notifications.
4. **Desktop widgets.** Any skin, anywhere on the desktop, several at once.
5. **True shell mode.** Optional.

### Slice 1 is done when

- A bar shows a clock, the open apps (click to focus or minimise), and processor and memory load.
- Everything visible comes from skin files. Changing colour, size, order, spacing, font, screen edge
  or spring settings and saving updates the running bar without a restart.
- A deliberately broken skin file leaves the last good one on screen with a readable error.
- It runs beside the normal taskbar. It hides nothing, hooks no keys, writes nothing to the
  registry and does not start with Windows.
- Parsing, validation, layout and bindings have unit tests that need no window.
- Nothing is drawn or polled while nothing changes, apart from the load readings and the clock.

## Reuse and licensing

Reference project: https://github.com/fursonek/smooth, read at commit `54532c4` (v0.5.0).

- `crates/motion`, `crates/shapes` and `crates/compose` are **MIT or Apache-2.0**. They can be vendored.
  Keep both licence files and record the source commit. `compose` pins `windows` to `=0.62.2`.
- `crates/core`, `crates/platform` and `crates/shell` are **GPL-3.0-only**. Do not copy or translate code
  from them. Write those parts from Microsoft's documentation and the notes below.
- The licence for Reshell itself is not decided. Ask Jeremy before publishing anything.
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
  process and its watchdog together, leaving no taskbar. Recovery in slice 2 must work when our
  executable is gone. Design and test that before hiding anything.
- Unsigned, new, hides the taskbar and hooks keys: that mix probably looks suspicious to Defender. Take keys and
  startup entries late and only when switched on. Plan code signing before sharing builds.
  Never ask people to turn Defender off.
- One user with three screens at different refresh rates and an NVIDIA card reports black screens in
  full-screen video and games. Jeremy's PC is a similar setup, so test full screen early.
- Smooth keeps login codes and clipboard history in plain text on disk. If we add either, keep codes in
  memory only and encrypt history for the current user.
- Apps that ask Explorer's taskbar window for things can break when another window poses as it.

## Jeremy's PC

- Windows 11 build 26300. Rust 1.98.1 (MSVC). Visual Studio 2022 and 2019 folders are present.
- NVIDIA RTX 3090 and AMD integrated graphics, both driving screens.
- Three screens: 2560x1440 main at 164 Hz, 1080x1920 portrait on its left, 1920x1080 on its right.
- D: has under 9 GB free, so build output stays on E:.
- Heavy builds have crashed this PC. One cargo process at a time, `-j 8`, targeted packages and tests
  only. Use a light profile for daily work, not full link-time optimisation.

## Open questions for Jeremy

- What the first skin should look like. Do not block on this: ship a plain starter skin, then let him
  shape it live, since that is the point of the engine.
- The final name, the licence, and whether it goes on GitHub.
