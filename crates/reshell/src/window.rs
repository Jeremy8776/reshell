//! The kinds of windows. Their procedure only turns messages into events.
//!
//! - Control: never shown. Receives what Windows tells every top-level window, and the timers.
//! - Glass: shows everything and lets clicks through.
//! - Input: shows nothing, has the shape of the bar and takes the mouse. It never takes the focus.
//! - News: never shown. Holds the room for a bar and hears about other bars and the taskbar.
//! - Cover: shows nothing and lies where the hidden taskbar waits for the mouse.
use crate::events::{Event, Mouse, post};
use crate::uia;
use std::sync::atomic::{AtomicU32, Ordering::Relaxed};
use windows::Win32::Foundation::*;
use windows::Win32::Graphics::Dwm::*;
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::Controls::WM_MOUSELEAVE;
use windows::Win32::UI::Input::KeyboardAndMouse::*;
use windows::Win32::UI::Shell::{ABN_POSCHANGED, ABN_STATECHANGE};
use windows::Win32::UI::WindowsAndMessaging::*;
use windows::core::*;

const CONTROL: PCWSTR = w!("Reshell.Control");
const GLASS: PCWSTR = w!("Reshell.Glass");
const INPUT: PCWSTR = w!("Reshell.Input");
const NEWS: PCWSTR = w!("Reshell.News");
const COVER: PCWSTR = w!("Reshell.Cover");

/// The message in which Windows sends news about bars at the screen edges.
pub const BAR_NEWS: u32 = WM_APP + 1;

/// The number Windows gave the message with news about other windows.
static SHELL_HOOK: AtomicU32 = AtomicU32::new(0);
/// The same for the message that Explorer has made a new taskbar.
static NEW_TASKBAR: AtomicU32 = AtomicU32::new(0);

/// Closes the window when dropped.
pub struct Window(pub HWND);

impl Drop for Window {
    fn drop(&mut self) {
        let _ = unsafe { DestroyWindow(self.0) };
    }
}

pub fn register() -> Result<()> {
    unsafe {
        let instance: HINSTANCE = GetModuleHandleW(None)?.into();
        let all = [
            (CONTROL, control as _),
            (GLASS, glass as _),
            (INPUT, input as _),
            (NEWS, news as _),
            (COVER, cover as _),
        ];
        for (name, proc) in all {
            let class = WNDCLASSW {
                lpfnWndProc: Some(proc),
                hInstance: instance,
                lpszClassName: name,
                hCursor: LoadCursorW(None, IDC_ARROW)?,
                ..Default::default()
            };
            if RegisterClassW(&class) == 0 {
                return Err(Error::from_thread());
            }
        }
    }
    Ok(())
}

fn create(class: PCWSTR, ex: WINDOW_EX_STYLE) -> Result<Window> {
    unsafe {
        let instance: HINSTANCE = GetModuleHandleW(None)?.into();
        CreateWindowExW(ex, class, w!("Reshell"), WS_POPUP, 0, 0, 0, 0, None, None, Some(instance), None)
            .map(Window)
    }
}

pub fn control_window() -> Result<Window> {
    let w = create(CONTROL, WS_EX_TOOLWINDOW)?;
    unsafe {
        SHELL_HOOK.store(RegisterWindowMessageW(w!("SHELLHOOK")), Relaxed);
        NEW_TASKBAR.store(RegisterWindowMessageW(w!("TaskbarCreated")), Relaxed);
        if !RegisterShellHookWindow(w.0).as_bool() {
            return Err(Error::from_thread());
        }
    }
    Ok(w)
}

pub fn glass_window() -> Result<Window> {
    let ex = WS_EX_TOPMOST | WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE;
    let w = create(GLASS, ex | WS_EX_NOREDIRECTIONBITMAP | WS_EX_LAYERED | WS_EX_TRANSPARENT)?;
    unsafe {
        SetLayeredWindowAttributes(w.0, COLORREF(0), 255, LWA_ALPHA)?;
        // Without this the compositor hands out no picture of what is behind the window.
        let on = BOOL(1);
        let _ = DwmSetWindowAttribute(w.0, DWMWA_USE_HOSTBACKDROPBRUSH, &raw const on as _, 4);
    }
    Ok(w)
}

pub fn input_window() -> Result<Window> {
    create(INPUT, WS_EX_TOPMOST | WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE | WS_EX_NOREDIRECTIONBITMAP)
}

pub fn news_window() -> Result<Window> {
    create(NEWS, WS_EX_TOOLWINDOW)
}

pub fn cover_window() -> Result<Window> {
    create(COVER, WS_EX_TOPMOST | WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE | WS_EX_NOREDIRECTIONBITMAP)
}

pub fn place(w: &Window, x: i32, y: i32, wide: i32, high: i32) -> Result<()> {
    unsafe { SetWindowPos(w.0, Some(HWND_TOPMOST), x, y, wide, high, SWP_NOACTIVATE | SWP_NOOWNERZORDER) }
}

/// Above other windows that want to be on top, without a new place.
pub fn raise(w: &Window) {
    let flags = SWP_NOACTIVATE | SWP_NOOWNERZORDER | SWP_NOMOVE | SWP_NOSIZE;
    let _ = unsafe { SetWindowPos(w.0, Some(HWND_TOPMOST), 0, 0, 0, 0, flags) };
}

pub fn show(w: &Window, on: bool) {
    let _ = unsafe { ShowWindow(w.0, if on { SW_SHOWNOACTIVATE } else { SW_HIDE }) };
}

extern "system" fn control(h: HWND, m: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    match m {
        WM_TIMER => post(Event::Timer(wp.0)),
        WM_DISPLAYCHANGE | WM_SETTINGCHANGE | WM_DPICHANGED | WM_DWMCOLORIZATIONCOLORCHANGED => {
            post(Event::Settings)
        }
        WM_TIMECHANGE => post(Event::ClockSet),
        WM_POWERBROADCAST => post(Event::ClockSet),
        // Someone asked us to close: the installer of an update, or the end of the session.
        WM_CLOSE | WM_ENDSESSION if m == WM_CLOSE || wp.0 != 0 => {
            if m == WM_ENDSESSION {
                // Windows may end us as soon as this returns, so the queue is too late.
                crate::takeover::session_ends();
            }
            post(Event::Quit);
            return LRESULT(0);
        }
        _ if m == NEW_TASKBAR.load(Relaxed) && m != 0 => post(Event::Explorer),
        _ if m == SHELL_HOOK.load(Relaxed) && m != 0 => match wp.0 as u32 & 0x7fff {
            HSHELL_REDRAW => post(Event::Renamed(lp.0)),
            HSHELL_WINDOWCREATED
            | HSHELL_WINDOWDESTROYED
            | HSHELL_WINDOWACTIVATED
            | HSHELL_WINDOWREPLACED => post(Event::Apps),
            _ => {}
        },
        _ => {}
    }
    unsafe { DefWindowProcW(h, m, wp, lp) }
}

extern "system" fn news(h: HWND, m: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    if m == BAR_NEWS && matches!(wp.0 as u32, ABN_STATECHANGE | ABN_POSCHANGED) {
        post(Event::Settings);
    }
    unsafe { DefWindowProcW(h, m, wp, lp) }
}

extern "system" fn cover(h: HWND, m: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    match m {
        WM_MOUSEACTIVATE => LRESULT(MA_NOACTIVATE as isize),
        _ => unsafe { DefWindowProcW(h, m, wp, lp) },
    }
}

extern "system" fn glass(h: HWND, m: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    match m {
        WM_NCHITTEST => LRESULT(HTTRANSPARENT as isize),
        _ => unsafe { DefWindowProcW(h, m, wp, lp) },
    }
}

extern "system" fn input(h: HWND, m: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    let (x, y) = (lp.0 as i16 as i32, (lp.0 >> 16) as i16 as i32);
    let say = |what| post(Event::Mouse { window: h.0 as isize, what, x, y });
    unsafe {
        match m {
            WM_MOUSEACTIVATE => return LRESULT(MA_NOACTIVATE as isize),
            WM_MOUSEMOVE => {
                let mut t = TRACKMOUSEEVENT {
                    cbSize: size_of::<TRACKMOUSEEVENT>() as u32,
                    dwFlags: TME_LEAVE,
                    hwndTrack: h,
                    dwHoverTime: 0,
                };
                let _ = TrackMouseEvent(&mut t);
                say(Mouse::Move);
            }
            WM_MOUSELEAVE => say(Mouse::Leave),
            WM_LBUTTONDOWN => {
                SetCapture(h);
                say(Mouse::Down);
            }
            WM_LBUTTONUP => {
                say(Mouse::Up);
                let _ = ReleaseCapture();
            }
            WM_CAPTURECHANGED => say(Mouse::Cancel),
            WM_RBUTTONUP => say(Mouse::Menu),
            WM_DPICHANGED => post(Event::Settings),
            WM_GETOBJECT => {
                if let Some(r) = uia::answer(h, wp, lp) {
                    return r;
                }
                return DefWindowProcW(h, m, wp, lp);
            }
            _ => return DefWindowProcW(h, m, wp, lp),
        }
    }
    LRESULT(0)
}
