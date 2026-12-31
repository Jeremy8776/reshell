//! Programs that the person has put on this computer, for what no other source knows: each writes what it has to say as lines
//! of JSON, and a new line takes the place of the last.
//!
//! Invariants:
//! - Nobody here decides whether a program may run. Whoever calls has asked the person about just this one.
//! - A program gets nothing but its own arguments: no word about who wants it, and nothing to read.
//! - It runs while somebody wants what it says, and ten seconds longer. It never outlives Reshell. See `start`.
//! - One that fails is left alone for five seconds, then twice as long each time. After five times in a row it waits for the
//!   person, and it stays that way however often panels open and close.
//! - What it says is as little to be trusted as an answer from the web: it has a limit of size and of speed, and only what
//!   was asked for is taken out.
mod ears;
mod find;
mod quote;
mod start;

use crate::json::{Cut, Found};
use crate::{Answer, Tell, Worker};
use ears::{Heard, LONGEST};
pub use find::program;
pub use start::HelperProgram;
use start::Run;
use std::collections::BTreeMap;
use std::sync::mpsc::{Receiver, Sender};
use std::time::{Duration, Instant};

/// How long one goes on when nobody shows it any more.
const LINGER: Duration = Duration::from_secs(10);
const FIRST_REST: Duration = Duration::from_secs(5);
/// Failures in a row.
const MOST_FAILURES: u32 = 5;
/// One that ran for so long and had something to say had not failed before.
const GOOD: Duration = Duration::from_secs(60);
/// One that says one thing and ends has so much time for it.
const LONGEST_RUN: Duration = Duration::from_secs(60);
/// After that the person hears that it says nothing.
const SILENT: Duration = Duration::from_secs(30);
/// The same answer again is told after this time, because skins can show how old an answer is.
const SAME: Duration = Duration::from_secs(30);
const BAD_LINE: &str = "it wrote a line that cannot be used";

/// One of them, and what is wanted of it.
#[derive(Clone, Debug, PartialEq)]
pub struct Helper {
    pub name: String,
    pub program: HelperProgram,
    /// It says one thing and ends, and is started again this often. `None`: it runs on.
    pub every: Option<Duration>,
    /// Empty: nobody shows it now.
    pub cuts: Vec<Cut>,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Doing {
    Runs,
    /// It has ended, and is started again when it is time and somebody shows it.
    #[default]
    Rests,
    /// It has failed too often. [`Helpers::again`] starts it.
    Stopped,
}

/// How one is doing, for the person.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct HelperState {
    pub doing: Doing,
    /// What went wrong last, as a sentence that begins with "it".
    pub trouble: Option<String>,
    /// The end of what it wrote as errors.
    pub errors: String,
}

#[derive(Clone, Debug)]
pub enum HelperNews {
    /// What the newest line of this one says about one of the cuts.
    Said(String, Cut, Answer<Found>),
    State(String, HelperState),
}

enum Order {
    Watch(Vec<Helper>),
    Again(String),
    /// From the run with this number.
    Heard(String, u64, Heard),
}

pub struct Helpers(Worker<Order, HelperNews>);

impl Helpers {
    pub fn new(tell: impl Fn(HelperNews) + Send + 'static) -> Helpers {
        Helpers(Worker::new("helpers", work, Box::new(tell)))
    }

    /// All that may run, with what is wanted of each. One that is not among them any more ends at once.
    pub fn watch(&mut self, all: Vec<Helper>) {
        if self.0.started() || all.iter().any(|h| !h.cuts.is_empty()) {
            self.0.send(Order::Watch(all));
        }
    }

    /// Start this one again, although it has failed too often.
    pub fn again(&mut self, name: &str) {
        if self.0.started() {
            self.0.send(Order::Again(name.into()));
        }
    }
}

impl Drop for Helpers {
    fn drop(&mut self) {
        self.watch(vec![]);
    }
}

/// A mark that nobody can make for something else (SHA-256), to know again what the person has said yes to.
pub fn mark(of: &[u8]) -> Option<String> {
    crate::signing::mark(of)
}

/// When one is started, and when it is ended. Knows nothing about processes.
#[derive(Clone, Debug)]
struct Times {
    /// Since when it runs.
    runs: Option<Instant>,
    /// Somebody shows it. Otherwise since when nobody does.
    shown: Result<(), Instant>,
    /// It said something good in this run.
    spoke: bool,
    /// The person has heard that it says nothing.
    noted: bool,
    failures: u32,
    /// Not before.
    next: Instant,
}

impl Times {
    fn new(now: Instant) -> Times {
        Times { runs: None, shown: Err(now), spoke: false, noted: false, failures: 0, next: now }
    }
    fn stopped(&self) -> bool {
        self.failures >= MOST_FAILURES
    }
    fn starts(&self) -> Option<Instant> {
        (self.runs.is_none() && self.shown.is_ok() && !self.stopped()).then_some(self.next)
    }
    /// Nobody has shown it for long enough.
    fn leaves(&self) -> Option<Instant> {
        self.runs?;
        Some(self.shown.err()? + LINGER)
    }
    /// It had to be ready by then.
    fn late(&self, every: Option<Duration>) -> Option<Instant> {
        every.and(self.runs).map(|t| t + LONGEST_RUN)
    }
    fn note(&self) -> Option<Instant> {
        self.runs.filter(|_| !self.spoke && !self.noted).map(|t| t + SILENT)
    }
    /// When something is to be done next. `None`: not before there is news.
    fn wake(&self, every: Option<Duration>) -> Option<Instant> {
        [self.starts(), self.leaves(), self.late(every), self.note()].into_iter().flatten().min()
    }
    fn begun(&mut self, now: Instant) {
        (self.runs, self.spoke, self.noted) = (Some(now), false, false);
    }
    /// Because nobody wants it, which is nothing bad.
    fn left(&mut self, now: Instant) {
        (self.runs, self.next) = (None, now);
    }
    /// By itself, or because it did something that it may not. Whether that is a failure.
    fn ended(&mut self, now: Instant, every: Option<Duration>, forced: bool) -> bool {
        let began = self.runs.take().unwrap_or(now);
        if every.is_some() && self.spoke && !forced {
            (self.failures, self.next) = (0, began + every.unwrap_or_default());
            return false;
        }
        if self.spoke && now.duration_since(began) >= GOOD {
            self.failures = 0;
        }
        self.failures += 1;
        self.next = now + FIRST_REST * 2u32.pow((self.failures - 1).min(10));
        true
    }
}

struct Kept {
    what: Helper,
    times: Times,
    run: Option<Run>,
    /// Of this run or the last one. What an older one says is not heard.
    number: u64,
    last: Option<Vec<u8>>,
    told: BTreeMap<Cut, (Instant, Found)>,
    state: HelperState,
}

impl Kept {
    fn new(what: Helper, now: Instant) -> Kept {
        Kept {
            what,
            times: Times::new(now),
            run: None,
            number: 0,
            last: None,
            told: BTreeMap::new(),
            state: HelperState::default(),
        }
    }

    /// From now on this is wanted of it. The program is the same as before.
    fn wants(&mut self, cuts: Vec<Cut>, now: Instant, tell: &Tell<HelperNews>) {
        self.times.shown = match (cuts.is_empty(), self.times.shown) {
            (false, _) => Ok(()),
            (true, Err(since)) => Err(since),
            (true, Ok(())) => Err(now),
        };
        let new = |c: &&Cut| !self.what.cuts.contains(c) && !self.told.contains_key(c);
        let new: Vec<Cut> = cuts.iter().filter(new).cloned().collect();
        self.what.cuts = cuts;
        // shortcut: such an answer counts as new, although it can be as old as `every`. Tell its age as well once a skin needs that.
        if let Some(line) = self.last.clone() {
            let _ = self.take(&line, &new, now, tell);
        }
    }

    /// Tell what is in this line, or what is wrong with it.
    fn take(&mut self, line: &[u8], cuts: &[Cut], now: Instant, tell: &Tell<HelperNews>) -> Answer<()> {
        let mut good = Ok(());
        for cut in cuts {
            match cut.take(line) {
                Ok(f) => {
                    let same =
                        self.told.get(cut).is_some_and(|(t, o)| *o == f && now.duration_since(*t) < SAME);
                    if !same {
                        self.told.insert(cut.clone(), (now, f.clone()));
                        tell(HelperNews::Said(self.what.name.clone(), cut.clone(), Ok(f)));
                    }
                }
                Err(e) => {
                    let why = format!("{BAD_LINE}. {e}");
                    self.told.remove(cut);
                    self.fails(cut, &why, tell);
                    good = Err(why);
                }
            }
        }
        good
    }

    fn fails(&self, cut: &Cut, why: &str, tell: &Tell<HelperNews>) {
        let name = &self.what.name;
        tell(HelperNews::Said(name.clone(), cut.clone(), Err(format!("the helper \"{name}\": {why}"))));
    }

    fn says(&mut self, state: HelperState, tell: &Tell<HelperNews>) {
        if state != self.state {
            self.state = state;
            tell(HelperNews::State(self.what.name.clone(), self.state.clone()));
        }
    }

    fn start(&mut self, now: Instant, own: &Sender<Order>, tell: &Tell<HelperNews>) {
        self.number += 1;
        self.times.begun(now);
        let (name, number, own) = (self.what.name.clone(), self.number, own.clone());
        let hears = move |h| drop(own.send(Order::Heard(name.clone(), number, h)));
        let started = start::start(&self.what.program).and_then(|(run, ends)| {
            let heard = ears::listen(ends, hears);
            heard.then_some(run).ok_or_else(|| "it did not start: Windows has no room for it now".to_string())
        });
        match started {
            Ok(run) => {
                self.run = Some(run);
                // What went wrong before stays there until it has said something good.
                self.says(HelperState { doing: Doing::Runs, ..self.state.clone() }, tell);
            }
            Err(why) => self.over(why, true, now, tell),
        }
    }

    /// It has ended, or is ended here.
    fn over(&mut self, why: String, forced: bool, now: Instant, tell: &Tell<HelperNews>) {
        self.run = None;
        self.number += 1;
        let failed = self.times.ended(now, self.what.every, forced);
        let mut state = HelperState { doing: Doing::Rests, ..self.state.clone() };
        if failed {
            let mut why = why;
            if self.times.stopped() {
                state.doing = Doing::Stopped;
                why += &format!(
                    ". That was {MOST_FAILURES} times in a row, so it is not started again by itself"
                );
            }
            for cut in &self.what.cuts {
                self.fails(cut, &why, tell);
            }
            self.told.clear();
            state.trouble = Some(why);
        }
        self.says(state, tell);
    }

    fn hears(&mut self, h: Heard, now: Instant, tell: &Tell<HelperNews>) {
        match h {
            Heard::Line(line) => {
                let trouble = self.take(&line, &self.what.cuts.clone(), now, tell).err();
                self.times.spoke |= trouble.is_none();
                self.last = trouble.is_none().then_some(line);
                self.says(HelperState { trouble, ..self.state.clone() }, tell);
            }
            Heard::TooLong => {
                let why = format!("it wrote a line of more than {} KB", LONGEST / 1024);
                self.over(why, true, now, tell);
            }
            Heard::Errors(errors) => self.says(HelperState { errors, ..self.state.clone() }, tell),
            // What it has started goes with it. That also closes the pipes, so that the rest of what it said comes to an end.
            Heard::Gone => self.run.iter().for_each(Run::end),
            Heard::Ended(code) => {
                // Windows' own are known by their sixteens.
                let number = if code > 0xffff { format!("0x{code:08X}") } else { code.to_string() };
                let why = match (self.times.spoke, &self.state.trouble, self.what.every) {
                    (false, Some(t), Some(_)) if t.starts_with(BAD_LINE) => t.clone(),
                    (false, ..) if code != 0 => {
                        format!("it ended with the error number {number} and had said nothing")
                    }
                    (false, ..) => "it ended and had said nothing".into(),
                    _ if code != 0 => format!("it ended with the error number {number}"),
                    _ => {
                        "it ended. For a program that says one thing and ends, add every = 60 to helper.toml"
                            .into()
                    }
                };
                self.over(why, false, now, tell);
            }
        }
    }

    /// Whatever is due now.
    fn follow(&mut self, now: Instant, own: &Sender<Order>, tell: &Tell<HelperNews>) {
        let due = |t: Option<Instant>| t.is_some_and(|t| t <= now);
        if due(self.times.leaves()) {
            self.run = None;
            self.number += 1;
            self.times.left(now);
            self.says(HelperState { doing: Doing::Rests, ..self.state.clone() }, tell);
        }
        if due(self.times.late(self.what.every)) {
            let why = format!(
                "it has every in its helper.toml, but did not end within {} s",
                LONGEST_RUN.as_secs()
            );
            self.over(why, true, now, tell);
        }
        if due(self.times.note()) {
            self.times.noted = true;
            let trouble = Some(format!("it runs, but has not said anything for {} s", SILENT.as_secs()));
            self.says(HelperState { trouble, ..self.state.clone() }, tell);
        }
        if due(self.times.starts()) {
            self.start(now, own, tell);
        }
    }
}

fn work(line: Receiver<Order>, own: Sender<Order>, tell: Tell<HelperNews>) {
    let mut all: BTreeMap<String, Kept> = BTreeMap::new();
    let mut numbers = 0;
    loop {
        let now = Instant::now();
        all.values_mut().for_each(|k| k.follow(now, &own, &tell));
        let next = all.values().filter_map(|k| k.times.wake(k.what.every)).min();
        let order = match next {
            Some(t) => line.recv_timeout(t.saturating_duration_since(now)).ok(),
            None => match line.recv() {
                Ok(o) => Some(o),
                Err(_) => return,
            },
        };
        let now = Instant::now();
        match order {
            Some(Order::Watch(wanted)) => {
                // Dropping one ends it.
                all.retain(|n, _| wanted.iter().any(|w| w.name == *n));
                for w in wanted {
                    let same = |k: &Kept| k.what.program == w.program && k.what.every == w.every;
                    if !all.get(&w.name).is_some_and(same) {
                        // The numbers go on, so that nobody hears what the old one still says.
                        numbers += 1 << 32;
                        let cuts = vec![];
                        let mut k = Kept::new(Helper { cuts, ..w.clone() }, now);
                        k.number = numbers;
                        all.insert(w.name.clone(), k);
                    }
                    if let Some(k) = all.get_mut(&w.name) {
                        k.wants(w.cuts, now, &tell);
                    }
                }
            }
            Some(Order::Again(name)) => {
                if let Some(k) = all.get_mut(&name).filter(|k| k.run.is_none()) {
                    (k.times.failures, k.times.next) = (0, now);
                    k.says(HelperState::default(), &tell);
                }
            }
            Some(Order::Heard(name, number, h)) => {
                if let Some(k) = all.get_mut(&name).filter(|k| k.number == number) {
                    k.hears(h, now, &tell);
                }
            }
            None => {}
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const S: Duration = Duration::from_secs(1);

    fn shown(now: Instant) -> Times {
        Times { shown: Ok(()), ..Times::new(now) }
    }

    #[test]
    fn one_that_nobody_shows_is_not_started_and_ends_after_ten_seconds() {
        let now = Instant::now();
        let mut t = Times::new(now);
        assert_eq!(t.wake(None), None);
        t.shown = Ok(());
        assert_eq!(t.wake(None), Some(now));
        t.begun(now);
        t.spoke = true;
        assert_eq!(t.wake(None), None, "while it runs and has spoken, nobody wakes for it");
        t.shown = Err(now + S * 5);
        assert_eq!(t.wake(None), Some(now + S * 15));
        t.left(now + S * 15);
        assert_eq!((t.wake(None), t.failures), (None, 0));
    }

    #[test]
    fn it_waits_longer_each_time_and_after_five_for_the_person() {
        let mut now = Instant::now();
        let mut t = shown(now);
        for want in [5, 10, 20, 40] {
            t.begun(now);
            assert!(t.ended(now, None, false));
            assert_eq!(t.wake(None), Some(now + S * want));
            now += S * want;
        }
        t.begun(now);
        t.ended(now, None, false);
        assert_eq!((t.stopped(), t.wake(None)), (true, None));
        // Opening the panel anew does not help it.
        (t.shown, t.shown) = (Err(now), Ok(()));
        assert_eq!(t.wake(None), None);
    }

    #[test]
    fn a_good_run_makes_up_for_what_was_before() {
        let now = Instant::now();
        let mut t = shown(now);
        t.failures = 4;
        t.begun(now);
        t.spoke = true;
        assert!(t.ended(now + GOOD, None, false) && t.failures == 1);
        t.failures = 4;
        t.begun(now);
        assert!(t.ended(now + GOOD, None, false) && t.stopped(), "one that never said a word was not good");
    }

    #[test]
    fn one_with_every_says_one_thing_and_ends() {
        let now = Instant::now();
        let every = Some(S * 300);
        let mut t = shown(now);
        t.failures = 3;
        t.begun(now);
        assert_eq!(t.wake(every), Some(now + SILENT));
        t.spoke = true;
        assert_eq!(t.wake(every), Some(now + LONGEST_RUN));
        assert!(!t.ended(now + S * 2, every, false));
        assert_eq!((t.failures, t.wake(every)), (0, Some(now + S * 300)));
        // It is not asked more often when a panel opens and closes.
        t.shown = Err(now + S * 3);
        assert_eq!(t.wake(every), None);
        t.shown = Ok(());
        assert_eq!(t.wake(every), Some(now + S * 300));
        t.begun(now);
        assert!(t.ended(now, every, false), "it had nothing to say");
        t.begun(now);
        t.spoke = true;
        assert!(t.ended(now + LONGEST_RUN, every, true), "it did not end");
    }
}
