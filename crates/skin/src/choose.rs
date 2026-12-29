//! Choosing several files in a list with `choose`, as in Explorer: Ctrl and a click adds one or takes it away, Shift and a
//! click takes all from the last one to this one. A click without either means that file alone, and forgets the choice.
//! With `choose = "click"` it chooses that file alone, and only the second click of a double click goes on to the skin.
//!
//! What is chosen is kept by the keys of the entries, so it stays with a file when the list is sorted anew.
use crate::entry::FileMark;
use crate::places::{belongs, panel_of};
use crate::session::part_of;
use crate::skin::{Choosing, Kind, Source};
use crate::{Session, Skin};

/// More than this is a mistake of the hand, and would be a long wait for Windows.
pub(crate) const MOST: usize = crate::feed::MOST_FILES;

/// An entry of a list in which several can be chosen.
pub(crate) struct Spot<'a> {
    /// The key of the list, with the name of the part that it repeats.
    list: &'a str,
    pub entry: &'a str,
    feed: &'a str,
    /// A click without Ctrl and Shift chooses, too.
    click: bool,
}

pub(crate) fn spot<'a>(skin: &'a Skin, key: &'a str) -> Option<Spot<'a>> {
    let mut holder = "";
    let mut at = 0;
    for piece in key.split('/') {
        let end = at + piece.len();
        let of = skin.parts.iter().find(|p| p.name == part_of(holder)).map(|p| &p.kind);
        if let (Some(Kind::List { of: Source::Data(feed), choose, .. }), Some((name, _))) =
            (of, piece.split_once(':'))
            && *choose != Choosing::No
        {
            let click = *choose == Choosing::Click;
            return Some(Spot { list: &key[..at + name.len()], entry: &key[..end], feed, click });
        }
        (holder, at) = (piece, end + 1);
    }
    None
}

impl Session {
    /// The person clicked the part with this key. True: that was only to choose, and nothing else is to be done.
    pub fn choose(&mut self, skin: &Skin, key: &str, add: bool, range: bool) -> bool {
        let Some(s) = spot(skin, key).filter(|s| add || range || s.click) else {
            // On a menu about the chosen files, they stay chosen.
            let panel = panel_of(key);
            if !skin.panel(panel).is_some_and(|p| skin.panels[p].about) {
                self.forget_chosen(panel);
            }
            return false;
        };
        let entry = s.entry.to_string();
        self.cursor = Some(entry.clone());
        if range {
            // Only what is shown: nobody chooses a file that a search has left out.
            let holder = s.list.rsplit_once('/').map_or("", |l| l.0);
            let all: Vec<String> = self.shown_in(skin, holder).into_iter().map(|e| e.0).collect();
            let place = |k: &str| all.iter().position(|a| a == k);
            let Some(to) = place(&entry) else { return true };
            let from = self.last_chosen.as_deref().and_then(place).unwrap_or(to);
            self.chosen.retain(|k| !k.starts_with(s.list));
            self.chosen.extend(all[from.min(to)..=from.max(to)].iter().take(MOST).cloned());
            self.last_chosen = Some(all[from].clone());
        } else if !add {
            self.chosen.retain(|k| !k.starts_with(s.list));
            self.chosen.insert(entry.clone());
            self.last_chosen = Some(entry);
        } else {
            if !self.chosen.remove(&entry) && self.chosen.len() < MOST {
                self.chosen.insert(entry.clone());
            }
            self.last_chosen = Some(entry);
        }
        true
    }

    /// Whether this is an entry that can be chosen, and is.
    pub(crate) fn chosen_entry(&self, skin: &Skin, key: &str) -> Option<bool> {
        let last = &key[key.rfind('/')? + 1..];
        last.contains(':')
            .then(|| spot(skin, key))?
            .filter(|s| s.entry == key)
            .map(|_| self.chosen.contains(key))
    }

    /// The entry that this part belongs to, if it takes a double click to use it.
    pub fn takes_two<'a>(&self, skin: &'a Skin, key: &'a str) -> Option<&'a str> {
        spot(skin, key).filter(|s| s.click).map(|s| s.entry)
    }

    /// The person asks for the menu of the part with this key. When it is none of the chosen ones, it is about that one alone.
    pub fn choose_for_menu(&mut self, skin: &Skin, key: &str) {
        if spot(skin, key).is_none_or(|s| !self.chosen.contains(s.entry)) {
            self.choose(skin, key, false, false);
        }
    }

    pub(crate) fn forget_chosen(&mut self, panel: &str) {
        self.chosen.retain(|k| !belongs(k, panel));
        self.last_chosen.take_if(|k| belongs(k, panel));
        self.cursor.take_if(|k| belongs(k, panel));
    }

    /// All files that are chosen together with this one, in the order of the list. Empty: this one is not chosen.
    pub(crate) fn chosen_with(&self, skin: &Skin, key: &str) -> Vec<FileMark> {
        let Some(s) = spot(skin, key).filter(|s| self.chosen.contains(s.entry)) else { return vec![] };
        let Some(a) = self.fed_of(panel_of(key)).get(s.feed) else { return vec![] };
        let all = self.entries_of(&s);
        all.iter().zip(&a.files).filter(|(k, _)| self.chosen.contains(*k)).map(|(_, f)| f.clone()).collect()
    }

    /// The keys of all entries of this list.
    fn entries_of(&self, s: &Spot) -> Vec<String> {
        let all = self.fed_of(panel_of(s.list)).get(s.feed).map_or(&[][..], |a| a.ids());
        all.iter().map(|id| format!("{}:{id}", s.list)).collect()
    }
}
