# Keep a skin up to date with its base

Most skins begin as a copy of another one. The skin that yours was made from is its **base**. When the base gets better, Reshell shows you what is
new and takes it over when you say so. What you have changed stays.

- [How a copy follows its base](#how-a-copy-follows-its-base)
- [See what is new, and take it over](#see-what-is-new-and-take-it-over)
- [What an update does](#what-an-update-does)
- [When both have changed the same](#when-both-have-changed-the-same)
- [Raise the version and pass it on](#raise-the-version-and-pass-it-on)
- [A whole pack](#a-whole-pack)
- [A skin that you have already](#a-skin-that-you-have-already)
- [When something is in the way](#when-something-is-in-the-way)
- [What we promise about the default skins](#what-we-promise-about-the-default-skins)

## How a copy follows its base

"Make a copy" on the page of a skin puts a folder `base` into the copy:

```
skins/dock-mine/skin.toml           yours. Change it as you like
skins/dock-mine/base/base.toml      which skin it was made from, and with which version of Reshell
skins/dock-mine/base/skin.toml      the base as it was then
```

- With it Reshell can tell what the base has changed since from what you have changed.
- It has no effect on how your skin looks, and it is not in the list of skins. It never goes into a package.
- Do not change anything in it. Put it under version control together with your skin.
- Of pictures it keeps only a mark, not the file.
- **Skins of the pack "Default" and of any other pack can be a base.** One of your own cannot.
- **A copy of a copy follows the same base as the first copy.** So `dock-mine-2` follows `dock`, not `dock-mine`.

To follow nothing any more, delete the folder `base`.

## See what is new, and take it over

**In the control panel:** when the base has changed, the page of your skin has a line "Its base" with two buttons. "See what is new" shows every place that
changes, and every place where you and the base have changed the same. Below that are "Update" and "Not now". "Not now" keeps quiet until the base changes again.
You find the way back under "For makers of skins".

**In a terminal:**

```
reshell --base dock-mine              what is new, and where it collides. Changes nothing
reshell --base dock-mine --update     take it over
reshell --base packs/my-pack          the same for every skin in a folder
```

Exit codes, for scripts:

| Code | Means |
|---|---|
| 0 | Up to date, or the update has worked |
| 2 | There is something new |
| 1 | A fault: something is in the way, or the skin follows no base. The text says what |

Nothing changes by itself. An update of Reshell brings new default skins, but your copy stays as it is until you say so.

## What an update does

It compares three versions: the base as it was, the base of today, and yours.

| The base | You | What you get |
|---|---|---|
| Has changed it | Have not | What the base has |
| Has not | Have changed it | What you have |
| Has changed it | Have changed the same place | What you have, and Reshell tells you |
| Has a new file | Have none of that name | The new file |
| Has deleted a file | Have not changed it | It goes, unless your skin still uses it |

- Your comments, empty lines and line endings stay as they are.
- Before anything is written, Reshell reads the result as it reads any skin, with its scripts. If it has a mistake, nothing is written, and you are told what is wrong.
- Then all files are written, or none.
- **Your old files are kept** in the folder `replaced`, in Reshell's own folder. The message says exactly where. To go back, copy them over your skin.
- A skin that is on shows the new version at once. Nothing has to be started again.
- It gives no permission. If the new version wants something that your skin did not want before, the page says so, and Reshell asks you as it does for every skin.

## When both have changed the same

Yours stays. The places are in `base/conflicts.txt`:

```
skin.toml, line 12, in [part.clock]
  The base had:
    text_size = 13
  The base has:
    text_size = 14
  Yours, which stays:
    text_size = 18
```

1. Look at each place. Often yours is what you want, and there is nothing to do.
2. If you like what the base has, change that line in your skin by hand.
3. Delete `base/conflicts.txt` when you are done. The next update writes a new one.

The next update does not ask about these places again, unless the base changes them once more.

**Then look at your skin.** Reshell finds mistakes, but it cannot see whether two good changes look good together. A picture of all states helps:

```
reshell --check dock-mine
reshell --render dock-mine --open
```

"Live values" on the page of the skin, under "For makers of skins", shows what the skin reads while it runs, and what its scripts print.

## Raise the version and pass it on

1. Update from the base, solve what collides, and look at the result.
2. Raise `version` in `pack.toml`. The last number for something small, the one in the middle for something new.
3. Take a new `preview.png` if it looks different.
4. Say in your notes what is new. If somebody else made the base, name them, and keep to its licence.
5. `reshell --pack dock-mine` makes the new package. The folder `base` stays out of it.

Who has your skin opens the new package and clicks "Update", see [update a skin](SHARING.md#update-a-skin). They follow you, not your base.

## A whole pack

Each skin of a pack has a base of its own, or none.

```
reshell --base packs/my-pack             all of its skins, one after the other
reshell --base packs/my-pack --update    take over all that is new
```

- The exit code is the one that matters most: a fault first, then something new.
- A skin that follows nothing is named and left alone.
- One skin with a fault does not keep the others from getting their update.
- One skin alone: `reshell --base packs/my-pack/dock`.

A pack has one version for all its skins, so raise it once.

## A skin that you have already

A copy from before Reshell knew about bases has no folder `base`. Tell it once what to follow:

```
reshell --base my-old-dock --on dock
```

From then on it follows `dock`, **as `dock` is today**. What was different between the two before counts as yours, because nobody knows who had changed it. So do
this before you update Reshell, not after it. It changes nothing but the folder `base`.

The same command chooses another base, for example when yours has a new name.

## When something is in the way

Reshell says what it is and changes nothing.

| What it says | What to do |
|---|---|
| The base is not there | It was deleted, or it has a new name, or the pack is not installed. Install it, or choose another with `--on` |
| The folder `base` is damaged | A file in it is missing or was changed. Get it back from version control, or start again with `--on` |
| This skin has mistakes itself | Put those right first. `--check` names them |
| Your changes and those of the base do not go together | The message names the lines. Change your skin there and update again. Or take over by hand what you want, and say so with `--on` |
| A file was changed in the meantime | You or an editor saved the skin just now. Look again, then update |

## What we promise about the default skins

People build on them, so:

- **The names of panels, parts, states and colours stay where that is possible.** We do not rename them only because another name is nicer.
- **The notes of each release name every default skin that has changed**, and every name that is gone. They come from `tools/base-changes.py`.
- **When a default skin goes away or gets another name**, the notes say so, and what to follow in its place.
- **A copy never changes unseen.** There is no setting with which a skin takes a live part of another one. [Why](DECISIONS.md#following-a-base).

You can do the same for people who build on your pack: `python tools/base-changes.py v1.0 v1.1 packs/my-pack`.
