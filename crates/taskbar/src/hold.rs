//! Changing the setting and changing it back, with a note on disk in between.
use crate::Taskbar;
use std::io::Write;
use std::path::PathBuf;
use std::time::{Duration, Instant};

/// Explorer is another process and may answer late.
const PATIENCE: Duration = Duration::from_secs(1);

const TEXT: &str = "\
Reshell switched on \"Automatically hide the taskbar\" and has not switched it off yet.
Reshell reads this note when it starts. To get the taskbar back without Reshell: Windows Settings,
Personalisation, Taskbar, Taskbar behaviours.
";

/// Its presence means: the setting is on because of us, and the person had it off.
#[derive(Clone, Debug)]
pub struct Note(pub PathBuf);

impl Note {
    pub fn exists(&self) -> bool {
        self.0.exists()
    }
    fn write(&self) -> std::io::Result<()> {
        if let Some(folder) = self.0.parent() {
            std::fs::create_dir_all(folder)?;
        }
        let mut f = std::fs::File::create(&self.0)?;
        f.write_all(TEXT.as_bytes())?;
        // It has to survive a power cut that comes right after the change.
        f.sync_all()
    }
    fn remove(&self) -> Result<(), String> {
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
    if bar.auto_hide() {
        return Ok(if note.exists() { Hidden::ByUs } else { Hidden::ByChoice });
    }
    note.write().map_err(|e| format!("{} cannot be written: {e}", note.0.display()))?;
    if set(bar, true) {
        return Ok(Hidden::ByUs);
    }
    show(bar, note)?;
    Err("Windows did not hide the taskbar".into())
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
