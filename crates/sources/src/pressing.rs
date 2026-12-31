//! Which buttons the new notifications have, for `notices`, and pressing one of them or the notification itself.
//!
//! Invariants:
//! - A button is only told when a press would get somewhere: at its program, or at an address.
//! - Nothing is pressed but what [`Buttons::press`] and [`press_notice`] name. Whoever calls it has to be sure that the person wants it.
//! - A button is told only while its notification is new, for [`WAITS`]. Windows keeps notifications for days.
//! - One press answers a notification. A second one before its program has changed it does nothing.
use crate::notices::{Notice, Todo, clock};
use crate::toast_buttons::{Answers, Way, answers, body};
use crate::toast_press::{activator, press};
use crate::toast_store::ToastStore;
use std::collections::HashMap;
use std::sync::mpsc::Sender;
use windows::Win32::System::Com::{COINIT_MULTITHREADED, CoInitializeEx};

/// Windows can tell of one a moment before it has written it down.
const TRIES: u8 = 3;
/// How long after it came a notification still asks for an answer: a minute, in the steps of [`clock`]. After that it is only one of
/// the list.
const WAITS: i64 = 60 * 10_000_000;

/// The number of a notification and when it came. A number can be used again.
type Which = (u32, i64);

#[derive(Default)]
struct Held {
    /// So often there was nothing in the store.
    vain: u8,
    /// What Windows calls its program, and what can be pressed. `None`: not found yet.
    found: Option<(String, Answers)>,
    answered: bool,
}

pub struct Buttons {
    since: i64,
    held: HashMap<Which, Held>,
}

impl Buttons {
    pub fn new(since: i64) -> Buttons {
        Buttons { since, held: HashMap::new() }
    }

    /// Write the words on the buttons into those that are new and have some.
    pub fn dress(&mut self, all: &mut [Notice]) {
        let mut store = None;
        self.fill(all, clock(), &mut |(id, came)| {
            let kept = store.get_or_insert_with(ToastStore::open).as_ref()?.find(id, came)?;
            let mut a = answers(&kept.xml);
            let told = |w: &Way| matches!(w, Way::Tell(_));
            if a.buttons.iter().any(|b| told(&b.way)) && activator(&kept.program).is_none() {
                a.buttons.retain(|b| !told(&b.way));
            }
            Some((kept.program, a))
        });
    }

    fn fill(
        &mut self,
        all: &mut [Notice],
        now: i64,
        find: &mut dyn FnMut(Which) -> Option<(String, Answers)>,
    ) {
        self.held.retain(|w, _| all.iter().any(|n| (n.id, n.came) == *w));
        for n in all.iter_mut().filter(|n| n.came > self.since && now - n.came < WAITS) {
            let h = self.held.entry((n.id, n.came)).or_default();
            if h.found.is_none() && h.vain < TRIES {
                h.found = find((n.id, n.came));
                h.vain += 1;
            }
            let words = h.found.iter().filter(|_| !h.answered).flat_map(|f| &f.1.buttons);
            n.buttons = words.map(|b| b.word.clone()).collect();
        }
    }

    /// Press this button. How it went comes back through `line`.
    pub fn press(&mut self, which: Which, button: usize, line: Sender<Todo>) {
        let Some(h) = self.held.get_mut(&which).filter(|h| !h.answered) else { return };
        let Some((program, a)) = &h.found else { return };
        let Some(b) = a.buttons.get(button).cloned() else { return };
        let (program, fields) = (program.clone(), a.fields.clone());
        h.answered = true;
        // Its program may have to start first, and nobody else waits for that.
        let work = move || {
            let _ = unsafe { CoInitializeEx(None, COINIT_MULTITHREADED) };
            let went = press(&program, &b.way, &fields).ok().map(|_| !b.stays);
            let _ = line.send(Todo::Pressed(which.0, which.1, went));
        };
        if std::thread::Builder::new().name("press".into()).spawn(work).is_err() {
            self.failed(which);
        }
    }

    /// The press did not get there, so it still waits for an answer.
    pub fn failed(&mut self, which: Which) {
        self.held.entry(which).or_default().answered = false;
    }
}

/// Tell the program of this notification that the person has clicked on it, as Windows does after a click on its own pop-up. So a
/// browser goes to the page that sent it. Nothing happens when the notification is gone, or its program does not want to be told.
pub fn press_notice(id: u32, came: i64) {
    let work = move || {
        let _ = unsafe { CoInitializeEx(None, COINIT_MULTITHREADED) };
        let Some(kept) = ToastStore::open().and_then(|s| s.find(id, came)) else { return };
        if let Some(way) = body(&kept.xml) {
            let _ = press(&kept.program, &way, &answers(&kept.xml).fields);
        }
    };
    // Its program may have to start first, and nobody waits for that.
    let _ = std::thread::Builder::new().name("press".into()).spawn(work);
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::toast_buttons::ToastButton;

    fn notice(id: u32, came: i64) -> Notice {
        Notice { id, came, ..Default::default() }
    }
    fn yes() -> Option<(String, Answers)> {
        let b = ToastButton { word: "Yes".into(), way: Way::Tell("y".into()), stays: false };
        Some(("Nobody.Has.This".into(), Answers { buttons: vec![b], fields: vec![] }))
    }

    #[test]
    fn only_new_ones_are_looked_up_and_only_until_they_are_found() {
        let mut b = Buttons::new(100);
        let mut all = [notice(1, 100), notice(2, 101), notice(3, 102)];
        let mut asked = vec![];
        for turn in 0..5 {
            b.fill(&mut all, 103, &mut |w| {
                asked.push(w.0);
                // The second comes late, the third never.
                (w.0 == 2 && turn == 1).then(yes).flatten()
            });
        }
        assert_eq!(asked, [2, 3, 2, 3, 3]);
        assert_eq!(all.map(|n| n.buttons.len()), [0, 1, 0]);
        // The same number belongs to another one now.
        let mut other = [notice(2, 200)];
        b.fill(&mut other, 201, &mut |_| None);
        assert!(other[0].buttons.is_empty() && b.held.len() == 1);
    }

    #[test]
    fn an_old_one_asks_no_more() {
        let mut b = Buttons::new(0);
        let mut words = |now| {
            // As each look makes them: without buttons.
            let mut all = [notice(1, 5), notice(2, 5 + WAITS / 2)];
            b.fill(&mut all, now, &mut |_| yes());
            all.map(|n| n.buttons.len())
        };
        assert_eq!(words(4 + WAITS), [1, 1]);
        assert_eq!(words(5 + WAITS), [0, 1], "a minute after it came");
        assert_eq!(words(5 + 2 * WAITS), [0, 0]);
        // Also when it is seen for the first time, as after the screen was locked.
        let (mut late, mut all) = (Buttons::new(0), [notice(1, 5)]);
        late.fill(&mut all, 5 + WAITS, &mut |_| yes());
        assert!(all[0].buttons.is_empty());
    }

    #[test]
    fn one_press_answers_and_a_failed_one_does_not() {
        let (mut b, mut all) = (Buttons::new(0), [notice(1, 5)]);
        let (tx, line) = std::sync::mpsc::channel();
        let words = |b: &mut Buttons, all: &mut [Notice]| {
            b.fill(all, 6, &mut |_| yes());
            all[0].buttons.clone()
        };
        assert_eq!(words(&mut b, &mut all), ["Yes"]);
        b.press((1, 6), 0, tx.clone());
        b.press((1, 5), 1, tx.clone());
        assert_eq!(words(&mut b, &mut all), ["Yes"], "there is no such one");
        b.press((1, 5), 0, tx.clone());
        b.press((1, 5), 0, tx);
        assert!(words(&mut b, &mut all).is_empty());
        // Nobody has this name, so nobody could be told.
        assert!(line.recv() == Ok(Todo::Pressed(1, 5, None)) && line.recv().is_err(), "pressed once");
        b.failed((1, 5));
        assert_eq!(words(&mut b, &mut all), ["Yes"]);
    }
}
