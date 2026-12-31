//! How loud the sound of the computer is, from the thread that listens to the skins that show it.
//!
//! Invariants:
//! - Only the newest reading waits. Should painting ever take longer than the time between two, some are left out, and nothing
//!   piles up.
//! - When nobody shows it any more, nothing of it is kept.
use crate::app::App;
use crate::events::{Event, post};
use crate::sources::News;
use crate::wanted::About;
use reshell_skin::{Record, Val};
use reshell_sources::{Answer, Loudness, Sound};
use std::collections::BTreeSet;
use std::sync::{Arc, Mutex};

type Slot = Arc<Mutex<Option<Answer<Loudness>>>>;

pub struct Levels {
    sound: Sound,
    newest: Slot,
}

/// True: the last one has been fetched, so somebody has to be told that there is another.
fn put(slot: &Slot, new: Answer<Loudness>) -> bool {
    slot.lock().unwrap_or_else(|e| e.into_inner()).replace(new).is_none()
}
fn fetch(slot: &Slot) -> Option<Answer<Loudness>> {
    slot.lock().unwrap_or_else(|e| e.into_inner()).take()
}

impl Default for Levels {
    fn default() -> Levels {
        let newest = Slot::default();
        let slot = newest.clone();
        let sound = Sound::new(move |new| {
            if put(&slot, new) {
                post(Event::Source(Box::new(News::Sound)));
            }
        });
        Levels { sound, newest }
    }
}

impl Levels {
    pub fn watch(&mut self, bands: BTreeSet<u8>) {
        self.sound.watch(bands);
    }
}

/// The values and the entries that a skin gets. A band is known by its place, so that a bar stays the same bar.
pub fn from_levels(level: f32, bands: &[f32]) -> (Record, Vec<Record>) {
    // Through its text, or 0.1 would be 0.10000000149.
    let num = |v: f32| Val::Num((f64::from(v) * 100.0).round() / 100.0);
    let one = |(i, v): (usize, &f32)| {
        Record::from([("id".into(), Val::Text((i + 1).to_string())), ("value".into(), num(*v))])
    };
    (Record::from([("level".into(), num(level))]), bands.iter().enumerate().map(one).collect())
}

impl App {
    pub fn sound_news(&mut self) {
        let s = &mut self.hub.sources;
        let Some(new) = fetch(&s.levels.newest) else { return };
        for n in s.wanted.sound.clone() {
            let said = self.hub.sources.said.entry(About::Sound(n)).or_default();
            let failed = said.failed.clone();
            match &new {
                Ok(l) => {
                    let Some(bands) = l.bands.get(&n) else { continue };
                    said.levels(from_levels(l.level, bands));
                }
                Err(e) => said.nothing(e.clone()),
            }
            self.news_for_panel |= said.failed != failed;
            self.hear(Some(&About::Sound(n)));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_the_newest_reading_waits() {
        let slot = Slot::default();
        let new = |level| Ok(Loudness { level, ..Default::default() });
        assert!(put(&slot, new(0.1)), "the first one is news");
        assert!(!put(&slot, new(0.2)), "somebody is on the way already");
        assert_eq!((fetch(&slot), fetch(&slot)), (Some(new(0.2)), None));
        assert!(put(&slot, new(0.3)));
    }

    #[test]
    fn a_band_is_known_by_its_place() {
        let (values, list) = from_levels(0.1, &[0.35, 1.0]);
        assert_eq!(values["level"], Val::Num(0.1));
        assert_eq!((&list[0]["id"], &list[0]["value"]), (&Val::Text("1".into()), &Val::Num(0.35)));
        assert_eq!((&list[1]["id"], &list[1]["value"]), (&Val::Text("2".into()), &Val::Num(1.0)));
    }
}
