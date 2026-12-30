//! The open windows: which ones deserve a button, news about them, and what a click does.
//!
//! Which windows count follows Microsoft's description of taskbar buttons ("The Taskbar", Win32 docs):
//! visible, not owned by another window and not a tool window, unless they ask for a button.
use crate::events::{Event, post};
use crate::screens::Screen;
use std::cell::Cell;
use windows::Win32::Foundation::*;
use windows::Win32::Graphics::Dwm::*;
use windows::Win32::Graphics::Gdi::*;
use windows::Win32::System::Com::{CLSCTX_INPROC_SERVER, CoCreateInstance};
use windows::Win32::UI::Accessibility::*;
use windows::Win32::UI::Shell::{IVirtualDesktopManager, VirtualDesktopManager};
use windows::Win32::UI::WindowsAndMessaging::*;
use windows::core::BOOL;

#[derive(Clone, Debug, PartialEq)]
pub struct Found {
    pub id: isize,
    pub title: String,
    pub minimised: bool,
    pub maximised: bool,
    /// It has one size, or it is always on top of the others.
    pub floats: bool,
    /// The screen it fills completely, as games and full-screen video do.
    pub fills: Option<isize>,
    pub screen: isize,
}

pub fn hwnd(id: isize) -> HWND {
    HWND(id as _)
}

/// Every window there is, also those that are not shown, the topmost first.
pub fn all() -> Vec<HWND> {
    unsafe extern "system" fn each(h: HWND, out: LPARAM) -> BOOL {
        unsafe { (*(out.0 as *mut Vec<HWND>)).push(h) };
        BOOL(1)
    }
    let mut all: Vec<HWND> = vec![];
    let _ = unsafe { EnumWindows(Some(each), LPARAM(&raw mut all as isize)) };
    all
}

/// Every window that deserves a button, the topmost first.
pub fn list(screens: &[Screen]) -> Vec<Found> {
    all()
        .into_iter()
        .filter(|h| wants_button(*h))
        .filter_map(|h| {
            let title = Some(title(h)).filter(|t| !t.is_empty())?;
            let screen = unsafe { MonitorFromWindow(h, MONITOR_DEFAULTTONEAREST) }.0 as isize;
            let minimised = unsafe { IsIconic(h) }.as_bool();
            let (id, maximised, floats) = (h.0 as isize, maximised(h.0 as isize), floats(h));
            Some(Found { id, title, minimised, maximised, floats, fills: fills(h, screens), screen })
        })
        .collect()
}

/// Windows of programs on the other desktops of Windows, the topmost first. One that hangs is left out, because whoever asks it
/// something would wait.
pub fn elsewhere() -> Vec<isize> {
    let manager = unsafe { CoCreateInstance(&VirtualDesktopManager, None, CLSCTX_INPROC_SERVER) };
    let Ok(desktops): windows::core::Result<IVirtualDesktopManager> = manager else { return vec![] };
    let away = |h: &HWND| unsafe {
        // Store apps in the background are hidden in the same way, but they are on this desktop.
        is_main(*h)
            && hidden(*h)
            && !IsHungAppWindow(*h).as_bool()
            && desktops.IsWindowOnCurrentVirtualDesktop(*h).is_ok_and(|here| !here.as_bool())
    };
    all().into_iter().filter(|h| away(h) && !title(*h).is_empty()).map(|h| h.0 as isize).collect()
}

fn wants_button(h: HWND) -> bool {
    is_main(h) && !hidden(h)
}

/// Store apps in the background and windows on other desktops are there, but hidden.
fn hidden(h: HWND) -> bool {
    let mut cloaked = 0u32;
    let _ = unsafe { DwmGetWindowAttribute(h, DWMWA_CLOAKED, &raw mut cloaked as _, 4) };
    cloaked != 0
}

/// Whether it would deserve a button if it could be seen.
fn is_main(h: HWND) -> bool {
    unsafe {
        if !IsWindowVisible(h).as_bool() {
            return false;
        }
        let ex = WINDOW_EX_STYLE(GetWindowLongPtrW(h, GWL_EXSTYLE) as u32);
        if !ex.contains(WS_EX_APPWINDOW) {
            let owned = GetWindow(h, GW_OWNER).is_ok_and(|o| !o.is_invalid());
            if owned || ex.contains(WS_EX_TOOLWINDOW) || ex.contains(WS_EX_NOACTIVATE) {
                return false;
            }
        }
        true
    }
}

pub fn maximised(id: isize) -> bool {
    unsafe { IsZoomed(hwnd(id)) }.as_bool()
}

fn floats(h: HWND) -> bool {
    let long = |which| unsafe { GetWindowLongPtrW(h, which) } as u32;
    long(GWL_STYLE) & WS_THICKFRAME.0 == 0 || long(GWL_EXSTYLE) & WS_EX_TOPMOST.0 != 0
}

pub fn title(h: HWND) -> String {
    let mut buf = [0u16; 256];
    let n = unsafe { GetWindowTextW(h, &mut buf) };
    String::from_utf16_lossy(&buf[..n.max(0) as usize]).trim().to_string()
}

/// The screen a window covers from edge to edge. A maximised window does not count, even where there
/// is no taskbar beside it.
pub fn fills(h: HWND, screens: &[Screen]) -> Option<isize> {
    let mut r = RECT::default();
    unsafe {
        if IsIconic(h).as_bool() || GetWindowRect(h, &mut r).is_err() {
            return None;
        }
        let framed = GetWindowLongPtrW(h, GWL_STYLE) as u32 & WS_CAPTION.0 == WS_CAPTION.0;
        if framed && IsZoomed(h).as_bool() {
            return None;
        }
    }
    screens.iter().find(|s| covers(&r, &s.full)).map(|s| s.id)
}

fn covers(w: &RECT, s: &RECT) -> bool {
    w.left <= s.left && w.top <= s.top && w.right >= s.right && w.bottom >= s.bottom
}

fn ours(id: isize) -> bool {
    let mut process = 0;
    unsafe { GetWindowThreadProcessId(hwnd(id), Some(&mut process)) };
    process == std::process::id()
}

/// Screens whose topmost window fills them.
pub fn covered(all: &[Found]) -> Vec<isize> {
    let mut seen = vec![];
    let mut out = vec![];
    // The control panel may lie over a film, and that still fills the screen.
    for w in all.iter().filter(|w| !w.minimised && !ours(w.id)) {
        let on = w.fills.unwrap_or(w.screen);
        if !seen.contains(&on) {
            seen.push(on);
            if w.fills.is_some() {
                out.push(on);
            }
        }
    }
    out
}

/// Whether a window that moved now fills another screen than we know, or none any more. The other screens do not matter:
/// one of them can have a full-screen program all the time. A window without a button covers nothing.
pub fn fills_anew<'a>(mut known: impl Iterator<Item = &'a Found>, id: isize, fills: Option<isize>) -> bool {
    known.any(|w| w.id == id && w.fills != fills)
}

/// Many small pieces of news are answered together. The wait begins with the first one.
#[derive(Default)]
pub struct Gathering(bool);

impl Gathering {
    /// False: we are waiting already.
    pub fn begin(&mut self) -> bool {
        !std::mem::replace(&mut self.0, true)
    }
    pub fn end(&mut self) {
        self.0 = false;
    }
}

/// Known windows keep their order and new ones go to the end, so buttons do not jump about.
pub fn in_order(before: &[isize], now: Vec<Found>) -> Vec<Found> {
    let place = |id| before.iter().position(|b| *b == id).unwrap_or(usize::MAX);
    let mut now = now;
    now.sort_by_key(|w| place(w.id));
    now
}

/// The window in front, whatever it is.
pub fn in_front() -> Option<isize> {
    Some(unsafe { GetForegroundWindow() }.0 as isize).filter(|h| *h != 0)
}

/// The window in use; for a dialogue, the window it belongs to.
pub fn focused() -> Option<isize> {
    in_front().and_then(belongs_to)
}

/// The window that this one belongs to, which is itself if it is no dialogue.
pub fn belongs_to(id: isize) -> Option<isize> {
    (id != 0).then(|| unsafe { GetAncestor(hwnd(id), GA_ROOTOWNER) }.0 as isize)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Click {
    Restore,
    Minimise,
    Focus,
}

fn click(minimised: bool, in_use: bool) -> Click {
    match (minimised, in_use) {
        (true, _) => Click::Restore,
        (_, true) => Click::Minimise,
        _ => Click::Focus,
    }
}

/// The process of a window. `None`: the window is gone.
pub fn process(id: isize) -> Option<u32> {
    let mut process = 0;
    let thread = unsafe { GetWindowThreadProcessId(hwnd(id), Some(&mut process)) };
    (thread != 0).then_some(process)
}

/// Whether the window in front is one of ours, such as our menu or a panel someone types in.
pub fn ours_in_front() -> bool {
    let mut process = 0;
    unsafe { GetWindowThreadProcessId(GetForegroundWindow(), Some(&mut process)) };
    process == std::process::id()
}

/// Bring a window to the front, or minimise it when it is there. Windows lets us, because the click
/// that got us here went to one of our own windows.
pub fn toggle(id: isize) {
    let h = hwnd(id);
    unsafe {
        if !IsWindow(Some(h)).as_bool() {
            return;
        }
        let todo = click(IsIconic(h).as_bool(), focused() == Some(id));
        // The asynchronous form does not wait for a program that hangs.
        match todo {
            Click::Minimise => drop(ShowWindowAsync(h, SW_MINIMIZE)),
            Click::Restore => {
                let _ = ShowWindowAsync(h, SW_RESTORE);
                let _ = SetForegroundWindow(h);
            }
            Click::Focus => bring(id),
        }
    }
}

/// Bring a window to the front, also when it is minimised.
pub fn show(id: isize) {
    if unsafe { IsIconic(hwnd(id)) }.as_bool() {
        let _ = unsafe { ShowWindowAsync(hwnd(id), SW_RESTORE) };
    }
    bring(id);
}

/// Bring a window that is not minimised to the front, as far as Windows lets us.
pub fn bring(id: isize) {
    unsafe {
        // An open dialogue takes the focus instead of the window under it.
        let top = GetLastActivePopup(hwnd(id));
        let _ = SetForegroundWindow(if IsWindowVisible(top).as_bool() { top } else { hwnd(id) });
    }
}

/// Subscriptions to news about windows. Not hooks: nothing of ours runs in other programs, and no
/// keys are seen. They end with the program.
pub struct News {
    all: Vec<HWINEVENTHOOK>,
    moving: Cell<Option<(isize, HWINEVENTHOOK)>>,
    /// The process that may change the order of the windows without any other news.
    pile: Cell<Option<(u32, HWINEVENTHOOK)>>,
}

/// The order of all windows has changed, and not only that of the parts of one program. Windows says so about the desktop.
fn whole_pile(e: u32, h: HWND, object: i32, desktop: HWND) -> bool {
    e == EVENT_OBJECT_REORDER && object == OBJID_CLIENT.0 && h == desktop
}

extern "system" fn heard(_: HWINEVENTHOOK, e: u32, h: HWND, object: i32, child: i32, _: u32, _: u32) {
    if whole_pile(e, h, object, unsafe { GetDesktopWindow() }) {
        return post(Event::Apps);
    }
    if object != OBJID_WINDOW.0 || child != 0 || h.is_invalid() {
        return;
    }
    match e {
        EVENT_SYSTEM_FOREGROUND => post(Event::Focus(h.0 as isize)),
        EVENT_OBJECT_LOCATIONCHANGE => post(Event::Moved(h.0 as isize)),
        EVENT_SYSTEM_MOVESIZESTART => post(Event::Grabbed(h.0 as isize)),
        EVENT_SYSTEM_MOVESIZEEND => post(Event::LetGo(h.0 as isize)),
        // Every small part of every program is cloaked at times; only whole windows matter.
        EVENT_OBJECT_CLOAKED | EVENT_OBJECT_UNCLOAKED if unsafe { GetAncestor(h, GA_ROOT) } != h => {}
        _ => post(Event::Apps),
    }
}

fn subscribe(from: u32, to: u32, process: u32, thread: u32) -> HWINEVENTHOOK {
    let flags = WINEVENT_OUTOFCONTEXT | WINEVENT_SKIPOWNPROCESS;
    unsafe { SetWinEventHook(from, to, None, Some(heard), process, thread, flags) }
}

impl News {
    pub fn new() -> News {
        let all = vec![
            subscribe(EVENT_SYSTEM_FOREGROUND, EVENT_SYSTEM_FOREGROUND, 0, 0),
            subscribe(EVENT_SYSTEM_MINIMIZESTART, EVENT_SYSTEM_MINIMIZEEND, 0, 0),
            subscribe(EVENT_SYSTEM_MOVESIZESTART, EVENT_SYSTEM_MOVESIZEEND, 0, 0),
            subscribe(EVENT_OBJECT_CLOAKED, EVENT_OBJECT_UNCLOAKED, 0, 0),
        ];
        News { all, moving: Cell::new(None), pile: Cell::new(None) }
    }
    /// Hear when this process puts a window above others. Explorer does that with the taskbar about a second after it is
    /// hidden, and none of the other news tells us. When we do it ourselves, we do not hear it.
    pub fn follow_pile(&self, process: Option<u32>) {
        if self.pile.get().map(|p| p.0) == process {
            return;
        }
        if let Some((_, h)) = self.pile.take() {
            let _ = unsafe { UnhookWinEvent(h) };
        }
        let e = EVENT_OBJECT_REORDER;
        self.pile.set(process.map(|p| (p, subscribe(e, e, p, 0))));
    }
    /// Hear when this window moves, and no other. Moves of all windows would wake us all the time.
    pub fn follow(&self, id: Option<isize>) {
        if self.moving.get().map(|m| m.0) == id {
            return;
        }
        if let Some((_, h)) = self.moving.take() {
            let _ = unsafe { UnhookWinEvent(h) };
        }
        let Some(id) = id else { return };
        let mut process = 0;
        let thread = unsafe { GetWindowThreadProcessId(hwnd(id), Some(&mut process)) };
        if thread != 0 && process != std::process::id() {
            let e = EVENT_OBJECT_LOCATIONCHANGE;
            self.moving.set(Some((id, subscribe(e, e, process, thread))));
        }
    }
}

impl Drop for News {
    fn drop(&mut self) {
        self.follow(None);
        self.follow_pile(None);
        for h in &self.all {
            let _ = unsafe { UnhookWinEvent(*h) };
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn w(id: isize, screen: isize, fills: bool, minimised: bool) -> Found {
        let fills = fills.then_some(screen);
        Found { id, title: "x".into(), minimised, maximised: false, floats: false, fills, screen }
    }

    #[test]
    fn a_click_focuses_restores_or_minimises() {
        assert_eq!(click(false, false), Click::Focus);
        assert_eq!(click(false, true), Click::Minimise);
        assert_eq!(click(true, false), Click::Restore);
        assert_eq!(click(true, true), Click::Restore);
    }

    #[test]
    fn a_game_covers_its_screen_until_something_is_put_on_top() {
        assert_eq!(covered(&[w(1, 7, true, false), w(2, 8, false, false)]), [7]);
        assert_eq!(covered(&[w(2, 7, false, false), w(1, 7, true, false)]), [0isize; 0]);
        assert_eq!(covered(&[w(2, 7, false, true), w(1, 7, true, false)]), [7]);
        // Focus on another screen does not uncover this one.
        assert_eq!(covered(&[w(2, 8, false, false), w(1, 7, true, false)]), [7]);
    }

    #[test]
    fn a_second_screen_can_be_filled_as_well() {
        // A video fills screen 7 already. The window on screen 8 goes to full screen, and later back.
        let known = [w(1, 7, true, false), w(2, 8, false, false)];
        assert!(fills_anew(known.iter(), 2, Some(8)));
        assert!(fills_anew(known.iter(), 1, None) && fills_anew(known.iter(), 1, Some(8)));
        // Nothing new, or a window that has no button.
        assert!(!fills_anew(known.iter(), 1, Some(7)) && !fills_anew(known.iter(), 2, None));
        assert!(!fills_anew(known.iter(), 3, Some(8)));
    }

    #[test]
    fn news_without_an_end_does_not_put_off_the_look() {
        let mut g = Gathering::default();
        assert!(g.begin() && !g.begin() && !g.begin());
        g.end();
        assert!(g.begin());
    }

    #[test]
    fn only_the_order_of_whole_windows_counts() {
        let [desktop, other] = [1, 2].map(hwnd);
        assert!(whole_pile(EVENT_OBJECT_REORDER, desktop, OBJID_CLIENT.0, desktop));
        // The parts of a program, and other news.
        assert!(!whole_pile(EVENT_OBJECT_REORDER, other, OBJID_CLIENT.0, desktop));
        assert!(!whole_pile(EVENT_OBJECT_REORDER, desktop, OBJID_WINDOW.0, desktop));
        assert!(!whole_pile(EVENT_OBJECT_CLOAKED, desktop, OBJID_CLIENT.0, desktop));
    }

    #[test]
    fn covering_needs_every_edge() {
        let s = RECT { left: 0, top: 0, right: 100, bottom: 50 };
        assert!(covers(&s, &s) && covers(&RECT { left: -8, ..s }, &s));
        assert!(!covers(&RECT { bottom: 49, ..s }, &s));
    }

    #[test]
    fn buttons_keep_their_order() {
        let now = [3, 1, 9, 2].map(|i| w(i, 0, false, false)).to_vec();
        let ids: Vec<_> = in_order(&[1, 2, 3, 4], now).iter().map(|w| w.id).collect();
        assert_eq!(ids, [1, 2, 3, 9]);
    }
}
