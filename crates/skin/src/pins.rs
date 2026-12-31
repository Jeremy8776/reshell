//! What the person has pinned to the bar, and the buttons that come from it (`of = "apps.pinned"`): the pinned programs in their
//! order, each with its windows, and then all other windows.
//!
//! Invariant: the button of a pinned program and that of its first window are the same one, so it stays where it is when the
//! program starts or ends.
use crate::day_names::DayNames;
use crate::entry::{App, Entry};
use crate::value::{Data, World};
use std::collections::BTreeMap;

/// A program that is pinned to the bar.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Pin {
    /// The same as in the list of installed programs.
    pub id: u64,
    pub name: String,
    pub icon: Option<u32>,
    /// Its open windows, in the order of the bar.
    pub windows: Vec<u64>,
}

pub static NO_NOTICES: BTreeMap<u64, u32> = BTreeMap::new();

impl<'a> World<'a> {
    /// These readings, and nothing else.
    pub fn of(data: &'a Data) -> World<'a> {
        let names = DayNames::english();
        World {
            data,
            names,
            apps: &[],
            programs: &[],
            tray: &[],
            active: None,
            pins: &[],
            notices: &NO_NOTICES,
        }
    }

    fn waiting(&self, id: u64) -> u32 {
        self.notices.get(&id).copied().unwrap_or(0)
    }

    pub(crate) fn window(&self, app: &'a App) -> Entry<'a> {
        Entry::App {
            app,
            active: self.active == Some(app.id),
            notices: self.waiting(app.id),
            pinned: self.pins.iter().any(|p| p.windows.contains(&app.id)),
        }
    }

    /// The window or the pinned program with this number, as it is now.
    pub fn entry(&self, id: u64) -> Option<Entry<'a>> {
        let window = self.apps.iter().find(|a| a.id == id).map(|a| self.window(a));
        window.or_else(|| self.pins.iter().find(|p| p.id == id).map(|p| Entry::Pin(p, self.waiting(id))))
    }

    /// The entries of `apps.pinned`, with what tells them apart.
    pub(crate) fn pinned(&self) -> Vec<(String, Entry<'a>)> {
        let mut out = vec![];
        for p in self.pins {
            let its = self.apps.iter().filter(|a| p.windows.contains(&a.id));
            let own = format!("p{}", p.id);
            let before = out.len();
            for (i, a) in its.enumerate() {
                out.push((if i == 0 { own.clone() } else { a.id.to_string() }, self.window(a)));
            }
            if out.len() == before {
                out.push((own, Entry::Pin(p, self.waiting(p.id))));
            }
        }
        let loose = |a: &&App| !self.pins.iter().any(|p| p.windows.contains(&a.id));
        out.extend(self.apps.iter().filter(loose).map(|a| (a.id.to_string(), self.window(a))));
        out
    }
}
