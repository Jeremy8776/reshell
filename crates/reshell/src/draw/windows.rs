//! Where the live pictures of windows and the previews of files belong at one moment. The compositor moves everything else by itself, but
//! these pictures are not its visuals: they have to be put in their place again for as long as something moves. So the
//! formulas of `sheet` and `piece` are worked out here with the numbers that `drive` keeps.
//!
//! All places are physical pixels in the usable part of the screen. A picture that is turned stays upright.
use super::Sheet;
use super::drive::{N, Numbers};
use super::piece::{Kids, Piece};
use smooth_shapes::{Rect, rect};
use std::time::Instant;

/// What lies over a part and is no visual of the compositor.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Lies {
    /// The live picture of this window, see `mirror`.
    Window(u64),
    /// What is in this file, see `preview`.
    File(u64),
}

/// The room for it.
#[derive(Clone, Debug, PartialEq)]
pub struct Spot {
    /// Of the part.
    pub key: String,
    pub lies: Lies,
    pub room: Rect,
    /// What is outside of this is cut off.
    pub cut: Option<Rect>,
    pub opacity: f32,
}

/// How the places in a holder turn into places on the screen.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Frame {
    x: f32,
    y: f32,
    scale: f32,
    opacity: f32,
    cut: Option<Rect>,
}

const PLAIN: Frame = Frame { x: 0.0, y: 0.0, scale: 1.0, opacity: 1.0, cut: None };

fn common(a: Rect, b: Rect) -> Rect {
    let (x, y) = (a.x.max(b.x), a.y.max(b.y));
    rect(x, y, (a.right().min(b.right()) - x).max(0.0), (a.bottom().min(b.bottom()) - y).max(0.0))
}

impl Frame {
    /// The frame inside something that is moved by `by` and has another size, from its middle.
    fn inner(&self, by: (f32, f32), middle: (f32, f32), scale: f32, opacity: f32) -> Frame {
        let s = scale.max(0.0);
        let at = |by: f32, middle: f32| self.scale * (by + middle * (1.0 - s));
        Frame {
            x: self.x + at(by.0, middle.0),
            y: self.y + at(by.1, middle.1),
            scale: self.scale * s,
            opacity: self.opacity * opacity.clamp(0.0, 1.0),
            cut: self.cut,
        }
    }
    fn place(&self, r: Rect) -> Rect {
        let k = self.scale;
        rect(self.x + r.x * k, self.y + r.y * k, r.w.max(0.0) * k, r.h.max(0.0) * k)
    }
    /// Nothing outside of `r` can be seen from here on.
    fn cut(self, r: Rect) -> Frame {
        let r = self.place(r);
        Frame { cut: Some(self.cut.map_or(r, |c| common(c, r))), ..self }
    }
}

fn frame(n: &Numbers, outer: &Frame, by: (f32, f32), middle: (f32, f32), now: Instant) -> Frame {
    outer.inner(by, middle, n.at(N::Scale, now), n.at(N::Opacity, now))
}

impl Sheet {
    /// Everything that lies over a part of this panel, from back to front.
    pub fn windows(&self, now: Instant) -> Vec<Spot> {
        let at = |n| self.nums.at(n, now);
        let r = rect(at(N::X), at(N::Y), at(N::W), at(N::H));
        // The parts have places on the screen, not in the panel.
        let f = frame(&self.nums, &PLAIN, (at(N::Dx), at(N::Dy)), (r.cx(), r.cy()), now);
        let mut out = vec![];
        self.kids.windows(&if self.clips() { f.cut(r) } else { f }, now, &mut out);
        out
    }
}

impl Kids {
    fn windows(&self, f: &Frame, now: Instant, out: &mut Vec<Spot>) {
        self.leaving.iter().map(|l| &l.0).chain(&self.all).for_each(|p| p.windows(f, now, out));
    }
}

impl Piece {
    fn windows(&self, outer: &Frame, now: Instant, out: &mut Vec<Spot>) {
        let at = |n| self.nums.at(n, now);
        let own = rect(0.0, 0.0, at(N::W), at(N::H));
        let by = (at(N::X) + at(N::Dx), at(N::Y) + at(N::Dy));
        let f = frame(&self.nums, outer, by, (own.cx(), own.cy()), now);
        if let Some(lies) = self.lies {
            let (room, cut) = (f.place(own), f.cut);
            out.push(Spot { key: self.key.clone(), lies, room, cut, opacity: f.opacity });
        }
        self.kids.windows(&if self.cut { f.cut(own) } else { f }, now, out);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_holder_that_shrinks_takes_its_parts_along() {
        // Half the size from the middle of 200 by 100, and moved by 10.
        let f = PLAIN.inner((10.0, 0.0), (100.0, 50.0), 0.5, 0.8);
        assert_eq!(f.place(rect(0.0, 0.0, 200.0, 100.0)), rect(60.0, 25.0, 100.0, 50.0));
        // A part in it that is at 40 and grows to twice its size around its own middle.
        let g = f.inner((40.0, 20.0), (10.0, 10.0), 2.0, 0.5);
        assert_eq!(g.place(rect(0.0, 0.0, 20.0, 20.0)), rect(75.0, 30.0, 20.0, 20.0));
        assert!((g.opacity - 0.4).abs() < 1e-6);
    }

    #[test]
    fn what_scrolls_cuts_off_what_is_outside() {
        let f = PLAIN.inner((100.0, 100.0), (0.0, 0.0), 1.0, 1.0).cut(rect(0.0, 0.0, 50.0, 50.0));
        assert_eq!(f.cut, Some(rect(100.0, 100.0, 50.0, 50.0)));
        // One inside the other: only what is in both.
        let g = f.inner((30.0, -20.0), (0.0, 0.0), 1.0, 1.0).cut(rect(0.0, 0.0, 50.0, 50.0));
        assert_eq!(g.cut, Some(rect(130.0, 100.0, 20.0, 30.0)));
        let away = f.inner((80.0, 0.0), (0.0, 0.0), 1.0, 1.0).cut(rect(0.0, 0.0, 9.0, 9.0));
        assert_eq!(away.cut.map(|c| c.w), Some(0.0));
    }
}
