//! What a skin reads from the computer and what is going on in it, for its maker to look at.
use crate::feed::Fed;
use crate::session::Session;
use crate::skin::Skin;
use crate::value::{Name, Record, Scope, World};

/// All names of [`crate::value::NAMES`] that are readings of the computer. The time has a form of its own.
const READINGS: [&str; 28] = [
    "cpu",
    "memory",
    "memory.used",
    "memory.free",
    "memory.total",
    "volume",
    "muted",
    "sound.output",
    "brightness",
    "brightness.screen",
    "battery",
    "battery.charging",
    "power.plugged",
    "power.mode",
    "network",
    "network.kind",
    "wifi",
    "bluetooth",
    "apps",
    "language",
    "language.name",
    "system.light",
    "system.accent",
    "hour",
    "minute",
    "weekday",
    "day",
    "month",
];

impl Skin {
    /// The readings that this skin uses, by name, and what they are now. `script`: whether a script of it has this word.
    pub fn readings(&self, world: &World, script: &dyn Fn(&str) -> bool) -> Vec<(String, String)> {
        let (none, fed) = (Record::new(), Fed::new());
        let scope = Scope { world, my: &none, ask: &none, fed: &fed, item: None, more: 0 };
        let used = self.names();
        let mut out = vec![];
        for name in READINGS {
            let Ok(n) = Name::parse(name) else { continue };
            // Scripts say `data.memory_used`.
            if used.contains(&&n) || script("data") && script(&name.replace('.', "_")) {
                out.push((name.to_string(), n.show(&scope)));
            }
        }
        for n in used.into_iter().filter(|n| matches!(n, Name::Time(_))) {
            let row = ("time".to_string(), n.show(&scope));
            if !out.contains(&row) {
                out.push(row);
            }
        }
        out
    }
}

impl Session {
    /// The states that are on: of what, and which.
    pub fn states_on(&self) -> impl Iterator<Item = (&str, &str)> {
        self.states.iter().map(|(of, state)| (&of[..], &state[..]))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::value::Data;

    #[test]
    fn only_what_it_uses_is_there() {
        let text = "[my]\nx = 0\n[panel.a]\ncontent = ['b']\n[part.b]\ntext = '{cpu} {time:HH} {my.x}'\nwhen.\"hour > 3\" = { color = '#fff' }\n";
        let skin = crate::parse(text).unwrap();
        let data = Data { cpu: Some(7), ..Data::default() };
        let world = World::of(&data);
        let names = |script: &dyn Fn(&str) -> bool| {
            skin.readings(&world, script).into_iter().map(|r| r.0).collect::<Vec<_>>()
        };
        assert_eq!(names(&|_| false), ["cpu", "hour", "time"]);
        assert_eq!(skin.readings(&world, &|_| false)[0].1, "7");
        assert_eq!(names(&|w| matches!(w, "data" | "sound_output")), ["cpu", "sound.output", "hour", "time"]);
        // A word alone is none: a script can call its own things as it likes.
        assert_eq!(names(&|w| w == "muted"), ["cpu", "hour", "time"]);
    }
}
