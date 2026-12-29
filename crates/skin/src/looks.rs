//! What the person left behind in the folder of a tab: how far it was scrolled, and which files were chosen. It comes back with the
//! tab, as in Explorer.
//!
//! Invariants:
//! - It is only put back onto the folder that it was taken from, when that is shown again. Whoever goes elsewhere first loses it.
//! - What scrolls beside the files, such as a tree at the side, stays where it is when another folder is shown.
use crate::check::all_in;
use crate::feed::source_of;
use crate::places::{belongs, panel_of};
use crate::session::{Session, part_of};
use crate::skin::{Kind, Skin, Source};
use std::collections::BTreeSet;

#[derive(Clone, Default)]
pub(crate) struct Looks {
    scrolls: Vec<(String, f32)>,
    chosen: Vec<String>,
    last: Option<String>,
    cursor: Option<String>,
}

/// These belong to a folder that is not shown yet.
#[derive(Clone)]
pub(crate) struct Awaited {
    pub feed: String,
    pub at: Vec<String>,
    pub looks: Looks,
}

impl Session {
    /// How the folder of this source looks in this panel now.
    pub(crate) fn looks(&self, panel: &str, feed: &str) -> Looks {
        let its = |k: &&String| belongs(k, panel);
        let scrolls = self.scrolls.iter().filter(|(k, _)| its(k) && !self.is_beside(k, feed));
        Looks {
            scrolls: scrolls.map(|(k, v)| (k.clone(), *v)).collect(),
            chosen: self.chosen.iter().filter(its).cloned().collect(),
            last: self.last_chosen.clone().filter(|k| its(&k)),
            cursor: self.cursor.clone().filter(|k| its(&k)),
        }
    }

    /// The folder that these were taken from is shown again, from its beginning.
    pub(crate) fn put_back(&mut self, looks: Looks) {
        self.scrolls.extend(looks.scrolls);
        if !looks.chosen.is_empty() {
            self.chosen.extend(looks.chosen.into_iter());
        }
        self.last_chosen = looks.last.or(self.last_chosen.take());
        self.cursor = looks.cursor.or(self.cursor.take());
    }

    /// Another folder of this source is shown from its beginning.
    pub(crate) fn begin_at_top(&mut self, panel: &str, feed: &str) {
        let beside = std::mem::take(&mut self.beside);
        let stays = |k: &str| !belongs(k, panel) || beside.contains(&(k.to_string(), feed.to_string()));
        self.scrolls.retain(|k, _| stays(k));
        self.picks.retain(|k, _| !belongs(k, panel));
        self.beside = beside;
        self.forget_chosen(panel);
    }

    fn is_beside(&self, key: &str, feed: &str) -> bool {
        self.beside.contains(&(key.to_string(), feed.to_string()))
    }

    /// Work out what scrolls beside the files of each source and not with them. Call it before each picture.
    pub(crate) fn tell_beside(&mut self, skin: &Skin) {
        let mut all = BTreeSet::new();
        for key in self.scrolls.keys() {
            let last = key.rsplit('/').next().unwrap_or(key);
            let Some(part) = skin.parts.iter().position(|p| p.name == part_of(last)) else { continue };
            // The panel itself scrolls with everything in it.
            if panel_of(key) == key {
                continue;
            }
            let inside = all_in(skin, vec![part]);
            for f in &skin.feeds {
                let shows = |i: &usize| matches!(&skin.parts[*i].kind, Kind::List { of: Source::Data(n), .. } if source_of(n) == f.name);
                if !inside.iter().any(shows) {
                    all.insert((key.clone(), f.name.clone()));
                }
            }
        }
        self.beside = all;
    }
}
