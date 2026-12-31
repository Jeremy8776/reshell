//! Listens to a program that runs: its lines, what it writes as errors, and its end. Each has a thread that Windows wakes, so
//! a program that says nothing costs nothing.
//!
//! Invariants:
//! - However much a program writes, it is heard ten times a second at most. In between nobody reads, so it has to wait
//!   as soon as the pipe is full, and the newest line is the one that counts.
//! - Nothing grows without an end: neither a line nor what it writes as errors.
use super::start::{Ends, wait};
use std::io::Read;
use std::sync::mpsc::channel;
use std::time::{Duration, Instant};

/// Bytes of a line.
pub const LONGEST: usize = 256 * 1024;
const REST: Duration = Duration::from_millis(100);
/// Bytes that are kept of what it writes as errors, the last ones.
const ERRORS: usize = 2000;
/// What it wrote just before its end is still on the way for so long.
const LATE: Duration = Duration::from_secs(2);

#[derive(Debug, PartialEq)]
pub enum Heard {
    /// Without its end, and never blank.
    Line(Vec<u8>),
    TooLong,
    /// The end of all that it wrote as errors.
    Errors(String),
    /// The program itself has ended. What it started may still run, and hold its pipes.
    Gone,
    /// That was all. Comes after everything else, with the number that it ended with.
    Ended(u32),
}

/// False: Windows gave us no thread.
pub fn listen(ends: Ends, tell: impl Fn(Heard) + Clone + Send + 'static) -> bool {
    let Ends { process, says, errors } = ends;
    let (done, all) = channel::<()>();
    let (one, two, also) = (tell.clone(), tell.clone(), done.clone());
    let thread = |name: &str, work: Box<dyn FnOnce() + Send>| {
        std::thread::Builder::new().name(name.into()).spawn(work).is_ok()
    };
    // The last one waits until both of the others have dropped their senders.
    let says = move || {
        lines(says, &one);
        drop(done);
    };
    let errors = move || {
        mistakes(errors, &two);
        drop(also);
    };
    thread("helper says", Box::new(says))
        && thread("helper errors", Box::new(errors))
        && thread(
            "helper",
            Box::new(move || {
                let code = wait(&process);
                tell(Heard::Gone);
                // Never for ever: somebody else can have the pipe by accident.
                let _ = all.recv_timeout(LATE);
                tell(Heard::Ended(code));
            }),
        )
}

fn lines(mut from: impl Read, tell: &impl Fn(Heard)) {
    let (mut buf, mut open) = (vec![0; 64 * 1024], Line::default());
    let mut before: Option<Instant> = None;
    // An error is the end as well: the pipe is gone.
    while let Ok(n @ 1..) = from.read(&mut buf) {
        match open.add(&buf[..n]) {
            Err(()) => return tell(Heard::TooLong),
            Ok(None) => {}
            Ok(Some(line)) => {
                // Blank lines count as well, or a flood of them would keep us busy.
                if let Some(t) = before {
                    std::thread::sleep(REST.saturating_sub(t.elapsed()));
                }
                before = Some(Instant::now());
                if !line.is_empty() {
                    tell(Heard::Line(line));
                }
            }
        }
    }
    if let Some(line) = open.rest() {
        tell(Heard::Line(line));
    }
}

/// The line that has not come to its end yet.
#[derive(Default)]
struct Line(Vec<u8>);
impl Line {
    /// The last line with something in it that is complete now, or an empty one when all that ended were blank.
    fn add(&mut self, new: &[u8]) -> Result<Option<Vec<u8>>, ()> {
        let Some(end) = new.iter().rposition(|b| *b == b'\n') else {
            self.0.extend(new);
            return if self.0.len() > LONGEST { Err(()) } else { Ok(None) };
        };
        self.0.extend(&new[..end]);
        let last = self.0.split(|b| *b == b'\n').rev().map(trim).find(|l| !l.is_empty()).unwrap_or_default();
        if last.len() > LONGEST {
            return Err(());
        }
        let last = last.to_vec();
        self.0.clear();
        self.0.extend(&new[end + 1..]);
        Ok(Some(last))
    }
    /// A program that ends need not end its line.
    fn rest(&self) -> Option<Vec<u8>> {
        Some(trim(&self.0)).filter(|l| !l.is_empty()).map(<[u8]>::to_vec)
    }
}

/// Without space around it, and without the mark that some programs begin their text with.
fn trim(l: &[u8]) -> &[u8] {
    l.trim_ascii().strip_prefix(b"\xef\xbb\xbf").unwrap_or(l).trim_ascii()
}

fn mistakes(mut from: impl Read, tell: &impl Fn(Heard)) {
    let (mut buf, mut last) = (vec![0; 64 * 1024], vec![]);
    while let Ok(n @ 1..) = from.read(&mut buf) {
        last.extend(&buf[..n]);
        last.drain(..last.len().saturating_sub(ERRORS));
        tell(Heard::Errors(readable(&last)));
        std::thread::sleep(REST);
    }
}

/// For the control panel: letters and ends of lines, and nothing that hides or turns round what stands beside it.
fn readable(b: &[u8]) -> String {
    let odd = |c: char| {
        c.is_control() && c != '\n'
            || matches!(c, '\u{200b}'..='\u{200f}' | '\u{2028}'..='\u{202e}' | '\u{2060}'..='\u{2069}' | '\u{feff}')
    };
    String::from_utf8_lossy(b).trim().chars().filter(|c| !odd(*c)).collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::RefCell;

    #[test]
    fn the_newest_line_counts_and_a_piece_waits_for_the_rest() {
        let mut l = Line::default();
        assert_eq!(l.add(b"{\"a\":"), Ok(None));
        assert_eq!(l.add(b"1}\r\n{\"a\":2}\n\n  \n{\"a"), Ok(Some(b"{\"a\":2}".to_vec())));
        assert_eq!(l.add(b"\":3}\n"), Ok(Some(b"{\"a\":3}".to_vec())));
        assert_eq!(l.add(b"\r\n\n"), Ok(Some(vec![])));
        assert_eq!(l.rest(), None);
        l.add(b" last ").unwrap();
        assert_eq!(l.rest(), Some(b"last".to_vec()));
        assert_eq!(Line::default().add(b"\xef\xbb\xbf{}\n"), Ok(Some(b"{}".to_vec())));
    }

    #[test]
    fn a_line_has_an_end() {
        let mut l = Line::default();
        assert_eq!(l.add(&vec![b'x'; LONGEST]), Ok(None));
        assert_eq!(l.add(b"x"), Err(()));
        let mut l = Line::default();
        l.add(&vec![b'x'; LONGEST]).unwrap();
        assert_eq!(l.add(b"\n").map(|l| l.map(|l| l.len())), Ok(Some(LONGEST)));
    }

    #[test]
    fn a_flood_is_heard_ten_times_a_second() {
        let flood = b"1\n".repeat(320 * 1024);
        let (heard, begin) = (RefCell::new(0), Instant::now());
        lines(&flood[..], &|_| *heard.borrow_mut() += 1);
        assert_eq!(heard.into_inner(), 10, "one for each piece that is read");
        assert!(begin.elapsed() >= REST * 9);
    }

    #[test]
    fn of_its_errors_the_last_ones_are_kept() {
        let all = RefCell::new(vec![]);
        mistakes(&b"x".repeat(5000)[..], &|h| all.borrow_mut().push(h));
        let Some(Heard::Errors(last)) = all.into_inner().pop() else { panic!() };
        assert_eq!(last.len(), ERRORS);
        assert_eq!(readable(b" one\r\n\x1b[31mtwo\xe2\x80\xae\xff "), "one\n[31mtwo\u{fffd}");
    }
}
