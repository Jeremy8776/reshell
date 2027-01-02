//! Asks Windows for what the data sources of skins show: performance counters, what is playing,
//! the names in folders, files by a part of their name, notifications, the texts in Windows' clipboard history, how loud the sound is, how loud each program and device is, how full the batteries of mice and headsets are, and whether something answers a ping. JSON, feeds and pictures from the web it gets itself, and it runs the programs of the person that say something.
//!
//! It knows nothing about skins. Whoever uses it says what is wanted now, and gets the news on the thread that found
//! it. Each kind has a thread of its own, which starts with the first question and sleeps while nothing is wanted.
//!
//! Invariants:
//! - Only `web`, `books`, `signing` and `ping` go online, and only to hosts that it is given by name. See `fetch` and `wire`.
//! - Nothing here writes to the disk or changes anything on the computer, apart from the buttons of a
//!   player in [`Media::press`], the sound in [`Mixer`], from [`Notices::dismiss`], [`Notices::expire`] and [`press_notice`], and from what [`Clips`] does when it is told to.
//! - `batteries` asks mice, headsets and so on how full they are, and sends them nothing else.
//! - Only `helper` starts a program: one that it is given by its whole path, and that ends with Reshell in any case.
//! - No file is ever opened but the ones that `books` is given by name, which the person has chosen. No file in a folder is, and nothing outside the folder that was asked for is read. See `listing` and `search`.
//! - Of the sound of the computer only numbers from 0 to 1 leave `sound`. It is never kept.
//! - A player that hangs holds up its own kind for a few seconds at most, and nobody else.
//! - What is playing is told to whoever asked and to nobody else. It is in no message about an error. The same for
//!   the names of files, for what notifications say and for what was copied.
mod alarm;
mod ask_wire;
mod asks;
mod batteries;
mod binned;
mod books;
mod clips;
mod counters;
mod drives;
mod entries;
mod far;
mod feed;
mod fetch;
mod folders;
mod groups;
mod helper;
mod json;
mod lanes;
mod listing;
mod media;
mod mixer;
mod new_files;
mod notices;
mod order;
mod paths;
mod pdh;
mod person;
mod ping;
mod players;
mod pressing;
mod proxy;
mod search;
mod signing;
mod sound;
mod sound_out;
mod spectrum;
mod stamp;
mod toast_buttons;
mod toast_press;
mod toast_store;
mod wait;
mod way;
mod web;
mod wire;

pub use ask_wire::{MOST_ANSWERS, Question};
pub use asks::{AskNews, Asks, Reply, ask, door};
pub use batteries::{Batteries, Battery, Powered};
pub use binned::{Binned, RECYCLE_BIN, came_from};
pub use books::{Books, BooksNews, Place};
pub use clips::{Clip, ClipNews, Clips, LONGEST_CLIP, MOST_CLIPS, Shrunk, plain as plain_clip};
pub use counters::{Counter, Counters, Join, Reading};
pub use drives::{COMPUTER, Disk};
pub use fetch::Trouble;
pub use folders::Folders;
pub use groups::FILTERS;
pub use helper::{Doing, Helper, HelperNews, HelperProgram, HelperState, Helpers, mark, program};
pub use json::{Cut, Fact, Facts, Found, Path};
pub use listing::{Held, Item, Kind, Listing, Look, MOST as MOST_FILES, Sort, hold, local, plain};
pub use media::{Button, Media, Player, Playing};
pub use mixer::{Mixed, Mixer, Voice, once as outputs};
pub use new_files::{NewKind, Start, new_kinds, new_name, start_of};
pub use notices::{Notice, Noticed, Notices, Program, clock, notices_refused};
pub use paths::{Paths, path_of};
pub use ping::Pings;
pub use pressing::press_notice;
pub use proxy::{PROXY_SETTING, use_proxy};
pub use search::{Hit, Hits, MOST_BELOW, MOST_HITS, Quest, Rank, Searches};
pub use signing::{Account, SigningIn, client_in, sign_in, withdraw};
pub use sound::{Loudness, MOST_BANDS, Sound};
pub use stamp::Stamp;
pub use toast_buttons::{Answers, MOST_BUTTONS, ToastButton, Way, answers};
pub use toast_press::{activator, press};
pub use toast_store::{Kept, ToastStore};
pub use way::{is_bin, is_far, server_in, way_of, written};
pub use web::{Page, Picture, Read, Web, WebNews, ask_once};

use std::sync::mpsc::{Receiver, Sender, channel};

/// What came of a question, or why nothing did, in a sentence for people.
pub type Answer<T> = Result<T, String>;

/// How long to leave something alone that did not work.
const TRY_AGAIN: std::time::Duration = std::time::Duration::from_secs(60);

type Tell<N> = Box<dyn Fn(N) + Send>;

/// A thread that starts with the first message.
struct Worker<T, N> {
    line: Option<Sender<T>>,
    /// Until it has started.
    begin: Option<(&'static str, Work<T, N>, Tell<N>)>,
}

/// Gets a way to leave messages for itself, for the callbacks of Windows.
type Work<T, N> = fn(Receiver<T>, Sender<T>, Tell<N>);

impl<T: Send + 'static, N: 'static> Worker<T, N> {
    fn new(name: &'static str, work: Work<T, N>, tell: Tell<N>) -> Worker<T, N> {
        Worker { line: None, begin: Some((name, work, tell)) }
    }
    fn send(&mut self, what: T) {
        if let Some((name, work, tell)) = self.begin.take() {
            let (tx, rx) = channel();
            let own = tx.clone();
            let made = std::thread::Builder::new().name(name.into()).spawn(move || work(rx, own, tell));
            self.line = made.ok().map(|_| tx);
        }
        if let Some(l) = &self.line {
            let _ = l.send(what);
        }
    }
    fn started(&self) -> bool {
        self.line.is_some()
    }
}
