//! What a panel knows about the files that are chosen in it: how many, how large they are together, and as a list
//! (`of = "data.files.chosen"`) for a part that says more about them.
//!
//! It is kept beside the answer of the source, under a name that no source can have, and is made anew only when the choice or
//! the answer is another one. Call [`Session::tell_chosen`] before each picture.
use crate::check::parts_of;
use crate::feed::Answer;
use crate::places::panel_of;
use crate::session::Session;
use crate::skin::{Choosing, Kind, Skin, Source};
use crate::value::{Record, Val};
use std::collections::{BTreeSet, HashSet};
use std::ops::Deref;
use std::rc::Rc;

/// What the panel knows about them: how many, and their size together. There is no size when a folder is among them.
pub(crate) const CHOSEN: [&str; 2] = ["chosen", "chosen_size"];

pub(crate) fn chosen_name(feed: &str) -> String {
    format!("{feed}/chosen")
}
/// The source that this is the choice of.
pub(crate) fn chosen_of(name: &str) -> Option<&str> {
    name.strip_suffix("/chosen")
}

/// The keys of the files that are chosen. It counts how often it has become another one.
#[derive(Default)]
pub(crate) struct Choice {
    keys: BTreeSet<String>,
    turn: u64,
}

impl Deref for Choice {
    type Target = BTreeSet<String>;
    fn deref(&self) -> &BTreeSet<String> {
        &self.keys
    }
}

impl Choice {
    fn turned(&mut self) -> &mut BTreeSet<String> {
        self.turn += 1;
        &mut self.keys
    }
    pub fn insert(&mut self, key: String) {
        self.turned().insert(key);
    }
    /// Whether it was there.
    pub fn remove(&mut self, key: &str) -> bool {
        self.turned().remove(key)
    }
    pub fn retain(&mut self, keep: impl FnMut(&String) -> bool) {
        self.turned().retain(keep);
    }
    pub fn extend(&mut self, all: impl Iterator<Item = String>) {
        self.turned().extend(all);
    }
    pub fn clear(&mut self) {
        self.turned().clear();
    }
}

/// What the list of a panel was made from.
pub(crate) struct Told {
    turn: u64,
    from: Rc<Answer>,
}

impl Session {
    /// Work out what is chosen in the panels that are open.
    pub fn tell_chosen(&mut self, skin: &Skin) {
        self.tell_beside(skin);
        for (p, panel) in skin.panels.iter().enumerate() {
            if !self.is_open(skin, p) {
                continue;
            }
            let feeds: BTreeSet<&str> =
                parts_of(skin, p).into_iter().filter_map(|i| lists(skin, i)).collect();
            for feed in feeds {
                self.tell_chosen_of(&panel.name, feed);
            }
        }
    }

    fn tell_chosen_of(&mut self, panel: &str, feed: &str) {
        let name = chosen_name(feed);
        let had = self.fed_of(panel).contains_key(&name);
        if self.chosen.is_empty() && !had {
            return;
        }
        let Some(from) = self.fed_of(panel).get(feed).cloned() else { return };
        let of = (panel.to_string(), feed.to_string());
        let turn = self.chosen.turn;
        if had && self.told.get(&of).is_some_and(|t| t.turn == turn && Rc::ptr_eq(&t.from, &from)) {
            return;
        }
        let mine = self.chosen.iter().filter(|k| panel_of(k) == panel);
        let ids: HashSet<&str> =
            mine.filter_map(|k| Some(k.rsplit('/').next()?.split_once(':')?.1)).collect();
        let answer = answer(&from, &ids);
        self.told.insert(of, Told { turn, from });
        self.room(panel).fed.insert(name, Rc::new(answer));
    }
}

/// The source of a list in which files can be chosen.
fn lists(skin: &Skin, part: usize) -> Option<&str> {
    match &skin.parts[part].kind {
        Kind::List { of: Source::Data(n), choose, .. } if *choose != Choosing::No => Some(n),
        _ => None,
    }
}

fn answer(from: &Answer, ids: &HashSet<&str>) -> Answer {
    // Nothing to look for, and a folder can be long.
    let all: Vec<usize> = match ids.is_empty() {
        true => vec![],
        false => (0..from.list.len()).filter(|i| ids.contains(&from.ids()[*i][..])).collect(),
    };
    let size = |i: &usize| if let Some(Val::Num(n)) = from.list[*i].get("size") { Some(*n) } else { None };
    let sum: Option<f64> = all.iter().map(size).sum();
    let size = sum.filter(|_| !all.is_empty()).map_or(Val::Nothing, Val::Num);
    let values = [Val::Num(all.len() as f64), size];
    Answer {
        values: CHOSEN.iter().map(|n| n.to_string()).zip(values).collect::<Record>(),
        list: all.iter().map(|i| from.list[*i].clone()).collect(),
        files: all.iter().filter_map(|i| from.files.get(*i).cloned()).collect(),
        place: from.place.clone(),
        known: true,
        ..Default::default()
    }
}
