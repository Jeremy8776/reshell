//! Bars that the person has joined, and bars that are about to be: while one is carried close to another, the two reach
//! out for each other like drops of water. Once joined they stand without a gap, as thick as the thickest, in the
//! colours of that one, and the ends where they meet are straight.
use crate::props::Backdrop;
use crate::scene::{Look, Scene};
use smooth_shapes::color::Color;
use smooth_shapes::{Rect, rect};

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
    /// For a bar whose pixels are of another size, see [`Fused::scaled`].
    pub fn scaled(self, by: f32) -> Face {
        Face { border_width: self.border_width * by, radius: self.radius * by, ..self }
    }
    pub(crate) fn onto(&self, l: &mut Look) {
        (l.top, l.bottom, l.border, l.under) = (self.top, self.bottom, self.border, self.under);
        l.radius = self.radius;
    }
}

impl Joint {
    fn scaled(self, by: f32) -> Joint {
        match self {
            Joint::Near { gap, thick } => Joint::Near { gap: gap * by, thick: thick * by },
            other => other,
        }
    }
}

impl Fused {
    /// The same with every length this many times as long. Two bars that are joined can belong to skins that the person sees at
    /// different sizes, so what they have in common is worked out in pixels of the screen, and told to each in its own.
    pub fn scaled(self, by: f32) -> Fused {
        Fused {
            ends: self.ends.map(|e| e.scaled(by)),
            thick: self.thick.map(|t| t * by),
            face: self.face.map(|f| f.scaled(by)),
            glass: self.glass.scaled(by),
            push: self.push * by,
        }
    }
    pub(crate) fn onto(&self, l: &mut Look) {
        self.face.iter().for_each(|f| f.onto(l));
        if self.glass == Glass::Elsewhere {
            [&mut l.top, &mut l.bottom, &mut l.border, &mut l.under].into_iter().for_each(|c| c.a = 0.0);
        }
    }
    /// The ends of what the bar paints. One that lies on the sheet of another reaches out for nobody.
    pub(crate) fn outline(&self) -> [Joint; 2] {
        match self.glass {
            Glass::Own => self.ends,
            Glass::Whole { ends, .. } => ends,
            Glass::Elsewhere => self.ends.map(|e| if e == Joint::Joined { e } else { Joint::Free }),
        }
    }
}

/// Who paints the glass below a bar: its ground, its border, its shadow, and what shines through from behind. Joined bars lie on one
/// sheet, or each would blur its own piece of what is behind, and light would fall on each of them anew.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub enum Glass {
    /// The bar itself, for nobody else.
    #[default]
    Own,
    /// The bar, for its neighbours as well.
    Whole {
        /// How far the sheet goes over the left or upper end of the bar, and over the other one.
        over: [f32; 2],
        /// How many bars lie on it before this one and after it.
        with: [usize; 2],
        /// The ends of the sheet.
        ends: [Joint; 2],
    },
    /// One of its neighbours. Its own parts are all that it shows.
    Elsewhere,
}

impl Glass {
    pub fn scaled(self, by: f32) -> Glass {
        match self {
            Glass::Whole { over, with, ends } => {
                Glass::Whole { over: over.map(|o| o * by), with, ends: ends.map(|e| e.scaled(by)) }
            }
            other => other,
        }
    }
    /// Whether the sheet passes from one to the other at once. It lies on the same place before and after, so nobody sees that.
    pub fn passes(&self, to: &Glass) -> bool {
        match (self, to) {
            (Glass::Whole { with: a, .. }, Glass::Whole { with: b, .. }) => a != b,
            _ => self != to,
        }
    }
}

impl Scene {
    /// The sheet of glass that this panel paints.
    pub fn sheet(&self) -> Rect {
        let r = self.body.rect;
        match self.glass {
            Glass::Whole { over: [a, b], .. } if self.upright => rect(r.x, r.y - a, r.w, r.h + a + b),
            Glass::Whole { over: [a, b], .. } => rect(r.x - a, r.y, r.w + a + b, r.h),
            _ => r,
        }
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
    pub glass: Glass,
    /// It makes way along the edge, because one that it is joined to is larger for a moment.
    pub push: f32,
}
