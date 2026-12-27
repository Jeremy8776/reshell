//! What is playing, and the buttons of the player that is in use.
//!
//! Windows says when something changes, so between two songs nothing happens here. Only somebody who shows how far a
//! song is gets news every second.
use crate::players::{Held, List, clock};
use crate::wait::wait;
use crate::{Answer, TRY_AGAIN, Tell, Worker};
use std::collections::BTreeSet;
use std::sync::mpsc::{Receiver, RecvTimeoutError, Sender};
use std::time::{Duration, Instant};
use windows::Win32::System::Com::{COINIT_MULTITHREADED, CoInitializeEx};

/// A new song comes in several pieces, one right after the other.
const GATHER: Duration = Duration::from_millis(120);
/// Some players say the length of a song only a moment after its name, and not that they did.
const LOOK_ONCE_MORE: Duration = Duration::from_millis(1500);

/// A program that plays something, or could.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Player {
    /// What Windows calls the program.
    pub id: String,
    /// What people call it.
    pub app: String,
    /// Empty when the player does not say. The same for the next two.
    pub title: String,
    pub artist: String,
    pub album: String,
    pub playing: bool,
    /// Seconds. `None` when nobody asked for it, or the player does not say.
    pub position: Option<u32>,
    pub length: Option<u32>,
    /// The number of its picture.
    pub cover: Option<u64>,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Playing {
    pub players: Vec<Player>,
    /// The one that is in use, as Windows sees it.
    pub current: Option<usize>,
    /// The files of the covers that were not among the last news. One that is no longer named can be forgotten.
    pub covers: Vec<(u64, Vec<u8>)>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Button {
    /// Or pause.
    Play,
    Next,
    Previous,
}

pub struct Media(Worker<Todo, Answer<Playing>>);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Todo {
    /// `Some(true)`: also how far the song is.
    Watch(Option<bool>),
    Press(Button),
    /// There are other players, or another one is in use.
    Players,
    /// Something about the player with this number.
    Song(u32),
    State(u32),
}

impl Media {
    /// `tell` gets the news, which is different each time.
    pub fn new(tell: impl Fn(Answer<Playing>) + Send + 'static) -> Media {
        Media(Worker::new("media", work, Box::new(tell)))
    }
    /// `None`: nobody shows it any more. `Some(true)`: somebody shows how far the song is.
    pub fn watch(&mut self, how: Option<bool>) {
        if how.is_some() || self.0.started() {
            self.0.send(Todo::Watch(how));
        }
    }
    /// For the player that is shown as in use, or that Windows sees so, whether anybody watches or not.
    pub fn press(&mut self, b: Button) {
        self.0.send(Todo::Press(b));
    }
}

struct Desk {
    own: Sender<Todo>,
    tell: Tell<Answer<Playing>>,
    watch: Option<bool>,
    list: Option<List>,
    held: Vec<Held>,
    numbers: u32,
    last: Option<Playing>,
    /// When to ask for the list again that Windows did not give.
    again: Option<Instant>,
    /// When to look once more at the players.
    look: Option<Instant>,
}

impl Desk {
    fn begin(&mut self) {
        match List::new(&self.own) {
            Ok(l) => (self.list, self.again) = (Some(l), None),
            Err(e) => {
                self.again = Some(Instant::now() + TRY_AGAIN);
                (self.tell)(Err(format!("Windows does not say what is playing (error {:#x})", e.code().0)));
            }
        }
        self.players();
    }

    fn end(&mut self) {
        // First those who listen, then the list.
        self.held.clear();
        (self.list, self.last, self.again, self.look) = (None, None, None, None);
    }

    fn players(&mut self) {
        let Some(list) = &self.list else { return };
        self.held.clear();
        for s in list.sessions() {
            self.numbers += 1;
            let mut one = Held::new(s, self.numbers, &self.own);
            one.follow_time(self.watch == Some(true), &self.own);
            self.held.push(one);
        }
    }

    fn all(&mut self, todo: &[Todo]) {
        if self.watch.is_none() {
            return;
        }
        if todo.contains(&Todo::Players) {
            self.players();
        }
        for h in &mut self.held {
            let song = todo.contains(&Todo::Song(h.number));
            if song {
                h.read_song();
                self.look = Some(Instant::now() + LOOK_ONCE_MORE);
            }
            if song || todo.contains(&Todo::State(h.number)) {
                h.read_state();
            }
        }
    }

    fn say(&mut self) {
        let (Some(list), Some(position)) = (&self.list, self.watch) else { return };
        let now = clock();
        let players: Vec<Player> = self.held.iter().map(|h| h.player(position, now)).collect();
        let current = list.in_use(&self.held);
        if self.last.as_ref().is_some_and(|l| (&l.players, l.current) == (&players, current)) {
            return;
        }
        let known: BTreeSet<u64> =
            self.last.iter().flat_map(|l| &l.players).filter_map(|p| p.cover).collect();
        let mut covers: Vec<(u64, Vec<u8>)> = vec![];
        for (id, bytes) in self.held.iter_mut().filter_map(|h| h.cover.as_mut()) {
            // The file has done its work once it was handed on. It can be megabytes.
            let bytes = std::mem::take(bytes);
            if !known.contains(id) && !bytes.is_empty() && !covers.iter().any(|c| c.0 == *id) {
                covers.push((*id, bytes));
            }
        }
        self.last = Some(Playing { players: players.clone(), current, covers: vec![] });
        (self.tell)(Ok(Playing { players, current, covers }));
    }

    /// How long nothing will happen by itself.
    fn next(&self) -> Option<Duration> {
        let now = Instant::now();
        let until = |t: Instant| t.saturating_duration_since(now);
        let clock = clock();
        let ticks = self.held.iter().filter(|_| self.watch == Some(true)).filter_map(|h| h.next(clock));
        ticks.chain(self.again.map(until)).chain(self.look.map(until)).min()
    }

    fn press(&self, b: Button) {
        // The one that is shown, also when another one began a moment ago.
        let shown = self.last.as_ref().and_then(|l| self.held.get(l.current?)).map(|h| h.session.clone());
        // Whoever presses need not show anything.
        let made = if self.list.is_none() { List::new(&self.own).ok() } else { None };
        let list = self.list.as_ref().or(made.as_ref());
        let in_use = || list?.manager.GetCurrentSession().ok();
        let Some(s) = shown.or_else(in_use) else { return };
        // A player says no when it has no next song. There is nothing to do about that.
        let _ = wait(match b {
            Button::Play => s.TryTogglePlayPauseAsync(),
            Button::Next => s.TrySkipNextAsync(),
            Button::Previous => s.TrySkipPreviousAsync(),
        });
    }
}

fn work(line: Receiver<Todo>, own: Sender<Todo>, tell: Tell<Answer<Playing>>) {
    let _ = unsafe { CoInitializeEx(None, COINIT_MULTITHREADED) };
    let mut d = Desk {
        own,
        tell,
        watch: None,
        list: None,
        held: vec![],
        numbers: 0,
        last: None,
        again: None,
        look: None,
    };
    loop {
        let first = match d.next() {
            Some(t) => line.recv_timeout(t),
            None => line.recv().map_err(|_| RecvTimeoutError::Disconnected),
        };
        let mut todo = vec![];
        match first {
            Err(RecvTimeoutError::Disconnected) => return,
            Err(RecvTimeoutError::Timeout) => {}
            Ok(t) => {
                // Buttons and the first look do not wait.
                if !matches!(t, Todo::Press(_) | Todo::Watch(_)) {
                    std::thread::sleep(GATHER);
                }
                todo.push(t);
                todo.extend(line.try_iter());
            }
        }
        for t in &todo {
            match t {
                Todo::Press(b) => d.press(*b),
                Todo::Watch(None) => {
                    d.watch = None;
                    d.end();
                }
                Todo::Watch(how) => {
                    d.watch = *how;
                    if d.list.is_none() {
                        d.begin();
                    }
                    d.held.iter_mut().for_each(|h| h.follow_time(*how == Some(true), &d.own));
                }
                _ => {}
            }
        }
        let now = Instant::now();
        if d.again.is_some_and(|t| t <= now) {
            d.begin();
        }
        if d.look.is_some_and(|t| t <= now) {
            d.look = None;
            d.held.iter_mut().for_each(Held::read_state);
        }
        d.all(&todo);
        d.say();
    }
}
