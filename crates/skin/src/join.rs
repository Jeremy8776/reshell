//! Bars that the person has joined, and bars that are about to be: while one is carried close to another, the two reach
//! out for each other like drops of water. Once joined they stand without a gap, as thick as the thickest, in the
//! colours of that one, and the ends where they meet are straight.
use crate::props::Backdrop;
use crate::scene::{Look, Scene};
use smooth_shapes::color::Color;

/// From this gap on two bars begin to reach out for each other, in pixels of the skin.
pub const REACH: f32 = 32.0;
/// From this gap on they touch, and are joined when the hand lets go.
pub const TOUCH: f32 = 22.0;

/// One end of a bar.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub enum Joint {
    /// Round, as the skin has it.
    #[default]
    Free,
    /// It reaches out for the bar behind this gap. Where they meet they are as thick as the thinner one.
    Near { gap: f32, thick: f32 },
    /// The next bar goes on right here.
    Joined,
}

/// What a bar takes over from the one that it is joined to.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Face {
    pub top: Color,
    pub bottom: Color,
    pub border: Color,
    pub under: Color,
    pub border_width: f32,
    pub radius: f32,
    pub shadow: f32,
    pub backdrop: Backdrop,
}

impl Face {
    pub fn of(s: &Scene) -> Face {
        let l = &s.body.look;
        // Bent glass is round at all its ends.
        let backdrop = if s.backdrop == Backdrop::Bent { Backdrop::Blur } else { s.backdrop };
        Face {
            top: l.top,
            bottom: l.bottom,
            border: l.border,
            under: l.under,
            border_width: s.body.border_width,
            radius: l.radius,
            shadow: s.shadow,
            backdrop,
        }
    }
    /// Whether text that can be read on the one can be read on the other.
    pub fn suits(&self, other: &Face) -> bool {
        let dark = |f: &Face| crate::frost::is_dark(f.top);
        dark(self) == dark(other)
    }
    pub(crate) fn onto(&self, l: &mut Look) {
        (l.top, l.bottom, l.border, l.under) = (self.top, self.bottom, self.border, self.under);
        l.radius = self.radius;
    }
}

/// What is different about a bar because of its neighbours.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Fused {
    /// Its left or upper end, and the other one.
    pub ends: [Joint; 2],
    /// It is as thick as the thickest it is joined to.
    pub thick: Option<f32>,
    pub face: Option<Face>,
    /// It makes way along the edge, because one that it is joined to is larger for a moment.
    pub push: f32,
}
