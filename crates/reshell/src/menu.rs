//! The menu on a right click. A plain Windows menu: it must work whatever the skin does.
use std::path::Path;
use windows::Win32::Foundation::*;
use windows::Win32::UI::Shell::ShellExecuteW;
use windows::Win32::UI::WindowsAndMessaging::*;
use windows::core::*;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Choice {
    Edit,
    Quit,
}

/// Waits for an answer. `owner` must be one of our windows.
pub fn ask(owner: HWND) -> Option<Choice> {
    unsafe {
        let menu = CreatePopupMenu().ok()?;
        let _ = AppendMenuW(menu, MF_STRING, 1, w!("&Edit this skin"));
        let _ = AppendMenuW(menu, MF_SEPARATOR, 0, None);
        let _ = AppendMenuW(menu, MF_STRING, 2, w!("&Quit Reshell"));
        let mut at = POINT::default();
        let _ = GetCursorPos(&mut at);
        // Otherwise the menu would stay open after a click elsewhere.
        let before = GetForegroundWindow();
        let _ = SetForegroundWindow(owner);
        let flags = TPM_RETURNCMD | TPM_NONOTIFY | TPM_RIGHTBUTTON;
        let chosen = TrackPopupMenu(menu, flags, at.x, at.y, None, owner, None);
        let _ = DestroyMenu(menu);
        if GetForegroundWindow() == owner {
            let _ = SetForegroundWindow(before);
        }
        match chosen.0 {
            1 => Some(Choice::Edit),
            2 => Some(Choice::Quit),
            _ => None,
        }
    }
}

/// Open the skin file in the program for its kind, or in Notepad when there is none.
pub fn edit(file: &Path) {
    let file = HSTRING::from(file);
    unsafe {
        let done = ShellExecuteW(None, w!("open"), &file, None, None, SW_SHOWNORMAL);
        if done.0 as usize <= 32 {
            let quoted = HSTRING::from(format!("\"{file}\""));
            ShellExecuteW(None, w!("open"), w!("notepad.exe"), &quoted, None, SW_SHOWNORMAL);
        }
    }
}
