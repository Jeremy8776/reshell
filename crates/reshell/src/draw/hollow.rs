//! The shadow of a panel of blurred glass, with a hole where the panel is.
//!
//! Why: what shines through the glass covers all of the panel, so a shadow below it is never meant to be seen. But the
//! compositor now and then takes the shadow into the blur, for one window and not for the next, whenever something in one
//! of them is painted anew. On joined bars whole bars then got darker and lighter under the mouse.
//!
//! Invariant: the brush is stretched between its four corners, so nothing may bend outside of these. The hole is `down`
//! higher than the shadow, which is why the corners of the shadow are that much less round than those of the panel.
use smooth_compose::{Bitmap, Gfx};
use std::rc::Rc;
use windows::UI::Composition::CompositionNineGridBrush;
use windows::core::*;

/// How far a shadow goes, in pixels of the skin. The same as that of other panels.
const REACH: f32 = 34.0;

/// Where the bends are, in physical pixels.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Shape {
    reach: f32,
    down: f32,
    /// How round the panel is, and with it the hole.
    radius: f32,
}

impl Shape {
    fn new(scale: f32, radius: f32) -> Shape {
        let reach = (REACH * scale).round();
        Shape { reach, down: (reach * 0.18).round(), radius: radius.max(0.0).ceil() }
    }
    /// How round the shadow itself is.
    fn bend(&self) -> f32 {
        (self.radius - self.down).max(0.0)
    }
    /// How far in from its side the panel has anything but the plain hole: the bend, and the soft line around the hole.
    fn edge(&self) -> f32 {
        self.radius.max(3.0)
    }
    fn side(&self) -> f32 {
        self.reach + self.edge()
    }
    fn top(&self) -> f32 {
        self.reach + self.bend()
    }
    fn bottom(&self) -> f32 {
        self.reach + self.edge() + self.down
    }
    /// The picture, with two pixels between the corners that are stretched.
    fn size(&self) -> (u32, u32) {
        ((self.side() * 2.0) as u32 + 2, (self.top() + self.bottom()) as u32 + 2)
    }

    /// How dark it is in the middle of this pixel, from 0 to 1.
    fn dark(&self, x: u32, y: u32, strength: f32) -> f32 {
        let (w, h) = self.size();
        let p = (x as f32 + 0.5, y as f32 + 0.5);
        let half = (w as f32 / 2.0 - self.reach, h as f32 / 2.0 - self.reach);
        let middle = (w as f32 / 2.0, h as f32 / 2.0);
        let d = outside((p.0 - middle.0, p.1 - middle.1), half, self.bend());
        // A wide soft one, and a tight one right at the edge.
        let soft = (1.0 - (d / self.reach + 0.12).clamp(0.0, 1.0)).powi(3) * 0.62;
        let tight = (1.0 - (d / (self.reach * 0.22)).clamp(0.0, 1.0)).powi(2) * 0.30;
        // It goes on below the outermost pixel of the panel, which is only half covered in the corners.
        let hole = outside((p.0 - middle.0, p.1 - middle.1 + self.down), half, self.radius);
        ((soft + tight) * strength).clamp(0.0, 1.0) * (hole + 1.5).clamp(0.0, 1.0)
    }
}

/// How far this point is outside of a box with round corners around the middle. Less than 0 inside.
fn outside(p: (f32, f32), half: (f32, f32), radius: f32) -> f32 {
    let q = (p.0.abs() - half.0 + radius, p.1.abs() - half.1 + radius);
    q.0.max(0.0).hypot(q.1.max(0.0)) + q.0.max(q.1).min(0.0) - radius
}

/// The brush, how far it goes around the panel, and how much lower it lies. `radius`: that of the panel, in physical pixels.
pub fn hollow(
    gfx: &Rc<Gfx>,
    scale: f32,
    strength: f32,
    radius: f32,
) -> Result<(CompositionNineGridBrush, f32, f32)> {
    let s = Shape::new(scale, radius);
    let (w, h) = s.size();
    let mut px = Vec::with_capacity((w * h * 4) as usize);
    for y in 0..h {
        for x in 0..w {
            px.extend_from_slice(&[0, 0, 0, (s.dark(x, y, strength) * 255.0).round() as u8]);
        }
    }
    let layer = gfx.layer()?;
    let picture = Bitmap::new(w, h, px);
    layer.paint(w as f32, h as f32, 1.0, |p| p.image(&picture, p.area(), 0.0, 1.0))?;
    layer.stretch()?;
    let nine = gfx.compositor.CreateNineGridBrush()?;
    nine.SetInsetsWithValues(s.side(), s.top(), s.side(), s.bottom())?;
    nine.SetSource(layer.brush())?;
    Ok((nine, s.reach, s.down))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn nothing_is_below_the_panel_and_all_of_it_around() {
        for (scale, radius) in [(1.0, 20.0), (1.5, 33.0), (1.0, 0.0), (1.0, 4.0)] {
            let s = Shape::new(scale, radius);
            let (w, h) = s.size();
            let (left, top) = (s.reach as u32, (s.reach - s.down) as u32);
            let bottom = h - (s.reach + s.down) as u32;
            let dark = |x, y| s.dark(x, y, 0.5);
            // The row and the column that are stretched, so they are the straight part of each side.
            let (x, y) = (s.side() as u32, s.top() as u32);
            // Dark right outside of the panel, and nothing from two pixels inside on.
            assert!(dark(left - 1, y) > 0.1 && dark(left + 2, y) == 0.0, "{s:?}");
            assert!(dark(x, bottom) > 0.1 && dark(x, bottom - 3) == 0.0, "{s:?}");
            assert!(dark(x, top - 1) > 0.0 && dark(x, top + 2) == 0.0, "{s:?}");
            assert_eq!(dark(x, y), 0.0, "{s:?}");
            // And it ends before the picture does.
            assert!(dark(0, y) < 0.01 && dark(x, 0) < 0.01 && dark(x, h - 1) < 0.01 && dark(w - 1, y) < 0.01);
        }
    }

    #[test]
    fn what_is_stretched_is_all_the_same() {
        for radius in [0.0, 3.0, 20.0, 28.0] {
            let s = Shape::new(1.0, radius);
            let (w, h) = s.size();
            let (x, y) = (s.side() as u32, s.top() as u32);
            for i in 0..h {
                assert!((s.dark(x, i, 0.5) - s.dark(x + 1, i, 0.5)).abs() < 1e-4, "{radius} {i}");
            }
            for i in 0..w {
                assert!((s.dark(i, y, 0.5) - s.dark(i, y + 1, 0.5)).abs() < 1e-4, "{radius} {i}");
            }
        }
    }

    #[test]
    fn it_fits_a_panel_that_is_all_round() {
        // More corner than panel, and the brush would be squeezed.
        let s = Shape::new(1.0, 22.0);
        assert!(s.top() + s.bottom() <= 44.0 + s.reach * 2.0);
    }
}
