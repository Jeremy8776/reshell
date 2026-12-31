//! Waits for a file of the skin to be saved. Windows wakes this thread; nothing is checked in between.
use crate::events::{Event, post};
use reshell_skin::{Files, MAX_BYTES, Problem, Read as Got, svg};
use std::io::Read;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::{Duration, UNIX_EPOCH};
use windows::Win32::Foundation::*;
use windows::Win32::Storage::FileSystem::*;
use windows::Win32::System::Threading::{
    CreateEventW, INFINITE, SetEvent, WaitForMultipleObjects, WaitForSingleObject,
};
use windows::core::HSTRING;

/// Windows does not mind how a path is written, and neither may we, or a skin would be there twice.
pub fn plain(p: &Path) -> String {
    p.display().to_string().to_lowercase().replace('/', "\\")
}

/// Editors write in several steps. Read when it has been quiet for this long.
const QUIET_MS: u32 = 60;

/// Goes on until it is dropped.
pub struct Watch(Arc<Stop>);

struct Stop(HANDLE);

// The handle of an event may be used from any thread.
unsafe impl Send for Stop {}
unsafe impl Sync for Stop {}

impl Drop for Stop {
    fn drop(&mut self) {
        let _ = unsafe { CloseHandle(self.0) };
    }
}
impl Drop for Watch {
    fn drop(&mut self) {
        let _ = unsafe { SetEvent(self.0.0) };
    }
}

impl Stop {
    /// Whether the end came before this much time was over.
    fn within(&self, ms: u32) -> bool {
        unsafe { WaitForSingleObject(self.0, ms) == WAIT_OBJECT_0 }
    }
}

/// `file` is read now, and again after every change in its folder.
pub fn start(file: PathBuf) -> std::io::Result<Watch> {
    let stop =
        Arc::new(Stop(unsafe { CreateEventW(None, true, false, None) }.map_err(std::io::Error::other)?));
    let watch = Watch(stop.clone());
    std::thread::Builder::new().name("skin file".into()).spawn(move || {
        loop {
            follow(&file, &stop);
            if stop.within(0) {
                return;
            }
            // shortcut: the folder itself is gone, so look once a second until it is back.
            // Watch the parent folder instead if skins ever get deleted in normal use.
            say(&file);
            loop {
                if stop.within(1000) {
                    return;
                }
                if file.parent().is_some_and(Path::is_dir) {
                    break;
                }
            }
        }
    })?;
    Ok(watch)
}

fn say(file: &Path) {
    post(Event::File { file: file.into(), read: folder(file) });
}

/// Returns when the folder cannot be watched any more, or nobody wants to know.
fn follow(file: &Path, stop: &Stop) {
    let Some(place) = file.parent() else { return };
    let what = FILE_NOTIFY_CHANGE_FILE_NAME | FILE_NOTIFY_CHANGE_LAST_WRITE | FILE_NOTIFY_CHANGE_SIZE;
    unsafe {
        let Ok(h) = FindFirstChangeNotificationW(&HSTRING::from(place), false, what) else { return };
        // It may have been saved between the last look and now.
        say(file);
        while WaitForMultipleObjects(&[stop.0, h], false, INFINITE).0 == WAIT_OBJECT_0.0 + 1 {
            loop {
                if FindNextChangeNotification(h).is_err() {
                    let _ = FindCloseChangeNotification(h);
                    return;
                }
                if WaitForSingleObject(h, QUIET_MS) != WAIT_OBJECT_0 {
                    break;
                }
            }
            say(file);
            if !place.is_dir() {
                break;
            }
        }
        let _ = FindCloseChangeNotification(h);
    }
}

/// More files than this beside a skin are not looked at.
const MOST_FILES: usize = 500;

/// The skin file, the scripts beside it, and when each picture was last changed.
pub fn folder(file: &Path) -> Files {
    let mut out = Files::only(read(file));
    let all = file.parent().and_then(|p| std::fs::read_dir(p).ok());
    for e in all.into_iter().flatten().flatten().take(MOST_FILES) {
        let (path, name) = (e.path(), e.file_name().to_string_lossy().into_owned());
        let kind = path.extension().map(|x| x.to_string_lossy().to_lowercase()).unwrap_or_default();
        match kind.as_str() {
            "luau" => {
                out.scripts.insert(name, read(&path));
            }
            "png" | "jpg" | "svg" => {
                let changed = e.metadata().ok().and_then(|m| Some((m.len(), m.modified().ok()?)));
                let time = changed.and_then(|(n, t)| Some((n, t.duration_since(UNIX_EPOCH).ok()?)));
                let stamp = time.map_or(0, |(n, t)| t.as_nanos() as u64 ^ n.rotate_left(40));
                if kind == "svg" {
                    out.drawings.insert(name.clone(), look_at(&path));
                }
                out.pictures.insert(name, stamp);
            }
            _ => {}
        }
    }
    out
}

/// What is wrong with a drawing. The skin that shows it says so, and keeps what it had.
fn look_at(file: &Path) -> Option<Problem> {
    match read_most(file, svg::MOST_DRAWING) {
        Ok(bytes) => svg::drawing(&bytes).err(),
        Err(message) => Some(Problem { file: String::new(), line: 0, column: 0, message }),
    }
}

pub fn read(file: &Path) -> Got {
    read_most(file, MAX_BYTES)
}

/// Never reads more than one byte past the limit. A file that is being written is tried again.
fn read_most(file: &Path, most: usize) -> Got {
    let once = || -> std::io::Result<Vec<u8>> {
        let mut out = vec![];
        std::fs::File::open(file)?.take(most as u64 + 1).read_to_end(&mut out)?;
        Ok(out)
    };
    let mut tries = 0;
    loop {
        match once() {
            Ok(b) => return Ok(b),
            Err(_) if tries < 5 => {
                tries += 1;
                std::thread::sleep(Duration::from_millis(40));
            }
            Err(e) => return Err(format!("The file cannot be read: {e}")),
        }
    }
}
