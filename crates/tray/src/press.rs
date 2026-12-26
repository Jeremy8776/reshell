//! What a click on an icon sends to its program, by the documentation of `Shell_NotifyIcon`.
use windows::Win32::Foundation::{HWND, LPARAM, WPARAM};
use windows::Win32::UI::Shell::NIN_SELECT;
use windows::Win32::UI::WindowsAndMessaging::*;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Click {
    Left,
    /// The second of two left clicks.
    Double,
    Right,
}

/// What the program has to get, one after the other. Windows 2000 (3) brought NIN_SELECT and WM_CONTEXTMENU, and
/// Vista (4) another order of the same numbers.
fn events(c: Click, version: u32) -> Vec<u32> {
    let new = version >= 3;
    match c {
        Click::Left if new => vec![WM_LBUTTONDOWN, WM_LBUTTONUP, NIN_SELECT],
        Click::Left => vec![WM_LBUTTONDOWN, WM_LBUTTONUP],
        Click::Double => vec![WM_LBUTTONDBLCLK, WM_LBUTTONUP],
        Click::Right if new => vec![WM_RBUTTONDOWN, WM_RBUTTONUP, WM_CONTEXTMENU],
        Click::Right => vec![WM_RBUTTONDOWN, WM_RBUTTONUP],
    }
}

/// The two numbers that go with an event. `at` is the place of the mouse on the desktop.
fn numbers(event: u32, uid: u32, version: u32, at: (i32, i32)) -> (usize, isize) {
    let pair = |low: i32, high: i32| (low as u16 as u32 | (high as u16 as u32) << 16) as usize;
    if version >= 4 {
        // Only the lower half of the number of the icon fits.
        (pair(at.0, at.1), pair(event as i32, uid as i32) as isize)
    } else {
        (uid as usize, event as isize)
    }
}

/// Pass a click on. False: the window is gone, or does not take messages from us.
pub fn press(c: Click, window: isize, message: u32, uid: u32, version: u32, at: (i32, i32)) -> bool {
    let h = HWND(window as _);
    unsafe {
        let mut process = 0;
        if GetWindowThreadProcessId(h, Some(&mut process)) == 0 {
            return false;
        }
        // The person has just clicked on us, so we may hand on the right to come to the front. Menus need it.
        let _ = AllowSetForegroundWindow(process);
        events(c, version).into_iter().all(|e| {
            let (w, l) = numbers(e, uid, version, at);
            PostMessageW(Some(h), message, WPARAM(w), LPARAM(l)).is_ok()
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn old_programs_get_the_icon_and_the_button() {
        assert_eq!(events(Click::Left, 0), [WM_LBUTTONDOWN, WM_LBUTTONUP]);
        assert_eq!(events(Click::Right, 0), [WM_RBUTTONDOWN, WM_RBUTTONUP]);
        assert_eq!(events(Click::Double, 4), [WM_LBUTTONDBLCLK, WM_LBUTTONUP]);
        assert_eq!(numbers(WM_LBUTTONUP, 532_175_291, 0, (5, 6)), (532_175_291, WM_LBUTTONUP as isize));
        assert_eq!(numbers(WM_CONTEXTMENU, 7, 3, (5, 6)), (7, WM_CONTEXTMENU as isize));
    }

    #[test]
    fn new_programs_get_the_place_as_well() {
        assert_eq!(events(Click::Right, 4), [WM_RBUTTONDOWN, WM_RBUTTONUP, WM_CONTEXTMENU]);
        // On the screen to the left of the main one, places are below zero.
        let (w, l) = numbers(WM_CONTEXTMENU, 0x1_0007, 4, (-2, 300));
        assert_eq!((w & 0xffff, w >> 16), (0xfffe, 300));
        assert_eq!((l & 0xffff, l >> 16), (WM_CONTEXTMENU as isize, 7));
    }

    #[test]
    fn a_window_that_is_gone_gets_nothing() {
        assert!(!press(Click::Left, 0, 0x8001, 1, 0, (0, 0)));
    }
}
