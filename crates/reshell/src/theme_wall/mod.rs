//! The wallpaper that a theme brings. It is laid on the screens only when the person has said yes to that in the control
//! panel, and the one from before is given back: when they take the yes back, choose a theme without one, or quit.
//!
//! - What was there is written down before anything is changed (`note.rs`). What could not be given back, such as a slide
//!   show, is not replaced at all.
//! - A wallpaper that somebody chooses in Windows meanwhile stays, and counts as a no.
//! - It stays over signing out, a restart and a crash. The next start goes on with it, or gives the old one back.
//! - Explorer does the work and can take long, so a thread of its own asks it. It starts when there is something to do.
mod note;
mod windows;

use crate::app::App;
use crate::events::{Event, post};
use crate::home;
use crate::paint;
use crate::takeover;
use ::windows::Win32::System::Com::{COINIT_MULTITHREADED, CoInitializeEx};
use note::Note;
use std::path::{Path, PathBuf};
use std::sync::mpsc::{Receiver, Sender, channel};
use std::time::{Duration, Instant};
use windows::{Desk, FILL, Now, Windows};

/// Larger files are no wallpapers.
const MOST_BYTES: u64 = 64 << 20;
/// Right after signing in Explorer may not be there yet.
const PATIENCE: Duration = Duration::from_secs(60);
/// Giving the old one back takes about half a second.
const AT_THE_END: Duration = Duration::from_secs(5);

/// How it went.
#[derive(Clone, Debug, PartialEq)]
pub enum Heard {
    Laid,
    /// The one from before is back, or was never away.
    Back,
    /// Somebody has chosen another one in Windows.
    Theirs,
    /// It could not be given back later, so nothing was changed.
    Refused(String),
    /// The yes stays, but it did not work.
    Failed(String),
}

enum Todo {
    /// This one, or that from before.
    Want(Option<PathBuf>),
    /// Somebody may have changed it.
    Check,
    End(Sender<()>),
}

/// What the control panel knows about it, and the way to the thread.
#[derive(Default)]
pub struct ThemeWall {
    /// The person has said yes.
    pub on: bool,
    pub heard: Option<Heard>,
    asked: Option<PathBuf>,
    line: Option<Sender<Todo>>,
}

impl ThemeWall {
    fn send(&mut self, what: Todo) {
        if self.line.is_none() {
            let (tx, rx) = channel();
            let made = std::thread::Builder::new().name("wallpaper".into()).spawn(move || work(rx));
            self.line = made.ok().map(|_| tx);
        }
        if let Some(l) = &self.line {
            let _ = l.send(what);
        }
    }
}

fn work(line: Receiver<Todo>) {
    let _ = unsafe { CoInitializeEx(None, COINIT_MULTITHREADED) };
    let (folder, began) = (home::folder(), Instant::now());
    let mut waiting = None;
    loop {
        let todo = match waiting.take() {
            // Another wish is worth more than trying the same again.
            Some(again) => match line.recv_timeout(Duration::from_secs(2)) {
                Ok(Todo::Check) | Err(_) => again,
                Ok(other) => other,
            },
            None => match line.recv() {
                Ok(t) => t,
                Err(_) => return,
            },
        };
        match todo {
            Todo::Want(file) => {
                let done = match &file {
                    Some(f) => lay(&Windows, &folder, f),
                    None => give_back(&Windows, &folder).map(|_| Heard::Back),
                };
                match done {
                    Err(_) if began.elapsed() < PATIENCE => waiting = Some(Todo::Want(file)),
                    done => post(Event::Wallpaper(done.unwrap_or_else(Heard::Failed))),
                }
            }
            Todo::Check => {
                if theirs(&Windows, &folder) {
                    post(Event::Wallpaper(Heard::Theirs));
                }
            }
            Todo::End(done) => {
                let _ = give_back(&Windows, &folder);
                let _ = done.send(());
            }
        }
    }
}

/// The picture of a theme, if it is one. It has to lie in the folder of the theme, not behind a link to somewhere else.
fn sound(file: &Path) -> Result<String, String> {
    let name = file.file_name().unwrap_or_default().to_string_lossy();
    let no = |why: &str| format!("The wallpaper of the theme, {name}, {why}.");
    let real = std::fs::canonicalize(file).map_err(|_| no("is not in its folder"))?;
    let place = file.parent().and_then(|p| std::fs::canonicalize(p).ok());
    if real.parent().map(Path::to_path_buf) != place {
        return Err(no("is not in its folder"));
    }
    if real.metadata().map_or(true, |m| !m.is_file() || m.len() > MOST_BYTES) {
        return Err(no("is too large"));
    }
    std::fs::read(&real)
        .ok()
        .and_then(|b| paint::picture_in(&b, 64))
        .ok_or_else(|| no("is not a picture that Reshell can read"))?;
    Ok(file.display().to_string())
}

fn there(now: &Now) -> Result<Vec<&windows::One>, String> {
    let all: Vec<_> = now.screens.iter().filter(|s| s.there).collect();
    if all.is_empty() { Err("There is no screen now.".into()) } else { Ok(all) }
}

/// An error is about Windows, and may be over soon.
fn lay(desk: &impl Desk, folder: &Path, file: &Path) -> Result<Heard, String> {
    let file = match sound(file) {
        Ok(f) => f,
        Err(e) => {
            // The one of the theme before does not belong here either.
            give_back(desk, folder)?;
            return Ok(Heard::Failed(e));
        }
    };
    let now = desk.look()?;
    let screens = there(&now)?;
    let old = Note::read(folder);
    let known = old.is_some();
    let mut note = match old {
        Some(n) if !screens.iter().any(|s| n.is_ours(&s.file)) => {
            Note::forget(folder, false);
            return Ok(Heard::Theirs);
        }
        Some(n) => n,
        None => match Note::new(&now, folder) {
            Ok(n) => n,
            Err(e) => return Ok(Heard::Refused(e)),
        },
    };
    if known && screens.iter().all(|s| !note.is_ours(&s.file) || note::same(&s.file, &file)) {
        return Ok(Heard::Laid);
    }
    let ours: Vec<&str> = screens.iter().filter(|s| note.is_ours(&s.file)).map(|s| s.id.as_str()).collect();
    if !note.is_ours(&file) {
        note.ours.push(file.clone());
    }
    note.write(folder)?;
    if known && ours.len() < screens.len() {
        // The person has another one on some of them.
        ours.iter().try_for_each(|id| desk.lay(Some(id), &file))?;
    } else if known {
        desk.lay(None, &file)?;
    } else if let Err(e) = desk.position(FILL).and_then(|_| desk.lay(None, &file)) {
        // Nothing of ours is there, and the next try has to find that.
        let _ = desk.position(note.how);
        Note::forget(folder, false);
        return Err(e);
    }
    Ok(Heard::Laid)
}

/// Every screen that still shows the one of a theme gets its own back.
fn give_back(desk: &impl Desk, folder: &Path) -> Result<(), String> {
    let Some(note) = Note::read(folder) else { return Ok(()) };
    let now = desk.look()?;
    let screens = there(&now)?;
    let ours: Vec<_> = screens.iter().filter(|s| note.is_ours(&s.file)).collect();
    // A screen that was not there before gets the one of the first.
    let before = |id: &str| note.screens.iter().find(|b| b.id == id).or(note.screens.first());
    let mut copied = false;
    let mut lost = None;
    if !ours.is_empty() {
        if now.how == FILL {
            desk.position(note.how)?;
        }
        let same = note.screens.windows(2).all(|w| w[0].file == w[1].file);
        // All at once, if they had the same: then a screen that comes later gets it too.
        let whole = same && ours.len() == screens.len();
        let orders: Vec<Option<&str>> =
            if whole { vec![None] } else { ours.iter().map(|s| Some(&s.id[..])).collect() };
        for id in orders {
            let was = id.map_or(note.screens.first(), before);
            match was.map(|b| (b.now(), b)) {
                Some((Ok(""), _)) | None => desk.clear()?,
                Some((Ok(f), b)) => {
                    desk.lay(id, f)?;
                    copied |= f == b.copy;
                }
                Some((Err(e), _)) => lost = Some(e),
            }
        }
    }
    Note::forget(folder, copied);
    lost.iter().for_each(|e| eprintln!("{e}"));
    Ok(())
}

/// The wallpaper of a theme can still be there when no Reshell runs: it stays when the session ends. For the time when Reshell
/// goes from this computer.
pub fn give_back_left() -> Result<(), String> {
    let folder = home::folder();
    if Note::read(&folder).is_none() {
        return Ok(());
    }
    let (tx, rx) = channel();
    std::thread::spawn(move || {
        let _ = unsafe { CoInitializeEx(None, COINIT_MULTITHREADED) };
        let _ = tx.send(give_back(&Windows, &folder));
    });
    // Longer than at the end of Reshell, because nobody waits to sign out.
    let done = rx.recv_timeout(AT_THE_END * 4);
    done.unwrap_or(Err("Windows did not answer.".into()))
        .map_err(|e| format!("Your wallpaper is not back: {e}"))
}

/// Somebody has chosen another one on every screen. It stays, and there is nothing to give back any more.
fn theirs(desk: &impl Desk, folder: &Path) -> bool {
    let Some(note) = Note::read(folder) else { return false };
    let Ok(now) = desk.look() else { return false };
    let gone = there(&now).is_ok_and(|s| !s.iter().any(|s| note.is_ours(&s.file)));
    if gone {
        Note::forget(folder, false);
    }
    gone
}

impl App {
    /// When Reshell starts: go on where it stopped.
    pub fn begin_wallpaper(&mut self, on: bool) {
        self.wall.on = on;
        if Note::read(&home::folder()).is_some() {
            self.wall.send(Todo::Want(self.wanted_wallpaper()));
            self.wall.asked = self.wanted_wallpaper();
        }
        self.follow_wallpaper();
    }

    fn wanted_wallpaper(&self) -> Option<PathBuf> {
        self.themes.wallpaper().filter(|_| self.wall.on)
    }

    /// The theme or the answer of the person may be another one.
    pub fn follow_wallpaper(&mut self) {
        let want = self.wanted_wallpaper();
        if want != self.wall.asked {
            self.wall.asked = want.clone();
            self.wall.send(Todo::Want(want));
        }
    }

    /// Something in Windows is different.
    pub fn check_wallpaper(&mut self) {
        if self.wall.asked.is_some() {
            self.wall.send(Todo::Check);
        }
    }

    /// The button in the control panel.
    pub fn allow_wallpaper(&mut self, on: bool) -> Result<(), String> {
        let mut settings = self.takeover.settings()?;
        settings.theme_wallpaper = on;
        self.takeover.write(&settings)?;
        (self.wall.on, self.wall.heard) = (on, None);
        self.follow_wallpaper();
        Ok(())
    }

    pub fn wallpaper_heard(&mut self, heard: Heard) {
        let says_no = |h: &Heard| matches!(h, Heard::Theirs | Heard::Refused(_));
        if heard == Heard::Back && self.wall.heard.as_ref().is_some_and(says_no) {
            // That is only what followed from it.
            return;
        }
        if says_no(&heard)
            && self.wall.on
            && let Err(e) = self.allow_wallpaper(false)
        {
            eprintln!("{e}");
        }
        self.wall.heard = Some(heard);
        self.news_for_panel = true;
    }

    /// Reshell quits. When the session ends the wallpaper stays, or it would change with every signing in.
    pub fn end_wallpaper(&mut self) {
        if self.wall.line.is_none() || takeover::session_is_over() {
            return;
        }
        let (tx, rx) = channel();
        self.wall.send(Todo::End(tx));
        // Explorer tells all windows about a new wallpaper and waits for them, ours too.
        reshell_taskbar::within(AT_THE_END, move || _ = rx.recv());
    }
}

#[cfg(test)]
mod tests;
