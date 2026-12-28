//! What tells a file from another one that has its name later. A name can belong to something else a moment after it was
//! shown, and an order of the person must never reach that.
use std::fs::OpenOptions;
use std::io::Result;
use std::os::windows::fs::OpenOptionsExt;
use std::os::windows::io::AsRawHandle;
use std::path::Path;
use windows::Win32::Foundation::HANDLE;
use windows::Win32::Storage::FileSystem::*;

/// The number that the disk has for a file, and when the file was made. It stays when the file gets another name or other
/// content.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub struct Stamp {
    /// 0: this disk does not say one.
    number: u64,
    born: i64,
}

/// As two plain numbers, for those who only carry it along.
impl From<Stamp> for [u64; 2] {
    fn from(s: Stamp) -> [u64; 2] {
        [s.number, s.born as u64]
    }
}
impl From<[u64; 2]> for Stamp {
    fn from(n: [u64; 2]) -> Stamp {
        Stamp { number: n[0], born: n[1] as i64 }
    }
}

impl Stamp {
    pub fn new(number: u64, born: i64) -> Stamp {
        // Some disks say "all ones" for a number that they do not have.
        Stamp { number: if number == u64::MAX { 0 } else { number }, born }
    }

    /// Of what has this name now. What is in it is not read, so a file that is only online stays there, and a link is not
    /// followed.
    pub fn of(path: &Path) -> Result<Stamp> {
        let f = OpenOptions::new()
            .access_mode(FILE_READ_ATTRIBUTES.0)
            .share_mode((FILE_SHARE_READ | FILE_SHARE_WRITE | FILE_SHARE_DELETE).0)
            .custom_flags((FILE_FLAG_BACKUP_SEMANTICS | FILE_FLAG_OPEN_REPARSE_POINT).0)
            .open(path)?;
        let mut i = BY_HANDLE_FILE_INFORMATION::default();
        unsafe { GetFileInformationByHandle(HANDLE(f.as_raw_handle()), &mut i)? };
        let both = |high: u32, low: u32| (high as u64) << 32 | low as u64;
        let born = both(i.ftCreationTime.dwHighDateTime, i.ftCreationTime.dwLowDateTime) as i64;
        Ok(Stamp::new(both(i.nFileIndexHigh, i.nFileIndexLow), born))
    }

    /// Whether both are of the same file. Without a number the time has to do, which Windows can give to a new file with
    /// the name of one that has just gone.
    pub fn same(self, o: Stamp) -> bool {
        if self.number != 0 && o.number != 0 { self.number == o.number } else { self.born == o.born }
    }
}

#[cfg(test)]
mod tests {
    use super::Stamp;

    #[test]
    fn without_a_number_the_time_counts() {
        let of = Stamp::new;
        assert!(of(1, 5).same(of(1, 6)) && !of(1, 5).same(of(2, 5)));
        assert!(of(0, 5).same(of(2, 5)) && !of(u64::MAX, 5).same(of(2, 6)));
    }
}
