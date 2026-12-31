# Making a release

1. Set `version` in `Cargo.toml`, let `cargo check` write it to `Cargo.lock`, and write `docs/releases/VERSION.md`. That becomes the text of the release.
   `python tools/base-changes.py LAST-TAG HEAD` lists what has changed in the default skins. Put it in, because people [build on them](BASES.md). Say it in words where a name is gone.
2. Merge that into `main` and wait until CI is green.
3. Put the tag on that commit and push it: `git tag vVERSION`, then `git push origin vVERSION`.
4. GitHub runs the tests, builds `reshell.exe`, packs it, makes the installer, tries out installing, updating and removing, and makes a **draft** ([release.yml](../.github/workflows/release.yml)). Nobody but us sees a draft.
5. Look at the draft, download the ZIP file and the installer once, and press "Publish release". From then on people have it, so a mistake needs a new version.
   Each Reshell that may look for new versions tells its person within about a day. It leaves out drafts and whatever is marked as a pre-release.

Reshell reads the version out of the tag and makes the address of the page from it, so the tag has to be `v` and three numbers.

A tag that does not fit the version stops the build. To try out the workflow without a tag: Actions, Release, "Run workflow". It keeps the files with that run. Do this once before the first release with an installer, and read what the step "Try the installer out" says.

If releases are signed, each one waits for your yes at SignPath twice, see [signing](SIGNING.md).

On this PC, after `cargo build --release --locked -p reshell`:

    python tools/make-release.py

It writes the same package to `target/package`. The installer needs Inno Setup 6.7 and is made out of that ZIP file:

    python tools/make-installer.py --iscc "C:/path/to/ISCC.exe"

A program built here has the paths of this PC in it, so only the one from GitHub is for others.

## What a release has

| File | What |
|---|---|
| `reshell-VERSION-setup.exe` | The installer |
| `reshell-VERSION-windows-x64.zip` | The same files without one |
| `reshell-VERSION-windows-x64.zip.sha256`, `SHA256SUMS` | The number of the ZIP file, and those of both |

What each does for a person is in [install, update, remove](INSTALL.md). The AppId in `packaging/reshell.iss` must never change, or Windows takes the next version for another program.

A new thing that Reshell puts into the registry, or changes in Windows and leaves there, has to be taken back by `crates/reshell/src/setup/remove.rs` too. `tools/try-installer.py` checks what is left.

## winget

With `winget install Jeremy8776.Reshell` people can get it without a browser. It is not there yet. Nothing is submitted by itself, and it is worth waiting for a signature: winget lets virus scanners look at each installer, and an
unsigned one that nobody knows can be stopped there.

After a release is **published** (the address has to work):

1. Take the files `winget` from the run on GitHub, or write them here. `--file` is the installer that you downloaded from the release:

       python tools/make-winget.py --file reshell-VERSION-setup.exe

   They go to `target/winget/manifests/j/Jeremy8776/Reshell/VERSION`. If the release came out on another day than today, add `--date 2027-01-31`.
2. Check them: `winget validate --manifest FOLDER`. To try them, `winget settings --enable LocalManifestFiles` in a terminal with administrator rights, then `winget install --manifest FOLDER`.
3. Fork [microsoft/winget-pkgs](https://github.com/microsoft/winget-pkgs), put the folder `manifests/j/Jeremy8776/Reshell/VERSION` into it, and open a pull request with that one version. The first time, Microsoft asks you to accept
   its contributor agreement. Read it: only you can do that.
4. Their machines install it and a person looks at it. Answer there if they ask.

The name `Jeremy8776.Reshell` is for good, because whoever has installed it is updated by it.

## What is in the ZIP file

`reshell.exe`, the skins and themes that git knows, `restore-taskbar.cmd` with its script, a short README, our licences and those of all libraries.
`shipped.txt` has a mark of each file in `skins` and `themes`, by which Reshell knows what somebody has changed.
Reshell runs from its folder and saves changes to skins there, so that folder has to be one that you may write to. The script extracts the package
elsewhere and lets the packed program check every packed skin.
