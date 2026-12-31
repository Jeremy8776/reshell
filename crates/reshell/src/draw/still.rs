//! What the compositor shows at one moment, read from the movements that `drive` keeps, as a scene that `flat` can
//! paint. Only for films of a skin: nothing of it is on a screen, and the compositor's own pictures cannot be read back.
//!
//! shortcut: a text on its way to another size, its shadow, and the value of a ring are already there. Film them once a skin needs it.
use super::Sheet;
use super::drive::{C, N, Numbers};
use super::piece::{Kids, Piece};
use reshell_skin::{Color, Glass, Look, Node, Scene, rect};
use std::collections::HashMap;
use std::time::Instant;

/// Every part there has been, as it was the last time, by its key. Those that leave are no longer in the scene.
pub type Known = HashMap<String, Node>;

/// The scale of the screen and the time.
type Moment = (f32, Instant);

fn color(n: &Numbers, c: C, now: Instant) -> Color {
    let part = |i: usize| (n.tracks[c as usize + i].at(now).0 / 255.0).clamp(0.0, 1.0);
    Color { a: part(0), r: part(1), g: part(2), b: part(3) }
}

fn look(n: &Numbers, (k, now): Moment) -> Look {
    Look {
        x: n.at(N::Dx, now) / k,
        y: n.at(N::Dy, now) / k,
        scale: n.at(N::Scale, now).max(0.0),
        rotate: n.at(N::Turn, now),
        opacity: n.at(N::Opacity, now).clamp(0.0, 1.0),
        radius: n.at(N::Radius, now).max(0.0) / k,
        top: color(n, C::Top, now),
        bottom: color(n, C::Bottom, now),
        border: color(n, C::Border, now),
        under: color(n, C::Under, now),
        ink: color(n, C::Ink, now),
        shade: Color::BLACK.alpha(0.0),
        rim: Color::BLACK.alpha(0.0),
    }
}

impl Sheet {
    /// `s` is the scene it was last told about.
    pub fn still(&self, s: &Scene, known: &Known, m: Moment) -> Scene {
        let mut out = s.clone();
        let at = |n| self.nums.at(n, m.1) / m.0;
        // The numbers are those of all of its glass.
        out.glass = Glass::Own;
        out.body.rect = rect(at(N::X), at(N::Y), at(N::W).max(0.0), at(N::H).max(0.0));
        out.body.look = look(&self.nums, m);
        out.body.kids = self.kids.still(known, m);
        out
    }
}

impl Kids {
    fn still(&self, known: &Known, m: Moment) -> Vec<Node> {
        let all = self.leaving.iter().map(|l| &l.0).chain(&self.all);
        all.filter_map(|p| p.still(known, m)).collect()
    }
}

impl Piece {
    fn still(&self, known: &Known, m: Moment) -> Option<Node> {
        let mut n = known.get(&self.key)?.clone();
        let away = |i| (self.nums.at(i, m.1) - self.nums.goal(i)) / m.0;
        // The colours behind letters have numbers of their own.
        n.look = Look { shade: n.look.shade, rim: n.look.rim, ..look(&self.nums, m) };
        // `flat` puts places on whole pixels, as they are at rest. On the way there they are anywhere.
        n.look.x += away(N::X);
        n.look.y += away(N::Y);
        n.rect.w = (self.nums.at(N::W, m.1) / m.0).max(0.0);
        n.rect.h = (self.nums.at(N::H, m.1) / m.0).max(0.0);
        // It is in the scale already.
        n.zoom = 1.0;
        n.resting = false;
        n.kids = self.kids.still(known, m);
        Some(n)
    }
}
