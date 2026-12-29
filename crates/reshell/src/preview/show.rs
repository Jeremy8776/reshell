//! One file that is being shown: its picture first, and then, where Windows has a preview handler for it, all of it.
//!
//! Invariants:
//! - All of it happens on a thread of its own, and nobody ever waits for that. A handler that hangs only keeps its thread.
//! - At most [`MOST`] such threads look into files. With that many stuck, other files show their icon.
//! - What is let go of is off the screen at once, however long the handler takes to end.
use super::handler::{self, Running};
use super::trust::{May, may};
use crate::events::{Event, Image, post};
use crate::icons;
use reshell_sources::path_of;
use std::path::Path;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicIsize, AtomicU32, AtomicU64, AtomicUsize, Ordering::SeqCst};
use std::time::Duration;
use windows::Win32::Foundation::*;
use windows::Win32::System::Com::*;
use windows::Win32::System::Threading::GetCurrentThreadId;
use windows::Win32::UI::Shell::{IShellItemImageFactory, SHCreateItemFromParsingName, SIIGBF_THUMBNAILONLY};
use windows::Win32::UI::WindowsAndMessaging::*;
use windows::core::HSTRING;

const MOST: usize = 4;
/// Whoever goes through a folder with an arrow held down passes most files sooner than this.
const PASSING: Duration = Duration::from_millis(80);
/// Windows makes no larger ones for us, see `icons::pixels`.
const LARGEST: i32 = 1024;

/// Where a file is: an allowed folder, the way down from there, and its name.
pub type Way = (String, Vec<String>, String);

/// What the thread has got done.
#[derive(Debug)]
pub enum Got {
    Picture(Image),
    /// The handler has drawn, and its window can be shown.
    Handler,
}

static RUNNING: AtomicUsize = AtomicUsize::new(0);

/// One of the places for threads, free again when it goes.
struct Place;

impl Place {
    fn take() -> Option<Place> {
        // One too many goes again at once. Who is refused meanwhile asks again.
        let (before, place) = (RUNNING.fetch_add(1, SeqCst), Place);
        (before < MOST).then_some(place)
    }
}

impl Drop for Place {
    fn drop(&mut self) {
        RUNNING.fetch_sub(1, SeqCst);
    }
}

/// What both threads know.
#[derive(Default)]
struct Common {
    stop: AtomicBool,
    /// Once it can take messages.
    thread: AtomicU32,
    /// The window of the handler, once it has drawn.
    host: AtomicIsize,
}

impl Common {
    fn stopped(&self) -> bool {
        self.stop.load(SeqCst)
    }
}

pub struct Show {
    /// Tells its news from those of others.
    pub number: u64,
    common: Arc<Common>,
    /// The window that this belongs to, which is one among others. `None`: a panel above all of them.
    over: Option<isize>,
}

impl Show {
    /// `size` is the room for it in physical pixels.
    pub fn begin(way: Way, size: (i32, i32), over: Option<isize>) -> Show {
        static NEXT: AtomicU64 = AtomicU64::new(1);
        let (number, common) = (NEXT.fetch_add(1, SeqCst), Arc::new(Common::default()));
        let its = common.clone();
        // Without a thread there is only the icon.
        let _ =
            std::thread::Builder::new().name("preview".into()).spawn(move || look(number, &way, size, &its));
        Show { number, common, over }
    }

    fn host(&self) -> Option<HWND> {
        Some(self.common.host.load(SeqCst)).filter(|h| *h != 0).map(|h| HWND(h as _))
    }
    pub fn ready(&self) -> bool {
        self.host().is_some()
    }

    /// Whether this window is the one of the handler, or in it.
    pub fn holds(&self, window: isize) -> bool {
        self.host().is_some_and(|h| unsafe { GetAncestor(HWND(window as _), GA_ROOT) } == h)
    }

    /// The window that it has to come right after to lie over ours, and what `SetWindowPos` has to know for that.
    /// It is not owned by ours: then a handler that hangs would hold us up as well.
    fn after(&self, h: HWND) -> (Option<HWND>, SET_WINDOW_POS_FLAGS) {
        let Some(over) = self.over else { return (Some(HWND_TOPMOST), Default::default()) };
        match unsafe { GetWindow(HWND(over as _), GW_HWNDPREV) } {
            Ok(w) if w == h => (None, SWP_NOZORDER),
            Ok(w) => (Some(w), Default::default()),
            Err(_) => (Some(HWND_TOP), Default::default()),
        }
    }

    /// Show the handler here on the desktop, or not at all. Does not wait for its thread.
    pub fn place(&self, to: Option<RECT>) {
        let Some(h) = self.host() else { return };
        let calm = SWP_NOACTIVATE | SWP_ASYNCWINDOWPOS;
        let _ = unsafe {
            match to {
                Some(r) => {
                    let (w, h_) = (r.right - r.left, r.bottom - r.top);
                    let (after, how) = self.after(h);
                    SetWindowPos(h, after, r.left, r.top, w, h_, calm | how | SWP_SHOWWINDOW)
                }
                None => {
                    let still = SWP_NOMOVE | SWP_NOSIZE | SWP_NOZORDER;
                    SetWindowPos(h, None, 0, 0, 0, 0, calm | still | SWP_HIDEWINDOW)
                }
            }
        };
    }

    /// Above the panel again, after that has come up.
    pub fn raise(&self) {
        let Some(h) = self.host() else { return };
        let (after, how) = self.after(h);
        let flags = SWP_NOACTIVATE | SWP_ASYNCWINDOWPOS | SWP_NOMOVE | SWP_NOSIZE | how;
        let _ = unsafe { SetWindowPos(h, after, 0, 0, 0, 0, flags) };
    }
}

impl Drop for Show {
    fn drop(&mut self) {
        self.common.stop.store(true, SeqCst);
        self.place(None);
        let thread = self.common.thread.load(SeqCst);
        if thread != 0 {
            let _ = unsafe { PostThreadMessageW(thread, WM_QUIT, WPARAM(0), LPARAM(0)) };
        }
    }
}

fn look(number: u64, way: &Way, size: (i32, i32), c: &Common) {
    std::thread::sleep(PASSING);
    let place = loop {
        if c.stopped() {
            return;
        }
        match Place::take() {
            Some(p) => break p,
            None => std::thread::sleep(PASSING),
        }
    };
    unsafe {
        let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED | COINIT_DISABLE_OLE1DDE);
        // Only a thread that has looked for messages can get any.
        let _ = PeekMessageW(&mut MSG::default(), None, 0, 0, PM_NOREMOVE);
        c.thread.store(GetCurrentThreadId(), SeqCst);
    }
    if let Ok(p) = path_of(&way.0, &way.1, &way.2) {
        look_into(number, &p, size, c);
    }
    c.thread.store(0, SeqCst);
    unsafe { CoUninitialize() };
    drop(place);
}

fn look_into(number: u64, p: &Path, size: (i32, i32), c: &Common) {
    let may = may(p);
    if may == May::Nothing || c.stopped() {
        return;
    }
    if let Some(image) = picture(p, size) {
        post(Event::Looked { number, got: Got::Picture(image) });
    }
    if may != May::All || c.stopped() {
        return;
    }
    let Some(running) = handler::of(p).and_then(|id| Running::start(&id, p, size).ok()) else { return };
    // Whoever lets go of it after this line tells the thread to quit, so it does not go on for long.
    if !c.stopped() {
        running.go_on(|| {
            c.host.store(running.host.0 as isize, SeqCst);
            post(Event::Looked { number, got: Got::Handler });
        });
    }
    c.host.store(0, SeqCst);
}

/// The one that Explorer shows for it. `None`: Windows has none, or the file may not be looked into.
pub fn picture(p: &Path, size: (i32, i32)) -> Option<Image> {
    if may(p) == May::Nothing {
        return None;
    }
    let item: IShellItemImageFactory =
        unsafe { SHCreateItemFromParsingName(&HSTRING::from(p), None) }.ok()?;
    let size = SIZE { cx: size.0.clamp(1, LARGEST), cy: size.1.clamp(1, LARGEST) };
    let mut i = icons::ask(&item, size, SIIGBF_THUMBNAILONLY)?;
    // Some come without any opacity, and would not be seen.
    let px = i.bgra.as_chunks_mut::<4>().0;
    if px.iter().all(|p| p[3] == 0) {
        px.iter_mut().for_each(|p| p[3] = 255);
    }
    Some(i)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_so_many_look_into_files_at_once() {
        let mut all: Vec<Place> = std::iter::from_fn(Place::take).collect();
        assert_eq!(all.len(), MOST);
        all.pop();
        assert!(Place::take().is_some(), "one that has ended makes room");
    }
}
