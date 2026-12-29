//! The icons of programs beside the clock, for a skin with a list of `tray`. `controls/tray.rs` finds them and passes
//! clicks on, on a thread of its own. What a skin gets to see is a name, a text and a number.
//!
//! Windows has them in no order that anybody chose, so the person can have one of their own. It is kept by the programs, since
//! the numbers are new each time a program starts. An icon that has no place yet comes last.
use crate::app::App;
use crate::controls::{Seen, TrayOrder};
use crate::home;
use crate::programs::{lines, write};
use reshell_skin::{Press, Record, TrayIcon, Val};
use smooth_compose::Bitmap;
use std::collections::HashMap;
use std::path::PathBuf;

/// Beside the settings, one icon on each line.
const NAME: &str = "tray-order.txt";
const MOST: usize = 200;

/// Tells these icons from windows and from installed programs, which have the highest digit.
pub const MARK: u64 = 1 << 62;

pub fn is_tray(id: u64) -> bool {
    id >> 62 == 1
}

pub struct TrayIcons {
    place: PathBuf,
    /// In the order of the person.
    pub list: Vec<TrayIcon>,
    /// What each is called in that order.
    pub names: HashMap<u64, String>,
    /// Empty until something has been moved.
    order: Vec<String>,
}

impl Default for TrayIcons {
    fn default() -> TrayIcons {
        TrayIcons::read(home::folder())
    }
}

/// The program of a name in the order.
fn program(name: &str) -> &str {
    name.split_once(".exe ").map_or(name, |n| n.0)
}

impl TrayIcons {
    fn read(place: PathBuf) -> TrayIcons {
        let order = lines(&place.join(NAME), MOST);
        TrayIcons { place, list: vec![], names: HashMap::new(), order }
    }

    /// Where this one belongs. One with another number than before goes to where its program was.
    fn rank(&self, id: u64) -> usize {
        let Some(name) = self.names.get(&id) else { return usize::MAX };
        let at = |f: &dyn Fn(&String) -> bool| self.order.iter().position(f);
        at(&|o| o == name).or_else(|| at(&|o| program(o) == program(name))).unwrap_or(usize::MAX)
    }

    fn sort(&mut self) {
        let mut list = std::mem::take(&mut self.list);
        list.sort_by_cached_key(|t| self.rank(t.id));
        self.list = list;
    }

    /// `whose` has the names for the list, in the same order. Two that are called the same are counted.
    fn take(&mut self, list: Vec<TrayIcon>, whose: Vec<String>) {
        let mut seen: HashMap<String, u32> = HashMap::new();
        let one = |(t, w): (&TrayIcon, String)| {
            let n = seen.entry(w.clone()).or_insert(0);
            *n += 1;
            (t.id, if *n == 1 { w } else { format!("{w} #{n}") })
        };
        self.names = list.iter().zip(whose).map(one).collect();
        self.list = list;
        self.sort();
    }

    /// The icons that are there, as they stand, and between them those that are not. Of a program that is there, only what it
    /// has now is kept, or the file would grow with every number that it makes up.
    pub fn whole_order(&self) -> Vec<String> {
        let mut out: Vec<String> = self.list.iter().filter_map(|t| self.names.get(&t.id).cloned()).collect();
        let there: Vec<String> = out.iter().map(|n| program(n).to_string()).collect();
        let mut before: Option<&String> = None;
        for o in &self.order {
            if !out.contains(o) && !there.iter().any(|t| t == program(o)) {
                let at = before.and_then(|b| out.iter().position(|n| n == b)).map_or(0, |i| i + 1);
                out.insert(at, o.clone());
            }
            if out.contains(o) {
                before = Some(o);
            }
        }
        out.truncate(MOST);
        out
    }

    pub fn put_in_order(&mut self, order: Vec<String>) {
        self.order = order;
        self.sort();
    }

    pub fn keep(&self) -> Result<(), String> {
        write(&self.place, NAME, &self.order)
    }
}

impl App {
    /// The icons that are there now.
    pub fn tray_seen(&mut self, seen: Vec<Seen>) {
        self.pictures.retain(|id, _| !is_tray(*id) || seen.iter().any(|s| s.id == *id));
        let (mut list, mut whose) = (vec![], vec![]);
        for s in seen {
            whose.push(s.whose);
            if let Some(i) = s.picture {
                let version = self.pictures.get(&s.id).map_or(0, |old| old.0 + 1);
                self.pictures.insert(s.id, (version, Bitmap::new(i.w, i.h, i.bgra)));
            }
            let icon = self.pictures.get(&s.id).map(|p| p.0);
            list.push(TrayIcon { id: s.id, name: s.name, tip: s.tip, icon });
        }
        let old = std::mem::take(&mut self.tray_icons.list);
        self.tray_icons.take(list, whose);
        if self.tray_icons.list != old {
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
        // After a question the mouse is somewhere else.
        let at = self.leave.then.cursor.unwrap_or_else(crate::hand::cursor);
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

    /// Numbers change with every start, names do not.
    fn see(t: &mut TrayIcons, from: u64, whose: &[&str]) -> String {
        let icon = |i: usize| TrayIcon {
            id: from + i as u64,
            name: whose[i].into(),
            tip: String::new(),
            icon: None,
        };
        t.take((0..whose.len()).map(icon).collect(), whose.iter().map(|w| w.to_string()).collect());
        t.list.iter().map(|t| &t.name[..1]).collect()
    }

    #[test]
    fn the_order_of_the_person_is_kept() {
        let place = std::env::temp_dir().join(format!("reshell-tray-order-{}", std::process::id()));
        let mut t = TrayIcons::read(place.clone());
        assert_eq!(see(&mut t, 1, &["a.exe 1", "b.exe 1", "c.exe 1", "d.exe 1"]), "abcd");
        let mut all = t.whole_order();
        assert!(crate::order::shift(&mut all, "d.exe 1", "b.exe 1"));
        t.put_in_order(all);
        t.keep().unwrap();
        // Another day. One has another number, one is not there, and one is new.
        let mut t = TrayIcons::read(place.clone());
        assert_eq!(see(&mut t, 50, &["n.exe 1", "a.exe 1", "b.exe 7", "d.exe 1"]), "adbn");
        assert_eq!(t.whole_order(), ["a.exe 1", "d.exe 1", "c.exe 1", "b.exe 7", "n.exe 1"]);
        // It is back where it was before something else was moved.
        let all = t.whole_order();
        t.put_in_order(all);
        assert_eq!(see(&mut t, 90, &["c.exe 1", "b.exe 7", "a.exe 1"]), "acb");
        std::fs::remove_dir_all(place).unwrap();
    }

    #[test]
    fn two_with_the_same_name_can_change_places() {
        let mut t = TrayIcons::read(std::env::temp_dir().join("reshell-no-such-folder"));
        see(&mut t, 1, &["a.exe 1", "a.exe 1"]);
        let mut all = t.whole_order();
        assert_eq!(all, ["a.exe 1", "a.exe 1 #2"]);
        crate::order::shift(&mut all, "a.exe 1 #2", "a.exe 1");
        t.put_in_order(all);
        assert_eq!(t.list.iter().map(|t| t.id).collect::<Vec<_>>(), [2, 1]);
    }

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
