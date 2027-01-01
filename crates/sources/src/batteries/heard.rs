//! What is known about each battery from one time of asking to the next. A mouse that sleeps does not answer, and would otherwise
//! be gone from a skin whenever nobody moves it.
use super::{Battery, Powered};
use charge::{Device, Reading, find::Found};
use std::collections::BTreeMap;
use std::time::{Duration, Instant};

/// Whoever has said nothing for this long is switched off, and not only asleep.
const ASLEEP: Duration = Duration::from_secs(3600);

/// By their ways, with when each of them answered last.
#[derive(Default)]
pub struct Heard(BTreeMap<String, (Battery, Instant)>);

impl Heard {
    /// `found` is all that there is now. Whatever is not in it was unplugged.
    pub fn hear(&mut self, found: Vec<Found>, others: Vec<Battery>, now: Instant) {
        let mut before = std::mem::take(&mut self.0);
        for f in found {
            let old = before.remove(&f.via);
            if let Some(new) = self::next(f, old, now) {
                self.0.insert(new.0.id.clone(), new);
            }
        }
        self.0.extend(others.into_iter().map(|b| (b.id.clone(), (b, now))));
    }

    /// Those that are worth showing, the emptiest first.
    pub fn all(&self, now: Instant) -> Vec<Battery> {
        let awake: Vec<&Battery> = self.0.values().map(|b| &b.0).filter(|b| !b.away).collect();
        // A mouse on its cable is not behind its receiver meanwhile.
        let twin = |b: &Battery| b.away && awake.iter().any(|a| (a.kind, &a.name) == (b.kind, &b.name));
        let shown = self.0.values().filter(|(b, heard)| !twin(b) && now.duration_since(*heard) < ASLEEP);
        let mut all: Vec<Battery> = shown.map(|b| b.0.clone()).collect();
        all.sort_by_key(|b| (b.percent.unwrap_or(u8::MAX), b.name.to_lowercase()));
        all
    }
}

/// What is known about it now. `None`: it has never said anything of use.
fn next(f: Found, old: Option<(Battery, Instant)>, now: Instant) -> Option<(Battery, Instant)> {
    let kind = match f.kind {
        Device::Mouse => Powered::Mouse,
        Device::Headset => Powered::Headphones,
        Device::Controller => Powered::Controller,
    };
    let known = old.as_ref().and_then(|o| o.0.percent);
    let was_rough = old.as_ref().is_some_and(|o| o.0.rough);
    let (percent, rough, charging) = match f.reading {
        Reading::Level { percent, charging } => (Some(percent), false, charging),
        Reading::Rough { step, charging } => (Some(step.percent()), true, charging),
        Reading::Filling => (known, was_rough, true),
        // It is there and says nothing new.
        Reading::On => return old.map(|(b, _)| (Battery { away: false, ..b }, now)),
        Reading::Away | Reading::Missing => {
            return old.map(|(b, at)| (Battery { away: true, charging: false, ..b }, at));
        }
        // Another program talks to it.
        Reading::Busy => return old,
    };
    // While it sleeps its name is not known, and some only say it later.
    let was = old.map(|o| o.0.name).filter(|_| f.name.is_empty());
    let name = was.filter(|n| !n.is_empty()).unwrap_or(f.name);
    let name = if name.is_empty() { f.kind.name().to_string() } else { name };
    Some((Battery { id: f.via, name, kind, percent, rough, charging, away: false }, now))
}

#[cfg(test)]
mod tests {
    use super::*;
    use charge::{Step, find::Link};

    fn found(via: &str, name: &str, reading: Reading) -> Found {
        Found {
            via: via.into(),
            kind: Device::Mouse,
            name: name.into(),
            link: Link::Radio,
            sure: false,
            reading,
        }
    }
    fn level(percent: u8) -> Reading {
        Reading::Level { percent, charging: false }
    }
    fn short(h: &Heard, now: Instant) -> Vec<(String, Option<u8>, bool)> {
        h.all(now).into_iter().map(|b| (b.name, b.percent, b.away)).collect()
    }

    #[test]
    fn one_that_sleeps_keeps_its_level_for_an_hour() {
        let (mut h, now) = (Heard::default(), Instant::now());
        h.hear(vec![found("a", "", Reading::Away)], vec![], now);
        assert!(h.all(now).is_empty(), "nothing is known about it");
        h.hear(vec![found("a", "G Pro", level(40))], vec![], now);
        h.hear(vec![found("a", "", Reading::Away)], vec![], now + Duration::from_secs(600));
        assert_eq!(short(&h, now + Duration::from_secs(3599)), [("G Pro".into(), Some(40), true)]);
        assert!(h.all(now + ASLEEP).is_empty());
        // Its receiver is out.
        h.hear(vec![found("a", "", level(39))], vec![], now);
        assert_eq!(short(&h, now), [("G Pro".into(), Some(39), false)]);
        h.hear(vec![], vec![], now);
        assert!(h.all(now).is_empty());
    }

    #[test]
    fn what_one_does_not_say_is_kept_from_before() {
        let (mut h, now) = (Heard::default(), Instant::now());
        h.hear(vec![found("a", "", Reading::Filling)], vec![], now);
        assert_eq!(short(&h, now), [("Mouse".into(), None, false)]);
        h.hear(vec![found("a", "X", level(30))], vec![], now);
        h.hear(vec![found("a", "X", Reading::Filling)], vec![], now);
        let all = h.all(now);
        assert_eq!((all[0].percent, all[0].charging), (Some(30), true));
        h.hear(vec![found("a", "X", Reading::Busy)], vec![], now);
        assert_eq!(h.all(now), all);
        h.hear(vec![found("a", "X", Reading::Rough { step: Step::Low, charging: false })], vec![], now);
        assert!(h.all(now)[0].rough && h.all(now)[0].low());
    }

    #[test]
    fn a_mouse_on_its_cable_is_there_once_and_the_emptiest_is_first() {
        let (mut h, now) = (Heard::default(), Instant::now());
        let other = found("z", "Other", level(12));
        h.hear(vec![found("radio", "X", level(20)), other.clone()], vec![], now);
        let cable = found("cable", "X", Reading::Level { percent: 21, charging: true });
        h.hear(vec![found("radio", "", Reading::Away), cable, other], vec![], now);
        assert_eq!(short(&h, now), [("Other".into(), Some(12), false), ("X".into(), Some(21), false)]);
    }
}
