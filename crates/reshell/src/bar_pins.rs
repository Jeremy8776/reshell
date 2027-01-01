//! What the person has pinned to the bar, for all skins together, and how many new notifications the windows and the pinned programs
//! have. The Start menu has pinned programs of its own, in `programs.rs`.
//!
//! Invariants:
//! - A program that is gone stays in the file, so it is back on the bar after it has been installed again.
//! - Each notification counts once: at the first window of its program, or at the pinned program when that has no window.
//! - Only those count that came since the program was last in front (`unread.rs`).
//! - The numbers go only to a skin that the person allows to see notifications.
use crate::app::App;
use crate::apps;
use crate::desk::Desk;
use crate::explorer::entry::{FILES, WINDOWS};
use crate::file_icons::Whose;
use crate::home;
use crate::menu;
use crate::owners::{self, Owner};
use crate::programs::{Installed, is_program, lines, write};
use crate::unread::Unread;
use reshell_skin::{NO_NOTICES, Pin};
use reshell_sources::clock;
use std::collections::{BTreeMap, HashMap};
use std::path::PathBuf;

/// Beside the settings, one program on each line.
const NAME: &str = "pinned-bar.txt";
const MOST: usize = 40;

pub struct BarPins {
    place: PathBuf,
    /// What Windows calls them, in the order of the bar, or the file of one that is not in the Start menu.
    pub ids: Vec<String>,
    /// What the skins see of them.
    pub pins: Vec<Pin>,
    notices: BTreeMap<u64, u32>,
    pub owners: HashMap<isize, Owner>,
    pub unread: Unread,
    /// Folders open in our window, so it is one of the windows of a pinned Explorer.
    pub stands_in: bool,
}

impl Default for BarPins {
    fn default() -> BarPins {
        BarPins::read(home::folder())
    }
}

/// Everything there is about one window.
struct Its<'a> {
    window: u64,
    owner: &'a Owner,
    /// Its program, by what Windows calls it, or else by its file.
    id: Option<&'a str>,
}

impl<'a> Its<'a> {
    fn new(window: isize, owner: &'a Owner, all: &'a [Installed]) -> Its<'a> {
        let id = owner.program(all).map(|p| p.id.as_str()).or(owner.file.as_deref());
        Its { window: window as u64, owner, id }
    }

    /// Whether it belongs to the program that Windows calls this.
    fn of(&self, program: &str) -> bool {
        self.owner.is(program) || self.id.is_some_and(|i| i.eq_ignore_ascii_case(program))
    }
}

/// Whether a window with this owner belongs to the program that Windows calls this, or that is this file. It can have come into
/// the Start menu since it was written down by its file.
pub fn belongs(owner: &Owner, program: &str, all: &[Installed]) -> bool {
    let its_file = || owner.file.as_ref().is_some_and(|f| f.eq_ignore_ascii_case(program));
    Its::new(0, owner, all).of(program) || its_file()
}

impl BarPins {
    fn read(place: PathBuf) -> BarPins {
        let ids = lines(&place.join(NAME), MOST);
        let unread = Unread::new(clock());
        BarPins {
            place,
            ids,
            pins: vec![],
            notices: BTreeMap::new(),
            owners: HashMap::new(),
            unread,
            stands_in: false,
        }
    }

    /// Pin this one after the others, or take it off again.
    fn pin(&mut self, id: &str) -> Result<(), String> {
        let mut new = self.ids.clone();
        new.retain(|i| i != id);
        if new.len() == self.ids.len() {
            if new.len() >= MOST {
                return Err(format!("There is room for {MOST} programs on the bar"));
            }
            new.push(id.into());
        }
        write(&self.place, NAME, &new)?;
        self.ids = new;
        Ok(())
    }

    /// Write down the order that they are in now.
    pub fn keep(&self) -> Result<(), String> {
        write(&self.place, NAME, &self.ids)
    }

    /// One that is pinned and not in the Start menu.
    pub fn loose(&self, number: u64) -> Option<Installed> {
        let mut its = self.ids.iter().filter(|i| owners::is_file(i)).map(|i| loose(i));
        its.find(|p| p.number() == number)
    }

    fn windows<'a>(&'a self, windows: &[isize], all: &'a [Installed]) -> Vec<Its<'a>> {
        windows.iter().filter_map(|w| Some(Its::new(*w, self.owners.get(w)?, all))).collect()
    }

    /// The first of these windows that belongs to this program.
    fn first_of(&self, program: &str, windows: &[isize], all: &[Installed]) -> Option<isize> {
        self.windows(windows, all).iter().find(|w| w.of(program)).map(|w| w.window as isize)
    }

    /// The program of this window is in front, or was until now. Windows can have two names for it.
    fn see(&mut self, window: isize, all: &[Installed], now: i64) {
        let names: Vec<String> = {
            let its = self.windows(&[window], all);
            its.iter().flat_map(|w| [w.id, w.owner.id.as_deref()]).flatten().map(String::from).collect()
        };
        names.iter().for_each(|n| self.unread.see(n, now));
    }

    /// What it all comes to. `notices` has the program of each notification.
    fn sum(
        &self,
        windows: &[isize],
        all: &[Installed],
        notices: &[&str],
        icon: &dyn Fn(u64) -> Option<u32>,
    ) -> (Vec<Pin>, BTreeMap<u64, u32>) {
        let its = self.windows(windows, all);
        let one = |id: &String| {
            let p = all.iter().find(|p| p.id == *id).cloned();
            let p = p.or_else(|| owners::is_file(id).then(|| loose(id)))?;
            // Unless our window has a button of its own.
            let both = self.stands_in && id == WINDOWS && self.ids.iter().all(|i| i != FILES);
            let mine =
                |w: &&Its| w.id.is_some_and(|i| i.eq_ignore_ascii_case(id)) || both && w.owner.is(FILES);
            let windows = its.iter().filter(mine).map(|w| w.window).collect();
            Some(Pin { id: p.number(), icon: icon(p.number()), name: p.name, windows })
        };
        let pins: Vec<Pin> = self.ids.iter().filter_map(one).collect();
        let mut count = BTreeMap::new();
        for n in notices.iter().filter(|n| !n.is_empty()) {
            // The first in the order of the bar, where the pinned ones come first.
            let is = |w: &&Its| w.of(n);
            let of_pin = |p: &&Pin| all.iter().any(|a| a.number() == p.id && a.id.eq_ignore_ascii_case(n));
            let pinned = pins.iter().find(of_pin).map(|p| p.windows.first().copied().unwrap_or(p.id));
            if let Some(at) = pinned.or_else(|| its.iter().find(is).map(|w| w.window)) {
                *count.entry(at).or_insert(0) += 1;
            }
        }
        (pins, count)
    }

    /// For the world of this skin.
    pub fn notices(&self, d: &Desk) -> &BTreeMap<u64, u32> {
        if d.live.skin().asks.notifications && d.leave == Some(true) { &self.notices } else { &NO_NOTICES }
    }
}

fn loose(id: &str) -> Installed {
    Installed { name: owners::file_name(id).into(), id: id.into(), file: id.into() }
}

impl App {
    /// Windows, programs, icons or notifications are different now.
    pub fn look_at_pins(&mut self) {
        self.see_program();
        let windows: Vec<isize> = self.windows.iter().map(|w| w.window.id).collect();
        self.bar.owners.retain(|w, _| windows.contains(w));
        let cards = self.hub.sources.cards();
        let notices: Vec<&str> = cards
            .filter_map(|c| match (&c.whose, c.notice) {
                (Whose::Program(id), Some((_, came))) if self.bar.unread.is_new(id, came) => {
                    Some(id.as_str())
                }
                _ => None,
            })
            .collect();
        let icon = |id: u64| self.pictures.get(&id).map(|p| p.0);
        let (pins, notices) = self.bar.sum(&windows, &self.programs.all, &notices, &icon);
        if pins != self.bar.pins {
            self.bar.pins = pins;
            self.look_again(|n| n.apps);
        }
        if notices != self.bar.notices {
            self.bar.notices = notices;
            self.look_again(|n| n.notices);
        }
        self.tell_questions();
        self.windows_for_layout();
    }

    /// The person is at the program of the window in front.
    pub fn see_program(&mut self) {
        if let Some(w) = self.active {
            self.bar.see(w, &self.programs.all, clock());
        }
    }

    /// What a window says about its program has come.
    pub fn window_owner(&mut self, window: isize, owner: Owner) {
        let known = self.windows.iter().any(|w| w.window.id == window);
        if known && self.bar.owners.get(&window) != Some(&owner) {
            self.bar.owners.insert(window, owner);
            self.look_at_pins();
        }
    }

    /// The window of this program that was used last, also one that is minimised. When it has none here, one on another desktop
    /// of Windows.
    pub fn window_of(&self, program: &str) -> Option<isize> {
        let mut known: Vec<(u64, isize)> = self.windows.iter().map(|w| (w.used, w.window.id)).collect();
        known.sort_by_key(|w| std::cmp::Reverse(w.0));
        let known: Vec<isize> = known.into_iter().map(|w| w.1).collect();
        let all = &self.programs.all;
        self.bar.first_of(program, &known, all).or_else(|| {
            let its = |w: &isize| Its::new(*w, &owners::read(*w), all).of(program);
            apps::elsewhere().into_iter().filter(|w| !self.folders.holds(*w)).find(its)
        })
    }

    /// An installed program or one that is pinned to the bar, by its number.
    pub fn program(&self, number: u64) -> Option<Installed> {
        let known = self.programs.all.iter().find(|p| p.number() == number).cloned();
        known.or_else(|| self.bar.loose(number))
    }

    /// Pin the program of this window or with this number to the bar, or take it off again. Only a click of the person gets here.
    pub fn pin_to_bar(&mut self, id: u64) {
        let program = if is_program(id) {
            self.program(id).map(|p| p.id)
        } else {
            let its = self.bar.windows(&[id as isize], &self.programs.all);
            its.first().and_then(|w| w.id).map(String::from)
        };
        let done = match program {
            Some(p) => self.bar.pin(&p),
            None => {
                Err("Windows does not say which program this window belongs to, so it cannot be pinned"
                    .into())
            }
        };
        if let Err(e) = done {
            menu::tell(self.control.0, &e);
        }
        self.look_at_pins();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn all() -> Vec<Installed> {
        let p = |name: &str, id: &str, file: &str| Installed {
            name: name.into(),
            id: id.into(),
            file: file.into(),
        };
        vec![p("Mail", "Post.Mail!App", ""), p("Maps", "Maps", r"C:\maps.exe")]
    }
    fn owner(id: Option<&str>, file: &str) -> Owner {
        Owner { id: id.map(String::from), file: Some(file.into()) }
    }
    fn place(name: &str) -> PathBuf {
        std::env::temp_dir().join(format!("reshell-{name}-{}", std::process::id()))
    }

    #[test]
    fn a_program_is_known_by_its_file_as_well() {
        let file = r"C:\T\tool.exe";
        let listed = [Installed { name: "Tool".into(), id: "{1}\\tool.exe".into(), file: file.into() }];
        let owner = Owner { id: None, file: Some(file.to_uppercase()) };
        assert!(belongs(&owner, file, &listed) && belongs(&owner, file, &[]));
        assert!(belongs(&owner, &listed[0].id, &listed) && !belongs(&owner, r"C:\T\other.exe", &listed));
    }

    #[test]
    fn pinned_programs_have_their_windows() {
        let mut b = BarPins::read(place("bar-pins"));
        let tool = r"D:\Tools\Tiny.exe";
        for p in ["Maps", "Gone", tool, "Post.Mail!App"] {
            b.pin(p).unwrap();
        }
        b.owners = HashMap::from([
            (1, owner(None, r"c:\MAPS.exe")),
            (2, owner(Some("Post.Mail!App"), r"C:\mail.exe")),
            (3, owner(None, tool)),
            (4, owner(None, r"C:\maps.exe")),
            (5, owner(None, r"C:\other.exe")),
        ]);
        let (pins, _) = b.sum(&[5, 4, 3, 2, 1], &all(), &[], &|_| None);
        let seen: Vec<(&str, &[u64])> = pins.iter().map(|p| (&p.name[..], &p.windows[..])).collect();
        // The order is that of the windows. The one that is gone is not there, but stays in the file.
        assert_eq!(seen, [("Maps", &[4, 1][..]), ("Tiny", &[3]), ("Mail", &[2])]);
        assert_eq!(b.loose(pins[1].id).unwrap().id, tool);
        b.pin("Maps").unwrap();
        assert_eq!(BarPins::read(b.place.clone()).ids, ["Gone", tool, "Post.Mail!App"]);
        std::fs::remove_dir_all(&b.place).unwrap();
    }

    #[test]
    fn a_notification_finds_the_window_of_its_program() {
        let mut b = BarPins::read(place("bar-first"));
        b.owners = HashMap::from([
            (1, owner(None, r"C:\other.exe")),
            (2, owner(None, r"c:\MAPS.exe")),
            (3, owner(Some("maps"), r"C:\maps.exe")),
            (4, owner(Some("Post.Mail!App"), r"C:\mail.exe")),
        ]);
        // The first in the order that it gets, by its name or by its file.
        assert_eq!(b.first_of("Maps", &[1, 2, 3, 4], &all()), Some(2));
        assert_eq!(b.first_of("Maps", &[4, 3, 2], &all()), Some(3));
        assert_eq!(b.first_of("post.mail!app", &[1, 2, 3, 4], &[]), Some(4), "without the list of programs");
        assert_eq!(b.first_of("Gone", &[1, 2, 3, 4, 5], &all()), None);
    }

    #[test]
    fn our_window_belongs_to_explorer_while_folders_open_in_it() {
        let mut b = BarPins::read(place("bar-ours"));
        let p = |id: &str| Installed { name: id.into(), id: id.into(), file: String::new() };
        let all = [p(WINDOWS), p(FILES)];
        b.owners = HashMap::from([(1, owner(Some(FILES), "r")), (2, owner(Some(WINDOWS), "e"))]);
        b.ids = vec![WINDOWS.into()];
        let its = |b: &BarPins| {
            b.sum(&[1, 2], &all, &[], &|_| None).0.iter().map(|p| p.windows.clone()).collect::<Vec<_>>()
        };
        assert_eq!(its(&b), [vec![2]]);
        b.stands_in = true;
        assert_eq!(its(&b), [vec![1, 2]]);
        b.ids.push(FILES.into());
        assert_eq!(its(&b), [vec![2], vec![1]]);
    }

    #[test]
    fn each_notification_counts_once() {
        let mut b = BarPins::read(place("bar-notices"));
        b.owners = HashMap::from([
            (1, owner(Some("Post.Mail!App"), r"C:\mail.exe")),
            (2, owner(Some("Post.Mail!App"), r"C:\mail.exe")),
            (3, owner(Some("Chat"), r"C:\chat.exe")),
        ]);
        let said = ["Post.Mail!App", "", "post.mail!app", "Chat", "Maps", "Unknown"];
        let count = |b: &BarPins, w: &[isize]| b.sum(w, &all(), &said, &|_| None);
        // Maps has neither a window nor a pin.
        assert_eq!(count(&b, &[1, 2, 3]).1, BTreeMap::from([(1, 2), (3, 1)]));
        b.ids = vec!["Maps".into(), "Post.Mail!App".into()];
        let (pins, n) = count(&b, &[2, 1, 3]);
        assert_eq!(n, BTreeMap::from([(2, 2), (3, 1), (pins[0].id, 1)]));
        let (pins, n) = count(&b, &[3]);
        assert_eq!(n, BTreeMap::from([(3, 1), (pins[0].id, 1), (pins[1].id, 2)]));
    }

    #[test]
    fn a_program_in_front_has_seen_its_notifications() {
        let mut b = BarPins::read(place("bar-seen"));
        b.unread = Unread::new(100);
        b.owners = HashMap::from([
            (1, owner(None, r"c:\MAPS.exe")),
            (2, owner(Some("Chat"), r"C:\chat.exe")),
            (3, owner(None, r"C:\other.exe")),
        ]);
        b.see(1, &all(), 200);
        b.see(3, &all(), 200);
        // A window that is not known yet belongs to no program.
        b.see(9, &all(), 200);
        assert!(!b.unread.is_new("Maps", 150) && b.unread.is_new("Maps", 250));
        assert!(b.unread.is_new("Chat", 150));
        b.see(2, &all(), 200);
        assert!(!b.unread.is_new("chat", 150));
    }
}
