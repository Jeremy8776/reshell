//! Which panels are on which screens, in the order in which their places can be worked out.
use crate::check::before;
use crate::props::Place;
use crate::session::Session;
use crate::skin::{Screens, Skin};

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
        let mut ids = match &panel.screens {
            Some(Screens::All) => on(&|_, _| true),
            Some(Screens::Others) => on(&|_, s| !s.primary),
            Some(Screens::Numbers(n)) => on(&|i, _| n.contains(&(i + 1))),
            Some(Screens::Primary) => on(&|_, s| s.primary),
            None => vec![],
        };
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
