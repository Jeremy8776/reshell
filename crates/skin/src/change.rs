//! Orders that change files: another name, the Recycle Bin, cut, paste, a new file or folder, and taking the last one back. Here it
//! only becomes clear what is meant. The program asks for permission and does it.
//!
//! Invariants:
//! - Only the person gives these orders, with a click or a key, and at once. No timer, no script and nothing that has
//!   waited can. `read_on.rs` sees to it that a skin cannot be written in another way.
//! - An order names the file as it was when it was shown. The new name is what the person typed in a field of the panel
//!   that is about this file. No script reaches that, so a name is never made up.
use crate::effect::Effect;
use crate::entry::FileMark;
use crate::feed::{Origin, source_of};
use crate::places::panel_of;
use crate::reader::Reader;
use crate::session::{Session, Who};
use crate::skin::{Action, Kind, Skin, Source};
use crate::value::{Name, Val};

/// What is to be changed, in the folder that comes with it.
#[derive(Clone, Debug, PartialEq)]
pub enum FileChange {
    /// `to` is the whole new name on the disk. Empty when nothing was typed.
    Rename {
        what: FileMark,
        to: String,
    },
    Recycle(Vec<FileMark>),
    Cut(Vec<FileMark>),
    /// A shortcut to each, beside it.
    Link(Vec<FileMark>),
    /// Out of the Recycle Bin, back to where they were.
    Restore(Vec<FileMark>),
    /// Into a ZIP file beside the first one.
    Compress(Vec<FileMark>),
    /// Out of these ZIP files, each into a folder beside it.
    Extract(Vec<FileMark>),
    Paste,
    NewFolder,
    /// Of one of the kinds of a source with `from = "new_files"`, by its ending.
    NewFile(String),
}

impl Skin {
    /// Whether it may ask to change files in the folder of this source.
    pub fn changes(&self, feed: &str) -> bool {
        self.feed(feed)
            .is_some_and(|f| matches!(&f.from, Origin::Folder { folder, .. } if self.change.contains(folder)))
    }
}

impl Session {
    fn change(&mut self, skin: &Skin, feed: String, place: Vec<String>, what: FileChange) {
        if skin.changes(&feed) {
            self.effects.push(Effect::Change { feed, place, what });
        }
    }

    /// `"rename item"`, in a panel about a file where its name was typed.
    pub(crate) fn rename(&mut self, skin: &Skin, who: &Who) {
        let Some(a) = self.about.get(panel_of(&who.key)) else { return };
        let (Some(what), Some(typed)) = (a.file.clone(), a.entry.get("name").map(Val::show)) else { return };
        if typed == a.name {
            return;
        }
        // What was not shown of the name, such as the ending of a link, stays.
        let hidden = what.file.strip_prefix(&a.name).unwrap_or_default();
        let typed = typed.trim();
        let to = if typed.is_empty() { String::new() } else { format!("{typed}{hidden}") };
        let (feed, place) = (a.feed.clone(), a.place.clone());
        self.change(skin, feed, place, FileChange::Rename { what, to });
    }

    /// `"recycle item"`, `"restore item"`, `"cut item"`, `"link item"`, `"compress item"` and `"extract item"`: the file that was clicked, and those that are chosen with it.
    pub(crate) fn change_files(&mut self, skin: &Skin, who: &Who, how: fn(Vec<FileMark>) -> FileChange) {
        let Some((feed, place, first, others)) = self.files_at(skin, &who.key) else { return };
        let all = std::iter::once(first).chain(others).collect();
        self.change(skin, feed, place, how(all));
    }

    /// `"paste name"` and `"new_folder name"`: into the folder that is shown where this was clicked. In the menu of a
    /// file that is the folder of the file.
    pub(crate) fn change_here(&mut self, skin: &Skin, who: &Who, feed: String, what: FileChange) {
        let place = match self.about.get(panel_of(&who.key)).filter(|a| a.feed == feed) {
            Some(a) => a.file.as_ref().map_or(a.place.clone(), |f| f.place(&a.place)),
            // Before the first answer nobody knows whether this folder may be seen at all.
            None => match self.fed_of(&self.goes_in(&who.key)).get(&feed) {
                Some(a) => a.place.clone(),
                None => return,
            },
        };
        self.change(skin, feed, place, what);
    }

    /// `"new_file name txt"`, or with `item` in a list of the kinds.
    pub(crate) fn new_file(&mut self, skin: &Skin, who: &Who, feed: String, ending: Option<String>) {
        let of = || self.entry(skin, &who.key)?.get("ending").map(Val::show);
        if let Some(ending) = ending.or_else(of) {
            self.change_here(skin, who, feed, FileChange::NewFile(ending));
        }
    }

    /// How many letters of a name to mark when the person begins to type another one: without its ending, as Explorer
    /// does. `None`: this is no name of a file, or all of it.
    pub fn stem(&self, skin: &Skin, key: &str) -> Option<usize> {
        let (_, _, f) = self.file(skin, key).filter(|_| self.entry_at(skin, key).is_none())?;
        let name = &self.about.get(panel_of(key))?.name;
        // The ending of a link is not shown.
        if f.folder || *name != f.file {
            return None;
        }
        name.rsplit_once('.').map(|n| n.0.chars().count()).filter(|n| *n > 0)
    }
}

/// Mistakes with these actions that only show when the whole file has been read.
pub(crate) fn check(rd: &Reader, skin: &Skin, at: usize, a: &Action) {
    let word = match a {
        Action::RenameItem => "rename item".to_string(),
        Action::RecycleItem => "recycle item".into(),
        Action::RestoreItem => "restore item".into(),
        Action::CutItem => "cut item".into(),
        Action::LinkItem => "link item".into(),
        Action::CompressItem => "compress item".into(),
        Action::ExtractItem => "extract item".into(),
        Action::Paste(n) => format!("paste {n}"),
        Action::NewFolder(n) => format!("new_folder {n}"),
        Action::NewFile(n, _) => format!("new_file {n}"),
        Action::UndoChange => "undo change".into(),
        _ => return,
    };
    let folder = |n: &str| match skin.feed(n).map(|f| &f.from) {
        Some(Origin::Folder { folder, .. }) => Some(folder.as_str()),
        _ => None,
    };
    let of: Vec<&str> = match a {
        Action::Paste(n) | Action::NewFolder(n) | Action::NewFile(n, _) => match folder(n) {
            Some(f) => vec![f],
            None => {
                let all = skin.feeds.iter().map(|f| f.name.as_str()).filter(|n| folder(n).is_some());
                let hint = crate::reader::did_you_mean(n, all);
                let what = format!("needs a source called \"{n}\" with from = \"folder\"{hint}");
                return rd.report(at, format!("\"{word}\" {what}"));
            }
        },
        Action::UndoChange => skin.asks.folders.iter().map(String::as_str).collect(),
        _ => {
            let listed = skin.parts.iter().filter_map(|p| match &p.kind {
                Kind::List { of: Source::Data(n), .. } => folder(source_of(n)),
                _ => None,
            });
            listed.collect()
        }
    };
    let kinds = |p: &crate::skin::Part| matches!(&p.kind, Kind::List { of: Source::Data(n), .. } if skin.feed(n).is_some_and(|f| f.from == Origin::NewFiles));
    if matches!(a, Action::NewFile(_, None)) && !skin.parts.iter().any(kinds) {
        rd.report(at, format!("\"{word} item\" only works in a list of a source with from = \"new_files\""));
    }
    let types = |k: &Kind| *k == Kind::Field(Name::Item("name".into()));
    if of.is_empty() && *a != Action::UndoChange {
        rd.report(at, format!("\"{word}\" only works in a list of a source with from = \"folder\""));
    } else if !of.iter().any(|f| skin.change.iter().any(|c| c == f)) {
        let name = of.first().map_or("Desktop".into(), |f| crate::read_feed::written(f));
        rd.report(at, format!("\"{word}\" needs permission: add change = [{name}] under [permissions]"));
    } else if *a == Action::RenameItem
        && !(skin.panels.iter().any(|p| p.about) && skin.parts.iter().any(|p| types(&p.kind)))
    {
        let how = "needs a field with value = \"item.name\" in a panel with of = \"item\", for the new name";
        rd.report(at, format!("\"{word}\" {how}"));
    }
}
