//! Whether a key was pressed and let go with nothing in between. It knows about this one press and no other key.

/// Held down, a key repeats many times a second. After a longer silence it is a new press: the news that it came up
/// went to the lock screen, or to another place where nobody hears it.
const SILENCE_MS: u32 = 1500;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Do {
    Nothing,
    /// It went down, and may turn out to be a press of this key alone.
    Ask,
    /// It comes up now, and was alone.
    Answer,
}

#[derive(Debug, Default)]
pub struct Alone {
    /// The key that is down, and when it was last heard.
    down: Option<(u16, u32)>,
    alone: bool,
}

impl Alone {
    /// One of ours. `held` says whether Ctrl, Shift or Alt is down as well. `now` is in milliseconds.
    pub fn ours(&mut self, key: u16, up: bool, now: u32, held: impl Fn() -> bool) -> Do {
        let known = self.down.filter(|d| up || now.wrapping_sub(d.1) < SILENCE_MS);
        if up {
            let was = std::mem::take(&mut self.alone) && known.is_some_and(|d| d.0 == key);
            self.down = None;
            return if was && !held() { Do::Answer } else { Do::Nothing };
        }
        self.down = Some((key, now));
        match known {
            // It repeats.
            Some(d) if d.0 == key => return Do::Nothing,
            // The left one and the right one together.
            Some(_) => self.alone = false,
            None => self.alone = !held(),
        }
        if self.alone { Do::Ask } else { Do::Nothing }
    }

    /// Any other key went down. Which one does not matter.
    pub fn other(&mut self) {
        self.alone = false;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    const L: u16 = 0x5b;
    const R: u16 = 0x5c;
    const FREE: fn() -> bool = || false;

    #[test]
    fn pressed_alone() {
        let mut a = Alone::default();
        for t in [0, 5000] {
            assert_eq!(a.ours(L, false, t, FREE), Do::Ask);
            assert_eq!(a.ours(L, true, t + 60, FREE), Do::Answer);
        }
        // Held for long, it repeats, and Windows opens Start then as well.
        assert_eq!(a.ours(R, false, 9000, FREE), Do::Ask);
        for t in 0..60 {
            assert_eq!(a.ours(R, false, 9500 + t * 33, FREE), Do::Nothing);
        }
        assert_eq!(a.ours(R, true, 12000, FREE), Do::Answer);
    }

    #[test]
    fn with_another_key_it_belongs_to_windows() {
        let mut a = Alone::default();
        a.ours(L, false, 0, FREE);
        a.other();
        assert_eq!(a.ours(L, false, 30, FREE), Do::Nothing, "it repeats");
        assert_eq!(a.ours(L, true, 60, FREE), Do::Nothing);
        // Ctrl was down before, or came down in between.
        assert_eq!(a.ours(L, false, 100, || true), Do::Nothing);
        assert_eq!(a.ours(L, true, 160, FREE), Do::Nothing);
        assert_eq!(a.ours(L, false, 200, FREE), Do::Ask);
        assert_eq!(a.ours(L, true, 260, || true), Do::Nothing);
        // Both Windows keys.
        a.ours(L, false, 300, FREE);
        assert_eq!(a.ours(R, false, 310, FREE), Do::Nothing);
        assert_eq!(a.ours(R, true, 320, FREE), Do::Nothing);
        assert_eq!(a.ours(L, true, 330, FREE), Do::Nothing);
    }

    #[test]
    fn a_release_that_nobody_heard_spoils_nothing() {
        let mut a = Alone::default();
        // Win and L: the keys come up on the lock screen.
        a.ours(L, false, 0, FREE);
        a.other();
        assert_eq!(a.ours(L, false, 60_000, FREE), Do::Ask);
        assert_eq!(a.ours(L, true, 60_050, FREE), Do::Answer);
        assert_eq!(a.ours(L, true, 60_060, FREE), Do::Nothing, "up without down");
        // The clock of Windows starts again at 0 after 49 days.
        a.ours(L, false, u32::MAX - 10, FREE);
        assert_eq!(a.ours(L, true, 40, FREE), Do::Answer);
    }
}
