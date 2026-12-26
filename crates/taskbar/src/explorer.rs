//! The real taskbar. Only the documented application bar messages are used.
use crate::Taskbar;
use windows::Win32::Foundation::{HWND, LPARAM};
use windows::Win32::UI::Shell::*;
use windows::Win32::UI::WindowsAndMessaging::FindWindowW;
use windows::core::w;

pub struct Explorer;

pub(crate) fn message(window: HWND) -> APPBARDATA {
    APPBARDATA { cbSize: size_of::<APPBARDATA>() as u32, hWnd: window, ..Default::default() }
}

impl Explorer {
    /// The window of the main taskbar. Another number means that Explorer was restarted.
    pub fn window(&self) -> Option<isize> {
        unsafe { FindWindowW(w!("Shell_TrayWnd"), None) }.ok().map(|h| h.0 as isize)
    }
    fn state(&self) -> u32 {
        unsafe { SHAppBarMessage(ABM_GETSTATE, &mut message(HWND::default())) as u32 }
    }
}

impl Taskbar for Explorer {
    fn present(&self) -> bool {
        self.window().is_some()
    }
    fn auto_hide(&self) -> bool {
        self.state() & ABS_AUTOHIDE != 0
    }
    fn set_auto_hide(&self, on: bool) {
        let Some(window) = self.window() else { return };
        let others = self.state() & !ABS_AUTOHIDE;
        let mut m = message(HWND(window as _));
        m.lParam = LPARAM((others | if on { ABS_AUTOHIDE } else { 0 }) as isize);
        unsafe { SHAppBarMessage(ABM_SETSTATE, &mut m) };
    }
}
