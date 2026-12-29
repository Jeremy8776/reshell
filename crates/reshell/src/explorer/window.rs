//! Explorer's own windows, touched from outside with documented calls only: see-through while we ask what is in one, and back.
//!
//! Invariant: a window that is see-through can be told from all others by looking at it, so nothing has to be written down.
//! Whoever finds one, such as the next Reshell or the guard, can make it visible again.
use std::cell::RefCell;
use windows::Win32::Foundation::{COLORREF, HWND, LPARAM, WPARAM};
use windows::Win32::UI::Input::KeyboardAndMouse::{INPUT, INPUT_MOUSE, SendInput};
use windows::Win32::UI::WindowsAndMessaging::*;
use windows::core::BOOL;

/// Windows gives this name to the class of all windows with folders.
const CLASS: &str = "CabinetWClass";

pub fn hwnd(id: isize) -> HWND {
    HWND(id as _)
}

/// A whole window for folders, and not a part of one.
pub fn is_folder_window(id: isize) -> bool {
    let h = hwnd(id);
    let mut name = [0u16; 32];
    let n = unsafe { GetClassNameW(h, &mut name) }.max(0) as usize;
    String::from_utf16_lossy(&name[..n]) == CLASS && unsafe { GetAncestor(h, GA_ROOT) } == h
}

pub fn exists(id: isize) -> bool {
    unsafe { IsWindow(Some(hwnd(id))) }.as_bool()
}

/// All windows for folders. Explorer keeps a hidden one ready for the next time.
pub fn all(seen: bool) -> Vec<isize> {
    thread_local!(static FOUND: RefCell<Vec<isize>> = const { RefCell::new(vec![]) });
    extern "system" fn one(h: HWND, _: LPARAM) -> BOOL {
        FOUND.with_borrow_mut(|f| f.push(h.0 as isize));
        BOOL(1)
    }
    let _ = unsafe { EnumWindows(Some(one), LPARAM(0)) };
    let mut all = FOUND.take();
    all.retain(|w| is_folder_window(*w) && (!seen || unsafe { IsWindowVisible(hwnd(*w)) }.as_bool()));
    all
}

fn style(id: isize) -> u32 {
    unsafe { GetWindowLongPtrW(hwnd(id), GWL_EXSTYLE) as u32 }
}

/// False: Windows does not let us, or the window has a look of its own that we could not give back.
pub fn hide(id: isize) -> bool {
    let was = style(id);
    if was & WS_EX_LAYERED.0 != 0 {
        return false;
    }
    unsafe {
        SetWindowLongPtrW(hwnd(id), GWL_EXSTYLE, (was | WS_EX_LAYERED.0) as isize);
        SetLayeredWindowAttributes(hwnd(id), COLORREF(0), 0, LWA_ALPHA).is_ok()
    }
}

/// Only we make one so.
fn is_hidden(id: isize) -> bool {
    let (mut alpha, mut how) = (255, LAYERED_WINDOW_ATTRIBUTES_FLAGS(0));
    style(id) & WS_EX_LAYERED.0 != 0
        && unsafe { GetLayeredWindowAttributes(hwnd(id), None, Some(&mut alpha), Some(&mut how)) }.is_ok()
        && how.contains(LWA_ALPHA)
        && alpha == 0
}

/// Make these visible again. First all of them, which waits for nobody. Then the style, for which Explorer has to answer.
pub fn give_back(all: &[isize]) {
    for w in all {
        let _ = unsafe { SetLayeredWindowAttributes(hwnd(*w), COLORREF(0), 255, LWA_ALPHA) };
    }
    for w in all {
        unsafe { SetWindowLongPtrW(hwnd(*w), GWL_EXSTYLE, (style(*w) & !WS_EX_LAYERED.0) as isize) };
    }
}

/// What a Reshell that is gone has left see-through. Says whether there was any.
pub fn repair() -> bool {
    let left: Vec<isize> = all(false).into_iter().filter(|w| is_hidden(*w)).collect();
    give_back(&left);
    !left.is_empty()
}

/// Windows lets the program that had the last input take the keyboard. This is an input that does nothing: the mouse moves by
/// nothing. Only for a window that opens because the person has just asked for it.
pub fn may_take_keys() {
    let nothing = INPUT { r#type: INPUT_MOUSE, ..Default::default() };
    unsafe { SendInput(&[nothing], size_of::<INPUT>() as i32) };
}

/// Ask it to close, as its own cross does. It is not waited for.
pub fn close(id: isize) -> bool {
    unsafe { PostMessageW(Some(hwnd(id)), WM_CLOSE, WPARAM(0), LPARAM(0)) }.is_ok()
}
