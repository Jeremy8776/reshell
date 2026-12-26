//! The hook itself, on a thread that does nothing else.
//!
//! The neutral key is registered as a shortcut together with the Windows key. So no other program ever sees it, and
//! Windows lets us bring our panel to the front, as it does for every shortcut.
use crate::alone::{Alone, Do};
use crate::line::Line;
use std::cell::RefCell;
use std::sync::Arc;
use std::sync::mpsc::channel;
use std::thread::JoinHandle;
use windows::Win32::Foundation::*;
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::System::Threading::*;
use windows::Win32::UI::Input::KeyboardAndMouse::*;
use windows::Win32::UI::WindowsAndMessaging::*;

/// Marks the keys that we send ourselves.
const OURS: usize = 0x5265_7368;
const NUMBER: i32 = 1;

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
    number: u32,
    thread: Option<JoinHandle<()>>,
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
        let (tx, rx) = channel();
        let theirs = line.clone();
        let work = move || {
            let number = unsafe { GetCurrentThreadId() };
            WATCH.set(Some(Watch { keys, alone: Alone::default(), line: theirs, ask }));
            let hook = match set(keys) {
                Ok(h) => h,
                Err(e) => return tx.send(Err(e)).unwrap_or_default(),
            };
            let _ = tx.send(Ok(number));
            let mut m = MSG::default();
            while unsafe { GetMessageW(&mut m, None, 0, 0) }.0 > 0 {
                if m.message == WM_HOTKEY {
                    pressed();
                }
            }
            unsafe {
                let _ = UnhookWindowsHookEx(hook);
                let _ = UnregisterHotKey(None, NUMBER);
            }
        };
        let thread = std::thread::Builder::new().name("windows key".into()).spawn(work);
        let thread = thread.map_err(|e| format!("There is no room for another thread: {e}"))?;
        let number = rx.recv().map_err(|_| "The thread for the Windows key has ended".to_string())??;
        Ok(Taken { line, number, thread: Some(thread) })
    }

    /// The word of the program about this press: whether something of ours will open.
    pub fn say(&self, number: u32, yes: bool) {
        self.line.say(number, yes);
    }
}

impl Drop for Taken {
    fn drop(&mut self) {
        let told = unsafe { PostThreadMessageW(self.number, WM_QUIT, WPARAM(0), LPARAM(0)) };
        if let Some(t) = self.thread.take().filter(|_| told.is_ok()) {
            let _ = t.join();
        }
    }
}

fn set(keys: Keys) -> Result<HHOOK, String> {
    unsafe {
        // All keys wait for this thread, so it must not wait for others.
        let _ = SetThreadPriority(GetCurrentThread(), THREAD_PRIORITY_HIGHEST);
        let registered = RegisterHotKey(None, NUMBER, keys.with | MOD_NOREPEAT, keys.neutral as u32);
        registered.map_err(|_| "Another program has the Windows key already".to_string())?;
        let me = GetModuleHandleW(None).map_err(|e| e.message())?;
        let hook = SetWindowsHookExW(WH_KEYBOARD_LL, Some(heard), Some(me.into()), 0);
        hook.map_err(|e| format!("Windows does not let us have the Windows key: {}", e.message()))
    }
}

/// Every key of the computer comes through here while the setting is on. Whatever happens, it goes on to Windows.
extern "system" fn heard(code: i32, what: WPARAM, about: LPARAM) -> LRESULT {
    if code == HC_ACTION as i32 {
        let k = unsafe { &*(about.0 as *const KBDLLHOOKSTRUCT) };
        if k.dwExtraInfo != OURS {
            let up = matches!(what.0 as u32, WM_KEYUP | WM_SYSKEYUP);
            follow(k.vkCode as u16, up, k.time);
        }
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
    [VK_CONTROL, VK_SHIFT, VK_MENU].iter().any(|k| unsafe { GetAsyncKeyState(k.0 as i32) } < 0)
}

/// Press these keys one after the other, and let them go again in the opposite order.
fn tap(keys: &[u16]) {
    let one = |key: u16, flags| INPUT {
        r#type: INPUT_KEYBOARD,
        Anonymous: INPUT_0 {
            ki: KEYBDINPUT { wVk: VIRTUAL_KEY(key), dwFlags: flags, dwExtraInfo: OURS, ..Default::default() },
        },
    };
    let down = keys.iter().map(|k| one(*k, KEYBD_EVENT_FLAGS(0)));
    let all: Vec<INPUT> = down.chain(keys.iter().rev().map(|k| one(*k, KEYEVENTF_KEYUP))).collect();
    unsafe { SendInput(&all, size_of::<INPUT>() as i32) };
}

/// Windows' own Start menu, in the way that works whoever has the Windows key: Ctrl and Esc. A hidden taskbar comes
/// out with it.
pub fn open_start() {
    tap(&[VK_CONTROL.0, VK_ESCAPE.0]);
}
