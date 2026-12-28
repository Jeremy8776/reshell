//! Hides the icons for as long as the setting says so, on a thread of its own, because Explorer may hang.
//!
//! Unlike the taskbar, nothing on the screen has to wait for the icons. So an order returns at once, and what came of it is
//! told later. Only the end waits, see [`IconKeeper::end`].
//!
//! Invariant: whenever the icons are hidden because of us, a guard is waiting. When giving them back fails, the guard
//! stays, and it goes on trying as soon as this process has ended.
use super::{Icons, give_icons_back, hide_icons, show_icons};
use crate::keeper::{LONG, SOUND};
use crate::wait::Bell;
use crate::{Claim, Guard, Hidden, News, Note};
use std::process::Command;
use std::sync::mpsc::{Receiver, RecvTimeoutError, Sender, channel};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::{Duration, Instant};

/// How often to look for the desktop while there is none, or while it is new.
const AGAIN: Duration = Duration::from_secs(1);
/// A new Explorer may still be putting its desktop together, and show the icons once more by itself.
const SETTLES: Duration = Duration::from_secs(10);

enum Todo {
    /// Whether the person has just decided this. Otherwise it is an earlier decision, from the settings.
    Hide {
        now: bool,
    },
    Show,
    /// Give back what an earlier run may have left.
    Repair,
    /// Something about the desktop may have changed.
    Check,
    /// Of the guard with this number.
    GuardGone(usize),
    End,
}

#[derive(Default)]
struct Board {
    on: bool,
    news: Option<News>,
    ended: bool,
}

struct Shared {
    board: Mutex<Board>,
    bell: Bell,
}

impl Shared {
    fn board(&self) -> MutexGuard<'_, Board> {
        self.board.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

/// The main thread's end. Dropping it gives the icons back.
pub struct IconKeeper {
    todo: Sender<Todo>,
    shared: Arc<Shared>,
    ending: Option<Instant>,
}

impl IconKeeper {
    /// `guard` is the command for [`Guard::start`]. `tell` is called on another thread whenever [`IconKeeper::news`] has
    /// some.
    pub fn start(
        icons: impl Icons + Send + 'static,
        note: Note,
        guard: impl Fn() -> Command + Send + 'static,
        tell: impl Fn() + Send + 'static,
    ) -> Result<IconKeeper, String> {
        let shared = Bell::new().map(|bell| Arc::new(Shared { board: Mutex::default(), bell }));
        let shared = shared.map_err(|e| e.to_string())?;
        let (todo, orders) = channel();
        let work = Work {
            icons,
            note,
            guard,
            wanted: false,
            repairs: false,
            held: None,
            left: None,
            claim: None,
            guards: 0,
            me: todo.clone(),
        };
        let theirs = shared.clone();
        let run = move || work.run(&orders, &theirs, tell);
        std::thread::Builder::new().name("icons".into()).spawn(run).map_err(|e| e.to_string())?;
        Ok(IconKeeper { todo, shared, ending: None })
    }

    fn ask(&self, todo: Todo) {
        let _ = self.todo.send(todo);
    }
    /// At the start: hide the icons, or repair what is left of another run.
    pub fn begin(&self, hide: bool) {
        self.ask(if hide { Todo::Hide { now: false } } else { Todo::Repair });
    }
    pub fn hide(&self) {
        self.ask(Todo::Hide { now: true });
    }
    pub fn show(&self) {
        self.ask(Todo::Show);
    }
    pub fn check(&self) {
        self.ask(Todo::Check);
    }

    /// The icons are hidden, by us or because the person has it like that.
    pub fn on(&self) -> bool {
        self.shared.board().on
    }
    /// What has happened since the last time, if anything has.
    pub fn news(&self) -> Option<News> {
        self.shared.board().news.take()
    }

    /// Begin to give the icons back. Dropping this waits for it, counted from here.
    pub fn end(&mut self) {
        if self.ending.is_none() {
            self.ending = Some(Instant::now());
            self.ask(Todo::End);
        }
    }
}

impl Drop for IconKeeper {
    fn drop(&mut self) {
        self.end();
        // The guard has the next chance.
        let left = LONG.saturating_sub(self.ending.map_or(LONG, |e| e.elapsed()));
        self.shared.bell.wait(left, || self.shared.board().ended);
        if let Some(problem) = self.news().and_then(|n| n.problem) {
            eprintln!("{problem}");
        }
    }
}

/// While the icons are hidden.
struct Held {
    hidden: Hidden,
    /// Tells a restart of Explorer from a person who switched the icons on.
    view: isize,
    /// Until then it is Explorer that shows them again, and nobody's decision.
    settles: Instant,
    /// Nothing to give back means nothing to guard.
    guard: Option<(usize, Guard)>,
}

/// The other end, on its own thread.
struct Work<I, G> {
    icons: I,
    note: Note,
    guard: G,
    /// They should be hidden. That may have to wait until there is a desktop.
    wanted: bool,
    /// What an earlier run left is to be given back. At sign-in that may have to wait for the desktop as well.
    repairs: bool,
    held: Option<Held>,
    /// A guard that stays because giving back has failed.
    left: Option<Guard>,
    claim: Option<Claim>,
    guards: usize,
    me: Sender<Todo>,
}

impl<I: Icons, G: Fn() -> Command> Work<I, G> {
    fn run(mut self, orders: &Receiver<Todo>, shared: &Shared, tell: impl Fn()) {
        let mut waits = false;
        loop {
            let todo = match orders.recv_timeout(if waits { AGAIN } else { Duration::MAX }) {
                Ok(todo) => todo,
                Err(RecvTimeoutError::Timeout) => Todo::Check,
                Err(RecvTimeoutError::Disconnected) => return,
            };
            let ends = matches!(todo, Todo::End);
            let news = self.obey(todo);
            waits = self.waits();
            let mut board = shared.board();
            let on = self.held.is_some();
            let new = on != board.on || news != News::default();
            if new {
                board.news = Some(news.after(board.news.take()));
            }
            board.on = on;
            board.ended = ends;
            drop(board);
            if new {
                tell();
            }
            shared.bell.ring();
            if ends {
                // The guard that is left waits for the end of the process.
                std::mem::forget(self.left.take());
                return;
            }
        }
    }

    /// Whether to look again soon without being asked.
    fn waits(&self) -> bool {
        match &self.held {
            // There was no desktop when they were to be hidden or given back.
            None => self.wanted || self.repairs || self.left.is_some(),
            Some(h) => h.settles > Instant::now() || self.icons.view() != Some(h.view),
        }
    }

    fn obey(&mut self, todo: Todo) -> News {
        let told = |done: Result<(), String>| News { problem: done.err(), ..News::default() };
        let decided = |on: bool, done: Result<(), String>| News { remember: Some(on), problem: done.err() };
        match todo {
            Todo::Hide { now } => {
                self.wanted = true;
                let done = match now {
                    // Somebody has just clicked, so there should be a desktop.
                    true if self.icons.view().is_none() => {
                        self.wanted = false;
                        Err("Windows' desktop does not answer at the moment, so its icons are not hidden."
                            .into())
                    }
                    true => self.hide(Duration::ZERO),
                    false => self.hide(SETTLES),
                };
                if now { decided(self.wanted, done) } else { told(done) }
            }
            Todo::Show => {
                // Asked for in so many words, they also come back when it was the person who had hidden them.
                let theirs = self.held.as_ref().is_some_and(|h| h.hidden == Hidden::ByChoice);
                let done = self.release();
                decided(false, if theirs { show_icons(&self.icons, &self.note) } else { done })
            }
            Todo::Repair => told(self.repair()),
            Todo::Check => match self.check() {
                Ok(true) => News::default(),
                Ok(false) => decided(false, Ok(())),
                Err(e) => told(Err(e)),
            },
            Todo::GuardGone(number) => told(self.guard_gone(number)),
            Todo::End => {
                told(if self.held.is_some() || self.left.is_some() { self.release() } else { Ok(()) })
            }
        }
    }

    /// Without a desktop this only remembers that it has to be done. Nobody has done anything wrong.
    fn repair(&mut self) -> Result<(), String> {
        self.repairs = self.note.exists() && self.icons.view().is_none();
        if self.repairs { Ok(()) } else { give_icons_back(&self.icons, &self.note).map(|_| ()) }
    }

    /// Without a desktop this does nothing, and is tried again. After any mistake it is not wanted any more.
    fn hide(&mut self, settles: Duration) -> Result<(), String> {
        let Some(view) = self.icons.view().filter(|_| self.held.is_none()) else { return Ok(()) };
        let done = self.hide_in(view, Instant::now() + settles);
        if done.is_err() {
            self.wanted = false;
            self.claim.take_if(|_| self.left.is_none());
        }
        done
    }

    fn hide_in(&mut self, view: isize, settles: Instant) -> Result<(), String> {
        if self.claim.is_none() {
            self.claim = self.icons.claim();
        }
        if self.claim.is_none() {
            return Err("Another copy of Reshell, with its settings in another folder, hides the icons on the desktop \
                        already. Show them there first."
                .into());
        }
        // First the guard, then the icons.
        let guard = self.start_guard()?;
        match hide_icons(&self.icons, &self.note) {
            Ok(hidden) => {
                let guard = (hidden == Hidden::ByUs).then_some(guard);
                self.held = Some(Held { hidden, view, settles, guard });
                self.left = None;
                Ok(())
            }
            Err(e) => {
                self.left = self.note.exists().then_some(guard.1);
                Err(e)
            }
        }
    }

    fn release(&mut self) -> Result<(), String> {
        (self.wanted, self.repairs) = (false, false);
        let guard = self.held.take().and_then(|h| h.guard).map(|g| g.1).or(self.left.take());
        let done = give_icons_back(&self.icons, &self.note).map(|_| ());
        self.left = guard.filter(|_| done.is_err());
        self.claim.take_if(|_| done.is_ok());
        done
    }

    fn start_guard(&mut self) -> Result<(usize, Guard), String> {
        self.guards += 1;
        let (number, me) = (self.guards, self.me.clone());
        let gone = move || drop(me.send(Todo::GuardGone(number)));
        Ok((number, Guard::start(&self.guard, gone)?))
    }

    /// Never hidden without a guard: start another, or give the icons back.
    fn guard_gone(&mut self, number: usize) -> Result<(), String> {
        let current = self.held.as_mut().and_then(|h| h.guard.take_if(|g| g.0 == number));
        let Some((_, gone)) = current else { return Ok(()) };
        let next = match gone.age() < SOUND {
            true => Err("The guard was stopped again and again".to_string()),
            false => self.start_guard(),
        };
        match (next, &mut self.held) {
            (Ok(g), Some(h)) => {
                h.guard = Some(g);
                Ok(())
            }
            (next, _) => {
                self.release()?;
                let why = next.err().unwrap_or_default();
                Err(format!("{why}. So the icons on the desktop are no longer hidden."))
            }
        }
    }

    /// False when hiding has ended because someone switched the icons on elsewhere.
    fn check(&mut self) -> Result<bool, String> {
        let Some(h) = &mut self.held else {
            if self.wanted {
                self.hide(SETTLES)?;
            } else if self.repairs {
                self.repair()?;
            } else if self.left.is_some() {
                // It was said already that it did not work.
                let _ = self.release();
            }
            return Ok(true);
        };
        // Explorer may be on its way. Whatever it does not answer now is asked again later.
        let (Some(now), Ok(hidden)) = (self.icons.view(), self.icons.hidden()) else { return Ok(true) };
        if now != h.view {
            (h.view, h.settles) = (now, Instant::now() + SETTLES);
        }
        if hidden || h.hidden == Hidden::ByChoice && h.settles > Instant::now() {
            return Ok(true);
        }
        if h.settles <= Instant::now() {
            // Without a note it was Reshell itself, as at the end of the session. That is nobody's decision.
            let ours = h.hidden == Hidden::ByUs && !self.note.exists();
            self.release()?;
            return Ok(ours);
        }
        if let Err(e) = hide_icons(&self.icons, &self.note) {
            self.release()?;
            return Err(e);
        }
        Ok(true)
    }
}
