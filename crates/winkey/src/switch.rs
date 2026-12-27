//! Alt+Tab for a panel of ours. The design is in `docs/WINDOWS.md`.
//!
//! Windows has Alt+Tab for itself, so a registered shortcut cannot have it. This hook **holds Tab back**, and that is why
//! it is a hook of its own beside the one for the Windows key, which never holds back anything.
//!
//! Invariants:
//! - A key is held back only when the program has said, during this very press, that it will act on it. A program that
//!   hangs says nothing, and Windows does with the key what it always does.
//! - Only the press of Tab and Esc can be held back, and only while Alt is down. No release ever is, and Alt itself goes
//!   on to Windows. So no key can stay down.
//! - In place of a key that was held back, a neutral one is sent, registered as a shortcut together with Alt. With it Windows
//!   lets us come to the front.
use crate::line::Line;
use crate::round::{Do, Held, Key, Round, Step};
use crate::thread::{self, Worker, down, tap};
use std::cell::RefCell;
use std::collections::VecDeque;
use std::sync::Arc;
use windows::Win32::Foundation::*;
use windows::Win32::System::Threading::GetCurrentThreadId;
use windows::Win32::UI::Input::KeyboardAndMouse::*;
use windows::Win32::UI::WindowsAndMessaging::*;

/// To our own thread: Alt came up. It has to stand in line behind the shortcuts from before.
const OVER: u32 = WM_APP + 1;

/// Which keys. Tests use some that no keyboard has.
#[derive(Clone, Copy, Debug)]
pub struct SwitchKeys {
    pub tab: u16,
    pub escape: u16,
    pub alt: &'static [u16],
    pub neutral: u16,
    /// What is down while the neutral key is sent.
    pub with: HOT_KEY_MODIFIERS,
}

impl SwitchKeys {
    /// Microsoft has given 0xE8 no meaning.
    pub const ALT_TAB: SwitchKeys = SwitchKeys {
        tab: VK_TAB.0,
        escape: VK_ESCAPE.0,
        alt: &[VK_MENU.0, VK_LMENU.0, VK_RMENU.0],
        neutral: 0xe8,
        with: MOD_ALT,
    };

    fn of(&self, code: u16) -> Key {
        match code {
            c if c == self.tab => Key::Tab,
            c if c == self.escape => Key::Escape,
            c if self.alt.contains(&c) => Key::Alt,
            _ => Key::Other,
        }
    }

    fn held(&self) -> Held {
        let any = |keys: &[VIRTUAL_KEY]| keys.iter().any(|k| down(k.0));
        Held {
            alt: self.alt.iter().any(|k| down(*k)),
            shift: any(&[VK_SHIFT]),
            more: any(&[VK_CONTROL, VK_LWIN, VK_RWIN]),
        }
    }
}

/// As long as this is there, Alt+Tab comes to us. Dropping it ends that at once.
pub struct Switcher {
    line: Arc<Line>,
    _worker: Worker,
}

struct Watch {
    keys: SwitchKeys,
    round: Round,
    line: Arc<Line>,
    ask: fn(u32, Step),
    /// What the program has agreed to and whose shortcut has not come yet.
    agreed: VecDeque<Step>,
}

thread_local! {
    /// Windows gives a hook nothing of ours, but it always runs on the thread that has set it.
    static WATCH: RefCell<Option<Watch>> = const { RefCell::new(None) };
}

impl Switcher {
    /// All three are called on another thread and have to return at once. `ask` hands on the number of a press to
    /// whoever is going to answer to it, for [`Switcher::say`]. After a yes comes `step`, and once Alt is up `over`.
    pub fn new(keys: SwitchKeys, ask: fn(u32, Step), step: fn(Step), over: fn()) -> Result<Switcher, String> {
        let line = Arc::new(Line::default());
        let theirs = line.clone();
        let ready = move || {
            WATCH.set(Some(Watch {
                keys,
                round: Round::default(),
                line: theirs,
                ask,
                agreed: VecDeque::new(),
            }));
        };
        let news = move |m: &MSG| match m.message {
            WM_HOTKEY => {
                let next = WATCH.with_borrow_mut(|w| w.as_mut()?.agreed.pop_front());
                next.into_iter().for_each(step);
            }
            OVER => over(),
            _ => {}
        };
        let shortcuts = vec![(keys.with, keys.neutral), (keys.with | MOD_SHIFT, keys.neutral)];
        let worker = Worker::start("Alt+Tab", shortcuts, ready, Some(heard), news)?;
        Ok(Switcher { line, _worker: worker })
    }

    /// The word of the program about this press: whether it will act on it.
    pub fn say(&self, number: u32, yes: bool) {
        self.line.say(number, yes);
    }
}

/// Every key of the computer comes through here while the setting is on.
extern "system" fn heard(code: i32, what: WPARAM, about: LPARAM) -> LRESULT {
    if let Some((key, up, _)) = thread::key(code, what, about)
        && holds_back(key, up)
    {
        return LRESULT(1);
    }
    unsafe { CallNextHookEx(None, code, what, about) }
}

fn holds_back(code: u16, up: bool) -> bool {
    // Sending a key calls the hook again before it returns, so nothing may be borrowed by then.
    let neutral = WATCH.with_borrow_mut(|w| {
        let w = w.as_mut()?;
        let key = w.keys.of(code);
        if key == Key::Other {
            return None;
        }
        match w.round.key(key, up, w.keys.held()) {
            Do::Nothing => None,
            Do::Ask(step) => {
                (w.ask)(w.line.ask(), step);
                if !w.line.agreed() {
                    return None;
                }
                w.round.agreed();
                w.agreed.push_back(step);
                Some(w.keys.neutral)
            }
            Do::Over => {
                let _ = unsafe { PostThreadMessageW(GetCurrentThreadId(), OVER, WPARAM(0), LPARAM(0)) };
                None
            }
        }
    });
    neutral.into_iter().for_each(|n| tap(&[n]));
    neutral.is_some()
}
