//! Everything a skin shows, as visuals of the Windows compositor.
//!
//! - `drive`: the numbers a visual is made of, and how they get to a new value.
//! - `piece`: one part with everything in it. Painted only when its content changes.
//! - `pile`: what lies over what in a holder.
//! - `sheet`: a panel: what is behind it, its shadow and border, and its parts.
//! - `badge`: the pin on a widget that can not be dragged.
//! - `ring`: the line around a panel that the person has chosen.
//! - `hollow`: the shadow of blurred glass, which is only around it.
//! - `neck`: how bars that are joined, or about to be, grow together.
//! - `bent`: glass at whose edge the wallpaper is bent.
//! - `frost`: frosted glass: stronger colours and evened light.
//! - `windows`: where the live pictures of windows belong.
//! - `below`: the shadow and the outline of text.
//! - `art`: text, symbols, icons, pictures, rings, figures and the lines of graphs.
//! - `drawing`: what is in a `.svg` file.
mod art;
mod badge;
mod below;
mod bent;
pub mod drawing;
mod drive;
pub mod figure;
mod frost;
mod hollow;
mod neck;
mod piece;
mod pile;
mod ring;
mod sheet;
#[cfg(test)]
pub mod still;
#[cfg(test)]
mod trial;
mod windows;

pub use art::Images;
pub use sheet::Sheet;
pub use windows::{Lies, Spot};

use crate::fonts::Lettering;
use crate::paint::Pictures;
use crate::screens::Effects;
use crate::wallpaper::Wall;
use reshell_skin::{Motion, Spring};
use smooth_compose::Gfx;
use std::rc::Rc;
use std::time::{Duration, Instant};

/// What all pieces need to know for one update.
#[derive(Clone, Copy)]
pub struct Ctx<'a> {
    pub gfx: &'a Rc<Gfx>,
    /// Physical pixels for each pixel of the skin.
    pub scale: f32,
    pub now: Instant,
    pub effects: Effects,
    pub pictures: &'a Pictures,
    pub images: &'a Images,
    /// The fonts of the skin, and all text that is not plain.
    pub letters: &'a Lettering,
    /// The wallpaper, for a panel of bent glass, and where the usable part of the screen begins on it.
    pub wall: Option<(&'a Wall, (f32, f32))>,
    /// The panel appears for the first time: everything is in its place at once.
    pub first: bool,
    /// Fonts, pictures or the graphics device are new, so the same content has to be painted again.
    pub repaint: bool,
    /// The hand holds the panel, so its place follows without a spring.
    pub held: bool,
    /// It follows another panel that the hand holds.
    pub carried: bool,
    /// Where exactly the hand has it, in pixels of the skin, when it has snapped to another place nearby.
    pub hand: Option<(f32, f32)>,
    /// How its place gets somewhere, when the program moves it and not its skin.
    pub place: Option<Spring>,
}

/// How to get to a new value.
#[derive(Clone, Copy)]
pub struct Way {
    pub spring: Option<Spring>,
    pub delay: Duration,
    pub now: Instant,
}

impl Way {
    pub fn jump(now: Instant) -> Way {
        Way { spring: None, delay: Duration::ZERO, now }
    }
    /// Without going too far: a colour or an opacity has nowhere to swing to.
    pub fn calm(self) -> Way {
        let calm = |s: Spring| Spring::new(s.omega, s.zeta.max(1.0));
        Way { spring: self.spring.map(calm), ..self }
    }
}

impl Ctx<'_> {
    /// `wait` is what the holders add to the delay, in milliseconds.
    pub fn way(&self, m: &Motion, wait: f32) -> Way {
        if !self.effects.animation {
            return Way::jump(self.now);
        }
        let delay = Duration::from_secs_f32((m.delay + wait).max(0.0) / 1000.0);
        Way { spring: m.spring, delay, now: self.now }
    }
    /// On a spring that does not come from the skin.
    pub fn on(&self, s: Spring) -> Way {
        let moves = !self.first && self.effects.animation;
        Way { spring: moves.then_some(s), ..Way::jump(self.now) }
    }
    /// The same for its place on the screen.
    pub fn place_way(&self, way: Way) -> Way {
        self.place.map_or(way, |s| self.on(s))
    }
}
