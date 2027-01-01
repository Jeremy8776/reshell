//! Opens folders in a window of a skin (`explorer = "files"` in a panel) in place of Windows Explorer. The person has to switch
//! that on in the settings of the control panel; a skin can only say which of its panels is for it. The design is in
//! `docs/EXPLORER.md`.
//!
//! Invariants:
//! - Nothing in Windows is changed for it: no registry, no key, no code in Explorer. When Reshell ends in any way, Explorer
//!   opens folders as ever.
//! - A window of Explorer closes only when ours is there with the same folder. In every other case it shows itself.
mod ask;
mod choice;
pub mod entry;
mod held;
mod watch;
pub mod window;

use crate::app::App;
use crate::apps;
use crate::desk::{Desk, Seat};
use crate::menu;
use held::Stage;
use reshell_skin::Skin;
use watch::Watch;
use windows::core::Result as Done;

pub use choice::{STAYS, UNCHANGED};
pub use watch::spare_next;
pub use window::repair;

/// What the watching threads have to say.
#[derive(Debug)]
pub enum News {
    /// This window of Explorer has a folder in it that ours can show. The way there begins at the disk. `chosen`: the files
    /// that a program wants the person to see in it.
    Found { window: isize, way: Vec<String>, chosen: Vec<String> },
    /// One that was told to close is gone.
    Closed,
    /// The guard has ended. `soon`: it did not last, and another one would not either.
    GuardGone { soon: bool },
    /// It cannot work.
    Failed(String),
}

#[derive(Default)]
pub struct Folders {
    /// The setting.
    pub wanted: bool,
    /// There only while a skin has a use for it, and may see the folders.
    watch: Option<Watch>,
    /// It did not work, and is not tried again until the person switches it on anew.
    failed: bool,
    /// The window of Explorer that ours is just taking the place of.
    next: Option<isize>,
    /// The person has clicked the entry of our window among the programs.
    clicked: bool,
    /// It has to come to the front as soon as it is there.
    to_front: bool,
}

impl Folders {
    /// This window is see-through, and about to go or to be given back. Nobody has to know about it yet.
    pub fn holds(&self, window: isize) -> bool {
        self.watch.as_ref().is_some_and(|w| w.held.holds(window))
    }
    /// Reshell quits: what is in our hands goes back.
    pub fn end(&mut self) {
        self.watch = None;
    }
}

/// The panel that opens in place of Explorer, and the name of its source.
pub fn panel(skin: &Skin) -> Option<(usize, &str)> {
    skin.panels.iter().enumerate().find_map(|(i, p)| Some((i, p.explorer.as_deref()?)))
}

/// The name of that panel, if the person lets the skin see the folders.
pub fn allowed_panel(d: &Desk) -> Option<String> {
    let skin = d.live.skin();
    let (i, feed) = panel(skin)?;
    skin.feed(feed).filter(|f| d.may_see(&f.from)).map(|_| skin.panels[i].name.clone())
}

impl App {
    /// The skin that opens folders. When several have a panel for it, the one that was on first does.
    pub fn answers_folders(&self) -> Option<Seat> {
        self.seat(|d| d.shown && !d.own && allowed_panel(d).is_some())
    }
    /// The window of it that the person used last.
    fn folder_window(&self) -> Option<Seat> {
        let seat = self.answers_folders()?;
        let name = allowed_panel(self.desk_at(seat)?)?;
        Some(self.last_used(seat, &name))
    }
    /// That one, or the one that has no leave yet.
    fn our_window(&self) -> Option<Seat> {
        self.folder_window().or_else(|| self.could_answer_folders())
    }
    /// The one that would, if it was allowed to see them.
    pub fn could_answer_folders(&self) -> Option<Seat> {
        self.seat(|d| d.shown && !d.own && panel(d.live.skin()).is_some())
    }

    /// After the panels are up to date. Costs nothing when nothing has changed.
    pub fn follow_folders(&mut self) -> Done<()> {
        self.watch_folders();
        self.say_who_takes_folders();
        if std::mem::take(&mut self.folders.to_front) {
            self.folders_to_front()?;
        }
        self.folders.next.take().map_or(Ok(()), |w| self.replace(w))
    }

    /// Watch only while it is wanted and a skin has a use for it.
    fn watch_folders(&mut self) {
        let wanted = self.folders.wanted && !self.folders.failed && !self.holds_back();
        let want = wanted && self.answers_folders().is_some();
        if want == self.folders.watch.is_some() {
            return;
        }
        self.news_for_panel = true;
        self.folders.watch = None;
        if want {
            match crate::takeover::guard_command().and_then(Watch::start) {
                Ok(w) => self.folders.watch = Some(w),
                Err(e) => self.folders_failed(&e),
            }
        }
    }

    /// There is a new Explorer.
    pub fn renew_folders(&mut self) {
        if self.folders.watch.take().is_some() {
            self.watch_folders();
        }
    }

    fn folders_failed(&mut self, why: &str) {
        (self.folders.watch, self.folders.failed) = (None, true);
        menu::tell(self.control.0, &format!("Folders open in Windows' own Explorer: {why}"));
    }

    /// The person's decision, from the control panel.
    pub fn choose_folders(&mut self, on: bool) -> Result<(), String> {
        let mut settings = self.takeover.settings()?;
        settings.replace_explorer = on;
        self.takeover.write(&settings)?;
        (self.folders.wanted, self.folders.failed) = (on, false);
        Ok(())
    }

    pub fn folder_news(&mut self, n: News) -> Done<()> {
        match n {
            News::Found { window, way, chosen } => self.open_folder(window, way, chosen)?,
            // Until now Windows may have kept the keyboard with that one.
            News::Closed => self.folders_to_front()?,
            News::GuardGone { soon } if self.folders.watch.is_some() => {
                if soon {
                    self.folders_failed("the process that looks after its windows has ended");
                } else {
                    self.renew_folders();
                }
            }
            News::GuardGone { .. } => {}
            News::Failed(e) => self.folders_failed(&e),
        }
        Ok(())
    }

    /// Show this folder in our window. One that is open already gets a tab for it.
    fn open_folder(&mut self, window: isize, way: Vec<String>, chosen: Vec<String>) -> Done<()> {
        if !self.folders.holds(window) {
            // It took too long, and Explorer shows it.
            return Ok(());
        }
        let Some(seat) = self.folder_window() else { return Ok(()) };
        // Nobody is asked for a leave because a window has opened. Explorer shows it, as ever.
        if self.desk_at(seat).is_none_or(|d| d.may_go(&way).is_err()) {
            if let Some(w) = &self.folders.watch {
                w.held.give_back(window);
            }
            return Ok(());
        }
        self.at(seat, |a| {
            a.show_folder(way, chosen);
            Ok(())
        })?;
        self.folders.next = Some(window);
        Ok(())
    }

    /// Ours is on the screen now, so that one can go. The keyboard goes with it, if the person has not gone elsewhere.
    fn replace(&mut self, window: isize) -> Done<()> {
        if apps::in_front() == Some(window) {
            window::may_take_keys();
        }
        self.folders_to_front()?;
        let Some(w) = &self.folders.watch else { return Ok(()) };
        if w.held.step(window, Stage::Found, Stage::Closing) && !window::close(window) {
            w.held.give_back(window);
        }
        Ok(())
    }

    fn folders_to_front(&mut self) -> Done<()> {
        let Some(seat) = self.our_window() else { return Ok(()) };
        self.at(seat, |a| {
            let Some((p, _)) = panel(a.desk.live.skin()) else { return Ok(()) };
            if let Some(v) = a.desk.views.iter().find(|v| v.panel == p) {
                v.over_all();
                a.bring_up(p);
            }
            Ok(())
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_skin_names_the_panel_and_its_source() {
        let text = "[data.files]\nfrom='folder'\nfolder='Computer'\n[permissions]\nfolders=['Computer']\n[panel.a]\n[panel.b]\nwindow=true\nexplorer='files'\n";
        assert_eq!(panel(&reshell_skin::parse(text).unwrap()), Some((1, "files")));
        assert_eq!(panel(&reshell_skin::parse("[panel.a]\n").unwrap()), None);
    }
}
