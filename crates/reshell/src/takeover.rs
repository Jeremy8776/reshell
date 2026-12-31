//! Taking the place of the taskbar while the program runs: hiding it, and giving everything back. Room for panels is
//! kept in its place, or beside it while it shows. In the same way Windows' own icons on the
//! desktop. The design is in `docs/TASKBAR-RECOVERY.md`.
use crate::apps;
use crate::crashes;
use crate::events::{Event, post};
use crate::explorer;
use crate::home;
use crate::screens::Screen;
use crate::settings::Settings;
use crate::window::{self, Window};
use reshell_skin::{Edge as SkinEdge, Layer};
use reshell_taskbar::{
    self as taskbar, Claim, Desktop, Edge, Explorer, IconKeeper, Keeper, News, Note, State, Want,
};
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::atomic::{AtomicBool, Ordering::Relaxed};
use std::time::Duration;

/// Thickness of the strip that keeps the mouse from calling the taskbar, at 100% scale.
const COVER: f32 = 2.0;

fn note(folder: &Path) -> Note {
    Note(folder.join("taskbar-is-hidden.txt"))
}

fn icon_note(folder: &Path) -> Note {
    Note(folder.join("desktop-icons-are-hidden.txt"))
}

/// What a Reshell that is gone has left hidden. The one does not wait for the other to work.
fn give_all_back() -> Result<bool, String> {
    let folders = explorer::repair();
    let folder = home::folder();
    let bar = taskbar::give_back(&Explorer, &note(&folder));
    let icons = taskbar::give_icons_back(&Desktop, &icon_note(&folder));
    match (bar, icons) {
        (Ok(a), Ok(b)) => Ok(a || b || folders),
        (Err(a), Err(b)) => Err(format!("{a}\n{b}")),
        (Err(e), _) | (_, Err(e)) => Err(e),
    }
}

/// Reshell goes from this computer: what it has hidden comes back, exactly as it was. Unlike [`restore`] it changes nothing that the
/// person has chosen, such as a taskbar that they hide themselves, or our own settings.
pub fn give_back() -> Result<(), String> {
    give_all_back().map(|_| ())
}

/// The right to run. Two copies with the same folder would lie on top of each other. Free again when the program ends.
pub fn claim() -> Option<Claim> {
    Claim::new(&home::own("Bar"))
}

/// The first step of the guard: it starts the next one, so that nobody finds it below us.
pub fn guard() -> Result<(), String> {
    let mut next = Command::new(std::env::current_exe().map_err(|e| e.to_string())?);
    next.arg("--guard-waits");
    taskbar::step_out(next)
}

/// The guard's whole life after that. See [`taskbar::Guard`].
pub fn guard_waits() -> Result<(), String> {
    let ends = crashes::look_after();
    let done = taskbar::wait_and_give_back(give_all_back, claim).map(|_| ());
    crashes::looked_after(ends);
    done
}

/// The command to get the taskbar back at any time, whoever hid it, and the icons on the desktop if Reshell did.
pub fn restore() -> Result<(), String> {
    explorer::repair();
    let folder = home::folder();
    let bar = taskbar::show(&Explorer, &note(&folder));
    let icons = taskbar::give_icons_back(&Desktop, &icon_note(&folder));
    // A running Reshell sees this and stops hiding. Otherwise the next start must not hide them again.
    let kept = match Settings::read(&folder) {
        Ok(s) if !s.hide_taskbar && !s.hide_desktop_icons => Ok(()),
        read => Settings { hide_taskbar: false, hide_desktop_icons: false, ..read.unwrap_or_default() }
            .write(&folder),
    };
    bar.and(icons.map(|_| ())).and(kept)
}

static SESSION_IS_OVER: AtomicBool = AtomicBool::new(false);

pub fn session_is_over() -> bool {
    SESSION_IS_OVER.load(Relaxed)
}

/// The session ends, and Windows may stop us at any moment: the only thing that cannot wait. Windows allows five
/// seconds, and Explorer may not answer any more.
pub fn session_ends() {
    SESSION_IS_OVER.store(true, Relaxed);
    taskbar::within(Duration::from_secs(4), || drop(give_all_back()));
}

pub struct Takeover {
    folder: PathBuf,
    /// Dropped before the windows of its rooms.
    keeper: Keeper,
    icons: IconKeeper,
    /// What the keeper said last.
    state: State,
    asked: Vec<Want>,
    /// One for each room, also for those that the keeper has not given back yet.
    windows: Vec<Window>,
    covers: Vec<(isize, Window)>,
}

/// A panel that wants room at the edge of a screen, in pixels of the skin.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Reserve {
    pub screen: isize,
    pub edge: SkinEdge,
    pub thick: f32,
    pub margin: f32,
}

/// What starts a guard for this program. Whatever it was started for, it gives back everything that we have taken.
pub fn guard_command() -> Result<impl Fn() -> Command + Clone + Send + 'static, String> {
    let me = std::env::current_exe().map_err(|e| e.to_string())?;
    Ok(move || {
        let mut c = Command::new(&me);
        c.arg("--guard").env(crashes::VARIABLE, std::process::id().to_string());
        // It has to find the same folder, and the current one is another by now.
        if home::trying_out() {
            c.env(home::VARIABLE, home::folder());
        }
        c
    })
}

impl Takeover {
    /// Repairs what an earlier run may have left, and hides the taskbar and the icons if the settings say so. `safe`: hide nothing in this
    /// run, whatever they say. The text is what is wrong with the settings.
    pub fn new(safe: bool) -> Result<(Takeover, Option<String>), String> {
        let folder = home::folder();
        let (settings, wrong) = Settings::look(&folder).unwrap_or_else(|e| (Settings::default(), Some(e)));
        let guard = guard_command()?;
        // Each has a guard of its own, and every guard gives back everything.
        let icons =
            IconKeeper::start(Desktop, icon_note(&folder), guard.clone(), || post(Event::DesktopIcons))?;
        icons.begin(settings.hide_desktop_icons && !safe);
        let mut keeper = Keeper::start(Explorer, note(&folder), guard, || post(Event::Taskbar))?;
        keeper.begin(settings.hide_taskbar && !safe);
        let state = keeper.state();
        Ok((Takeover { folder, keeper, icons, state, asked: vec![], windows: vec![], covers: vec![] }, wrong))
    }

    pub fn on(&self) -> bool {
        self.state.on
    }

    /// Whose taskbar our covers have to stay above.
    pub fn below_covers(&self) -> Option<u32> {
        self.state.explorer.filter(|_| self.on()).and_then(apps::process)
    }

    /// The person's decision, from the menu. It is remembered for the next start.
    pub fn switch(&mut self, on: bool) {
        if on { self.keeper.hide() } else { self.keeper.show() }
    }
    /// Something about the taskbar may have changed.
    pub fn check(&mut self) {
        self.keeper.check();
        self.check_icons();
    }

    /// Windows' own icons on the desktop are hidden.
    pub fn icons_hidden(&self) -> bool {
        self.icons.on()
    }
    /// The person's decision. What comes of it is told with an event, and so is what `check_icons` finds.
    pub fn switch_icons(&self, hide: bool) {
        if hide { self.icons.hide() } else { self.icons.show() }
    }
    pub fn check_icons(&self) {
        self.icons.check();
    }
    pub fn icon_news(&self) -> Option<Result<(), String>> {
        self.icons.news().map(|n| self.heard(n, |s, on| s.hide_desktop_icons = on))
    }

    /// What has happened since the last time. `None`: nothing. An answer that took long comes as an event.
    pub fn news(&mut self) -> Option<Result<(), String>> {
        let news = self.keeper.news()?;
        let was = std::mem::replace(&mut self.state, self.keeper.state());
        if was.explorer != self.state.explorer {
            // The new taskbar would lie above the old ones.
            self.covers.clear();
        }
        Some(self.heard(news, |s, on| s.hide_taskbar = on))
    }

    /// Keep what was decided, and say what went wrong.
    fn heard(&self, news: News, set: impl FnOnce(&mut Settings, bool)) -> Result<(), String> {
        let keep = |on| {
            // A file that cannot be read is written anew: what it said about this must not stay.
            let mut s = self.settings().unwrap_or_default();
            set(&mut s, on);
            s.write(&self.folder)
        };
        let kept = news.remember.map_or(Ok(()), keep);
        news.problem.map_or(kept, Err)
    }
    /// The settings of the program, as they are in the file now.
    pub fn settings(&self) -> Result<Settings, String> {
        Settings::read(&self.folder)
    }
    pub fn write(&self, s: &Settings) -> Result<(), String> {
        s.write(&self.folder)
    }

    /// Keep room for the panels that want it, and tell the screens which part of them panels may use.
    pub fn arrange(
        &mut self,
        wanted: &[Reserve],
        mut screens: Vec<Screen>,
    ) -> windows::core::Result<Vec<Screen>> {
        let mut all: Vec<Want> = vec![];
        for (screen, edge, thick) in strips(wanted, &screens) {
            let Some(s) = screens.iter().find(|s| s.id == screen) else { continue };
            let before = self.asked.iter().find(|w| (w.screen, w.edge) == (screen, edge));
            let window = match before {
                Some(w) => w.window,
                None => {
                    let new = window::news_window()?;
                    let id = new.0.0 as isize;
                    self.windows.push(new);
                    id
                }
            };
            all.push(Want { screen, edge, full: s.full, thick, window });
        }
        if all != self.asked {
            self.asked = all;
            self.keeper.rooms(self.asked.clone());
            // When this took too long, the rest follows with the event.
            self.state = self.keeper.state();
        }
        let used = |w: &Window| {
            let id = w.0.0 as isize;
            self.asked.iter().any(|a| a.window == id) || self.state.rooms.iter().any(|r| r.window == id)
        };
        self.windows.retain(used);
        // Windows has worked out the usable parts again.
        for s in &mut screens {
            s.update();
            for r in self.state.rooms.iter().filter(|r| r.screen == s.id) {
                s.work = r.with(s.work);
            }
        }
        if self.on() {
            self.cover(&screens)?;
        } else {
            self.covers.clear();
        }
        Ok(screens)
    }

    /// Lay a strip along the bottom of each screen, where the taskbar waits for the mouse.
    // shortcut: always the bottom, where Windows 11 puts the taskbar. Ask Windows for its edge when a
    // Windows version lets people move it.
    fn cover(&mut self, screens: &[Screen]) -> windows::core::Result<()> {
        self.covers.retain(|c| screens.iter().any(|s| s.id == c.0));
        for s in screens {
            if !self.covers.iter().any(|c| c.0 == s.id) {
                self.covers.push((s.id, window::cover_window()?));
            }
            let high = (COVER * s.scale).ceil() as i32;
            if let Some((_, w)) = self.covers.iter().find(|c| c.0 == s.id) {
                window::place(w, s.full.left, s.full.bottom - high, s.full.right - s.full.left, high)?;
            }
        }
        Ok(())
    }

    /// Stay out of the way of full-screen programs, and above the taskbar everywhere else.
    pub fn covers(&self, full_screen: &[isize]) {
        for (screen, w) in &self.covers {
            window::show(w, !full_screen.contains(screen));
            window::lift(w, Layer::Top);
        }
    }
}

impl Drop for Takeover {
    /// Both are given back at the same time. Then each is waited for, when it is dropped.
    fn drop(&mut self) {
        self.icons.end();
    }
}

/// One strip for each edge of each screen: the thickest that a panel there asks for, in physical pixels.
fn strips(wanted: &[Reserve], screens: &[Screen]) -> Vec<(isize, Edge, i32)> {
    let mut out: Vec<(isize, Edge, i32)> = vec![];
    for w in wanted {
        let Some(s) = screens.iter().find(|s| s.id == w.screen) else { continue };
        let edge = match w.edge {
            SkinEdge::Left => Edge::Left,
            SkinEdge::Top => Edge::Top,
            SkinEdge::Right => Edge::Right,
            SkinEdge::Bottom => Edge::Bottom,
        };
        let thick = taskbar::thickness(w.thick, w.margin, s.scale, s.full, edge);
        match out.iter_mut().find(|o| (o.0, o.1) == (s.id, edge)) {
            Some(o) => o.2 = o.2.max(thick),
            None => out.push((s.id, edge, thick)),
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use windows::Win32::Foundation::RECT;

    #[test]
    fn panels_at_one_edge_share_the_thickest_strip() {
        let full = RECT { left: 0, top: 0, right: 1920, bottom: 1080 };
        let screen = Screen { id: 7, name: 7, full, work: full, scale: 1.5, primary: true };
        let one = |screen, edge, thick| Reserve { screen, edge, thick, margin: 8.0 };
        let wanted = [
            one(7, SkinEdge::Bottom, 44.0),
            one(7, SkinEdge::Bottom, 24.0),
            one(7, SkinEdge::Left, 9999.0),
            one(8, SkinEdge::Top, 44.0),
        ];
        let got = strips(&wanted, &[screen]);
        // The second is held to a quarter of the screen, the last is on a screen that is gone.
        assert_eq!(got, [(7, Edge::Bottom, 90), (7, Edge::Left, 480)]);
    }
}
