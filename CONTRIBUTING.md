# Contributing

Thank you for looking in here. There are many ways to help, and most of them need no Rust.

| You would like to | Do this |
|---|---|
| **Say that something is wrong** | [Open an issue](https://github.com/Jeremy8776/reshell/issues/new/choose). What a good one has in it is in [help](docs/HELP.md#report-a-problem) |
| **Report a security hole** | In private, please: [SECURITY.md](SECURITY.md) |
| **Ask for something** | An issue as well. Say what you want to make, not only which setting is missing |
| **Show a skin that you made** | [Pass on a skin](docs/SHARING.md). It stays yours, under the licence you choose |
| **Add a recipe or mend a page** | Change the file in `docs` and open a pull request. See [documentation](#documentation) |
| **Change the program** | Read on. For more than a small change, open an issue first, so that nobody builds something twice or in vain |

## Build it

You need Windows 11, [Rust](https://rustup.rs) and Microsoft's C++ build tools. The two commands that install them are in the [README](README.md#start), under "Build it yourself". Then:

```powershell
cargo run -p reshell -- --panel
```

**One cargo at a time.** A build of everything uses a lot of memory, and two at once can bring down a computer. On a small one hold it back with `-j 8` or less, and build and test only the package that you work on:

```powershell
cargo test --locked -j 8 -p reshell-skin
```

**Try it beside your own Reshell,** with settings of its own:

```powershell
$env:RESHELL_HOME = "$env:TEMP\reshell-try"
cargo run -p reshell -- dock
```

[Working on Reshell](START%20HERE.md) has more commands, and lists the design of each part. Which crate does what is at the end of the [README](README.md#more).

## Before you open a pull request

GitHub runs these too. Put the packages that you touched in place of `reshell-skin`:

```powershell
cargo fmt -p reshell-skin
cargo clippy --locked -p reshell-skin --all-targets -- -D warnings
cargo test --locked -p reshell-skin
```

And when you changed a page, a skin or a setting:

```powershell
python tools/check-docs.py
python tools/check-recipes.py target\debug\reshell.exe
```

- Do not run `cargo fmt` on everything: the crates in `vendor` are unchanged copies and have to stay that way.
- The tests never touch your real taskbar. They use a stand-in.
- Say in the pull request what you ran, what you tried by hand, and what you could not try. "Not tried with two screens" is a good sentence.
- One change for each pull request.

## How the code is written

- **Small modules.** A file has about 500 lines at most, and never more than 700. When it gets near that, it does too much.
- **A comment at the top** says what the module is for and what always has to be true. Comments say why, not what.
- **Plain names and plain messages.** Messages are short sentences in UK English, and say what the person can do.
- **Tests stand beside the code,** with names that are sentences: `the_days_until_something_are_counted`.
- **Reuse what is there.** First this code, then Windows and the standard library, then a library that we have already. A new library needs a good reason, and a licence that fits.
- **A mistake in a file breaks nothing.** The last good version stays, and a message names the line.
- **Old files go on working.** Skins, settings and packages of an older version are read as before.
- **Doing nothing costs nothing.** No timer, no polling and no drawing while nothing changes. If there is no other way, say so in a comment, with how much it costs.
- **If a feature needs its look written in Rust, the engine is missing something.** The program offers data and actions, and the skin decides how they look.

A decision that somebody will ask about later goes into [the decisions](docs/DECISIONS.md), with the reason.

## Documentation

- Simple English, short sentences, UK spelling, an example wherever one helps. No em dashes.
- Check what you write against the code, and say it when something is not tried.
- Every setting is in [skin settings](docs/SKIN-SETTINGS.md). A test fails when one is missing there.
- A whole skin in a page begins with `format = 2`. `tools/check-recipes.py` runs each of them, and its script is the next block marked `lua`.
- A new page in `docs` gets a line in `docs/SUMMARY.md`, which makes [the site](docs/README.md#the-site), and in `docs/README.md`.
- Something new for people who use Reshell gets a line in the [changelog](CHANGELOG.md), below "Unreleased".

## What will not be accepted

These are not a matter of taste. They are what people rely on when they install Reshell:

- **Code that is put into other programs,** or that changes files of Windows. It breaks with updates, and the cheat protection of games can ban people for it.
- **Programs that come along,** as an `.exe` or a DLL, in the repository or in a package of skins.
- **Telemetry,** counting, or anything that goes online without a yes of the person.
- **A way for a skin to send off what it sees,** or to do something without asking.
- **A state of Windows that Windows itself cannot undo.** What Reshell hides has to come back when Reshell is gone.
- **Code under the GPL,** also when it is translated into Rust. Ideas are free. Text and code are not. Parts under MIT or Apache-2.0 are fine, with their licence and where they come from.

## Licence

Reshell is under MIT or Apache-2.0, at the choice of whoever uses it. What you contribute is under both as well, without any further terms. You keep your copyright, and there is nothing to sign.
