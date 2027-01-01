//! The sound of each program, the outputs and the microphones: `from = "mixer"`, `"outputs"` and `"microphones"`, a slider with
//! `value = "item.volume"` in such a list, and `"mute item"`, `"use item"`, `"mute microphone"` and `"next output"`.
//!
//! Invariants:
//! - Looking needs no permission, as with what is playing. Changing anything needs `control = ["mixer"]`, which is another question
//!   than the one about the volume: a yes to that one is older than this.
//! - Only a click or a slider in the hand of the person changes something, never a timer.
use crate::check::{all_in, controls};
use crate::control::Control;
use crate::effect::Effect;
use crate::feed::Origin;
use crate::read_feed::listed;
use crate::reader::Reader;
use crate::session::{Session, Who};
use crate::skin::{Action, Kind, Skin, Source};
use crate::value::Name;

/// Which part of the sound a source is about.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Heard {
    /// Each program that has opened the sound.
    Programs,
    /// Speakers and headphones.
    Outputs,
    Microphones,
}

/// The value of an entry that a slider can set.
pub(crate) const LEVEL: &str = "volume";

/// `volume` goes from 0 to 1, for sliders and meters, and `percent` is the same for a text.
const PROGRAM: [&str; 5] = ["name", LEVEL, "percent", "muted", "playing"];
/// `used`: it is the one that is in use.
const DEVICE: [&str; 5] = ["name", LEVEL, "percent", "muted", "used"];
/// Of the one in use.
const IN_USE: [&str; 5] = ["count", "name", LEVEL, "percent", "muted"];

impl Heard {
    pub(crate) fn fields(self) -> Vec<&'static str> {
        if self == Heard::Programs { PROGRAM.to_vec() } else { DEVICE.to_vec() }
    }
    pub(crate) fn values(self) -> Vec<&'static str> {
        if self == Heard::Programs { vec!["count"] } else { IN_USE.to_vec() }
    }
}

/// What to do with the sound, beside pulling a slider. With the number of the entry.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Mix {
    /// Mute it, or let it be heard again.
    Mute(u64),
    /// Use this output or microphone from now on.
    Use(u64),
    /// The microphone in use.
    MuteMicrophone,
    /// The output after the one in use.
    NextOutput,
}

/// `mute item`, `mute microphone`, `use item` and `next output`.
pub(crate) fn read(key: &str, text: &str, what: &str, with: &str) -> Result<Action, String> {
    if !matches!(key, "click" | "right_click" | "middle_click") {
        return Err(format!("\"{text}\" only works in on.click, on.right_click and on.middle_click"));
    }
    match (what, with) {
        ("mute", "item") => Ok(Action::MuteItem),
        ("mute", "microphone") => Ok(Action::MuteMicrophone),
        ("use", "item") => Ok(Action::UseItem),
        ("next", "output") => Ok(Action::NextOutput),
        ("mute", _) => Err("write \"mute item\" or \"mute microphone\"".into()),
        _ => Err("use is written as \"use item\"".into()),
    }
}

fn heard(skin: &Skin, feed: &str) -> Option<Heard> {
    match skin.feed(feed)?.from {
        Origin::Mixer(h) => Some(h),
        _ => None,
    }
}

pub(crate) fn check_action(rd: &Reader, skin: &Skin, at: usize, a: &Action) {
    let (any, device) = (
        listed(skin, &|n| heard(skin, n).is_some()),
        listed(skin, &|n| heard(skin, n).is_some_and(|h| h != Heard::Programs)),
    );
    match a {
        Action::MuteItem if !any => {
            let what =
                "only works in a list of a source with from = \"mixer\", \"outputs\" or \"microphones\"";
            rd.report(at, format!("\"mute item\" {what}"));
        }
        Action::UseItem if !device => {
            let what = "only works in a list of a source with from = \"outputs\" or \"microphones\"";
            rd.report(at, format!("\"use item\" {what}"));
        }
        _ if !skin.asks.controls.contains(&Control::Mixer) => controls(rd, skin, at, Control::Mixer),
        _ => {}
    }
}

/// The parts in lists of the sound whose slider sets how loud an entry is. With a word about a missing permission.
/// `at`: where each part stands in the file.
pub(crate) fn sliders(rd: &Reader, skin: &Skin, at: &[usize]) -> Vec<usize> {
    let each = skin.parts.iter().filter_map(|p| match &p.kind {
        Kind::List { of: Source::Data(n), each, .. } if heard(skin, n).is_some() => Some(*each),
        _ => None,
    });
    let all = all_in(skin, each.collect());
    let sets = |i: &usize| matches!(&skin.parts[*i].kind, Kind::Slider(Name::Item(n)) if n == LEVEL);
    let out: Vec<usize> = all.into_iter().filter(sets).collect();
    if let Some(i) = out.first().filter(|_| !skin.asks.controls.contains(&Control::Mixer)) {
        controls(rd, skin, at[*i], Control::Mixer);
    }
    out
}

impl Session {
    /// The number of the program, output or microphone that the part with this key belongs to.
    pub fn heard(&self, skin: &Skin, key: &str) -> Option<u64> {
        let (feed, _, f) = self.file(skin, key)?;
        heard(skin, &feed).map(|_| f.id)
    }

    /// How loud the entry is that a slider with this value belongs to, and its number. `None`: the slider sets something else.
    pub fn heard_level(&self, skin: &Skin, key: &str, name: &Name) -> Option<(u64, f64)> {
        let (id, level) = (self.heard(skin, key)?, self.by_hand(skin, key, name)?);
        matches!(name, Name::Item(n) if n == LEVEL).then(|| (id, level.number().unwrap_or(0.0)))
    }

    pub(crate) fn mix(&mut self, skin: &Skin, who: &Who, a: &Action) {
        let id = self.heard(skin, &who.key);
        self.effects.extend(
            match a {
                Action::MuteItem => id.map(Mix::Mute),
                Action::UseItem => id.map(Mix::Use),
                Action::MuteMicrophone => Some(Mix::MuteMicrophone),
                _ => Some(Mix::NextOutput),
            }
            .map(Effect::Mix),
        );
    }
}
