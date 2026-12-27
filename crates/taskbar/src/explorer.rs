//! The real taskbar. Only the documented application bar messages are used, and one setting of Windows, see `flashing`.
use crate::room::{Room, Strip};
use crate::{Claim, Taskbar, flashing};
use windows::Win32::Foundation::{HWND, LPARAM};
use windows::Win32::UI::Shell::*;
use windows::Win32::UI::WindowsAndMessaging::{FindWindowExW, InternalGetWindowText};
use windows::core::w;

/// The title of the window with which `reshell-tray` stands in for the taskbar for about a second. The real one has
/// no title.
const STAND_IN: &str = "Reshell stand-in";

pub struct Explorer;

pub(crate) fn message(window: HWND) -> APPBARDATA {
    APPBARDATA { cbSize: size_of::<APPBARDATA>() as u32, hWnd: window, ..Default::default() }
}

impl Explorer {
    fn state(&self) -> u32 {
        unsafe { SHAppBarMessage(ABM_GETSTATE, &mut message(HWND::default())) as u32 }
    }
}

impl Taskbar for Explorer {
    fn window(&self) -> Option<isize> {
        let mut last = None;
        loop {
            let h = unsafe { FindWindowExW(None, last, w!("Shell_TrayWnd"), None) }.ok()?;
            let mut b = [0u16; 64];
            let n = unsafe { InternalGetWindowText(h, &mut b) }.max(0) as usize;
            if String::from_utf16_lossy(&b[..n]) != STAND_IN {
                return Some(h.0 as isize);
            }
            last = Some(h);
        }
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
    fn flashing(&self) -> Option<u32> {
        flashing::read()
    }
    fn set_flashing(&self, value: Option<u32>) -> Result<(), String> {
        flashing::write(value)
    }
    fn room(&self, window: isize) -> Option<Box<dyn Strip>> {
        Some(Box::new(Room::new(HWND(window as _))?))
    }
    fn claim(&self) -> Option<Claim> {
        Claim::new("Reshell.Taskbar")
    }
}
