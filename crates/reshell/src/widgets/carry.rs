//! Widgets in the hand, from its first step until it lets go.
//!
//! The others make way at once, and not only when the hand lets go. So the person sees the result all the time and can go
//! on until it is right, and nothing moves any more after that. Bars do the same. Because those that make way are on a soft
//! spring, a hand that only passes by hardly stirs them.
//!
//! Invariants:
//! - Everything is worked out anew from where all were when the hand took hold. So whoever has made way is exactly at home
//!   again once the hand has gone on.
//! - Where it will be is settled at every moment, and the picture follows on springs. So it can be let go or caught at any time.
//! - What is kept on the disk changes only when the hand lets go, and only for those that have moved.
//! - With Shift nothing snaps and nobody makes way.
use super::line_up::{Lined, guides, line_up, neighbour};
use super::space::{Stander, make_way, meet, settle};
use super::spacing::gaps;
use super::{Widget, has_widgets};
use crate::app::App;
use crate::bonds::{Bar, keeps_apart};
use crate::guides::Marks;
use crate::kept::At;
use reshell_skin::{Layer, Rect, Spring, joined};
use std::path::Path;
use windows::core::Result;

/// The timer for an offer to put widgets together, and how long the hand has to rest until it comes, in milliseconds.
pub const OFFER: usize = 18;
const RESTS: u32 = 600;

/// From the hand to the place nearby that it snaps to.
const SNAP: Spring = Spring::new(50.0, 0.85);
/// Those that go along: the nearest follows closely, and the furthest a little later. This far away is far.
const ALONG: [f32; 2] = [46.0, 30.0];
const FAR: f32 = 900.0;
/// Making way, and going home again.
pub(super) const GIVE: Spring = Spring::new(15.0, 0.82);
/// What the hand has let go.
const REST: Spring = Spring::new(24.0, 0.78);

/// Where the skin has a widget before the program moves it.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(super) struct Was {
    pub spot: Option<(f32, f32)>,
    pub laid: bool,
}

struct Other {
    who: Bar,
    stands: Stander,
    was: Was,
}

pub struct Carried {
    /// The one in the hand first. Where each of them was when the hand took hold.
    all: Vec<(Bar, Rect)>,
    others: Vec<Other>,
    layer: Layer,
    screen: isize,
    area: (f32, f32),
    /// How far the hand has carried it, and where it goes from there.
    by: (f32, f32),
    lined: Lined,
    /// It can be thrown, so it goes wherever the hand wants.
    flies: bool,
    /// Nothing holds it at the moment: it flies, or the hand has Shift.
    free: bool,
    /// The other one that it stands beside, and whether the hand has rested there.
    beside: Option<usize>,
    offered: bool,
    /// The hand has let go, and all of them are on their last way.
    over: bool,
}

/// How a panel gets to its place while widgets are carried.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Moves {
    pub hand: Option<(f32, f32)>,
    pub place: Option<Spring>,
    pub carried: bool,
}

impl Carried {
    /// How far all of them are from where they were.
    fn gone(&self) -> (f32, f32) {
        (self.by.0 + self.lined.by.0, self.by.1 + self.lined.by.1)
    }
    fn now(&self) -> Vec<Rect> {
        let by = self.gone();
        self.all.iter().map(|m| m.1.offset(by.0, by.1)).collect()
    }
    fn others_now(&self) -> Vec<Rect> {
        self.others.iter().map(|o| o.stands.home.offset(o.stands.away.0, o.stands.away.1)).collect()
    }
    /// On which screen they are, the lines that hold them there while the hand has them, and how far they are from the others.
    pub fn guides(&self, on_grid: bool) -> Option<(isize, Marks)> {
        let held = self.now().into_iter().reduce(joined).filter(|_| !self.over)?;
        // One that has made way is no longer where the line would begin.
        let there = self.others.iter().filter(|o| o.stands.away == (0.0, 0.0));
        let there: Vec<Rect> = there.map(|o| o.stands.home).collect();
        let lines = if self.free { vec![] } else { guides(held, &there, self.area, on_grid) };
        // Those that have made way count here, where they are now.
        Some((self.screen, Marks { lines, gaps: gaps(held, &self.others_now(), self.area) }))
    }
    /// Those that are one group if the hand lets go now.
    pub fn would_join(&self) -> Vec<Bar> {
        let Some(o) = self.beside.filter(|_| self.offered).and_then(|i| self.others.get(i)) else {
            return vec![];
        };
        self.all.iter().map(|m| m.0.clone()).chain([o.who.clone()]).collect()
    }

    fn moves(&self, skin: &Path, panel: &str, zoom: f32) -> Moves {
        let is = |b: &Bar| b.is(skin, panel);
        let Some(i) = self.all.iter().position(|m| is(&m.0)) else {
            let place = self.others.iter().any(|o| is(&o.who)).then_some(GIVE);
            return Moves { place, ..Moves::default() };
        };
        if self.over {
            return Moves { place: Some(REST), ..Moves::default() };
        }
        let (at, first) = (self.all[i].1, self.all[0].1);
        if i == 0 {
            let hand = ((at.x + self.by.0) / zoom, (at.y + self.by.1) / zoom);
            return Moves { hand: Some(hand), place: Some(SNAP), carried: false };
        }
        let far = ((at.cx() - first.cx()).hypot(at.cy() - first.cy()) / FAR).min(1.0);
        let place = Spring::new(ALONG[0] + (ALONG[1] - ALONG[0]) * far, 0.8);
        Moves { hand: None, place: Some(place), carried: true }
    }
}

impl App {
    /// How this panel of the skin at hand gets to its place.
    pub fn widget_moves(&self, panel: &str) -> Moves {
        let c = self.widgets.carried.as_ref().filter(|_| has_widgets(&self.desk));
        c.map_or_else(|| self.steps_aside(panel), |c| c.moves(&self.desk.file, panel, self.desk.zoom))
    }

    pub(super) fn was(&mut self, who: &Bar) -> Was {
        let s = self.desk_of(who).map(|d| &d.session);
        s.map_or(Was::default(), |s| Was {
            spot: s.spots.get(&who.panel).copied(),
            laid: s.laid.contains(&who.panel),
        })
    }
    pub(super) fn put(&mut self, who: &Bar, to: Was) {
        let Some(d) = self.desk_of(who) else { return };
        let s = &mut d.session;
        let before = Was { spot: s.spots.get(&who.panel).copied(), laid: s.laid.contains(&who.panel) };
        if before == to {
            return;
        }
        match to.spot {
            Some(at) => _ = s.spots.insert(who.panel.clone(), at),
            None => _ = s.spots.remove(&who.panel),
        }
        if to.laid {
            s.laid.insert(who.panel.clone());
        } else {
            s.laid.remove(&who.panel);
        }
        d.changed = true;
    }
    /// Put its upper left corner exactly there.
    fn lay(&mut self, who: &Bar, at: (f32, f32)) {
        let Some(zoom) = self.desk_of(who).map(|d| d.zoom) else { return };
        self.put(who, Was { spot: Some((at.0 / zoom, at.1 / zoom)), laid: true });
    }

    /// The hand begins to pull the widget in this view. False: it is none.
    pub fn carry_widget(&mut self, view: usize) -> bool {
        self.drop_carried();
        let Some(held) = self.widget_at(view) else { return false };
        let chosen = self.widgets.chosen.contains(&held.who);
        if !chosen && keeps_apart() && self.kept.group_of(&held.who).len() > 1 {
            // Shift pulls it out of its group, as it does with bars.
            self.kept.leave(&held.who);
        }
        let with = if chosen { self.widgets.chosen.clone() } else { self.kept.group_of(&held.who) };
        let all = self.widgets();
        let goes =
            |w: &&Widget| w.who != held.who && w.moves && w.screen == held.screen && with.contains(&w.who);
        let mut mine = vec![(held.who.clone(), held.at)];
        mine.extend(all.iter().filter(goes).map(|w| (w.who.clone(), w.at)));
        let panel = &self.desk.live.skin().panels[self.desk.views[view].panel];
        let flies = panel.throw.is_some() && mine.len() == 1;
        self.widgets.carried = Some(Carried {
            all: mine,
            others: vec![],
            layer: held.layer,
            screen: held.screen,
            area: (0.0, 0.0),
            by: (0.0, 0.0),
            lined: Lined::default(),
            flies,
            free: true,
            beside: None,
            offered: false,
            over: false,
        });
        self.look_around(held.screen);
        true
    }

    /// Who else is on the screen where the hand is.
    fn look_around(&mut self, screen: isize) {
        let Some(c) = &self.widgets.carried else { return };
        let area = self.screens.iter().find(|s| s.id == screen).map_or((0.0, 0.0), |s| s.area());
        let mine: Vec<Bar> = c.all.iter().map(|m| m.0.clone()).collect();
        let all = self.widgets();
        let layer = c.layer;
        let there = |w: &Widget| w.screen == screen && w.layer == layer && !mine.contains(&w.who);
        let others = all.into_iter().filter(there).map(|w| Other {
            was: self.was(&w.who),
            stands: Stander { home: w.at, away: (0.0, 0.0), fixed: !w.moves },
            who: w.who,
        });
        let others = others.collect();
        if let Some(c) = &mut self.widgets.carried {
            (c.others, c.screen, c.area) = (others, screen, area);
        }
    }

    /// The one in the hand is on another screen now. All the others go there as well, and whoever has made way on the old one
    /// goes home.
    pub fn widgets_cross(&mut self, to: isize, mouse: (f32, f32)) {
        self.ways_back();
        let Some(c) = &self.widgets.carried else { return };
        let along: Vec<Bar> = c.all[1..].iter().map(|m| m.0.clone()).collect();
        for b in along {
            let Some(d) = self.desk_of(&b) else { continue };
            let skin = d.live.skin();
            let its = |p: usize| skin.panels.get(p).is_some_and(|p| p.name == b.panel);
            // It does not glide across the screens but is simply there, like the one in the hand.
            let gone: Vec<String> = d.views.iter().filter(|v| its(v.panel)).map(|v| v.key.clone()).collect();
            d.views.retain(|v| !its(v.panel));
            let new = format!("{}@{to}", b.panel);
            gone.iter().for_each(|old| d.session.cross(old, &new));
            d.session.home.insert(b.panel.clone(), (to, mouse));
            (d.starting, d.changed) = (true, true);
        }
        self.look_around(to);
    }

    /// The hand has the widget at this place, in pixels of its skin.
    pub fn carry_on(&mut self, spot: (f32, f32)) {
        let (zoom, grid, shift) = (self.desk.zoom, self.grid.snaps, keeps_apart());
        let Some(c) = &mut self.widgets.carried else { return };
        let (first, before) = (c.all[0].1, c.now());
        c.by = (spot.0 * zoom - first.x, spot.1 * zoom - first.y);
        let held: Vec<Rect> = c.all.iter().map(|m| m.1.offset(c.by.0, c.by.1)).collect();
        let homes: Vec<Rect> = c.others.iter().map(|o| o.stands.home).collect();
        let free = c.flies || shift;
        c.free = free;
        c.lined = match held.iter().copied().reduce(joined) {
            Some(all) if !free => line_up(all, &homes, c.area, grid),
            _ => Lined::default(),
        };
        let held = c.now();
        let stands: Vec<Stander> = c.others.iter().map(|o| o.stands).collect();
        let ways = if shift { vec![None; stands.len()] } else { make_way(&held, &stands, c.area) };
        for (o, way) in c.others.iter_mut().zip(ways) {
            o.stands.away = way.unwrap_or_default();
        }
        let near = neighbour(&held, &c.others_now()).filter(|i| !free && !c.others[*i].stands.fixed);
        // The hand has to rest in one place.
        let rests = near == c.beside && held == before;
        c.beside = near;
        if !rests {
            let offered = std::mem::take(&mut c.offered);
            let (first, other) = (c.all[0].0.clone(), near.map(|i| c.others[i].who.clone()));
            let waits = other.is_some_and(|o| !self.kept.group_of(&o).contains(&first));
            if waits {
                self.timer(OFFER, RESTS)
            } else {
                self.stop(OFFER)
            }
            if offered {
                self.mark_widgets();
            }
        }
        self.show_carried();
    }

    /// Tell the skins where theirs are now.
    fn show_carried(&mut self) {
        let Some(c) = &self.widgets.carried else { return };
        let all: Vec<(Bar, Rect)> = c.all.iter().map(|m| m.0.clone()).zip(c.now()).collect();
        all.iter().for_each(|(who, r)| self.lay(who, (r.x, r.y)));
        self.show_others();
    }
    fn show_others(&mut self) {
        let Some(c) = &self.widgets.carried else { return };
        let all = c.others.iter().zip(c.others_now());
        let all: Vec<(Bar, bool, Rect, Was)> =
            all.map(|(o, r)| (o.who.clone(), o.stands.away != (0.0, 0.0), r, o.was)).collect();
        for (who, away, r, was) in all {
            if away { self.lay(&who, (r.x, r.y)) } else { self.put(&who, was) }
        }
    }

    /// The hand has rested beside another one.
    pub fn offer_group(&mut self) {
        self.stop(OFFER);
        if let Some(c) = self.widgets.carried.as_mut().filter(|c| !c.over && c.beside.is_some()) {
            c.offered = true;
            self.mark_widgets();
        }
    }

    /// Whoever has made way goes back.
    fn ways_back(&mut self) {
        let Some(c) = &mut self.widgets.carried else { return };
        let away = c.others.iter_mut().filter(|o| o.stands.away != (0.0, 0.0));
        let all: Vec<(Bar, Was)> = away
            .map(|o| {
                o.stands.away = (0.0, 0.0);
                (o.who.clone(), o.was)
            })
            .collect();
        all.into_iter().for_each(|(who, was)| self.put(&who, was));
    }

    /// The hand lost them without letting go: a screen has gone, or the skin is another one now.
    pub fn drop_carried(&mut self) {
        if self.widgets.carried.as_ref().is_some_and(|c| !c.over) {
            self.ways_back();
        }
        if self.widgets.carried.take().is_some() {
            self.stop(OFFER);
            self.mark_widgets();
        }
    }

    /// The hand lets go of the widget of the skin at hand with this key. `speed` is that of the hand. False: no widget is in it.
    pub fn set_down(&mut self, key: &str, speed: (f32, f32)) -> Result<bool> {
        self.stop(OFFER);
        if self.widgets.carried.as_ref().is_none_or(|c| c.over) {
            return Ok(false);
        }
        let flew = self.throw_widget(key, speed)?;
        let Some(c) = &mut self.widgets.carried else { return Ok(false) };
        let shift = keeps_apart() && !flew;
        if !flew && !shift {
            // It can have passed over some that are pinned, or have no room to go to. There it can not stay.
            let held = c.now();
            let stands: Vec<Stander> = c.others.iter().map(|o| o.stands).collect();
            let ways = make_way(&held, &stands, c.area);
            let firm = stands.iter().zip(ways).filter(|(s, w)| s.fixed || w.is_none()).map(|s| s.0.home);
            let firm: Vec<Rect> = firm.collect();
            let by = settle(&held, &firm, c.area).unwrap_or_default();
            if by != (0.0, 0.0) {
                c.lined = Lined { by: (c.lined.by.0 + by.0, c.lined.by.1 + by.1), exact: true };
                c.offered = false;
            }
        }
        if !shift {
            let (held, stands) = (c.now(), c.others.iter().map(|o| o.stands).collect::<Vec<_>>());
            for (o, way) in c.others.iter_mut().zip(make_way(&held, &stands, c.area)) {
                o.stands.away = way.unwrap_or_default();
            }
        }
        if !flew {
            self.show_carried();
        }
        self.keep_carried(flew, shift);
        self.widgets.carried.iter_mut().for_each(|c| (c.over, c.offered) = (true, false));
        self.mark_widgets();
        Ok(true)
    }

    /// A single one that can be thrown flies, to a place where it lies on nothing that can not make way. False: it does not.
    fn throw_widget(&mut self, key: &str, speed: (f32, f32)) -> Result<bool> {
        let Some(c) = self.widgets.carried.as_ref().filter(|c| c.flies && self.effects.animation) else {
            return Ok(false);
        };
        let (zoom, size) = (self.desk.zoom, c.all[0].1);
        let firm = c.others.iter().filter(|o| o.stands.fixed).map(|o| o.stands.home);
        let firm: Vec<Rect> = firm.collect();
        let clear = |spot: (f32, f32)| {
            let r = Rect { x: spot.0 * zoom, y: spot.1 * zoom, ..size };
            !firm.iter().any(|f| meet(r, *f))
        };
        if !self.land(key, speed, &clear)? {
            return Ok(false);
        }
        let panel = self.widgets.carried.as_ref().map(|c| c.all[0].0.panel.clone()).unwrap_or_default();
        let spot = self.desk.session.spots.get(&panel).copied();
        if let (Some(c), Some(s)) = (&mut self.widgets.carried, spot) {
            (c.by, c.lined) = ((s.0 * zoom - size.x, s.1 * zoom - size.y), Lined::default());
            let (held, stands) = (c.now(), c.others.iter().map(|o| o.stands).collect::<Vec<_>>());
            for (o, way) in c.others.iter_mut().zip(make_way(&held, &stands, c.area)) {
                o.stands.away = way.unwrap_or_default();
            }
            self.show_others();
        }
        Ok(true)
    }

    /// Write down where all of them are now.
    fn keep_carried(&mut self, flew: bool, shift: bool) {
        let Some(c) = &self.widgets.carried else { return };
        let Some(screen) = self.screens.iter().find(|s| s.id == c.screen).map(|s| s.name) else { return };
        let (now, others) = (c.now(), c.others_now());
        let moved = c.others.iter().zip(&others).filter(|(o, _)| o.stands.away != (0.0, 0.0));
        let mut todo: Vec<(Bar, At)> = moved.map(|(o, r)| (o.who.clone(), At::Laid(r.x, r.y))).collect();
        let join = c.would_join();
        if let Some(i) = c.beside.filter(|_| !join.is_empty()) {
            // A group needs to know where each of them is.
            todo.push((join[join.len() - 1].clone(), At::Laid(others[i].x, others[i].y)));
        }
        todo.extend(c.all.iter().zip(&now).skip(1).map(|(m, r)| (m.0.clone(), At::Laid(r.x, r.y))));
        // Where only the grid holds it, it is kept where the hand left it. So it can go back there without the grid.
        let loose = !c.lined.exact && !shift && c.all.len() == 1;
        let first = c.all[0].1;
        let on = |at: f32, long: f32, all: f32| at.clamp(0.0, (all - long).max(0.0));
        let raw = (on(first.x + c.by.0, first.w, c.area.0), on(first.y + c.by.1, first.h, c.area.1));
        todo.push((
            c.all[0].0.clone(),
            if loose { At::Free(raw.0, raw.1) } else { At::Laid(now[0].x, now[0].y) },
        ));
        let (by, seen): (_, Vec<Bar>) = (c.gone(), c.all.iter().map(|m| m.0.clone()).collect());
        let on = |r: &Rect| shift && others.iter().any(|o| meet(*r, *o));
        let over: Vec<Bar> =
            c.all.iter().zip(&now).filter(|(_, r)| on(r)).map(|(m, _)| m.0.clone()).collect();
        for (who, at) in &todo {
            self.kept.keep(who.file(), &who.panel, screen, *at);
            self.kept.lies_over(who, over.contains(who));
            self.at_home_here(who);
        }
        if !flew {
            let groups: Vec<Bar> = seen.iter().flat_map(|b| self.kept.group_of(b)).collect();
            let there = self.widgets();
            let can_be_seen = |b: &Bar| seen.contains(b) || there.iter().any(|w| w.who == *b);
            let hidden: Vec<Bar> = groups.into_iter().filter(|b| !can_be_seen(b)).collect();
            self.kept.carry_along(&hidden, screen, by);
        }
        if !join.is_empty() {
            self.kept.group(&join);
        }
        for (who, _) in &todo {
            // Also when it stays exactly there: its window for the mouse has to catch up.
            self.desk_of(who).into_iter().for_each(|d| d.changed = true);
        }
        self.places_changed();
    }

    /// Before the panels are brought up to date: the hand may have lost them.
    pub fn follow_carried(&mut self) {
        if self.widgets.carried.as_ref().is_some_and(|c| !c.over)
            && !self.skins().any(|d| d.hold.moves_panel())
        {
            self.drop_carried();
        }
    }
    /// And after that: everything is on its last way, and the next one begins anew.
    pub fn end_carried(&mut self) {
        if self.widgets.carried.as_ref().is_some_and(|c| c.over) {
            self.widgets.carried = None;
        }
        self.follow_choice();
    }
}
