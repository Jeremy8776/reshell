//! Waits for a file of the skin to be saved. Windows wakes this thread; nothing is checked in between.
use crate::events::{Event, post};
use crate::fonts;
use crate::own::packs::pack_of;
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
            follow(&file, &stop, &|| say(&file));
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
fn follow(file: &Path, stop: &Stop, say: &dyn Fn()) {
    let Some(place) = file.parent() else { return };
    let what = FILE_NOTIFY_CHANGE_FILE_NAME | FILE_NOTIFY_CHANGE_LAST_WRITE | FILE_NOTIFY_CHANGE_SIZE;
    let Some(own) = Eye::on(place, what) else { return };
    // The fonts of its pack lie in a folder of their own, which may come and go.
    let pack = pack_of(file);
    let door = pack.and_then(|p| Eye::on(p, FILE_NOTIFY_CHANGE_DIR_NAME));
    let fonts = |p: &Path| Eye::on(&p.join(fonts::own::FOLDER), what);
    let mut shared = pack.and_then(fonts);
    // It may have been saved between the last look and now.
    say();
    loop {
        let eyes: Vec<&Eye> = [Some(&own), door.as_ref(), shared.as_ref()].into_iter().flatten().collect();
        let all: Vec<HANDLE> = std::iter::once(stop.0).chain(eyes.iter().map(|e| e.0)).collect();
        let woke = unsafe { WaitForMultipleObjects(&all, false, INFINITE) }.0;
        // The first of them is the wish to stop.
        let Some(eye) = eyes.get(woke.wrapping_sub(WAIT_OBJECT_0.0 + 1) as usize) else { return };
        let there = eye.quiet();
        // One that is gone would wake this thread again and again. Only the folder for fonts may come and go.
        if !there && shared.as_ref().is_none_or(|s| s.0 != eye.0) {
            return;
        }
        // Whatever it was: the folder for fonts is looked up again, so that a new one is seen and a gone one let go.
        if eye.0 != own.0 {
            shared = pack.and_then(fonts);
        }
        say();
        if !place.is_dir() {
            return;
        }
    }
}

/// Is told when something in this folder changes, but not in the folders in it.
struct Eye(HANDLE);

impl Eye {
    fn on(folder: &Path, what: FILE_NOTIFY_CHANGE) -> Option<Eye> {
        unsafe { FindFirstChangeNotificationW(&HSTRING::from(folder), false, what) }.ok().map(Eye)
    }
    /// After a change: wait until no more come. False: the folder cannot be watched any more.
    fn quiet(&self) -> bool {
        loop {
            if unsafe { FindNextChangeNotification(self.0) }.is_err() {
                return false;
            }
            if unsafe { WaitForSingleObject(self.0, QUIET_MS) } != WAIT_OBJECT_0 {
                return true;
            }
        }
    }
}

impl Drop for Eye {
    fn drop(&mut self) {
        let _ = unsafe { FindCloseChangeNotification(self.0) };
    }
}

/// More files than this beside a skin are not looked at.
const MOST_FILES: usize = 500;

/// The skin file, the scripts beside it, and when each picture and font was last changed, also the fonts of its pack.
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
            "png" | "jpg" | "svg" | "ttf" | "otf" => {
                if kind == "svg" {
                    out.drawings.insert(name.clone(), look_at(&path));
                }
                out.pictures.insert(name, stamp(e.metadata()));
            }
            _ => {}
        }
    }
    if let Some(pack) = pack_of(file) {
        for f in fonts::own::files_in(&pack.join(fonts::own::FOLDER)) {
            // No file beside the skin can be called this.
            let name = format!("{}/{}", fonts::own::FOLDER, f.file_name().unwrap_or_default().display());
            out.pictures.insert(name, stamp(f.metadata()));
        }
    }
    out
}

/// Another one for each version of a file.
pub fn stamp(of: std::io::Result<std::fs::Metadata>) -> u64 {
    let changed = of.ok().and_then(|m| Some((m.len(), m.modified().ok()?)));
    let time = changed.and_then(|(n, t)| Some((n, t.duration_since(UNIX_EPOCH).ok()?)));
    time.map_or(0, |(n, t)| t.as_nanos() as u64 ^ n.rotate_left(40))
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

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::BTreeMap;

    #[test]
    fn a_font_of_the_pack_is_seen_also_when_its_folder_is_new() {
        let top = std::env::temp_dir().join(format!("reshell-watch-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&top);
        let pack = top.join("skins").join("neon");
        std::fs::create_dir_all(pack.join("clock")).unwrap();
        let file = pack.join("clock").join("skin.toml");
        std::fs::write(&file, "").unwrap();
        let stop = Arc::new(Stop(unsafe { CreateEventW(None, true, false, None) }.unwrap()));
        let (tell, told) = std::sync::mpsc::channel();
        let thread = std::thread::spawn({
            let (file, stop) = (file.clone(), stop.clone());
            move || follow(&file, &stop, &|| tell.send(folder(&file).pictures).unwrap())
        });
        // Until this is known. One change may be told in several steps.
        let until = |right: &dyn Fn(&BTreeMap<String, u64>) -> bool| loop {
            let got = told.recv_timeout(Duration::from_secs(10)).expect("nobody saw it");
            if right(&got) {
                return got;
            }
        };
        assert!(until(&|_| true).is_empty());
        std::fs::create_dir(pack.join("fonts")).unwrap();
        std::thread::sleep(Duration::from_millis(300));
        std::fs::write(pack.join("fonts").join("a.ttf"), "one").unwrap();
        let first = until(&|p| p.contains_key("fonts/a.ttf"));
        std::fs::write(pack.join("fonts").join("a.ttf"), "another").unwrap();
        until(&|p| p.get("fonts/a.ttf").is_some_and(|s| *s != first["fonts/a.ttf"]));
        std::fs::remove_dir_all(pack.join("fonts")).unwrap();
        until(&BTreeMap::is_empty);
        // What lies beside the skin is seen as ever.
        std::fs::write(pack.join("clock").join("b.png"), "x").unwrap();
        until(&|p| p.contains_key("b.png"));
        unsafe { SetEvent(stop.0) }.unwrap();
        thread.join().unwrap();
        std::fs::remove_dir_all(top).unwrap();
    }
}
