//! Windows' own store of notifications, for the two things that it tells nobody: which buttons a notification has, and that
//! there is something new.
//!
//! It is a file of SQLite, and Windows comes with a reader for such files. None of this is documented, so everything that does not
//! work here only means that a notification has no buttons, or that Windows is asked more often.
//!
//! Invariants:
//! - The store is only ever read, and only the notifications that are asked for by number.
//! - A number can be used again, so the time has to fit as well.
use std::ffi::{CString, c_char, c_int, c_void};
use std::fs::File;
use std::os::windows::fs::MetadataExt;
use std::path::{Path, PathBuf};
use std::ptr::null_mut;
use windows::Win32::System::LibraryLoader::{GetProcAddress, LOAD_LIBRARY_SEARCH_SYSTEM32, LoadLibraryExW};
use windows::core::{PCSTR, s, w};

const READ_ONLY: c_int = 1;
const ROW: c_int = 100;
/// In thousandths of a second. Windows writes only for a moment.
const PATIENCE: c_int = 200;
/// Windows itself takes no more than 5 KB for what a notification says.
const LONGEST: c_int = 64 * 1024;

const QUESTION: PCSTR = s!(
    "SELECT n.Payload, h.PrimaryId FROM Notification n JOIN NotificationHandler h ON h.RecordId = n.HandlerId \
     WHERE n.Id = ?1 AND n.ArrivalTime = ?2 AND n.Type = 'toast'"
);

/// A notification as its program has made it.
#[derive(Debug)]
pub struct Kept {
    pub xml: String,
    /// What Windows calls the program.
    pub program: String,
}

macro_rules! reader {
    ($($name:ident: fn($($arg:ty),*) -> $back:ty;)*) => {
        /// What is used of `winsqlite3.dll`.
        #[allow(non_snake_case)]
        struct Reader { $($name: unsafe extern "system" fn($($arg),*) -> $back,)* }
        impl Reader {
            fn load() -> Option<Reader> {
                unsafe {
                    let dll = LoadLibraryExW(w!("winsqlite3.dll"), None, LOAD_LIBRARY_SEARCH_SYSTEM32).ok()?;
                    Some(Reader { $($name: std::mem::transmute::<
                        unsafe extern "system" fn() -> isize,
                        unsafe extern "system" fn($($arg),*) -> $back,
                    >(GetProcAddress(dll, PCSTR(concat!("sqlite3_", stringify!($name), "\0").as_ptr()))?),)* })
                }
            }
        }
    };
}
reader! {
    open_v2: fn(*const c_char, *mut *mut c_void, c_int, *const c_char) -> c_int;
    busy_timeout: fn(*mut c_void, c_int) -> c_int;
    prepare_v2: fn(*mut c_void, PCSTR, c_int, *mut *mut c_void, *mut PCSTR) -> c_int;
    bind_int64: fn(*mut c_void, c_int, i64) -> c_int;
    step: fn(*mut c_void) -> c_int;
    column_blob: fn(*mut c_void, c_int) -> *const u8;
    column_bytes: fn(*mut c_void, c_int) -> c_int;
    finalize: fn(*mut c_void) -> c_int;
    close: fn(*mut c_void) -> c_int;
}

fn file() -> Option<PathBuf> {
    let local = PathBuf::from(std::env::var_os("LOCALAPPDATA")?);
    Some(local.join(r"Microsoft\Windows\Notifications\wpndatabase.db"))
}

/// When the store was written the last time, and how large it is: the file, and the one beside it that takes what is new.
/// Another one means that a notification may have come or gone.
pub type Stamp = [(u64, u64); 2];

/// `None`: Windows has no such files, so nobody can say.
pub fn stamp() -> Option<Stamp> {
    stamp_of(&file()?)
}

fn stamp_of(store: &Path) -> Option<Stamp> {
    let beside = store.with_extension("db-wal");
    // The list of the folder has the time only after the file was closed, and Windows never closes it. An open file knows.
    let one = |p: &Path| File::open(p).ok()?.metadata().ok().map(|m| (m.last_write_time(), m.file_size()));
    Some([one(store)?, one(&beside)?])
}

/// The file, open for one look.
pub struct ToastStore {
    reader: Reader,
    file: *mut c_void,
}

impl ToastStore {
    pub fn open() -> Option<ToastStore> {
        ToastStore::open_file(file()?.to_str()?)
    }

    fn open_file(place: &str) -> Option<ToastStore> {
        let (reader, place) = (Reader::load()?, CString::new(place).ok()?);
        let mut file = null_mut();
        let done = unsafe { (reader.open_v2)(place.as_ptr(), &mut file, READ_ONLY, std::ptr::null()) };
        // Also after a failure there can be something to close.
        let s = ToastStore { reader, file };
        (done == 0).then(|| unsafe { (s.reader.busy_timeout)(s.file, PATIENCE) })?;
        Some(s)
    }

    /// The notification with this number that came at this time, as [`crate::clock`] counts.
    pub fn find(&self, id: u32, came: i64) -> Option<Kept> {
        let r = &self.reader;
        unsafe {
            let mut q = null_mut();
            if (r.prepare_v2)(self.file, QUESTION, -1, &mut q, null_mut()) != 0 {
                return None;
            }
            (r.bind_int64)(q, 1, id.into());
            (r.bind_int64)(q, 2, came);
            let text = |column| {
                let (at, long) = ((r.column_blob)(q, column), (r.column_bytes)(q, column));
                if at.is_null() || !(1..=LONGEST).contains(&long) {
                    return None;
                }
                String::from_utf8(std::slice::from_raw_parts(at, long as usize).to_vec()).ok()
            };
            let found =
                ((r.step)(q) == ROW).then(|| Some(Kept { xml: text(0)?, program: text(1)? })).flatten();
            (r.finalize)(q);
            found
        }
    }
}

impl Drop for ToastStore {
    fn drop(&mut self) {
        unsafe { (self.reader.close)(self.file) };
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn whoever_writes_beside_the_store_changes_its_stamp_while_the_file_is_open() {
        use std::io::Write;
        let store = std::env::temp_dir().join(format!("reshell-stamp-{}.db", std::process::id()));
        std::fs::write(&store, "a").unwrap();
        assert!(stamp_of(&store).is_none(), "one of the two is missing");
        let beside = store.with_extension("db-wal");
        let mut open = File::create(&beside).unwrap();
        let first = stamp_of(&store).unwrap();
        assert_eq!(stamp_of(&store).unwrap(), first);
        open.write_all(b"new").unwrap();
        assert_ne!(stamp_of(&store).unwrap(), first);
        drop(open);
        [&store, &beside].into_iter().for_each(|f| std::fs::remove_file(f).unwrap());
    }

    #[test]
    fn without_a_store_there_is_nothing_and_no_harm() {
        assert!(ToastStore::open_file(r"C:\no such folder\none.db").is_none());
        // A file that is something else.
        let other = std::env::current_exe().unwrap();
        let s = ToastStore::open_file(other.to_str().unwrap());
        assert!(s.is_none_or(|s| s.find(1, 1).is_none()));
    }
}
