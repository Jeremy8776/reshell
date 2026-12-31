//! Keys that are pressed together, as a person can choose them for the shortcut: their name in the settings, how they
//! are shown, and which of them nobody should take away from all other programs.
use windows::Win32::UI::Input::KeyboardAndMouse::*;

/// By the name in the settings, with what the person reads. In the order in which they are written.
const MODS: [(HOT_KEY_MODIFIERS, &str, &str); 4] = [
    (MOD_WIN, "win", "Win"),
    (MOD_CONTROL, "ctrl", "Ctrl"),
    (MOD_ALT, "alt", "Alt"),
    (MOD_SHIFT, "shift", "Shift"),
];

/// Keys without a letter of their own.
const NAMED: [(VIRTUAL_KEY, &str, &str); 14] = [
    (VK_SPACE, "space", "Space"),
    (VK_RETURN, "enter", "Enter"),
    (VK_BACK, "backspace", "Backspace"),
    (VK_INSERT, "insert", "Insert"),
    (VK_DELETE, "delete", "Delete"),
    (VK_HOME, "home", "Home"),
    (VK_END, "end", "End"),
    (VK_PRIOR, "pageup", "Page Up"),
    (VK_NEXT, "pagedown", "Page Down"),
    (VK_LEFT, "left", "Left"),
    (VK_RIGHT, "right", "Right"),
    (VK_UP, "up", "Up"),
    (VK_DOWN, "down", "Down"),
    (VK_PAUSE, "pause", "Pause"),
];

/// How they are shown, for the languages.
#[cfg(test)]
pub const NAMES: [&str; NAMED.len()] = {
    let (mut out, mut i) = ([""; NAMED.len()], 0);
    while i < out.len() {
        out[i] = NAMED[i].2;
        i += 1;
    }
    out
};

const MODIFIERS: [VIRTUAL_KEY; 6] = [VK_SHIFT, VK_CONTROL, VK_MENU, VK_LWIN, VK_RWIN, VK_CAPITAL];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Combo {
    pub mods: HOT_KEY_MODIFIERS,
    pub key: u16,
}

/// The name of a key in the settings. `None`: it cannot be part of a shortcut, such as Escape and Tab, which
/// Windows and every window need.
fn name_of(key: u16) -> Option<String> {
    if let Some(n) = NAMED.iter().find(|n| n.0.0 == key) {
        return Some(n.1.into());
    }
    match key {
        0x30..=0x39 | 0x41..=0x5a => Some((key as u8 as char).to_ascii_lowercase().into()),
        0x60..=0x69 => Some(format!("num{}", key - 0x60)),
        0x70..=0x87 => Some(format!("f{}", key - 0x6f)),
        // The signs. Which one it is depends on the keyboard, so only the number is certain.
        0x6a..=0x6f | 0xba..=0xc0 | 0xdb..=0xdf | 0xe2 => Some(format!("key{key}")),
        _ => None,
    }
}

/// What stands on a key of the keyboard that is in use now.
fn sign(key: u16) -> Option<char> {
    // The highest bit says that it is an accent for the next letter.
    let c = unsafe { MapVirtualKeyW(key as u32, MAPVK_VK_TO_CHAR) } & 0x7fff_ffff;
    char::from_u32(c).filter(|c| !c.is_control() && !c.is_whitespace())
}

impl Combo {
    /// An error says what to press instead.
    pub fn new(mods: HOT_KEY_MODIFIERS, key: u16) -> Result<Combo, String> {
        let it = Combo { mods, key };
        if name_of(key).is_none() {
            return Err("This key cannot be part of a shortcut.".into());
        }
        // Nothing else is on these, so they may stand alone.
        let far = (VK_F13.0..=VK_F24.0).contains(&key);
        if !far && (mods.0 & (MOD_WIN | MOD_CONTROL | MOD_ALT).0) == 0 {
            return Err("Hold Ctrl, Alt or the Windows key as well, such as Ctrl + Alt + K.".into());
        }
        let edits = [VK_A, VK_C, VK_V, VK_X, VK_Z].iter().any(|k| k.0 == key);
        if (mods == MOD_CONTROL && edits) || (mods == MOD_ALT && key == VK_F4.0) {
            return Err(format!("All programs need {} for themselves.", it.show()));
        }
        Ok(it)
    }

    /// Such as "ctrl+alt+k", in any order.
    pub fn parse(text: &str) -> Result<Combo, String> {
        let text = text.to_lowercase();
        let mut parts: Vec<&str> = text.split('+').map(str::trim).collect();
        let last = parts.pop().unwrap_or_default();
        let key = (1..=0xfe).find(|k| name_of(*k).as_deref() == Some(last));
        let key = key.ok_or_else(|| format!("there is no key \"{last}\""))?;
        let mut mods = HOT_KEY_MODIFIERS(0);
        for p in parts {
            let one = MODS.iter().find(|m| m.1 == p);
            mods |= one.ok_or_else(|| format!("\"{p}\" is none of win, ctrl, alt and shift"))?.0;
        }
        Combo::new(mods, key)
    }

    fn held(&self) -> impl Iterator<Item = &'static (HOT_KEY_MODIFIERS, &'static str, &'static str)> {
        let mods = self.mods;
        MODS.iter().filter(move |m| mods.contains(m.0))
    }

    /// As the settings write it.
    pub fn name(&self) -> String {
        let mods = self.held().map(|m| format!("{}+", m.1)).collect::<String>();
        mods + &name_of(self.key).unwrap_or_default()
    }

    /// As the person reads it.
    pub fn show(&self) -> String {
        let mods = self.held().map(|m| format!("{} + ", m.2)).collect::<String>();
        let key = match self.key {
            k if (0x60..=0x69).contains(&k) => format!("Num {}", k - 0x60),
            k => match NAMED.iter().find(|n| n.0.0 == k) {
                Some(n) => n.2.into(),
                None => {
                    let name = name_of(k).unwrap_or_default().to_uppercase();
                    name.strip_prefix("KEY").and_then(|_| sign(k)).map_or(name.clone(), String::from)
                }
            },
        };
        mods + &key
    }
}

/// Ctrl, Alt and the like, which come before the key that counts.
pub fn is_modifier(key: u16) -> bool {
    MODIFIERS.iter().any(|m| m.0 == key)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_key_that_can_be_chosen_comes_back_from_the_settings() {
        let mut seen = std::collections::HashSet::new();
        for key in (1..=0xfe).filter(|k| name_of(*k).is_some()) {
            for mods in [MOD_ALT | MOD_SHIFT, MOD_WIN | MOD_CONTROL | MOD_ALT] {
                let c = Combo::new(mods, key).unwrap();
                assert_eq!(Combo::parse(&c.name()), Ok(c));
                assert!(seen.insert(c.name()) && !c.show().ends_with(' '), "{}", c.name());
            }
        }
    }

    #[test]
    fn they_are_read_in_any_order_and_written_in_one() {
        let of = |t| Combo::parse(t).map(|c| (c.name(), c.show())).unwrap();
        assert_eq!(of(" Alt + CTRL+k"), ("ctrl+alt+k".into(), "Ctrl + Alt + K".into()));
        assert_eq!(of("shift+win+pageup"), ("win+shift+pageup".into(), "Win + Shift + Page Up".into()));
        assert_eq!(of("f13"), ("f13".into(), "F13".into()));
        assert_eq!(of("ctrl+num5").1, "Ctrl + Num 5");
    }

    #[test]
    fn what_all_programs_need_cannot_be_taken() {
        for (text, part) in [
            ("ctrl+c", "need Ctrl + C"),
            ("alt+f4", "need Alt + F4"),
            ("k", "Hold Ctrl"),
            ("shift+k", "Hold Ctrl"),
            ("f5", "Hold Ctrl"),
            ("ctrl+esc", "no key"),
            ("alt+tab", "no key"),
            ("ctrl", "no key"),
            ("hyper+k", "none of"),
            ("", "no key"),
        ] {
            let e = Combo::parse(text).unwrap_err();
            assert!(e.contains(part), "{text}: {e}");
        }
        assert!(Combo::new(MOD_CONTROL, VK_ESCAPE.0).is_err() && Combo::new(MOD_ALT, VK_TAB.0).is_err());
        assert!(Combo::parse("ctrl+shift+c").is_ok());
    }
}
