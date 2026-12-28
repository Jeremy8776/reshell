//! Hides Windows' own icons on the desktop and gives them back. The design is in `docs/TASKBAR-RECOVERY.md`.
//!
//! Invariants, the same as for the taskbar:
//! - Only what Windows documents: a flag of the desktop's view (`FWF_NOICONS`), set through `IFolderView2`. Explorer then
//!   does what its own menu does with "Show desktop icons", and keeps it as it keeps that. So the menu always gives them
//!   back, also when every process of ours is gone. We hide or move no window of Explorer, and touch no file.
//! - A note is on disk before the icons are hidden, and until they are back.
//! - Nothing is hidden before a guard is waiting for our end.
//! - Nobody but the thread in `keeper` and the guard waits for Explorer.
mod desktop;
mod keeper;

use crate::{Claim, Hidden, Note};
pub use desktop::Desktop;
pub use keeper::IconKeeper;

const TEXT: &str = "\
Reshell has hidden the icons on the Windows desktop and has not given them back yet.
Reshell reads this note when it starts. The files are all still there, in the folder Desktop.
To get the icons back without Reshell: right-click the desktop, View, Show desktop icons.
";

/// The desktop as far as we touch it. Tests use a stand-in.
pub trait Icons {
    /// The window of the desktop. Another number means that Explorer was restarted. `None` while there is
    /// no desktop.
    fn view(&self) -> Option<isize>;
    fn hidden(&self) -> Result<bool, String>;
    fn set_hidden(&self, on: bool) -> Result<(), String>;
    /// The right to hide them. Nobody else may, for as long as it is held.
    fn claim(&self) -> Option<Claim>;
}

pub fn hide_icons(icons: &impl Icons, note: &Note) -> Result<Hidden, String> {
    let hidden = icons.hidden()?;
    if hidden && !note.exists() {
        return Ok(Hidden::ByChoice);
    }
    if !note.exists() {
        note.put(TEXT)?;
    }
    if !hidden && let Err(e) = set(icons, true) {
        // What is only half done is undone. When that fails too, the note stays, and so does the guard.
        show_icons(icons, note)?;
        return Err(e);
    }
    Ok(Hidden::ByUs)
}

/// Undo what we did, if we did anything. Returns whether there was something to undo.
pub fn give_icons_back(icons: &impl Icons, note: &Note) -> Result<bool, String> {
    if !note.exists() {
        return Ok(false);
    }
    show_icons(icons, note).map(|_| true)
}

/// The note stays until this has worked.
fn show_icons(icons: &impl Icons, note: &Note) -> Result<(), String> {
    if icons.hidden()? {
        set(icons, false)?;
    }
    note.remove()
}

/// Explorer answers when it is done, so there is nothing to wait for. But it may have said yes and done nothing.
fn set(icons: &impl Icons, on: bool) -> Result<(), String> {
    icons.set_hidden(on)?;
    match icons.hidden()? == on {
        true => Ok(()),
        false if on => Err("Windows did not hide the icons on the desktop".into()),
        false => Err("Windows did not give the icons on the desktop back".into()),
    }
}
