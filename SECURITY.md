# Security

## Tell us in private

Have you found a way for somebody to do harm with Reshell? Please do not write it in a public issue. Use GitHub's own form, which only the people of this project can read:

**[Report a vulnerability](https://github.com/Jeremy8776/reshell/security/advisories/new)**

You need an account on GitHub. If the form is not there, open an ordinary issue that says only that you have something to report in private, and nothing about what it is.

A good report says what somebody could do with it, which version you have, and how to see it. A small skin or package that shows it helps most. You get an answer as soon as somebody has read it. This is a small project, so
that can take a few days. We tell you when it is mended, and name you in the notes of the release if you like.

## Which versions

Only the [newest release](https://github.com/Jeremy8776/reshell/releases/latest) is mended. There is no second line of older ones.

## What counts

People install skins of strangers. So the skin, the package and everything that comes from outside is what we do not trust. These are the promises, and a way around one of them is what we want to hear of:

| Promise | More |
|---|---|
| A skin does nothing with programs, files, the internet or the computer that the person has not allowed | [What a skin cannot do](docs/SKIN-SETTINGS.md#what-a-skin-cannot-do) |
| What a skin sees on the computer never leaves it | [Web](docs/SKIN-SETTINGS.md#web-from--web) |
| A script reaches nothing but what it is handed, and is stopped when it takes too long or too much | [Scripts](docs/SCRIPTS.md) |
| A package holds no programs, writes nowhere but in its own folder, and is installed switched off | [Pass on a skin](docs/SHARING.md) |
| Keys and addresses of calendars are encrypted, and no skin and no message shows them | [Connect anything](docs/CONNECTIONS.md) |
| Only the person can answer a question of Reshell's own. No skin and no script can | [Decisions](docs/DECISIONS.md) |
| The taskbar and the keys come back when Reshell ends in any way | [Hiding the taskbar](docs/TASKBAR-RECOVERY.md) |
| Files that Reshell reads from outside are limited in size and checked before they are used | |

**What does not count:** somebody who already runs programs as you, or who can write into the folder of Reshell. They need no hole in it. And that a virus scanner or SmartScreen warns, because Reshell is [not signed yet](docs/CODE-SIGNING-POLICY.md): please write an
[ordinary issue](https://github.com/Jeremy8776/reshell/issues/new/choose) about that.
