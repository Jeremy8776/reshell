# Making a release

1. Set `version` in `Cargo.toml`, let `cargo check` write it to `Cargo.lock`, and write `docs/releases/VERSION.md`. That becomes the text of the release.
   `python tools/base-changes.py LAST-TAG HEAD` lists what has changed in the default skins. Put it in, because people [build on them](BASES.md). Say it in words where a name is gone.
2. Merge that into `main` and wait until CI is green.
3. Put the tag on that commit and push it: `git tag vVERSION`, then `git push origin vVERSION`.
4. GitHub runs the tests, builds `reshell.exe`, packs it and makes a **draft** ([release.yml](../.github/workflows/release.yml)). Nobody but us sees a draft.
5. Look at the draft, download the ZIP file once, and press "Publish release". From then on people have it, so a mistake needs a new version.
   Each Reshell that may look for new versions tells its person within about a day. It leaves out drafts and whatever is marked as a pre-release.

Reshell reads the version out of the tag and makes the address of the page from it, so the tag has to be `v` and three numbers.

A tag that does not fit the version stops the build. To try out the workflow without a tag: Actions, Release, "Run workflow". It keeps the ZIP file with that run.

On this PC, after `cargo build --release --locked -p reshell`:

    python tools/make-release.py

It writes the same package to `target/package`. A program built here has the paths of this PC in it, so only the one from GitHub is for others.

## What is in the ZIP file

`reshell.exe`, the skins and themes that git knows, `restore-taskbar.cmd` with its script, a short README, our licences and those of all libraries.
There is no installer: Reshell runs from its folder and saves changes to skins there, so that folder has to be one that you may write to. The script extracts the package
elsewhere and lets the packed program check every packed skin.
