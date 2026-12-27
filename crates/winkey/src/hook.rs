//! The hook for the Windows key.
//!
//! The neutral key is registered as a shortcut together with the Windows key. So no other program ever sees it, and
//! Windows lets us bring our panel to the front, as it does for every shortcut.
use crate::alone::{Alone, Do};
use crate::line::Line;
use crate::thread::{self, Worker, down, tap};
use std::cell::RefCell;
use std::sync::Arc;
use windows::Win32::Foundation::*;
use windows::Win32::UI::Input::KeyboardAndMouse::*;
use windows::Win32::UI::WindowsAndMessaging::*;

/// Which keys. Tests use some that no keyboard has.
#[derive(Clone, Copy, Debug)]
pub struct Keys {
    pub taken: &'static [u16],
    pub neutral: u16,
    /// What is down while the neutral key is sent.
    pub with: HOT_KEY_MODIFIERS,
}

impl Keys {
    /// Microsoft has given 0xE8 no meaning.
    pub const WINDOWS: Keys = Keys { taken: &[VK_LWIN.0, VK_RWIN.0], neutral: 0xe8, with: MOD_WIN };
}

/// As long as this is there, a press of the key alone comes to us. Dropping it ends that at once.
pub struct Taken {
    line: Arc<Line>,
    _worker: Worker,
}

struct Watch {
    keys: Keys,
    alone: Alone,
    line: Arc<Line>,
    ask: fn(u32),
}

thread_local! {
    /// Windows gives a hook nothing of ours, but it always runs on the thread that has set it.
    static WATCH: RefCell<Option<Watch>> = const { RefCell::new(None) };
}

impl Taken {
    /// `ask` and `pressed` are called on another thread and have to return at once. `ask` hands on the number of a
    /// press to whoever is going to answer to it, for [`Taken::say`].
    pub fn new(keys: Keys, ask: fn(u32), pressed: fn()) -> Result<Taken, String> {
        let line = Arc::new(Line::default());
        let theirs = line.clone();
        let ready = move || WATCH.set(Some(Watch { keys, alone: Alone::default(), line: theirs, ask }));
        let news = move |m: &MSG| {
            if m.message == WM_HOTKEY {
                pressed();
            }
        };
        let shortcut = vec![(keys.with, keys.neutral)];
        let worker = Worker::start("the Windows key", shortcut, ready, Some(heard), news)?;
        Ok(Taken { line, _worker: worker })
    }

    /// The word of the program about this press: whether something of ours will open.
    pub fn say(&self, number: u32, yes: bool) {
        self.line.say(number, yes);
    }
}

/// Every key of the computer comes through here while the setting is on. Whatever happens, it goes on to Windows.
extern "system" fn heard(code: i32, what: WPARAM, about: LPARAM) -> LRESULT {
    if let Some((key, up, now)) = thread::key(code, what, about) {
        follow(key, up, now);
    }
    unsafe { CallNextHookEx(None, code, what, about) }
}

fn follow(key: u16, up: bool, now: u32) {
    // Sending a key calls the hook again before it returns, so nothing may be borrowed by then.
    let send = WATCH.with_borrow_mut(|w| {
        let w = w.as_mut()?;
        if !w.keys.taken.contains(&key) {
            if !up {
                w.alone.other();
            }
            return None;
        }
        match w.alone.ours(key, up, now, other_modifiers) {
            Do::Nothing => None,
            Do::Ask => {
                (w.ask)(w.line.ask());
                None
            }
            Do::Answer => w.line.agreed().then_some(w.keys.neutral),
        }
    });
    if let Some(neutral) = send {
        tap(&[neutral]);
    }
}

fn other_modifiers() -> bool {
    [VK_CONTROL, VK_SHIFT, VK_MENU].iter().any(|k| down(k.0))
}

/// Windows' own Start menu, in the way that works whoever has the Windows key: Ctrl and Esc. A hidden taskbar comes
/// out with it.
pub fn open_start() {
    tap(&[VK_CONTROL.0, VK_ESCAPE.0]);
}
