//! Every question and message of Reshell in a box of Windows. Such a box needs a window of ours to belong to, and Windows
//! gives that one the keyboard when the box closes. Nobody can see it, so what is typed next would go nowhere. The window
//! that had the keyboard before gets it back instead.
use windows::Win32::Foundation::HWND;
use windows::Win32::UI::WindowsAndMessaging::*;
use windows::core::{HSTRING, PCWSTR};

/// Waits for the answer. `owner` is the window that nobody can see, or one of ours that is in use.
pub fn show(owner: HWND, text: &str, title: PCWSTR, kind: MESSAGEBOX_STYLE) -> MESSAGEBOX_RESULT {
    unsafe {
        let before = GetForegroundWindow();
        let answer =
            MessageBoxW(Some(owner), &HSTRING::from(text), title, kind | MB_SETFOREGROUND | MB_TOPMOST);
        if goes_back(owner, before, GetForegroundWindow()) {
            let _ = SetForegroundWindow(before);
        }
        answer
    }
}

/// Whether the window from before gets the keyboard. Not when the person has gone to another window meanwhile.
fn goes_back(owner: HWND, before: HWND, now: HWND) -> bool {
    now == owner && before != owner && !before.is_invalid()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_keyboard_does_not_stay_with_a_window_that_nobody_sees() {
        let [owner, panel, other] = [1, 2, 3].map(|n: isize| HWND(n as _));
        assert!(goes_back(owner, panel, owner));
        // The person uses something else now.
        assert!(!goes_back(owner, panel, other));
        assert!(!goes_back(owner, panel, HWND::default()));
        // There is nobody to give it to.
        assert!(!goes_back(owner, HWND::default(), owner));
        assert!(!goes_back(owner, owner, owner));
    }
}
