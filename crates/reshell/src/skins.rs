//! Which skins there are on the screens: switching them on and off, choosing one to look at in the control panel,
//! and what to show when none of them works.
//!
//! Switching and choosing are two things. The chosen skin is the one the control panel is about, on or off. Each
//! skin that is on has a desk of its own, so what goes wrong in one stays there.
use crate::act::Clock;
use crate::app::App;
use crate::desk::{Desk, Seat};
use crate::explorer;
use crate::hand::Hold;
use crate::load;
use crate::menu;
use crate::permit::Wish;
use crate::terminal;
use crate::theme;
use crate::watch;
use reshell_skin::{Change, Files};
use std::path::{Path, PathBuf};

/// So many can be on at the same time. Each reads its own files and draws its own panels; nobody needs more, and
/// without a limit a slip could fill the screens.
pub const MOST: usize = 12;

pub fn too_many() -> String {
    format!("Not more than {MOST} skins can be on at the same time. Switch one off first.")
}

/// What decides whether a skin is shown.
struct State {
    number: usize,
    read: bool,
    ever: bool,
}

/// The skin whose place the built-in one takes: the first, when none that is on has ever worked. Otherwise there
/// is something to be seen, and a skin that does not work shows nothing but its message.
fn stand_in(on: &[State]) -> Option<usize> {
    let hopeless = on.iter().all(|s| s.read && !s.ever);
    on.iter().map(|s| s.number).min().filter(|_| hopeless)
}

impl App {
    pub fn new_desk(&mut self, file: PathBuf, on: bool) -> Desk {
        self.numbers += 1;
        let colors = self.themes.colors_for(&file);
        let mut d = Desk::new(file, self.fallback.clone(), self.numbers);
        (d.on, d.zoom, d.through) = (on, self.zooms.factor(&d.file), self.goes_through(&d.file));
        d.live.set_theme(&colors);
        // The skin file with everything beside it is read now, and again after each change.
        match watch::start(d.file.clone()) {
            Ok(w) => d.watch = Some(w),
            Err(e) => eprintln!("Changes to {} will not be noticed: {e}", d.file_name),
        }
        d
    }

    /// The folder of the skin at hand was read.
    pub fn file(&mut self, read: Files) {
        (self.news_for_panel, self.settle) = (true, true);
        // Only the chosen skin can be in the editor.
        let read = if self.away { read } else { self.with_edits(read) };
        let d = &mut self.desk;
        let change = d.live.offer(read, &reshell_script::check);
        (d.read, d.untold) = (true, true);
        d.ever |= d.live.problems().is_none();
        match d.live.problems() {
            Some(p) if change != Change::Nothing => {
                terminal::complain(format!("{} was not applied:\n{p}", d.file_name));
            }
            None if change != Change::Nothing => println!("{} applied", d.file_name),
            _ => {}
        }
        if change != Change::Nothing && d.live.problems().is_none() {
            d.live.left_out().iter().for_each(|l| println!("  {}", l.what));
        }
        if !self.away {
            self.check_editor();
        }
        if change == Change::Skin {
            self.desk.images.forget();
            self.desk.letters.forget();
            self.desk.look_up_needs();
            if self.desk.shown {
                self.start_skin();
            } else {
                self.fill_in();
            }
        }
    }

    /// The person has filled something in for the skin at hand.
    pub fn answers_changed(&mut self) {
        if self.desk.shown {
            self.start_skin();
        } else {
            self.fill_in();
        }
        self.news_for_panel = true;
    }

    /// The skin at hand is new or another one: what still means something stays, and its scripts begin again.
    fn start_skin(&mut self) {
        self.fill_in();
        let d = &mut self.desk;
        d.session.adopt(d.live.skin());
        d.session.start_over();
        self.recall_values();
        let d = &mut self.desk;
        d.say_undoable();
        (d.hold, d.clock) = (Hold::default(), Clock::default());
        // The same text in another font is new content, which the scenes cannot tell.
        (d.changed, d.repaint) = (true, true);
        self.data.time = load::time();
        self.desk.feeding.clear();
        // It may ask for something else now.
        let skin = self.desk.live.skin();
        let said = |w: Wish| self.desk.permits.said(&w).unwrap_or_default();
        let (answer, clips) =
            (said(Wish::Skin(skin.asks.clone())), skin.clipboard.and_then(|c| said(Wish::Clips(c))));
        let search = said(Wish::Search(skin.search.clone()));
        self.leave.stale = true;
        self.desk.answered(answer);
        // Without a yes it opens as ever, and asks.
        if std::mem::take(&mut self.desk.quiet)
            && let Some(name) = explorer::allowed_panel(&self.desk)
        {
            self.desk.session.stay_closed(&name);
        }
        self.desk.answered_clips(clips);
        self.desk.answered_search(search.filter(|_| !self.desk.live.skin().search.is_empty()));
        self.hear(None);
        if self.desk.twin.is_none() {
            self.recall_places();
        }
        self.start_scripts();
    }

    /// Something was switched, or files were read: bring up what belongs on the screens, and take away the rest.
    pub fn settle_skins(&mut self) -> windows::core::Result<()> {
        let on: Vec<State> = (self.skins().filter(|d| d.on))
            .map(|d| State { number: d.number, read: d.read, ever: d.ever })
            .collect();
        let stand_in = stand_in(&on);
        self.at_skins(|a| {
            let d = &mut a.desk;
            let show = d.on && (d.ever || stand_in == Some(d.number));
            // The message says what is shown instead.
            d.untold = true;
            match (d.shown, show) {
                (false, true) => {
                    (d.shown, d.starting) = (true, true);
                    a.start_skin();
                }
                (true, false) => {
                    d.clear();
                    let timer = d.timer();
                    a.stop(timer);
                }
                _ => {}
            }
            Ok(())
        })?;
        // Most of them may have another theme now.
        self.dress_panel();
        for done in [self.follow_shortcut(), self.follow_windows_key(), self.follow_alt_tab()] {
            if let Err(e) = done {
                menu::tell(self.control.0, &e);
            }
        }
        Ok(())
    }

    /// The files of all skins that are on, in the order in which they were switched on.
    pub fn switched_on(&self) -> Vec<PathBuf> {
        let all =
            self.seats().into_iter().filter_map(|s| self.desk_at(s)).filter(|d| d.on && d.twin.is_none());
        all.map(|d| d.file.clone()).collect()
    }

    /// Switch a skin on or off, and remember that for the next start.
    pub fn switch_skin(&mut self, file: &Path, on: bool) -> Result<(), String> {
        let seat = self.seat(|d| !d.own && d.file == file);
        if on == seat.and_then(|s| self.desk_at(s)).is_some_and(|d| d.on) {
            return Ok(());
        }
        if on && self.switched_on().len() >= MOST {
            return Err(too_many());
        }
        self.end_twins(file);
        // Without them it can be in another seat.
        let seat = self.seat(|d| !d.own && d.file == file);
        println!("{} {}", if on { "Showing" } else { "Taking away" }, file.display());
        match seat {
            // The chosen one stays chosen.
            Some(Seat::Chosen) => {
                self.end_editor();
                self.numbers += 1;
                self.stop(self.desk.timer());
                (self.desk.on, self.desk.number) = (on, self.numbers);
            }
            Some(Seat::Rest(i)) => {
                let gone = self.rest.remove(i);
                self.stop(gone.timer());
            }
            _ => {
                let new = self.new_desk(file.into(), true);
                self.rest.push(new);
            }
        }
        (self.settle, self.news_for_panel) = (true, true);
        self.decided(file);
        let kept = self.remember_skins();
        self.follow_safe();
        kept
    }

    /// Look at this skin in the control panel. Nothing changes on the screens.
    pub fn choose_skin(&mut self, file: &Path) {
        if self.desk.file == file {
            return;
        }
        self.end_editor();
        match self.seat(|d| !d.own && d.file == file) {
            Some(Seat::Rest(i)) => std::mem::swap(&mut self.desk, &mut self.rest[i]),
            _ => {
                let new = self.new_desk(file.into(), false);
                self.rest.push(std::mem::replace(&mut self.desk, new));
            }
        }
        // Nobody looks at the last one any more.
        self.rest.retain(|d| d.on);
        self.news_for_panel = true;
    }

    /// The control panel was closed: from now on, only what is on the screens counts.
    pub fn forget_skin_that_is_off(&mut self) {
        if !self.desk.on
            && let Some(first) = self.switched_on().into_iter().next()
        {
            self.choose_skin(&first);
        }
    }

    /// Put this copy in the place of the chosen skin, which it looks like.
    pub fn put_in_place(&mut self, copy: PathBuf) -> Result<(), String> {
        self.end_editor();
        self.end_twins(&self.desk.file.clone());
        self.kept.copy(&self.desk.file, &copy);
        // Its folder is there already. Without the answers it is still a good copy.
        if let Err(e) = self.answers.copy(&self.desk.file, &copy) {
            menu::tell(self.control.0, &e);
        }
        self.places_changed();
        // The theme comes along, also that of its pack: the one of the copy, if it was one of the skin's own.
        let its = theme::copied(self.themes.counts(&self.desk.file), &self.desk.file, &copy);
        if let Some(pick) = its {
            self.themes.set_pick(&copy, Some(pick));
        }
        let from = self.desk.file.clone();
        let seen = self.copy_zoom(&from, &copy).and(self.choose_through(&copy, self.goes_through(&from)));
        if let Err(e) = seen {
            menu::tell(self.control.0, &e);
        }
        let mut new = self.new_desk(copy, self.desk.on);
        new.number = self.desk.number;
        self.stop(new.timer());
        self.desk = new;
        (self.settle, self.news_for_panel) = (true, true);
        self.remember_picks()?;
        self.remember_skins()
    }

    pub fn remember_skins(&self) -> Result<(), String> {
        let mut settings = self.takeover.settings()?;
        settings.skins = Some(self.skins_to_keep());
        self.takeover.write(&settings)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_built_in_skin_only_comes_when_nothing_else_can_be_seen() {
        let of = |all: &[(usize, bool, bool)]| {
            let all: Vec<State> = all.iter().map(|s| State { number: s.0, read: s.1, ever: s.2 }).collect();
            stand_in(&all)
        };
        assert_eq!(of(&[]), None);
        assert_eq!(of(&[(4, true, false), (2, true, false)]), Some(2), "in the place of the first");
        assert_eq!(of(&[(2, true, false), (4, true, true)]), None, "the other one works");
        assert_eq!(of(&[(2, true, false), (4, false, false)]), None, "the other one may still work");
    }
}
