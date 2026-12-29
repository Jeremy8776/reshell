//! The window for folders as a program of its own: a name for Windows and for the lists of programs, and an icon that looks like
//! a folder. While folders open in it, it also stands in for Windows Explorer there: the entry of Explorer in the start menu
//! and on the bar has our icon and opens our window at once, without a window of Explorer in between.
//!
//! Nothing is written down for it anywhere in Windows. The name is only on the window while that is there.
use super::allowed_panel;
use crate::app::App;
use crate::events::Image;
use crate::icons::{self, from_icon};
use crate::permit;
use crate::programs::{Installed, Ours};
use reshell_skin::{Skin, Switch, Whither};
use std::sync::OnceLock;
use windows::Win32::Foundation::{HWND, LPARAM, WPARAM};
use windows::Win32::Storage::EnhancedStorage::PKEY_AppUserModel_ID;
use windows::Win32::System::Com::StructuredStorage::PROPVARIANT;
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::Shell::PropertiesSystem::{IPropertyStore, SHGetPropertyStoreForWindow};
use windows::Win32::UI::WindowsAndMessaging::*;
use windows::core::{PCWSTR, Result as Done};

/// What Windows and our own lists call it.
pub const FILES: &str = "Reshell.Files";
/// The entry of Windows Explorer among the installed programs.
pub const WINDOWS: &str = "Microsoft.Windows.Explorer";
/// The number of the folder in reshell.exe. `build.rs` puts it there.
const PICTURE: u16 = 2;

/// Give the window its name and its icon.
pub fn mark(window: HWND) {
    // They have to live as long as the window, and are the same for each. Loaded once, nobody has to give them back.
    static BOTH: OnceLock<[isize; 2]> = OnceLock::new();
    let both = BOTH.get_or_init(|| {
        [SM_CXICON, SM_CXSMICON]
            .map(|s| load(PICTURE, unsafe { GetSystemMetrics(s) }).unwrap_or_default().0 as isize)
    });
    for (kind, icon) in [ICON_BIG, ICON_SMALL].into_iter().zip(both) {
        unsafe { SendMessageW(window, WM_SETICON, Some(WPARAM(kind as usize)), Some(LPARAM(*icon))) };
    }
    let _ = name(window, PROPVARIANT::from(FILES));
}

/// Before the window goes. Windows wants the name back, or keeps it for ever.
pub fn unmark(window: HWND) {
    let _ = name(window, PROPVARIANT::default());
}

fn name(window: HWND, to: PROPVARIANT) -> Done<()> {
    unsafe {
        let store: IPropertyStore = SHGetPropertyStoreForWindow(window)?;
        store.SetValue(&PKEY_AppUserModel_ID, &to)?;
        store.Commit()
    }
}

/// The folder, as large as the icons of other programs.
pub fn image() -> Option<Image> {
    picture(PICTURE)
}

fn picture(number: u16) -> Option<Image> {
    let icon = load(number, icons::PIXELS).ok()?;
    let image = from_icon(icon);
    let _ = unsafe { DestroyIcon(icon) };
    image
}

/// An icon of our own in this size. Not a shared one: of those Windows gives whichever size was loaded first.
fn load(number: u16, side: i32) -> Done<HICON> {
    unsafe {
        let us = GetModuleHandleW(None)?;
        let icon = LoadImageW(
            Some(us.into()),
            PCWSTR(number as usize as _),
            IMAGE_ICON,
            side,
            side,
            LR_DEFAULTCOLOR,
        )?;
        Ok(HICON(icon.0))
    }
}

fn named(skin: &Skin) -> String {
    format!("{} (Reshell)", permit::name(&skin.name))
}

impl App {
    /// The lists of programs have our window, for as long as a skin has one.
    pub(super) fn list_our_window(&mut self, on: bool) {
        let seat = self.answers_folders().or_else(|| self.could_answer_folders());
        let ours = seat.and_then(|s| self.desk_at(s)).map(|d| Ours { name: named(d.live.skin()), on });
        if !self.programs.set_ours(ours) {
            return;
        }
        self.bar.stands_in = on;
        // The entry of Explorer has another icon now.
        if let Some(p) = self.programs.all.iter().find(|p| p.id == WINDOWS) {
            self.icons.program(p.number(), self.programs.pictured(&p.id));
        }
        self.look_again(|n| n.programs);
        self.look_at_pins();
    }

    /// Whether a click on this program means our window.
    pub fn is_our_window(&self, p: &Installed) -> bool {
        self.programs.pictured(&p.id) == FILES
    }

    /// The person has clicked its entry. It opens with the next picture, because another skin is at hand now.
    pub fn open_our_window(&mut self) {
        if self.desk.permits.not_too_often() {
            self.folders.clicked = true;
        }
    }

    /// Open it at "Computer", or as a new tab in the one that is there, as a click on Explorer would.
    pub fn follow_our_window(&mut self) -> Done<()> {
        if !std::mem::take(&mut self.folders.clicked) {
            return Ok(());
        }
        let Some(seat) = self.our_window() else { return Ok(()) };
        let may = self.desk_at(seat).is_some_and(|d| allowed_panel(d).is_some());
        self.at(seat, |a| {
            match super::panel(a.desk.live.skin()) {
                Some(_) if may => a.show_folder(vec![], vec![]),
                // It asks for its leave by itself, and shows "Computer" after a yes.
                Some((p, _)) => a.key_panel(p, Switch::On),
                None => {}
            }
            Ok(())
        })?;
        self.folders.to_front = true;
        Ok(())
    }

    /// Show this folder in the window of the skin at hand. One that is open already gets a tab for it.
    pub(super) fn show_folder(&mut self, way: Vec<String>, chosen: Vec<String>) {
        let skin = self.desk.live.skin();
        let Some((p, feed)) = super::panel(skin) else { return };
        let (name, feed) = (skin.panels[p].name.clone(), feed.to_string());
        let into = if self.desk.session.is_open(skin, p) { Whither::Tab } else { Whither::Fresh };
        self.key_panel(p, Switch::On);
        self.desk.session.arrive(&name, &feed, way, into);
        self.desk.expect_files(chosen);
        self.desk.changed = true;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_folder_is_in_the_program_and_is_not_our_other_icon() {
        let (folder, shell) = (image().unwrap(), picture(1).unwrap());
        assert_eq!((folder.w, folder.h), (icons::PIXELS as u32, icons::PIXELS as u32));
        assert_ne!(folder.bgra, shell.bgra);
        // Something is in the middle, and nothing above the folder at the right.
        let at = |x: u32, y: u32| folder.bgra[((y * folder.w + x) * 4 + 3) as usize];
        assert_eq!((at(24, 30), at(46, 1)), (255, 0));
    }
}
