//! How full the batteries of mice, headsets, keyboards, controllers and so on are.
//!
//! What to ask each of them is from Charge, see `vendor/charge`. Windows itself knows about those that are connected by Bluetooth.
//!
//! Invariants:
//! - A device is only ever asked a question. Nothing in it is changed.
//! - They are asked every few minutes while somebody shows them, and when something is plugged in or the computer wakes up.
//!   Some take a second to answer, so they have a thread of their own.
//! - Nothing is written down. What one said last is known for as long as Reshell runs, and an hour at most.
mod heard;
mod others;

use crate::{Answer, Tell, Worker};
use charge::{find::Memory, find::scan, listed::Listed, seen::Seen};
use heard::Heard;
use std::sync::Mutex;
use std::sync::mpsc::{Receiver, RecvTimeoutError, Sender};
use std::time::{Duration, Instant};

/// A battery lasts for days, and each question costs a little of it.
const EVERY: Duration = Duration::from_secs(5 * 60);
/// A panel that opens does not ask again this soon.
const FRESH: Duration = Duration::from_secs(30);
/// What was just plugged in or has just woken up needs a moment before it can answer, and by Bluetooth a longer one.
const SETTLED: [Duration; 2] = [Duration::from_secs(3), Duration::from_secs(20)];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Powered {
    Mouse,
    Keyboard,
    Headphones,
    Controller,
    /// A speaker, a phone and so on.
    Other,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Battery {
    /// The way to the device. It is the same the next time.
    pub id: String,
    pub name: String,
    pub kind: Powered,
    /// `None`: it charges, and has not said how full it is.
    pub percent: Option<u8>,
    /// It only knows four steps, so `percent` is about right at most.
    pub rough: bool,
    pub charging: bool,
    /// It is asleep or switched off. The rest is what it said last.
    pub away: bool,
}

/// At this level it should be charged soon.
const LOW: u8 = 15;
/// The second of the four steps is what Windows calls low.
const LOW_STEP: u8 = 25;

impl Battery {
    pub fn low(&self) -> bool {
        let least = if self.rough { LOW_STEP } else { LOW };
        !self.charging && self.percent.is_some_and(|p| p <= least)
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum Todo {
    Watch(bool),
    /// Something was plugged in or out, or the computer has woken up.
    Stirred,
}

pub struct Batteries(Worker<Todo, Answer<Vec<Battery>>>);

impl Batteries {
    pub fn new(tell: impl Fn(Answer<Vec<Battery>>) + Send + 'static) -> Batteries {
        Batteries(Worker::new("batteries", work, Box::new(tell)))
    }
    pub fn watch(&mut self, on: bool) {
        if on || self.0.started() {
            self.0.send(Todo::Watch(on));
        }
    }
}

/// How long to sleep until the next time of asking. `stirs`: when to ask because something has happened, the first one first.
fn sleep(since: Option<Duration>, stirs: Option<Duration>) -> Duration {
    let usual = since.map_or(Duration::ZERO, |s| EVERY.saturating_sub(s));
    stirs.map_or(usual, |s| s.min(usual))
}

fn work(line: Receiver<Todo>, own: Sender<Todo>, tell: Tell<Answer<Vec<Battery>>>) {
    // It is called for as long as Reshell runs, which is as long as this thread is there.
    let own = Mutex::new(own);
    charge::windows::when_stirred(move || {
        if let Ok(o) = own.lock() {
            let _ = o.send(Todo::Stirred);
        }
    });
    let (mut listed, mut memory, mut heard) = (Listed::default(), Memory::default(), Heard::default());
    let (mut on, mut asked, mut stirs) = (false, None::<Instant>, Vec::<Instant>::new());
    loop {
        let now = Instant::now();
        let wait = sleep(asked.map(|a| now - a), stirs.first().map(|s| s.saturating_duration_since(now)));
        let next = if on {
            line.recv_timeout(wait)
        } else {
            line.recv().map_err(|_| RecvTimeoutError::Disconnected)
        };
        match next {
            Ok(Todo::Watch(now)) => {
                on = now;
                if on && asked.is_some_and(|a| a.elapsed() < FRESH) {
                    tell(Ok(heard.all(Instant::now())));
                }
                if on && asked.is_some_and(|a| a.elapsed() >= FRESH) {
                    asked = None;
                }
                continue;
            }
            Ok(Todo::Stirred) => {
                stirs = SETTLED.map(|s| Instant::now() + s).into();
                continue;
            }
            Err(RecvTimeoutError::Timeout) => {}
            Err(RecvTimeoutError::Disconnected) => return,
        }
        stirs.retain(|s| *s > Instant::now());
        let Some(api) = listed.get(false) else {
            asked = Some(Instant::now());
            tell(Err("Windows does not say what is plugged in".into()));
            continue;
        };
        let mut seen = Seen::default();
        let mut found = scan(api, &mut memory, &mut seen, &|_| true, &|_| false);
        let more = others::others(api, &charge::windows::bluetooth(), &found);
        if !seen.is_fine() {
            listed.doubt();
        }
        found.sort_by(|a, b| a.via.cmp(&b.via));
        asked = Some(Instant::now());
        heard.hear(found, more, Instant::now());
        tell(Ok(heard.all(Instant::now())));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn they_are_asked_seldom_but_soon_after_something_has_happened() {
        let secs = Duration::from_secs;
        assert_eq!(sleep(None, None), Duration::ZERO);
        assert_eq!(sleep(Some(secs(60)), None), secs(240));
        assert_eq!(sleep(Some(secs(60)), Some(secs(3))), secs(3));
        assert_eq!(sleep(Some(secs(299)), Some(secs(20))), secs(1));
        assert_eq!(sleep(Some(secs(900)), None), Duration::ZERO);
    }

    #[test]
    fn low_is_not_said_while_it_charges() {
        let b = |percent, rough, charging| Battery {
            id: String::new(),
            name: String::new(),
            kind: Powered::Mouse,
            percent,
            rough,
            charging,
            away: false,
        };
        assert!(b(Some(15), false, false).low() && b(Some(25), true, false).low());
        assert!(
            !b(Some(16), false, false).low()
                && !b(Some(5), false, true).low()
                && !b(None, false, false).low()
        );
    }

    /// Asks what is really connected, and says what it found.
    #[test]
    #[ignore = "asks the devices of this computer"]
    fn the_real_ones() {
        let (tx, rx) = std::sync::mpsc::channel();
        let mut all = Batteries::new(move |a| _ = tx.send(a));
        all.watch(true);
        println!("{:#?}", rx.recv_timeout(Duration::from_secs(50)).unwrap());
    }
}
