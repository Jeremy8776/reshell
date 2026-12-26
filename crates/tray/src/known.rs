//! What programs have said about clicks on their icons, for as long as Reshell runs. It is not written down: after an
//! update a program may want something else.
use crate::wire::{Kind, Told};
use crate::{Found, Key};
use std::time::{Duration, Instant};

/// A program that has kept silent is not asked again before this, unless its icon is clicked.
const AGAIN: Duration = Duration::from_secs(10 * 60);

/// Where a click has to go.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Way {
    pub window: isize,
    pub uid: u32,
    pub message: u32,
    pub version: u32,
}

struct Line {
    /// The file of the program, in small letters.
    program: String,
    key: Key,
    way: Way,
}

#[derive(Default)]
pub struct Known {
    lines: Vec<Line>,
    asked: Vec<(Key, Instant)>,
}

/// Which program a window belongs to, and `None` when it is gone.
type Owner<'a> = &'a dyn Fn(isize) -> Option<String>;

impl Known {
    pub fn hear(&mut self, told: &[Told], owner: Owner) {
        for t in told {
            let at = self.lines.iter().position(|l| l.key == t.key);
            // A program that takes its icon away may be about to bring it back, and also says the message then.
            let old = at.map(|i| self.lines[i].way);
            let Some(message) = t.message.or(old.map(|o| o.message)) else { continue };
            let version = match t.kind {
                Kind::Version => t.version.unwrap_or(0),
                // A new icon begins with the oldest way.
                Kind::Add => 0,
                _ => old.map_or(0, |o| o.version),
            };
            let way = Way { window: t.window, uid: t.uid, message, version };
            match at {
                Some(i) => self.lines[i].way = way,
                None => {
                    let Some(program) = owner(t.window).map(|p| p.to_lowercase()) else { continue };
                    self.lines.push(Line { program, key: t.key, way });
                }
            }
        }
    }

    /// The way to this icon. A program that has made a new window for it still wants the same message.
    pub fn way(&self, f: &Found, owner: Owner) -> Option<Way> {
        let program = f.program.to_lowercase();
        let same = |w: isize| owner(w).is_some_and(|p| p.to_lowercase() == program);
        if let Some(l) =
            self.lines.iter().find(|l| l.key == f.key && l.program == program && same(l.way.window))
        {
            return Some(l.way);
        }
        let Key::Window(window, uid) = f.key else { return None };
        let like = |l: &&Line| l.program == program && l.way.uid == uid && matches!(l.key, Key::Window(..));
        // The latest counts: the first one may be of a window that was about to go.
        self.lines.iter().rev().find(like).map(|l| Way { window, ..l.way })
    }

    /// Whether to ask the program now. `clicked`: the person is waiting for it.
    pub fn may_ask(&mut self, k: Key, clicked: bool) -> bool {
        let now = Instant::now();
        self.asked.retain(|a| now - a.1 < AGAIN);
        let before = self.asked.iter().any(|a| a.0 == k);
        if !before {
            self.asked.push((k, now));
        }
        clicked || !before
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn told(key: Key, kind: Kind, message: Option<u32>, version: Option<u32>) -> Told {
        let window = if let Key::Window(w, _) = key { w } else { 9 };
        Told { key, kind, window, uid: 7, message, tip: None, icon: None, version }
    }
    fn found(key: Key, program: &str) -> Found {
        Found { key, program: program.into(), tip: "".into(), picture: [].into() }
    }
    /// Windows up to 20 belong to a.exe, 20 itself is gone.
    fn owner(w: isize) -> Option<String> {
        (w != 20).then(|| if w < 20 { r"C:\A.exe".into() } else { r"C:\b.exe".into() })
    }

    #[test]
    fn a_program_is_known_after_it_has_spoken() {
        let (mut k, icon) = (Known::default(), Key::Window(3, 7));
        let f = found(icon, r"C:\a.exe");
        k.hear(&[told(icon, Kind::Change, None, None)], &owner);
        assert_eq!(k.way(&f, &owner), None, "it has not said how");
        k.hear(&[told(icon, Kind::Add, Some(50), None), told(icon, Kind::Version, None, Some(4))], &owner);
        k.hear(&[told(icon, Kind::Change, None, None)], &owner);
        assert_eq!(k.way(&f, &owner), Some(Way { window: 3, uid: 7, message: 50, version: 4 }));
        k.hear(&[told(icon, Kind::Add, Some(50), None)], &owner);
        assert_eq!(k.way(&f, &owner).unwrap().version, 0, "a new icon starts again");
    }

    #[test]
    fn a_new_window_of_the_same_program_wants_the_same() {
        let mut k = Known::default();
        k.hear(&[told(Key::Window(3, 7), Kind::Add, Some(50), None)], &owner);
        let way = |key, program| k.way(&found(key, program), &owner);
        assert_eq!(way(Key::Window(4, 7), r"C:\a.exe").map(|w| (w.window, w.message)), Some((4, 50)));
        assert_eq!(way(Key::Window(4, 8), r"C:\a.exe"), None, "another icon");
        assert_eq!(way(Key::Window(21, 7), r"C:\b.exe"), None, "another program");
    }

    #[test]
    fn numbers_of_windows_that_went_to_others_do_not_count() {
        let mut k = Known::default();
        let icon = Key::Guid(1);
        k.hear(&[told(icon, Kind::Add, Some(50), None)], &owner);
        assert!(k.way(&found(icon, r"C:\a.exe"), &owner).is_some());
        assert_eq!(k.way(&found(icon, r"C:\a.exe"), &|_| Some(r"C:\b.exe".into())), None);
        assert_eq!(k.way(&found(icon, r"C:\a.exe"), &|_| None), None);
    }

    #[test]
    fn silent_programs_are_left_alone() {
        let (mut k, icon) = (Known::default(), Key::Guid(1));
        assert!(k.may_ask(icon, false) && !k.may_ask(icon, false) && k.may_ask(icon, true));
    }
}
