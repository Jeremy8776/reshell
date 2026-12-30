# Frosted glass

How `backdrop = "frost"` came about, on 30/12/2026: what other interfaces do, what Reshell did, and what it does now.
The pack [Frosted Glass](../packs/frosted-glass/readme.md) is made of it. How to use it is in the [guide](SKIN-SETTINGS.md).
How its ten skins move is in [FROST-MOTION.md](FROST-MOTION.md).

## What others do

The sources are about glass in interfaces. How real glass scatters light says little about whether a panel looks right.

| Source | What it teaches |
|---|---|
| [Apple, Materials](https://developer.apple.com/design/human-interface-guidelines/materials) | Glass blurs what is behind it and also evens its light. Clear glass on a bright picture needs a dark layer of 35%. |
| [Apple, Design for spatial user interfaces](https://developer.apple.com/videos/play/wwdc2023/10076/), 2023 | No solid colours on a window of glass. A darker piece sets a section apart. Light glass on light glass makes text hard to read. |
| [MacStories](https://www.macstories.net), its review of visionOS 26, page 7: the control panel | The closest to what we want: a clear slab, darker wells in it, a bright edge, white text. |
| Control Centre of iOS 18, in pictures of reviews | The colours of the wallpaper stay strong. The controls are dark and see-through. |
| [Microsoft, Acrylic](https://learn.microsoft.com/en-us/windows/apps/design/style/acrylic) | The order of the layers: blur, light, tint, grain. Do not lay acrylic on acrylic. Solid when transparency is off. |
| [The source of Acrylic in WinUI](https://github.com/microsoft/microsoft-ui-xaml) | A blur of 30, a grain of 2%. Since 2019 the colour comes from behind and the light from the tint. |
| [Josh Comeau, backdrop-filter](https://www.joshwcomeau.com/css/backdrop-filter/) | A blur alone looks muddy, so make the colours stronger. A bright edge gives the pane its thickness. |
| [kube.io, Liquid Glass](https://kube.io/blog/liquid-glass-css-svg/) | How bright the edge is depends on where the light comes from. An even white line looks like a border. |
| [Hyprland](https://wiki.hypr.land/Configuring/Basics/Variables/) and [Better Blur for KDE](https://github.com/xarblu/kwin-effects-better-blur-dx) | Desktops with much glass set the same four things: grain, contrast, light and strength of colour. |
| [Nielsen Norman Group](https://www.nngroup.com/articles/glassmorphism/) and [Figma](https://www.figma.com/resource-library/glassmorphism/) | Glass is for few, large panels, and the contrast of text comes first. |

Three things come back in all of them. The colour from behind has to survive. The light from behind has to be evened, or no text can be read
everywhere. And the edge has to catch light.

## What the pack did before

Version 1.2 was a blur below a ground that was 72% opaque, with white light and a white grain on top. So most of the colour from behind was
gone, what was left was mixed with white, and the edge was an even line. On any wallpaper it was a pale grey card.

A skin could not mend that. With a thinner ground the texts could not be read on every wallpaper, and a skin cannot reach what is behind it.

## What it is made of now

From behind to the front:

1. **What is behind the window, blurred.** Windows does that for us, and does not say how strongly. It is live, so moving wallpapers and other
   windows are in it.
2. **Stronger colours**, 3.6 times. The tint takes most of that away again.
3. **Evened light.** Behind a dark tint, white becomes 70% grey. Behind a pale one, black becomes 30% grey. The colours stay.
4. **The tint**: the `background` of the panel. It can be thin now, about 60% opaque.
5. **One fine line**: the `border` of the panel, one pixel, brighter at the top. Reshell adds nothing to it.

The parts lie on that. In the pack the cards are wells, darker than the glass around them, and white text is on all of it.

## Why text can always be read

- The light is evened last, right below the tint. Whatever is behind, the ground of a text stays between two known ends.
- `faint`, which looks for texts that are hard to read, counts with those ends in place of black and white.
- `crates/skin/tests/packs.rs` tries all ten skins with their own colours, the six themes of the pack and the ten for all skins.

## How it was checked

- `--render --wallpaper FILE` paints a skin on a real picture. The plain ground of `--render` says nothing about glass, because a blur of
  it is the same again. The blur there is ours, with a deviation of 30 pixels, so it is close to that of Windows and not the same.
- **The effects of Windows were measured** on a hidden desktop, with six known colours in place of what is behind the window. All were within
  3 of 255 of what `crates/reshell/src/frost.rs` says, and within 6 at pure black and white, where the grain of that time could only go one way. Before that, strong colours came out much too bright: the compositor hands
  values above 1 on from one effect to the next. So there is a step now that cuts them off (`kept` in `draw/frost.rs`).
- **Not seen:** Windows' own blur with all this on it. It is not in any picture that a program can take of a hidden desktop.

## Why the edge is only a line

Up to 30/12/2026 Reshell laid a light of its own into the edge, 10 pixels deep, strong at the upper left and at the lower right. It was made
less bright once, from 50% white to 35%. Then Jeremy asked for finer edges and "no refraction". Nothing was ever bent there, but a wide soft
band along the edge looks like the bevel of thick glass, where light is bent. So the band is gone, and the edge is the `border` of the skin: in the
pack `glint` at the top and `shade` at the bottom. A skin that wants a brighter edge gives its panel a brighter `border`.

## Why there is no grain

Up to 30/12/2026 a fine noise lay over the blur, as in Acrylic. Jeremy asked whether it is needed, because frosting is the blur. It is not: the article
of Josh Comeau has none, and on a dark, even panel ours looked like dirt. What a grain can do is hide steps in soft slopes of
colour. The colours are made 3.6 times stronger here, so if such steps ever show on a screen, a much weaker grain is the first thing to try.

## Known limits

- With "Transparency effects" off in Windows, the panel is solid, as with "blur".
- Joined bars share one sheet, so the blur goes over all of them (`merged.rs`). That was not measured, for the same reason as above:
  Windows' own blur is in no picture of a hidden desktop.
- Reshell 0.2.1 and older do not know `"frost"`, and say so.
