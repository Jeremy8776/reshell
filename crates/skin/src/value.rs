//! Values: what the system reports, what a skin keeps for itself (`my.`), and the names for both.
use crate::control::Controls;
use crate::feed::{self, Fed};
use crate::skin::Which;
use crate::time::{ClockStep, LocalTime, TimeFormat};
use std::collections::BTreeMap;

/// The named values of one entry of a list, or of a whole skin.
pub type Record = BTreeMap<String, Val>;

/// What text, conditions and scripts work with.
#[derive(Clone, Debug, Default, PartialEq)]
pub enum Val {
    #[default]
    Nothing,
    Flag(bool),
    Num(f64),
    Text(String),
    List(Vec<Record>),
    /// The cover of a song: its number among the pictures that the program keeps, and which version of it.
    Picture(u64, u32),
}

impl Val {
    pub fn number(&self) -> Option<f64> {
        match self {
            Val::Num(n) => Some(*n),
            Val::Flag(b) => Some(*b as u8 as f64),
            Val::Text(t) => t.trim().parse().ok().filter(|n: &f64| n.is_finite()),
            Val::List(l) => Some(l.len() as f64),
            Val::Nothing | Val::Picture(..) => None,
        }
    }
    /// Whether it counts as true when a condition only names it.
    pub fn holds(&self) -> bool {
        match self {
            Val::Nothing => false,
            Val::Flag(b) => *b,
            Val::Num(n) => *n != 0.0,
            Val::Text(t) => !t.is_empty(),
            Val::List(l) => !l.is_empty(),
            Val::Picture(..) => true,
        }
    }
    /// As people read it: whole numbers without a point, others with two digits at most.
    pub fn show(&self) -> String {
        match self {
            Val::Nothing => "–".into(),
            Val::Flag(b) => if *b { "yes" } else { "no" }.into(),
            Val::Num(n) if n.fract() == 0.0 => format!("{n:.0}"),
            Val::Num(n) => format!("{n:.2}").trim_end_matches('0').trim_end_matches('.').into(),
            Val::Text(t) => t.clone(),
            Val::List(l) => l.len().to_string(),
            Val::Picture(..) => "yes".into(),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Memory {
    pub used: u64,
    pub total: u64,
}

impl Memory {
    pub fn percent(&self) -> u8 {
        (self.used as f64 * 100.0 / self.total.max(1) as f64).round().clamp(0.0, 100.0) as u8
    }
}

/// Readings from the system. Load is whole per cent: smaller changes are not worth showing.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Data {
    pub cpu: Option<u8>,
    pub memory: Option<Memory>,
    pub time: LocalTime,
    pub controls: Controls,
    pub language: Option<Language>,
}

/// Of the keyboard, in the program that is in use.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Language {
    /// Two letters, such as "EN".
    pub short: String,
    pub name: String,
}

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

pub struct World<'a> {
    pub data: &'a Data,
    pub apps: &'a [App],
    /// Those used last come first, then by name.
    pub programs: &'a [Program],
    /// In the order of Windows.
    pub tray: &'a [TrayIcon],
    pub active: Option<u64>,
}

/// What a skin wants to know. Nothing else is read from the system.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Needs {
    pub clock: Option<ClockStep>,
    pub cpu: bool,
    pub memory: bool,
    /// Volume, and whether it is muted.
    pub sound: bool,
    pub brightness: bool,
    pub network: bool,
    /// Wi-Fi and Bluetooth.
    pub radios: bool,
    /// The list of installed programs.
    pub programs: bool,
    /// The icons beside the clock.
    pub tray: bool,
    /// The language of the keyboard.
    pub language: bool,
    /// The open windows. Everybody knows them, so nothing is read for this: it only says who shows them.
    pub apps: bool,
}

impl Needs {
    pub fn add(&mut self, o: Needs) {
        self.clock = self.clock.max(o.clock);
        self.cpu |= o.cpu;
        self.memory |= o.memory;
        self.sound |= o.sound;
        self.brightness |= o.brightness;
        self.network |= o.network;
        self.radios |= o.radios;
        self.programs |= o.programs;
        self.tray |= o.tray;
        self.apps |= o.apps;
        self.language |= o.language;
    }
    pub fn load(&self) -> bool {
        self.cpu || self.memory
    }
}

/// One entry of a list.
#[derive(Clone, Copy, Debug)]
pub enum Entry<'a> {
    App { app: &'a App, active: bool },
    Program(&'a Program),
    Tray(&'a TrayIcon),
    Own(&'a Record),
}

/// Something with an icon that a list entry stands for: an open window, an installed program or an icon beside the
/// clock.
#[derive(Clone, Copy, Debug)]
pub struct Thing<'a> {
    pub id: u64,
    pub name: &'a str,
    pub icon: Option<u32>,
    pub minimised: bool,
    pub attention: bool,
}

impl<'a> Thing<'a> {
    fn plain(id: u64, name: &'a str, icon: Option<u32>) -> Thing<'a> {
        Thing { id, name, icon, minimised: false, attention: false }
    }
}

/// What the entries of `apps` know about themselves.
pub const APP_FIELDS: [&str; 4] = ["title", "minimised", "active", "attention"];

/// And those of `programs`.
pub const PROGRAM_FIELDS: [&str; 2] = ["name", "pinned"];

/// And those of `tray`.
pub const TRAY_FIELDS: [&str; 2] = ["name", "tip"];

impl<'a> Entry<'a> {
    pub fn thing(&self) -> Option<Thing<'a>> {
        match self {
            Entry::App { app, .. } => Some(Thing {
                id: app.id,
                name: &app.title,
                icon: app.icon,
                minimised: app.minimised,
                attention: app.attention,
            }),
            Entry::Program(p) => Some(Thing::plain(p.id, &p.name, p.icon)),
            Entry::Tray(t) => Some(Thing::plain(t.id, &t.name, t.icon)),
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
    fn get(&self, field: &str) -> Val {
        match self {
            Entry::App { app, active } => match field {
                "title" => Val::Text(app.title.clone()),
                "minimised" => Val::Flag(app.minimised),
                "active" => Val::Flag(*active),
                "attention" => Val::Flag(app.attention),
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
            Entry::Own(r) => r.get(field).cloned().unwrap_or_default(),
        }
    }
    /// The entry in use. It keeps its place when others have to go.
    pub fn active(&self) -> bool {
        self.get("active").holds()
    }
}

/// Everything a name can stand for at one place on the screen.
#[derive(Clone, Copy)]
pub struct Scope<'a> {
    pub world: &'a World<'a>,
    pub my: &'a Record,
    /// What the sources of the skin said.
    pub fed: &'a Fed,
    pub item: Option<Entry<'a>>,
    /// Entries that did not fit.
    pub more: usize,
}

/// The name of a value, as written in `{cpu}` or `cpu > 80`.
#[derive(Clone, Debug, PartialEq)]
pub enum Name {
    Cpu,
    Memory,
    MemoryUsed,
    MemoryFree,
    MemoryTotal,
    Volume,
    Muted,
    Brightness,
    Network,
    NetworkKind,
    Wifi,
    Bluetooth,
    Apps,
    Language,
    LanguageName,
    Hour,
    Minute,
    Weekday,
    Day,
    Month,
    Time(TimeFormat),
    Item(String),
    My(String),
    /// A source of the skin, and something that it says.
    Data(String, String),
    More,
}

/// For error messages.
pub const NAMES: &str = "cpu, memory, memory.used, memory.free, memory.total, volume, muted, brightness, \
                         network, network.kind, wifi, bluetooth, apps, language, language.name, hour, minute, weekday, day, month, \
                         time:HH:mm, item. and a name in a list, my. and a name of your own, \
                         or data. with a source and what it says, such as data.song.title";

impl Name {
    pub fn parse(s: &str) -> Result<Name, String> {
        let own = |n: &str| {
            if n.is_empty() || !n.chars().all(|c| c.is_alphanumeric() || c == '_') {
                return Err(format!("\"{s}\" is not a name. Use letters, digits and _ after the dot"));
            }
            Ok(n.to_string())
        };
        Ok(match s {
            "cpu" => Name::Cpu,
            "memory" => Name::Memory,
            "memory.used" => Name::MemoryUsed,
            "memory.free" => Name::MemoryFree,
            "memory.total" => Name::MemoryTotal,
            "volume" => Name::Volume,
            "muted" => Name::Muted,
            "brightness" => Name::Brightness,
            "network" => Name::Network,
            "network.kind" => Name::NetworkKind,
            "wifi" => Name::Wifi,
            "bluetooth" => Name::Bluetooth,
            "apps" => Name::Apps,
            "language" => Name::Language,
            "language.name" => Name::LanguageName,
            "hour" => Name::Hour,
            "minute" => Name::Minute,
            "weekday" => Name::Weekday,
            "day" => Name::Day,
            "month" => Name::Month,
            "more" => Name::More,
            "time" => Name::Time(TimeFormat::parse("HH:mm")?),
            _ if s.starts_with("data.") => match s[5..].split_once('.') {
                Some((source, field)) => Name::Data(own(source)?, own(field)?),
                None => {
                    return Err(format!(
                        "\"{s}\" needs the name of a source and what it says, such as data.song.title"
                    ));
                }
            },
            _ => match (s.strip_prefix("time:"), s.strip_prefix("item."), s.strip_prefix("my.")) {
                (Some(f), ..) => Name::Time(TimeFormat::parse(f)?),
                (_, Some(n), _) => Name::Item(own(n)?),
                (.., Some(n)) => Name::My(own(n)?),
                _ => return Err(format!("\"{s}\" is not a value. Use {NAMES}")),
            },
        })
    }

    pub fn needs(&self) -> Needs {
        let clock = |s| Needs { clock: Some(s), ..Default::default() };
        match self {
            Name::Cpu => Needs { cpu: true, ..Default::default() },
            Name::Memory | Name::MemoryUsed | Name::MemoryFree | Name::MemoryTotal => {
                Needs { memory: true, ..Default::default() }
            }
            Name::Apps => Needs { apps: true, ..Default::default() },
            Name::Language | Name::LanguageName => Needs { language: true, ..Default::default() },
            Name::Volume | Name::Muted => Needs { sound: true, ..Default::default() },
            Name::Brightness => Needs { brightness: true, ..Default::default() },
            Name::Network | Name::NetworkKind => Needs { network: true, ..Default::default() },
            Name::Wifi | Name::Bluetooth => Needs { radios: true, ..Default::default() },
            Name::Hour | Name::Minute | Name::Weekday | Name::Day | Name::Month => clock(ClockStep::Minute),
            Name::Time(f) => clock(f.step()),
            Name::Data(_, field) if field == "age" => clock(ClockStep::Minute),
            _ => Needs::default(),
        }
    }

    pub fn get(&self, s: &Scope) -> Val {
        let d = s.world.data;
        let gb = |v: Option<u64>| {
            v.map_or(Val::Nothing, |b| Val::Num((b as f64 * 10.0 / (1u64 << 30) as f64).round() / 10.0))
        };
        let num = |n: Option<f64>| n.map_or(Val::Nothing, Val::Num);
        let flag = |b: Option<bool>| b.map_or(Val::Nothing, Val::Flag);
        let c = &d.controls;
        let net = c.network.as_ref();
        match self {
            Name::Cpu => num(d.cpu.map(f64::from)),
            Name::Memory => num(d.memory.map(|m| m.percent() as f64)),
            Name::MemoryUsed => gb(d.memory.map(|m| m.used)),
            Name::MemoryFree => gb(d.memory.map(|m| m.total.saturating_sub(m.used))),
            Name::MemoryTotal => gb(d.memory.map(|m| m.total)),
            Name::Volume => num(c.volume.map(f64::from)),
            Name::Muted => flag(c.muted),
            Name::Brightness => num(c.brightness.map(f64::from)),
            Name::Network => net.map_or(Val::Nothing, |n| Val::Text(n.name.clone())),
            Name::NetworkKind => net.map_or(Val::Nothing, |n| Val::Text(n.kind.into())),
            Name::Wifi => flag(c.wifi),
            Name::Bluetooth => flag(c.bluetooth),
            Name::Apps => Val::Num(s.world.apps.len() as f64),
            Name::Language => d.language.as_ref().map_or(Val::Nothing, |l| Val::Text(l.short.clone())),
            Name::LanguageName => d.language.as_ref().map_or(Val::Nothing, |l| Val::Text(l.name.clone())),
            Name::Hour => Val::Num(d.time.hour as f64),
            Name::Minute => Val::Num(d.time.minute as f64),
            Name::Weekday => Val::Num(d.time.weekday as f64),
            Name::Day => Val::Num(d.time.day as f64),
            Name::Month => Val::Num(d.time.month as f64),
            Name::Time(f) => {
                let mut out = String::new();
                f.show(&d.time, &mut out);
                Val::Text(out)
            }
            Name::Item(n) => s.item.map_or(Val::Nothing, |i| i.get(n)),
            Name::My(n) => s.my.get(n).cloned().unwrap_or_default(),
            Name::Data(source, field) => feed::get(s.fed, source, field),
            Name::More => Val::Num(s.more as f64),
        }
    }

    /// How far a meter or slider with this value is filled. Readings are in per cent, values of the skin's own
    /// go from 0 to 1.
    pub fn share(&self, s: &Scope) -> f32 {
        let v = self.get(s).number().unwrap_or(0.0) as f32;
        match self {
            Name::My(_) | Name::Item(_) => v,
            // Whole per cent, as with the other readings: a bar need not move for less.
            Name::Data(..) => v.round() / 100.0,
            _ => v / 100.0,
        }
        .clamp(0.0, 1.0)
    }

    /// Memory in GB always has one digit after the point, so the text keeps its width.
    pub fn show(&self, s: &Scope) -> String {
        match (self, self.get(s)) {
            (Name::MemoryUsed | Name::MemoryFree | Name::MemoryTotal, Val::Num(n)) => format!("{n:.1}"),
            // Text that nobody has given yet is empty; a reading that is not there yet is a dash.
            (Name::My(_) | Name::Item(_), Val::Nothing) => String::new(),
            (_, v) => v.show(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn numbers_read_like_numbers() {
        let show = |n| Val::Num(n).show();
        assert_eq!([show(3.0), show(-0.5), show(2.345), show(1e6)], ["3", "-0.5", "2.35", "1000000"]);
        assert_eq!(Val::Text(" 4.5 ".into()).number(), Some(4.5));
        assert_eq!(Val::Text("nan".into()).number(), None);
    }

    #[test]
    fn names_are_checked() {
        assert_eq!(Name::parse("my.angle"), Ok(Name::My("angle".into())));
        assert!(Name::parse("my.").is_err() && Name::parse("my.a.b").is_err() && Name::parse("gpu").is_err());
        assert!(Name::parse("weekday").unwrap().needs().clock.is_some());
        assert_eq!(Name::parse("my.x").unwrap().needs(), Needs::default());
        assert_eq!(Name::parse("data.a.b"), Ok(Name::Data("a".into(), "b".into())));
        for wrong in ["data", "data.", "data.a", "data.a.", "data..b", "data.a.b.c"] {
            assert!(Name::parse(wrong).is_err(), "{wrong}");
        }
        assert!(Name::parse("data.a.age").unwrap().needs().clock.is_some());
    }
}
