//! The stand-in for the taskbar. `Shell_NotifyIcon` looks for the first window of the class `Shell_TrayWnd` and sends
//! it what a program says about its icon. For about a second that is a window of ours, which writes it down and
//! passes it on to the real one. Programs with an icon are told that there is a new taskbar, so they say it again.
//!
//! Everything else for the taskbar comes to us as well in that time, such as `SHAppBarMessage`, with which the
//! taskbar is hidden and given back. It is passed on without a change, and the answer goes back to who asked.
//!
//! Invariants:
//! - There is no stand-in without a real taskbar. Explorer makes none when it finds such a window as it starts, so
//!   ours goes as soon as the real one does.
//! - It is gone when [`listen`] returns, and that is after `limit` and [`QUIET`] at the latest.
//! - No answer is waited for longer than [`PATIENCE`].
use crate::Key;
use crate::wire::{self, CHANGE, Kind, Told};
use std::cell::RefCell;
use std::time::{Duration, Instant};
use windows::Win32::Foundation::*;
use windows::Win32::System::DataExchange::COPYDATASTRUCT;
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::WindowsAndMessaging::*;
use windows::core::{PCWSTR, w};

const TASKBAR: PCWSTR = w!("Shell_TrayWnd");
/// The title of our window. The real one has none, so whoever needs the real one can tell them apart.
pub const TITLE: &str = "Reshell stand-in";
/// Programs say one thing after the other: first that there is an icon, then how it wants its clicks.
const QUIET: Duration = Duration::from_millis(150);
/// For the answer of Explorer to one message.
const PATIENCE: u32 = 2000;
/// How often to look whether the real taskbar is still there.
const LOOK: u32 = 25;
/// More than any message about an icon or a bar has.
const MOST_BYTES: u32 = 64 * 1024;

struct State {
    real: HWND,
    /// The icons that are asked about.
    wanted: Vec<Key>,
    told: RefCell<Vec<Told>>,
}

thread_local! {
    /// Set while this thread has a stand-in.
    static STATE: RefCell<Option<std::rc::Rc<State>>> = const { RefCell::new(None) };
}

fn is_ours(h: HWND) -> bool {
    let mut b = [0u16; 64];
    // This does not send a message to the window, so it cannot hang.
    let n = unsafe { InternalGetWindowText(h, &mut b) }.max(0) as usize;
    String::from_utf16_lossy(&b[..n]) == TITLE
}

/// The taskbar of Explorer.
fn real() -> Option<HWND> {
    let mut last = None;
    loop {
        let h = unsafe { FindWindowExW(None, last, TASKBAR, None) }.ok()?;
        if !is_ours(h) {
            return Some(h);
        }
        last = Some(h);
    }
}

/// Whether a program has said which message it wants for clicks on this icon.
fn answered(told: &[Told], k: &Key) -> bool {
    // Some make a new window for it.
    let moved = |t: &Told| match k {
        Key::Window(w, uid) => t.uid == *uid && !unsafe { IsWindow(Some(HWND(*w as _))) }.as_bool(),
        Key::Guid(_) => false,
    };
    told.iter().any(|t| (t.key == *k || moved(t)) && t.kind != Kind::Delete && t.message.is_some())
}

/// Stand in for the taskbar, and tell the windows `ask` that there is a new one. Returns what programs said about
/// their icons: once all that are `wanted` have an answer and nothing more comes, or after `limit`.
///
/// It keeps this thread busy. The thread must have no other windows.
pub fn listen(ask: &[isize], wanted: Vec<Key>, limit: Duration) -> Vec<Told> {
    let Some(real) = real() else { return vec![] };
    let state = std::rc::Rc::new(State { real, wanted, told: RefCell::default() });
    STATE.set(Some(state.clone()));
    if let Some(window) = stand_in(real) {
        let news = unsafe { RegisterWindowMessageW(w!("TaskbarCreated")) };
        for h in ask {
            // Programs that run as administrator may not take it from us. They stay unknown.
            let _ = unsafe { PostMessageW(Some(HWND(*h as _)), news, WPARAM(0), LPARAM(0)) };
        }
        wait(window, &state, limit);
        let _ = unsafe { DestroyWindow(window) };
    }
    STATE.set(None);
    state.told.take()
}

fn wait(window: HWND, state: &State, limit: Duration) {
    let end = Instant::now() + limit;
    let (mut heard, mut last) = (0, Instant::now());
    loop {
        unsafe {
            MsgWaitForMultipleObjects(None, false, LOOK, QS_ALLINPUT);
            let mut m = MSG::default();
            while PeekMessageW(&mut m, None, 0, 0, PM_REMOVE).as_bool() {
                DispatchMessageW(&m);
            }
            if !IsWindow(Some(state.real)).as_bool() {
                return;
            }
            // Explorer may have brought its own to the top.
            if FindWindowW(TASKBAR, None).is_ok_and(|h| h != window) {
                to_the_top(window);
            }
        }
        let now = Instant::now();
        let told = state.told.borrow();
        if told.len() != heard {
            (heard, last) = (told.len(), now);
        }
        if now >= end || (now - last >= QUIET && state.wanted.iter().all(|k| answered(&told, k))) {
            return;
        }
    }
}

fn to_the_top(h: HWND) {
    let _ =
        unsafe { SetWindowPos(h, Some(HWND_TOPMOST), 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE) };
}

/// It is never shown, and has the place of the real one for those who ask where the taskbar is.
fn stand_in(real: HWND) -> Option<HWND> {
    unsafe {
        let instance: HINSTANCE = GetModuleHandleW(None).ok()?.into();
        let class = WNDCLASSW {
            lpfnWndProc: Some(procedure),
            hInstance: instance,
            lpszClassName: TASKBAR,
            ..Default::default()
        };
        // Fails from the second time on, because it is there already.
        RegisterClassW(&class);
        let mut r = RECT::default();
        let _ = GetWindowRect(real, &mut r);
        let ex = WS_EX_TOPMOST | WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE;
        let title: Vec<u16> = TITLE.encode_utf16().chain([0]).collect();
        let (wide, high) = (r.right - r.left, r.bottom - r.top);
        let h = CreateWindowExW(
            ex,
            TASKBAR,
            PCWSTR(title.as_ptr()),
            WS_POPUP,
            r.left,
            r.top,
            wide,
            high,
            None,
            None,
            Some(instance),
            None,
        )
        .ok()?;
        // Programs that run as administrator are above us and may send this anyway. Those in a sandbox are below.
        let _ = ChangeWindowMessageFilterEx(h, WM_COPYDATA, MSGFLT_ALLOW, None);
        to_the_top(h);
        Some(h)
    }
}

extern "system" fn procedure(h: HWND, m: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    // Answers can take a moment, and other messages come in meanwhile. So nothing stays borrowed.
    let Some(state) = STATE.with_borrow(|s| s.clone()) else {
        return unsafe { DefWindowProcW(h, m, wp, lp) };
    };
    match m {
        WM_COPYDATA => copy(&state, wp, lp),
        // Orders for the taskbar from other programs, such as the one to show the desktop.
        WM_COMMAND | WM_USER.. => pass(state.real, m, wp, lp),
        _ => unsafe { DefWindowProcW(h, m, wp, lp) },
    }
}

/// To the real one, in the same way as it came.
fn pass(real: HWND, m: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    unsafe {
        if !InSendMessage().as_bool() {
            let _ = PostMessageW(Some(real), m, wp, lp);
            return LRESULT(0);
        }
        let mut answer = 0usize;
        SendMessageTimeoutW(real, m, wp, lp, SMTO_ABORTIFHUNG, PATIENCE, Some(&mut answer));
        LRESULT(answer as isize)
    }
}

/// `lp` is a COPYDATASTRUCT that Windows has copied for us.
fn copy(state: &State, wp: WPARAM, lp: LPARAM) -> LRESULT {
    let Some(c) = (unsafe { (lp.0 as *const COPYDATASTRUCT).as_ref() }) else { return LRESULT(0) };
    let answer = pass(state.real, WM_COPYDATA, wp, lp);
    if c.dwData != 1 || c.lpData.is_null() || c.cbData > MOST_BYTES {
        return answer;
    }
    let bytes = unsafe { std::slice::from_raw_parts(c.lpData as *const u8, c.cbData as usize) };
    if let Some(told) = wire::read(bytes) {
        // A new taskbar would not know this icon. Some programs only change theirs, and add it when that fails.
        let unknown = told.kind == Kind::Change && told.message.is_none() && state.wanted.contains(&told.key);
        let mut all = state.told.borrow_mut();
        let refused = unknown && !answered(&all, &told.key);
        all.push(told);
        if refused {
            return LRESULT(0);
        }
    }
    if answer.0 != 0 || !wire::adds(bytes) {
        return answer;
    }
    // Explorer has this icon already, because its taskbar is not really a new one. Some programs give up when their
    // icon is refused, so what they say about it is passed on as a change, and that one succeeds.
    let mut again = bytes.to_vec();
    again[4..8].copy_from_slice(&CHANGE.to_le_bytes());
    let c = COPYDATASTRUCT { lpData: again.as_mut_ptr() as _, ..*c };
    pass(state.real, WM_COPYDATA, wp, LPARAM(&raw const c as isize))
}
