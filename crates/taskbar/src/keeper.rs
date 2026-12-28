//! Everything that asks something of Explorer happens on one thread here. Explorer answers when it likes, and a hung
//! one not at all, so nobody else may wait for it without an end.
//!
//! The main thread leaves an order and waits a short time for it. When that was not enough it goes on with what it
//! knows, and is told when there is news.
//!
//! Invariant: whenever automatic hiding is on because of us, a guard is waiting. When giving the taskbar back fails, the
//! guard stays, and it goes on trying as soon as this process has ended.
use crate::room::{Edge, Strip};
use crate::wait::Bell;
use crate::{Claim, Guard, Hidden, Note, Taskbar, give_back, hide};
use std::process::Command;
use std::sync::mpsc::{Receiver, Sender, channel};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::Duration;
use windows::Win32::Foundation::RECT;

/// Nobody notices this much. Explorer usually takes a few thousandths of a second.
const SHORT: Duration = Duration::from_millis(300);
/// At the start and at the end more is at stake: panels that jump, and a taskbar that is late.
pub(crate) const LONG: Duration = Duration::from_secs(3);
/// A guard that ends sooner than this will not do better the next time.
pub(crate) const SOUND: Duration = Duration::from_secs(10);

/// The taskbars of other screens come and go up to a second after the main one, and Windows does not always say so.
const LATER: Duration = Duration::from_secs(2);

/// Room for panels at one edge of one screen, in physical pixels.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Want {
    pub screen: isize,
    pub edge: Edge,
    pub full: RECT,
    pub thick: i32,
    /// A window that belongs to this room alone and outlives it.
    pub window: isize,
}

/// Room that Windows has given.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Kept {
    pub screen: isize,
    pub edge: Edge,
    pub window: isize,
    strip: RECT,
}

impl Kept {
    /// The part of the screen for the bar: what Windows calls usable, and the strip that is ours.
    pub fn with(&self, usable: RECT) -> RECT {
        crate::room::joined(usable, self.strip, self.edge)
    }
}

/// How things are.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct State {
    /// The taskbar is hidden, by us or because the person has it like that.
    pub on: bool,
    /// Another number means that there is a new taskbar.
    pub explorer: Option<isize>,
    pub rooms: Vec<Kept>,
}

/// What the person or the settings should know.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct News {
    /// Someone switched hiding on or off, so the next start has to do the same.
    pub remember: Option<bool>,
    pub problem: Option<String>,
}

impl News {
    /// What nobody has read yet still counts.
    pub(crate) fn after(self, old: Option<News>) -> News {
        let old = old.unwrap_or_default();
        let both = [old.problem, self.problem].into_iter().flatten().collect::<Vec<_>>();
        News {
            remember: self.remember.or(old.remember),
            problem: (!both.is_empty()).then(|| both.join("\n\n")),
        }
    }
}

enum Todo {
    /// Whether the person has just decided this. Otherwise it is an earlier decision, from the settings.
    Hide {
        now: bool,
    },
    Show,
    /// Give back what an earlier run may have left.
    Repair,
    /// Something about the taskbar may have changed.
    Check,
    /// The same, some time after new rooms. Nobody waits for it, so it must not take the place of one that has a number.
    LookLater,
    Rooms(Vec<Want>),
    /// Of the guard with this number.
    GuardGone(usize),
    End,
}

#[derive(Default)]
struct Board {
    /// The number of the last order that is done.
    done: u64,
    state: State,
    news: Option<News>,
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

/// The main thread's end. Dropping it gives the taskbar back.
pub struct Keeper {
    todo: Sender<(u64, Todo)>,
    sent: u64,
    shared: Arc<Shared>,
}

impl Keeper {
    /// `guard` is the command for [`Guard::start`]. `tell` is called on another thread whenever [`Keeper::news`] has some.
    pub fn start(
        bar: impl Taskbar + Send + 'static,
        note: Note,
        guard: impl Fn() -> Command + Send + 'static,
        tell: impl Fn() + Send + 'static,
    ) -> Result<Keeper, String> {
        let shared = Bell::new().map(|bell| Arc::new(Shared { board: Mutex::default(), bell }));
        let shared = shared.map_err(|e| e.to_string())?;
        let (todo, rx) = channel();
        let work = Work {
            bar,
            note,
            guard,
            held: None,
            left: None,
            claim: None,
            wanted: vec![],
            rooms: vec![],
            seen: None,
            guards: 0,
            me: todo.clone(),
        };
        let theirs = shared.clone();
        let run = move || work.run(&rx, &theirs, tell);
        std::thread::Builder::new().name("taskbar".into()).spawn(run).map_err(|e| e.to_string())?;
        Ok(Keeper { todo, sent: 0, shared })
    }

    /// Leave an order, and wait for it unless an earlier one is late already.
    fn ask(&mut self, todo: Todo, most: Duration) {
        let free = self.shared.board().done == self.sent;
        self.sent += 1;
        if self.todo.send((self.sent, todo)).is_ok() && free {
            let number = self.sent;
            self.shared.bell.wait(most, || self.shared.board().done >= number);
        }
    }

    /// At the start: hide the taskbar, or repair what is left of another run.
    pub fn begin(&mut self, hide: bool) {
        self.ask(if hide { Todo::Hide { now: false } } else { Todo::Repair }, LONG);
    }
    pub fn hide(&mut self) {
        self.ask(Todo::Hide { now: true }, SHORT);
    }
    pub fn show(&mut self) {
        self.ask(Todo::Show, SHORT);
    }
    pub fn check(&mut self) {
        self.ask(Todo::Check, SHORT);
    }
    /// All rooms that are wanted now. Others are given back.
    pub fn rooms(&mut self, wanted: Vec<Want>) {
        self.ask(Todo::Rooms(wanted), SHORT);
    }

    pub fn state(&self) -> State {
        self.shared.board().state.clone()
    }
    /// What has happened since the last time, if anything has.
    pub fn news(&mut self) -> Option<News> {
        self.shared.board().news.take()
    }
}

impl Drop for Keeper {
    fn drop(&mut self) {
        // Also when an earlier order is late: this is the last chance. The guard has the next one.
        self.sent += 1;
        if self.todo.send((self.sent, Todo::End)).is_ok() {
            self.shared.bell.wait(LONG, || self.shared.board().done >= self.sent);
        }
        if let Some(problem) = self.shared.board().news.take().and_then(|n| n.problem) {
            eprintln!("{problem}");
        }
    }
}

/// While the taskbar is hidden.
struct Held {
    hidden: Hidden,
    /// Tells a restart of Explorer from a person who switched automatic hiding off.
    explorer: Option<isize>,
    /// Nothing to give back means nothing to guard.
    guard: Option<(usize, Guard)>,
}

/// The other end, on its own thread.
struct Work<B, G> {
    bar: B,
    note: Note,
    guard: G,
    held: Option<Held>,
    /// A guard that stays because giving back has failed.
    left: Option<Guard>,
    /// Another copy of Reshell cannot hide the taskbar while we do, or while it still has to be given back.
    claim: Option<Claim>,
    /// Room is kept beside the taskbar as well as in its place.
    wanted: Vec<Want>,
    rooms: Vec<(Want, Box<dyn Strip>)>,
    /// The taskbar that knows of these rooms.
    seen: Option<isize>,
    guards: usize,
    me: Sender<(u64, Todo)>,
}

/// Of what has come together while Explorer was busy, only the last look and the last list of rooms count.
fn without_old(mut all: Vec<(u64, Todo)>) -> Vec<(u64, Todo)> {
    let last = |all: &[(u64, Todo)], is: fn(&Todo) -> bool| all.iter().rposition(|t| is(&t.1));
    let kinds: [fn(&Todo) -> bool; 2] = [|t| matches!(t, Todo::Check), |t| matches!(t, Todo::Rooms(_))];
    for is in kinds {
        let keep = last(&all, is);
        let mut at = 0;
        all.retain(|t| {
            at += 1;
            !is(&t.1) || Some(at - 1) == keep
        });
    }
    all
}

impl<B: Taskbar, G: Fn() -> Command> Work<B, G> {
    fn run(mut self, orders: &Receiver<(u64, Todo)>, shared: &Shared, tell: impl Fn()) {
        while let Ok(first) = orders.recv() {
            let all = std::iter::once(first).chain(orders.try_iter()).collect();
            for (number, todo) in without_old(all) {
                let ends = matches!(todo, Todo::End);
                let news = self.obey(todo);
                let mut board = shared.board();
                board.done = board.done.max(number);
                let state = self.state();
                if state != board.state || news != News::default() {
                    board.state = state;
                    board.news = Some(news.after(board.news.take()));
                    drop(board);
                    tell();
                } else {
                    drop(board);
                }
                shared.bell.ring();
                if ends {
                    // The guard that is left waits for the end of the process.
                    std::mem::forget(self.left.take());
                    return;
                }
            }
        }
    }

    fn state(&self) -> State {
        let kept = |(w, r): &(Want, Box<dyn Strip>)| Kept {
            screen: w.screen,
            edge: w.edge,
            window: w.window,
            strip: r.strip(),
        };
        State {
            on: self.held.is_some(),
            explorer: self.held.as_ref().and_then(|h| h.explorer),
            rooms: self.rooms.iter().map(kept).collect(),
        }
    }

    fn obey(&mut self, todo: Todo) -> News {
        let told = |done: Result<(), String>| News { problem: done.err(), ..News::default() };
        let decided = |on: bool, done: Result<(), String>| News { remember: Some(on), problem: done.err() };
        match todo {
            Todo::Hide { now: false } => told(self.hide()),
            Todo::Hide { now: true } => {
                let done = self.hide();
                decided(self.held.is_some(), done)
            }
            Todo::Show => {
                let done = self.release();
                self.arrange();
                decided(false, done)
            }
            Todo::Repair => told(give_back(&self.bar, &self.note).map(|_| ())),
            Todo::Check | Todo::LookLater => match self.check() {
                Ok(true) => News::default(),
                Ok(false) => decided(false, Ok(())),
                Err(e) => told(Err(e)),
            },
            Todo::Rooms(wanted) => {
                self.wanted = wanted;
                self.arrange();
                News::default()
            }
            Todo::GuardGone(number) => told(self.guard_gone(number)),
            Todo::End => {
                // Their windows go as soon as this is done.
                self.wanted.clear();
                self.rooms.clear();
                told(if self.held.is_some() || self.left.is_some() { self.release() } else { Ok(()) })
            }
        }
    }

    fn hide(&mut self) -> Result<(), String> {
        if self.held.is_some() {
            return Ok(());
        }
        if self.claim.is_none() {
            self.claim = self.bar.claim();
        }
        if self.claim.is_none() {
            return Err(
                "Another copy of Reshell, with its settings in another folder, hides the taskbar already. \
                        Show it there first."
                    .into(),
            );
        }
        let done = self.hide_ours();
        if done.is_err() && !self.note.exists() {
            self.claim = None;
        }
        done
    }

    fn hide_ours(&mut self) -> Result<(), String> {
        // First the guard, then the taskbar.
        let guard = self.start_guard()?;
        match hide(&self.bar, &self.note) {
            Ok(hidden) => {
                let guard = (hidden == Hidden::ByUs).then_some(guard);
                self.held = Some(Held { hidden, explorer: self.bar.window(), guard });
                self.left = None;
                // They stood beside the taskbar, and now go to the edge.
                self.rooms.clear();
                self.arrange();
                Ok(())
            }
            Err(e) => {
                self.left = self.note.exists().then_some(guard.1);
                Err(e)
            }
        }
    }

    fn release(&mut self) -> Result<(), String> {
        // The rooms go first, whatever happens to the rest. They are at the edge, where the taskbar comes back.
        // `arrange` makes new ones beside it.
        self.rooms.clear();
        let guard = self.held.take().and_then(|h| h.guard).map(|g| g.1).or(self.left.take());
        let done = give_back(&self.bar, &self.note).map(|_| ());
        self.left = guard.filter(|_| done.is_err());
        self.claim.take_if(|_| done.is_ok());
        done
    }

    fn start_guard(&mut self) -> Result<(usize, Guard), String> {
        self.guards += 1;
        let (number, me) = (self.guards, self.me.clone());
        let gone = move || drop(me.send((0, Todo::GuardGone(number))));
        Ok((number, Guard::start(&self.guard, gone)?))
    }

    /// Never hidden without a guard: start another, or give the taskbar back.
    fn guard_gone(&mut self, number: usize) -> Result<(), String> {
        let current = self.held.as_mut().and_then(|h| h.guard.take_if(|g| g.0 == number));
        let Some((_, gone)) = current else { return Ok(()) };
        let next = if gone.age() < SOUND {
            Err("The guard was stopped again and again".to_string())
        } else {
            self.start_guard()
        };
        match (next, &mut self.held) {
            (Ok(g), Some(h)) => {
                h.guard = Some(g);
                Ok(())
            }
            (next, _) => {
                let why = next.err().unwrap_or_default();
                self.release()?;
                self.arrange();
                Err(format!("{why}. So the taskbar is no longer hidden."))
            }
        }
    }

    /// False when hiding has ended because someone switched it off elsewhere.
    fn check(&mut self) -> Result<bool, String> {
        let now = self.bar.window();
        if now.is_none() {
            return Ok(true);
        }
        if now != self.seen {
            // A new Explorer knows nothing of our rooms.
            self.rooms.clear();
        }
        let goes_on = self.still_hidden(now)?;
        self.arrange();
        // Another bar may have gone, such as the taskbar of a second screen.
        self.rooms.iter_mut().for_each(|(w, room)| room.keep(w.full, w.edge, w.thick));
        Ok(goes_on)
    }

    fn still_hidden(&mut self, now: Option<isize>) -> Result<bool, String> {
        let Some(h) = &mut self.held else { return Ok(true) };
        if now == h.explorer && self.bar.auto_hide() {
            return Ok(true);
        }
        if now == h.explorer {
            // The setting is off already. This takes the note away.
            self.release()?;
            return Ok(false);
        }
        // A new Explorer may have an old state of the setting.
        h.explorer = now;
        if h.hidden == Hidden::ByUs {
            hide(&self.bar, &self.note)?;
        }
        Ok(true)
    }

    fn arrange(&mut self) {
        let (wanted, rooms) = (&self.wanted, &mut self.rooms);
        rooms.retain(|(r, _)| wanted.iter().any(|w| w.window == r.window));
        if rooms.is_empty() && !wanted.is_empty() {
            self.seen = self.bar.window();
            // New rooms: they may lie above a taskbar that is about to leave.
            let me = self.me.clone();
            let look = move || {
                std::thread::sleep(LATER);
                let _ = me.send((0, Todo::LookLater));
            };
            let _ = std::thread::Builder::new().name("look later".into()).spawn(look);
        }
        for w in wanted {
            let i = match rooms.iter().position(|(r, _)| r.window == w.window) {
                Some(i) if rooms[i].0 == *w => continue,
                Some(i) => i,
                None => {
                    let Some(room) = self.bar.room(w.window) else { continue };
                    rooms.push((*w, room));
                    rooms.len() - 1
                }
            };
            rooms[i].0 = *w;
            rooms[i].1.keep(w.full, w.edge, w.thick);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_the_last_look_and_the_last_rooms_count() {
        let all = vec![
            (1, Todo::Check),
            (2, Todo::Rooms(vec![])),
            (3, Todo::Hide { now: true }),
            (4, Todo::Check),
            (5, Todo::Rooms(vec![])),
            (6, Todo::Show),
        ];
        let left: Vec<u64> = without_old(all).iter().map(|t| t.0).collect();
        assert_eq!(left, [3, 4, 5, 6]);
    }
}
