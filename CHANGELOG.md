# Changelog

What is new in each version, for people who use Reshell and for people who make skins. The newest is at the top. Why something was built as it is stands in the [decisions](docs/DECISIONS.md).

An update replaces the skins that come with Reshell, but never your copies, your own skins or your settings. Every skin that worked in an older version goes on working.

## Unreleased

### New

- **Frosted glass.** `backdrop = "frost"` keeps the colours behind a panel strong, and evens their light so that text stays readable. [What it is made of](docs/FROST.md).
- **Frosted Glass, a pack** of ten skins and six themes. It does not come with Reshell itself: it is in [packs](packs/frosted-glass/readme.md).
- **Themes of a pack.** The page "Themes" has a group for each pack that brings some, and one click gives a whole pack one of them.
- **An icon for a pack:** `icon.png` beside `pack.toml`. Reshell 0.2.1 and older refuse a package with such an icon.
- **An icon for packages.** A `.reskin` file has a sign of its own in Windows, once "Open skins with a double-click" is on.
- **A picture of a skin on your wallpaper:** `--render` with `--wallpaper`.
- **For skin makers:** `heads` over the groups of a list of your own, and a grid whose parts share the room, with `columns = "fit"` and `align = "fill"`.
- **Documentation:** [everyday use](docs/GUIDE.md), [help](docs/HELP.md), [recipes](docs/RECIPES.md) and a page for people who come [from Rainmeter](docs/FROM-RAINMETER.md), all with a list of [contents](docs/README.md).

<!-- check after merge: the lines from here to the next heading are from the other branches of this round -->

- **A copy of a skin keeps up with the one that it came from.** [Bases](docs/BASES.md).
- **Three new skins:** `system`, `sound` and `news`.
- **Telling Reshell something from outside:** `reshell --do` and `--list`. [Commands](docs/COMMANDS.md).
- **Helpers:** programs of your own that hand data to a skin, after a yes. [Helpers](docs/HELPERS.md).
- **For skin makers:** graphs, SVG pictures, italic text, shadows and outlines of text, fonts in a package, sources for feeds, ping and the levels of the sound, and values for the uptime and the addresses of the computer.
- **For each skin:** its size, and letting clicks through it.
- **A safe start,** for when a skin brings Reshell down each time.
- **A proxy** between you and the internet.
- **Installing, updating and removing** has [a page of its own](docs/INSTALL.md).

### Changed

- **The island shows the newest notification.** One with buttons that you have not answered makes room after 15 seconds, and a number says that it waits.
- **Joined bars** are one sheet of glass, so nobody sees where they meet.
- **The control panel** takes the theme that most of your skins have.

## 0.2.1 (30/12/2026)

The first release. All of it is in [the text of the release](docs/releases/0.2.1.md):

- 24 skins, of which up to 12 can be on together, and ten themes.
- An editor with sliders and colour pickers for every skin, and layouts.
- A file window that can open in place of Windows Explorer, Alt+Tab with live pictures, and a Start panel for the Windows key. Each of them is off until you switch it on.
- Calendars and lists, by a sign-in with Google, an address or a file.
- Answers to programs and assistants on the island.
- Skins and packs as one `.reskin` file.

## 0.2.0 and 0.1.0

They were made to try out how a release is built, and were never published. All that was in them is in 0.2.1.
