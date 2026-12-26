//! Taking the place of the taskbar while the program runs: hiding it, keeping room for panels, and
//! giving everything back. The design is in `docs/TASKBAR-RECOVERY.md`.
use crate::events::{Event, post};
use crate::screens::Screen;
use crate::settings::{self, Settings};
use crate::window::{self, Window};
use reshell_skin::{Edge as SkinEdge, Layer};
use reshell_taskbar::{self as taskbar, Edge, Explorer, Guard, Hidden, Note, Room, Taskbar};
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::Duration;
use windows::Win32::Foundation::{ERROR_ALREADY_EXISTS, GetLastError, HANDLE};
use windows::Win32::System::Threading::CreateMutexW;
use windows::core::{Owned, w};

/// Thickness of the strip that keeps the mouse from calling the taskbar, at 100% scale.
const COVER: f32 = 2.0;
/// A guard that ends sooner than this will not do better the next time.
const SOUND: Duration = Duration::from_secs(10);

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

/// The guard's whole life. See [`Guard`].
pub fn guard() -> Result<(), String> {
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

/// The session ends, and Windows may stop us at any moment: the only thing that cannot wait.
pub fn session_ends() {
    let _ = taskbar::give_back(&Explorer, &note(&settings::folder()));
}

pub struct Takeover {
    folder: PathBuf,
    held: Option<Held>,
    guards: usize,
}

struct Held {
    hidden: Hidden,
    /// Tells a restart of Explorer from a person who switched automatic hiding off.
    explorer: Option<isize>,
    guard: Option<(usize, Guard)>,
    rooms: Vec<Kept>,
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

struct Kept {
    screen: isize,
    edge: Edge,
    // Dropped before its window.
    room: Room,
    _window: Window,
}

impl Takeover {
    /// Repairs what an earlier run may have left, and hides the taskbar if the settings say so.
    pub fn new() -> (Takeover, Result<(), String>) {
        let folder = settings::folder();
        let mut t = Takeover { folder, held: None, guards: 0 };
        let done = Settings::read(&t.folder).and_then(|s| if s.hide_taskbar { t.hide() } else { Ok(()) });
        if t.held.is_none() {
            let back = taskbar::give_back(&Explorer, &t.note());
            return (t, done.and(back.map(|_| ())));
        }
        (t, done)
    }

    fn note(&self) -> Note {
        note(&self.folder)
    }
    pub fn on(&self) -> bool {
        self.held.is_some()
    }

    /// The person's decision, from the menu. It is remembered for the next start.
    pub fn switch(&mut self, on: bool) -> Result<(), String> {
        let done = if on { self.hide() } else { self.release() };
        done.and(self.remember(self.on()))
    }

    fn remember(&self, hide_taskbar: bool) -> Result<(), String> {
        // A file that cannot be understood is written anew: what it said about the taskbar must not stay.
        Settings { hide_taskbar, ..self.settings().unwrap_or_default() }.write(&self.folder)
    }
    /// The settings of the program, as they are in the file now.
    pub fn settings(&self) -> Result<Settings, String> {
        Settings::read(&self.folder)
    }
    pub fn write(&self, s: &Settings) -> Result<(), String> {
        s.write(&self.folder)
    }

    fn hide(&mut self) -> Result<(), String> {
        // First the guard, then the taskbar.
        let guard = self.start_guard()?;
        let hidden = taskbar::hide(&Explorer, &self.note())?;
        // Nothing to give back means nothing to guard.
        let guard = (hidden == Hidden::ByUs).then_some(guard);
        self.held = Some(Held { hidden, explorer: Explorer.window(), guard, rooms: vec![], covers: vec![] });
        Ok(())
    }

    fn release(&mut self) -> Result<(), String> {
        // Rooms and covers go first, whatever happens to the rest.
        self.held = None;
        taskbar::give_back(&Explorer, &self.note()).map(|_| ())
    }

    fn start_guard(&mut self) -> Result<(usize, Guard), String> {
        let me = std::env::current_exe().map_err(|e| e.to_string())?;
        self.guards += 1;
        let number = self.guards;
        let command = || {
            let mut c = Command::new(&me);
            c.arg("--guard");
            c
        };
        Ok((number, Guard::start(command, move || post(Event::GuardGone(number)))?))
    }

    /// Never hidden without a guard: start another, or give the taskbar back.
    pub fn guard_gone(&mut self, number: usize) -> Result<(), String> {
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
                Err(format!("{why}. So the taskbar is no longer hidden."))
            }
        }
    }

    /// Something about the taskbar may have changed. Returns false when hiding has ended because someone
    /// switched it off elsewhere.
    pub fn check(&mut self) -> Result<bool, String> {
        let Some(h) = &mut self.held else { return Ok(true) };
        let now = Explorer.window();
        if now.is_none() || (now == h.explorer && Explorer.auto_hide()) {
            return Ok(true);
        }
        if now == h.explorer {
            self.held = None;
            // The setting is off already. This takes the note away.
            taskbar::give_back(&Explorer, &self.note())?;
            self.remember(false)?;
            return Ok(false);
        }
        // A new Explorer knows nothing of our rooms, and may have an old state of the setting.
        h.explorer = now;
        h.rooms.clear();
        h.covers.clear();
        if h.hidden == Hidden::ByUs {
            taskbar::hide(&Explorer, &note(&self.folder))?;
        }
        Ok(true)
    }

    /// Keep room for the panels that want it, and tell the screens which part of them panels may use.
    pub fn arrange(
        &mut self,
        wanted: &[Reserve],
        mut screens: Vec<Screen>,
    ) -> windows::core::Result<Vec<Screen>> {
        let Some(h) = &mut self.held else { return Ok(screens) };
        let rooms = strips(wanted, &screens);
        h.rooms.retain(|r| rooms.iter().any(|w| (w.0, w.1) == (r.screen, r.edge)));
        for (id, edge, thick) in rooms {
            let Some(s) = screens.iter().find(|s| s.id == id) else { continue };
            let kept = match h.rooms.iter_mut().find(|r| (r.screen, r.edge) == (id, edge)) {
                Some(r) => r,
                None => {
                    let window = window::news_window()?;
                    let Some(room) = Room::new(window.0, window::BAR_NEWS) else { continue };
                    h.rooms.push(Kept { screen: id, edge, room, _window: window });
                    h.rooms.last_mut().expect("just added")
                }
            };
            if !kept.room.is(s.full, edge, thick) {
                kept.room.keep(s.full, edge, thick);
            }
        }
        // Windows has worked out the usable parts again.
        for s in &mut screens {
            s.update();
            for r in h.rooms.iter().filter(|r| r.screen == s.id) {
                s.work = r.room.with(s.work);
            }
        }
        self.cover(&screens)?;
        Ok(screens)
    }

    /// Lay a strip along the bottom of each screen, where the taskbar waits for the mouse.
    // shortcut: always the bottom, where Windows 11 puts the taskbar. Ask Windows for its edge when a
    // Windows version lets people move it.
    fn cover(&mut self, screens: &[Screen]) -> windows::core::Result<()> {
        let Some(h) = &mut self.held else { return Ok(()) };
        h.covers.retain(|c| screens.iter().any(|s| s.id == c.0));
        for s in screens {
            if !h.covers.iter().any(|c| c.0 == s.id) {
                h.covers.push((s.id, window::cover_window()?));
            }
            let high = (COVER * s.scale).ceil() as i32;
            if let Some((_, w)) = h.covers.iter().find(|c| c.0 == s.id) {
                window::place(
                    w,
                    Layer::Top,
                    s.full.left,
                    s.full.bottom - high,
                    s.full.right - s.full.left,
                    high,
                )?;
            }
        }
        Ok(())
    }

    /// Stay out of the way of full-screen programs, and above the taskbar everywhere else.
    pub fn covers(&self, full_screen: &[isize]) {
        for (screen, w) in self.held.iter().flat_map(|h| &h.covers) {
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

impl Drop for Takeover {
    fn drop(&mut self) {
        if self.on()
            && let Err(e) = self.release()
        {
            eprintln!("{e}");
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use windows::Win32::Foundation::RECT;

    #[test]
    fn panels_at_one_edge_share_the_thickest_strip() {
        let full = RECT { left: 0, top: 0, right: 1920, bottom: 1080 };
        let screen = Screen { id: 7, full, work: full, scale: 1.5, primary: true };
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
