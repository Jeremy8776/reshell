//! Panels that are about an entry of a list, such as a menu for the file that was clicked.
//!
//! The entry is kept as it was at that moment. The list may show something else before the person has chosen, and an
//! order must still mean what was clicked, or nothing.
use crate::places::{belongs, panel_of};
use crate::{Entry, FileMark, Record, Session, Skin, Source};

#[derive(Clone, Debug)]
pub(crate) struct About {
    pub feed: String,
    pub place: Vec<String>,
    pub entry: Record,
    pub file: Option<FileMark>,
}

impl Session {
    /// This panel opens, or is open and called again, from the part with this key. Whether it is about something else now.
    pub(crate) fn tell_about(&mut self, skin: &Skin, panel: usize, from: &str) -> bool {
        let p = &skin.panels[panel];
        if !p.about || belongs(from, &p.name) {
            return false;
        }
        let found = self.entry_at(skin, from).and_then(|(of, i)| {
            let Source::Data(feed) = of else { return None };
            let a = self.fed_of(panel_of(from)).get(feed)?;
            let (entry, file) = (a.list.get(i)?.clone(), a.files.get(i).cloned());
            Some(About { feed: feed.clone(), place: a.place.clone(), entry, file })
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
