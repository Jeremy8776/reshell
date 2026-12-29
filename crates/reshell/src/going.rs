//! Finds the folder that somebody has named or typed for a panel, such as "Downloads" or a path in an address bar.
//!
//! Invariants:
//! - It is looked for on a thread of its own, because a disk that sleeps answers late, and another computer perhaps never.
//! - Only a source that the person lets see the whole computer goes anywhere by name.
//! - Another computer is asked nothing before the person has said yes to just that one: Windows signs in there with their account.
//! - The last one that was asked for counts. An answer that comes late does not take the panel elsewhere, and neither does one
//!   after the person has gone on by themselves.
use crate::app::App;
use crate::desk::Desk;
use crate::events::{Event, post};
use crate::menu;
use crate::permit::Wish;
use crate::use_file;
use reshell_skin::{COMPUTER, NETWORK, Origin, RECYCLE_BIN, Whither};
use reshell_sources::{is_far, server_in, way_of, written};
use std::path::Path;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::mpsc::channel;
use std::time::Duration;

/// Each question gets the next number.
static LAST: AtomicU64 = AtomicU64::new(0);
/// How long the mouse can wait for another computer without anybody noticing.
const SOON: Duration = Duration::from_millis(300);

const NOT_THERE: &str = "This skin does not go to other computers. Windows Explorer does.";

/// Who has asked.
#[derive(Clone, Debug)]
pub struct Asker {
    /// The number of the desk.
    desk: usize,
    panel: String,
    feed: String,
    /// What it showed then.
    from: Vec<String>,
}

/// What was found.
#[derive(Debug)]
pub struct Arrived {
    number: u64,
    who: Asker,
    into: Whither,
    way: Result<Vec<String>, String>,
}

/// Whether the other computer answers at once, if this is on one. `other`: something that is carried there. Elsewhere it is always yes.
pub fn answers_soon(root: &str, inside: &[String], other: Option<&Path>) -> bool {
    let far =
        |p: &Path| p.to_str().is_some_and(|p| p.starts_with(r"\\") || is_far(&[p.chars().take(2).collect()]));
    let mut all: Vec<_> = other.filter(|p| far(p)).map(Path::to_path_buf).into_iter().collect();
    if root == COMPUTER && is_far(inside) {
        all.push(written(inside).into());
    }
    if all.is_empty() {
        return true;
    }
    let (tx, rx) = channel();
    let look = move || _ = tx.send(all.iter().all(|p| p.symlink_metadata().is_ok()));
    let begun = std::thread::Builder::new().name("far".into()).spawn(look).is_ok();
    begun && rx.recv_timeout(SOON) == Ok(true)
}

impl Desk {
    fn sees(&self, folder: &str) -> bool {
        self.live.skin().asks.folders.iter().any(|f| f == folder)
    }

    /// Whether the skin can go to other computers at all.
    pub fn goes_far(&self) -> bool {
        self.sees(NETWORK)
    }

    /// Whether a panel that shows the whole computer may show this folder, as far as the person has said by now.
    pub fn may_go(&self, way: &[String]) -> Result<(), &'static str> {
        let bin = way.first().is_some_and(|n| n == RECYCLE_BIN);
        if bin && !self.sees(RECYCLE_BIN) {
            return Err("This skin does not look into the Recycle Bin.");
        }
        if !is_far(way) {
            return Ok(());
        }
        // A disk that is a folder of another computer has been connected by the person before.
        let named = way.first().filter(|n| n.starts_with(r"\\"));
        let yes = |s: &String| self.permits.said(&Wish::Server(s.clone())) == Ok(Some(true));
        if self.goes_far() && named.is_none_or(yes) { Ok(()) } else { Err(NOT_THERE) }
    }
}

impl App {
    /// `"go name …"` in a panel of the skin at hand.
    pub fn go_to(&mut self, panel: String, feed: String, to: String, into: Whither) {
        let Some(from) = self.desk.live.skin().feed(&feed).map(|f| &f.from) else { return };
        let all = matches!(from, Origin::Folder { folder, .. } if folder == COMPUTER);
        if !all || !self.desk.may_see(from) {
            return;
        }
        if let Some(server) = server_in(&to) {
            if !self.desk.goes_far() {
                return menu::tell(self.control.0, NOT_THERE);
            }
            // After a yes it goes on from here.
            let wish = Wish::Server(server.clone());
            if self.desk.permits.said(&wish) == Ok(Some(false)) {
                let what = format!(
                    "You do not let this skin go to {server}. You can change that in the control panel."
                );
                return menu::tell(self.control.0, &what);
            }
            if !self.may(wish, false) {
                return;
            }
        }
        let number = LAST.fetch_add(1, Ordering::Relaxed) + 1;
        let from = self.desk.session.place(&panel, &feed).to_vec();
        let who = Asker { desk: self.desk.number, panel, feed, from };
        self.asking(Some(who.clone()));
        let find = move || {
            let way = way_of(&to);
            post(Event::Arrived(Box::new(Arrived { number, who, into, way })));
        };
        if let Err(e) = std::thread::Builder::new().name("going".into()).spawn(find) {
            eprintln!("{e}");
            self.asking(None);
        }
    }

    /// Tell the panel that waits for a folder that it does, and the one before that it does not any more.
    fn asking(&mut self, who: Option<Asker>) {
        for (w, yes) in std::mem::replace(&mut self.goer, who.clone())
            .map(|w| (w, false))
            .into_iter()
            .chain(who.map(|w| (w, true)))
        {
            if let Some(d) = self.desks_mut().find(|d| !d.own && d.number == w.desk) {
                d.session.going(&w.panel, &w.feed, yes);
                d.changed = true;
            }
        }
    }

    pub fn arrived(&mut self, a: Arrived) -> windows::core::Result<()> {
        if a.number != LAST.load(Ordering::Relaxed) {
            return Ok(());
        }
        self.asking(None);
        let Asker { desk, panel, feed, from } = a.who;
        // The skin may have been switched off or changed meanwhile.
        let Some(seat) = self.seat(|d| !d.own && d.number == desk) else { return Ok(()) };
        self.at(seat, |app| {
            let d = &mut app.desk;
            // The person did not wait.
            if a.into == Whither::Here && d.session.place(&panel, &feed) != from {
                return Ok(());
            }
            let way = a.way.and_then(|way| d.may_go(&way).map(|_| way).map_err(String::from));
            match way {
                Err(e) => menu::tell(app.control.0, &e),
                Ok(way) if d.live.skin().feed(&feed).is_some_and(|f| d.may_see(&f.from)) => {
                    d.session.arrive(&panel, &feed, way, a.into);
                    d.changed = true;
                    app.effects_now();
                }
                Ok(_) => {}
            }
            Ok(())
        })
    }

    /// `"explorer name"`: the folder that is shown there, in Windows' own Explorer.
    pub fn in_explorer(&mut self, feed: &str, place: &[String]) {
        let Some(from) = self.desk.live.skin().feed(feed).map(|f| &f.from) else { return };
        let all = matches!(from, Origin::Folder { folder, .. } if folder == COMPUTER);
        if !all || !self.allowed() || !self.desk.permits.not_too_often() {
            return;
        }
        self.expect_window();
        crate::explorer::spare_next();
        use_file::in_explorer(match place {
            [] => "shell:MyComputerFolder".into(),
            [one] if one == RECYCLE_BIN => "shell:RecycleBinFolder".into(),
            way => written(way),
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_is_here_waits_for_nobody() {
        let way = |w: &[&str]| w.iter().map(|n| n.to_string()).collect::<Vec<_>>();
        assert!(answers_soon(COMPUTER, &way(&["C:", "no such folder"]), None));
        assert!(answers_soon("Desktop", &way(&[r"\\nas"]), Some(Path::new(r"C:\a"))));
        let begun = std::time::Instant::now();
        // An address that is kept for examples, where nobody ever answers.
        assert!(!answers_soon(COMPUTER, &way(&[r"\\192.0.2.1", "a"]), None));
        assert!(begun.elapsed() < Duration::from_secs(2));
    }
}
