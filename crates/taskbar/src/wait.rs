//! Waiting on the main thread without standing in anybody's way. While Explorer works on our order it may send
//! something to our windows and wait for the answer. If we did not answer then, both would wait for each other.
use std::sync::{Arc, Mutex, PoisonError};
use std::time::{Duration, Instant};
use windows::Win32::Foundation::HANDLE;
use windows::Win32::System::Threading::{CreateEventW, SetEvent};
use windows::Win32::UI::WindowsAndMessaging::*;
use windows::core::Owned;

/// Another thread rings it when there may be something new.
pub struct Bell(Owned<HANDLE>);

// A handle of an event may be used from every thread.
unsafe impl Send for Bell {}
unsafe impl Sync for Bell {}

impl Bell {
    pub fn new() -> windows::core::Result<Bell> {
        Ok(Bell(unsafe { Owned::new(CreateEventW(None, false, false, None)?) }))
    }
    pub fn ring(&self) {
        let _ = unsafe { SetEvent(*self.0) };
    }

    /// Until `done`, but not longer than `most`. Messages that other programs send are answered in the meantime.
    /// Posted ones, such as clicks, stay in the queue.
    pub fn wait(&self, most: Duration, done: impl Fn() -> bool) -> bool {
        let start = Instant::now();
        while !done() {
            let left = most.saturating_sub(start.elapsed());
            if left.is_zero() {
                return false;
            }
            unsafe {
                let ms = left.as_millis().max(1) as u32;
                MsgWaitForMultipleObjectsEx(Some(&[*self.0]), ms, QS_SENDMESSAGE, MWMO_INPUTAVAILABLE);
                // Only looking is enough for Windows to hand over what was sent.
                let mut m = MSG::default();
                let _ = PeekMessageW(&mut m, None, 0, 0, PM_NOREMOVE | PM_QS_SENDMESSAGE);
            }
        }
        true
    }
}

/// Do this, but do not wait longer than that for it. For the end of the session, when Windows waits for us.
pub fn within(most: Duration, work: impl FnOnce() + Send + 'static) {
    let Ok(bell) = Bell::new().map(Arc::new) else { return work() };
    let (theirs, start) = (bell.clone(), Instant::now());
    let done = Arc::new(Mutex::new(false));
    let is = done.clone();
    let run = move || {
        work();
        *is.lock().unwrap_or_else(PoisonError::into_inner) = true;
        theirs.ring();
    };
    if std::thread::Builder::new().name("last".into()).spawn(run).is_ok() {
        let done = || *done.lock().unwrap_or_else(PoisonError::into_inner);
        bell.wait(most.saturating_sub(start.elapsed()), done);
    }
}
