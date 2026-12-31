# Translate the control panel

The control panel is there in English and in German. This page is for people who want to add a language, or put a text right.
You need a text editor and no programming: a language is one file with texts, and you see each change while Reshell runs.

**No native speaker has checked the German yet.** If you find something odd, please say so, or send a better text.

## Which language counts

"Language" is near the end of the settings in the control panel. "As in Windows" takes the display language of Windows, and English when nobody has made that one.
In `settings.toml` it is one line, with the name of the file of the language:

```toml
language = "de"
```

Without the line it is as in Windows. `"en"` is always English. A change shows at once, also in a panel that is open.

## What is translated

Everything that the control panel shows: its pages, the skin editor, the question what a skin wants to do, and the sentences of other parts that end up there, such as why a package cannot be used.

These stay in English:

- Questions, menus, notices and message boxes, the window about new versions, the installer and the command line.
- This documentation, and the skins that come with Reshell. A skin has its own words.
- Names: of skins, packs, themes, panels, states and files, and the words that somebody types in a file, such as `center` in the skin editor.
- What is said about a mistake in a file that somebody writes by hand: a skin, a theme, a service or a helper. It uses the words of the file.
- What Windows, a script, a server or a program of yours says. That comes as it is.

## A new language

1. Copy [de.toml](../crates/reshell/languages/de.toml) into the folder `%LOCALAPPDATA%\Reshell\languages`. Make that folder if it is not there.
2. Give the file the short name of your language, such as `fr.toml`, or `pt-br.toml` for Portuguese as in Brazil. Letters, digits and `-` are allowed.
3. Write the name of the language in its first line: `name = "Français"`.
4. Open the settings in the control panel and click it.
5. Translate, save, and click anywhere in the panel. The new texts are there.

You need not do all of it at once. A text that your file does not have is shown in English, so delete the German ones that you have not reached yet.

To put one text of the German right, make a `de.toml` in the same folder with only that text. The rest comes from Reshell.

```toml
[texts]
"Home" = "Start"
```

## What is in the file

Left is the English, exactly as Reshell has it, and right is your text.

```toml
name = "Français"
decimal = ","

[texts]
"{keys} opens it" = "{keys} l'ouvre"
"1 skin" = "1 skin"
"{n} skins" = "{n} skins"
```

| Part | What is in it |
|---|---|
| `name` | What the language calls itself. It is the button in the settings |
| `decimal` | What stands in a number in place of the point. Leave it out if it is a point |
| `[texts]` | The texts of the panel |
| `[editor]` | What the skin editor calls settings, colours and parts |
| `[keys]` | What is printed on a keyboard, such as `Ctrl` and `Strg` |
| `[sentences]` | Sentences that other parts of Reshell have made already |

**A name in brackets is a place for a value.** `{n}` can be a number and `{name}` the name of a skin. Each of them has to be there again, in any order, and none may be new.
Do not translate the names themselves.

**In `[sentences]` three names mean more.** `{why}` and `{what}` hold another sentence of this part, which is translated by itself, or several things from it such as "tasks and notes".
`{keys}` holds keys. All other places are shown as they are. A full stop at the end does not matter there.

**One and many** are two texts: `1 skin` and `{n} skins`. A language with more forms than two has to find words that fit every number, such as "skins: {n}".

**Short is good.** The window can be made small. Buttons and names that stand in a row should not be much longer than the English.

## Look for mistakes

```
.\reshell.exe --check "$env:LOCALAPPDATA\Reshell\languages\fr.toml"
```

It names each line that cannot be used and why, each text that this Reshell does not have, and says how many are still missing. The exit code is 1 when something is wrong. It takes any `.toml` file that lies in a folder called `languages`.

An entry with a mistake is left out, and the English is shown in its place. So a file with a language cannot break the panel, show another value than the English, or do anything at all: it is only text.

A new version of Reshell can have new texts and other ones. Run the check again after an update.

## Pass it on

Send your file with a pull request, as `crates/reshell/languages/fr.toml`, and it can come with Reshell. It needs one more line, in `OURS` in [words/mod.rs](../crates/reshell/src/words/mod.rs).

For German a [test](../crates/reshell/src/words/tests.rs) fails when a text is missing, when nothing uses one, or when one has other places. So who changes a text of the panel changes `de.toml` with it.
Other tests go through all pages in German and see that everything can be reached in the smallest window.
