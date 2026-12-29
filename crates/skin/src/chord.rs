//! Keys that are pressed together in a panel, such as `on.key."ctrl+c"`. Only for a panel that has the keyboard: what counts
//! in all programs is the shortcut of a skin, and not in here.
//!
//! Invariants:
//! - What moves through a panel stays with Reshell: the arrows, Tab, Enter and Escape alone. So every skin can be used with
//!   the keyboard. Space has a trigger of its own.
//! - A key that types something needs Ctrl or Alt, and both together are AltGr, which types as well.

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Chord {
    pub ctrl: bool,
    pub alt: bool,
    pub shift: bool,
    pub key: Key,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Key {
    /// A small letter or a digit.
    Sign(char),
    /// F1 to F12.
    F(u8),
    Enter,
    /// Only with Ctrl.
    Tab,
    Backspace,
    Delete,
    Insert,
    Home,
    End,
    PageUp,
    PageDown,
    Left,
    Right,
    Up,
    Down,
}

const NAMED: [(&str, Key); 13] = [
    ("enter", Key::Enter),
    ("tab", Key::Tab),
    ("backspace", Key::Backspace),
    ("delete", Key::Delete),
    ("insert", Key::Insert),
    ("home", Key::Home),
    ("end", Key::End),
    ("pageup", Key::PageUp),
    ("pagedown", Key::PageDown),
    ("left", Key::Left),
    ("right", Key::Right),
    ("up", Key::Up),
    ("down", Key::Down),
];

const HOW: &str = "Write it as \"ctrl+c\", \"alt+left\", \"f2\" or \"delete\"";

impl Chord {
    /// Such as "ctrl+shift+n", in any order.
    pub fn parse(text: &str) -> Result<Chord, String> {
        let low = text.to_lowercase();
        let mut parts: Vec<&str> = low.split('+').map(str::trim).collect();
        let last = parts.pop().unwrap_or_default();
        if last == "space" {
            return Err("for the Space key there is on.space".into());
        }
        let key = key(last).ok_or_else(|| format!("there is no key \"{last}\" here. {HOW}"))?;
        let mut c = Chord { ctrl: false, alt: false, shift: false, key };
        for p in parts {
            match p {
                "ctrl" => c.ctrl = true,
                "alt" => c.alt = true,
                "shift" => c.shift = true,
                _ => return Err(format!("\"{p}\" is none of ctrl, alt and shift. {HOW}")),
            }
        }
        c.allowed(text).map(|()| c)
    }

    fn allowed(&self, text: &str) -> Result<(), String> {
        use Key::*;
        let arrow = matches!(self.key, Left | Right | Up | Down);
        let moves = arrow || matches!(self.key, Enter | Tab | Home | End | PageUp | PageDown);
        if self.ctrl && self.alt {
            return Err(format!("\"{text}\" types a letter on many keyboards. Use Ctrl or Alt, not both"));
        }
        if self.alt && self.key == F(4) {
            return Err("alt+f4 closes the window, in every program".into());
        }
        if self.alt && self.key == Tab {
            return Err("alt+tab goes to another window, in every program".into());
        }
        if self.alt && self.shift && arrow {
            return Err("alt, shift and an arrow put an entry of a list somewhere else".into());
        }
        if !self.ctrl && !self.alt && (moves || matches!(self.key, Sign(_))) {
            let why = if moves { "moves through the panel" } else { "types something" };
            return Err(format!("\"{text}\" {why}. Add ctrl or alt"));
        }
        Ok(())
    }

    /// Whether a text field needs it while somebody types there.
    pub fn types(&self) -> bool {
        use Key::*;
        match self.key {
            _ if self.alt => false,
            Sign(c) => self.ctrl && !self.shift && "acvxz".contains(c),
            F(_) => false,
            _ => true,
        }
    }
}

fn key(name: &str) -> Option<Key> {
    if let Some(n) = NAMED.iter().find(|n| n.0 == name) {
        return Some(n.1);
    }
    let mut all = name.chars();
    match (all.next()?, all.next()) {
        (c, None) if c.is_ascii_alphanumeric() => Some(Key::Sign(c)),
        ('f', Some(_)) => name[1..].parse().ok().filter(|n| (1..=12).contains(n)).map(Key::F),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn they_are_read_in_any_order() {
        let c = Chord { ctrl: true, alt: false, shift: true, key: Key::Sign('n') };
        assert_eq!((Chord::parse("ctrl+shift+n"), Chord::parse(" Shift + CTRL+N")), (Ok(c), Ok(c)));
        assert_eq!(Chord::parse("f2").unwrap().key, Key::F(2));
        assert_eq!(Chord::parse("alt+left").unwrap().key, Key::Left);
        assert_eq!(Chord::parse("ctrl+shift+tab").unwrap().key, Key::Tab);
        assert!(Chord::parse("delete").is_ok() && Chord::parse("backspace").is_ok());
    }

    #[test]
    fn what_every_panel_needs_cannot_be_taken() {
        for bad in [
            "",
            "c",
            "shift+c",
            "left",
            "shift+down",
            "tab",
            "alt+tab",
            "enter",
            "home",
            "tab",
            "escape",
            "space",
            "win+c",
            "ctrl+",
            "ctrl+alt+c",
            "alt+f4",
            "alt+shift+left",
            "f13",
            "f0",
            "é",
            "ctrl+cc",
        ] {
            assert!(Chord::parse(bad).is_err(), "{bad}");
        }
    }

    #[test]
    fn a_text_field_keeps_what_it_needs() {
        let types = |t| Chord::parse(t).unwrap().types();
        assert!(["ctrl+c", "ctrl+a", "delete", "backspace", "ctrl+left"].into_iter().all(types));
        assert!(!["ctrl+f", "ctrl+shift+c", "alt+left", "f2", "alt+enter"].into_iter().any(types));
    }
}
