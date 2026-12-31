//! What graphs remember: how each value went over time. Nothing is read here. A graph takes what is known anyway, at the
//! times that it asks for, so two graphs of the same thing share one trail and nothing is read twice.
//!
//! Invariants:
//! - Time goes in steps of `every`, counted from one moment for the whole skin. So all graphs with the same step take their
//!   samples together, and the skin is painted once for all of them.
//! - Only what can be seen is followed. The steps in which nobody could see it are holes, as long as they were, and not a
//!   line that was made up. One single step that was missed is filled with what comes after it: the computer was busy.
//! - Without a graph that can be seen there is no next time, so nothing wakes the program.
use crate::check::parts_of;
use crate::graph::Graph;
use crate::session::{Session, entry_ids, list_of};
use crate::skin::{Kind, Skin, Source};
use crate::value::{Name, Record, Scope, World};
use std::collections::{BTreeMap, VecDeque};
use std::rc::Rc;
use std::time::{Duration, Instant};

/// Values that one skin can follow at a time. A list of all programs has more, and then only its first ones have a graph.
const MOST: usize = 512;

/// Whose it is: the list and the entry, if it is in one, the value, and the milliseconds between two samples.
type Key = (Option<(String, String)>, String, u32);

#[derive(Clone, Debug, Default, PartialEq)]
struct Trail {
    /// The oldest first. `None`: nothing is known of that time.
    samples: VecDeque<Option<f32>>,
    /// The step of the newest one.
    step: u64,
    keep: usize,
}

impl Trail {
    /// Gives true when it differs now.
    fn take(&mut self, step: u64, keep: usize, v: Option<f32>) -> bool {
        self.keep = self.keep.max(keep);
        if !self.samples.is_empty() {
            if step <= self.step {
                // It was there before its first reading.
                let late = self.samples.back() == Some(&None) && v.is_some() && step == self.step;
                if late {
                    self.samples.pop_back();
                    self.samples.push_back(v);
                }
                return late;
            }
            let missed = (step - self.step - 1).min(self.keep as u64);
            let with = if missed == 1 { v } else { None };
            (0..missed).for_each(|_| self.samples.push_back(with));
        }
        self.samples.push_back(v);
        self.step = step;
        while self.samples.len() > self.keep {
            self.samples.pop_front();
        }
        true
    }
}

#[derive(Default)]
pub struct Trails {
    all: BTreeMap<Key, Trail>,
    /// Steps are counted from here.
    start: Option<Instant>,
    /// When the next sample of a graph that can be seen is due.
    due: Option<Instant>,
    /// The panels that could be seen the last time, and whether a value of theirs was not there yet.
    seen: Vec<usize>,
    late: bool,
}

impl Trails {
    pub fn due(&self) -> Option<Instant> {
        self.due
    }
    pub fn clear(&mut self) {
        *self = Trails::default();
    }
}

fn key(entry: Option<(&str, &str)>, name: &Name, g: &Graph) -> Key {
    let entry = entry.filter(|_| matches!(name, Name::Item(_)));
    (entry.map(|(l, id)| (l.into(), id.into())), format!("{name:?}"), long(g))
}

/// The milliseconds of one step.
fn long(g: &Graph) -> u32 {
    (g.every * 1000.0).round().max(1.0) as u32
}

/// What tells this list from the others of a skin. `None`: its entries have no numbers to follow.
pub(crate) fn followed(of: &Source) -> Option<&str> {
    match of {
        Source::My(n) | Source::Data(n) => Some(n),
        Source::Screens => Some("screens"),
        _ => None,
    }
}

/// Something that wants a sample now.
struct Want<'a> {
    key: Key,
    keep: usize,
    name: &'a Name,
    entry: Option<Record>,
    panel: &'a str,
}

impl Session {
    /// Take the samples that are due for the graphs in these panels, which are the ones that can be seen. True: there is
    /// something new to paint.
    pub fn follow_graphs(&mut self, skin: &Skin, seen: &[usize], world: &World, now: Instant) -> bool {
        let due = self.trails.due.take();
        // Nearly always: the mouse has moved, or something else in the skin is another one.
        if due.is_some_and(|d| now < d) && !self.trails.late && self.trails.seen == seen {
            self.trails.due = due;
            return false;
        }
        self.trails.seen = seen.into();
        if seen.is_empty() || !skin.parts.iter().any(|p| matches!(p.kind, Kind::Graph(_))) {
            return false;
        }
        let start = *self.trails.start.get_or_insert(now);
        let gone = now.saturating_duration_since(start).as_millis() as u64;
        let step = |long: u32| gone / u64::from(long);
        let mut wants = vec![];
        for panel in seen {
            self.wanted(skin, *panel, world, &mut wants);
            for g in graphs_in(skin, *panel).map(|g| g.1) {
                let next = start + Duration::from_millis((step(long(g)) + 1) * u64::from(long(g)));
                self.trails.due = Some(self.trails.due.map_or(next, |d| d.min(next)));
            }
        }
        let mut new = false;
        let mut taken = vec![];
        for w in wants {
            let step = step(w.key.2);
            let item = w.entry.as_ref().map(crate::entry::Entry::Own);
            let fed = self.fed_of(w.panel);
            let scope = Scope { world, my: &self.my, ask: &self.ask, fed, item, more: 0 };
            let v = w.name.get(&scope).number().map(|v| v as f32).filter(|v| v.is_finite());
            taken.push((w.key, step, w.keep, v));
        }
        self.trails.late = taken.iter().any(|t| t.3.is_none());
        for (key, step, keep, v) in taken {
            if self.trails.all.len() < MOST || self.trails.all.contains_key(&key) {
                new |= self.trails.all.entry(key).or_default().take(step, keep, v);
            }
        }
        // Programs that have ended, and graphs that nobody has looked at for longer than they are.
        self.trails.all.retain(|k, t| step(k.2).saturating_sub(t.step) <= t.keep as u64);
        new
    }

    /// Everything that the graphs of a panel follow.
    fn wanted<'a>(&self, skin: &'a Skin, panel: usize, world: &World, out: &mut Vec<Want<'a>>) {
        let name = &skin.panels[panel].name[..];
        for (part, g) in graphs_in(skin, panel) {
            for value in &g.values {
                let one = |key: Key, entry| Want { key, keep: g.keep, name: value, entry, panel: name };
                if !matches!(value, Name::Item(_)) {
                    out.push(one(key(None, value, g), None));
                    continue;
                }
                for (of, most) in lists_with(skin, panel, part) {
                    let Some(list) = followed(of) else { continue };
                    let (all, ids): (&[Record], Rc<[String]>) = match of {
                        Source::Data(n) => match self.fed_of(name).get(n) {
                            Some(a) => (&a.list, a.ids().clone()),
                            None => continue,
                        },
                        Source::Screens => (&world.data.screens, entry_ids(&world.data.screens).into()),
                        _ => {
                            let all = self.records(name, of);
                            (all, entry_ids(all).into())
                        }
                    };
                    for (id, r) in ids.iter().zip(all).take(most.min(MOST)) {
                        out.push(one(key(Some((list, id)), value, g), Some(r.clone())));
                    }
                }
            }
        }
    }

    /// The samples of the values of a graph, as many as it shows, the newest last. `at` is the key of its part.
    pub(crate) fn trails_of(&self, skin: &Skin, at: &str, g: &Graph) -> Vec<Vec<Option<f32>>> {
        let entry = list_of(skin, at).and_then(|(of, id)| Some((followed(of)?, id)));
        let one = |name: &Name| {
            let trail = self.trails.all.get(&key(entry, name, g));
            let all = trail.map(|t| &t.samples).into_iter().flatten().copied();
            let skip = trail.map_or(0, |t| t.samples.len().saturating_sub(g.keep));
            all.skip(skip).collect()
        };
        g.values.iter().map(one).collect()
    }

    /// A past for every graph that ends with what is known now, for a picture of the skin. It is made up from the name of
    /// the value alone, so the picture is the same each time.
    pub fn make_up_graphs(&mut self, skin: &Skin, world: &World) {
        let mut wants = vec![];
        (0..skin.panels.len()).for_each(|p| self.wanted(skin, p, world, &mut wants));
        let mut made = vec![];
        for w in wants {
            let item = w.entry.as_ref().map(crate::entry::Entry::Own);
            let fed = self.fed_of(w.panel);
            let scope = Scope { world, my: &self.my, ask: &self.ask, fed, item, more: 0 };
            let Some(last) = w.name.get(&scope).number() else { continue };
            // Memory hardly changes from one minute to the next.
            let by = if *w.name == Name::Memory { 0.06 } else { 0.6 };
            made.push((w.key.clone(), w.keep, made_up(&format!("{:?}", w.key), last as f32, by, w.keep)));
        }
        for (key, keep, samples) in made {
            let step = samples.len() as u64;
            self.trails.all.insert(key, Trail { samples, step, keep });
        }
    }
}

/// Waves that do not fit each other, so they look like something that happens.
fn made_up(name: &str, last: f32, by: f32, keep: usize) -> VecDeque<Option<f32>> {
    let seed = name.bytes().fold(0x811c_9dc5_u32, |h, b| (h ^ u32::from(b)).wrapping_mul(0x0100_0193));
    let turn = |n: u32| (seed.rotate_left(n * 7) % 628) as f32 / 100.0;
    let wave = |age: f32| {
        let one = |n: u32, long: f32, high: f32| high * (age / long + turn(n)).sin();
        one(0, 6.1, 0.5) + one(1, 2.3, 0.3) + one(2, 1.1, 0.2)
    };
    let now = wave(0.0);
    // It never goes below nothing, or above what a value in per cent can have when this one is one.
    let most = if (0.0..=100.0).contains(&last) { 100.0 } else { f32::MAX };
    let one = |age: usize| Some((last * (1.0 + by * (wave(age as f32) - now))).clamp(0.0, most));
    (0..keep).rev().map(one).collect()
}

/// The graphs of a panel, with the numbers of their parts.
fn graphs_in(skin: &Skin, panel: usize) -> impl Iterator<Item = (usize, &Graph)> {
    parts_of(skin, panel).into_iter().filter_map(|p| match &skin.parts[p].kind {
        Kind::Graph(g) => Some((p, &**g)),
        _ => None,
    })
}

/// The lists of a panel with this part in each entry, and how many entries they show.
fn lists_with(skin: &Skin, panel: usize, part: usize) -> impl Iterator<Item = (&Source, usize)> {
    parts_of(skin, panel).into_iter().filter_map(move |p| match &skin.parts[p].kind {
        Kind::List { of, each, most, .. } => {
            crate::check::all_in(skin, vec![*each]).contains(&part).then_some((of, *most))
        }
        _ => None,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn trail(all: &[Option<f32>]) -> Trail {
        Trail { samples: all.iter().copied().collect(), step: 10, keep: 5 }
    }
    fn after(t: &Trail) -> Vec<Option<f32>> {
        t.samples.iter().copied().collect()
    }

    #[test]
    fn a_step_has_one_sample() {
        let mut t = trail(&[Some(1.0)]);
        assert!(!t.take(10, 5, Some(9.0)), "this one is there already");
        assert!(t.take(11, 5, Some(2.0)));
        assert_eq!(after(&t), [Some(1.0), Some(2.0)]);
        for i in 12..20 {
            t.take(i, 5, Some(i as f32));
        }
        assert_eq!(after(&t), [15.0, 16.0, 17.0, 18.0, 19.0].map(Some));
    }

    #[test]
    fn a_reading_that_comes_late_still_counts_for_its_step() {
        let mut t = Trail::default();
        assert!(t.take(3, 5, None));
        assert!(t.take(3, 5, Some(4.0)));
        assert_eq!(after(&t), [Some(4.0)]);
    }

    #[test]
    fn time_that_nobody_saw_is_a_hole_as_long_as_it_was() {
        let mut t = trail(&[Some(1.0)]);
        t.take(13, 5, Some(2.0));
        assert_eq!(after(&t), [Some(1.0), None, None, Some(2.0)]);
        let mut t = trail(&[Some(1.0)]);
        t.take(12, 5, Some(2.0));
        assert_eq!(after(&t), [Some(1.0), Some(2.0), Some(2.0)], "one step is only a hitch");
        let mut t = trail(&[Some(1.0)]);
        t.take(u64::MAX, 5, Some(2.0));
        assert_eq!(after(&t), [None, None, None, None, Some(2.0)]);
    }

    #[test]
    fn a_made_up_past_is_the_same_each_time_and_ends_with_now() {
        let one = made_up("cpu", 37.0, 0.6, 60);
        assert_eq!(one, made_up("cpu", 37.0, 0.6, 60));
        assert_ne!(one, made_up("memory", 37.0, 0.6, 60));
        assert_eq!((one.len(), one.back()), (60, Some(&Some(37.0))));
        assert!(one.iter().flatten().all(|v| (0.0..=100.0).contains(v)));
    }
}
