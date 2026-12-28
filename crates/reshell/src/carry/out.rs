//! Carries files of ours away. Windows takes over the mouse until the person lets go, in a loop of its own on this thread.
//! Our own work goes on from a timer meanwhile, or the clock would stand still and no panel could show that it takes them.
use std::cell::Cell;
use windows::Win32::Foundation::HWND;
use windows::Win32::System::Com::IDataObject;
use windows::Win32::System::Ole::{DROPEFFECT_COPY, DROPEFFECT_LINK, DROPEFFECT_MOVE};
use windows::Win32::UI::Input::KeyboardAndMouse::{GetKeyState, VK_LBUTTON};
use windows::Win32::UI::Shell::SHDoDragDrop;
use windows::Win32::UI::WindowsAndMessaging::{
    GetForegroundWindow, KillTimer, SetForegroundWindow, SetTimer,
};

/// How often our own work gets its turn, in milliseconds.
const TURN_MS: u32 = 15;

pub struct Load {
    pub data: IDataObject,
    /// Others may move them, and not only copy.
    pub moves: bool,
}

type Turn = *mut (dyn FnMut() + 'static);

thread_local! {
    static TURN: Cell<Option<Turn>> = const { Cell::new(None) };
}

/// Returns when the person has let go. `turn` does what has to be done meanwhile. It must not be in the middle of something.
/// `ours` gets the keyboard for as long as it lasts. A panel does not take it, and then Esc would not stop the carrying but
/// go to the program in front.
pub fn carry(l: &Load, ours: HWND, turn: &mut dyn FnMut()) {
    // Let go already. Windows would drop them at once, wherever the mouse is.
    if unsafe { GetKeyState(VK_LBUTTON.0 as i32) } >= 0 {
        return;
    }
    let effects =
        if l.moves { DROPEFFECT_MOVE } else { Default::default() } | DROPEFFECT_COPY | DROPEFFECT_LINK;
    // It is taken out again below, before what it borrows can go.
    let turn: Turn = unsafe { std::mem::transmute::<*mut (dyn FnMut() + '_), Turn>(turn) };
    TURN.set(Some(turn));
    let before = unsafe { GetForegroundWindow() };
    unsafe {
        let _ = SetForegroundWindow(ours);
        let timer = SetTimer(None, 0, TURN_MS, Some(tick));
        // With the picture and the signs of Explorer. What it returns only says what the other side claims to have done. A
        // program that wants us to delete the files after a "move" has a copy now, and they stay here.
        let _ = SHDoDragDrop(None, &l.data, None, effects);
        let _ = KillTimer(None, timer);
        // Unless the program that got them has come to the front.
        if GetForegroundWindow() == ours {
            let _ = SetForegroundWindow(before);
        }
    }
    TURN.set(None);
}

extern "system" fn tick(_: HWND, _: u32, _: usize, _: u32) {
    // Not once more inside itself: a message of ours has a loop as well.
    if let Some(turn) = TURN.take() {
        unsafe { (*turn)() };
        TURN.set(Some(turn));
    }
}
