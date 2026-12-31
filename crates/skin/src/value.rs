//! Values: what the system reports, what a skin keeps for itself (`my.`), and the names for both.
use crate::control::Controls;
use crate::day_names::DayNames;
use crate::entry::{App, Entry, Program, TrayIcon};
use crate::feed::{self, Fed};
use crate::pins::Pin;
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
    /// The cover of a song or a picture from the web: its number among the pictures that the program keeps, and which version of it.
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
    pub taste: Option<Taste>,
    /// From left to right, each with the fields of `screens`.
    pub screens: Vec<Record>,
    /// Whole minutes since Windows started.
    pub uptime: Option<u32>,
    pub identity: Option<Identity>,
    /// The day that a week begins with, counted as `weekday`. `None`: nobody has said so, and it is Monday.
    pub week_first: Option<u16>,
}

/// What this computer and the account of the person are called in Windows.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Identity {
    pub computer: String,
    pub user: String,
}

/// The colours that the person has chosen in Windows.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Taste {
    /// Programs are light, not dark.
    pub light: bool,
    pub accent: [u8; 3],
}

/// Of the keyboard, in the program that is in use.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Language {
    /// Two letters, such as "EN".
    pub short: String,
    pub name: String,
}

pub struct World<'a> {
    pub data: &'a Data,
    /// The days and months in the language of the skin.
    pub names: &'a DayNames,
    pub apps: &'a [App],
    /// Those used last come first, then by name.
    pub programs: &'a [Program],
    /// In the order of Windows.
    pub tray: &'a [TrayIcon],
    pub active: Option<u64>,
    /// What the person has pinned to the bar, in that order.
    pub pins: &'a [Pin],
    /// How many notifications wait, by the number of a window or of a pinned program. Empty for a skin that may not see them.
    pub notices: &'a BTreeMap<u64, u32>,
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
    /// How many notifications the windows have.
    pub notices: bool,
    /// Battery, plug and power mode.
    pub energy: bool,
    /// The list of screens.
    pub screens: bool,
    /// How long Windows is up.
    pub uptime: bool,
    /// The names of the computer and of the person.
    pub identity: bool,
    /// The numbers of this computer in the network.
    pub address: bool,
    /// How long the battery lasts. Windows tells nobody when that changes, so it is asked with the clock.
    pub left: bool,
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
        self.notices |= o.notices;
        self.language |= o.language;
        self.energy |= o.energy;
        self.screens |= o.screens;
        self.uptime |= o.uptime;
        self.identity |= o.identity;
        self.address |= o.address;
        self.left |= o.left;
    }
    pub fn load(&self) -> bool {
        self.cpu || self.memory
    }
}

/// Everything a name can stand for at one place on the screen.
#[derive(Clone, Copy)]
pub struct Scope<'a> {
    pub world: &'a World<'a>,
    pub my: &'a Record,
    /// What the person has filled in for the skin. No secrets.
    pub ask: &'a Record,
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
    Output,
    Battery,
    Charging,
    /// Minutes.
    BatteryLeft,
    Plugged,
    PowerMode,
    Brightness,
    /// The name of the screen that was picked for it.
    BrightnessScreen,
    Network,
    NetworkKind,
    Address,
    Address6,
    Wifi,
    Bluetooth,
    Apps,
    Language,
    LanguageName,
    Light,
    Accent,
    Uptime,
    Computer,
    User,
    Hour,
    Minute,
    Weekday,
    Day,
    Month,
    WeekFirst,
    Time(TimeFormat),
    Item(String),
    My(String),
    /// What the person has filled in.
    Ask(String),
    /// A source of the skin, and something that it says.
    Data(String, String),
    More,
}

/// For error messages.
pub const NAMES: &str = "cpu, memory, memory.used, memory.free, memory.total, volume, muted, sound.output, brightness, brightness.screen, \
                         battery, battery.charging, battery.left, power.plugged, power.mode, \
                         network, network.kind, network.address, network.address6, wifi, bluetooth, apps, language, language.name, system.light, system.accent, \
                         uptime, computer, user, hour, minute, weekday, day, month, week.first, time:HH:mm, item. and a name in a list, my. and a name of your own, \
                         ask. and what the person fills in, or data. with a source and what it says, such as data.song.title";

/// Values that came after people had written skins. One of these words alone in a condition was a state of theirs until then, and
/// `set user` switched it, so that is what it still is.
const LATER: [&str; 7] =
    ["uptime", "computer", "user", "network.address", "network.address6", "battery.left", "week.first"];

/// Whether this value could be a state of a skin as well.
pub(crate) fn came_later(name: &str) -> bool {
    LATER.contains(&name)
}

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
            "sound.output" => Name::Output,
            "battery" => Name::Battery,
            "battery.charging" => Name::Charging,
            "battery.left" => Name::BatteryLeft,
            "power.plugged" => Name::Plugged,
            "power.mode" => Name::PowerMode,
            "brightness" => Name::Brightness,
            "brightness.screen" => Name::BrightnessScreen,
            "network" => Name::Network,
            "network.kind" => Name::NetworkKind,
            "network.address" => Name::Address,
            "network.address6" => Name::Address6,
            "wifi" => Name::Wifi,
            "bluetooth" => Name::Bluetooth,
            "apps" => Name::Apps,
            "language" => Name::Language,
            "language.name" => Name::LanguageName,
            "system.light" => Name::Light,
            "system.accent" => Name::Accent,
            "uptime" => Name::Uptime,
            "computer" => Name::Computer,
            "user" => Name::User,
            "hour" => Name::Hour,
            "minute" => Name::Minute,
            "weekday" => Name::Weekday,
            "day" => Name::Day,
            "month" => Name::Month,
            "week.first" => Name::WeekFirst,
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
            _ if s.starts_with("ask.") => Name::Ask(own(&s[4..])?),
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
            Name::Battery | Name::Charging | Name::Plugged | Name::PowerMode => {
                Needs { energy: true, ..Default::default() }
            }
            Name::BatteryLeft => Needs { energy: true, left: true, ..clock(ClockStep::Minute) },
            Name::Uptime => Needs { uptime: true, ..clock(ClockStep::Minute) },
            Name::Computer | Name::User => Needs { identity: true, ..Default::default() },
            Name::Address | Name::Address6 => Needs { address: true, ..Default::default() },
            Name::Volume | Name::Muted | Name::Output => Needs { sound: true, ..Default::default() },
            Name::Brightness | Name::BrightnessScreen => Needs { brightness: true, ..Default::default() },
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
        let text = |t: Option<&String>| t.map_or(Val::Nothing, |t| Val::Text(t.clone()));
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
            Name::Output => c.output.as_ref().map_or(Val::Nothing, |o| Val::Text(o.clone())),
            Name::Battery => num(c.energy.battery.map(f64::from)),
            Name::Charging => flag(c.energy.charging),
            Name::BatteryLeft => num(c.energy.left.map(f64::from)),
            Name::Plugged => flag(c.energy.plugged),
            Name::PowerMode => c.energy.mode.map_or(Val::Nothing, |m| Val::Text(m.into())),
            Name::Brightness => num(c.brightness.map(f64::from)),
            Name::BrightnessScreen => c.lit.as_ref().map_or(Val::Nothing, |n| Val::Text(n.clone())),
            Name::Network => net.map_or(Val::Nothing, |n| Val::Text(n.name.clone())),
            Name::NetworkKind => net.map_or(Val::Nothing, |n| Val::Text(n.kind.into())),
            Name::Address => text(c.address.v4.as_ref()),
            Name::Address6 => text(c.address.v6.as_ref()),
            Name::Wifi => flag(c.wifi),
            Name::Bluetooth => flag(c.bluetooth),
            Name::Apps => Val::Num(s.world.apps.len() as f64),
            Name::Language => d.language.as_ref().map_or(Val::Nothing, |l| Val::Text(l.short.clone())),
            Name::Light => flag(d.taste.map(|t| t.light)),
            Name::Accent => d.taste.map_or(Val::Nothing, |t| {
                let [r, g, b] = t.accent;
                Val::Text(format!("#{r:02x}{g:02x}{b:02x}"))
            }),
            Name::LanguageName => d.language.as_ref().map_or(Val::Nothing, |l| Val::Text(l.name.clone())),
            Name::Uptime => num(d.uptime.map(f64::from)),
            Name::Computer => text(d.identity.as_ref().map(|i| &i.computer)),
            Name::User => text(d.identity.as_ref().map(|i| &i.user)),
            Name::Hour => Val::Num(d.time.hour as f64),
            Name::Minute => Val::Num(d.time.minute as f64),
            Name::Weekday => Val::Num(d.time.weekday as f64),
            Name::Day => Val::Num(d.time.day as f64),
            Name::Month => Val::Num(d.time.month as f64),
            Name::WeekFirst => Val::Num(d.week_first.unwrap_or(1) as f64),
            Name::Time(f) => {
                let mut out = String::new();
                f.show(&d.time, s.world.names, &mut out);
                Val::Text(out)
            }
            Name::Item(n) => s.item.map_or(Val::Nothing, |i| i.get(n)),
            Name::My(n) => s.my.get(n).cloned().unwrap_or_default(),
            Name::Ask(n) => s.ask.get(n).cloned().unwrap_or_default(),
            Name::Data(source, field) => feed::said(s.fed, source, field),
            Name::More => Val::Num(s.more as f64),
        }
    }

    /// How far a meter or slider with this value is filled. Readings are in per cent, values of the skin's own
    /// go from 0 to 1.
    pub fn share(&self, s: &Scope) -> f32 {
        let v = self.get(s).number().unwrap_or(0.0) as f32;
        match self {
            Name::My(_) | Name::Item(_) | Name::Ask(_) => v,
            Name::Data(source, _) if s.fed.get(source).is_some_and(|a| a.shares) => v,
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
            (Name::My(_) | Name::Item(_) | Name::Ask(_), Val::Nothing) => String::new(),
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
