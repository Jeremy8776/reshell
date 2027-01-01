//! Data sources, written as `[data.name]`: what a skin wants to know beyond the readings that Reshell has by itself,
//! and what came of asking. Who asks Windows is the crate `sources`; here is only what the format says about it.
//!
//! In the code a source is a feed, because `Source` is where the entries of a list come from.
use crate::chosen::{CHOSEN, chosen_name};
use crate::copied::Copied;
use crate::entry::FileMark;
pub use crate::folder_view::*;
use crate::go::{STEPS, steps_name};
use crate::helper::Helping;
use crate::mixer::Heard;
use crate::skin::{Kind, Skin, Source};
use crate::value::{Name, Record, Val};
use crate::web::Web;
use reshell_address::Target;
pub use reshell_items::Kind as ItemKind;
use std::collections::BTreeMap;
use std::rc::Rc;

/// In one skin.
pub const MOST_FEEDS: usize = 20;
/// Entries that one source can give.
pub const MOST_ENTRIES: usize = 500;

/// The same for a folder, where people have more.
pub const MOST_FILES: usize = 20_000;

/// The names that `data` had in scripts by itself from the start, so no source can have one of them.
pub const SCRIPT_DATA: [&str; 29] = [
    "cpu",
    "memory",
    "memory_used",
    "memory_free",
    "memory_total",
    "volume",
    "muted",
    "sound_output",
    "battery",
    "battery_charging",
    "power_plugged",
    "power_mode",
    "brightness",
    "brightness_screen",
    "network",
    "network_kind",
    "wifi",
    "bluetooth",
    "apps",
    "language",
    "language_name",
    "year",
    "month",
    "day",
    "weekday",
    "hour",
    "minute",
    "second",
    "seconds",
];

/// Those that came later. A skin from before can have a source with such a name, and then that one counts.
pub const LATER_DATA: [&str; 7] =
    ["uptime", "computer", "user", "network_address", "network_address6", "battery_left", "week_first"];

/// What every source knows about itself.
pub const STATES: [&str; 3] = ["waiting", "failed", "age"];
const MEDIA_FIELDS: [&str; 8] = ["title", "artist", "album", "app", "playing", "position", "length", "cover"];

/// `busy`: it is still looking in the folders inside. `whole`: nothing that fits was left out. `deep`: these are from the folders
/// inside as well. The panel knows the last ones.
const FOLDER_VALUES: [&str; 12] = [
    "here", "depth", "count", "more", "busy", "whole", "deep", STEPS[0], STEPS[1], STEPS[2], CHOSEN[0],
    CHOSEN[1],
];
/// `short`: the name without its ending. `online`: what is in it is not on this computer.
/// `folder`: the way to it from the folder that is shown, when it is further down. `group`: what it stands together with, and
/// `group_count` how many those are.
const FILE_FIELDS: [&str; 11] = [
    "name",
    "short",
    "kind",
    "ending",
    "size",
    "changed",
    "hidden",
    "online",
    "folder",
    "group",
    "group_count",
];
/// What the folder "Computer" says as well: the whole path of the one that is shown.
const COMPUTER_VALUES: [&str; 1] = ["path"];
/// And of its disks: the bytes that are free, and how full it is, from 0 to 1.
const DISK_FIELDS: [&str; 2] = ["free", "used"];
/// And of what is in the Recycle Bin: the folder that it was in. Its `changed` is when it was deleted.
const BIN_FIELD: &str = "from";
const NOTICE_VALUES: [&str; 2] = ["count", "fresh"];
const NOTICE_FIELDS: [&str; 4] = ["app", "title", "text", "time"];
/// Buttons of one question.
pub const MOST_BUTTONS: usize = 5;
/// `buttons`: how many it has. The others are the words on them.
const QUESTION_FIELDS: [&str; 10] =
    ["app", "title", "text", "time", "buttons", "button_1", "button_2", "button_3", "button_4", "button_5"];
/// `idle`: too little is typed. `whole`: nothing was left out.
const SEARCH_VALUES: [&str; 4] = ["count", "busy", "whole", "idle"];
const SEARCH_FIELDS: [&str; 9] =
    ["name", "short", "kind", "ending", "size", "changed", "hidden", "online", "folder"];
const CLIP_VALUES: [&str; 1] = ["count"];
const CLIP_FIELDS: [&str; 6] = ["text", "time", "picture", "width", "height", "pinned"];
/// `more`: how many are left out. `today`: the day it is, as entries have it. `removed`: there is one that can be put back.
/// `reading`: `"read items"` was clicked, and not everything has answered yet.
/// `version`: another number whenever something in the list is different.
const ITEM_VALUES: [&str; 6] = ["count", "more", "today", "removed", "reading", "version"];
const ITEM_FIELDS: [&str; 12] =
    ["kind", "title", "text", "place", "day", "last", "time", "until", "done", "late", "source", "own"];
/// Of the one that is the lowest. `low`: it should be charged soon. `level` goes from 0 to 1, and `percent` is the same for a text.
const BATTERY_VALUES: [&str; 7] = ["count", "name", "kind", "level", "percent", "charging", "low"];
/// `kind`: "mouse", "keyboard", "headphones", "controller" or "other". `rough`: it only knows four steps. `away`: it is asleep,
/// and the rest is what it said last.
const BATTERY_FIELDS: [&str; 8] = ["name", "kind", "level", "percent", "charging", "low", "rough", "away"];
/// The folders of Windows that go by their name.
pub const FOLDERS: [&str; 7] = ["Desktop", "Documents", "Downloads", "Pictures", "Music", "Videos", RECENT];
/// Shortcuts to the files and folders that the person has opened lately, in any program.
pub const RECENT: &str = "Recent";
/// The folder that has all disks of this computer in it.
pub const COMPUTER: &str = "Computer";
/// The one with everything that is in the Recycle Bin.
pub const RECYCLE_BIN: &str = "Recycle Bin";
/// Under `[permissions]`, beside [`COMPUTER`]: also the folders of other computers.
pub const NETWORK: &str = "Network";

/// One `[data.name]`.
#[derive(Clone, Debug, PartialEq)]
pub struct Feed {
    pub name: String,
    pub from: Origin,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Origin {
    /// A performance counter of Windows, by its English name.
    Counter {
        path: String,
        join: Option<Join>,
        /// Seconds.
        every: f32,
    },
    /// What is playing.
    Media,
    /// The names in a folder.
    Folder {
        /// One of [`FOLDERS`], a full path, [`COMPUTER`] or [`RECYCLE_BIN`]. The person allows exactly this.
        folder: String,
        /// Files with these endings only, in small letters. Empty: all.
        only: Vec<String>,
        manner: Manner,
    },
    /// The notifications of Windows.
    Notices,
    /// What waits for an answer: new notifications with buttons, and programs that ask.
    Questions,
    /// Files with these letters in their name, in these folders and all folders inside them.
    Search {
        /// Each as in `Folder`.
        folders: Vec<String>,
        /// The text of the skin, in `my.`, that has the letters.
        find: String,
    },
    /// The kinds of files that Windows and the programs offer to make.
    NewFiles,
    /// The texts in the clipboard history of Windows, and more when the skin has leave for that.
    Clips(Copied),
    /// Events, tasks and notes: those of Reshell and those of everything that the person has connected.
    Items(Items),
    /// JSON from one web address.
    Web(Box<Web>),
    /// Whether something answers, and how fast.
    Ping {
        host: Target,
        /// Seconds.
        every: f32,
    },
    /// How loud the sound of the computer is, in so many bands from low to high tones.
    Sound { bands: u8 },
    /// How loud each program, output or microphone is, and which are in use.
    Mixer(Heard),
    /// The batteries of mice, headphones and so on.
    Batteries,
    /// What a program says that the person has put on the computer.
    Helper(Box<Helping>),
}

/// Which of them a skin shows.
#[derive(Clone, Debug, PartialEq)]
pub struct Items {
    /// Never empty: without a word about them, all that the skin may see.
    pub kinds: Vec<ItemKind>,
    /// This text of the skin, in `my.`, has the day, such as "2027-01-03". `None`: today.
    pub day: Option<String>,
    /// So many days before and after it.
    pub back: u16,
    pub ahead: u16,
    /// Also those on no day.
    pub undated: bool,
}

/// How one number is made of many.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Join {
    Sum,
    Max,
    Average,
}

impl Join {
    pub const ALL: [(&str, Join); 3] = [("sum", Join::Sum), ("max", Join::Max), ("average", Join::Average)];
}

impl Origin {
    /// Names of what it says, without the states.
    pub fn values(&self) -> Vec<&str> {
        match self {
            Origin::Media => MEDIA_FIELDS.to_vec(),
            Origin::Folder { folder, .. } if folder == COMPUTER => {
                FOLDER_VALUES.into_iter().chain(COMPUTER_VALUES).collect()
            }
            Origin::Folder { .. } => FOLDER_VALUES.to_vec(),
            Origin::Notices => NOTICE_VALUES.to_vec(),
            Origin::Search { .. } => SEARCH_VALUES.to_vec(),
            Origin::Clips(_) | Origin::Questions | Origin::NewFiles => CLIP_VALUES.to_vec(),
            Origin::Items(_) => ITEM_VALUES.to_vec(),
            Origin::Web(w) => w.pick.iter().map(|p| p.0.as_str()).collect(),
            Origin::Helper(h) => h.taken.pick.iter().map(|p| p.0.as_str()).collect(),
            Origin::Counter { .. } if self.lists() => vec![],
            Origin::Counter { .. } => vec!["value"],
            Origin::Ping { .. } => vec!["ms"],
            Origin::Sound { .. } => vec!["level"],
            Origin::Mixer(h) => h.values(),
            Origin::Batteries => BATTERY_VALUES.to_vec(),
        }
    }
    /// What each of its entries knows. Empty when it is no list.
    pub fn fields(&self) -> Vec<&str> {
        match self {
            Origin::Media => MEDIA_FIELDS.to_vec(),
            Origin::Folder { folder, .. } if folder == COMPUTER => {
                FILE_FIELDS.into_iter().chain(DISK_FIELDS).chain([BIN_FIELD]).collect()
            }
            Origin::Folder { folder, .. } if folder == RECYCLE_BIN => {
                FILE_FIELDS.into_iter().chain([BIN_FIELD]).collect()
            }
            Origin::Folder { .. } => FILE_FIELDS.to_vec(),
            Origin::Notices => NOTICE_FIELDS.to_vec(),
            Origin::Questions => QUESTION_FIELDS.to_vec(),
            Origin::Search { .. } => SEARCH_FIELDS.to_vec(),
            Origin::Clips(_) => CLIP_FIELDS.to_vec(),
            Origin::NewFiles => vec!["name", "ending"],
            Origin::Items(_) => ITEM_FIELDS.to_vec(),
            Origin::Web(w) => w.row.iter().map(|p| p.0.as_str()).collect(),
            Origin::Helper(h) => h.taken.row.iter().map(|p| p.0.as_str()).collect(),
            Origin::Counter { .. } if self.lists() => vec!["name", "value"],
            Origin::Counter { .. } | Origin::Ping { .. } => vec![],
            Origin::Sound { .. } => vec!["value"],
            Origin::Mixer(h) => h.fields(),
            Origin::Batteries => BATTERY_FIELDS.to_vec(),
        }
    }
    /// Those of both that are pictures.
    pub fn pictures(&self) -> Vec<&str> {
        match self {
            Origin::Media => vec!["cover"],
            Origin::Clips(_) => vec!["picture"],
            Origin::Web(w) => w.pictures.iter().map(String::as_str).collect(),
            _ => vec![],
        }
    }
    /// Whether a list can show it.
    pub fn lists(&self) -> bool {
        match self {
            Origin::Media
            | Origin::Folder { .. }
            | Origin::Search { .. }
            | Origin::Notices
            | Origin::Questions
            | Origin::Items(_)
            | Origin::NewFiles
            | Origin::Sound { .. }
            | Origin::Mixer(_)
            | Origin::Batteries
            | Origin::Clips(_) => true,
            Origin::Ping { .. } => false,
            Origin::Web(w) => w.rows.is_some(),
            Origin::Helper(h) => h.taken.rows.is_some(),
            Origin::Counter { path, join, .. } => join.is_none() && path.contains('*'),
        }
    }
    /// Whether nothing of it may be read for a skin before the person has said yes. How loud it is says no more than what is
    /// playing does, and neither can leave the computer.
    pub fn private(&self) -> bool {
        !matches!(
            self,
            Origin::Media
                | Origin::NewFiles
                | Origin::Counter { .. }
                | Origin::Sound { .. }
                | Origin::Mixer(_)
                | Origin::Batteries
        )
    }
}

/// What a source said last, and how it is doing.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Answer {
    pub values: Record,
    /// An `id` in them tells them apart. Nobody sees it but scripts.
    pub list: Vec<Record>,
    /// Its numbers go from 0 to 1, and not from 0 to 100 as those of most sources. A meter wants to know.
    pub shares: bool,
    /// There was an answer. It stays when a later try goes wrong.
    pub known: bool,
    /// Why the last try went wrong. Only for the person, not for the skin.
    pub failed: Option<String>,
    /// Whole minutes since the answer.
    pub age: u32,
    /// Of a folder: the way to this one from the one that the skin names.
    pub place: Vec<String>,
    /// The same with a name for each step, to show it. See `crumbs`.
    pub way: Vec<Record>,
    /// The letters that everything in `list` fits already. Then its order is the one that was asked for.
    pub sought: String,
    /// And what each entry of `list` stands for.
    pub files: Vec<FileMark>,
    pub memo: crate::memo::Memo,
}

/// The answers for one skin, by the names of its sources. One that is missing is still waited for.
pub type Fed = BTreeMap<String, Rc<Answer>>;

impl Answer {
    pub fn get(&self, field: &str) -> Val {
        match field {
            "waiting" => Val::Flag(!self.known),
            "failed" => Val::Flag(self.failed.is_some()),
            "age" if self.known => Val::Num(self.age as f64),
            _ => self.values.get(field).cloned().unwrap_or_default(),
        }
    }
}

/// Something that a source said.
pub fn said(fed: &Fed, source: &str, field: &str) -> Val {
    let own = fed.get(source);
    // The panel knows these, and a page from the web can have a value with such a name.
    if STEPS.contains(&field) && own.is_none_or(|a| !a.values.contains_key(field)) {
        return fed.get(&steps_name(source)).map_or(Val::Flag(false), |a| a.get(field));
    }
    if CHOSEN.contains(&field) && own.is_none_or(|a| !a.values.contains_key(field)) {
        let none = if field == CHOSEN[0] { Val::Num(0.0) } else { Val::Nothing };
        return fed.get(&chosen_name(source)).map_or(none, |a| a.get(field));
    }
    own.map_or_else(|| Answer::default().get(field), |a| a.get(field))
}

/// The source that a list is about. It can show something else of it, such as the way to its folder.
pub(crate) fn source_of(name: &str) -> &str {
    name.split('/').next().unwrap_or(name)
}

/// A source that is on the screen.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Shown<'a> {
    pub feed: &'a Feed,
    /// Somebody looks at how far the song is, which changes every second.
    pub position: bool,
}

impl Skin {
    pub fn feed(&self, name: &str) -> Option<&Feed> {
        self.feeds.iter().find(|f| f.name == name)
    }

    /// The sources that these panels show. `mentions` says whether a script of theirs has a word in it.
    pub fn feeds_of(&self, panels: &[usize], mentions: &dyn Fn(&str) -> bool) -> Vec<Shown<'_>> {
        if self.feeds.is_empty() {
            return vec![];
        }
        let names = self.names_of(panels.iter().copied());
        let lists: Vec<&str> = panels
            .iter()
            .flat_map(|p| crate::check::parts_of(self, *p))
            .filter_map(|p| match &self.parts[p].kind {
                Kind::List { of: Source::Data(n), .. } => Some(source_of(n)),
                _ => None,
            })
            .collect();
        let shown = self.feeds.iter().filter_map(|feed| {
            let own = |n: &&&Name| matches!(n, Name::Data(s, _) if *s == feed.name);
            let (listed, said) = (lists.contains(&feed.name.as_str()), mentions(&feed.name));
            let position = |n: &Name| match n {
                Name::Data(s, f) => *s == feed.name && f == "position",
                Name::Item(f) => listed && f == "position",
                _ => false,
            };
            (listed || said || names.iter().any(|n| own(&n))).then(|| Shown {
                feed,
                position: feed.from == Origin::Media
                    && (names.iter().any(|n| position(n)) || said && mentions("position")),
            })
        });
        shown.collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Needs, parse};

    const SRC: &str = "[data.song]\nfrom='media'\n[data.net]\nfrom='counter'\ncounter='\\Memory\\Available Bytes'\n\
        [panel.a]\ncontent=['t']\n[panel.b]\ncontent=['l']\n[part.t]\ntext='{data.song.title}'\n\
        [part.l]\ntype='list'\nof='data.song'\neach='e'\n[part.e]\ntext='{item.position}'\n";

    #[test]
    fn only_what_is_shown_is_wanted() {
        let s = parse(SRC).unwrap_or_else(|e| panic!("{e}"));
        let of = |panels: &[usize], words: &[&str]| {
            let all = s.feeds_of(panels, &|w| words.contains(&w));
            all.into_iter().map(|f| (f.feed.name.clone(), f.position)).collect::<Vec<_>>()
        };
        assert_eq!(of(&[0], &[]), [("song".to_string(), false)]);
        assert_eq!(of(&[1], &[]), [("song".to_string(), true)]);
        assert_eq!(of(&[], &["net", "position"]), [("net".to_string(), false)]);
        assert_eq!(of(&[0], &["position"]), [("song".to_string(), false)], "not its own position");
        assert_eq!(of(&[0], &["song", "position"]), [("song".to_string(), true)]);
        assert_eq!(s.needs(), Needs::default());
    }

    #[test]
    fn states_come_from_the_answer() {
        let mut a = Answer { failed: Some("no".into()), age: 3, ..Default::default() };
        let get = |a: &Answer| ["waiting", "failed", "age", "x"].map(|f| a.get(f));
        assert_eq!(get(&a), [Val::Flag(true), Val::Flag(true), Val::Nothing, Val::Nothing]);
        (a.known, a.failed) = (true, None);
        assert_eq!(get(&a)[..3], [Val::Flag(false), Val::Flag(false), Val::Num(3.0)]);
        assert_eq!(super::said(&Fed::new(), "x", "waiting"), Val::Flag(true));
    }
}
