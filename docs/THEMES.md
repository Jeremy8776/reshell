# Settings and themes: a design

Step 8 of the [brief](../BRIEF.md): our own app for the everyday settings, links to Windows for the rest, and a switch that changes everything at once.
Written on 28/12/2026. The first four stages are built. Only the third changes something in Windows, the wallpaper, and only after a yes. Jeremy agreed to the first on 28/12/2026, and to the rest on the evening of that day, as it stands under [Answered](#answered).

## What is there already

- **Settings:** the `quick` skin has volume, brightness, network and Bluetooth, and a button to eight pages of Windows Settings. The control panel has Reshell's own.
- **Looks:** each skin has colours with names, and the skin editor changes them. Skins do not know about each other: to change five of them, you change five files.

## Themes

A theme is a set of colours, ready-made or saved, and a skin can bring themes of its own, see [the words we use](TERMS.md).
There is one for all skins, each pack can have another in place of it, and so can each skin. All three are built. Since 30/12/2026 all of them are on a page of their own in the control panel, as cards in their colours, and one click lays a theme over every skin that is on. The cards are in groups by what a click changes: one pack, all skins, or a single skin with a choice of its own. For writing one see the [guide](SKIN-SETTINGS.md#themes).

A theme is one small file that lies over the skins that are on. It names colours, and a wallpaper if it brings one. A font is for later:

```toml
name = "Paper"
wallpaper = "paper.jpg"

[colors]
paper = "#f6f4efd9"
ink = "#20242c"
```

- **A skin takes part by using the same names.** Of our 22 skins 20 say `paper` and `ink`, and most of them `quiet`, `raised` and `line`. The other two only draw a hint in their `accent`. A theme changes the colours that a skin has under such a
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
   **Built** on 28/12/2026: "Themes change the wallpaper" on the page "Themes" of the control panel, off by default. How it works is [below](#the-wallpaper).
   Tried by a script on the real desktop the same day, with three screens, one picture spread over them, and Wallpaper Engine running: nothing changes before the yes, Paper was on every screen
   after 0.6 s, and it stayed. The old picture, how it lay, and what Windows has written down about it were the same again after "Keep my own", and once more after quitting. Wallpaper Engine
   did not react in the 10 s that each step was watched at most. Not tried on the real desktop: a different picture on each screen, only a colour, and a restart or a crash in between.
4. **Light and dark for programs.** Windows documents no call for it. Others write two values in the registry and tell all windows. It can stop working with an update.
   So there is only a button to that page of Windows Settings. **Built** on 28/12/2026, in the control panel and as `"settings colors"` for skins.
   Themes of single skins came on 29/12/2026: in the folder `themes` of a skin or a pack, chosen on the page of the skin, and saved from the editor. Layouts remember them.
5. **Our own settings app**, a skin for sound, screens, network, power and notifications, with the buttons to Windows for all else. Only what Windows documents.
   **Built** on 28/12/2026 as the skin `controls`. It changes volume, brightness, Wi-Fi and Bluetooth. It only shows the output for sound, the screens and the power mode, because Windows documents
   no way for a program to choose the output or the power mode. The page of Windows for each is one click away.

## The wallpaper

- **What was there is written down first**, for each screen, in `wallpaper-before.toml` beside Reshell's settings: the file, how it lay, and that there was only a colour. A picture that Windows or
  another program writes over is copied too.
- **What could not be given back is not replaced.** That is a slide show, Windows Spotlight, and a picture whose file is gone. The control panel says so.
- **It comes back** with a theme that has none, when the person takes the yes back, and when Reshell quits. It stays over signing out, a restart and a crash, or the picture would change twice with
  every signing in. The next start goes on with it, or gives the old one back.
- **A wallpaper that somebody chooses meanwhile stays**, and counts as a no. One on a single screen stays as well, and the other screens still get theirs back.
- **Reshell gone for good?** Then the picture of the theme stays until you choose another one in Windows Settings, Personalisation, Background.
- **Programs that draw the desktop themselves**, such as Wallpaper Engine, lie over any wallpaper. The one of a theme is not seen while they run, and they may put their own back.
- The picture is a file in the folder of the theme, not behind a link, no larger than 64 MB, and Reshell has to be able to read it before Explorer gets it.
- The two pictures are drawn by `tools/make-wallpapers.py`.

## Answered

| Question | Answer |
|---|---|
| Is a theme a file that lies over the skins, or a set of skins that are switched on together? | The file first (28/12/2026). On 29/12/2026: a theme is colours only. A set of skins is a pack, and a skin can bring themes of its own, see [the words](TERMS.md). |
| May a theme change the wallpaper? | Yes, with a tick in the control panel, and the old one is given back (28/12/2026). |
| May it switch Windows between light and dark, by the registry? | Not at first. A button to that page of Windows Settings does it (28/12/2026). |
| What is in the settings app, apart from what `quick` has? | The output for sound, the screens, and power (28/12/2026). |
