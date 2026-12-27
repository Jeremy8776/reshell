//! Says once that something changed in a folder. Windows wakes a thread for it; nothing is looked at in between.
use std::path::Path;
use std::sync::Arc;
use windows::Win32::Foundation::*;
use windows::Win32::Storage::FileSystem::*;
use windows::Win32::System::Threading::{CreateEventW, INFINITE, SetEvent, WaitForMultipleObjects};
use windows::core::HSTRING;

/// Goes off once, or never when it is dropped before.
pub struct Alarm(Arc<Stop>);

struct Stop(HANDLE);
/// What Windows signals when a folder changes.
struct Change(HANDLE);

// Handles of the system may be used from any thread.
unsafe impl Send for Stop {}
unsafe impl Sync for Stop {}
unsafe impl Send for Change {}

impl Drop for Stop {
    fn drop(&mut self) {
        let _ = unsafe { CloseHandle(self.0) };
    }
}
impl Drop for Change {
    fn drop(&mut self) {
        let _ = unsafe { FindCloseChangeNotification(self.0) };
    }
}
impl Drop for Alarm {
    fn drop(&mut self) {
        let _ = unsafe { SetEvent(self.0.0) };
    }
}

fn change(p: &Path, what: FILE_NOTIFY_CHANGE) -> Option<Change> {
    unsafe { FindFirstChangeNotificationW(&HSTRING::from(p), false, what) }.ok().map(Change)
}

impl Alarm {
    /// Anything new in `shown` counts, and in `above` only folders that come, go or get another name: a folder does not
    /// hear of its own end. What happens from now on is not missed. `None` when neither can be watched.
    pub fn new(
        shown: Option<&Path>,
        above: Option<&Path>,
        ring: impl FnOnce() + Send + 'static,
    ) -> Option<Alarm> {
        let names =
            FILE_NOTIFY_CHANGE_FILE_NAME | FILE_NOTIFY_CHANGE_DIR_NAME | FILE_NOTIFY_CHANGE_ATTRIBUTES;
        let all = names | FILE_NOTIFY_CHANGE_SIZE | FILE_NOTIFY_CHANGE_LAST_WRITE;
        let shown = shown.and_then(|p| change(p, all));
        let above = above.and_then(|p| change(p, FILE_NOTIFY_CHANGE_DIR_NAME));
        let changes: Vec<Change> = shown.into_iter().chain(above).collect();
        if changes.is_empty() {
            return None;
        }
        let stop = Arc::new(Stop(unsafe { CreateEventW(None, true, false, None) }.ok()?));
        let alarm = Alarm(stop.clone());
        let wait = move || {
            // All of it, or only the handles would be taken along, which must stay on their thread.
            let changes = changes;
            let handles: Vec<HANDLE> = std::iter::once(stop.0).chain(changes.iter().map(|c| c.0)).collect();
            let first = unsafe { WaitForMultipleObjects(&handles, false, INFINITE) }.0;
            drop(changes);
            // Not when it was stopped, and not when the waiting itself failed.
            if (WAIT_OBJECT_0.0 + 1..WAIT_OBJECT_0.0 + handles.len() as u32).contains(&first) {
                ring();
            }
        };
        std::thread::Builder::new().name("folder".into()).spawn(wait).ok()?;
        Some(alarm)
    }
}
