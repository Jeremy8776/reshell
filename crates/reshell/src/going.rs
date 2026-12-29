//! Finds the folder that somebody has named or typed for a panel, such as "Downloads" or a path in an address bar.
//!
//! Invariants:
//! - It is looked for on a thread of its own, because a disk that sleeps answers late.
//! - Only a source that the person lets see the whole computer goes anywhere by name.
//! - The last one that was asked for counts. An answer that comes late does not take the panel elsewhere.
use crate::app::App;
use crate::events::{Event, post};
use crate::menu;
use reshell_skin::{COMPUTER, Origin, Whither};
use reshell_sources::way_of;
use std::sync::atomic::{AtomicU64, Ordering};

/// Each question gets the next number.
static LAST: AtomicU64 = AtomicU64::new(0);

/// What was found.
#[derive(Debug)]
pub struct Arrived {
    number: u64,
    /// The number of the desk.
    desk: usize,
    panel: String,
    feed: String,
    into: Whither,
    way: Result<Vec<String>, String>,
}

impl App {
    /// `"go name …"` in a panel of the skin at hand.
    pub fn go_to(&mut self, panel: String, feed: String, to: String, into: Whither) {
        let Some(from) = self.desk.live.skin().feed(&feed).map(|f| &f.from) else { return };
        let all = matches!(from, Origin::Folder { folder, .. } if folder == COMPUTER);
        if !all || !self.desk.may_see(from) {
            return;
        }
        let (number, desk) = (LAST.fetch_add(1, Ordering::Relaxed) + 1, self.desk.number);
        let find = move || {
            let way = way_of(&to);
            post(Event::Arrived(Box::new(Arrived { number, desk, panel, feed, into, way })));
        };
        if let Err(e) = std::thread::Builder::new().name("going".into()).spawn(find) {
            eprintln!("{e}");
        }
    }

    pub fn arrived(&mut self, a: Arrived) -> windows::core::Result<()> {
        if a.number != LAST.load(Ordering::Relaxed) {
            return Ok(());
        }
        let way = match a.way {
            Ok(way) => way,
            Err(e) => {
                menu::tell(self.control.0, &e);
                return Ok(());
            }
        };
        // The skin may have been switched off or changed meanwhile.
        let Some(seat) = self.seat(|d| !d.own && d.number == a.desk) else { return Ok(()) };
        self.at(seat, |app| {
            let d = &mut app.desk;
            if d.live.skin().feed(&a.feed).is_some_and(|f| d.may_see(&f.from)) {
                d.session.arrive(&a.panel, &a.feed, way, a.into);
                d.changed = true;
                app.effects_now();
            }
            Ok(())
        })
    }
}
