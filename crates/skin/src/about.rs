//! Panels that are about an entry of a list, such as a menu for the file that was clicked.
//!
//! The entry is kept as it was at that moment. The list may show something else before the person has chosen, and an
//! order must still mean what was clicked, or nothing.
use crate::places::{belongs, panel_of};
use crate::{Entry, FileMark, Record, Session, Skin, Source, Val};

#[derive(Clone, Debug)]
pub(crate) struct About {
    /// The panel with the list that it is in.
    pub panel: String,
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

impl Session {
    /// This panel opens, or is open and called again, from the part with this key. Whether it is about something else now.
    pub(crate) fn tell_about(&mut self, skin: &Skin, panel: usize, from: &str) -> bool {
        let p = &skin.panels[panel];
        if !p.about || belongs(from, &p.name) {
            return false;
        }
        let from_list = self.entry_at(skin, from).and_then(|(of, i)| {
            let Source::Data(feed) = of else { return None };
            let a = self.fed_of(panel_of(from)).get(feed)?;
            let (mut entry, file) = (a.list.get(i)?.clone(), a.files.get(i).cloned());
            let others = self.chosen_with(skin, from);
            if file.is_some() {
                entry.insert("chosen".into(), Val::Num(others.len().max(1) as f64));
            }
            let name = entry.get("name").map(Val::show).unwrap_or_default();
            let (panel, place) = (panel_of(from).to_string(), a.place.clone());
            Some(About { panel, feed: feed.clone(), place, entry, name, file, others })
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
    pub(crate) fn about(&self, panel: &str) -> Option<Entry<'_>> {
        let a = self.about.get(panel)?;
        Some(a.file.as_ref().map_or(Entry::Own(&a.entry), |f| Entry::File(&a.entry, f)))
    }
}
