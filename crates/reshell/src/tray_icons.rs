//! The icons of programs beside the clock, for a skin with a list of `tray`. `controls/tray.rs` finds them and passes
//! clicks on, on a thread of its own. What a skin gets to see is a name, a text and a number.
use crate::app::App;
use crate::controls::{Seen, TrayOrder};
use reshell_skin::{Press, Record, TrayIcon, Val};
use smooth_compose::Bitmap;

/// Tells these icons from windows and from installed programs, which have the highest digit.
pub const MARK: u64 = 1 << 62;

pub fn is_tray(id: u64) -> bool {
    id >> 62 == 1
}

#[derive(Default)]
pub struct TrayIcons {
    pub list: Vec<TrayIcon>,
}

impl App {
    /// The icons that are there now.
    pub fn tray_seen(&mut self, seen: Vec<Seen>) {
        self.pictures.retain(|id, _| !is_tray(*id) || seen.iter().any(|s| s.id == *id));
        let mut list = vec![];
        for s in seen {
            if let Some(i) = s.picture {
                let version = self.pictures.get(&s.id).map_or(0, |old| old.0 + 1);
                self.pictures.insert(s.id, (version, Bitmap::new(i.w, i.h, i.bgra)));
            }
            let icon = self.pictures.get(&s.id).map(|p| p.0);
            list.push(TrayIcon { id: s.id, name: s.name, tip: s.tip, icon });
        }
        if list != self.tray_icons.list {
            self.tray_icons.list = list;
            self.look_again(|n| n.tray);
        }
    }

    /// A panel shows them now. With the leave of the person, programs are asked about them once.
    pub fn learn_tray(&mut self) {
        if self.desk.live.skin().asks.tray && self.has_leave() {
            self.hub.tray.send(TrayOrder::Learn);
        }
    }

    /// Pass a click on to the program, if the person allows the skin to.
    pub fn press_icon(&mut self, id: u64, button: Press) {
        // The mouse may be somewhere else after a question.
        let at = crate::hand::cursor();
        if self.desk.live.skin().asks.tray && self.allowed() {
            self.hub.tray.send(TrayOrder::Press { id, button, at });
        }
    }
}

/// What a script gets to know about one.
pub fn entry(t: &TrayIcon) -> Record {
    let text = |t: &str| Val::Text(t.into());
    Record::from([("name".into(), text(&t.name)), ("tip".into(), text(&t.tip))])
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::files::{FILE, is_file};
    use crate::programs::{is_program, is_window};
    use crate::said::{COVER, is_cover};
    use crate::web::is_from_web;

    #[test]
    fn numbers_tell_what_they_are_of() {
        for (id, all) in [
            (0xffff_ffff, [true, false, false, false, false]),
            (MARK | 5, [false, true, false, false, false]),
            (MARK | COVER | 5, [false, true, false, false, false]),
            (1 << 63 | MARK | 5, [false, false, true, false, false]),
            (1 << 63 | 5, [false, false, true, false, false]),
            (COVER | 5, [false, false, false, true, false]),
            (COVER | FILE | 5, [false, false, false, true, false]),
            (FILE | 5, [false, false, false, false, true]),
        ] {
            let is = [is_window(id), is_tray(id), is_program(id), is_cover(id), is_file(id)];
            assert_eq!(is, all, "{id:x}");
            assert!(!is_from_web(id));
        }
        let web = 1 << 59 | 5;
        assert!(is_from_web(web));
        assert!(![is_window, is_tray, is_program, is_cover, is_file].iter().any(|is| is(web)));
    }
}
