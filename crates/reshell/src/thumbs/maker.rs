//! Has pictures of files made by processes of their own (`helper/pictures.rs`), because the code that makes them comes from
//! other programs. One that crashes or hangs costs its file the picture and nothing else.
//!
//! Invariants:
//! - What is wanted is only what is on the screens now. What has been scrolled away is not made any more.
//! - Whatever is asked for gets one answer, also when there is no picture.
//! - The processes are there only while there is something to do, and a little longer.
use crate::events::{Event, Image, post};
use crate::helper::pictures::{Of, line, read};
use crate::helper::{self, Job};
use std::collections::HashSet;
use std::io::Write;
use std::process::{Child, ChildStdin};
use std::sync::mpsc::{Receiver, channel};
use std::sync::{Arc, Condvar, Mutex, MutexGuard, PoisonError};
use std::time::Duration;

/// Two pictures at a time.
const MAKERS: usize = 2;
/// The longest that one picture may take. A disk that sleeps is slow.
const PATIENCE: Duration = Duration::from_secs(12);
/// How long a process stays without work.
const IDLE: Duration = Duration::from_secs(20);

/// One picture that somebody would like to see.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Want {
    /// Its number.
    pub id: u64,
    pub of: Of,
    pub pixels: u32,
}

#[derive(Default)]
struct Work {
    /// The first is the next.
    wanted: Vec<Want>,
    /// Being made, or made and not yet heard of.
    busy: HashSet<u64>,
}

#[derive(Default)]
struct Common {
    work: Mutex<Work>,
    bell: Condvar,
}

impl Common {
    fn work(&self) -> MutexGuard<'_, Work> {
        self.work.lock().unwrap_or_else(PoisonError::into_inner)
    }
    /// The next one. `None`: there was nothing to do for a while.
    fn next(&self) -> Option<Want> {
        let idle = |w: &mut Work| w.wanted.is_empty();
        let all = self.bell.wait_timeout_while(self.work(), IDLE, idle);
        let mut w = all.unwrap_or_else(PoisonError::into_inner).0;
        if w.wanted.is_empty() {
            return None;
        }
        let one = w.wanted.remove(0);
        w.busy.insert(one.id);
        Some(one)
    }
}

#[derive(Default)]
pub struct Makers {
    common: Arc<Common>,
    started: bool,
}

impl Makers {
    /// These, in this order, and nothing that was wanted before.
    pub fn want(&mut self, all: Vec<Want>) {
        let mut w = self.common.work();
        w.wanted = all.into_iter().filter(|a| !w.busy.contains(&a.id)).collect();
        if w.wanted.is_empty() {
            return;
        }
        drop(w);
        self.common.bell.notify_all();
        if !std::mem::replace(&mut self.started, true) {
            for _ in 0..MAKERS {
                let its = self.common.clone();
                // Without a thread there are only small icons.
                let _ = std::thread::Builder::new().name("thumbnails".into()).spawn(move || run(&its));
            }
        }
    }
    /// Whether nobody works at it, nor will.
    pub fn idle(&self, id: u64) -> bool {
        let w = self.common.work();
        !w.busy.contains(&id) && w.wanted.iter().all(|a| a.id != id)
    }
    /// The answer has come.
    pub fn done(&self, id: u64) {
        self.common.work().busy.remove(&id);
    }
}

fn run(c: &Common) {
    let mut helper: Option<Helper> = None;
    loop {
        let Some(one) = c.next() else {
            helper = None;
            continue;
        };
        let image = made(&mut helper, &one);
        post(Event::Thumbnail { of: one.id, image });
    }
}

/// The picture, from the helper at hand or a new one.
fn made(helper: &mut Option<Helper>, w: &Want) -> Option<Image> {
    let line = line(&w.of, w.pixels)?;
    if helper.is_none() {
        *helper = Helper::start().ok();
    }
    let got = helper.as_mut()?.ask(&line);
    if got.is_none() {
        // It hangs, or it is gone. The next picture gets a new one.
        *helper = None;
    }
    got?
}

struct Helper {
    child: Child,
    to: Option<ChildStdin>,
    from: Receiver<Option<Image>>,
}

impl Helper {
    fn start() -> std::io::Result<Helper> {
        let mut child = helper::spawn(Job::Pictures, true)?;
        let (to, out) = (child.stdin.take(), child.stdout.take());
        let mut out = out.ok_or(std::io::ErrorKind::BrokenPipe)?;
        let (tx, from) = channel();
        // Ends with the process.
        std::thread::Builder::new().name("thumbnail answers".into()).spawn(move || {
            while let Ok(i) = read(&mut out) {
                if tx.send(i).is_err() {
                    break;
                }
            }
        })?;
        Ok(Helper { child, to, from })
    }
    /// `None`: it has not answered.
    fn ask(&mut self, line: &str) -> Option<Option<Image>> {
        self.to.as_mut()?.write_all(line.as_bytes()).ok()?;
        self.from.recv_timeout(PATIENCE).ok()
    }
}

impl Drop for Helper {
    fn drop(&mut self) {
        // It writes nothing of its own, so it can go at any moment.
        self.to = None;
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_what_is_wanted_now_is_made() {
        let want = |id| Want { id, of: Of::Folder, pixels: 96 };
        let mut m = Makers { started: true, ..Default::default() };
        m.want(vec![want(1), want(2), want(3)]);
        assert_eq!(m.common.next(), Some(want(1)));
        // Scrolled on: 2 is not seen any more, and 1 is on its way.
        m.want(vec![want(3), want(1), want(4)]);
        assert_eq!([m.common.next(), m.common.next()], [Some(want(3)), Some(want(4))]);
        m.done(1);
        m.want(vec![want(1), want(3)]);
        assert_eq!(m.common.next(), Some(want(1)));
        m.want(vec![]);
        assert!(m.common.work().wanted.is_empty());
    }
}
