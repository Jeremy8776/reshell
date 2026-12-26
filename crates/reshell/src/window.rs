//! The kinds of windows. Their procedure only turns messages into events.
//!
//! - Control: never shown. Receives what Windows tells every top-level window, and the timers.
//! - Glass: shows everything and lets clicks through.
//! - Input: shows nothing, has the shape of the panel and takes the mouse. It only takes the
//!   keyboard while someone types in a text field.
//! - News: never shown. Holds the room for a bar and hears about other bars and the taskbar.
//! - Cover: shows nothing and lies where the hidden taskbar waits for the mouse.
use crate::events::{Event, Mouse, post};
use crate::{clicks, uia};
use reshell_skin::Layer;
use std::sync::atomic::{AtomicU32, Ordering::Relaxed};
use windows::Win32::Foundation::*;
use windows::Win32::Graphics::Dwm::*;
use windows::Win32::Graphics::Gdi::ClientToScreen;
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::System::SystemServices::MK_SHIFT;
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
/// The one about our icon in the notification area.
pub const TRAY_NEWS: u32 = WM_APP + 2;

/// Another Reshell was started and found this one running.
const PANEL_WANTED: u32 = WM_APP + 3;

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

/// Ask a Reshell that is running already to open its control panel. False: there is none.
pub fn ask_running() -> bool {
    unsafe {
        let Ok(w) = FindWindowW(CONTROL, None) else { return false };
        let mut process = 0;
        GetWindowThreadProcessId(w, Some(&mut process));
        // It may come to the front, because the person has just used us.
        let _ = AllowSetForegroundWindow(process);
        PostMessageW(Some(w), PANEL_WANTED, WPARAM(0), LPARAM(0)).is_ok()
    }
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

/// Below other windows, among them, or above.
fn above(layer: Layer) -> WINDOW_EX_STYLE {
    if layer == Layer::Top { WS_EX_TOPMOST } else { WINDOW_EX_STYLE(0) }
}

pub fn glass_window(layer: Layer) -> Result<Window> {
    let ex = above(layer) | WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE;
    let w = create(GLASS, ex | WS_EX_NOREDIRECTIONBITMAP | WS_EX_LAYERED | WS_EX_TRANSPARENT)?;
    unsafe {
        SetLayeredWindowAttributes(w.0, COLORREF(0), 255, LWA_ALPHA)?;
        // Without this the compositor hands out no picture of what is behind the window.
        let on = BOOL(1);
        let _ = DwmSetWindowAttribute(w.0, DWMWA_USE_HOSTBACKDROPBRUSH, &raw const on as _, 4);
    }
    Ok(w)
}

pub fn input_window(layer: Layer) -> Result<Window> {
    create(INPUT, above(layer) | WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE | WS_EX_NOREDIRECTIONBITMAP)
}

pub fn news_window() -> Result<Window> {
    create(NEWS, WS_EX_TOOLWINDOW)
}

pub fn cover_window() -> Result<Window> {
    create(COVER, WS_EX_TOPMOST | WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE | WS_EX_NOREDIRECTIONBITMAP)
}

pub fn place(w: &Window, layer: Layer, x: i32, y: i32, wide: i32, high: i32) -> Result<()> {
    // Among other windows its place in the pile is up to the person.
    let (after, keep) = match layer {
        Layer::Top => (HWND_TOPMOST, SET_WINDOW_POS_FLAGS(0)),
        Layer::Normal => (HWND_TOP, SWP_NOZORDER),
        Layer::Desktop => (HWND_BOTTOM, SET_WINDOW_POS_FLAGS(0)),
    };
    let flags = SWP_NOACTIVATE | SWP_NOOWNERZORDER | keep;
    unsafe { SetWindowPos(w.0, Some(after), x, y, wide, high, flags) }
}

/// To the top of its layer, without a new place. On the desktop that is below all other windows.
pub fn lift(w: &Window, layer: Layer) {
    let after = match layer {
        Layer::Top => HWND_TOPMOST,
        Layer::Normal => HWND_TOP,
        Layer::Desktop => HWND_BOTTOM,
    };
    let flags = SWP_NOACTIVATE | SWP_NOOWNERZORDER | SWP_NOMOVE | SWP_NOSIZE;
    let _ = unsafe { SetWindowPos(w.0, Some(after), 0, 0, 0, 0, flags) };
}

pub fn show(w: &Window, on: bool) {
    let _ = unsafe { ShowWindow(w.0, if on { SW_SHOWNOACTIVATE } else { SW_HIDE }) };
}

extern "system" fn control(h: HWND, m: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    match m {
        WM_TIMER => post(Event::Timer(wp.0)),
        WM_HOTKEY => post(Event::Shortcut),
        WM_DISPLAYCHANGE | WM_SETTINGCHANGE | WM_DPICHANGED | WM_DWMCOLORIZATIONCOLORCHANGED => {
            post(Event::Settings)
        }
        TRAY_NEWS if lp.0 as u32 == WM_LBUTTONUP => post(Event::Icon),
        PANEL_WANTED => post(Event::Icon),
        TRAY_NEWS if lp.0 as u32 == WM_RBUTTONUP => post(Event::Menu),
        // Raw mouse input, only while a panel wants to know about clicks beside it.
        WM_INPUT => {
            if clicks::pressed(lp) {
                post(Event::ClickAnywhere);
            }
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
    rest(h, m, wp, lp)
}

/// What all windows of the program do in the same way. Asking any of them to close means the program, or
/// it would go on with a panel missing. Alt and F4 is a mistake here and does nothing.
fn rest(h: HWND, m: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    match m {
        WM_CLOSE => post(Event::Quit),
        WM_SYSCOMMAND if wp.0 as u32 & 0xfff0 == SC_CLOSE => {}
        _ => return unsafe { DefWindowProcW(h, m, wp, lp) },
    }
    LRESULT(0)
}

extern "system" fn cover(h: HWND, m: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    match m {
        WM_MOUSEACTIVATE => LRESULT(MA_NOACTIVATE as isize),
        _ => rest(h, m, wp, lp),
    }
}

extern "system" fn glass(h: HWND, m: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    match m {
        WM_NCHITTEST => LRESULT(HTTRANSPARENT as isize),
        _ => rest(h, m, wp, lp),
    }
}

extern "system" fn input(h: HWND, m: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    let window = h.0 as isize;
    // Everything else works with places on the desktop, because this window moves with its panel.
    let say = |what| {
        let mut p = POINT { x: lp.0 as i16 as i32, y: (lp.0 >> 16) as i16 as i32 };
        if !matches!(what, Mouse::Wheel { .. }) {
            let _ = unsafe { ClientToScreen(h, &mut p) };
        }
        post(Event::Mouse { window, what, x: p.x, y: p.y });
    };
    let held = |k: VIRTUAL_KEY| unsafe { GetKeyState(k.0 as i32) } < 0;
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
                // Windows would say at once that the mouse left, when a test only says that it is here.
                if cfg!(not(feature = "fake-mouse")) {
                    let _ = TrackMouseEvent(&mut t);
                }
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
            WM_RBUTTONUP => say(Mouse::Right { shift: wp.0 & MK_SHIFT.0 as usize != 0 }),
            WM_MOUSEWHEEL => {
                let by = (wp.0 >> 16) as i16 as f32 / WHEEL_DELTA as f32;
                say(Mouse::Wheel { up: by > 0.0, by: by.abs() });
            }
            WM_CHAR => post(Event::Typed { window, char: wp.0 as u16 }),
            WM_KEYDOWN => {
                // AltGr is both, and types a letter.
                let ctrl = held(VK_CONTROL) && !held(VK_MENU);
                post(Event::Key { window, key: wp.0 as u16, shift: held(VK_SHIFT), ctrl })
            }
            WM_KILLFOCUS => post(Event::Blur(window)),
            WM_DPICHANGED => post(Event::Settings),
            WM_GETOBJECT => {
                if let Some(r) = uia::answer(h, wp, lp) {
                    return r;
                }
                return rest(h, m, wp, lp);
            }
            _ => return rest(h, m, wp, lp),
        }
    }
    LRESULT(0)
}
