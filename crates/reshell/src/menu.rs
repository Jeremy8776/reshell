//! The menu of the program itself. A plain Windows menu: it must work whatever the skin does.
use std::path::Path;
use windows::Win32::Foundation::*;
use windows::Win32::UI::Shell::ShellExecuteW;
use windows::Win32::UI::WindowsAndMessaging::*;
use windows::core::*;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Choice {
    /// Open the control panel.
    Panel,
    /// Two for the skin that was clicked: open its file, and switch it off.
    Edit,
    Off,
    HideTaskbar(bool),
    Quit,
}

/// Waits for an answer. `hiding` says whether the taskbar is hidden at the moment, `skin` is the name of the one
/// whose panel was clicked. `owner` must be one of our windows.
pub fn ask(owner: HWND, hiding: bool, skin: Option<&str>) -> Option<Choice> {
    unsafe {
        let menu = CreatePopupMenu().ok()?;
        let _ = AppendMenuW(menu, MF_STRING, 4, w!("&Control panel"));
        if let Some(name) = skin {
            // A single & would underline the next letter instead of being shown.
            let name = name.replace('&', "&&");
            let _ = AppendMenuW(menu, MF_STRING, 1, &HSTRING::from(format!("&Edit the file of \"{name}\"")));
            let _ = AppendMenuW(menu, MF_STRING, 5, &HSTRING::from(format!("Switch \"{name}\" &off")));
            let _ = AppendMenuW(menu, MF_SEPARATOR, 0, None);
        }
        let taskbar = if hiding { w!("Show the &Windows taskbar") } else { w!("Hide the &Windows taskbar") };
        let _ = AppendMenuW(menu, MF_STRING, 3, taskbar);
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
            4 => Some(Choice::Panel),
            5 => Some(Choice::Off),
            3 => Some(Choice::HideTaskbar(!hiding)),
            _ => None,
        }
    }
}

/// Asked every time hiding is switched on, so nobody has to look for the way back.
pub fn sure_to_hide(owner: HWND) -> bool {
    let text = w!("The Windows taskbar will be hidden on every screen while Reshell runs.\n\n\
         To see it for a moment, press the Windows key.\n\
         To get it back for good, right-click Reshell's icon beside the clock and choose \
         \"Show the Windows taskbar\", or run: reshell --restore\n\n\
         If all else fails: Windows Settings, Personalisation, Taskbar, Taskbar behaviours, and untick \
         \"Automatically hide the taskbar\".\n\nHide it?");
    let kind = MB_YESNO | MB_ICONQUESTION | MB_DEFBUTTON2 | MB_SETFOREGROUND | MB_TOPMOST;
    unsafe { MessageBoxW(Some(owner), text, w!("Hide the Windows taskbar"), kind) == IDYES }
}

/// Something about the taskbar did not work.
pub fn tell(owner: HWND, problem: &str) {
    eprintln!("{problem}");
    let kind = MB_OK | MB_ICONWARNING | MB_SETFOREGROUND | MB_TOPMOST;
    unsafe { MessageBoxW(Some(owner), &HSTRING::from(problem), w!("Reshell"), kind) };
}

/// Show a folder in Explorer.
pub fn folder(place: &Path) {
    unsafe { ShellExecuteW(None, w!("open"), &HSTRING::from(place), None, None, SW_SHOWNORMAL) };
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
