//! The real Windows answers. What is playing and what notifications say is never written anywhere: only whether something came.
use reshell_sources::*;
use std::sync::mpsc::{Receiver, channel};
use std::time::Duration;

/// Generous, because the first counter of a program takes a second, and more on a busy computer.
const LONGEST: Duration = Duration::from_secs(30);

fn counters() -> (Counters, Receiver<(Counter, Answer<Reading>)>) {
    let (tx, rx) = channel();
    let tell = move |n| {
        let _ = tx.send(n);
    };
    (Counters::new(tell), rx)
}
fn counter(path: &str, join: Option<Join>) -> Counter {
    Counter { path: path.into(), join }
}

#[test]
fn counters_are_read_until_nobody_wants_them() {
    let (mut c, news) = counters();
    let memory = counter(r"\Memory\Available MBytes", None);
    // This one needs two looks.
    let load = counter(r"\Processor(*)\% Processor Time", Some(Join::Average));
    let cores = counter(r"\Processor(*)\% Processor Time", None);
    let wrong = counter(r"\Nothing(*)\Of the kind", None);
    let every = Duration::from_secs(1);
    let mut left = vec![memory.clone(), load.clone(), cores.clone(), wrong.clone()];
    c.watch(left.iter().map(|w| (w.clone(), every)).collect());
    while !left.is_empty() {
        let (what, got) = news.recv_timeout(LONGEST).expect("an answer for each");
        left.retain(|w| *w != what);
        match got {
            Ok(Reading::One(Some(n))) if what == memory => assert!(n > 1.0 && n < 1e8, "{n}"),
            Ok(Reading::One(Some(n))) if what == load => assert!((0.0..=101.0).contains(&n), "{n}"),
            Ok(Reading::Many(all)) if what == cores => {
                assert_eq!(all.len(), std::thread::available_parallelism().unwrap().get());
                assert!(all.iter().all(|v| v.0.parse::<usize>().is_ok()), "no total among them");
            }
            Err(e) if what == wrong => assert!(e.contains("no counter called"), "{e}"),
            other => panic!("{what:?}: {other:?}"),
        }
    }
    // It goes on by itself.
    assert!(news.recv_timeout(LONGEST).is_ok());
    c.watch(vec![]);
    while news.recv_timeout(Duration::from_millis(1500)).is_ok() {}
    assert!(news.recv_timeout(Duration::from_millis(1500)).is_err(), "nobody wants it any more");
}

#[test]
fn windows_says_what_is_playing() {
    let (tx, news) = channel();
    let tell = move |n: Answer<Playing>| {
        let _ = tx.send(n.map(|p| (p.players.len(), p.current)));
    };
    let mut m = Media::new(tell);
    // Nobody asked yet.
    m.watch(None);
    m.watch(Some(true));
    // A Windows without media has an error to tell, and that is an answer too.
    if let Ok((players, current)) = news.recv_timeout(LONGEST).expect("an answer") {
        assert!(current.is_none_or(|c| c < players));
    }
    m.watch(None);
}

#[test]
fn windows_says_which_notifications_there_are() {
    let (tx, news) = channel();
    let mut n = Notices::new(move |a: Answer<Noticed>| {
        let _ = tx.send(a.map(|a| (a.fresh, a.all.iter().all(|n| n.time.len() == 19))));
    });
    n.watch(false);
    n.watch(true);
    // Without access, or on a server, there is an error to tell.
    match news.recv_timeout(LONGEST).expect("an answer") {
        Ok(got) => assert_eq!(got, (false, true)),
        Err(e) => assert!(e.starts_with("Windows does not"), "{e}"),
    }
    n.watch(false);
}

#[test]
fn windows_says_what_is_in_the_clipboard_history() {
    let (tx, news) = channel();
    let mut c = Clips::new(
        |_| None,
        move |n| {
            let ClipNews::All(a) = n else { return };
            let _ = tx.send(a.map(|a| a.iter().all(|c| c.time.len() == 19 && !c.text.is_empty())));
        },
    );
    c.watch(None);
    c.watch(Some(false));
    // It may be switched off, and a server has none.
    match news.recv_timeout(LONGEST).expect("an answer") {
        Ok(got) => assert!(got),
        Err(e) => assert!(e.contains("clipboard history"), "{e}"),
    }
    c.watch(None);
}
