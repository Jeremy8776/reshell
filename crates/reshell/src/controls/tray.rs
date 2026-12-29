//! The icons of programs beside the clock: which there are, and passing clicks on. How that is done, and why like
//! that, is in the crate `reshell-tray`.
//!
//! Looking only reads. Asking programs how they want their clicks takes a stand-in for the taskbar of about a second,
//! so that is done only with the leave of the person, and once for each icon.
use crate::events::{Event, Image, post};
use crate::tray_icons::MARK;
use crate::window::TRAY_NEWS;
use crate::{icons, paint};
use reshell_skin::Press;
use reshell_tray::*;
use std::collections::HashMap;
use std::hash::{DefaultHasher, Hash, Hasher};
use std::rc::Rc;
use std::sync::mpsc::{Receiver, RecvTimeoutError, Sender};
use std::time::{Duration, Instant};
use windows::Win32::Storage::EnhancedStorage::PKEY_FileDescription;
use windows::Win32::System::Com::*;
use windows::Win32::UI::Input::KeyboardAndMouse::GetDoubleClickTime;
use windows::Win32::UI::Shell::*;
use windows::core::HSTRING;

/// Windows does not say when an icon comes or goes, so somebody has to look while a panel shows them.
const EVERY: Duration = Duration::from_secs(1);
/// Each so many looks, windows that had no icon so far are looked at again.
const ALL: u32 = 5;
/// For programs to answer.
const LISTEN: Duration = Duration::from_millis(1000);
/// For programs that take their icon away to put it back.
const SETTLE: Duration = Duration::from_millis(400);
/// Icons that are gone and still remembered.
const MOST_GONE: usize = 50;

pub enum Todo {
    Watch(bool),
    /// The person lets a skin pass clicks on, so find out how.
    Learn,
    /// A click on the icon with this number, with the mouse at this place.
    Press {
        id: u64,
        button: Press,
        at: (i32, i32),
    },
}

/// One icon.
#[derive(Debug, PartialEq, Eq)]
pub struct Seen {
    pub id: u64,
    /// Its program and a number of its choice, which stay the same when the program starts again.
    pub whose: String,
    pub name: String,
    pub tip: String,
    /// Only when there is a new one.
    pub picture: Option<Image>,
}

/// What is remembered about an icon, also for when it comes back.
#[derive(Default)]
struct Card {
    tip: Option<String>,
    picture: Option<Image>,
    /// The skins do not have this picture yet.
    fresh: bool,
}

impl Card {
    fn picture(&mut self, i: Image) {
        if self.picture.as_ref() != Some(&i) {
            self.picture = Some(i);
            self.fresh = true;
        }
    }
    fn news(&mut self) -> Option<Image> {
        std::mem::take(&mut self.fresh).then(|| self.picture.clone()).flatten()
    }
}

#[derive(Default)]
struct Tray {
    finder: Finder,
    known: Known,
    now: Vec<Found>,
    cards: HashMap<Key, Card>,
    /// What programs call themselves, by their file.
    names: HashMap<Rc<str>, String>,
    looks: u32,
    /// The person lets us ask programs.
    leave: bool,
    last: Option<(Key, Instant)>,
}

pub fn work(line: Receiver<Todo>, _: Sender<Todo>) {
    let _ = unsafe { CoInitializeEx(None, COINIT_APARTMENTTHREADED | COINIT_DISABLE_OLE1DDE) };
    let (mut tray, mut watching) = (Tray::default(), false);
    loop {
        let next = match watching {
            true => line.recv_timeout(EVERY),
            false => line.recv().map_err(|_| RecvTimeoutError::Disconnected),
        };
        match next {
            Ok(Todo::Watch(on)) => {
                watching = on;
                tray.leave &= on;
                if on {
                    tray.look(true);
                }
            }
            Ok(Todo::Learn) => {
                tray.leave = true;
                tray.look(true);
            }
            Ok(Todo::Press { id, button, at }) => tray.press(id, button, at),
            Err(RecvTimeoutError::Timeout) => tray.look(false),
            Err(RecvTimeoutError::Disconnected) => return,
        }
    }
}

fn number(k: Key) -> u64 {
    let mut h = DefaultHasher::new();
    k.hash(&mut h);
    h.finish() >> 2 | MARK
}

/// The folder of a program can have its version in it, so only the name of the file counts.
fn whose(k: Key, program: &str) -> String {
    let file = program.rsplit('\\').next().unwrap_or_default().to_lowercase();
    match k {
        Key::Window(_, uid) => format!("{file} {uid}"),
        Key::Guid(id) => format!("{file} {id:x}"),
    }
}

/// Our own icon. We know how it wants its clicks.
fn ours(f: &Found) -> Option<Way> {
    let Key::Window(window, uid) = f.key else { return None };
    let me = crate::window::is_control(window);
    me.then_some(Way { window, uid, message: TRAY_NEWS, version: 0 })
}

/// The first line of what a program says, or else its name.
fn name_of(tip: &str, program: &str) -> String {
    let first = tip.lines().map(str::trim).find(|l| !l.is_empty());
    first.unwrap_or(program).to_string()
}

impl Tray {
    fn look(&mut self, all: bool) {
        self.looks += 1;
        self.now = self.finder.look(all || self.looks.is_multiple_of(ALL));
        self.tell();
        if self.leave {
            let new: Vec<Key> = now_unknown(&self.now, &self.known);
            let ask: Vec<Key> = new.into_iter().filter(|k| self.known.may_ask(*k, false)).collect();
            if !ask.is_empty() {
                self.ask(ask);
            }
        }
    }

    /// Let these say again what they told Windows.
    fn ask(&mut self, wanted: Vec<Key>) {
        let of = self.now.iter().filter(|f| wanted.contains(&f.key));
        let mut windows: Vec<isize> = of.flat_map(windows_of).collect();
        windows.sort_unstable();
        windows.dedup();
        let told = listen(&windows, wanted, LISTEN);
        self.known.hear(&told, &program_of);
        // Others may have spoken as well. Some have a new window for their icon by now, and some take theirs away and
        // are about to bring it back.
        let before = std::mem::replace(&mut self.now, self.finder.look(true)).len();
        if self.now.len() < before {
            std::thread::sleep(SETTLE);
            self.now = self.finder.look(true);
        }
        for t in told {
            let card = self.cards.entry(t.key).or_default();
            if t.tip.as_ref().is_some_and(|t| !t.trim().is_empty()) {
                card.tip = t.tip;
            }
            if let Some(i) = t.icon.and_then(|i| icons::from_icon(i.handle())) {
                card.picture(i);
            }
        }
        self.tell();
    }

    fn tell(&mut self) {
        let mut out = vec![];
        let now = &self.now;
        let gone = |k: &Key| !now.iter().any(|f| f.key == *k);
        if self.cards.len() > now.len() + MOST_GONE {
            self.cards.retain(|k, _| !gone(k));
        }
        // The skins forget the picture of an icon that is gone.
        self.cards.iter_mut().filter(|c| gone(c.0)).for_each(|c| c.1.fresh = true);
        for f in &self.now {
            let program = self.names.entry(f.program.clone()).or_insert_with(|| described(&f.program));
            let card = self.cards.entry(f.key).or_default();
            if card.picture.is_none()
                && let Some(i) = paint::picture_in(&f.picture, paint::MOST_PIXELS)
            {
                card.picture(i);
            }
            // What Windows has written down is from the first time, and may say something old. So it comes last.
            let tip = card.tip.clone().unwrap_or_else(|| program.clone());
            let tip = if tip.is_empty() { f.tip.to_string() } else { tip };
            let name = name_of(&tip, program);
            out.push(Seen {
                id: number(f.key),
                whose: whose(f.key, &f.program),
                name,
                tip,
                picture: card.news(),
            });
        }
        post(Event::Tray(out));
    }

    fn press(&mut self, id: u64, button: Press, at: (i32, i32)) {
        let Some(f) = self.now.iter().find(|f| number(f.key) == id).cloned() else { return };
        let click = self.click(f.key, button, Instant::now());
        let known = |t: &Tray| ours(&f).or_else(|| t.known.way(&f, &program_of));
        let way = known(self).or_else(|| {
            self.known.may_ask(f.key, true).then(|| self.ask(vec![f.key]));
            known(self)
        });
        if let Some(w) = way {
            press(click, w.window, w.message, w.uid, w.version, at);
        }
    }

    /// A second click soon after the first makes a double click of it.
    fn click(&mut self, k: Key, button: Press, now: Instant) -> Click {
        if button == Press::Right {
            self.last = None;
            return Click::Right;
        }
        let within = Duration::from_millis(unsafe { GetDoubleClickTime() } as u64);
        let second = self.last.take().is_some_and(|(l, t)| l == k && now - t <= within);
        if !second {
            self.last = Some((k, now));
        }
        if second { Click::Double } else { Click::Left }
    }
}

fn now_unknown(now: &[Found], known: &Known) -> Vec<Key> {
    let unknown = |f: &&Found| ours(f).is_none() && known.way(f, &program_of).is_none();
    now.iter().filter(unknown).map(|f| f.key).collect()
}

/// What a program calls itself, or else the name of its file.
fn described(program: &str) -> String {
    let file = program.rsplit('\\').next().unwrap_or_default();
    let file = file.rsplit_once('.').map_or(file, |f| f.0);
    let text = unsafe {
        SHCreateItemFromParsingName::<_, _, IShellItem2>(&HSTRING::from(program), None)
            .and_then(|i| i.GetString(&PKEY_FileDescription))
            .map(|t| {
                let out = t.to_string().unwrap_or_default();
                CoTaskMemFree(Some(t.0 as _));
                out
            })
    };
    text.ok().filter(|t| !t.trim().is_empty()).unwrap_or_else(|| file.into())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_icon_is_known_again() {
        let (a, b) = (r"C:\Chat\app-1.2\Chat.exe", r"C:\Chat\app-1.3\chat.exe");
        assert_eq!(whose(Key::Window(5, 2), a), "chat.exe 2");
        assert_eq!(whose(Key::Window(5, 2), a), whose(Key::Window(9, 2), b));
        assert_eq!(whose(Key::Guid(255), a), "chat.exe ff");
    }

    #[test]
    fn two_quick_clicks_are_a_double_click() {
        let (mut t, a, b) = (Tray::default(), Key::Guid(1), Key::Guid(2));
        let now = Instant::now();
        let soon = now + Duration::from_millis(50);
        assert_eq!(t.click(a, Press::Left, now), Click::Left);
        assert_eq!(t.click(a, Press::Left, soon), Click::Double);
        assert_eq!(t.click(a, Press::Left, soon), Click::Left, "the third begins again");
        assert_eq!(t.click(b, Press::Left, soon), Click::Left, "another icon");
        assert_eq!(t.click(b, Press::Right, soon), Click::Right);
        assert_eq!(t.click(b, Press::Left, soon), Click::Left);
        assert_eq!(t.click(b, Press::Left, soon + Duration::from_secs(60)), Click::Left);
    }

    #[test]
    fn the_first_line_is_the_name() {
        assert_eq!(name_of("\n PowerToys Awake\nOff", "x"), "PowerToys Awake");
        assert_eq!(name_of(" \n", "Claude"), "Claude");
    }

    #[test]
    fn only_a_new_picture_is_passed_on() {
        let image = |n: u8| Image { w: 1, h: 1, bgra: vec![n; 4] };
        let mut c = Card::default();
        assert_eq!(c.news(), None);
        c.picture(image(1));
        assert_eq!(c.news(), Some(image(1)));
        c.picture(image(1));
        assert_eq!(c.news(), None);
        c.picture(image(2));
        assert_eq!(c.news(), Some(image(2)));
    }

    #[test]
    fn a_program_has_a_name() {
        let _ = unsafe { CoInitializeEx(None, COINIT_APARTMENTTHREADED) };
        assert_eq!(described(r"C:\not there\Some Tool.exe"), "Some Tool");
        assert!(!described(r"C:\Windows\explorer.exe").is_empty());
    }
}
