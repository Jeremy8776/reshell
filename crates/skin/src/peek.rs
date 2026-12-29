//! Panels that show themselves while the mouse rests on the button of a window (`peek = true`), such as one with its live
//! picture. They come up after a moment, go along to the next button at once, and leave a moment after the mouse has left both
//! the button and the panel.
//!
//! Invariants:
//! - A press on the button closes it, and so does any other panel that is open beside the same bar or about a window. Then it stays shut until the
//!   mouse has left that button.
//! - A panel that is about a window closes when the window is gone, whether it is one of these or a menu.
use crate::places::{belongs, panel_of};
use crate::props::Place;
use crate::scene::within;
use crate::session::{Session, Who, part_of};
use crate::skin::{Action, Panel, Skin, Switch};
use crate::value::Record;
use std::time::{Duration, Instant};

/// Whoever only passes by does not want to see it.
const REST: Duration = Duration::from_millis(400);
/// Enough for the way from the button to the panel.
const LINGER: Duration = Duration::from_millis(250);

#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct Peek {
    /// The button that the mouse rests on while the panel is closed.
    on: Option<String>,
    /// When it opens, or closes.
    due: Option<Instant>,
    /// The button that was pressed.
    shut: Option<String>,
}

/// Where the mouse may find the buttons for a panel: in this other panel, in the parts with this name.
fn buttons(skin: &Skin, panel: usize) -> Option<(usize, &str)> {
    match &skin.panels[panel].base.place {
        Some(Place::Beside { panel, part: Some(part) }) => Some((*panel, part)),
        _ => None,
    }
}

/// The part with this name that the thing with this key is, or is in.
fn holder<'k>(key: &'k str, bar: &str, part: &str) -> Option<&'k str> {
    if !belongs(key, bar) {
        return None;
    }
    let mut end = 0;
    for piece in key.split('/') {
        end += piece.len();
        if end > piece.len() && part_of(piece) == part {
            return Some(&key[..end]);
        }
        end += 1;
    }
    None
}

impl Session {
    /// See what the mouse is on. `window` gives the window of a button, and `there` says whether that is still open or pinned.
    /// True: a panel has opened or closed, or is about another window.
    pub fn follow_peeks(
        &mut self,
        skin: &Skin,
        window: &dyn Fn(&str) -> Option<u64>,
        there: &dyn Fn(u64) -> bool,
        now: Instant,
    ) -> bool {
        let mut new = false;
        let gone: Vec<String> =
            self.windows.iter().filter(|(_, a)| !there(a.id)).map(|(n, _)| n.clone()).collect();
        for p in gone.iter().filter_map(|n| skin.panel(n)).filter(|p| !skin.panels[*p].open) {
            new |= self.is_open(skin, p);
            self.switch(skin, p, Switch::Off, panel_key(&skin.panels[p].name), None, now);
        }
        for p in (0..skin.panels.len()).filter(|p| skin.panels[*p].peek) {
            new |= self.follow_peek(skin, p, window, now);
        }
        new
    }

    fn follow_peek(
        &mut self,
        skin: &Skin,
        p: usize,
        window: &dyn Fn(&str) -> Option<u64>,
        now: Instant,
    ) -> bool {
        let Some((bar, part)) = buttons(skin, p) else { return false };
        let name = &skin.panels[p].name;
        let free = self.dragged.is_none() && self.in_hand.is_none();
        let over = self.hover.as_deref().filter(|_| free);
        let over = over.and_then(|h| holder(h, &skin.panels[bar].name, part)).map(String::from);
        let near = |q: &Panel| matches!(q.base.place, Some(Place::Beside { panel, .. }) if panel == bar);
        let other = |q: &usize| {
            *q != p && (near(&skin.panels[*q]) || self.windows.contains_key(&skin.panels[*q].name))
        };
        let busy = (0..skin.panels.len()).filter(other).any(|q| self.is_open(skin, q));
        let pressed = |k: &String| self.pressed.as_ref().is_some_and(|d| within(d, k));
        let mut is = self.peeks.remove(name).unwrap_or_default();
        if is.shut != over {
            is.shut = None;
        }
        if over.as_ref().is_some_and(|k| busy || pressed(k)) {
            is.shut = over.clone();
        }
        let open = self.is_open(skin, p);
        let on = over.filter(|_| is.shut.is_none()).and_then(|k| Some((window(&k)?, k)));
        // What to do now, and when to look again.
        let (todo, due) = match on {
            Some((id, k)) if open => {
                let same = self.windows.get(name).is_some_and(|a| a.id == id && a.from == k);
                ((!same).then_some((Switch::On, k, Some(id))), None)
            }
            Some((id, k)) => {
                let due = is.due.filter(|_| is.on.as_ref() == Some(&k)).unwrap_or(now + REST);
                is.on = Some(k.clone());
                if due <= now { (Some((Switch::On, k, Some(id))), None) } else { (None, Some(due)) }
            }
            None if open => {
                let on_it = self.hover.as_ref().is_some_and(|h| belongs(h, name));
                let due = is.due.unwrap_or(now + LINGER);
                let close = is.shut.is_some() || busy || !free || !on_it && due <= now;
                let key = || self.windows.get(name).map_or(panel_key(name), |a| a.from.clone());
                (close.then(|| (Switch::Off, key(), None)), (!close && !on_it).then_some(due))
            }
            None => (None, None),
        };
        is.due = due;
        if open || due.is_none() {
            is.on = None;
        }
        if is != Peek::default() {
            self.peeks.insert(name.clone(), is);
        }
        let did = todo.is_some();
        if let Some((to, key, id)) = todo {
            self.switch(skin, p, to, key, id, now);
        }
        did
    }

    fn switch(&mut self, skin: &Skin, p: usize, to: Switch, key: String, app: Option<u64>, now: Instant) {
        let screen = key.split(['@', '/']).nth(1).and_then(|s| s.parse().ok()).unwrap_or(0);
        let panel = skin.panel(panel_of(&key)).unwrap_or(p);
        let who = Who { panel, screen, key, app, event: Record::new() };
        self.run(skin, &[Action::Panel(to, p)], &who, now);
    }

    pub(crate) fn next_peek(&self) -> Option<Instant> {
        self.peeks.values().filter_map(|p| p.due).min()
    }
}

/// Stands for the panel wherever it is, when it does not matter on which screen.
fn panel_key(name: &str) -> String {
    format!("{name}@0")
}
