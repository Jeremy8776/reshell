# Vendored code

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

To update: fetch a new commit into a temporary folder, check that the copies here are still equal to the old commit, copy the three `src` folders and licence files
over, set the version in the three `Cargo.toml` files, and record the new commit above. Do not edit the copies in place.
