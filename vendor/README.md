# Vendored code

## Smooth

`smooth-motion`, `smooth-shapes` and `smooth-compose` come from
https://github.com/fursonek/smooth at commit `f8599a83c7216d11eca02cb884f4af203839281f` (v0.6.0),
folders `crates/motion`, `crates/shapes` and `crates/compose`.

- Licence: MIT or Apache-2.0, at our choice. Both licence files are kept in each folder.
- The `src` folders are unchanged copies. Only each `Cargo.toml` was rewritten, because the originals
  take their settings from Smooth's own workspace. `smooth-compose` lists only the `windows` features
  it uses.
- Of what v0.6.0 brought we use `Shared::set_locale` (the typeface for Chinese, Japanese and Korean signs) and `Shared::cut`
  (texts that do not fit, for `--render`). `thumbs.rs`, now with recovery after a driver reset, is not used yet: Reshell
  shows no pictures of windows.
- Smooth's `core`, `platform` and `shell` crates are GPL-3.0-only. Nothing here was copied or
  translated from them.

To update Smooth: fetch a new commit into a temporary folder, check that the copies here are still equal to the old commit, copy the three `src` folders and licence files
over, set the version in the three `Cargo.toml` files, and record the new commit above. Do not edit the copies in place.

## Charge

`charge` has the part of https://github.com/matisseduffield/charge that asks mice, headsets and controllers how full they are, at commit
`590f64f2b176b3fe1e97ea826a140b37aad59f63` (v0.10.1).

- Licence: MIT, Copyright (c) 2026 Matisse Duffield. It is kept in the folder.
- The files in `src` and `tests` are unchanged copies, but for `src/lib.rs`: that one only names the files that are here, and nothing in it is written to the disk, so it needs no `serde`.
  `Cargo.toml` is ours, because the original also builds a window.
- Left out: everything about its own window, icon, settings and sounds, `settle.rs` and `using.rs`.
- `tests/questions.txt` is the list of all that is ever sent first to a device. Read what is different in it before an update.
- Its `seen::note` can write a file. We never call it.

To update: copy the same files over, and compare `src/lib.rs` by hand. Then `cargo test -p charge`.
