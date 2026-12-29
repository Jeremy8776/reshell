//! What the entries of lists stand for: open windows, installed programs, icons beside the clock, files, notifications, and entries
//! of the skin's own.
use crate::pins::Pin;
use crate::skin::Which;
use crate::value::{Record, Val};

/// An open window.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct App {
    pub id: u64,
    pub title: String,
    pub minimised: bool,
    /// It asks for attention, and nobody has looked at it since.
    pub attention: bool,
    /// Changes whenever there is a new icon; `None` while there is none yet.
    pub icon: Option<u32>,
    /// The one it is on, for the most part.
    pub screen: isize,
    /// Larger for one that was used later.
    pub used: u64,
}

/// An installed program.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Program {
    /// Never the same as the one of a window.
    pub id: u64,
    pub name: String,
    pub icon: Option<u32>,
    /// It was started here not long ago.
    pub recent: bool,
    /// Its place among those that are pinned.
    pub pinned: Option<usize>,
}

impl Program {
    /// Those that a list wants, in its order. `all` begins with the ones that were started last.
    pub fn pick(all: &[Program], which: Which) -> Vec<&Program> {
        let mut out: Vec<&Program> = all.iter().collect();
        match which {
            Which::All => {}
            Which::Names => out.sort_by_cached_key(|p| p.name.to_lowercase()),
            Which::Recent => out.retain(|p| p.recent),
            Which::Pinned => {
                out.retain(|p| p.pinned.is_some());
                out.sort_by_key(|p| p.pinned);
            }
        }
        out
    }
}

/// The icon of a program beside the clock.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TrayIcon {
    /// Never the same as the one of a window or an installed program.
    pub id: u64,
    pub name: String,
    /// All that the program says about it. Can have several lines.
    pub tip: String,
    pub icon: Option<u32>,
}

/// What a skin does not see of a file, a folder, a notification or a copied text in a list.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct FileMark {
    /// Never the same as the one of a window, an installed program or an icon beside the clock.
    pub id: u64,
    /// As it is called on the disk. Empty for a notification and a copied text.
    pub file: String,
    /// The way to its folder from the one that is shown, when it was found further down.
    pub below: Vec<String>,
    pub folder: bool,
    /// What the disk says to tell it from another one that gets its name later. Nothing here reads it.
    pub stamp: [u64; 2],
    /// The number of its picture, and which version of it. `None` while there is none yet. A notification has the
    /// one of its program.
    pub icon: Option<(u64, u32)>,
}

impl FileMark {
    /// The way to the folder that it is in. `place`: the one that is shown.
    pub fn place(&self, place: &[String]) -> Vec<String> {
        place.iter().chain(&self.below).cloned().collect()
    }
    /// The way to itself.
    pub fn way(&self, place: &[String]) -> Vec<String> {
        place.iter().chain(&self.below).chain([&self.file]).cloned().collect()
    }
}

/// One entry of a list.
#[derive(Clone, Copy, Debug)]
pub enum Entry<'a> {
    /// With how many notifications wait there, and whether its program is pinned.
    App {
        app: &'a App,
        active: bool,
        notices: u32,
        pinned: bool,
    },
    /// A pinned program without a window, and the same number for it.
    Pin(&'a Pin, u32),
    Program(&'a Program),
    Tray(&'a TrayIcon),
    File(&'a Record, &'a FileMark),
    Own(&'a Record),
}

/// Something with an icon that a list entry stands for: an open window, an installed program, an icon beside the
/// clock or a file.
#[derive(Clone, Copy, Debug)]
pub struct Thing<'a> {
    pub id: u64,
    pub name: &'a str,
    /// The number of its picture, and which version of it. Files of one kind share a picture.
    pub icon: Option<(u64, u32)>,
    /// Its picture may still be on its way: see `photos.rs`.
    pub file: bool,
    pub minimised: bool,
    pub attention: bool,
}

impl<'a> Thing<'a> {
    fn plain(id: u64, name: &'a str, icon: Option<u32>) -> Thing<'a> {
        Thing { id, name, icon: icon.map(|v| (id, v)), file: false, minimised: false, attention: false }
    }
}

/// What the entries of `apps` know about themselves.
pub const APP_FIELDS: [&str; 7] = ["title", "minimised", "active", "attention", "open", "pinned", "notices"];

/// And those of `programs`.
pub const PROGRAM_FIELDS: [&str; 2] = ["name", "pinned"];

/// And those of `tray`.
pub const TRAY_FIELDS: [&str; 2] = ["name", "tip"];

/// And those of `screens`.
pub const SCREEN_FIELDS: [&str; 9] =
    ["name", "number", "main", "width", "height", "scale", "hertz", "brightness", "picked"];

impl<'a> Entry<'a> {
    pub fn thing(&self) -> Option<Thing<'a>> {
        match self {
            Entry::App { app, .. } => Some(Thing {
                id: app.id,
                name: &app.title,
                icon: app.icon.map(|v| (app.id, v)),
                file: false,
                minimised: app.minimised,
                attention: app.attention,
            }),
            Entry::Pin(p, _) => Some(Thing::plain(p.id, &p.name, p.icon)),
            Entry::Program(p) => Some(Thing::plain(p.id, &p.name, p.icon)),
            Entry::Tray(t) => Some(Thing::plain(t.id, &t.name, t.icon)),
            Entry::File(r, f) => {
                let name = ["name", "app", "text"].iter().find_map(|n| r.get(*n));
                let name = name.map_or("", |n| if let Val::Text(t) = n { t } else { "" });
                Some(Thing { icon: f.icon, file: true, ..Thing::plain(f.id, name, None) })
            }
            Entry::Own(_) => None,
        }
    }
    /// What a search looks at.
    pub fn searched(&self) -> &'a str {
        let own = |r: &'a Record| ["name", "text", "title"].iter().find_map(|n| r.get(*n));
        match self {
            Entry::Own(r) => match own(r) {
                Some(Val::Text(t)) => t,
                _ => "",
            },
            e => e.thing().map_or("", |t| t.name),
        }
    }
    pub(crate) fn get(&self, field: &str) -> Val {
        match self {
            Entry::App { app, active, notices, pinned } => match field {
                "title" => Val::Text(app.title.clone()),
                "minimised" => Val::Flag(app.minimised),
                "active" => Val::Flag(*active),
                "attention" => Val::Flag(app.attention),
                "open" => Val::Flag(true),
                "pinned" => Val::Flag(*pinned),
                "notices" => Val::Num(*notices as f64),
                _ => Val::Nothing,
            },
            Entry::Pin(p, notices) => match field {
                "title" => Val::Text(p.name.clone()),
                "minimised" | "active" | "attention" | "open" => Val::Flag(false),
                "pinned" => Val::Flag(true),
                "notices" => Val::Num(*notices as f64),
                _ => Val::Nothing,
            },
            Entry::Program(p) => match field {
                "name" => Val::Text(p.name.clone()),
                "pinned" => Val::Flag(p.pinned.is_some()),
                _ => Val::Nothing,
            },
            Entry::Tray(t) => match field {
                "name" => Val::Text(t.name.clone()),
                "tip" => Val::Text(t.tip.clone()),
                _ => Val::Nothing,
            },
            Entry::Own(r) | Entry::File(r, _) => r.get(field).cloned().unwrap_or_default(),
        }
    }
    /// What a script gets to know about a window or a pinned program.
    pub fn record(&self) -> Record {
        let id = self.thing().map_or(Val::Nothing, |t| Val::Text(t.id.to_string()));
        let fields = APP_FIELDS.iter().map(|f| (f.to_string(), self.get(f)));
        fields.chain([("id".into(), id)]).collect()
    }
    /// The entry in use. It keeps its place when others have to go.
    pub fn active(&self) -> bool {
        self.get("active").holds()
    }
}
