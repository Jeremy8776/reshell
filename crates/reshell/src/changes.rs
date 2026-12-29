//! Changing files for a skin: another name, the Recycle Bin, cut and paste, a new folder, and taking that back. The crate
//! `files` does it. Here is who may, on which thread, and what the person hears of it.
//!
//! Invariants:
//! - Each folder needs a yes of the person of its own, apart from the leave to show what is in it.
//! - It happens on a thread of its own, because a large file takes long. Only one thing at a time is taken back, and nothing
//!   while something else is still going on in the same skin: "the last change" always means what the person saw last.
//! - Reshell does not end in the middle of a change. See `finish`.
use crate::app::App;
use crate::desk::Desk;
use crate::events::{Event, post};
use crate::landing::Plan;
use crate::menu;
use crate::permit::Wish;
use crate::question;
use reshell_files::{Done, Named, Order, Outcome, Person, Place, Problem, Question, carry_out};
use reshell_skin::{COMPUTER, FileChange, FileMark, NETWORK, Origin};
use reshell_sources::{Stamp, is_bin, is_far};
use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, Ordering};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};
use windows::Win32::Foundation::HWND;
use windows::Win32::UI::Input::KeyboardAndMouse::GetDoubleClickTime;
use windows::Win32::UI::WindowsAndMessaging::{IDYES, MB_DEFBUTTON2, MB_ICONQUESTION, MB_YESNO};
use windows::core::w;

/// So many changes can be taken back, one after the other.
const MOST_BACK: usize = 20;

/// Those that are going on.
static AT_WORK: Mutex<Vec<JoinHandle<()>>> = Mutex::new(vec![]);
/// Reshell ends, so nobody is asked anything any more.
static ENDS: AtomicBool = AtomicBool::new(false);

type Kind = Option<std::mem::Discriminant<FileChange>>;

/// What the desk of a skin knows about its changes.
#[derive(Default)]
pub struct Changes {
    /// The last one at the end, with the folder it was allowed for.
    back: Vec<(String, Done)>,
    /// So many are going on.
    running: usize,
    /// What was clicked last, and when. `None` is taking back.
    last: Option<(Kind, Instant)>,
}

/// How a change went.
#[derive(Debug)]
pub struct Went {
    /// The number of the desk.
    desk: usize,
    /// The folder that was allowed, as the skin names it.
    folder: String,
    outcome: Outcome,
    plan: Option<Plan>,
}

impl Changes {
    fn can_go_back(&self) -> bool {
        self.running == 0 && !self.back.is_empty()
    }

    /// Whether this is the second half of a double click, which would do it twice.
    fn again(&mut self, what: Option<&FileChange>, now: Instant) -> bool {
        let within = Duration::from_millis(unsafe { GetDoubleClickTime() }.into());
        let kind = what.map(std::mem::discriminant);
        let last = self.last.replace((kind, now));
        last.is_some_and(|(k, t)| k == kind && now.duration_since(t) < within)
    }

    fn over(&mut self, folder: String, done: Option<Done>) {
        self.running = self.running.saturating_sub(1);
        self.back.extend(done.map(|d| (folder, d)));
        let old = self.back.len().saturating_sub(MOST_BACK);
        self.back.drain(..old);
    }
}

pub fn named(m: FileMark) -> Named {
    Named { below: m.below, file: m.file, stamp: Stamp::from(m.stamp) }
}

fn order(at: Place, what: FileChange) -> Order {
    let all = |w: Vec<FileMark>| w.into_iter().map(named).collect();
    match what {
        FileChange::Rename { what, to } => Order::Rename { at, what: named(what), to },
        FileChange::Recycle(w) => Order::Recycle { at, what: all(w) },
        FileChange::Restore(w) => Order::Restore(all(w)),
        FileChange::Cut(w) => Order::Cut { at, what: all(w) },
        FileChange::Link(w) => Order::Link { at, what: all(w) },
        FileChange::Compress(w) => Order::Compress { at, what: all(w) },
        FileChange::Extract(w) => Order::Extract { at, what: all(w) },
        FileChange::Paste => Order::Paste { at },
        FileChange::NewFolder => Order::NewFolder { at },
        FileChange::NewFile(ending) => Order::NewFile { at, ending },
    }
}

fn ask(q: Question) -> bool {
    let (title, text) = match q {
        Question::Ending => (
            w!("Reshell: another ending?"),
            "The name gets another ending, the part behind the last point. The file may then open with another program, or \
             with none.\n\nChange it?",
        ),
        Question::Download => (
            w!("Reshell: download it?"),
            "Something in this is only online. Windows has to download it first, which can take a while.\n\nGo on?",
        ),
    };
    // It belongs to no window of ours, because this is another thread than theirs.
    let kind = MB_YESNO | MB_ICONQUESTION | MB_DEFBUTTON2;
    !ENDS.load(Ordering::Relaxed) && question::show(HWND::default(), text, title, kind) == IDYES
}

/// Wait for what is still going on. Call it when nothing of ours is on the screens any more.
pub fn finish() {
    ENDS.store(true, Ordering::Relaxed);
    let all = std::mem::take(&mut *AT_WORK.lock().unwrap_or_else(|e| e.into_inner()));
    all.into_iter().for_each(|t| _ = t.join());
}

impl Desk {
    /// Tell the skin whether there is something to take back.
    pub fn say_undoable(&mut self) {
        let can = self.changes.can_go_back();
        self.changed |= std::mem::replace(&mut self.session.undoable, can) != can;
    }

    pub fn carry_out(&mut self, folder: String, order: Order) {
        let (desk, plan) = (self.number, self.plan(&order));
        let work = move || {
            let outcome = carry_out(order, &Person { ask: &ask, windows: true });
            post(Event::Changed(Box::new(Went { desk, folder, outcome, plan })));
        };
        let mut all = AT_WORK.lock().unwrap_or_else(|e| e.into_inner());
        all.retain(|t| !t.is_finished());
        // shortcut: when Windows gives us no thread, nothing happens and nobody is told, and what was to be taken back is
        // forgotten. Say so once that is ever seen.
        if let Ok(t) = std::thread::Builder::new().name("change".into()).spawn(work) {
            all.push(t);
            self.changes.running += 1;
        }
        drop(all);
        self.say_undoable();
    }
}

/// Which question covers changes here: other computers have one of their own.
pub fn change_in(root: &str, inside: &[String]) -> String {
    if root == COMPUTER && is_far(inside) { NETWORK } else { root }.into()
}

impl App {
    /// Whether the person lets this skin change files in this folder. The first time that is a question.
    pub fn may_change(&mut self, folder: &str) -> bool {
        let skin = self.desk.live.skin();
        // The skin was checked for this, but it costs nothing to be sure.
        if !skin.change.iter().any(|c| c == folder) || !self.allowed() {
            return false;
        }
        self.may(Wish::Change(folder.into()), false)
    }

    /// The person has clicked something that changes files.
    pub fn change_files(&mut self, feed: &str, inside: Vec<String>, what: FileChange) {
        let Some(Origin::Folder { folder, .. }) = self.desk.live.skin().feed(feed).map(|f| &f.from) else {
            return;
        };
        let root = folder.clone();
        let folder = change_in(&root, &inside);
        if is_bin(&root, &inside) != matches!(what, FileChange::Restore(_)) {
            if !matches!(what, FileChange::Restore(_)) {
                menu::tell(self.control.0, "In the Recycle Bin, things can only be put back.");
            }
            return;
        }
        let of_files = !matches!(what, FileChange::Paste | FileChange::NewFolder | FileChange::NewFile(_));
        if root == COMPUTER && inside.is_empty() && of_files {
            let what = "A whole disk cannot be renamed, moved or put into the Recycle Bin here. Choose something on it.";
            return menu::tell(self.control.0, what);
        }
        if folder == NETWORK && !self.desk.live.skin().change.contains(&folder) {
            return menu::tell(self.control.0, "This skin does not change files on other computers.");
        }
        if self.desk.changes.again(Some(&what), Instant::now()) || !self.may_change(&folder) {
            return;
        }
        if matches!(what, FileChange::Recycle(_)) {
            self.remember_neighbour();
        }
        let at = Place { root, inside };
        self.desk.carry_out(folder, order(at, what));
    }

    /// Take the last change of this skin back.
    pub fn undo_change(&mut self) {
        if self.desk.changes.again(None, Instant::now()) || !self.desk.changes.can_go_back() {
            return;
        }
        let Some((folder, done)) = self.desk.changes.back.pop() else { return };
        if self.may_change(&folder) {
            self.desk.carry_out(folder, Order::Undo(done));
        } else {
            self.desk.changes.back.push((folder, done));
        }
    }

    /// A change is over.
    pub fn changed_files(&mut self, went: Went) -> windows::core::Result<()> {
        let Went { desk, folder, outcome, plan } = went;
        // The skin may have been switched off meanwhile.
        if let Some(s) = self.seat(|d| !d.own && d.number == desk) {
            self.at(s, |a| {
                a.desk.landed(plan, outcome.done.as_ref());
                a.desk.changes.over(folder, outcome.done);
                a.desk.say_undoable();
                Ok(())
            })?;
        }
        self.hub.sources.look_again();
        // Whoever stopped it knows.
        if let Some(p) = outcome.problem.filter(|p| *p != Problem::Stopped) {
            menu::tell(self.control.0, &p.to_string());
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_what_is_over_can_be_taken_back() {
        let mut c = Changes::default();
        assert!(!c.can_go_back());
        c.running = 2;
        c.over("a".into(), Some(Done::default()));
        assert!(!c.can_go_back(), "another one is still going on");
        c.over("b".into(), None);
        assert!(c.can_go_back() && c.back.len() == 1);
        for i in 0..30 {
            c.over(i.to_string(), Some(Done::default()));
        }
        assert_eq!((c.back.len(), c.back[MOST_BACK - 1].0.as_str()), (MOST_BACK, "29"));
    }

    #[test]
    fn a_double_click_does_it_once() {
        let (mut c, now) = (Changes::default(), Instant::now());
        let paste = Some(&FileChange::Paste);
        assert!(!c.again(paste, now) && c.again(paste, now));
        assert!(!c.again(Some(&FileChange::NewFolder), now), "something else");
        assert!(!c.again(None, now) && c.again(None, now), "taking back");
        assert!(!c.again(None, now + Duration::from_secs(6)), "later it is meant");
    }

    #[test]
    fn the_file_that_was_seen_is_named() {
        let stamp = Stamp::new(7, 9);
        let m = FileMark {
            id: 1,
            file: "a.txt".into(),
            folder: false,
            stamp: stamp.into(),
            icon: None,
            ..Default::default()
        };
        assert_eq!(named(m), Named { below: vec![], file: "a.txt".into(), stamp });
    }
}
