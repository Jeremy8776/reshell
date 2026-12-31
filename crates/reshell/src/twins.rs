//! More than one window of the same panel, for `"another window"` in a skin. Each further one has a desk of its own, a twin of the
//! first: the same skin with values, scripts, folders and a size of its own, of which only that one panel is ever open.
//!
//! Invariants:
//! - A twin is there from the moment its window opens until that is closed. Nobody switches it on or off, and nothing about
//!   it is written down but what the skin remembers.
//! - Everything that is done for a skin as a whole, such as its shortcut, its bars or its page, is done for the first desk.
use crate::app::App;
use crate::desk::{Desk, Seat};
use reshell_skin::{Files, Record, Skin, Switch, Val, Whither};
use std::path::Path;
use windows::core::Result;

/// Further windows of one skin.
const MOST_TWINS: usize = 15;
/// So far from the one before, to the right and down.
const STEP: f32 = 32.0;

/// Where a window begins: its source, and the way down in the folder of that.
type Begin = Option<(String, Vec<String>)>;

/// A window that was asked for.
#[derive(Debug)]
pub struct Order {
    /// The number of the desk where that was.
    desk: usize,
    panel: String,
    at: Begin,
}

/// What makes a desk a twin.
pub struct Twin {
    /// The name of its panel.
    pub panel: String,
    /// Until its window has been opened.
    begin: Option<Begin>,
}

/// The values that are different now from what this desk had, and what the other windows of the skin should know of them. A list is
/// one for all of them, such as pins. How things are shown is a matter of each window.
fn shared(had: &Record, now: &Record) -> (Record, Record) {
    let new = now.iter().filter(|(n, v)| had.get(*n) != Some(v));
    let new: Record = new.map(|(n, v)| (n.clone(), v.clone())).collect();
    let lists = new.iter().filter(|v| matches!(v.1, Val::List(_)));
    let lists = lists.map(|(n, v)| (n.clone(), v.clone())).collect();
    (new, lists)
}

impl Desk {
    fn window_is_gone(&self) -> bool {
        let Some(t) = self.twin.as_ref().filter(|t| t.begin.is_none()) else { return false };
        let skin = self.live.skin();
        let open = skin.panel(&t.panel).is_some_and(|p| self.session.is_open(skin, p));
        !open && !self.views.iter().any(|v| v.shown())
    }

    /// What is remembered of this one now: all of it, what is new, and what of that all windows share.
    pub fn values_news(&mut self) -> Option<(Record, Record)> {
        let now = self.session.to_remember(self.live.skin());
        if now == self.remembers {
            return None;
        }
        let had = std::mem::replace(&mut self.remembers, now);
        Some(shared(&had, &self.remembers))
    }
}

fn closed_but(skin: &Skin, panel: &str) -> Vec<String> {
    skin.panels.iter().filter(|p| p.open || p.name == panel).map(|p| p.name.clone()).collect()
}

impl App {
    /// `"another window"` in the skin at hand. It is made when all desks are at home.
    pub fn another(&mut self, window: usize, at: Begin) {
        let Some(p) = self.desk.live.skin().panels.get(window) else { return };
        self.twins.push(Order { desk: self.desk.number, panel: p.name.clone(), at });
        self.desk.changed = true;
    }

    /// Make those that were asked for, and take away those whose window is closed.
    pub fn follow_twins(&mut self) -> Result<()> {
        for o in std::mem::take(&mut self.twins) {
            self.make_twin(o)?;
        }
        let gone: Vec<usize> = self.rest.iter().filter(|d| d.window_is_gone()).map(|d| d.timer()).collect();
        if !gone.is_empty() {
            gone.iter().for_each(|t| self.stop(*t));
            self.rest.retain(|d| !gone.contains(&d.timer()));
        }
        Ok(())
    }

    fn make_twin(&mut self, o: Order) -> Result<()> {
        let Some(from) = self.seat(|d| !d.own && d.number == o.desk).and_then(|s| self.desk_at(s)) else {
            return Ok(());
        };
        let Some(panel) = from.live.skin().panel(&o.panel).filter(|_| from.shown) else { return Ok(()) };
        let file = from.file.clone();
        if self.rest.iter().filter(|d| d.twin.is_some() && d.file == file).count() >= MOST_TWINS {
            return Ok(());
        }
        let mut d = Desk::new(file, from.live.skin().clone(), self.numbers + 1);
        d.live = from.live.clone();
        (d.on, d.read, d.ever) = (true, true, true);
        (d.zoom, d.through) = (from.zoom, from.through);
        d.look_up_needs();
        d.session.adopt(d.live.skin());
        for name in closed_but(d.live.skin(), &o.panel) {
            d.session.stay_closed(&name);
        }
        // Beside the one where it was asked for, and as large.
        let view = from.views.iter().find(|v| v.panel == panel);
        let (s, name) = (&from.session, &o.panel);
        let there =
            view.and_then(|v| v.scene.as_ref()).map(|s| s.body.rect.offset(s.body.look.x, s.body.look.y));
        let there = there.filter(|_| !s.full.contains(name)).map(|r| ((r.x, r.y), Some((r.w, r.h))));
        let there = there.or_else(|| Some((*s.spots.get(name)?, s.sizes.get(name).copied())));
        if let Some((spot, size)) = there {
            let spot = (spot.0 + STEP, spot.1 + STEP);
            d.session.spots.insert(name.clone(), spot);
            d.session.sizes.extend(size.map(|z| (name.clone(), z)));
            let home = view.map(|v| v.screen.id).or_else(|| s.home.get(name).map(|h| h.0));
            d.session.home.extend(home.map(|h| (name.clone(), (h, spot))));
        }
        d.twin = Some(Twin { panel: o.panel, begin: Some(o.at) });
        self.numbers += 1;
        let number = d.number;
        self.rest.push(d);
        self.settle_skins()?;
        let Some(seat) = self.seat(|d| d.number == number) else { return Ok(()) };
        self.at(seat, |a| a.open_twin(panel))
    }

    fn open_twin(&mut self, panel: usize) -> Result<()> {
        let begin = self.desk.twin.as_mut().and_then(|t| Some((t.panel.clone(), t.begin.take()?)));
        let Some((name, begin)) = begin else { return Ok(()) };
        self.desk.starting = false;
        // Opening it says where the mouse is, and it belongs beside the other one.
        let home = self.desk.session.home.get(&name).copied();
        self.key_panel(panel, Switch::On);
        self.desk.session.home.extend(home.map(|h| (name.clone(), h)));
        if let Some((feed, place)) = begin {
            self.desk.session.arrive(&name, &feed, place, Whither::Fresh);
        }
        self.desk.changed = true;
        Ok(())
    }

    /// The folder of a skin was read. All its windows show the new version.
    pub fn skin_read(&mut self, file: &Path, read: Files) -> Result<()> {
        // There may be none any more: the last word about a skin that was switched off.
        for s in self.seats() {
            if self.desk_at(s).is_some_and(|d| d.file == file) {
                let read = read.clone();
                self.at(s, |a| {
                    a.file(read);
                    Ok(())
                })?;
            }
        }
        Ok(())
    }

    /// The skin is switched off, or another file takes its place.
    pub fn end_twins(&mut self, file: &Path) {
        let its = |d: &Desk| d.twin.is_some() && d.file == file;
        self.rest.iter().filter(|d| its(d)).for_each(|d| self.stop(d.timer()));
        self.rest.retain(|d| !its(d));
    }

    /// Of all windows of the skin in this seat the one that was used last, if its panel is open.
    pub fn last_used(&self, seat: Seat, panel: &str) -> Seat {
        let Some(first) = self.desk_at(seat) else { return seat };
        let open = |d: &Desk| {
            let skin = d.live.skin();
            skin.panel(panel).is_some_and(|p| d.session.is_open(skin, p))
        };
        let its = self.seats().into_iter().filter_map(|s| Some((s, self.desk_at(s)?)));
        let its = its.filter(|(_, d)| d.file == first.file && d.shown && open(d));
        its.max_by_key(|(_, d)| d.used).map_or(seat, |s| s.0)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_list_is_one_for_all_windows() {
        let text = |t: &str| Val::Text(t.into());
        let pins = |n: &str| Val::List(vec![Record::from([("name".into(), text(n))])]);
        let had =
            Record::from([("view".into(), text("a")), ("pins".into(), pins("x")), ("on".into(), text("1"))]);
        let mut now = had.clone();
        assert_eq!(shared(&had, &now), Default::default());
        now.insert("view".into(), text("b"));
        assert_eq!(shared(&had, &now), (Record::from([("view".into(), text("b"))]), Record::new()));
        now.insert("pins".into(), pins("y"));
        let (new, lists) = shared(&had, &now);
        assert_eq!((new.len(), lists), (2, Record::from([("pins".into(), pins("y"))])));
    }
}
