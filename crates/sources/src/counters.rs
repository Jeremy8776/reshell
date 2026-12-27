//! Performance counters, each read as often as somebody wants it.
use crate::pdh::{Query, Values};
use crate::{Answer, TRY_AGAIN, Tell, Worker};
use std::sync::mpsc::{Receiver, RecvTimeoutError, Sender};
use std::time::{Duration, Instant};

/// Most counters need two looks. The second one comes this soon, so that a panel does not stay empty for long.
const SECOND_LOOK: Duration = Duration::from_millis(400);
/// Entries of a list. Programs alone can be a thousand.
const MOST: usize = 500;

/// What to read. Whoever wants the same gets the same reading.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct Counter {
    /// The English name, such as `\Memory\Available MBytes`.
    pub path: String,
    /// `None`: a list, when there is a `*` in the name.
    pub join: Option<Join>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Join {
    Sum,
    Max,
    Average,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Reading {
    /// `None`: there is nothing of the kind at the moment.
    One(Option<f64>),
    Many(Values),
}

/// All that is wanted, and how often.
type List = Vec<(Counter, Duration)>;
type News = (Counter, Answer<Reading>);

pub struct Counters(Worker<List, News>);

impl Counters {
    /// `tell` gets each reading, also one that says the same as the last.
    pub fn new(tell: impl Fn(News) + Send + 'static) -> Counters {
        Counters(Worker::new("counters", work, Box::new(tell)))
    }
    /// From now on read these, each this often, and nothing else.
    pub fn watch(&mut self, all: List) {
        if !all.is_empty() || self.0.started() {
            self.0.send(all);
        }
    }
}

struct Watched {
    what: Counter,
    every: Duration,
    query: Option<Query>,
    /// It has said something since it was begun.
    known: bool,
    due: Instant,
}

impl Watched {
    fn look(&mut self, now: Instant) -> Option<Answer<Reading>> {
        let mut read = || {
            let mut q = match self.query.take() {
                Some(q) => q,
                None => Query::new(&self.what.path)?,
            };
            let got = q.read(&self.what.path)?;
            self.query = Some(q);
            Ok(got)
        };
        let got = read();
        self.due = match &got {
            Err(_) => now + TRY_AGAIN,
            Ok(None) if !self.known => Instant::now() + SECOND_LOOK,
            _ => now + self.every,
        };
        self.known = matches!(got, Ok(Some(_))) || self.known && got.is_ok();
        got.map(|v| v.map(|v| reading(&self.what, v))).transpose()
    }
}

/// What the values mean for somebody who wants this.
fn reading(what: &Counter, mut all: Values) -> Reading {
    let several = what.path.contains('*');
    if several {
        // Windows adds a total of its own, which would count everything twice.
        all.retain(|v| v.0 != "_Total" && !v.0.ends_with(",_Total"));
    }
    // More digits only make panels paint again for nothing.
    let short = |v: f64| (v * 100.0).round() / 100.0;
    let mut numbers = all.iter().map(|v| v.1);
    let one = match what.join {
        None if several => {
            all.truncate(MOST);
            all.iter_mut().for_each(|v| v.1 = short(v.1));
            return Reading::Many(all);
        }
        None => numbers.next_back(),
        Some(Join::Sum) => Some(numbers.sum()),
        Some(Join::Max) => numbers.reduce(f64::max),
        Some(Join::Average) if all.is_empty() => None,
        Some(Join::Average) => Some(numbers.sum::<f64>() / all.len() as f64),
    };
    Reading::One(one.map(short))
}

/// Go on with those that are read already, so that nothing starts over because of something else.
fn follow(had: Vec<Watched>, wanted: List, now: Instant) -> Vec<Watched> {
    let mut had = had;
    let one = |(what, every): (Counter, Duration)| match had.iter().position(|w| w.what == what) {
        Some(i) => {
            let old = had.swap_remove(i);
            // One that failed keeps waiting, or it would be tried each time that a panel opens.
            let due = if old.query.is_some() { old.due.min(now + every) } else { old.due };
            Watched { every, due, ..old }
        }
        None => Watched { what, every, query: None, known: false, due: now },
    };
    wanted.into_iter().map(one).collect()
}

fn work(line: Receiver<List>, _own: Sender<List>, tell: Tell<News>) {
    let mut all: Vec<Watched> = vec![];
    loop {
        let next = all.iter().map(|w| w.due).min();
        let news = match next {
            Some(t) => line.recv_timeout(t.saturating_duration_since(Instant::now())),
            None => line.recv().map_err(|_| RecvTimeoutError::Disconnected),
        };
        let now = Instant::now();
        match news {
            // Only what is wanted last counts.
            Ok(first) => all = follow(all, line.try_iter().last().unwrap_or(first), now),
            Err(RecvTimeoutError::Disconnected) => return,
            Err(RecvTimeoutError::Timeout) => {}
        }
        for w in all.iter_mut().filter(|w| w.due <= now) {
            if let Some(got) = w.look(now) {
                tell((w.what.clone(), got));
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn counter(path: &str, join: Option<Join>) -> Counter {
        Counter { path: path.into(), join }
    }
    fn values(all: &[(&str, f64)]) -> Values {
        all.iter().map(|(n, v)| (n.to_string(), *v)).collect()
    }

    #[test]
    fn many_become_one() {
        let all = values(&[("a", 1.0), ("b", 4.004), ("b", 4.0), ("_Total", 9.0), ("0,_Total", 9.0)]);
        let got = |join, all: &Values| reading(&counter(r"\X(*)\Y", join), all.clone());
        assert_eq!(got(Some(Join::Sum), &all), Reading::One(Some(9.0)));
        assert_eq!(got(Some(Join::Max), &all), Reading::One(Some(4.0)));
        assert_eq!(got(Some(Join::Average), &all), Reading::One(Some(3.0)));
        assert_eq!(got(None, &all), Reading::Many(values(&[("a", 1.0), ("b", 4.0), ("b", 4.0)])));
        let none = vec![];
        assert_eq!(got(Some(Join::Sum), &none), Reading::One(Some(0.0)));
        assert_eq!(got(Some(Join::Max), &none), Reading::One(None));
        assert_eq!(got(Some(Join::Average), &none), Reading::One(None));
        // One that was asked for by name is no surprise.
        let total = reading(&counter(r"\X(_Total)\Y", None), values(&[("_Total", 7.126)]));
        assert_eq!(total, Reading::One(Some(7.13)));
        let long = (0..900).map(|i| (i.to_string(), 0.0)).collect();
        assert!(matches!(got(None, &long), Reading::Many(m) if m.len() == MOST));
    }

    #[test]
    fn what_is_read_already_goes_on() {
        let now = Instant::now();
        let s = Duration::from_secs;
        let (a, b, c) = (counter("a", None), counter("b", None), counter("a", Some(Join::Sum)));
        let mut had = follow(vec![], vec![(a.clone(), s(5)), (b.clone(), s(5))], now);
        assert!(had.iter().all(|w| w.due == now && !w.known));
        had[0].known = true;
        had[0].due = now + s(60);
        let next = follow(had, vec![(c.clone(), s(1)), (a.clone(), s(2))], now);
        let all: Vec<_> = next.iter().map(|w| (&w.what, w.known, w.due - now)).collect();
        // It has no query, so it had failed and waits.
        assert_eq!(all, [(&c, false, s(0)), (&a, true, s(60))]);
    }
}
