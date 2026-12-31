# Reshell: the documentation

Reshell is a desktop for Windows 11 made of text files. Choose what you want to do.

## Use it

| Page | What is in it |
|---|---|
| [Install, update, remove](INSTALL.md) | From the ZIP file to the first start, a new version, and taking it away again <!-- check after merge --> |
| [Everyday use](GUIDE.md) | The control panel, skins, bars, themes, layouts, and Reshell in place of parts of Windows |
| [Help](HELP.md) | When something is not as you expect, and questions that people ask |
| [Connect anything](CONNECTIONS.md) | Your calendars, tasks and notes in every skin |
| [Answer programs](ASK.md) | A program asks, and you press a button on the island |

**Taskbar gone? Press Ctrl and Esc.** For good: double-click `restore-taskbar.cmd`. [All the ways](TASKBAR-RECOVERY.md#get-it-back-now).

## Make a skin

| Page | What is in it |
|---|---|
| [Your first widget](FIRST-WIDGET.md) | From an empty file to a widget of your own, in four small steps |
| [Recipes](RECIPES.md) | Small whole skins to copy |
| [From Rainmeter](FROM-RAINMETER.md) | What each measure, meter and bang is called here |
| [Skin settings](SKIN-SETTINGS.md) | The reference: every setting, with defaults and limits |
| [Scripts](SCRIPTS.md) | What a script can do and what it cannot |
| [Frosted glass](FROST.md) | A real glass for your panels |
| [Bases](BASES.md) | Your copy keeps up with the skin that it came from <!-- check after merge --> |
| [Pass on a skin](SHARING.md) | One file for other people |
| [Words](TERMS.md) | Widget, shell, skin and theme |

## Reshell and other programs

| Page | What is in it |
|---|---|
| [Commands](COMMANDS.md) | Tell a running Reshell something from outside <!-- check after merge --> |
| [Helpers](HELPERS.md) | A program of your own hands data to a skin <!-- check after merge --> |
| [Services](SERVICES.md) | Describe a service with a sign-in |

## How it is built

[Working on Reshell](../START%20HERE.md) lists all the designs. The rules for changes are in [CONTRIBUTING.md](../CONTRIBUTING.md), what is new in the [changelog](../CHANGELOG.md),
and what was tried in [what is tested](TESTED.md).

## The site

These pages are Markdown files in the folder `docs`. They read well on GitHub, and the same files become a site with a search, made by [mdBook](https://rust-lang.github.io/mdBook/):

- `docs/SUMMARY.md` is its contents. Each page in this folder has to be in there, and `python tools/check-docs.py` says when one is not.
- `book.toml` has its settings. `tools/site-links.py` turns links to files outside of this folder into links to GitHub, so that each link works in both places.
- `.github/workflows/docs.yml` builds it for each pull request. It is put online only when somebody starts that workflow by hand on `main`.
- To see it on your computer, with mdBook and Python installed: `mdbook serve`.
