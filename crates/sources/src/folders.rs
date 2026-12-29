//! The names in folders, read again when something changes in them.
use crate::alarm::Alarm;
use crate::lanes::Lanes;
use crate::listing::{self, Listing, Look};
use crate::search::Rank;
use crate::{Answer, TRY_AGAIN, Tell};
use std::sync::mpsc::{Receiver, RecvTimeoutError, Sender};
use std::time::{Duration, Instant, SystemTime};

/// Unpacking or copying changes a folder many times, one right after the other.
const GATHER: Duration = Duration::from_millis(150);
/// The soonest that a folder is read again, for one that changes all the time.
const PAUSE: Duration = Duration::from_secs(1);
/// A large folder takes longer to read. It never gets more than this part of the time.
const PART: u32 = 20;

/// Nothing says when a disk comes or goes, and asking for them costs next to nothing.
const DISKS: Duration = Duration::from_secs(5);

/// How often the time of a folder is looked at that is not held open. That reads nothing in it.
const GLANCE: Duration = Duration::from_secs(2);
/// The same for a folder of another computer that does not say when something changes in it.
const FAR: Duration = Duration::from_secs(10);

/// Two changes this close can have the same time. Windows' clock goes in steps, and some disks keep only every other second.
const FRESH: Duration = Duration::from_secs(3);

type News = (Look, Answer<Listing>);

/// With a thread for each other computer, because one that is switched off lets everybody wait who asks it.
pub struct Folders(Rank, Lanes<Todo, News>);

pub enum Todo {
    /// With what says which names fit some letters.
    Watch(Rank, Vec<Look>),
    /// Something changed in the one with this number.
    Changed(u64),
}

impl Folders {
    /// `tell` gets what is in a folder, and then only what is different from the last time.
    pub fn new(rank: Rank, tell: impl Fn(News) + Send + Sync + 'static) -> Folders {
        Folders(rank, Lanes::new("folders", work, tell))
    }
    /// From now on these, and nothing else.
    pub fn watch(&mut self, all: Vec<Look>) {
        let rank = self.0;
        self.1.share(all, Look::lane, |all| Todo::Watch(rank, all));
    }
}

struct Watched {
    what: Look,
    number: u64,
    /// While it is set, news come by themselves.
    alarm: Option<Alarm>,
    last: Option<Answer<Listing>>,
    due: Option<Instant>,
    /// Not before, however much changes.
    rest: Instant,
    /// Of a loose one: its own time when it was read, and when that was. `None` also while that time is still fresh.
    turned: Option<(SystemTime, Instant)>,
}

impl Watched {
    fn look(&mut self, own: &Sender<Todo>, rank: Rank) -> Option<Answer<Listing>> {
        let begin = Instant::now();
        // Before reading, so that nothing gets lost in between.
        // Of the bin, too, only the time is looked at: it lies on several disks.
        let glances = self.what.loose || self.what.is_bin();
        if glances {
            let turned = listing::turned(&self.what);
            // Not every disk keeps the time of its folders.
            let same = self.turned.is_some_and(|(t, read)| Some(t) == turned && begin - read < TRY_AGAIN);
            if same {
                self.due = Some(begin + GLANCE);
                return None;
            }
            // What comes a moment later may leave a fresh time as it is, so then it is read once more.
            self.turned = turned.filter(|t| !fresh(*t, SystemTime::now())).map(|t| (t, begin));
        } else {
            let (own, number) = (own.clone(), self.number);
            let (shown, above) = listing::places(&self.what);
            self.alarm = Alarm::new(shown.as_deref(), above.as_deref(), move || {
                let _ = own.send(Todo::Changed(number));
            });
        }
        let got = listing::read(&self.what, rank);
        let now = Instant::now();
        self.rest = now + PAUSE.max((now - begin) * PART);
        // A stick that is put back in changes no folder that could be watched.
        let again = match &self.what {
            w if w.is_computer() => DISKS,
            _ if glances => GLANCE,
            w if w.is_far() => FAR,
            _ => TRY_AGAIN,
        };
        self.due = (got.is_err() || self.alarm.is_none()).then(|| now + again);
        if self.last.as_ref() == Some(&got) {
            return None;
        }
        self.last = Some(got.clone());
        Some(got)
    }

    fn changed(&mut self, now: Instant) {
        self.due = Some(self.rest.max(now + GATHER));
    }
}

/// Whether something that happens now could still get this time. Clocks of other computers may be a little ahead.
fn fresh(time: SystemTime, now: SystemTime) -> bool {
    now.duration_since(time).unwrap_or_else(|e| e.duration()) < FRESH
}

/// Go on with those that are watched already.
fn follow(mut had: Vec<Watched>, wanted: Vec<Look>, numbers: &mut u64, now: Instant) -> Vec<Watched> {
    let one = |what: Look| match had.iter().position(|w| w.what == what) {
        Some(i) => had.swap_remove(i),
        None => {
            *numbers += 1;
            Watched {
                what,
                number: *numbers,
                alarm: None,
                last: None,
                due: Some(now),
                rest: now,
                turned: None,
            }
        }
    };
    wanted.into_iter().map(one).collect()
}

fn work(line: Receiver<Todo>, own: Sender<Todo>, tell: Tell<News>) {
    let mut all: Vec<Watched> = vec![];
    let mut numbers = 0;
    let mut rank: Rank = |_, _| vec![];
    loop {
        let news = match all.iter().filter_map(|w| w.due).min() {
            Some(t) => line.recv_timeout(t.saturating_duration_since(Instant::now())),
            None => line.recv().map_err(|_| RecvTimeoutError::Disconnected),
        };
        let first = match news {
            Ok(t) => Some(t),
            Err(RecvTimeoutError::Timeout) => None,
            Err(RecvTimeoutError::Disconnected) => return,
        };
        let now = Instant::now();
        for t in first.into_iter().chain(line.try_iter()) {
            match t {
                Todo::Watch(r, wanted) => {
                    rank = r;
                    all = follow(all, wanted, &mut numbers, now);
                }
                Todo::Changed(n) => all.iter_mut().filter(|w| w.number == n).for_each(|w| w.changed(now)),
            }
        }
        for w in all.iter_mut().filter(|w| w.due.is_some_and(|t| t <= now)) {
            if let Some(got) = w.look(&own, rank) {
                tell((w.what.clone(), got));
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn look(root: &str) -> Look {
        Look { root: root.into(), ..Default::default() }
    }

    #[test]
    fn what_is_watched_already_goes_on() {
        let (now, mut n) = (Instant::now(), 0);
        let mut had = follow(vec![], vec![look("a"), look("b")], &mut n, now);
        assert!(had.iter().all(|w| w.due == Some(now)));
        had[1].due = None;
        had[1].last = Some(Ok(Listing::default()));
        let next = follow(had, vec![look("c"), look("b")], &mut n, now);
        let all: Vec<_> =
            next.iter().map(|w| (w.what.root.as_str(), w.number, w.last.is_some(), w.due)).collect();
        assert_eq!(all, [("c", 3, false, Some(now)), ("b", 2, true, None)]);
    }

    #[test]
    fn a_time_can_be_trusted_when_it_is_not_fresh() {
        let now = SystemTime::now();
        let second = Duration::from_secs(1);
        assert!(fresh(now, now) && fresh(now - second, now) && fresh(now + second, now));
        // One far ahead does not have it read again for ever.
        assert!(!fresh(now - FRESH, now) && !fresh(now + 60 * second, now));
    }

    #[test]
    fn a_busy_folder_is_not_read_all_the_time() {
        let (now, mut n) = (Instant::now(), 0);
        let w = &mut follow(vec![], vec![look("a")], &mut n, now)[0];
        w.changed(now);
        assert_eq!(w.due, Some(now + GATHER));
        w.rest = now + Duration::from_secs(9);
        w.changed(now);
        assert_eq!(w.due, Some(w.rest));
    }
}
