//! Files that the person carries with the mouse: out of a list with `drag = true`, and into one with `drop = true`. Here
//! it only becomes clear which files are meant and where they would go. The program does the rest.
//!
//! Invariants:
//! - Pulling a file of a list with `drag` never moves the panel. Everywhere else in the panel pulling does.
//! - Files only go where the skin may ask to change something, and into the folder that is shown there at that moment.
use crate::branches::tree_of;
use crate::feed::{Origin, source_of};
use crate::order::has_order;
use crate::places::panel_of;
use crate::reader::Reader;
use crate::session::part_of;
use crate::skin::{Kind, Skin, Source};
use crate::tabs::tabs_of;
use crate::{FileMark, Session, within};

/// Files in the hand of the person: where they come from, and which.
#[derive(Clone, Debug, PartialEq)]
pub struct Lift {
    pub feed: String,
    /// The way from the folder of the source to theirs.
    pub place: Vec<String>,
    pub files: Vec<FileMark>,
}

/// Where files would go that are let go now.
#[derive(Clone, Debug, PartialEq)]
pub struct Landing {
    pub feed: String,
    pub place: Vec<String>,
    /// The key of the list, or of a folder in it.
    pub key: String,
    /// It is a folder in the list.
    pub folder: bool,
}

/// The list around the part with this key, and the key of the entry in it, if it is in one.
pub(crate) struct Around<'a> {
    pub kind: &'a Kind,
    list: &'a str,
    pub entry: Option<&'a str>,
}

pub(crate) fn around<'a>(skin: &'a Skin, key: &'a str) -> Option<Around<'a>> {
    let mut end = 0;
    for piece in key.split('/') {
        end += piece.len();
        let of = skin.parts.iter().find(|p| p.name == part_of(piece)).map(|p| &p.kind);
        if let Some(kind @ Kind::List { .. }) = of {
            let next = key[end..].strip_prefix('/').and_then(|r| r.split('/').next());
            let entry = next.filter(|n| n.contains(':')).map(|n| &key[..end + 1 + n.len()]);
            return Some(Around { kind, list: &key[..end], entry });
        }
        end += 1;
    }
    None
}

impl Session {
    /// Whether the part with this key belongs to a file that can be carried away.
    pub fn can_lift(&self, skin: &Skin, key: &str) -> bool {
        around(skin, key)
            .is_some_and(|a| a.entry.is_some() && matches!(a.kind, Kind::List { drag: true, .. }))
            && self.files_at(skin, key).is_some()
    }

    /// The person carries this file away, with all that are chosen with it. One that is not chosen goes alone.
    pub fn lift(&mut self, skin: &Skin, key: &str) -> Option<Lift> {
        if !self.can_lift(skin, key) {
            return None;
        }
        self.choose_for_menu(skin, key);
        let (feed, place, first, others) = self.files_at(skin, key)?;
        Some(Lift { feed, place, files: std::iter::once(first).chain(others).collect() })
    }

    /// Where files would go that are let go over the part with this key.
    pub fn landing(&self, skin: &Skin, key: &str) -> Option<Landing> {
        let a = around(skin, key)?;
        let Kind::List { of: Source::Data(feed), drop: true, .. } = a.kind else { return None };
        // What is shown may be from before, or nobody has allowed it yet.
        let shown = self.fed_of(panel_of(key)).get(feed).filter(|f| f.known && f.failed.is_none())?;
        let (tree, tab, feed) = (tree_of(feed).is_some(), tabs_of(feed), source_of(feed));
        if !skin.changes(feed) {
            return None;
        }
        if let Some(feed) = tab {
            // Into the folder of that tab, which need not be the one that is shown. Beside the tabs there is none.
            let (entry, (_, i)) = (a.entry?, self.entry_at(skin, key)?);
            let id = shown.list.get(i)?.get("id")?.number();
            let place = self.place_of_tab(panel_of(key), feed, id.map(|n| n as u64), i)?;
            return Some(Landing { feed: feed.into(), place, key: entry.into(), folder: true });
        }
        let mut to =
            Landing { feed: feed.into(), place: shown.place.clone(), key: a.list.into(), folder: false };
        if let Some(entry) = a.entry
            && let Some((_, _, f)) = self.file(skin, entry).filter(|f| f.2.folder)
        {
            to.place = f.way(&to.place);
            (to.key, to.folder) = (entry.into(), true);
        } else if tree {
            // Beside its entries there is no folder that somebody could mean.
            return None;
        }
        Some(to)
    }

    /// Whether the files in the hand would go to the thing with this key: a list, a folder in it, or what is around the list.
    pub(crate) fn receives(&self, key: &str) -> bool {
        self.receiving.as_ref().is_some_and(|r| r.key == key || !r.folder && within(&r.key, key))
    }
}

/// Mistakes with `drag` and `drop` that only show when the whole file has been read.
pub(crate) fn check(rd: &Reader, skin: &Skin, at: usize, kind: &Kind) {
    let Kind::List { of, drag, drop, .. } = kind else { return };
    let from = match of {
        Source::Data(n) => match skin.feed(tree_of(n).or(tabs_of(n)).unwrap_or(n)) {
            Some(f) => Some(&f.from),
            // That is said elsewhere.
            None => return,
        },
        _ => None,
    };
    for (word, _) in [("drag", drag), ("drop", drop)].into_iter().filter(|w| *w.1) {
        match from {
            Some(Origin::Folder { folder, .. }) => {
                if word == "drop" && !skin.change.contains(folder) {
                    let name = crate::read_feed::written(folder);
                    let how = format!("add change = [{name}] under [permissions]");
                    rd.report(at, format!("drop = true needs permission: {how}"));
                }
            }
            _ if word == "drag" && has_order(of) => {}
            _ if word == "drag" => rd.report(
                at,
                "drag only works in a list of a source with from = \"folder\", and of \"tray\", \"apps.pinned\", \"programs.pinned\" or tabs",
            ),
            _ => rd.report(at, format!("{word} only works in a list of a source with from = \"folder\"")),
        }
    }
}
