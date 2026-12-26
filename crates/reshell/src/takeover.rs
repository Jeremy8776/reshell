//! Taking the place of the taskbar while the program runs: hiding it, keeping room for panels, and
//! giving everything back. The design is in `docs/TASKBAR-RECOVERY.md`.
use crate::events::{Event, post};
use crate::screens::Screen;
use crate::settings::{self, Settings};
use crate::window::{self, Window};
use reshell_skin::{Edge as SkinEdge, Layer};
use reshell_taskbar::{self as taskbar, Edge, Explorer, Keeper, Note, State, Want};
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::Duration;
use windows::Win32::Foundation::{ERROR_ALREADY_EXISTS, GetLastError, HANDLE};
use windows::Win32::System::Threading::CreateMutexW;
use windows::core::{Owned, w};

/// Thickness of the strip that keeps the mouse from calling the taskbar, at 100% scale.
const COVER: f32 = 2.0;

fn note(folder: &Path) -> Note {
    Note(folder.join("taskbar-is-hidden.txt"))
}

/// The right to run. Two copies would lie on top of each other. Free again when the program ends.
pub fn claim() -> Option<Owned<HANDLE>> {
    unsafe {
        let m = Owned::new(CreateMutexW(None, false, w!("Local\\Reshell.Bar")).ok()?);
        (GetLastError() != ERROR_ALREADY_EXISTS).then_some(m)
    }
}

/// The first step of the guard: it starts the next one, so that nobody finds it below us.
pub fn guard() -> Result<(), String> {
    let mut next = Command::new(std::env::current_exe().map_err(|e| e.to_string())?);
    next.arg("--guard-waits");
    taskbar::step_out(next)
}

/// The guard's whole life after that. See [`taskbar::Guard`].
pub fn guard_waits() -> Result<(), String> {
    taskbar::wait_and_give_back(&Explorer, &note(&settings::folder()), claim).map(|_| ())
}

/// The command to get the taskbar back at any time, whoever hid it.
pub fn restore() -> Result<(), String> {
    let folder = settings::folder();
    taskbar::show(&Explorer, &note(&folder))?;
    // A running Reshell sees this and stops hiding. Otherwise the next start must not hide it again.
    match Settings::read(&folder) {
        Ok(s) if !s.hide_taskbar => Ok(()),
        read => Settings { hide_taskbar: false, ..read.unwrap_or_default() }.write(&folder),
    }
}

/// The session ends, and Windows may stop us at any moment: the only thing that cannot wait. Windows allows five
/// seconds, and Explorer may not answer any more.
pub fn session_ends() {
    taskbar::within(Duration::from_secs(4), || {
        let _ = taskbar::give_back(&Explorer, &note(&settings::folder()));
    });
}

pub struct Takeover {
    folder: PathBuf,
    /// Dropped before the windows of its rooms.
    keeper: Keeper,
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

impl Takeover {
    /// Repairs what an earlier run may have left, and hides the taskbar if the settings say so. The text is what is
    /// wrong with the settings.
    pub fn new() -> Result<(Takeover, Option<String>), String> {
        let folder = settings::folder();
        let (hide, wrong) = match Settings::look(&folder) {
            Ok((s, wrong)) => (s.hide_taskbar, wrong),
            Err(e) => (false, Some(e)),
        };
        let me = std::env::current_exe().map_err(|e| e.to_string())?;
        let guard = move || {
            let mut c = Command::new(&me);
            c.arg("--guard");
            c
        };
        let mut keeper = Keeper::start(Explorer, note(&folder), guard, || post(Event::Taskbar))?;
        keeper.begin(hide);
        let state = keeper.state();
        Ok((Takeover { folder, keeper, state, asked: vec![], windows: vec![], covers: vec![] }, wrong))
    }

    pub fn on(&self) -> bool {
        self.state.on
    }

    /// The person's decision, from the menu. It is remembered for the next start.
    pub fn switch(&mut self, on: bool) {
        if on { self.keeper.hide() } else { self.keeper.show() }
    }
    /// Something about the taskbar may have changed.
    pub fn check(&mut self) {
        self.keeper.check();
    }

    /// What has happened since the last time. `None`: nothing. An answer that took long comes as an event.
    pub fn news(&mut self) -> Option<Result<(), String>> {
        let news = self.keeper.news()?;
        let was = std::mem::replace(&mut self.state, self.keeper.state());
        if was.explorer != self.state.explorer {
            // The new taskbar would lie above the old ones.
            self.covers.clear();
        }
        if !self.on() {
            self.asked.clear();
        }
        let kept = news.remember.map_or(Ok(()), |on| self.remember(on));
        Some(news.problem.map_or(kept, Err))
    }

    fn remember(&self, hide_taskbar: bool) -> Result<(), String> {
        // A file that cannot be read is written anew: what it said about the taskbar must not stay.
        Settings { hide_taskbar, ..self.settings().unwrap_or_default() }.write(&self.folder)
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
        if self.on() {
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
        }
        let used = |w: &Window| {
            let id = w.0.0 as isize;
            self.asked.iter().any(|a| a.window == id) || self.state.rooms.iter().any(|r| r.window == id)
        };
        self.windows.retain(used);
        if !self.on() {
            self.covers.clear();
            return Ok(screens);
        }
        // Windows has worked out the usable parts again.
        for s in &mut screens {
            s.update();
            for r in self.state.rooms.iter().filter(|r| r.screen == s.id) {
                s.work = r.with(s.work);
            }
        }
        self.cover(&screens)?;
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
