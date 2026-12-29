//! Watches for new windows of Explorer, on a thread of its own, so that it does not matter what the rest of Reshell is busy with.
//! Another thread asks what is in them, because Explorer may take long to answer.
//!
//! Invariants:
//! - No window is touched before a guard is waiting for our end. It makes them visible again when we cannot.
//! - Nothing of ours runs in Explorer: Windows tells us about its windows from outside. While none is new, nothing runs.
use super::ask::{Answer, Asker};
use super::held::{Held, LONGEST, Stage};
use super::{News, window};
use crate::events::{Event, post};
use reshell_taskbar::Guard;
use std::cell::RefCell;
use std::process::Command;
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::mpsc::{Receiver, Sender, channel};
use std::time::{Duration, Instant};
use windows::Win32::Foundation::{HWND, LPARAM, WPARAM};
use windows::Win32::System::Com::{COINIT_MULTITHREADED, CoInitializeEx, CoUninitialize};
use windows::Win32::System::SystemInformation::GetTickCount64;
use windows::Win32::System::Threading::GetCurrentThreadId;
use windows::Win32::UI::Accessibility::{HWINEVENTHOOK, SetWinEventHook, UnhookWinEvent};
use windows::Win32::UI::WindowsAndMessaging::*;

/// How often Explorer is asked again, and the clock is looked at, while a window is in our hands.
const AGAIN: u32 = 15;
/// A program that shows a file in its folder chooses it up to a third of a second after the folder is there. That was measured.
const CHOICE: Duration = Duration::from_millis(350);
/// What our own window needs to open, before the one of Explorer is given back.
const SPARE: Duration = Duration::from_millis(300);
/// A guard that ends sooner than this will not do better the next time.
const SOON: Duration = Duration::from_secs(60);

/// Give this back to end it. What is in its hands then goes back to Explorer.
pub struct Watch {
    pub held: Arc<Held>,
    thread: Receiver<u32>,
}

fn tell(n: News) {
    post(Event::Folder(n));
}

impl Watch {
    /// `guard` is the command for [`Guard::start`].
    pub fn start(guard: impl Fn() -> Command + Send + 'static) -> Result<Watch, String> {
        let held = Arc::new(Held::new(window::all(true)));
        let (mine, (tx, thread)) = (held.clone(), channel());
        let run = move || {
            let _ = tx.send(unsafe { GetCurrentThreadId() });
            if let Err(e) = watch(mine, guard) {
                tell(News::Failed(e));
            }
        };
        std::thread::Builder::new().name("explorer".into()).spawn(run).map_err(|e| e.to_string())?;
        Ok(Watch { held, thread })
    }
}

impl Drop for Watch {
    fn drop(&mut self) {
        self.held.end();
        if let Ok(id) = self.thread.recv() {
            // When its queue is not there yet, it finds that all is over.
            let _ = unsafe { PostThreadMessageW(id, WM_QUIT, WPARAM(0), LPARAM(0)) };
        }
    }
}

/// What the callbacks of the thread need.
struct Here {
    held: Arc<Held>,
    ask: Sender<()>,
    /// The timer, while something is held.
    timer: usize,
}

/// Until when the next window stays with Explorer, in milliseconds since the start of the computer.
static SPARED: AtomicU64 = AtomicU64::new(0);
/// Explorer needs up to a second for a window. After that, one more is somebody else's.
const SHOWS: u64 = 3000;

/// The person wants to see the next folder in Explorer, and has said so in the very window that takes its place.
pub fn spare_next() {
    SPARED.store(unsafe { GetTickCount64() } + SHOWS, Ordering::Release);
}

/// Whether this one is meant. It counts once.
fn spared() -> bool {
    SPARED.swap(0, Ordering::AcqRel) > unsafe { GetTickCount64() }
}

thread_local!(static HERE: RefCell<Option<Here>> = const { RefCell::new(None) });

fn watch(held: Arc<Held>, guard: impl Fn() -> Command) -> Result<(), String> {
    // So that there is a queue for the end from the beginning.
    let _ = unsafe { PeekMessageW(&mut MSG::default(), None, 0, 0, PM_NOREMOVE) };
    let started = Instant::now();
    let _guard = Guard::start(guard, move || tell(News::GuardGone { soon: started.elapsed() < SOON }))?;
    let (ask, asked) = channel();
    let theirs = held.clone();
    std::thread::Builder::new()
        .name("folders".into())
        .spawn(move || answer(&theirs, &asked))
        .map_err(|e| e.to_string())?;
    HERE.set(Some(Here { held: held.clone(), ask, timer: 0 }));
    let hooks = hooks();
    let mut m = MSG::default();
    while !held.over() && unsafe { GetMessageW(&mut m, None, 0, 0) }.0 > 0 {
        if m.message == WM_TIMER && m.hwnd.is_invalid() {
            tick();
        }
        unsafe { DispatchMessageW(&m) };
    }
    for h in hooks {
        let _ = unsafe { UnhookWinEvent(h) };
    }
    // With it goes the thread that asks.
    HERE.set(None);
    held.end();
    Ok(())
}

/// Windows that come to the front, of any process, and those that Explorer shows without that.
fn hooks() -> Vec<HWINEVENTHOOK> {
    let mut shell = 0;
    unsafe { GetWindowThreadProcessId(GetShellWindow(), Some(&mut shell)) };
    let one = |e, process| unsafe {
        let flags = WINEVENT_OUTOFCONTEXT | WINEVENT_SKIPOWNPROCESS;
        SetWinEventHook(e, e, None, Some(heard), process, 0, flags)
    };
    let front = one(EVENT_SYSTEM_FOREGROUND, 0);
    // Nobody shows folders without Explorer. For all processes this would be a lot of news.
    [Some(front), (shell != 0).then(|| one(EVENT_OBJECT_SHOW, shell))].into_iter().flatten().collect()
}

extern "system" fn heard(_: HWINEVENTHOOK, _: u32, h: HWND, object: i32, child: i32, _: u32, _: u32) {
    let id = h.0 as isize;
    if object != OBJID_WINDOW.0 || child != 0 || !window::is_folder_window(id) {
        return;
    }
    let Some((held, ask)) = HERE.with_borrow(|h| h.as_ref().map(|h| (h.held.clone(), h.ask.clone()))) else {
        return;
    };
    held.forget(window::exists);
    // One that is open already comes to the front as well.
    if !held.knows(id) && spared() {
        return held.know(id);
    }
    if !held.take(id, Instant::now()) {
        return;
    }
    let hidden = window::hide(id);
    // It may all have ended meanwhile.
    if !hidden || !held.holds(id) {
        held.let_go(id);
        return if hidden {
            window::give_back(&[id])
        };
    }
    HERE.with_borrow_mut(|h| {
        if let Some(h) = h
            && h.timer == 0
        {
            h.timer = unsafe { SetTimer(None, 0, AGAIN, None) };
        }
    });
    let _ = ask.send(());
}

fn tick() {
    let Some(held) = HERE.with_borrow(|h| h.as_ref().map(|h| h.held.clone())) else { return };
    let passed = held.pass(Instant::now(), window::exists);
    if !passed.late.is_empty() {
        window::give_back(&passed.late);
        post(Event::Apps);
    }
    if passed.closed > 0 {
        tell(News::Closed);
    }
    HERE.with_borrow_mut(|h| {
        if let Some(h) = h
            && h.timer != 0
            && held.empty()
        {
            let _ = unsafe { KillTimer(None, h.timer) };
            h.timer = 0;
        }
    });
}

/// Waits for a file to be chosen in a folder that is there already.
#[derive(Default)]
struct Choice(Vec<(isize, Duration)>);

impl Choice {
    /// `age`: for how long the window has been in our hands. Called when it has a folder and no file is chosen in it.
    fn is_over(&mut self, window: isize, age: Duration) -> bool {
        let known = self.0.iter().find(|c| c.0 == window).map(|c| c.1);
        let since = known.unwrap_or_else(|| {
            self.0.push((window, age));
            age
        });
        age >= (since + CHOICE).min(LONGEST - SPARE)
    }
}

/// Asks about all windows that nobody knows yet, until each has an answer or is given back.
fn answer(held: &Held, asked: &Receiver<()>) {
    if unsafe { CoInitializeEx(None, COINIT_MULTITHREADED) }.is_err() {
        return;
    }
    let mut asker = None;
    while asked.recv().is_ok() {
        let mut choice = Choice::default();
        loop {
            let all = held.at(Stage::Asking);
            if all.is_empty() {
                break;
            }
            // A new Explorer needs a new one.
            asker = asker.or_else(|| Asker::new().ok());
            for w in all {
                match asker.as_ref().map_or(Answer::NotYet, |a| a.ask(w)) {
                    Answer::NotYet => {}
                    Answer::Folder(way, chosen) => {
                        if !way.is_empty()
                            && chosen.is_empty()
                            && !choice.is_over(w, held.age(w, Instant::now()))
                        {
                            continue;
                        }
                        if held.step(w, Stage::Asking, Stage::Found) {
                            tell(News::Found { window: w, way, chosen });
                        }
                    }
                    Answer::Other => {
                        if held.give_back(w) {
                            post(Event::Apps);
                        }
                    }
                }
            }
            std::thread::sleep(Duration::from_millis(AGAIN.into()));
        }
    }
    drop(asker);
    unsafe { CoUninitialize() };
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_late_choice_is_waited_for_but_not_for_too_long() {
        let ms = Duration::from_millis;
        let mut c = Choice::default();
        assert!(!c.is_over(1, ms(600)) && !c.is_over(2, ms(800)) && !c.is_over(1, ms(900)));
        assert!(c.is_over(1, ms(950)) && !c.is_over(2, ms(950)), "each has its own time");
        // A slow computer: ours still has to open in time.
        assert!(!c.is_over(3, ms(1400)) && c.is_over(3, ms(1500)));
    }
}
