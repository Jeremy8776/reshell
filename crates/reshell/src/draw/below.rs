//! What lies behind the letters of a text: its shadow and its outline. Each is a stencil with a colour of its own, as
//! the letters are, so both glide without being painted again.
//!
//! Only a text that has one of them ever gets this, and the letters themselves know nothing of it. It is larger than its
//! part, so nothing of it is cut off there.
use super::Way;
use super::drive::{C, Numbers, tone};
use super::{Ctx, art};
use crate::fonts;
use reshell_skin::{Art, Look, Node, Text};
use smooth_compose::Layer;
use smooth_shapes::color::Color;
use windows::UI::Composition::*;
use windows::core::*;
use windows_numerics::{Vector2, Vector3};

struct Tone {
    layer: Layer,
    mask: CompositionMaskBrush,
    nums: Numbers,
}

pub struct Below {
    pub visual: ContainerVisual,
    /// From back to front: the shadow and the outline.
    tones: [Option<Tone>; 2],
    /// What was painted last, and for a box of which size and sharpness.
    painted: Option<(Text, (f32, f32), f32)>,
}

fn colours(l: &Look) -> [Color; 2] {
    [l.shade, l.rim]
}

/// A text that has something behind it now.
fn wanted(n: &Node) -> Option<&Text> {
    match &n.art {
        Art::Text(t) if t.shadow.is_some() || t.outline.is_some() => Some(t),
        _ => None,
    }
}

impl Below {
    /// Bring what is behind this text up to date. Gives true when there is something new to put in place.
    pub fn show(
        slot: &mut Option<Below>,
        old: Option<&Node>,
        n: &Node,
        nums: &Numbers,
        way: Way,
        c: &Ctx,
    ) -> Result<bool> {
        let Some(text) = wanted(n) else {
            // What is still there fades. What it was painted from is no longer true.
            slot.iter_mut().for_each(|b| b.painted = None);
            return Ok(slot.take_if(|_| !matches!(n.art, Art::Text(_))).is_some());
        };
        let fresh = slot.is_none();
        if fresh {
            let visual = c.gfx.compositor.CreateContainerVisual()?;
            *slot = Some(Below { visual, tones: [None, None], painted: None });
        }
        let Some(b) = slot else { return Ok(false) };
        for (i, there) in [text.shadow.is_some(), text.outline.is_some()].into_iter().enumerate() {
            if there && b.tones[i].is_none() {
                let mut t = Tone::new(c)?;
                // It comes with its part, or out of nothing when the part was there without it.
                let to = colours(&n.look)[i];
                let from = match (old, &n.from) {
                    (Some(_), _) => to.alpha(0.0),
                    (None, Some(f)) => colours(&f.0)[i],
                    (None, None) => to,
                };
                t.nums.color(C::Ink, from, Way::jump(way.now))?;
                t.nums.color(C::Ink, to, way.calm())?;
                let all = b.visual.Children()?;
                if i == 0 {
                    all.InsertAtBottom(&t.layer.visual)?;
                } else {
                    all.InsertAtTop(&t.layer.visual)?;
                }
                b.tones[i] = Some(t);
                b.painted = None;
            }
        }
        let (size, k) = ((n.rect.w, n.rect.h), c.scale * n.sharp);
        // Another line in the same letters is another picture, and so is another device.
        let same = b.painted.as_ref().is_some_and(|p| (&p.0, p.1, p.2) == (text, size, k));
        let stale = b.tones.iter().flatten().any(|t| t.layer.stale());
        if !same || c.repaint || stale {
            b.paint(text, n, k, nums, c)?;
            b.painted = Some((text.clone(), size, k));
        }
        Ok(fresh)
    }

    /// Its colours set out for those of this look.
    pub fn look(&mut self, l: &Look, way: Way) -> Result<()> {
        for (t, to) in self.tones.iter_mut().zip(colours(l)) {
            t.iter_mut().try_for_each(|t| t.nums.color(C::Ink, to, way))?;
        }
        Ok(())
    }

    fn paint(&mut self, text: &Text, n: &Node, k: f32, nums: &Numbers, c: &Ctx) -> Result<()> {
        let Some(u) = c.letters.under(c.gfx, text, (n.rect.w, n.rect.h), k) else { return Ok(()) };
        // On the screen, where a magnified text is painted sharper than it is large.
        let shown = |v: f32| v * c.scale;
        let (w, h) = (n.rect.w + 2.0 * u.margin, n.rect.h + 2.0 * u.margin);
        for (t, (stencil, by)) in self.tones.iter().zip([(u.shadow, u.by), (u.outline, (0.0, 0.0))]) {
            let (Some(t), Some(stencil)) = (t, stencil) else { continue };
            let white = stencil.stained(Color::WHITE);
            t.layer.paint(w, h, k, |p| fonts::lay(p, &white))?;
            t.mask.SetMask(t.layer.brush())?;
            t.layer.visual.SetBrush(&t.mask)?;
            if n.sharp != 1.0 {
                let size = t.layer.visual.Size()?;
                t.layer.stretch()?;
                t.layer.visual.SetSize(Vector2 { X: size.X / n.sharp, Y: size.Y / n.sharp })?;
            }
            t.layer.visual.SetOffset(Vector3 { X: shown(by.0), Y: shown(by.1), Z: 0.0 })?;
        }
        art::anchor(&self.visual, n, shown(u.margin), nums, c.scale)
    }
}

impl Tone {
    fn new(c: &Ctx) -> Result<Tone> {
        let comp = &c.gfx.compositor;
        let nums = Numbers::new(c.gfx)?;
        let ink = comp.CreateColorBrush()?;
        nums.tie(&ink, h!("Color"), &tone(C::Ink))?;
        let mask = comp.CreateMaskBrush()?;
        mask.SetSource(&ink)?;
        Ok(Tone { layer: c.gfx.layer()?, mask, nums })
    }
}

#[cfg(test)]
mod tests {
    use super::super::Images;
    use super::*;
    use crate::fonts::Lettering;
    use crate::screens::Effects;
    use reshell_skin::*;
    use std::collections::HashMap;
    use std::time::{Duration, Instant};

    /// The text of a skin with only one, at rest or under the mouse.
    fn text(more: &str, hover: bool) -> Node {
        let skin = parse(&format!("[panel.p]\ncontent=['t']\n[part.t]\ntext='x'\n{more}")).unwrap();
        let mut session = Session::default();
        session.adopt(&skin);
        session.hover = hover.then(|| "p@1/t".into());
        let (data, notices) = (Data::default(), Default::default());
        let world = World {
            data: &data,
            names: reshell_skin::DayNames::english(),
            apps: &[],
            programs: &[],
            tray: &[],
            active: None,
            pins: &[],
            notices: &notices,
        };
        struct Ten;
        impl Measure for Ten {
            fn line(&self, text: &str, _: f32, _: u16) -> (f32, f32) {
                (text.len() as f32 * 10.0, 20.0)
            }
        }
        let stage = Stage { skin: &skin, session: &session, world: &world, m: &Ten };
        let scene = stage.build(0, Area { id: 1, size: (800.0, 600.0) }, &[]);
        scene.body.find("p@1/t").unwrap().clone()
    }

    #[test]
    fn a_shadow_comes_glides_and_goes_and_plain_text_has_nothing_of_it() {
        let _queue = crate::ready().unwrap();
        let gfx = crate::paint::painter().unwrap();
        let (images, letters) = (Images::new("".into()), Lettering::new("skin.toml".into()));
        let now = Instant::now();
        let c = Ctx {
            gfx: &gfx,
            scale: 1.5,
            now,
            effects: Effects { animation: true, transparency: true, taste: None },
            pictures: &HashMap::new(),
            images: &images,
            letters: &letters,
            wall: None,
            first: false,
            repaint: false,
            held: false,
        };
        let nums = Numbers::new(&gfx).unwrap();
        let way = c.way(&Motion { spring: Some(Spring::new(20.0, 1.0)), ..Default::default() }, 0.0);
        let mut slot = None;
        let plain = text("", false);
        assert!(!Below::show(&mut slot, None, &plain, &nums, way, &c).unwrap() && slot.is_none());

        let dark = text("text_shadow='#000000'\n", false);
        assert!(Below::show(&mut slot, Some(&plain), &dark, &nums, way, &c).unwrap());
        let alpha = |s: &Option<Below>, ms: u64| {
            let t = s.as_ref().unwrap().tones[0].as_ref().unwrap();
            t.nums.tracks[C::Ink as usize].at(now + Duration::from_millis(ms)).0
        };
        // Out of nothing, on its way to black.
        assert!(alpha(&slot, 0) < 1.0 && alpha(&slot, 2000) > 254.0);
        assert!(slot.as_ref().unwrap().tones[1].is_none(), "there is no outline");
        // The visual is larger than the text, so nothing is cut off.
        let size = slot.as_ref().unwrap().tones[0].as_ref().unwrap().layer.visual.Size().unwrap();
        assert!(size.X > dark.rect.w * 1.5 + 16.0, "{size:?}");
        assert!(!Below::show(&mut slot, Some(&dark), &dark, &nums, way, &c).unwrap(), "nothing new to place");

        // Another state without it: it fades, and is painted again when it comes back.
        slot.as_mut().unwrap().look(&plain.look, super::super::Way::jump(now)).unwrap();
        assert!(!Below::show(&mut slot, Some(&dark), &plain, &nums, way, &c).unwrap());
        assert!(alpha(&slot, 0) == 0.0 && slot.as_ref().unwrap().painted.is_none());
        // No text at all any more.
        let icon = Node { art: Art::None, ..plain.clone() };
        assert!(Below::show(&mut slot, Some(&plain), &icon, &nums, way, &c).unwrap() && slot.is_none());

        // One that comes in has the colour from which it starts.
        let glow = text("text_shadow='#ff0000'\nwhen.new={text_shadow='none'}\n", false);
        Below::show(&mut slot, None, &glow, &nums, way, &c).unwrap();
        assert!(alpha(&slot, 0) < 1.0 && alpha(&slot, 2000) > 254.0);
        let hover = text("when.hover={text_shadow='#ff0000', text_outline='#00ff00'}\n", true);
        assert!(hover.look.shade.a == 1.0 && hover.look.rim.a == 1.0);
    }
}
