# Pass on a skin, and install one

A skin travels as a **package**: one file whose name ends in `.reskin`. You make it in the control panel, send it to anybody or put it on
any website, and they open it in theirs. There is no shop, no account and nobody in between.

- [Install a package](#install-a-package)
- [Open packages with a double-click](#open-packages-with-a-double-click)
- [Update a skin](#update-a-skin)
- [Make a package](#make-a-package)
- [Submit it](#submit-it)
- [Check a package](#check-a-package)
- [What may be in it](#what-may-be-in-it)
- [What is not there yet](#what-is-not-there-yet)

## Install a package

1. Download the `.reskin` file.
2. Open the control panel, click "Add skins" at the bottom left, then "Choose a package...".
3. Look at what it is. You see its name, author, version and licence, a picture of each skin, and what each one will ask for. Nothing is installed yet.
4. Click "Install", or "Not now".

The new skins are in the list on the left, **switched off**. Switch one on to use it. If it wants to start a program, see your files or go online,
Reshell asks you then, as it does for every skin.

To be rid of it: switch its skins off, then delete its folder. "Open the skins folder" on the same page shows where it is.

**What keeps you safe**

- The whole package is looked at before anything is written. If one thing in it is wrong, nothing is installed, and you are told what it was.
- "Install" always makes a new folder. A skin that you have is not touched. The second `neon` is called `neon-2`. Only "Update" replaces one, and you see before what it does.
- An answer that you gave to another skin does not count for it, even if that one had the same name and you deleted it.
- There can be no programs in it, only what [a skin is made of](#what-may-be-in-it).

The name, the pictures and the words about a skin are from whoever made it, and nobody has checked them. What it will ask for is different: Reshell
works that out from the skin itself. When in doubt, answer "Do not allow". The skin then runs without it.

## Open packages with a double-click

In "Settings" of the control panel, switch on **"Open skins with a double-click"**. It is off at first, because it changes something in Windows.

- A double-click on a `.reskin` file then shows the package in "Add skins", as above. Nothing is installed before you click "Install".
- The files also get an icon of their own in Windows: ours, with a green plus. In a file window of Reshell they always have it.
- If Reshell is not running, it starts, with the skins that were on the last time.
- It is only for your own account on this computer. Switch it off and everything is as before, also if another program had these files.
- If you choose another program for `.reskin` files in Windows, Windows goes by that. Only there can you change it again.
- If you move the folder of Reshell, start it once by hand and it puts this right.

In a terminal, `.\reshell.exe Neon_1.0.reskin` does the same, without the switch.

## Update a skin

Open the package with the new version in the same way. If you installed an older one with "Add skins", the page says so, and has two buttons:

| Button | What happens |
|---|---|
| Update | The new version takes the place of the old one |
| Install beside it | You have both. The new one is off, and asks for everything again |

**After an update**

- The skin stays on or off, where you put it. What you filled in and allowed stays too. It only asks for what is new, and the page tells you what that is.
- A theme that you saved for the skin stays, and so does everything else that you put into its folder.
- If you changed files of the skin, the page names them before you click. The new version does not have your changes, so the old files are kept. The page says where: in `%LOCALAPPDATA%\Reshell\replaced`.
- If the update cannot be finished, the old version is put back.

Reshell takes two packages for the same skin when their name and author are the same. Anybody can type a name, so get an update from where you got the skin.
A skin that you made yourself, or copied into the folder by hand, is never offered for an update.

**If you make skins:** a copy of another skin can take over what that one has got since. See [keep a skin up to date with its base](BASES.md).

## Make a package

1. Open the page of your skin in the control panel. At the bottom, open "For makers of skins" and click "Make a package...".
2. If the skin is in a pack, choose "Only this skin" or "The whole pack".
3. Fill in the four fields:

| Field | What to write |
|---|---|
| Name | What people will call it |
| Made by | Your name, or the one you go by |
| Version | `1.0` for the first. Give each new one a higher number |
| Licence | What others may do with it. `MIT`: use it and change it, as long as they name you. `CC BY 4.0`: much the same, made for art |

4. Click "Save the package..." and choose where. The file is called something like `Neon_1.0.reskin`.

What you typed is kept in the `pack.toml` of the folder, so next time you only change the version. A skin without a `preview.png` gets a picture painted, with made-up
windows and nothing of yours. A pack takes its [icon](SKIN-SETTINGS.md) along, if there is an `icon.png` beside its `pack.toml`. Files that no skin needs, such as a drawing in `.psd`, stay out, and you are told which.

**Before you pass it on**

- What you filled in on the page of the skin, such as your town or a key, is not in the package. What you wrote into the skin file itself is. Look for names, addresses and
  the paths of your own folders.
- Use only pictures and code that you may pass on. Name their makers in a `credits.txt` beside the skin.
- **A font needs the right to pass it on.** You may use many fonts on your computer and still not give them away, and that goes for those of Windows and of most programs. Fonts under the
  SIL Open Font License are fine: put their `OFL.txt` beside them.
- A font in the folder `fonts` of a pack goes with the whole pack only. To pass on one skin of it alone, put the font beside that skin first, or use "Make a copy", which does so.
- If you changed a skin that somebody else made, keep their name and follow their licence.

**In a terminal** it is one line. The folder needs a `pack.toml` first:

```toml
name = "Neon"
author = "Ann"
version = "1.0"
licence = "MIT"
```

```powershell
.\reshell.exe --pack neon
```

`neon` is a folder in `skins`: one skin, or a pack with several. A second name says where the file goes: `--pack neon D:\out\Neon.reskin`.

## Submit it

There is no gallery of our own. Rainmeter works the same way: its makers pass on one file, and people find it in forums and on art sites. So put yours where people are:
a forum about desktops, Reddit, Discord, DeviantArt, or a release in a repository of your own on GitHub.

1. Make the package, as above.
2. Check it: `.\reshell.exe --check Neon_1.0.reskin`. It has to end without a mistake. The list that it prints is what people will be asked.
3. Install it yourself with "Add skins". That is what everybody else will see.
4. Post the `.reskin` file with a picture and these lines:

```text
Neon 1.0, a skin for Reshell
What it does: a clock and a dock in neon colours.
It will ask to: start the programs that you click.
Licence: MIT
Install: control panel, "Add skins", "Choose a package...".
```

For a new version, raise the number, make the package again and post it in the same place. Keep the name and the author as they are, or people cannot [update](#update-a-skin).

## Check a package

```powershell
.\reshell.exe --check Neon_1.0.reskin
```

It does the same checks as "Add skins" and installs nothing. In a terminal you see who made it, each skin, and what each will ask for. If something is wrong, it says
what, and the exit code is 1. So somebody who collects skins on a website or in a repository can check each one that comes in by itself, with this one line.

This finds packages that are broken or that try to get out of their folder. It cannot say whether a skin is good, or whether its author may pass it on. That still needs a person.

## What may be in it

A package is a ZIP file. It has one skin:

```text
Neon_1.0.reskin
  pack.toml            name, author, version, licence
  skin.toml            the skin
  preview.png          its picture, 640 by 400 for the best fit
  sample.json          made-up answers of the web, for that picture
  dock.luau            scripts
  glow.png             pictures: .png, .jpg, .jpeg
  Neon.ttf             fonts: .ttf, .otf
  readme.txt           also licence, license, credits and OFL, as .txt, .md or without an ending
  heart.svg            drawings, which are checked for scripts, links and more
  themes/ice/theme.toml, and pictures beside it
```

Or a pack, with a folder for each skin, and themes and fonts for all of them:

```text
Neon_1.0.reskin
  pack.toml
  icon.png             the icon of the pack, square, 256 by 256 for the best fit
  readme.txt
  clock/skin.toml ...
  dock/skin.toml ...
  themes/ice/theme.toml ...
  fonts/Neon.ttf ...   and the licence of the fonts
```

Anything else makes Reshell refuse the package. There are limits too:

| | At most |
|---|---|
| Files, with folders | 600 |
| All of it, unpacked | 64 MB |
| One picture | 16 MB |
| One font | 16 MB |
| One drawing, `.svg` | 1 MB |
| One other file | 256 KB |
| Skins | 50 |
| One name | 80 letters |

`pack.toml` has the four lines from above. Reshell adds two when it makes the package: `format`, the number of this format, and `reshell`, the version it was made with. An older Reshell
says that it is too old, and does not guess.

Reshell 0.2.1 and older do not know the icon of a pack, fonts or drawings (`.svg`). They refuse a package that has one of them, and name the file as something that no skin needs.
Say so where you post a skin that has one.

A font is more than its name: Reshell looks at how the file begins and at its table of contents before it takes the package. Such a [font](SKIN-SETTINGS.md#fonts-that-a-skin-brings)
is only for the skins of the package, and nothing is installed in Windows. The page of the package says which fonts it brings, and `--check` also names those that a skin uses and the package does not have.

A package made with another ZIP program works as well, if it keeps to all of this and is neither encrypted nor split.

## What is not there yet

- **Your changes do not move into a new version.** They are kept, and you put them in again by hand.
- **Nobody looks for new versions of a skin.** You get the new package yourself.
- **Nobody signs a package.** The name of its author is what they typed.
