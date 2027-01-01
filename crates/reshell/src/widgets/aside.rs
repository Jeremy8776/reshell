//! Room between widgets when no hand is at work. One can get larger by itself, such as a calendar with more events on this
//! day, one can come up where another one is, and places from before can lie on each other. Then those in the way step aside,
//! and go home again as soon as there is room.
//!
//! Invariants:
//! - Only the place that the person or the skin gave is home, and only that is kept on the disk. Everything is worked out anew
//!   from there and from the sizes of now, so it is the same after a restart.
//! - Whoever is pinned stays. Of all others the upper stays and the lower goes. So one that grows does not jump away under the
//!   mouse, the whole column below it goes down, and it is back when that one shrinks.
//! - A group goes as one.
//! - What the person has laid on another one with Shift stays there, and so do panels that one skin has laid on each other.
//! - Nothing of this happens while the hand has a widget, see `carry.rs` for that.
use super::carry::{GIVE, Moves, Was};
use super::space::{bounds, meet, nearest, overlap, rows};
use super::{Widget, has_widgets, seen};
use crate::app::App;
use crate::bonds::Bar;
use reshell_skin::{Rect, joined};
use std::hash::{DefaultHasher, Hash, Hasher};

/// It goes around a third one only if that is not more than this many times as far as pushing it on.
const AROUND: f32 = 2.0;

/// A widget at home, for the pure part.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Piece {
    home: Rect,
    /// It makes way for nobody.
    fixed: bool,
    /// The person has given it its place, and not only its skin.
    placed: bool,
    /// It was lined up with others, so the gap counts. Otherwise only what really lies on each other is in the way, or places
    /// from before would all be changed.
    exact: bool,
    /// It lies on others because the person wants that.
    over: bool,
    /// Those with the same number go together.
    group: usize,
    skin: usize,
}

/// Somebody has stepped aside.
#[derive(Debug)]
pub struct Aside {
    who: Bar,
    /// Where it belongs, for its skin and on the screen.
    was: Was,
    home: (f32, f32),
    /// Where it is for its skin now. If that is another place, somebody else has moved it, and it belongs there.
    now: Was,
    zoom: f32,
}

/// Whether the second has to care about the first at all.
fn minds(a: &Piece, b: &Piece) -> bool {
    !a.over && !b.over && (a.placed || b.placed || a.skin != b.skin)
}

/// How far all of `unit` have to go together, beside what is `taken` and if possible beside the homes of those that `follow`.
fn way(
    all: &[Piece],
    unit: &[usize],
    at: &[Rect],
    taken: &[usize],
    follow: &[usize],
    area: (f32, f32),
) -> (f32, f32) {
    let none = (0.0, 0.0);
    let moved = |i: usize| at[i] != all[i].home;
    let pairs = |with: &[usize]| -> Vec<(usize, usize)> {
        let both = unit.iter().flat_map(|u| with.iter().map(move |t| (*u, *t)));
        both.filter(|(u, t)| minds(&all[*u], &all[*t])).collect()
    };
    let hard = pairs(taken);
    let in_the_way = |(u, t): &(usize, usize)| {
        let even = all[*u].exact && all[*t].exact || moved(*u) || moved(*t);
        if even { meet(at[*u], at[*t]) } else { overlap(at[*u], at[*t]) }
    };
    let Some(whole) = unit.iter().map(|u| at[*u]).reduce(joined) else { return none };
    if !hard.iter().any(in_the_way) {
        return none;
    }
    let room = bounds(whole, area);
    let bars = |pairs: &[(usize, usize)]| -> Vec<Rect> {
        pairs.iter().map(|(u, t)| super::space::barred(at[*u], at[*t])).collect()
    };
    let mut bars_all = bars(&hard);
    let push = nearest(none, room, &bars_all);
    bars_all.extend(bars(&pairs(follow)));
    let around = nearest(none, room, &bars_all);
    let far = |w: (f32, f32)| w.0.hypot(w.1);
    match (push, around) {
        (Some(p), Some(a)) if far(a) > AROUND * far(p) => p,
        (_, Some(a)) => a,
        (Some(p), None) => p,
        // There is no room anywhere, so it stays.
        (None, None) => none,
    }
}

/// How far each of these is from home, on a screen of this size.
fn arrange(all: &[Piece], area: (f32, f32)) -> Vec<(f32, f32)> {
    let mut at: Vec<Rect> = all.iter().map(|p| p.home).collect();
    let mut units: Vec<Vec<usize>> = vec![];
    for i in rows(&at) {
        match units.iter_mut().find(|u| all[u[0]].group == all[i].group) {
            Some(u) => u.push(i),
            None => units.push(vec![i]),
        }
    }
    // The order of the places stays within each of these.
    units.sort_by_key(|u| !u.iter().any(|i| all[*i].fixed));
    let mut taken: Vec<usize> = vec![];
    for (n, unit) in units.iter().enumerate() {
        if !unit.iter().any(|i| all[*i].fixed) {
            // First those of a group among themselves, because one of them can have grown.
            for (k, i) in unit.iter().enumerate().skip(1) {
                let by = way(all, &[*i], &at, &unit[..k], &[], area);
                at[*i] = at[*i].offset(by.0, by.1);
            }
            let follow: Vec<usize> = units[n + 1..].iter().flatten().copied().collect();
            let by = way(all, unit, &at, &taken, &follow, area);
            unit.iter().for_each(|i| at[*i] = at[*i].offset(by.0, by.1));
        }
        taken.extend(unit);
    }
    at.iter().zip(all).map(|(a, p)| (a.x - p.home.x, a.y - p.home.y)).collect()
}

impl App {
    /// Something that is another one as soon as a widget has another size or place, or comes or goes.
    fn look_of_widgets(&self) -> u64 {
        let mut h = DefaultHasher::new();
        for d in self.skins().filter(|d| has_widgets(d)) {
            for (v, (_, s)) in d.views.iter().filter_map(|v| Some((v, seen(d, v)?))) {
                let (r, area) = (s.body.rect, v.screen.area());
                let all = [s.rest.0, s.rest.1, r.w, r.h, d.zoom, v.screen.scale, area.0, area.1];
                (&d.file, &v.key, v.through, all.map(f32::to_bits)).hash(&mut h);
            }
        }
        h.finish()
    }

    /// Whoever lies on another one steps aside, and whoever has done so goes home if there is room. True: the panels have to be
    /// brought up to date once more.
    pub fn settle_widgets(&mut self) -> bool {
        self.widgets.easing.clear();
        if self.widgets.carried.is_some() {
            return false;
        }
        let look = self.look_of_widgets();
        if self.widgets.look.replace(look) == Some(look) {
            return false;
        }
        self.forget_strays();
        let all: Vec<Widget> = self.widgets().into_iter().filter(|w| w.moves || w.pinned).collect();
        let mut kinds: Vec<(isize, reshell_skin::Layer)> = vec![];
        all.iter().map(|w| (w.screen, w.layer)).for_each(|k| {
            if !kinds.contains(&k) {
                kinds.push(k);
            }
        });
        for (screen, layer) in kinds {
            let Some(area) = self.screens.iter().find(|s| s.id == screen).map(|s| s.area()) else { continue };
            let its: Vec<&Widget> = all.iter().filter(|w| (w.screen, w.layer) == (screen, layer)).collect();
            let pieces: Vec<Piece> = (0..its.len()).map(|i| self.piece(&its, i)).collect();
            for ((w, p), by) in its.iter().zip(&pieces).zip(arrange(&pieces, area)) {
                self.step(w, (p.home.x, p.home.y), by);
            }
        }
        !self.widgets.easing.is_empty()
    }

    fn piece(&mut self, its: &[&Widget], i: usize) -> Piece {
        let w = its[i];
        let aside = self.widgets.aside.iter().find(|a| a.who == w.who).map(|a| (a.home, a.was.laid));
        let (home, exact) = aside.unwrap_or_else(|| ((w.at.x, w.at.y), self.was(&w.who).laid));
        let group = self.kept.group_of(&w.who);
        Piece {
            home: Rect { x: home.0, y: home.1, ..w.at },
            fixed: w.pinned,
            placed: self.kept.knows(&w.who),
            exact,
            over: self.kept.tie_of(&w.who).over,
            group: its.iter().position(|o| group.contains(&o.who)).unwrap_or(i),
            skin: its.iter().position(|o| o.who.file() == w.who.file()).unwrap_or(i),
        }
    }

    /// This one belongs this far from its home now.
    fn step(&mut self, w: &Widget, home: (f32, f32), by: (f32, f32)) {
        let before = self.widgets.aside.iter().position(|a| a.who == w.who);
        if by == (0.0, 0.0) {
            if let Some(a) = before.map(|i| self.widgets.aside.remove(i)) {
                self.put(&a.who, a.was);
                self.widgets.easing.push(a.who);
            }
            return;
        }
        let Some(zoom) = self.desk_of(&w.who).map(|d| d.zoom) else { return };
        let now = Was { spot: Some(((home.0 + by.0) / zoom, (home.1 + by.1) / zoom)), laid: true };
        if before.is_some_and(|i| self.widgets.aside[i].now == now) {
            return;
        }
        let was = match before {
            Some(i) => self.widgets.aside.remove(i).was,
            None => self.was(&w.who),
        };
        self.put(&w.who, now);
        self.widgets.aside.push(Aside { who: w.who.clone(), was, home, now, zoom });
        self.widgets.easing.push(w.who.clone());
    }

    /// Those that somebody else has moved since are at home where they are. With another zoom it is worked out anew.
    fn forget_strays(&mut self) {
        for a in std::mem::take(&mut self.widgets.aside) {
            if self.was(&a.who) != a.now {
                continue;
            }
            if self.desk_of(&a.who).is_some_and(|d| d.zoom == a.zoom) {
                self.widgets.aside.push(a);
            } else {
                self.put(&a.who, a.was);
            }
        }
    }

    /// The places were just read again from what is kept, where everybody is at home. Whoever had stepped aside stays there
    /// until it is worked out anew, or it would start on its way home and turn round.
    pub fn stay_aside(&mut self) {
        self.widgets.look = None;
        for i in 0..self.widgets.aside.len() {
            let a = &self.widgets.aside[i];
            let (who, was, now, zoom) = (a.who.clone(), a.was, a.now, a.zoom);
            if self.was(&who) == was && self.desk_of(&who).is_some_and(|d| d.zoom == zoom) {
                self.put(&who, now);
            }
        }
    }

    /// From now on it belongs where it is.
    pub(super) fn at_home_here(&mut self, who: &Bar) {
        self.widgets.aside.retain(|a| a.who != *who);
    }

    /// The screens are others now, so everybody begins at home.
    pub fn all_home(&mut self) {
        for a in std::mem::take(&mut self.widgets.aside) {
            if self.was(&a.who) == a.now {
                self.put(&a.who, a.was);
            }
        }
    }

    /// How this panel of the skin at hand gets to its place when no hand is at work.
    pub(super) fn steps_aside(&self, panel: &str) -> Moves {
        let its = has_widgets(&self.desk) && self.widgets.easing.iter().any(|b| b.is(&self.desk.file, panel));
        Moves { place: its.then_some(GIVE), ..Moves::default() }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use reshell_skin::rect;

    const AREA: (f32, f32) = (1000.0, 800.0);
    const STAYS: (f32, f32) = (0.0, 0.0);

    /// Each with its own skin and group.
    fn pieces(all: &[Rect]) -> Vec<Piece> {
        let one = |(i, r): (usize, &Rect)| Piece {
            home: *r,
            fixed: false,
            placed: true,
            exact: false,
            over: false,
            group: i,
            skin: i,
        };
        all.iter().enumerate().map(one).collect()
    }
    fn calendar(high: f32) -> Rect {
        rect(100.0, 100.0, 434.0, high)
    }
    const NOTES: Rect = Rect { x: 180.0, y: 508.0, w: 300.0, h: 108.0 };
    const TASKS: Rect = Rect { x: 180.0, y: 624.0, w: 300.0, h: 100.0 };

    #[test]
    fn below_one_that_grows_all_go_down_and_come_back() {
        let at = |high| arrange(&pieces(&[calendar(high), NOTES, TASKS]), AREA);
        assert_eq!(at(400.0), [STAYS; 3]);
        assert_eq!(at(428.0), [STAYS, (0.0, 28.0), (0.0, 28.0)]);
        // The order in which they are known makes no difference.
        assert_eq!(
            arrange(&pieces(&[TASKS, NOTES, calendar(428.0)]), AREA),
            [(0.0, 28.0), (0.0, 28.0), STAYS]
        );
    }

    #[test]
    fn at_the_end_of_the_screen_it_goes_elsewhere_and_lies_on_nothing() {
        let all = pieces(&[calendar(600.0), NOTES, TASKS]);
        let by = arrange(&all, AREA);
        let at: Vec<Rect> = all.iter().zip(&by).map(|(p, b)| p.home.offset(b.0, b.1)).collect();
        assert_eq!(by[0], STAYS);
        assert!(!meet(at[0], at[1]) && !meet(at[0], at[2]) && !meet(at[1], at[2]), "{at:?}");
        assert!(at.iter().all(|r| r.x >= 0.0 && r.y >= 0.0 && r.right() <= AREA.0 && r.bottom() <= AREA.1));
    }

    #[test]
    fn places_from_before_that_only_come_near_stay() {
        let near = NOTES.offset(0.0, -6.0);
        assert_eq!(arrange(&pieces(&[calendar(400.0), near]), AREA), [STAYS; 2]);
        // Lined up by hand, the gap stays even when one grows a little.
        let mut all = pieces(&[calendar(405.0), NOTES]);
        all.iter_mut().for_each(|p| p.exact = true);
        assert_eq!(arrange(&all, AREA), [STAYS, (0.0, 5.0)]);
    }

    #[test]
    fn who_comes_first() {
        // Pinned, the lower one stays.
        let mut all = pieces(&[calendar(428.0), NOTES]);
        all[1].fixed = true;
        assert_eq!(arrange(&all, AREA), [(0.0, -28.0), STAYS]);
        // Whether the person has dragged one of them makes no difference.
        let mut all = pieces(&[calendar(428.0), NOTES]);
        all[0].placed = false;
        assert_eq!(arrange(&all, AREA), [STAYS, (0.0, 28.0)]);
        // Two that are pinned are left alone.
        all.iter_mut().for_each(|p| p.fixed = true);
        assert_eq!(arrange(&all, AREA), [STAYS; 2]);
    }

    #[test]
    fn what_lies_on_each_other_on_purpose_stays() {
        let mut all = pieces(&[calendar(428.0), NOTES]);
        all[1].over = true;
        assert_eq!(arrange(&all, AREA), [STAYS; 2]);
        let mut all = pieces(&[calendar(428.0), NOTES]);
        all.iter_mut().for_each(|p| (p.placed, p.skin) = (false, 0));
        assert_eq!(arrange(&all, AREA), [STAYS; 2]);
        // Once the person has moved one of them it is as with all others.
        all[0].placed = true;
        assert_eq!(arrange(&all, AREA), [STAYS, (0.0, 28.0)]);
    }

    #[test]
    fn a_group_goes_as_one_and_makes_room_within() {
        let beside = rect(600.0, 508.0, 100.0, 108.0);
        let mut all = pieces(&[calendar(428.0), NOTES, beside]);
        all[2].group = 1;
        assert_eq!(arrange(&all, AREA), [STAYS, (0.0, 28.0), (0.0, 28.0)]);
        // The one that grows is in the group itself.
        let mut all = pieces(&[calendar(428.0), NOTES, beside]);
        all.iter_mut().for_each(|p| p.group = 0);
        assert_eq!(arrange(&all, AREA), [STAYS, (0.0, 28.0), STAYS]);
    }

    #[test]
    fn it_goes_around_a_third_one_if_that_is_not_far() {
        // To the right it is 38, and there is one. Down it is 68, and that is free.
        let all = pieces(&[
            rect(100.0, 100.0, 130.0, 160.0),
            rect(200.0, 200.0, 100.0, 100.0),
            rect(310.0, 200.0, 50.0, 90.0),
        ]);
        assert_eq!(arrange(&all, AREA), [STAYS, (0.0, 68.0), STAYS]);
    }

    #[test]
    fn without_room_everything_stays() {
        let all = pieces(&[rect(0.0, 0.0, 990.0, 790.0), NOTES]);
        assert_eq!(arrange(&all, AREA), [STAYS; 2]);
        assert_eq!(arrange(&[], AREA), []);
    }
}
