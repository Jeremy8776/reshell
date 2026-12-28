# Making a release

1. Set `version` in `Cargo.toml`, let `cargo check` write it to `Cargo.lock`, and write `docs/releases/VERSION.md`. That becomes the text of the release.
2. Merge that into `main` and wait until CI is green.
3. Put the tag on that commit and push it: `git tag vVERSION`, then `git push origin vVERSION`.
4. GitHub runs the tests, builds `reshell.exe`, packs it and makes a **draft** ([release.yml](../.github/workflows/release.yml)). Nobody but us sees a draft.
5. Look at the draft, download the ZIP file once, and press "Publish release". From then on people have it, so a mistake needs a new version.

A tag that does not fit the version stops the build. To try out the workflow without a tag: Actions, Release, "Run workflow". It keeps the ZIP file with that run.

On this PC, after `cargo build --release --locked -p reshell`:

    python tools/make-release.py

It writes the same package to `target/package`. A program built here has the paths of this PC in it, so only the one from GitHub is for others.

## What is in the ZIP file

`reshell.exe`, the skins and themes that git knows, `restore-taskbar.cmd` with its script, a short README, our licences and those of all libraries.
There is no installer: Reshell runs from its folder and saves changes to skins there, so that folder has to be one that you may write to. The script extracts the package
elsewhere and lets the packed program check every packed skin.
