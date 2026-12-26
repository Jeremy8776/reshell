//! The three kinds of windows. Their procedure only turns messages into events.
//!
//! - Control: never shown. Receives what Windows tells every top-level window, and the timers.
//! - Glass: shows everything and lets clicks through.
//! - Input: shows nothing, has the shape of the bar and takes the mouse. It never takes the focus.
use crate::events::{Event, Mouse, post};
use crate::uia;
use std::sync::atomic::{AtomicU32, Ordering::Relaxed};
use windows::Win32::Foundation::*;
use windows::Win32::Graphics::Dwm::*;
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::Controls::WM_MOUSELEAVE;
use windows::Win32::UI::Input::KeyboardAndMouse::*;
use windows::Win32::UI::WindowsAndMessaging::*;
use windows::core::*;

const CONTROL: PCWSTR = w!("Reshell.Control");
const GLASS: PCWSTR = w!("Reshell.Glass");
const INPUT: PCWSTR = w!("Reshell.Input");

/// The number Windows gave the message with news about other windows.
static SHELL_HOOK: AtomicU32 = AtomicU32::new(0);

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
        for (name, proc) in [(CONTROL, control as _), (GLASS, glass as _), (INPUT, input as _)] {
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

pub fn place(w: &Window, x: i32, y: i32, wide: i32, high: i32) -> Result<()> {
    unsafe { SetWindowPos(w.0, Some(HWND_TOPMOST), x, y, wide, high, SWP_NOACTIVATE | SWP_NOOWNERZORDER) }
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
            post(Event::Quit);
            return LRESULT(0);
        }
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
