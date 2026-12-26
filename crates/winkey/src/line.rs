//! The question to the program whether it will answer to this press, and its word. It is asked while the key is
//! down, so normally the word is there long before the key comes up.
use std::sync::{Condvar, Mutex};
use std::time::Duration;

/// Longer than a busy program takes, and well below what Windows gives a hook, which is about 300.
pub const PATIENCE: Duration = Duration::from_millis(100);

#[derive(Default)]
struct Talk {
    /// Presses are numbered, so a late word about an earlier one does not count.
    asked: u32,
    said: Option<bool>,
}

#[derive(Default)]
pub struct Line(Mutex<Talk>, Condvar);

impl Line {
    pub fn ask(&self) -> u32 {
        let mut t = self.0.lock().unwrap_or_else(|e| e.into_inner());
        (t.asked, t.said) = (t.asked.wrapping_add(1), None);
        t.asked
    }
    pub fn say(&self, number: u32, yes: bool) {
        let mut t = self.0.lock().unwrap_or_else(|e| e.into_inner());
        if t.asked == number {
            t.said = Some(yes);
            self.1.notify_all();
        }
    }
    /// Waits for the word, but not for long. No word is a no.
    pub fn agreed(&self) -> bool {
        let t = self.0.lock().unwrap_or_else(|e| e.into_inner());
        let done = self.1.wait_timeout_while(t, PATIENCE, |t| t.said.is_none());
        let t = done.unwrap_or_else(|e| e.into_inner()).0;
        t.said == Some(true)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Instant;

    #[test]
    fn only_a_yes_about_this_press_counts() {
        let l = Line::default();
        let first = l.ask();
        l.say(first, true);
        assert!(l.agreed());
        let second = l.ask();
        l.say(first, true);
        assert!(!l.agreed(), "that was about the one before");
        l.say(second, false);
        assert!(!l.agreed());
    }

    #[test]
    fn a_program_that_hangs_is_not_waited_for() {
        let l = Line::default();
        l.ask();
        let start = Instant::now();
        assert!(!l.agreed());
        let took = start.elapsed();
        assert!(took >= PATIENCE && took < PATIENCE * 2, "{took:?}");
    }

    #[test]
    fn a_word_that_comes_in_time_counts() {
        let l = Line::default();
        let n = l.ask();
        std::thread::scope(|s| {
            s.spawn(|| {
                std::thread::sleep(PATIENCE / 5);
                l.say(n, true);
            });
            assert!(l.agreed());
        });
    }
}
