//! A tree of folders, as beside the files in Explorer: a list with `of = "data.places.tree"`. It has the folders and files of the
//! source, and below each one that is unfolded what is in that. `"unfold item"`, `"fold item"` and `"toggle item"` change it, and
//! so do the arrows to the right and left.
//!
//! Invariants:
//! - It begins at the folder that the skin names, wherever the panel is in that source. So the way in each entry is the whole way.
//! - Only what can be seen in it is read: not what lies in a folder around which another one is folded.
//! - It is kept beside the answer of the source, as the choice is, and made anew only when something in it is another one. Call
//!   [`Session::tell_trees`] before each picture.
use crate::carry::around;
use crate::check::parts_of;
use crate::chosen::chosen_of;
use crate::feed::{Answer, COMPUTER, Origin};
use crate::places::{DEEPEST, panel_of};
use crate::reader::Reader;
use crate::session::Session;
use crate::skin::{Action, Kind, Skin, Source, Switch};
use crate::value::{Record, Val};
use std::collections::{BTreeMap, BTreeSet};
use std::rc::Rc;

/// Entries of one tree.
const MOST: usize = 5_000;
/// Folders that are read at the same time for one of them.
const MOST_OPEN: usize = 200;

/// What each entry knows besides what it knows in a plain list. `level`: how deep it is, from 0. `empty`: it is unfolded, and there
/// is nothing in it. `path`: the full path, in a tree of the whole computer.
pub(crate) const TREE_FIELDS: [&str; 4] = ["level", "open", "empty", "path"];

pub(crate) fn tree_name(feed: &str) -> String {
    format!("{feed}/tree")
}
/// The source that this is the tree of.
pub(crate) fn tree_of(name: &str) -> Option<&str> {
    name.strip_suffix("/tree")
}

/// The source whose files are in this list: a source itself, those that are chosen in it, or its tree.
pub(crate) fn files_of(name: &str) -> &str {
    chosen_of(name).or_else(|| tree_of(name)).unwrap_or(name)
}

/// Which folders of one source are unfolded in a panel, and what is in them.
#[derive(Clone, Default)]
pub(crate) struct Tree {
    open: BTreeSet<Vec<String>>,
    told: BTreeMap<Vec<String>, Rc<Answer>>,
    /// It counts how often it has become another one.
    turn: u64,
    /// What the list was made from.
    made: Option<(u64, Rc<Answer>)>,
}

impl Tree {
    /// Those that can be seen: every folder around them is unfolded as well.
    fn seen(&self) -> impl Iterator<Item = &Vec<String>> {
        let all_open = |way: &&Vec<String>| (1..way.len()).all(|n| self.open.contains(&way[..n]));
        self.open.iter().filter(all_open).take(MOST_OPEN)
    }
    /// Whether that is news.
    pub fn hear(&mut self, answer: &Rc<Answer>) -> bool {
        let old = self.told.get(&answer.place);
        if !self.open.contains(&answer.place) || old.is_some_and(|o| Rc::ptr_eq(o, answer) || **o == **answer)
        {
            return false;
        }
        self.told.insert(answer.place.clone(), answer.clone());
        self.turn += 1;
        true
    }
    pub fn fold(&mut self, way: &[String]) {
        self.told.remove(way);
        self.turn += u64::from(self.open.remove(way));
    }
    fn grow(&self, out: &mut Answer, from: &Answer, way: &[String], paths: bool) {
        for (r, f) in from.list.iter().zip(&from.files) {
            if out.list.len() == MOST {
                return;
            }
            let its = [way, std::slice::from_ref(&f.file)].concat();
            let open = f.folder && self.open.contains(&its);
            let inside = self.told.get(&its).filter(|_| open);
            let mut r: Record = r.clone();
            r.insert("level".into(), Val::Num(way.len() as f64));
            r.insert("open".into(), Val::Flag(open));
            r.insert("empty".into(), Val::Flag(inside.is_some_and(|a| a.known && a.list.is_empty())));
            if paths {
                r.insert("path".into(), Val::Text(written(&its)));
            }
            out.list.push(r);
            out.files.push(crate::FileMark { below: way.to_vec(), ..f.clone() });
            if let Some(a) = inside {
                self.grow(out, a, &its, paths);
            }
        }
    }
}

/// The path of a way through the whole computer.
pub(crate) fn written(way: &[String]) -> String {
    if let [disk] = way { format!("{disk}\\") } else { way.join("\\") }
}

/// The source of a list that is a tree.
pub(crate) fn tree_in(skin: &Skin, part: usize) -> Option<&str> {
    match &skin.parts[part].kind {
        Kind::List { of: Source::Data(n), .. } => tree_of(n),
        _ => None,
    }
}

impl Skin {
    /// Whether this panel shows a tree of this source.
    pub fn has_tree(&self, panel: usize, feed: &str) -> bool {
        parts_of(self, panel).into_iter().any(|i| tree_in(self, i) == Some(feed))
    }
}

/// The parts that trees repeat, and how much further in each level stands.
pub(crate) fn indents(skin: &Skin) -> Vec<(usize, f32)> {
    let one = |i: usize| match &skin.parts[i].kind {
        Kind::List { each, indent, .. } => tree_in(skin, i).map(|_| (*each, *indent)),
        _ => None,
    };
    (0..skin.parts.len()).filter_map(one).collect()
}

/// What an arrow to the side does in a tree.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Branch {
    /// It has been folded or unfolded.
    Turned,
    /// The keyboard goes to the entry with this key.
    To(String),
    Nothing,
}

impl Session {
    /// Make the trees that are on the screen from what is known now.
    pub fn tell_trees(&mut self, skin: &Skin) {
        for (p, panel) in skin.panels.iter().enumerate() {
            if !self.is_open(skin, p) {
                continue;
            }
            let feeds: BTreeSet<&str> =
                parts_of(skin, p).into_iter().filter_map(|i| tree_in(skin, i)).collect();
            for feed in feeds {
                let paths = whole(skin, feed);
                self.tell_tree(&panel.name, feed, paths);
            }
        }
    }

    fn tell_tree(&mut self, panel: &str, feed: &str, paths: bool) {
        let Some(top) = self.fed.get(feed).cloned() else { return };
        let room = self.room(panel);
        let tree = room.trees.entry(feed.into()).or_default();
        if tree.made.as_ref().is_some_and(|(turn, from)| *turn == tree.turn && Rc::ptr_eq(from, &top)) {
            return;
        }
        let mut out = Answer { known: top.known, failed: top.failed.clone(), ..Default::default() };
        tree.grow(&mut out, &top, &[], paths);
        tree.made = Some((tree.turn, top));
        room.fed.insert(tree_name(feed), Rc::new(out));
    }

    /// The folders that a tree in this panel needs besides the first one.
    pub fn unfolded(&self, panel: &str, feed: &str) -> impl Iterator<Item = &Vec<String>> {
        let tree = self.rooms.get(panel).and_then(|r| r.trees.get(feed));
        tree.into_iter().flat_map(Tree::seen)
    }

    /// `"unfold item"` and the like. Whether it is another one now.
    pub(crate) fn unfold(&mut self, skin: &Skin, key: &str, how: Switch) -> bool {
        let list = self
            .entry_at(skin, key)
            .and_then(|(of, _)| if let Source::Data(n) = of { tree_of(n) } else { None });
        let Some(feed) = list else { return false };
        let Some((_, place, f)) = self.file(skin, key).filter(|f| f.2.folder) else { return false };
        let way = f.way(place);
        let (panel, feed) = (panel_of(key).to_string(), feed.to_string());
        let Some(tree) = self.rooms.get_mut(&panel).and_then(|r| r.trees.get_mut(&feed)) else {
            return false;
        };
        let was = tree.open.contains(&way);
        let now = how.apply(was) && way.len() < DEEPEST;
        if was == now {
            return false;
        }
        match now {
            true => _ = tree.open.insert(way),
            false => _ = tree.open.remove(&way),
        }
        tree.turn += 1;
        true
    }

    /// An arrow to the right unfolds the entry with this key, or goes into it. One to the left folds it, or goes to the folder
    /// around it. `None`: it is in no tree.
    pub fn branch(&mut self, skin: &Skin, key: &str, right: bool) -> Option<Branch> {
        let entry = around(skin, key)?.entry?.to_string();
        let (Source::Data(n), i) = self.entry_at(skin, &entry)? else { return None };
        tree_of(n)?;
        if self.unfold(skin, &entry, if right { Switch::On } else { Switch::Off }) {
            return Some(Branch::Turned);
        }
        let a = self.fed_of(panel_of(&entry)).get(n)?;
        let level = |i: usize| a.list.get(i).and_then(|r| r.get("level")).map(Val::show);
        let above = |i: usize| a.files.get(i).map_or(0, |f| f.below.len());
        let to = match right {
            true => Some(i + 1).filter(|t| level(*t).is_some() && above(*t) > above(i)),
            false => (0..i).rev().find(|t| above(*t) < above(i)),
        };
        let key = |t: usize| Some(format!("{}:{}", entry.rsplit_once(':')?.0, a.ids().get(t)?));
        Some(to.and_then(key).map_or(Branch::Nothing, Branch::To))
    }
}

/// Whether this source shows the whole computer.
pub(crate) fn whole(skin: &Skin, feed: &str) -> bool {
    matches!(skin.feed(feed).map(|f| &f.from), Some(Origin::Folder { folder, .. }) if folder == COMPUTER)
}

/// What a source needs to know when it is shown as a tree. See [`crate::Manner`].
pub(crate) fn mark(skin: &mut Skin) {
    let trees: BTreeSet<String> =
        (0..skin.parts.len()).filter_map(|i| tree_in(skin, i)).map(String::from).collect();
    for f in skin.feeds.iter_mut().filter(|f| trees.contains(&f.name)) {
        if let Origin::Folder { manner, .. } = &mut f.from {
            manner.tree = true;
        }
    }
}

pub(crate) fn check(rd: &Reader, skin: &Skin, at: usize, a: &Action) {
    if let Action::Unfold(how) = a
        && !(0..skin.parts.len()).any(|i| tree_in(skin, i).is_some())
    {
        let word = match how {
            Switch::On => "unfold",
            Switch::Off => "fold",
            Switch::Flip => "toggle",
        };
        rd.report(at, format!("\"{word} item\" only works in a tree, such as of = \"data.places.tree\""));
    }
}
