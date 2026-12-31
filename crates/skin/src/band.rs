//! Drawing a box around files to choose them, as in Explorer. Here is which files that means and how the box looks; the
//! mouse is in `band.rs` of the program.
//!
//! Invariants:
//! - Where it began stays with the files when they scroll, so what has scrolled out of sight is still in it.
//! - Each step begins from what was chosen before, so a box that gets smaller again lets go of its files.
use crate::build::ACCENT;
use crate::choose::MOST;
use crate::nodes::plain;
use crate::places::{belongs, panel_of};
use crate::scene::{Look, Motion, Node};
use crate::skin::Skin;
use crate::{Rect, Session, rect};
use std::collections::BTreeSet;

/// What becomes of the files that were chosen before.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Gather {
    /// Only what is in the box is chosen.
    Only,
    /// They stay, as with Shift.
    Add,
    /// They stay, and what is in the box changes sides, as with Ctrl.
    Flip,
}

/// The box while the mouse button is down.
#[derive(Clone, Debug, PartialEq)]
pub struct Band {
    /// The key of the list.
    pub list: String,
    how: Gather,
    /// Where it began, in the places of a scene, as if the list had not been scrolled.
    from: (f32, f32),
    /// Where the mouse is now, on the screen.
    to: (f32, f32),
    before: BTreeSet<String>,
}

impl Band {
    /// On the screen, while the list has gone this far.
    fn area(&self, gone: f32) -> Rect {
        let (a, b) = ((self.from.0, self.from.1 - gone), self.to);
        rect(a.0.min(b.0), a.1.min(b.1), (a.0 - b.0).abs(), (a.1 - b.1).abs())
    }
}

fn touches(a: Rect, b: Rect) -> bool {
    a.x < b.right() && b.x < a.right() && a.y < b.bottom() && b.y < a.bottom()
}

/// What two have in common, if anything.
fn common(a: Rect, b: Rect) -> Option<Rect> {
    let (x, y) = (a.x.max(b.x), a.y.max(b.y));
    touches(a, b).then(|| rect(x, y, a.right().min(b.right()) - x, a.bottom().min(b.bottom()) - y))
}

impl Session {
    /// The mouse went down at `at`, in the places of the scene, while the list with this key had gone so far.
    pub fn begin_band(&mut self, list: &str, how: Gather, at: (f32, f32), gone: f32) {
        let panel = panel_of(list);
        let before = self.chosen.iter().filter(|k| belongs(k, panel)).cloned().collect();
        self.band = Some(Band { list: list.into(), how, from: (at.0, at.1 + gone), to: at, before });
    }

    /// The mouse is at `to`. `all` are the entries of the list, and where they are now that it has gone so far.
    pub fn stretch_band(&mut self, all: &[(String, Rect)], to: (f32, f32), gone: f32) {
        let Some(b) = &mut self.band else { return };
        b.to = to;
        let area = b.area(gone);
        let hit: Vec<&String> = all.iter().filter(|e| touches(e.1, area)).map(|e| &e.0).collect();
        let mut now = if b.how == Gather::Only { BTreeSet::new() } else { b.before.clone() };
        for k in &hit {
            if b.how != Gather::Flip || !now.remove(*k) {
                now.insert((*k).clone());
            }
        }
        // The keys go on from the end where the mouse is, and Shift counts from the other one.
        let down = b.from.1 - gone <= to.1;
        let (first, last) = (hit.first().map(|k| (*k).clone()), hit.last().map(|k| (*k).clone()));
        (self.last_chosen, self.cursor) = if down { (first, last) } else { (last, first) };
        let panel = panel_of(&b.list).to_string();
        self.set_chosen(&panel, now);
    }

    /// The button went up. Without `keep` it is as if there had been no box.
    pub fn end_band(&mut self, keep: bool) {
        let Some(b) = self.band.take().filter(|_| !keep) else { return };
        (self.last_chosen, self.cursor) = (None, None);
        self.set_chosen(panel_of(&b.list), b.before);
    }

    fn set_chosen(&mut self, panel: &str, now: BTreeSet<String>) {
        // Each change makes the panel work out anew what is chosen.
        if self.chosen.iter().filter(|k| belongs(k, panel)).ne(now.iter()) {
            self.chosen.retain(|k| !belongs(k, panel));
            self.chosen.extend(now.into_iter().take(MOST));
        }
    }

    /// The box as a part of the picture, above everything else. It ends where the list does.
    pub(crate) fn band_in(&self, skin: &Skin, body: &Node) -> Option<Node> {
        let b = self.band.as_ref()?;
        let list = body.find(&b.list)?;
        let place = common(b.area(list.scroll.map_or(0.0, |s| s.0)), list.touch)?;
        let line = skin.color("accent").unwrap_or(ACCENT);
        let fill = line.alpha(line.a * 0.18);
        let look = Look {
            x: 0.0,
            y: 0.0,
            scale: 1.0,
            rotate: 0.0,
            opacity: 1.0,
            radius: 3.0_f32.min(place.w / 2.0).min(place.h / 2.0),
            top: fill,
            bottom: fill,
            border: line,
            under: line,
            ink: line,
            shade: line.alpha(0.0),
            rim: line.alpha(0.0),
        };
        let key = format!("{}/~band", body.key);
        Some(Node { steady: true, through: true, ..plain(key, place, look, Motion::default()) })
    }
}
