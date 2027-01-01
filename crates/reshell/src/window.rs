//! The kinds of windows. Their procedure only turns messages into events.
//!
//! - Control: never shown. Receives what Windows tells every top-level window, and the timers.
//! - Glass: shows everything and lets clicks through.
//! - Input: shows nothing, has the shape of the panel and takes the mouse. It only takes the
//!   keyboard while someone types in a text field.
//! - Frame: the same for the control panel and other ordinary windows, which have a button on the taskbar.
//! - News: never shown. Holds the room for a bar and hears about other bars and the taskbar.
//! - Cover: shows nothing and lies where the hidden taskbar waits for the mouse.
//! - Answer: never shown. In the process of `reshell --do`, it hears how a command went.
//! - Marker: never shown. Its place among the windows tells whether Windows shows the desktop.
use crate::events::{Event, Held, Mouse, post};
use crate::explorer::entry;
use crate::own::frame::Frame;
use crate::{clicks, home, shortcut, sizing, uia};
use reshell_skin::Layer;
use reshell_taskbar::BAR_NEWS;
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering::Relaxed};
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

const CONTROL: &str = "Control";
const GLASS: &str = "Glass";
const INPUT: &str = "Input";
const FRAME: &str = "Frame";
const NEWS: &str = "News";
const COVER: &str = "Cover";
const MARKER: &str = "Marker";
const ANSWER: &str = "Answer";

/// The name of this kind of window, such as `Reshell.Control`. A copy with a folder of its own has other names, or it
/// would be taken for the one with the usual folder.
fn class(kind: &str) -> HSTRING {
    home::own(kind).into()
}

/// The message about our icon in the notification area. The number before it is [`BAR_NEWS`].
pub const TRAY_NEWS: u32 = WM_APP + 2;

/// Another Reshell was started and found this one running.
pub const PANEL_WANTED: u32 = WM_APP + 3;

/// The number Windows gave the message with news about other windows.
static SHELL_HOOK: AtomicU32 = AtomicU32::new(0);
/// Windows' own word that a window fills a screen, and that it does not any more. It comes for every window, also one that
/// is not in front. Not in the documentation, so nothing may depend on it alone: `Event::Moved` tells the same.
const FULL_SCREEN: u32 = 53;
const NO_FULL_SCREEN: u32 = 54;

/// `HSHELL_FLASH`: a window asks for attention.
const FLASH: u32 = HSHELL_REDRAW | 0x8000;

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
            (FRAME, frame as _),
            (NEWS, news as _),
            (COVER, cover as _),
            (MARKER, marker as _),
        ];
        for (kind, proc) in all {
            let name = class(kind);
            let class = WNDCLASSW {
                lpfnWndProc: Some(proc),
                hInstance: instance,
                lpszClassName: PCWSTR(name.as_ptr()),
                hCursor: LoadCursorW(None, IDC_ARROW)?,
                // On the button on the taskbar. The others have none.
                hIcon: if kind == FRAME {
                    crate::tray::picture(SM_CXICON, SM_CYICON)
                } else {
                    HICON::default()
                },
                ..Default::default()
            };
            if RegisterClassW(&class) == 0 {
                return Err(Error::from_thread());
            }
        }
    }
    Ok(())
}

/// Whether a Reshell with the same folder runs already.
pub fn running() -> bool {
    unsafe { FindWindowW(&class(CONTROL), None) }.is_ok()
}

/// The Reshell that is running already. It may come to the front from now on, because the person has just used us.
pub fn wake() -> Option<HWND> {
    unsafe {
        let w = FindWindowW(&class(CONTROL), None).ok()?;
        let mut process = 0;
        GetWindowThreadProcessId(w, Some(&mut process));
        let _ = AllowSetForegroundWindow(process);
        Some(w)
    }
}

fn create(kind: &str, ex: WINDOW_EX_STYLE) -> Result<Window> {
    unsafe {
        let instance: HINSTANCE = GetModuleHandleW(None)?.into();
        CreateWindowExW(
            ex,
            &class(kind),
            w!("Reshell"),
            WS_POPUP,
            0,
            0,
            0,
            0,
            None,
            None,
            Some(instance),
            None,
        )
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

/// A window that nobody sees, for the answer to a command. It is there for a moment, in a process of its own. See `commanding.rs`.
pub fn answer_window(hear: extern "system" fn(HWND, u32, WPARAM, LPARAM) -> LRESULT) -> Result<Window> {
    unsafe {
        let instance: HINSTANCE = GetModuleHandleW(None)?.into();
        let name = class(ANSWER);
        let kind = WNDCLASSW {
            lpfnWndProc: Some(hear),
            hInstance: instance,
            lpszClassName: PCWSTR(name.as_ptr()),
            ..Default::default()
        };
        // The second one in a process finds it there. If anything else is wrong, the window says so.
        RegisterClassW(&kind);
        let (ex, style, us) = (WINDOW_EX_STYLE(0), WINDOW_STYLE(0), Some(HWND_MESSAGE));
        CreateWindowExW(ex, &name, None, style, 0, 0, 0, 0, us, None, Some(instance), None).map(Window)
    }
}

/// Whether this is our own window with the icon beside the clock.
pub fn is_control(window: isize) -> bool {
    unsafe { FindWindowW(&class(CONTROL), None) }.is_ok_and(|h| h.0 as isize == window)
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

/// The same for a panel that lets the mouse through. Windows gives the mouse to the window below one that is both layered and
/// transparent, also when that belongs to another program. It cannot be seen either way, as it has no picture of its own.
pub fn silent_window(layer: Layer) -> Result<Window> {
    let ex = above(layer) | WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE | WS_EX_NOREDIRECTIONBITMAP;
    let w = create(INPUT, ex | WS_EX_LAYERED | WS_EX_TRANSPARENT)?;
    unsafe { SetLayeredWindowAttributes(w.0, COLORREF(0), 255, LWA_ALPHA)? };
    Ok(w)
}

/// The same with a button on the taskbar. `files`: it is the window for folders, which has an icon of its own.
pub fn frame_window(layer: Layer, files: bool) -> Result<Window> {
    let w = create(FRAME, above(layer) | WS_EX_APPWINDOW | WS_EX_NOREDIRECTIONBITMAP)?;
    unsafe {
        // Without these the button does not minimise it, and has no "Close window".
        SetWindowLongPtrW(w.0, GWL_STYLE, (WS_POPUP | WS_MINIMIZEBOX | WS_SYSMENU).0 as isize);
        // What is to be seen is in another window, so a preview would be empty. Windows shows the icon instead.
        let on = BOOL(1);
        let _ = DwmSetWindowAttribute(w.0, DWMWA_FORCE_ICONIC_REPRESENTATION, &raw const on as _, 4);
    }
    if files {
        entry::mark(w.0);
    }
    Ok(w)
}

pub fn restore(w: &Window) {
    if unsafe { IsIconic(w.0) }.as_bool() {
        let _ = unsafe { ShowWindow(w.0, SW_SHOWNOACTIVATE) };
    }
}

/// What its button on the taskbar says.
pub fn call(w: &Window, title: &str) {
    let _ = unsafe { SetWindowTextW(w.0, &HSTRING::from(title)) };
}

pub fn minimise(w: &Window) {
    let _ = unsafe { ShowWindow(w.0, SW_MINIMIZE) };
}

pub fn news_window() -> Result<Window> {
    create(NEWS, WS_EX_TOOLWINDOW)
}

pub fn cover_window() -> Result<Window> {
    create(COVER, WS_EX_TOPMOST | WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE | WS_EX_NOREDIRECTIONBITMAP)
}

/// See `desktop.rs`.
pub fn marker_window() -> Result<Window> {
    create(MARKER, WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE)
}

/// Its place in the pile stays: moving a panel must not bring it above those of other skins.
pub fn place(w: &Window, x: i32, y: i32, wide: i32, high: i32) -> Result<()> {
    let flags = SWP_NOACTIVATE | SWP_NOOWNERZORDER | SWP_NOZORDER;
    unsafe { SetWindowPos(w.0, None, x, y, wide, high, flags) }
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

/// So many windows we look at to find ours. The order can change while we do.
const MOST_WINDOWS: usize = 10_000;

/// Right below the lowest of `others`, unless it is below all of them already.
pub fn below(w: HWND, others: &[HWND]) {
    let from = |way| {
        let next = move |h: &HWND| unsafe { GetWindow(*h, way) }.ok();
        std::iter::successors(next(&w), next).take(MOST_WINDOWS).filter(|h| others.contains(h))
    };
    // Nearly always they are right above it.
    if from(GW_HWNDPREV).take(others.len()).count() == others.len() {
        return;
    }
    if let Some(lowest) = from(GW_HWNDNEXT).last() {
        let flags = SWP_NOACTIVATE | SWP_NOOWNERZORDER | SWP_NOMOVE | SWP_NOSIZE;
        let _ = unsafe { SetWindowPos(w, Some(lowest), 0, 0, 0, 0, flags) };
    }
}

/// Above all windows but those that are always on top. Windows does not let us do that directly while another program is
/// in front, but a window that was always on top lands there.
pub fn lift_over_all(w: &Window) {
    let flags = SWP_NOACTIVATE | SWP_NOOWNERZORDER | SWP_NOMOVE | SWP_NOSIZE;
    for after in [HWND_TOPMOST, HWND_NOTOPMOST] {
        let _ = unsafe { SetWindowPos(w.0, Some(after), 0, 0, 0, 0, flags) };
    }
}

/// Whether it is hidden or minimised, whoever has done that.
pub fn is_away(w: &Window) -> bool {
    unsafe { !IsWindowVisible(w.0).as_bool() || IsIconic(w.0).as_bool() }
}

pub fn show(w: &Window, on: bool) {
    let _ = unsafe { ShowWindow(w.0, if on { SW_SHOWNOACTIVATE } else { SW_HIDE }) };
}

extern "system" fn control(h: HWND, m: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    match m {
        WM_TIMER => post(Event::Timer(wp.0)),
        WM_HOTKEY => post(Event::Shortcut(wp.0 as i32)),
        WM_DISPLAYCHANGE | WM_SETTINGCHANGE | WM_DPICHANGED | WM_DWMCOLORIZATIONCOLORCHANGED => {
            post(Event::Settings)
        }
        TRAY_NEWS if lp.0 as u32 == WM_LBUTTONUP => post(Event::Icon),
        PANEL_WANTED => post(Event::Icon),
        WM_COPYDATA => return LRESULT(unsafe { crate::passed_on::take(wp, lp) }),
        TRAY_NEWS if lp.0 as u32 == WM_RBUTTONUP => post(Event::Menu(None)),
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
        _ if m == SHELL_HOOK.load(Relaxed) && m != 0 && wp.0 as u32 == FLASH => post(Event::Attention(lp.0)),
        _ if m == SHELL_HOOK.load(Relaxed) && m != 0 => match wp.0 as u32 & 0x7fff {
            HSHELL_REDRAW => post(Event::Renamed(lp.0)),
            HSHELL_WINDOWCREATED
            | HSHELL_WINDOWDESTROYED
            | HSHELL_WINDOWACTIVATED
            | HSHELL_WINDOWREPLACED
            | HSHELL_MONITORCHANGED
            | FULL_SCREEN
            | NO_FULL_SCREEN => post(Event::Apps),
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
        WM_MOUSEMOVE | WM_MOUSELEAVE => {
            let left = m == WM_MOUSELEAVE;
            if !left {
                tell_when_left(h);
            }
            let mut p = POINT { x: lp.0 as i16 as i32, y: (lp.0 >> 16) as i16 as i32 };
            let _ = unsafe { ClientToScreen(h, &mut p) };
            post(Event::Brink { what: if left { Mouse::Leave } else { Mouse::Move }, x: p.x, y: p.y });
            LRESULT(0)
        }
        _ => rest(h, m, wp, lp),
    }
}

extern "system" fn marker(h: HWND, m: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    rest(h, m, wp, lp)
}

/// Windows is to send `WM_MOUSELEAVE` once.
fn tell_when_left(h: HWND) {
    let mut t = TRACKMOUSEEVENT {
        cbSize: size_of::<TRACKMOUSEEVENT>() as u32,
        dwFlags: TME_LEAVE,
        hwndTrack: h,
        dwHoverTime: 0,
    };
    // Windows would say at once that the mouse left, when a test only says that it is here.
    if cfg!(not(feature = "fake-mouse")) {
        let _ = unsafe { TrackMouseEvent(&mut t) };
    }
}

extern "system" fn glass(h: HWND, m: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    match m {
        WM_NCHITTEST => LRESULT(HTTRANSPARENT as isize),
        _ => rest(h, m, wp, lp),
    }
}

/// The window that takes the mouse, of the control panel and of panels with `window = true`. It can be minimised, and closing it
/// closes only it.
extern "system" fn frame(h: HWND, m: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    let tell = |what| post(Event::Frame(h.0 as isize, what));
    match m {
        WM_DESTROY => {
            entry::unmark(h);
            return input(h, m, wp, lp);
        }
        WM_CLOSE => tell(Frame::Close),
        WM_SYSCOMMAND if wp.0 as u32 & 0xfff0 == SC_CLOSE => tell(Frame::Close),
        WM_SETCURSOR if sizing::cursor(h) => return LRESULT(1),
        WM_SIZE => match wp.0 as u32 {
            SIZE_MINIMIZED => tell(Frame::Minimised(true)),
            SIZE_RESTORED => tell(Frame::Minimised(false)),
            _ => {}
        },
        WM_ACTIVATE => {
            if wp.0 as u32 & 0xffff != WA_INACTIVE && wp.0 >> 16 == 0 {
                tell(Frame::Front);
            }
            // Windows gives it the keyboard here.
            return unsafe { DefWindowProcW(h, m, wp, lp) };
        }
        _ => return input(h, m, wp, lp),
    }
    LRESULT(0)
}

/// Whether the last message from the mouse said that Shift is down. Only a test needs this: what it posts does not reach the
/// keyboard of Windows.
pub fn shift_told() -> bool {
    SHIFT.load(Relaxed)
}
static SHIFT: AtomicBool = AtomicBool::new(false);

extern "system" fn input(h: HWND, m: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    let window = h.0 as isize;
    if cfg!(feature = "fake-mouse") && matches!(m, WM_MOUSEMOVE | WM_LBUTTONDOWN | WM_LBUTTONUP) {
        SHIFT.store(wp.0 & MK_SHIFT.0 as usize != 0, Relaxed);
    }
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
                tell_when_left(h);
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
            WM_MBUTTONUP => say(Mouse::Middle),
            WM_XBUTTONUP => {
                say(Mouse::Side { back: (wp.0 >> 16) as u16 == XBUTTON1 });
                // Unlike the others this one wants to hear that somebody took it.
                return LRESULT(1);
            }
            WM_MOUSEWHEEL => {
                let by = (wp.0 >> 16) as i16 as f32 / WHEEL_DELTA as f32;
                say(Mouse::Wheel { up: by > 0.0, by: by.abs() });
            }
            WM_KEYDOWN | WM_SYSKEYDOWN if shortcut::listening() => {
                // Not a key that is still down from before.
                if lp.0 & (1 << 30) == 0 {
                    let mods = [
                        (held(VK_LWIN) || held(VK_RWIN), MOD_WIN),
                        (held(VK_CONTROL), MOD_CONTROL),
                        (held(VK_MENU), MOD_ALT),
                        (held(VK_SHIFT), MOD_SHIFT),
                    ];
                    let mods = mods.iter().filter(|m| m.0).fold(HOT_KEY_MODIFIERS(0), |all, m| all | m.1);
                    post(Event::Pressed { mods, key: wp.0 as u16 })
                }
            }
            // As in the Start menu of Windows: what the keyboard is at goes to another place.
            WM_SYSKEYDOWN if held(VK_SHIFT) && matches!(VIRTUAL_KEY(wp.0 as u16), VK_LEFT | VK_UP) => {
                post(Event::Reorder { window, back: true })
            }
            WM_SYSKEYDOWN if held(VK_SHIFT) && matches!(VIRTUAL_KEY(wp.0 as u16), VK_RIGHT | VK_DOWN) => {
                post(Event::Reorder { window, back: false })
            }
            // Alt and a key that a skin may have a use for. All others are for Windows, such as Alt and F4 or Space.
            WM_SYSKEYDOWN if held(VK_MENU) && for_a_skin(VIRTUAL_KEY(wp.0 as u16)) => {
                let its = Held {
                    shift: held(VK_SHIFT),
                    alt: true,
                    again: lp.0 & (1 << 30) != 0,
                    ..Default::default()
                };
                post(Event::Key { window, key: wp.0 as u16, held: its })
            }
            WM_SYSKEYDOWN if wp.0 as u16 == VK_F10.0 && held(VK_SHIFT) => post(Event::Key {
                window,
                key: wp.0 as u16,
                held: Held { shift: true, ..Default::default() },
            }),
            // Windows would look for a menu that is not there, and beep.
            WM_SYSCHAR => {}
            WM_CHAR => post(Event::Typed { window, char: wp.0 as u16 }),
            // Held down, it would open and close something again and again. A text field gets its spaces as letters.
            WM_KEYDOWN if wp.0 as u16 == VK_SPACE.0 && lp.0 & (1 << 30) != 0 => {}
            WM_KEYDOWN => {
                // AltGr is both, and types a letter.
                let ctrl = held(VK_CONTROL) && !held(VK_MENU);
                let its = Held { shift: held(VK_SHIFT), ctrl, alt: false, again: lp.0 & (1 << 30) != 0 };
                post(Event::Key { window, key: wp.0 as u16, held: its })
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

/// Whether a panel may get this key together with Alt.
fn for_a_skin(key: VIRTUAL_KEY) -> bool {
    matches!(key, VK_LEFT | VK_RIGHT | VK_UP | VK_DOWN | VK_RETURN | VK_HOME | VK_END)
        || matches!(key.0, 0x30..=0x39 | 0x41..=0x5a)
}
