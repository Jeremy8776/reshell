# Settings and themes: a design

Step 8 of the [brief](../BRIEF.md): our own app for the everyday settings, links to Windows for the rest, and a switch that changes everything at once.
Written on 28/12/2026. The first two stages are built, and neither changes anything in Windows. Jeremy agreed to the first on 28/12/2026. The rest is not agreed yet.

## What is there already

- **Settings:** the `quick` skin has volume, brightness, network and Bluetooth, and a button to eight pages of Windows Settings. The control panel has Reshell's own.
- **Looks:** each skin has colours with names, and the skin editor changes them. Skins do not know about each other: to change five of them, you change five files.

## Themes

A theme is one small file that lies over the skins that are on. It names colours. A font, a wallpaper and light or dark, as here, are for later:

```text
name = "Paper"
base = "light"
wallpaper = "paper.jpg"

[colors]
paper = "#f6f4efd9"
ink = "#20242c"
```

- **A skin takes part by using the same names.** Of our 18 skins 16 say `paper` and `ink`, and most of them `quiet`, `raised` and `line`. The other two only draw a hint in their `accent`. A theme changes the colours that a skin has under such a
  name, and adds none. A name that only one skin has stays as it is.
- **The files of the skins stay as they are.** The theme lies over them while Reshell reads them. Switching it off brings back what the skin says.
- **Everything changes in one movement**: each part goes to its new colour with its own `move`.
- **A theme is data only.** No scripts, no permissions, and pictures only from its own folder.

## Stages

1. **A theme for the colours of all skins**, chosen in the control panel, with two examples. Changes nothing in Windows.
   **Built** on 28/12/2026. How to write one is in the [guide](SKIN-SETTINGS.md#themes), what was decided on the way in the [decisions](DECISIONS.md#themes).
2. **Follow Windows:** `{system.accent}` and `when."system.light"` for skins, read from `UISettings`, which Windows documents. Reads only.
   **Built** on 28/12/2026. What a skin shows is the same as what Windows has. A change of the colours in Windows while Reshell runs is not tried: that needs a change of Windows' settings.
3. **The wallpaper**, by `IDesktopWallpaper`, which is documented. The one from before is kept and given back.
4. **Light and dark for programs.** Windows documents no call for it. Others write two values in the registry and tell all windows. It can stop working with an update.
5. **Our own settings app**, a skin for sound, screens, network, power and notifications, with the buttons to Windows for all else. Only what Windows documents.

## Questions for Jeremy

| Question | Advice |
|---|---|
| May a theme change the wallpaper? | Yes, with a tick in the control panel, and the old one is given back. |
| May it switch Windows between light and dark, by the registry? | Not at first. A button to that page of Windows Settings does it. |
| What is in the settings app that you use daily, apart from what `quick` has? | Yours to say. My guess: the output for sound, the screens, and power. |

## Answered

| Question | Answer |
|---|---|
| Is a theme a file that lies over the skins, or a set of skins that are switched on together? | The file first (28/12/2026). A set of skins can be a second kind of theme later, and a theme can name one. |
