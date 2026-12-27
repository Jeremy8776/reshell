//! A keyboard hook on a thread that does nothing else. All keys of the computer wait for it, so it must not wait for
//! others. Windows takes the hook and the registered keys away with the thread, however that ends.
use std::sync::mpsc::channel;
use std::thread::JoinHandle;
use windows::Win32::Foundation::*;
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::System::Threading::*;
use windows::Win32::UI::Input::KeyboardAndMouse::*;
use windows::Win32::UI::WindowsAndMessaging::*;

/// Marks the keys that we send ourselves.
pub const OURS: usize = 0x5265_7368;

/// Keys that are registered as shortcuts: no other program ever sees them, and Windows lets us bring a panel to the front.
pub type Shortcut = (HOT_KEY_MODIFIERS, u16);

/// Dropping it ends the thread, and the hook with it.
pub struct Worker {
    number: u32,
    thread: Option<JoinHandle<()>>,
}

impl Worker {
    /// `ready` runs on the new thread before the first key, `heard` for each key, and `news` for each message to the
    /// thread. `whose` is what the keys are called when something goes wrong.
    pub fn start(
        whose: &'static str,
        shortcuts: Vec<Shortcut>,
        ready: impl FnOnce() + Send + 'static,
        heard: HOOKPROC,
        news: impl Fn(&MSG) + Send + 'static,
    ) -> Result<Worker, String> {
        let (tx, rx) = channel();
        let work = move || {
            ready();
            let hook = match set(whose, &shortcuts, heard) {
                Ok(h) => h,
                Err(e) => return tx.send(Err(e)).unwrap_or_default(),
            };
            let _ = tx.send(Ok(unsafe { GetCurrentThreadId() }));
            let mut m = MSG::default();
            while unsafe { GetMessageW(&mut m, None, 0, 0) }.0 > 0 {
                news(&m);
            }
            unsafe {
                let _ = UnhookWindowsHookEx(hook);
                (1..=shortcuts.len() as i32).for_each(|n| drop(UnregisterHotKey(None, n)));
            }
        };
        let thread = std::thread::Builder::new().name(whose.into()).spawn(work);
        let thread = thread.map_err(|e| format!("There is no room for another thread: {e}"))?;
        let number = rx.recv().map_err(|_| format!("The thread for {whose} has ended"))??;
        Ok(Worker { number, thread: Some(thread) })
    }
}

impl Drop for Worker {
    fn drop(&mut self) {
        let told = unsafe { PostThreadMessageW(self.number, WM_QUIT, WPARAM(0), LPARAM(0)) };
        if let Some(t) = self.thread.take().filter(|_| told.is_ok()) {
            let _ = t.join();
        }
    }
}

fn set(whose: &str, shortcuts: &[Shortcut], heard: HOOKPROC) -> Result<HHOOK, String> {
    unsafe {
        let _ = SetThreadPriority(GetCurrentThread(), THREAD_PRIORITY_HIGHEST);
        for (n, (with, key)) in (1..).zip(shortcuts) {
            let done = RegisterHotKey(None, n, *with | MOD_NOREPEAT, *key as u32);
            done.map_err(|_| format!("Another program has {whose} already"))?;
        }
        let me = GetModuleHandleW(None).map_err(|e| e.message())?;
        let hook = SetWindowsHookExW(WH_KEYBOARD_LL, heard, Some(me.into()), 0);
        hook.map_err(|e| format!("Windows does not let us have {whose}: {}", e.message()))
    }
}

/// The key that a hook was told about: its code, whether it came up, and when. `None`: it is one of ours, or no key.
pub fn key(code: i32, what: WPARAM, about: LPARAM) -> Option<(u16, bool, u32)> {
    if code != HC_ACTION as i32 {
        return None;
    }
    let k = unsafe { &*(about.0 as *const KBDLLHOOKSTRUCT) };
    let up = matches!(what.0 as u32, WM_KEYUP | WM_SYSKEYUP);
    (k.dwExtraInfo != OURS).then_some((k.vkCode as u16, up, k.time))
}

pub fn down(key: u16) -> bool {
    unsafe { GetAsyncKeyState(key.into()) < 0 }
}

/// Press these keys one after the other, and let them go again in the opposite order.
pub fn tap(keys: &[u16]) {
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
