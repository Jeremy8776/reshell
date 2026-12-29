//! Bars that hide themselves (`slide_away = true`). Such a bar is there while somebody needs it: the mouse is on it, it has
//! the keyboard, or a panel beside it is open. After that it waits a moment and slides out. A thin strip of the edge
//! stays behind and calls it back.
use crate::props::{Edge, Place};
use crate::scene::within;
use crate::session::Session;
use crate::skin::Skin;
use smooth_shapes::{Rect, rect};
use std::time::{Duration, Instant};

/// So that nothing slips away when the mouse leaves it for a moment.
const LINGER: Duration = Duration::from_millis(600);
/// When it is new, for the person to see where it is.
const HELLO: Duration = Duration::from_secs(2);
/// How deep the strip at the edge is, in pixels of the skin.
const STRIP: f32 = 4.0;

#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum Stay {
    Needed,
    Until(Instant),
    Away,
}

impl Session {
    /// Look who needs these panels, which are places as `seats` gives them.
    pub fn follow_hiding(&mut self, skin: &Skin, places: &[(usize, isize)], now: Instant) {
        self.stays.retain(|k, _| {
            let same = |(p, id): &(usize, isize)| *k == format!("{}@{id}", skin.panels[*p].name);
            places.iter().any(|at| skin.panels[at.0].slide_away && same(at))
        });
        for (p, screen) in places.iter().filter(|at| skin.panels[at.0].slide_away) {
            let key = format!("{}@{screen}", skin.panels[*p].name);
            let on = [&self.hover, &self.pressed, &self.dragged].into_iter().flatten();
            let on = on.chain(self.in_hand.as_ref().map(|h| &h.key)).map(String::as_str);
            let used = on.chain(self.focused()).any(|k| within(k, &key));
            let beside = |q: usize| matches!(skin.panels[q].base.place, Some(Place::Beside { panel, .. }) if panel == *p);
            let holds = || places.iter().any(|(q, id)| id == screen && beside(*q) && self.is_open(skin, *q));
            let next = match self.stays.get(&key) {
                _ if used || holds() => Stay::Needed,
                None => Stay::Until(now + HELLO),
                Some(Stay::Needed) => Stay::Until(now + LINGER),
                Some(Stay::Until(t)) if *t <= now => Stay::Away,
                Some(as_it_was) => *as_it_was,
            };
            self.stays.insert(key, next);
        }
    }

    /// Someone is at the strip of this bar without being on it.
    pub fn call_back(&mut self, key: &str, now: Instant) {
        if let Some(s) = self.stays.get_mut(key).filter(|s| **s != Stay::Needed) {
            *s = Stay::Until(now + LINGER);
        }
    }

    /// It has slid out. One that nobody has asked about is there, so everything can be measured.
    pub fn is_away(&self, key: &str) -> bool {
        self.stays.get(key) == Some(&Stay::Away)
    }

    /// When the next one goes.
    pub(crate) fn next_to_hide(&self) -> Option<Instant> {
        let due = |s: &Stay| if let Stay::Until(t) = s { Some(*t) } else { None };
        self.stays.values().filter_map(due).min()
    }
}

/// How far a bar at this place moves until nothing of it is to be seen, and the strip that stays.
pub(crate) fn out(edge: Edge, bar: Rect, area: (f32, f32)) -> ((f32, f32), Rect) {
    match edge {
        Edge::Top => ((0.0, -bar.bottom()), rect(bar.x, 0.0, bar.w, STRIP)),
        Edge::Bottom => ((0.0, area.1 - bar.y), rect(bar.x, area.1 - STRIP, bar.w, STRIP)),
        Edge::Left => ((-bar.right(), 0.0), rect(0.0, bar.y, STRIP, bar.h)),
        Edge::Right => ((area.0 - bar.x, 0.0), rect(area.0 - STRIP, bar.y, STRIP, bar.h)),
    }
}
