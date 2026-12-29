//! Arranges the windows of other programs, as a skin describes it: zones to drop them into, or a layout that places them by
//! itself. The design is in `docs/WINDOWS.md`, the arithmetic in `reshell_skin`.
//!
//! - Nothing moves without the permission of the person. The first skin that was switched on and has it arranges a screen.
//! - A window is moved only when its place is another one than before, or after the person has dragged it. So we never
//!   fight with a program that wants to be somewhere else.
//! - Every window that was moved goes back to where it was when nobody arranges its screen any more, and when Reshell quits.
//!   Unless the person has moved it since.
mod book;
mod drag;
mod glide;
mod mover;
mod shown;

pub use shown::{EDGE, INSIDE, Places};

use crate::app::App;
use crate::apps::{self, Found};
use crate::open_windows::Known;
use crate::screens::Screen;
use book::{Book, Held, Open};
use mover::Home;
use reshell_skin::{Arrangement, Rect, Spring};
use std::collections::HashMap;
use windows::Win32::Foundation::RECT;

/// Programs place themselves a moment after they appear, or take another size than they were given.
const SETTLES_MS: u32 = 200;
/// How often a window is told the same again.
const TRIES: u8 = 2;

pub const SETTLE: usize = 12;
pub const DRAG: usize = 13;

/// Who arranges a screen, and how.
#[derive(Clone, Debug, PartialEq)]
struct Plan {
    screen: Screen,
    /// The number of the desk of the skin.
    desk: usize,
    how: Arrangement,
}

/// A window has to go to a place.
struct Order {
    id: isize,
    /// The lasting name of the screen.
    screen: u64,
    zone: Option<String>,
    to: RECT,
    /// Where it was, if somebody has looked already.
    home: Option<Home>,
    /// How it glides there.
    moves: Option<Spring>,
}

#[derive(Default)]
pub struct Tiling {
    plans: Vec<Plan>,
    book: Book,
    drag: Option<drag::Drag>,
    glides: glide::Glides,
    /// Where the windows were when we last looked.
    last: HashMap<isize, Home>,
    /// Windows, screens or plans are different, so some window may belong somewhere else.
    pub due: bool,
}

impl Plan {
    fn places(&self, windows: usize) -> Vec<Rect> {
        self.how.places(self.screen.area(), windows)
    }
    /// From pixels of the skin to those of the desktop. Each edge is rounded for itself, so gaps stay as wide as each other.
    fn real(&self, r: Rect) -> RECT {
        let s = &self.screen;
        let px = |from: i32, v: f32| from + (v * s.scale).round() as i32;
        RECT {
            left: px(s.work.left, r.x),
            top: px(s.work.top, r.y),
            right: px(s.work.left, r.right()),
            bottom: px(s.work.top, r.bottom()),
        }
    }
    fn is_layout(&self) -> bool {
        self.how.is_layout()
    }
    /// Whether a window that was placed under another plan can go on under this one.
    fn takes_over(&self, h: &Held, from: Option<&Plan>) -> bool {
        match &h.zone {
            _ if self.is_layout() => true,
            Some(z) => from.is_some_and(|f| f.desk == self.desk) && self.how.zone(z).is_some(),
            None => false,
        }
    }
}

impl App {
    /// The skin that arranges this screen: the first one that was switched on, has something for it and may do so.
    fn arranger(&self, number: usize, s: &Screen) -> Option<(usize, &Arrangement)> {
        self.seats().into_iter().filter_map(|s| self.desk_at(s)).find_map(|d| {
            if !d.shown || d.leave != Some(true) || d.twin.is_some() {
                return None;
            }
            let its = d.live.skin().windows.iter().find(|a| a.screens.holds(number, s.primary));
            its.map(|a| (d.number, a))
        })
    }

    /// The name of the skin that has a screen which the chosen one would arrange, because it was on first.
    pub fn arranges_instead(&self) -> Option<String> {
        let mine = &self.desk.live.skin().windows;
        self.screens.iter().enumerate().find_map(|(i, s)| {
            let wants = mine.iter().any(|a| a.screens.holds(i + 1, s.primary));
            let (number, _) = self.arranger(i + 1, s).filter(|a| wants && a.0 != self.desk.number)?;
            self.skins().find(|d| d.number == number).map(|d| d.live.skin().name.clone())
        })
    }

    /// Put every window where it belongs now. Without anything new this only compares.
    pub fn follow_tiling(&mut self) {
        let now = || {
            let all = self.screens.iter().enumerate();
            all.filter_map(|(i, s)| self.arranger(i + 1, s).map(|(desk, how)| (s, desk, how)))
        };
        if !now().eq(self.tiling.plans.iter().map(|p| (&p.screen, p.desk, &p.how))) {
            let new = now().map(|(s, desk, how)| Plan { screen: *s, desk, how: how.clone() }).collect();
            self.change_plans(new);
        }
        if self.tiling.due && self.tiling.drag.is_none() {
            self.tiling.due = false;
            self.arrange_windows();
        }
    }

    fn change_plans(&mut self, new: Vec<Plan>) {
        let old = std::mem::replace(&mut self.tiling.plans, new);
        let t = &mut self.tiling;
        let on = |all: &[Plan], name| all.iter().find(|p| p.screen.name == name).cloned();
        t.book.held.retain(|id, h| {
            let stays = on(&t.plans, h.screen).is_some_and(|p| p.takes_over(h, on(&old, h.screen).as_ref()));
            if !stays {
                t.glides.stop(*id);
                give_back(*id, h);
            }
            stays
        });
        if !t.plans.iter().any(Plan::is_layout) {
            t.book.free.clear();
        }
        if t.plans.is_empty() {
            t.book.settle();
        }
        self.end_drag();
        self.tiling.due = true;
        self.news_for_panel = true;
    }

    /// The windows go back to where they were, because Reshell quits.
    pub fn put_windows_back(&mut self) {
        self.tiling.plans.clear();
        let t = &mut self.tiling;
        for (id, h) in t.book.held.drain() {
            t.glides.stop(id);
            give_back(id, &h);
        }
    }

    fn open_now(&self) -> Vec<Open> {
        let one = |w: &Known| {
            let Found { id, minimised: down, maximised, floats, fills, .. } = w.window;
            // One that is still on its way counts where it is going.
            let to = self.tiling.book.held.get(&id).filter(|h| h.rests.is_none());
            let to = to.and_then(|h| self.screens.iter().find(|s| s.name == h.screen));
            let screen = to.map_or(w.window.screen, |s| s.id);
            Open { id, screen, down, normal: !down && !maximised && fills.is_none(), floats, used: w.used }
        };
        self.windows.iter().map(one).collect()
    }

    fn arrange_windows(&mut self) {
        if self.tiling.plans.is_empty() {
            return self.tiling.last.clear();
        }
        let all = self.open_now();
        self.tiling.last = all.iter().filter(|w| !w.down).map(|w| (w.id, mover::home(w.id))).collect();
        let screens = &self.screens;
        let t = &mut self.tiling;
        t.book.meet(&all, mover::exists);
        let mut todo: Vec<Order> = vec![];
        let mut wanted = vec![];
        for p in &t.plans {
            let mut its: Vec<(isize, Option<String>, RECT)> = vec![];
            if p.is_layout() {
                let members = t.book.members(&all, p.screen.id);
                let places = p.places(members.len());
                // Those that are too many lie on each other in the last place.
                let place = |i: usize| p.real(places[i.min(places.len() - 1)]);
                its.extend(members.iter().enumerate().map(|(i, id)| (*id, None, place(i))));
            } else {
                let places = p.places(0);
                for w in all.iter().filter(|w| w.screen == p.screen.id && w.normal) {
                    let held = t.book.held.get(&w.id).filter(|h| h.screen == p.screen.name);
                    let zone = held.and_then(|h| h.zone.clone());
                    if let Some(i) = zone.as_deref().and_then(|z| p.how.zone(z)) {
                        its.push((w.id, zone, p.real(places[i])));
                    }
                }
            }
            wanted.extend(its.iter().map(|i| i.0));
            // One that is new or gone changes the places of others. Then all of them are looked at.
            let to = |id: &isize| t.book.held.get(id).and_then(|h| h.to);
            if its.iter().any(|(id, _, r)| to(id) != Some(*r)) {
                let screen = p.screen.name;
                let order = |(id, zone, to)| Order { id, screen, zone, to, home: None, moves: p.how.moves };
                todo.extend(its.into_iter().map(order));
            }
        }
        // Whoever was carried off to a screen that nobody arranges stays there for good. One that is minimised, maximised or on
        // another virtual desktop comes back.
        t.book.held.retain(|id, h| {
            let Some(w) = all.iter().find(|w| w.id == *id && !w.down) else { return true };
            wanted.contains(id) || screens.iter().any(|s| s.id == w.screen && s.name == h.screen)
        });
        todo.into_iter().for_each(|o| self.place_window(o));
    }

    fn place_window(&mut self, order: Order) {
        let Order { id, screen, zone, to, home, moves } = order;
        // The person may want no movements in Windows.
        let moves = moves.filter(|_| self.effects.animation);
        let Tiling { book, glides, .. } = &mut self.tiling;
        let first = book.held.get(&id).map(|h| h.home).or_else(|| book.home(id, mover::seen(id)));
        let home = first.or(home).unwrap_or_else(|| mover::home(id));
        let there = !glides.has(id) && mover::same(mover::seen(id), mover::aim(id, to));
        let rests = there.then(|| mover::seen(id));
        let bring = || match moves {
            Some(spring) => mover::bring(id, to, glides, spring),
            None => mover::put(id, to),
        };
        if !there && !bring() {
            // Its program runs as administrator. The others share the room without it.
            book.stays.insert(id);
            book.held.remove(&id);
            self.tiling.due = true;
            return;
        }
        book.held.insert(id, Held { home, screen, zone, to: Some(to), rests, tries: 0 });
        if !there {
            self.timer(SETTLE, SETTLES_MS);
        }
    }

    /// Look where the windows have come to rest, and tell those that are somewhere else once more.
    pub fn settle_windows(&mut self) {
        self.stop(SETTLE);
        let mut again = false;
        let held = self.tiling.drag.as_ref().map(|d| d.id);
        for (id, h) in &mut self.tiling.book.held {
            let Some(to) = h.to.filter(|_| h.rests.is_none()) else { continue };
            // On its way, or in the hand of the person.
            if self.tiling.glides.has(*id) || held == Some(*id) {
                again = true;
                continue;
            }
            if mover::minimised(*id) || apps::maximised(*id) {
                // Again when it is back.
                h.to = None;
                continue;
            }
            let now = mover::seen(*id);
            if h.tries >= TRIES || mover::same(now, mover::aim(*id, to)) || !mover::put(*id, to) {
                h.rests = Some(now);
            } else {
                h.tries += 1;
                again = true;
            }
        }
        if again {
            self.timer(SETTLE, SETTLES_MS);
        }
    }

    /// The window in front was moved or changed. It may be maximised now, which nothing else tells us.
    pub fn maximised_anew(&self, id: isize) -> bool {
        !self.tiling.plans.is_empty()
            && self.windows.iter().any(|w| w.window.id == id && w.window.maximised != apps::maximised(id))
    }
}

fn give_back(id: isize, h: &Held) {
    if mover::exists(id) && (mover::minimised(id) || !h.wandered(mover::seen(id))) {
        mover::put_back(id, &h.home);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn plan(src: &str, desk: usize) -> Plan {
        let skin = reshell_skin::parse(&format!("permissions.windows = true\n{src}")).unwrap();
        let full = RECT { left: 100, top: 0, right: 2100, bottom: 1500 };
        let screen = Screen { id: 7, name: 70, full, work: full, scale: 1.5, primary: true };
        Plan { screen, desk, how: skin.windows[0].clone() }
    }

    #[test]
    fn places_are_in_pixels_of_the_desktop() {
        let p = plan("[windows.a]\nlayout='columns'\ngap=10\nmargin=20\n", 1);
        let got: Vec<RECT> = p.places(2).into_iter().map(|r| p.real(r)).collect();
        assert_eq!(got[0], RECT { left: 130, top: 30, right: 1093, bottom: 1470 });
        assert_eq!((got[1].left, got[1].right), (1108, 2070));
    }

    #[test]
    fn a_window_goes_on_under_a_plan_that_has_a_place_for_it() {
        let (left, other) = (plan("[windows.a]\nzones='left right'", 1), plan("[windows.a]\nzones='up'", 1));
        let layout = plan("[windows.a]\nlayout='main'", 2);
        let zoned = Held { zone: Some("left".into()), ..Default::default() };
        let placed = Held::default();
        assert!(left.takes_over(&zoned, Some(&left)) && !other.takes_over(&zoned, Some(&left)));
        // The zone of another skin only has the same name.
        assert!(!left.takes_over(&zoned, Some(&Plan { desk: 9, ..left.clone() })));
        assert!(layout.takes_over(&zoned, Some(&left)) && layout.takes_over(&placed, None));
        assert!(!left.takes_over(&placed, Some(&layout)));
    }
}
