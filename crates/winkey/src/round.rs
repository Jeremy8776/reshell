//! One round of Alt+Tab: Tab while Alt is held, as often as the person likes, until Alt comes up. It decides which keys
//! are asked about, and knows nothing about windows or panels.

/// What a key that is asked about would do.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Step {
    Next,
    Back,
    /// Esc: the round ends and the person stays where they are.
    Stop,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Key {
    Tab,
    Escape,
    Alt,
    Other,
}

/// What else is held.
#[derive(Clone, Copy, Debug, Default)]
pub struct Held {
    pub alt: bool,
    pub shift: bool,
    /// Ctrl or a Windows key. Together with these, Tab means something else to Windows.
    pub more: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Do {
    /// It is nothing to us.
    Nothing,
    /// Hold it back if the program says yes.
    Ask(Step),
    /// Alt came up, so the round is over. The key itself goes on to Windows.
    Over,
}

#[derive(Debug, Default)]
pub struct Round {
    /// The program has said yes since Alt went down.
    on: bool,
}

impl Round {
    pub fn key(&mut self, key: Key, up: bool, held: Held) -> Do {
        match (key, up) {
            (Key::Alt, true) if std::mem::take(&mut self.on) => Do::Over,
            (Key::Tab, false) if held.alt && !held.more => {
                Do::Ask(if held.shift { Step::Back } else { Step::Next })
            }
            (Key::Escape, false) if self.on && held.alt && !held.more => Do::Ask(Step::Stop),
            _ => Do::Nothing,
        }
    }

    /// The program will do what it was asked about.
    pub fn agreed(&mut self) {
        self.on = true;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const ALT: Held = Held { alt: true, shift: false, more: false };
    const NONE: Held = Held { alt: false, shift: false, more: false };

    #[test]
    fn a_round_from_the_first_tab_to_the_end_of_alt() {
        let mut r = Round::default();
        assert_eq!(r.key(Key::Alt, false, NONE), Do::Nothing);
        assert_eq!(r.key(Key::Tab, false, ALT), Do::Ask(Step::Next));
        r.agreed();
        assert_eq!(r.key(Key::Tab, true, ALT), Do::Nothing, "no release is ever held back");
        assert_eq!(r.key(Key::Tab, false, Held { shift: true, ..ALT }), Do::Ask(Step::Back));
        assert_eq!(r.key(Key::Escape, false, ALT), Do::Ask(Step::Stop));
        assert_eq!(r.key(Key::Alt, true, NONE), Do::Over);
        assert_eq!(r.key(Key::Alt, true, NONE), Do::Nothing, "it is over once");
    }

    #[test]
    fn other_keys_belong_to_windows() {
        let mut r = Round::default();
        for held in [NONE, Held { shift: true, ..NONE }, Held { more: true, ..ALT }] {
            assert_eq!(r.key(Key::Tab, false, held), Do::Nothing, "{held:?}");
        }
        // Alt and Esc is a shortcut of Windows, as long as nothing of ours is open.
        assert_eq!(r.key(Key::Escape, false, ALT), Do::Nothing);
        assert_eq!(r.key(Key::Other, false, ALT), Do::Nothing);
        // The program said no, so there is no round.
        assert_eq!(r.key(Key::Tab, false, ALT), Do::Ask(Step::Next));
        assert_eq!(r.key(Key::Alt, true, NONE), Do::Nothing);
    }
}
