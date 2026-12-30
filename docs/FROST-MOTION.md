# How the ten skins of Frosted Glass move

What the ten do when they open, change and meet the mouse, and why, on 30/12/2026. The glass itself is in [FROST.md](FROST.md), and every
setting that is used here is in the [guide](SKIN-SETTINGS.md).

Before, all ten moved with the same two springs. They looked alike, and they felt alike too. Now each has one word for how it moves, and the
word comes from what the skin is for.

## What others do

| Source | What it teaches | Where it is used |
|---|---|---|
| [Apple, Motion](https://developer.apple.com/design/human-interface-guidelines/motion) | Motion needs a purpose, and little of it where people come often. What came from below goes back down. | Every panel leaves the way it came |
| [Apple, Animate with springs](https://developer.apple.com/videos/play/wwdc2023/10158/), 2023 | A spring without a bounce is a good spring. A bounce is for what is playful or was thrown. | Search, Weather and Explorer do not bounce |
| [Microsoft, Fluent 2 motion](https://fluent2.microsoft.design/motion) | Large things take more time than small ones. In a row, one after the other, with short steps between. | The waves in Start, the tray and the calendar |
| [Google, MotionScheme](https://developer.android.com/reference/kotlin/androidx/compose/material3/MotionScheme) | One spring for place and shape, another for colour and opacity, which must not bounce. | Reshell does this for every skin, and each has a spring `calm` as well |
| [Nielsen Norman Group, duration](https://www.nngroup.com/articles/animation-duration/) | 100 ms for an answer, 200 to 300 ms for a larger change, 500 ms is a drag. Leaving is faster than coming. | Start and the island close with a quicker spring than they open with |
| [Emil Kowalski, You don't need animations](https://emilkowal.ski/ui/you-dont-need-animations) | What is opened a hundred times a day should hardly move. | Search is the fastest, Explorer the plainest |
| [Emil Kowalski, Great animations](https://emilkowal.ski/ui/great-animations) | It has to be possible to turn back in the middle, and springs can. | All |
| [Marcin Wichary, Three iOS 26 transitions](https://unsung.aresluna.org/three-ios-26-transitions/) | A whole control centre that stretches feels wrong. No animation is better than a bad one. | In Controls the glass opens and the cards keep their shape |
| [Motion, a stack of notifications](https://motion.dev/tutorials/react-notifications-stack) | A stack that spreads out shows that the things in it belong together. | New files in the dock are dealt like cards |

The dock follows the one of macOS, where each icon grows by how near the mouse is.

## What each does

| Skin | Word | Opens | Answers the mouse | Its springs |
|---|---|---|---|---|
| Dock | swells | New programs come up from below. New files are dealt like cards. | Icons grow by how near the mouse is, and their neighbours make room. A click makes one hop. | quick, a small bounce |
| Start | unfolds | Grows out of its button, the programs in a wave after it. The pages lie side by side. | The icon grows, its name stays. | medium, a little over the end |
| Search | unrolls | The field is there at once, the list rolls down from it. | The picked line steps forward. | the fastest, no bounce |
| Controls | opens like two doors | From the middle to both sides, each column with its half. | A card comes up. A slider gets thicker. A switch is round when it is on and square when it is off. | firm, hardly a bounce. What the hand holds gives a little. |
| Tray | pops | A flat box whose lid goes up, and the icons jump out. | An icon jumps up and grows. | the strongest bounce |
| Island | stretches | The shape first, what is in it a moment later. | Gives way under the finger. Louder is a larger sign. | soft when it grows, no bounce when it shrinks |
| Calendar | turns pages | The days come in from the side where the month lies, row by row. | The day under the mouse is larger, as under a glass. | medium, a page that settles |
| Weather | drifts | One day after the other comes out of the mist. | The sun turns, clouds move on. A day opens slowly and shows its sign large. | the slowest, no bounce |
| Notes | have weight | A new note falls onto the pile, one that goes drops off it. | A note tilts. The whole pad tilts while you drag it. | falls and rebounds |
| Explorer | goes in depth | A folder comes from the back, the one you leave passes by you. Menus roll down. | Directly, and little. | quick, no bounce |

## Rules that all ten keep

- **Colour and opacity never bounce.** Reshell takes the bounce out of them, whatever spring the part has.
- **No wave when a panel closes.** What came one after the other leaves together.
- **Large texts and icons are drawn large.** `scale` enlarges a finished picture, and that is blurred. So icons grow with `size` or `near`.
  A sign of the icon font jumps to a new `size`, so in the weather there are two that fade into each other.
- **A panel that shrinks does not swing,** or its edge would cut into what is in it.
- **Windows decides.** With "Animation effects" off in Windows Settings, everything is there at once, without any of this.

## How to see it without installing

`python docs/art/frosted.py FOLDER` makes a film and a sheet of frames for each skin, and one film with all ten. The frames are painted with
the springs of Reshell itself, over a picture (`--wall FILE` takes another one), with a made-up mouse and made-up windows and files. It opens
no window. `--skins dock,tray` makes only those. It needs `ffmpeg` and a Python with Pillow and NumPy.

What the film cannot show: the blur of Windows (its own is close, not the same), and how it feels under a real hand.
