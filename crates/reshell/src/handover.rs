//! Whoever starts a program wants to use it. Between the click and its first window the panel has closed and the
//! keyboard is back with the program from before, so Windows would leave the new window behind that one. For a short time
//! after a start, the first new window comes to the front instead.
//!
//! It never pulls the person back: as soon as they use another window it is over, and Windows refuses us as well once
//! the last click or key went to another program.
use crate::app::App;
use crate::apps;
use std::time::{Duration, Instant};
use windows::Win32::UI::WindowsAndMessaging::{ASFW_ANY, AllowSetForegroundWindow};

/// Large programs take this long to show themselves. Later the person has begun something else.
const WITHIN: Duration = Duration::from_secs(15);

/// A program was started, and its window is not there yet.
#[derive(Debug, PartialEq)]
pub struct Handover {
    since: Instant,
    /// The windows that may have the keyboard in the meantime: the one in front, and the one that gets it back when
    /// the panel closes.
    meanwhile: Vec<isize>,
}

impl Handover {
    fn runs(&self, now: Instant) -> bool {
        now.duration_since(self.since) < WITHIN
    }

    /// Another window got the keyboard. Whether the wait goes on.
    fn goes_on(&self, focused: Option<isize>, ours: bool) -> bool {
        // No window at all is what Windows says between two of them.
        ours || focused.is_none_or(|w| self.meanwhile.contains(&w))
    }

    /// The window to bring forward, of those that have just appeared.
    // shortcut: any new window counts, also one that another program opens by chance. Compare the processes when that
    // turns out to happen; many programs open their window from another process than the one that was started.
    fn pick(&self, new: &[isize], now: Instant) -> Option<isize> {
        new.first().copied().filter(|_| self.runs(now))
    }
}

impl App {
    /// A program is about to be started for the person.
    pub fn expect_window(&mut self) {
        // One that runs already may come forward by itself, as long as nothing else is clicked.
        let _ = unsafe { AllowSetForegroundWindow(ASFW_ANY) };
        let before = self.desk.typing.before.and_then(apps::belongs_to);
        let meanwhile = before.into_iter().chain(apps::focused()).collect();
        self.handover = Some(Handover { since: Instant::now(), meanwhile });
    }

    /// The person uses another window now, or the program has come forward by itself.
    pub fn handover_focus(&mut self) {
        let (active, ours) = (self.active, apps::ours_in_front());
        self.handover.take_if(|h| !h.goes_on(active, ours));
    }

    /// These windows have just appeared, the topmost first.
    pub fn handover_windows(&mut self, new: &[isize]) {
        let Some(h) = &self.handover else { return };
        let now = Instant::now();
        let first = h.pick(new, now);
        if first.is_some() || !h.runs(now) {
            self.handover = None;
        }
        first.into_iter().for_each(apps::bring);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_first_new_window_comes_forward_for_a_while() {
        let since = Instant::now();
        let h = Handover { since, meanwhile: vec![1] };
        assert_eq!(h.pick(&[], since), None);
        assert_eq!(h.pick(&[7, 8], since + WITHIN / 2), Some(7));
        assert_eq!(h.pick(&[7], since + WITHIN), None);
    }

    #[test]
    fn nobody_is_pulled_back_from_another_window() {
        let h = Handover { since: Instant::now(), meanwhile: vec![1, 2] };
        // The panel closes, the keyboard goes back, and for a moment nobody has it.
        assert!(h.goes_on(Some(9), true) && h.goes_on(Some(2), false) && h.goes_on(None, false));
        assert!(!h.goes_on(Some(3), false));
    }
}
