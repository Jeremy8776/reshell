//! Changing the settings and changing them back, with a note on disk in between.
//!
//! There are two: automatic hiding, and the flashing of programs that ask for attention, which would bring the hidden
//! taskbar out. The second is only changed together with the first. The note says what it was before.
use crate::{OFF, Taskbar};
use std::io::Write;
use std::path::PathBuf;
use std::time::{Duration, Instant};

/// Explorer is another process and may answer late.
const PATIENCE: Duration = Duration::from_secs(1);

const TEXT: &str = "\
Reshell switched on \"Automatically hide the taskbar\" and has not switched it off yet.
Reshell reads this note when it starts. To get the taskbar back without Reshell: Windows Settings,
Personalisation, Taskbar, Taskbar behaviours. \"Show flashing on taskbar apps\" is there too: Reshell switches it off meanwhile.
";
/// The last line of the note begins with this. `restore-taskbar.ps1` reads it as well.
const FLASHING: &str = "TaskbarFlashing before: ";
const NONE: &str = "none";

/// Its presence means: automatic hiding is on because of us, and the person had it off. The icons on the desktop have one
/// of their own.
#[derive(Clone, Debug)]
pub struct Note(pub PathBuf);

impl Note {
    pub fn exists(&self) -> bool {
        self.0.exists()
    }
    /// What the flashing was before. The outer `None`: it does not say, because an older Reshell wrote it.
    fn flashing(&self) -> Option<Option<u32>> {
        let text = std::fs::read_to_string(&self.0).ok()?;
        match text.lines().find_map(|l| l.strip_prefix(FLASHING))?.trim() {
            NONE => Some(None),
            number => number.parse().ok().map(Some),
        }
    }
    pub(crate) fn put(&self, text: &str) -> Result<(), String> {
        let write = || {
            if let Some(folder) = self.0.parent() {
                std::fs::create_dir_all(folder)?;
            }
            let mut f = std::fs::File::create(&self.0)?;
            f.write_all(text.as_bytes())?;
            // It has to survive a power cut that comes right after the change.
            f.sync_all()
        };
        write().map_err(|e: std::io::Error| format!("{} cannot be written: {e}", self.0.display()))
    }
    pub(crate) fn remove(&self) -> Result<(), String> {
        match std::fs::remove_file(&self.0) {
            Err(e) if self.exists() => Err(format!("{} cannot be deleted: {e}", self.0.display())),
            _ => Ok(()),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Hidden {
    /// We did it, so we have to undo it.
    ByUs,
    /// The person has it like this. There is nothing to undo.
    ByChoice,
}

pub fn hide(bar: &impl Taskbar, note: &Note) -> Result<Hidden, String> {
    if !bar.present() {
        return Err("There is no Windows taskbar at the moment".into());
    }
    let hides = bar.auto_hide();
    if hides && !note.exists() {
        return Ok(Hidden::ByChoice);
    }
    let known = note.flashing().is_some();
    if !known {
        let before = bar.flashing().map_or(NONE.into(), |n| n.to_string());
        note.put(&format!("{TEXT}{FLASHING}{before}\n"))?;
    }
    // The flashing first. So when hiding is on and the note knows the flashing, all of it was done before, and flashing
    // that is on again has been switched on by somebody since.
    let quiet = if hides && known { Ok(()) } else { quiet(bar) };
    let done = quiet
        .and_then(|()| if set(bar, true) { Ok(()) } else { Err("Windows did not hide the taskbar".into()) });
    if done.is_err() {
        show(bar, note)?;
    }
    done.map(|()| Hidden::ByUs)
}

/// No program brings the taskbar out any more.
fn quiet(bar: &impl Taskbar) -> Result<(), String> {
    if bar.flashing() == OFF { Ok(()) } else { bar.set_flashing(OFF) }
}

/// The flashing as it was, unless somebody has switched it on already.
fn loud(bar: &impl Taskbar, note: &Note) -> Result<(), String> {
    match note.flashing() {
        Some(before) if before != OFF && bar.flashing() == OFF => bar.set_flashing(before),
        _ => Ok(()),
    }
}

/// Undo what we did, if we did anything. Returns whether there was something to undo.
pub fn give_back(bar: &impl Taskbar, note: &Note) -> Result<bool, String> {
    if !note.exists() {
        return Ok(false);
    }
    show(bar, note).map(|_| true)
}

/// Stop hiding, whoever started it. The note stays until this has worked.
pub fn show(bar: &impl Taskbar, note: &Note) -> Result<(), String> {
    if !bar.present() {
        return Err("Windows Explorer is not running, so there is no taskbar to give back".into());
    }
    if !set(bar, false) {
        return Err("Windows did not give the taskbar back".into());
    }
    loud(bar, note)?;
    note.remove()
}

fn set(bar: &impl Taskbar, on: bool) -> bool {
    if bar.auto_hide() == on {
        return true;
    }
    bar.set_auto_hide(on);
    let start = Instant::now();
    while bar.auto_hide() != on {
        if start.elapsed() > PATIENCE {
            return false;
        }
        std::thread::sleep(Duration::from_millis(20));
    }
    true
}
