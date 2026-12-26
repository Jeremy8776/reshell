# Vendored code

`smooth-motion`, `smooth-shapes` and `smooth-compose` come from
https://github.com/fursonek/smooth at commit `54532c464760170e32c128003fa35e560bff170e` (v0.5.0),
folders `crates/motion`, `crates/shapes` and `crates/compose`.

- Licence: MIT or Apache-2.0, at our choice. Both licence files are kept in each folder.
- The `src` folders are unchanged copies. Only each `Cargo.toml` was rewritten, because the originals
  take their settings from Smooth's own workspace. `smooth-compose` lists only the `windows` features
  it uses.
- Smooth's `core`, `platform` and `shell` crates are GPL-3.0-only. Nothing here was copied or
  translated from them.

To update: fetch a new commit into a temporary folder, copy the three `src` folders and licence files
over, and record the new commit above. Do not edit the copies in place.
