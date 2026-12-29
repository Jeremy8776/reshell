//! Panels that are about an entry of a list, such as a menu for the file that was clicked.
//!
//! The entry is kept as it was at that moment. The list may show something else before the person has chosen, and an
//! order must still mean what was clicked, or nothing.
use crate::branches::{files_of, whole, written};
use crate::places::{belongs, panel_of};
use crate::{Entry, FileMark, Record, Session, Skin, Source, Val, Who, World};

#[derive(Clone, Debug)]
pub(crate) struct About {
    /// The panel with the list that it is in.
    pub panel: String,
    /// Empty for an entry of a list of the skin's own.
    pub feed: String,
    pub place: Vec<String>,
    /// With the name that the person has typed for it, if any. See `change.rs`.
    pub entry: Record,
    /// The name as the list showed it.
    pub name: String,
    pub file: Option<FileMark>,
    /// All that were chosen with it.
    pub others: Vec<FileMark>,
}

/// The window or the pinned program that a panel is about. What it says is looked up each time, so it is never old.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct AboutWindow {
    pub id: u64,
    /// The button that the panel was opened from. It stands beside that one.
    pub from: String,
}

impl Session {
    /// Whether the thing with this key is a window or a pinned program: in a list of those, or in a panel about one.
    pub fn of_windows(&self, skin: &Skin, key: &str) -> bool {
        match crate::session::list_of(skin, key) {
            Some((of, _)) => matches!(of, Source::Apps { .. }),
            None => self.windows.contains_key(panel_of(key)),
        }
    }

    /// This panel opens, or is open and called again, from this part. Whether it is about something else now.
    pub(crate) fn tell_about(&mut self, skin: &Skin, panel: usize, who: &Who) -> bool {
        let (p, from) = (&skin.panels[panel], who.key.as_str());
        if !p.about || belongs(from, &p.name) {
            return false;
        }
        if let Some(id) = who.app.filter(|_| self.of_windows(skin, from)) {
            // From a menu it goes on beside the same button.
            let button = self.windows.get(panel_of(from)).map_or(from, |a| &a.from).to_string();
            self.about.remove(&p.name);
            self.windows.insert(p.name.clone(), AboutWindow { id, from: button });
            return true;
        }
        self.windows.remove(&p.name);
        let from_list = self.entry_at(skin, from).and_then(|(of, i)| {
            let panel = panel_of(from).to_string();
            let Source::Data(feed) = of else {
                // One of the skin's own, such as a place that the person has pinned.
                let entry = self.records(&panel, of).get(i)?.clone();
                let name = entry.get("name").map(Val::show).unwrap_or_default();
                let (feed, place, others) = (String::new(), vec![], vec![]);
                return Some(About { panel, feed, place, entry, name, file: None, others });
            };
            let a = self.fed_of(panel_of(from)).get(feed)?;
            let (mut entry, file) = (a.list.get(i)?.clone(), a.files.get(i).cloned());
            let others = self.chosen_with(skin, from);
            if file.is_some() {
                entry.insert("chosen".into(), Val::Num(others.len().max(1) as f64));
            }
            if let Some(f) = file.as_ref().filter(|_| whole(skin, files_of(feed))) {
                entry.insert("path".into(), Val::Text(written(&f.way(&a.place))));
            }
            let name = entry.get("name").map(Val::show).unwrap_or_default();
            let place = a.place.clone();
            Some(About { panel, feed: files_of(feed).into(), place, entry, name, file, others })
        });
        // From a menu it goes on about the same thing, such as a panel for its new name.
        let found = from_list.or_else(|| {
            let mut a = self.about.get(panel_of(from))?.clone();
            if a.file.is_some() {
                a.entry.insert("name".into(), Val::Text(a.name.clone()));
            }
            Some(a)
        });
        let known = found.is_some();
        match found {
            Some(a) => self.about.insert(p.name.clone(), a),
            None => self.about.remove(&p.name),
        };
        known
    }

    /// What `item` is everywhere in this panel, apart from its own lists.
    pub(crate) fn about<'a>(&'a self, panel: &str, world: &'a World<'a>) -> Option<Entry<'a>> {
        if let Some(a) = self.windows.get(panel) {
            return world.entry(a.id);
        }
        let a = self.about.get(panel)?;
        Some(a.file.as_ref().map_or(Entry::Own(&a.entry), |f| Entry::File(&a.entry, f)))
    }
}
