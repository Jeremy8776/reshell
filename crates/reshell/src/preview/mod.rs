//! Looking into the file that a panel is about. The part with `type = "preview"` is painted like any other, with the
//! picture that Windows has of the file or its icon. Where there is a preview handler, its window lies over the part.
//!
//! Invariants:
//! - A skin never learns what is in the file, nor where it is.
//! - Only files that the person lets the skin show are looked into, and only while the panel is open.
//! - The window is only there while its part is to be seen in full and stands still. The picture below it moves along.
mod handler;
mod show;
mod trust;

use crate::app::App;
use crate::draw::{Lies, Spot};
use reshell_skin::Origin;
pub use show::{Got, picture as picture_of};
use show::{Show, Way};
use smooth_compose::Bitmap;
use smooth_shapes::Rect;
use std::collections::BTreeSet;
use std::time::{Duration, Instant};
use windows::Win32::Foundation::RECT;

/// A part that has not moved for this long has arrived.
const STILL: Duration = Duration::from_millis(15);

/// All files that are looked into in one panel.
#[derive(Default)]
pub struct Sights(Vec<Sight>);

struct Sight {
    /// Of the part.
    key: String,
    file: u64,
    show: Show,
    /// Where the part is, and since when.
    last: Option<(RECT, Instant)>,
    /// Where the window of the handler is, if it is to be seen.
    up: Option<RECT>,
}

impl Sight {
    fn put(&mut self, to: Option<RECT>) {
        if self.show.ready() && self.up != to {
            self.show.place(to);
            self.up = to;
        }
    }
}

impl Sights {
    pub fn none(&self) -> bool {
        self.0.is_empty()
    }
    pub fn files(&self) -> impl Iterator<Item = u64> {
        self.0.iter().map(|s| s.file)
    }
    /// Whether somebody looks into this file at this part already.
    pub fn has(&self, key: &str, file: u64) -> bool {
        self.0.iter().any(|s| s.key == key && s.file == file)
    }
    pub fn holds(&self, window: isize) -> bool {
        self.0.iter().any(|s| s.show.holds(window))
    }
    pub fn raise(&self) {
        self.0.iter().filter(|s| s.up.is_some()).for_each(|s| s.show.raise());
    }
    pub fn hide(&mut self) {
        self.0.iter_mut().for_each(|s| s.put(None));
    }
    pub fn clear(&mut self) {
        self.0.clear();
    }
    /// The file that this news is about.
    fn of(&self, number: u64) -> Option<u64> {
        self.0.iter().find(|s| s.show.number == number).map(|s| s.file)
    }

    /// Let go of what is not among these any more, and put the rest in place. `off` is where the usable part of the screen
    /// begins on the desktop. True: something moves, so look again soon.
    pub fn follow(&mut self, spots: &[Spot], off: (f32, f32), now: Instant) -> bool {
        let at = |s: &Sight| spots.iter().find(|p| p.key == s.key && p.lies == Lies::File(s.file));
        self.0.retain(|s| at(s).is_some());
        let mut moves = false;
        for s in &mut self.0 {
            let Some(spot) = at(s) else { continue };
            let room = whole(spot.room.offset(off.0, off.1));
            if s.last.is_none_or(|l| l.0 != room) {
                s.last = Some((room, now));
            }
            // Two looks can follow each other at once, and see the same in the middle of a movement.
            let still = s.last.is_some_and(|l| now.duration_since(l.1) >= STILL);
            moves |= !still;
            let same = s.up.is_some_and(|u| size(&u) == size(&room));
            let to = (seen(spot) && (still || same)).then_some(room);
            s.put(to);
        }
        moves
    }
}

// shortcut: a window that would have to be cut off is not shown at all, only the picture below it. Give it a region once a
// skin puts a preview into something that scrolls.
fn seen(s: &Spot) -> bool {
    let inside = |r: Rect, c: Rect| {
        r.x >= c.x - 0.5 && r.y >= c.y - 0.5 && r.right() <= c.right() + 0.5 && r.bottom() <= c.bottom() + 0.5
    };
    s.opacity > 0.99 && s.room.w >= 1.0 && s.room.h >= 1.0 && s.cut.is_none_or(|c| inside(s.room, c))
}

fn size(r: &RECT) -> (i32, i32) {
    (r.right - r.left, r.bottom - r.top)
}

fn whole(r: Rect) -> RECT {
    let px = |v: f32| v.round() as i32;
    RECT { left: px(r.x), top: px(r.y), right: px(r.right()), bottom: px(r.bottom()) }
}

impl App {
    /// After each new picture: begin to look into files that are new in a preview, and forget those that are gone.
    pub fn follow_previews(&mut self) {
        for i in 0..self.desk.views.len() {
            for (key, file, room) in self.desk.views[i].unseen() {
                let Some(way) = self.way_to(&key, file) else { continue };
                let show = Show::begin(way, room, self.desk.views[i].as_window());
                self.desk.views[i].sights.0.push(Sight { key, file, show, last: None, up: None });
            }
        }
        if self.desk.session.sights.is_empty() {
            return;
        }
        let its: BTreeSet<u64> = self.desk.views.iter().flat_map(|v| v.sights.files()).collect();
        let gone: Vec<u64> = self.desk.session.sights.difference(&its).copied().collect();
        self.desk.session.sights = &self.desk.session.sights & &its;
        for id in gone {
            if !self.desks().any(|d| d.session.sights.contains(&id)) {
                self.pictures.remove(&id);
            }
        }
    }

    /// Where the file is that the part with this key is about. `None`: there is nothing in it to show, or the skin may not.
    fn way_to(&self, key: &str, id: u64) -> Option<Way> {
        let skin = self.desk.live.skin();
        let (feed, place, f) = self.desk.session.file(skin, key)?;
        let from = &skin.feed(&feed)?.from;
        if f.folder || f.id != id || !self.desk.may_see(from) {
            return None;
        }
        match from {
            // The skin was checked for this, but it costs nothing to be sure.
            Origin::Folder { folder, .. } if skin.asks.folders.contains(folder) => {
                Some((folder.clone(), f.place(place), f.file.clone()))
            }
            Origin::Search { folders, .. } => {
                let (root, inside) = self.hub.sources.cards().find(|c| c.id == id)?.found.clone()?;
                folders.contains(&root).then(|| (root, inside, f.file.clone()))
            }
            _ => None,
        }
    }

    pub fn looked(&mut self, number: u64, got: Got) {
        let of = |d: &crate::desk::Desk| d.views.iter().find_map(|v| v.sights.of(number));
        // Nobody looks at it any more.
        let Some((d, file)) = self.desks_mut().find_map(|d| of(d).map(|f| (d, f))) else { return };
        d.changed = true;
        if let Got::Picture(i) = got {
            d.session.sights.insert(file);
            self.pictures.insert(file, (0, Bitmap::new(i.w, i.h, i.bgra)));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use smooth_shapes::rect;

    #[test]
    fn the_window_is_there_only_when_all_of_its_part_is() {
        let room = rect(10.0, 10.0, 100.0, 80.0);
        let spot = Spot { key: "a".into(), lies: Lies::File(1), room, cut: None, opacity: 1.0 };
        assert!(seen(&spot));
        assert!(!seen(&Spot { opacity: 0.5, ..spot.clone() }));
        assert!(seen(&Spot { cut: Some(room), ..spot.clone() }));
        assert!(!seen(&Spot { cut: Some(rect(10.0, 20.0, 100.0, 80.0)), ..spot.clone() }));
        assert!(!seen(&Spot { room: rect(10.0, 10.0, 0.0, 80.0), ..spot }));
    }
}
