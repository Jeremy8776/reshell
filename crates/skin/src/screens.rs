//! Which panels are on which screens, in the order in which their places can be worked out.
use crate::check::before;
use crate::props::Place;
use crate::session::Session;
use crate::skin::Skin;
use crate::within;
use std::collections::BTreeMap;

/// A screen, as far as choosing one goes. From left to right.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Seat {
    pub id: isize,
    pub primary: bool,
}

/// Panel and screen. A panel comes after the one it stands beside.
pub fn seats(skin: &Skin, session: &Session, all: &[Seat]) -> Vec<(usize, isize)> {
    let mut order: Vec<usize> = (0..skin.panels.len()).collect();
    order.sort_by_key(|p| (before(skin, *p).len(), *p));
    let mut out: Vec<(usize, isize)> = vec![];
    for p in order {
        let on = |f: &dyn Fn(usize, &Seat) -> bool| -> Vec<isize> {
            all.iter().enumerate().filter(|(i, s)| f(*i, s)).map(|(_, s)| s.id).collect()
        };
        let panel = &skin.panels[p];
        let mut ids = panel.screens.as_ref().map_or(vec![], |w| on(&|i, s| w.holds(i + 1, s.primary)));
        if panel.screens.is_none() {
            // Where it was opened or left, else where the panel is that it stands beside.
            let home = session.home.get(&panel.name).map(|h| h.0);
            let next_to = match panel.base.place {
                Some(Place::Beside { panel, .. }) => out.iter().find(|o| o.0 == panel).map(|o| o.1),
                _ => None,
            };
            let follows = matches!(panel.base.place, Some(Place::Beside { .. } | Place::Mouse | Place::Free));
            let found = home.filter(|h| follows && all.iter().any(|s| s.id == *h)).or(next_to);
            ids = found.map_or_else(|| on(&|_, s| s.primary), |h| vec![h]);
        }
        // One that belongs to something of the program is where that is.
        if let Some(a) = session.aside.get(&panel.name).filter(|a| all.iter().any(|s| s.id == a.screen)) {
            ids = vec![a.screen];
        }
        // A bar that is there once can be dragged to another screen. One on several stays on each of them.
        if let Some(m) = session.moved_to(skin, p).filter(|_| ids.len() == 1)
            && all.iter().any(|s| s.id == m.screen)
        {
            ids = vec![m.screen];
        }
        out.extend(ids.into_iter().map(|id| (p, id)));
    }
    out
}

impl Session {
    /// The panel with this key goes on under another one, because it is on another screen now. All that is known about its parts
    /// goes with it: what is chosen, how far it was scrolled, and what the keyboard is at.
    pub fn cross(&mut self, old: &str, new: &str) {
        let to = |k: &str| k.strip_prefix(old).filter(|_| within(k, old)).map(|rest| format!("{new}{rest}"));
        let one = |k: &mut String| to(k).into_iter().for_each(|n| *k = n);
        let single = [&mut self.hover, &mut self.pressed, &mut self.dragged, &mut self.at, &mut self.was_at];
        single.into_iter().flatten().for_each(one);
        [&mut self.cursor, &mut self.last_chosen].into_iter().flatten().for_each(one);
        self.focus.iter_mut().for_each(|f| one(&mut f.key));
        let chosen: Vec<String> = self.chosen.iter().filter_map(|k| to(k)).collect();
        if !chosen.is_empty() {
            self.chosen.retain(|k| !within(k, old));
            self.chosen.extend(chosen.into_iter());
        }
        rename(&mut self.scrolls, &to);
        rename(&mut self.picks, &to);
        let states = std::mem::take(&mut self.states);
        self.states = states.into_iter().map(|(k, s)| (to(&k).unwrap_or(k), s)).collect();
    }
}

fn rename<T>(all: &mut BTreeMap<String, T>, to: &dyn Fn(&str) -> Option<String>) {
    *all = std::mem::take(all).into_iter().map(|(k, v)| (to(&k).unwrap_or(k), v)).collect();
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_is_known_about_a_panel_goes_with_it_to_another_screen() {
        let mut s = Session::default();
        s.chosen.extend(
            ["files@1/list/tile:3", "files@1/list/tile:4", "files@12/list/tile:3"]
                .map(String::from)
                .into_iter(),
        );
        s.scrolls.insert("files@1/list".into(), 40.0);
        s.scrolls.insert("menu@1".into(), 5.0);
        (s.at, s.cursor) = (Some("files@1/bar/path".into()), Some("files@1/list/tile:4".into()));
        s.last_chosen = Some("other@1/list/tile:4".into());
        s.states.insert(("files@1/list".into(), "wide".into()));
        s.cross("files@1", "files@2");
        let chosen: Vec<&str> = s.chosen.iter().map(String::as_str).collect();
        assert_eq!(chosen, ["files@12/list/tile:3", "files@2/list/tile:3", "files@2/list/tile:4"]);
        assert_eq!((s.scrolls["files@2/list"], s.scrolls["menu@1"], s.scrolls.len()), (40.0, 5.0, 2));
        assert_eq!(s.at.as_deref(), Some("files@2/bar/path"));
        assert_eq!(s.cursor.as_deref(), Some("files@2/list/tile:4"));
        assert_eq!(s.last_chosen.as_deref(), Some("other@1/list/tile:4"));
        assert!(s.states.contains(&("files@2/list".into(), "wide".into())));
    }
}
