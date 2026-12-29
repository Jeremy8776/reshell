//! Threads side by side for folders in different places, so that one place that answers late, such as another computer that is
//! switched off, holds up nobody but those who look at it.
//!
//! Invariant: a place keeps its one thread. However often somebody goes there and away again, no second one waits for it.
use crate::{Tell, Work, Worker};
use std::collections::BTreeMap;
use std::sync::Arc;

pub(crate) struct Lanes<T, N> {
    name: &'static str,
    work: Work<T, N>,
    tell: Arc<dyn Fn(N) + Send + Sync>,
    /// By the place. See `Look::lane`.
    all: BTreeMap<String, Worker<T, N>>,
}

impl<T: Send + 'static, N: 'static> Lanes<T, N> {
    pub fn new(
        name: &'static str,
        work: Work<T, N>,
        tell: impl Fn(N) + Send + Sync + 'static,
    ) -> Lanes<T, N> {
        Lanes { name, work, tell: Arc::new(tell), all: BTreeMap::new() }
    }

    /// From now on these, by their places, and nothing else. `say` makes the message for one thread.
    pub fn share<W>(&mut self, wanted: Vec<W>, lane: impl Fn(&W) -> String, say: impl Fn(Vec<W>) -> T) {
        let mut by: BTreeMap<String, Vec<W>> = self.all.keys().map(|k| (k.clone(), vec![])).collect();
        for w in wanted {
            by.entry(lane(&w)).or_default().push(w);
        }
        for (place, its) in by {
            let new = || {
                let tell = self.tell.clone();
                let tell: Tell<N> = Box::new(move |n| tell(n));
                Worker::new(self.name, self.work, tell)
            };
            self.all.entry(place).or_insert_with(new).send(say(its));
        }
    }

    pub fn each(&mut self, say: impl Fn() -> T) {
        self.all.values_mut().for_each(|w| w.send(say()));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::mpsc::{Receiver, Sender, channel};
    use std::time::Duration;

    /// One that hears "slow" does not come back for a long time.
    fn work(line: Receiver<Vec<&'static str>>, _: Sender<Vec<&'static str>>, tell: Tell<String>) {
        for all in line {
            if all.contains(&"slow") {
                std::thread::sleep(Duration::from_secs(5));
            }
            tell(all.join(" "));
        }
    }

    #[test]
    fn a_slow_place_holds_up_nobody_else() {
        let (tx, rx) = channel();
        let mut l = Lanes::new("test", work, move |n| _ = tx.send(n));
        let lane = |w: &&'static str| if *w == "slow" { "far".to_string() } else { String::new() };
        l.share(vec!["slow", "a", "b"], lane, |all| all);
        assert_eq!(rx.recv_timeout(Duration::from_secs(3)).unwrap(), "a b");
        l.share(vec!["c"], lane, |all| all);
        assert_eq!(rx.recv_timeout(Duration::from_secs(3)).unwrap(), "c");
        assert_eq!(l.all.len(), 2, "each place has one thread");
    }
}
