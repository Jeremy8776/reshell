//! How far a file may be looked into. Everything in here is about files that somebody else may have made.
//!
//! Invariants:
//! - A file that is only online is not fetched, and nothing that stands for another file or place is followed.
//! - A file from the internet gets no preview handler, only the picture of it, as Explorer has done since October 2025.
//! - When it cannot be told where a file is from, it counts as one from the internet. So does one on another computer, also when
//!   that is a disk with a letter here: many of those keep no mark of the internet.
use crate::file_icons::is_link;
use reshell_sources::is_far;
use std::fs::File;
use std::io::Read;
use std::path::Path;
use windows::Win32::Storage::FileSystem::*;
use windows::core::HSTRING;

/// Files that only say where something else is. To show them, Windows would go there, also on another computer.
const SIGNPOSTS: [&str; 9] =
    ["lnk", "url", "appref-ms", "website", "library-ms", "search-ms", "searchconnector-ms", "scf", "theme"];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum May {
    Nothing,
    /// The picture that Windows makes of it.
    Picture,
    /// Also a preview handler, which reads all of it.
    All,
}

pub fn may(p: &Path) -> May {
    let ending = p.extension().map(|e| e.to_string_lossy().to_lowercase()).unwrap_or_default();
    if SIGNPOSTS.contains(&&ending[..]) || is_link(p) || !on_disk(p) {
        return May::Nothing;
    }
    if elsewhere(p, |disk| is_far(&[disk.into()])) || from_internet(p) { May::Picture } else { May::All }
}

/// Whether it is on another computer. `far`: whether this disk, such as `Z:`, is one of its folders.
fn elsewhere(p: &Path, far: impl Fn(&str) -> bool) -> bool {
    let p = p.to_string_lossy();
    p.starts_with(r"\\") || p.get(..2).is_some_and(far)
}

fn on_disk(p: &Path) -> bool {
    let away = FILE_ATTRIBUTE_RECALL_ON_DATA_ACCESS | FILE_ATTRIBUTE_RECALL_ON_OPEN | FILE_ATTRIBUTE_OFFLINE;
    let is = unsafe { GetFileAttributesW(&HSTRING::from(p)) };
    is != INVALID_FILE_ATTRIBUTES && is & (away | FILE_ATTRIBUTE_DIRECTORY).0 == 0
}

/// Whether Windows has marked it so when it was downloaded. "Unblock" in the properties of the file takes the mark away.
fn from_internet(p: &Path) -> bool {
    /// There is none, or the drive has no room for marks.
    const NONE: [i32; 3] = [2, 3, 123];
    let mut mark = p.as_os_str().to_owned();
    mark.push(":Zone.Identifier");
    let mut says = vec![];
    match File::open(mark) {
        Err(e) => return !e.raw_os_error().is_some_and(|n| NONE.contains(&n)),
        Ok(f) => {
            if f.take(4096).read_to_end(&mut says).is_err() {
                return true;
            }
        }
    }
    zone(&String::from_utf8_lossy(&says)).is_none_or(|z| z >= 3)
}

/// 0 is this computer, 1 the own network, 2 trusted places, 3 the internet and 4 places known to be bad.
fn zone(mark: &str) -> Option<u32> {
    mark.lines().find_map(|l| {
        let (name, is) = l.split_once('=')?;
        name.trim().eq_ignore_ascii_case("ZoneId").then(|| is.trim().parse().ok())?
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs::write;

    #[test]
    fn a_disk_can_be_on_another_computer() {
        let is = |p: &str| elsewhere(Path::new(p), |disk| disk == "Z:");
        assert!(is(r"\\server\share\a.pdf") && is(r"Z:\a.pdf"));
        assert!(!is(r"C:\Z:\a.pdf") && !is("a"));
        // As Windows says it of the disk that it is on itself.
        let here = std::env::var("SystemRoot").unwrap();
        assert!(!elsewhere(Path::new(&here), |disk| is_far(&[disk.into()])));
    }

    #[test]
    fn a_file_from_the_internet_only_shows_its_picture() {
        let p = std::env::temp_dir().join(format!("reshell-trust-{}", std::process::id()));
        std::fs::create_dir_all(&p).unwrap();
        let f = p.join("a.pdf");
        write(&f, "x").unwrap();
        assert_eq!(may(&f), May::All);
        let mark = |says: &str| {
            write(p.join("a.pdf:Zone.Identifier"), says).unwrap();
            may(&f)
        };
        assert_eq!(mark("[ZoneTransfer]\r\nZoneId=3\r\nHostUrl=https://a.example/"), May::Picture);
        assert_eq!(mark("[ZoneTransfer]\r\nzoneid = 4"), May::Picture);
        assert_eq!(mark("[ZoneTransfer]\r\nZoneId=0"), May::All);
        assert_eq!(mark("nobody can read this"), May::Picture);
        for name in ["a.lnk", "A.URL", "a.library-ms", "a.searchConnector-ms"] {
            write(p.join(name), "x").unwrap();
            assert_eq!(may(&p.join(name)), May::Nothing, "{name}");
        }
        assert_eq!([may(&p), may(&p.join("gone.pdf"))], [May::Nothing; 2]);
        std::fs::remove_dir_all(p).unwrap();
    }
}
