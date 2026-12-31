//! Whether something answers, and how fast: a ping every so many seconds.
//!
//! Invariants:
//! - Only what is wanted is pinged, and it is only wanted after the person has said yes to exactly that one.
//! - What a name leads to is checked with the very number that the ping goes to. A name on the internet never leads home.
//! - A ping carries nothing: its bytes are all zero.
//! - Nothing is pinged more often than somebody asked for, also when a panel opens again and again.
use crate::{Answer, Tell, Worker};
use reshell_address::Target;
use std::collections::BTreeMap;
use std::net::{IpAddr, Ipv4Addr, ToSocketAddrs};
use std::sync::mpsc::{Receiver, RecvTimeoutError, Sender};
use std::time::{Duration, Instant};
use windows::Win32::Foundation::{GetLastError, HANDLE};
use windows::Win32::NetworkManagement::IpHelper::*;

/// One that takes longer is as good as none.
const LONGEST_MS: u32 = 2000;
/// Each has a thread of its own for as long as it waits.
const AT_ONCE: usize = 8;

type List = Vec<(Target, Duration)>;
/// Milliseconds until the answer.
type News = (Target, Answer<u32>);

pub enum Todo {
    Watch(List),
    Done(Target, Answer<u32>),
}

pub struct Pings(Worker<Todo, News>);

impl Pings {
    pub fn new(tell: impl Fn(News) + Send + 'static) -> Pings {
        Pings(Worker::new("ping", work, Box::new(tell)))
    }
    /// From now on ping these, each this often, and nothing else.
    pub fn watch(&mut self, all: List) {
        if !all.is_empty() || self.0.started() {
            self.0.send(Todo::Watch(all));
        }
    }
}

/// One that is wanted, or was a moment ago.
struct Watched {
    /// `None`: nobody shows it now. It is only kept so that the next one does not ask too soon.
    every: Option<Duration>,
    due: Instant,
    out: bool,
}

#[derive(Default)]
struct All(BTreeMap<Target, Watched>);

impl All {
    fn follow(&mut self, wanted: List, now: Instant) {
        self.0.values_mut().for_each(|w| w.every = None);
        for (t, every) in wanted {
            let w = self.0.entry(t).or_insert(Watched { every: None, due: now, out: false });
            // Two seconds after one with a long wait there is no reason to go on waiting for a whole hour.
            (w.every, w.due) = (Some(every), w.due.min(now + every));
        }
        self.0.retain(|_, w| w.every.is_some() || w.out || w.due > now);
    }
    /// Those whose time has come. They are out from now on.
    fn due(&mut self, now: Instant) -> Vec<Target> {
        let room = AT_ONCE.saturating_sub(self.0.values().filter(|w| w.out).count());
        let ready = self.0.iter_mut().filter_map(|(t, w)| {
            let every = w.every.filter(|_| !w.out && w.due <= now)?;
            Some((t, w, every))
        });
        let begin = |(t, w, every): (&Target, &mut Watched, Duration)| {
            (w.out, w.due) = (true, now + every);
            t.clone()
        };
        ready.take(room).map(begin).collect()
    }
    /// When to look again. `None`: when there is news.
    fn next(&self) -> Option<Instant> {
        let full = self.0.values().filter(|w| w.out).count() >= AT_ONCE;
        self.0.values().filter(|w| !full && w.every.is_some() && !w.out).map(|w| w.due).min()
    }
    /// It is back. True: somebody still wants to know.
    fn back(&mut self, t: &Target) -> bool {
        self.0.get_mut(t).is_some_and(|w| {
            w.out = false;
            w.every.is_some()
        })
    }
}

fn work(line: Receiver<Todo>, own: Sender<Todo>, tell: Tell<News>) {
    let mut all = All::default();
    loop {
        let news = match all.next() {
            Some(t) => line.recv_timeout(t.saturating_duration_since(Instant::now())),
            None => line.recv().map_err(|_| RecvTimeoutError::Disconnected),
        };
        match news {
            Ok(Todo::Watch(list)) => all.follow(list, Instant::now()),
            Ok(Todo::Done(t, a)) => {
                if all.back(&t) {
                    tell((t, a));
                }
            }
            Err(RecvTimeoutError::Disconnected) => return,
            Err(RecvTimeoutError::Timeout) => {}
        }
        for t in all.due(Instant::now()) {
            let (own, to) = (own.clone(), t.clone());
            let go = move || {
                let got = ping(&to);
                let _ = own.send(Todo::Done(to, got));
            };
            if let Err(e) = std::thread::Builder::new().name("one ping".into()).spawn(go)
                && all.back(&t)
            {
                tell((t, Err(format!("Windows gives no thread for it: {e}"))));
            }
        }
    }
}

/// The number that the ping goes to.
fn number(t: &Target) -> Answer<Ipv4Addr> {
    if t.this_computer() {
        return Ok(Ipv4Addr::LOCALHOST);
    }
    if let Ok(ip) = t.name().parse() {
        return Ok(ip);
    }
    let found = (t.name(), 0).to_socket_addrs().map_err(|_| format!("Nobody knows where {t} is"))?;
    allowed(t, found.map(|a| a.ip()))
}

fn allowed(t: &Target, found: impl Iterator<Item = IpAddr>) -> Answer<Ipv4Addr> {
    let mut home = false;
    for ip in found {
        match ip {
            IpAddr::V4(v4) if t.connects(ip) => return Ok(v4),
            IpAddr::V4(_) => home = true,
            IpAddr::V6(_) => {}
        }
    }
    Err(match home {
        true => format!("{t} leads into the home network, which only a number may do"),
        false => format!("{t} has no address of the kind that Reshell pings"),
    })
}

struct Icmp(HANDLE);
impl Drop for Icmp {
    fn drop(&mut self) {
        let _ = unsafe { IcmpCloseHandle(self.0) };
    }
}

fn ping(t: &Target) -> Answer<u32> {
    let to = number(t)?;
    let failed = |e: windows::core::Error| format!("Windows cannot ping: {}", e.message());
    let icmp = Icmp(unsafe { IcmpCreateFile() }.map_err(failed)?);
    let nothing = [0u8; 32];
    // Room for the answer, what it carries, and what Windows adds. In eights, because that is how it has to lie.
    let mut reply = [0u64; 32];
    let n = unsafe {
        IcmpSendEcho2(
            icmp.0,
            None,
            None,
            None,
            u32::from_ne_bytes(to.octets()),
            nothing.as_ptr() as _,
            nothing.len() as u16,
            None,
            reply.as_mut_ptr() as _,
            size_of_val(&reply) as u32,
            LONGEST_MS,
        )
    };
    let status = if n == 0 {
        unsafe { GetLastError() }.0
    } else {
        // SAFETY: Windows has written at least one answer to the beginning, and the buffer is larger and lies right for it.
        let r = unsafe { &*(reply.as_ptr() as *const ICMP_ECHO_REPLY) };
        if r.Status == 0 {
            return Ok(r.RoundTripTime);
        }
        r.Status
    };
    Err(match status {
        11002 | 11003 => format!("{t} cannot be reached"),
        11010 => format!("{t} does not answer"),
        s => format!("{t} cannot be pinged (error {s})"),
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::mpsc::channel;

    fn target(t: &str) -> Target {
        Target::parse(t).unwrap()
    }

    #[test]
    fn a_name_on_the_internet_never_leads_home() {
        let ip = |all: &[&str]| all.iter().map(|a| a.parse::<IpAddr>().unwrap()).collect::<Vec<_>>();
        let of = |all: &[&str]| allowed(&target("example.org"), ip(all).into_iter());
        assert_eq!(of(&["2606:2800:21f::1", "93.184.215.14"]), Ok(Ipv4Addr::new(93, 184, 215, 14)));
        for home in ["192.168.1.1", "127.0.0.1", "169.254.169.254"] {
            assert!(of(&[home]).unwrap_err().contains("home network"), "{home}");
        }
        assert!(of(&["2606:2800:21f::1"]).unwrap_err().contains("no address"));
        assert_eq!(
            number(&target("192.168.1.1")),
            Ok(Ipv4Addr::new(192, 168, 1, 1)),
            "without asking anybody"
        );
    }

    #[test]
    fn nothing_is_pinged_more_often_than_it_was_wanted() {
        let (t, now, s) = (target("127.0.0.1"), Instant::now(), Duration::from_secs);
        let mut all = All::default();
        all.follow(vec![(t.clone(), s(30))], now);
        assert!(all.due(now).iter().eq([&t]));
        assert!(all.due(now + s(60)).is_empty(), "the last one is still out");
        assert!(all.back(&t));
        // The panel closes and opens again.
        all.follow(vec![], now + s(1));
        assert_eq!((all.next(), all.due(now + s(60)).len()), (None, 0));
        all.follow(vec![(t.clone(), s(30))], now + s(2));
        assert_eq!(all.next(), Some(now + s(30)));
        // Somebody wants it more often now.
        all.follow(vec![(t.clone(), s(5))], now + s(3));
        assert_eq!(all.next(), Some(now + s(8)));
        // Long after nobody wanted it any more it is forgotten.
        all.follow(vec![], now + s(100));
        assert!(all.0.is_empty());
        assert!(!all.back(&t));
    }

    #[test]
    fn only_a_few_are_out_at_once() {
        let now = Instant::now();
        let mut all = All::default();
        let list = (1..=20).map(|i| (target(&format!("127.0.0.{i}")), Duration::from_secs(5))).collect();
        all.follow(list, now);
        let first = all.due(now);
        assert_eq!((first.len(), all.due(now).len(), all.next()), (AT_ONCE, 0, None));
        all.back(&first[0]);
        assert!(all.next().is_some_and(|n| n <= now) && all.due(now).len() == 1);
    }

    #[test]
    fn this_computer_answers_itself() {
        let (tx, rx) = channel();
        let mut p = Pings::new(move |n| _ = tx.send(n));
        p.watch(vec![]);
        assert!(!p.0.started(), "nothing runs for nothing");
        p.watch(vec![(target("127.0.0.1"), Duration::from_secs(5))]);
        let (t, got) = rx.recv_timeout(Duration::from_secs(10)).unwrap();
        assert_eq!(t.name(), "127.0.0.1");
        assert!(got.is_ok_and(|ms| ms < 1000));
    }
}
