//! The windows of Explorer that are in our hands: see-through, until one of ours has taken their place or they are given back.
//!
//! Invariants:
//! - No window is held for longer than [`LONGEST`]. Whoever comes later finds nothing, and Explorer shows the folder itself.
//! - The lock is never held while a window is touched, because Explorer may not answer.
use super::window;
use std::sync::{Mutex, MutexGuard, PoisonError};
use std::time::{Duration, Instant};

/// Not the whole two seconds that a window may be see-through: making it so takes a moment as well.
pub const LONGEST: Duration = Duration::from_millis(1800);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Stage {
    /// What is in it is not known yet.
    Asking,
    /// A folder for us.
    Found,
    /// Ours is there, and this one was told to close.
    Closing,
}

#[derive(Clone, Copy, Debug)]
struct One {
    window: isize,
    since: Instant,
    stage: Stage,
}

#[derive(Default)]
struct List {
    all: Vec<One>,
    /// Those that were there before, or were looked at already.
    known: Vec<isize>,
    over: bool,
}

/// What time has done.
#[derive(Debug, Default, PartialEq)]
pub struct Passed {
    /// Windows that have closed as they were told.
    pub closed: usize,
    /// Held for too long.
    pub late: Vec<isize>,
}

#[derive(Default)]
pub struct Held(Mutex<List>);

impl Held {
    /// `known`: the windows that are open already. They stay as they are.
    pub fn new(known: Vec<isize>) -> Held {
        Held(Mutex::new(List { known, ..List::default() }))
    }
    fn list(&self) -> MutexGuard<'_, List> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// A window that shows itself. True: it is new, and held from now on.
    pub fn take(&self, window: isize, now: Instant) -> bool {
        let mut l = self.list();
        if l.over || l.known.contains(&window) {
            return false;
        }
        l.known.push(window);
        l.all.push(One { window, since: now, stage: Stage::Asking });
        true
    }
    /// This one stays with Explorer.
    pub fn know(&self, window: isize) {
        let mut l = self.list();
        if !l.known.contains(&window) {
            l.known.push(window);
        }
    }
    pub fn knows(&self, window: isize) -> bool {
        self.list().known.contains(&window)
    }
    /// Forget the windows that are gone: Windows may give their number to a new one.
    pub fn forget(&self, exists: impl Fn(isize) -> bool) {
        self.list().known.retain(|w| exists(*w));
    }
    pub fn holds(&self, window: isize) -> bool {
        self.list().all.iter().any(|o| o.window == window)
    }
    pub fn at(&self, stage: Stage) -> Vec<isize> {
        self.list().all.iter().filter(|o| o.stage == stage).map(|o| o.window).collect()
    }
    /// False: it is not in our hands any more, or is further on already.
    pub fn step(&self, window: isize, from: Stage, to: Stage) -> bool {
        let mut l = self.list();
        let one = l.all.iter_mut().find(|o| o.window == window && o.stage == from);
        one.map(|o| o.stage = to).is_some()
    }
    /// For how long it has been held. Zero: it is not.
    pub fn age(&self, window: isize, now: Instant) -> Duration {
        let l = self.list();
        l.all.iter().find(|o| o.window == window).map_or(Duration::ZERO, |o| now.duration_since(o.since))
    }
    /// Let go of it. False: it was not held.
    pub fn let_go(&self, window: isize) -> bool {
        let all = &mut self.list().all;
        let before = all.len();
        all.retain(|o| o.window != window);
        all.len() < before
    }
    pub fn pass(&self, now: Instant, exists: impl Fn(isize) -> bool) -> Passed {
        let mut out = Passed::default();
        self.list().all.retain(|o| {
            let there = exists(o.window);
            out.closed += usize::from(!there && o.stage == Stage::Closing);
            let late = now.duration_since(o.since) >= LONGEST;
            if there && late {
                out.late.push(o.window);
            }
            there && !late
        });
        out
    }
    pub fn over(&self) -> bool {
        self.list().over
    }
    pub fn empty(&self) -> bool {
        self.list().all.is_empty()
    }

    /// Give this one back to Explorer. False: it was not held.
    pub fn give_back(&self, window: isize) -> bool {
        let was = self.let_go(window);
        if was {
            window::give_back(&[window]);
        }
        was
    }
    /// The end: take no more, and give back all.
    pub fn end(&self) {
        let all = {
            let mut l = self.list();
            l.over = true;
            std::mem::take(&mut l.all)
        };
        window::give_back(&all.iter().map(|o| o.window).collect::<Vec<_>>());
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_new_windows_are_taken_and_only_once() {
        let (h, now) = (Held::new(vec![1]), Instant::now());
        assert!(!h.take(1, now), "it was there before");
        assert!(h.take(2, now) && !h.take(2, now));
        assert!(h.let_go(2) && !h.let_go(2) && !h.take(2, now), "given back, and used by the person since");
        // Its number is given to another window.
        h.forget(|w| w != 2);
        assert!(h.take(2, now) && !h.take(1, now));
    }

    #[test]
    fn nothing_stays_see_through_for_long() {
        let (h, now) = (Held::default(), Instant::now());
        assert!(LONGEST < Duration::from_secs(2));
        assert!(h.take(1, now) && h.take(2, now + LONGEST / 2) && h.step(1, Stage::Asking, Stage::Found));
        assert_eq!(h.pass(now + LONGEST / 2, |_| true), Passed::default());
        assert_eq!(h.pass(now + LONGEST, |_| true), Passed { closed: 0, late: vec![1] });
        // An answer that comes now is too late.
        assert!(!h.step(1, Stage::Found, Stage::Closing) && !h.holds(1) && h.holds(2));
    }

    #[test]
    fn it_is_over_when_the_window_has_closed() {
        let (h, now) = (Held::default(), Instant::now());
        assert!(h.take(1, now) && h.take(2, now));
        assert!(!h.step(1, Stage::Found, Stage::Closing), "nobody knows yet what is in it");
        assert!(h.step(1, Stage::Asking, Stage::Found) && h.step(1, Stage::Found, Stage::Closing));
        assert_eq!((h.at(Stage::Asking), h.at(Stage::Closing)), (vec![2], vec![1]));
        // The other one was closed by somebody else.
        assert_eq!(h.pass(now, |_| false), Passed { closed: 1, late: vec![] });
        assert!(h.empty());
    }

    #[test]
    fn after_the_end_nothing_is_taken() {
        let h = Held::default();
        h.end();
        assert!(!h.take(1, Instant::now()) && h.empty());
    }
}
