//! The disks of this computer, as the entries of a folder called "Computer". The way to a folder on one of them begins
//! with the name of the disk, such as `C:`, and goes on with one name after the other.
//!
//! Invariants:
//! - A disk that is a folder of another computer is only listed for those who may go there, and nothing is asked there for it.
//! - A drive with nothing in it is left out, and Windows does not ask the person to put something in.
use crate::binned::RECYCLE_BIN;
use crate::far::{REMOTE, behind, is_server};
use crate::listing::{Item, Kind, Listing, plain, root};
use std::path::PathBuf;
use windows::Win32::Storage::FileSystem::*;
use windows::Win32::System::Diagnostics::Debug::{
    SEM_FAILCRITICALERRORS, SetThreadErrorMode, THREAD_ERROR_MODE,
};
use windows::core::{HSTRING, PCWSTR};

/// The name of the folder that has all disks in it.
pub const COMPUTER: &str = "Computer";

/// What a folder does not have and a disk does.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Disk {
    /// As people know it, such as `Windows (C:)`.
    pub name: String,
    /// Bytes that are left on it.
    pub free: u64,
}

/// Whether this can be the name of a disk: a letter and a colon.
pub(crate) fn is_disk(name: &str) -> bool {
    matches!(name.as_bytes(), [l, b':'] if l.is_ascii_alphabetic())
}

/// The disk where a way through the computer begins, or the folder that another computer shares, and the way on from there.
/// `None`: this is no such way.
pub(crate) fn begin<'a>(from: &str, inside: &'a [String]) -> Option<(String, &'a [String])> {
    match inside {
        [disk, rest @ ..] if from == COMPUTER && is_disk(disk) => Some((format!(r"{disk}\"), rest)),
        [server, share, rest @ ..] if from == COMPUTER && is_server(server) && plain(share) => {
            Some((format!(r"{server}\{share}\"), rest))
        }
        _ => None,
    }
}

/// Whether this is the Recycle Bin: by itself, or on the way through the computer.
pub(crate) fn is_bin(from: &str, inside: &[String]) -> bool {
    match inside {
        [] => from == RECYCLE_BIN,
        [one] => from == COMPUTER && one == RECYCLE_BIN,
        _ => false,
    }
}

/// The path of a disk in the list.
pub(crate) fn path(name: &str) -> Option<PathBuf> {
    is_disk(name).then(|| root(&format!(r"{name}\"))).flatten()
}

const REMOVABLE: u32 = 2;
const FIXED: u32 = 3;
const DISC: u32 = 5;
const IN_MEMORY: u32 = 6;

/// What Windows calls a disk without a name.
fn plain_name(sort: u32) -> &'static str {
    match sort {
        REMOVABLE => "USB Drive",
        DISC => "DVD Drive",
        _ => "Local Disk",
    }
}

/// `far`: also those that are folders of other computers.
pub(crate) fn read(far: bool) -> Listing {
    let mut before = THREAD_ERROR_MODE::default();
    unsafe {
        let _ = SetThreadErrorMode(SEM_FAILCRITICALERRORS, Some(&mut before));
    }
    let there = unsafe { GetLogicalDrives() };
    let items =
        (0..26u8).filter(|n| there & 1 << n != 0).filter_map(|n| one((b'A' + n) as char, far)).collect();
    unsafe {
        let _ = SetThreadErrorMode(before, None);
    }
    Listing { items, ..Default::default() }
}

fn one(letter: char, far: bool) -> Option<Item> {
    let at = HSTRING::from(format!(r"{letter}:\"));
    let sort = unsafe { GetDriveTypeW(PCWSTR(at.as_ptr())) };
    if sort == REMOTE && far {
        // How much is free there is not said, because that computer may be switched off.
        let whole = behind(&format!("{letter}:"));
        let name = whole.as_deref().and_then(|w| w.trim_start_matches('\\').split_once('\\'));
        let name = name.map_or("Network Drive".into(), |(server, share)| format!("{share} on {server}"));
        return Some(Item {
            file: format!("{letter}:"),
            kind: Kind::Folder,
            disk: Some(Disk { name: format!("{name} ({letter}:)"), free: 0 }),
            ..Default::default()
        });
    }
    if !matches!(sort, REMOVABLE | FIXED | DISC | IN_MEMORY) {
        return None;
    }
    let mut name = [0u16; 261];
    let (mut free, mut all) = (0, 0);
    unsafe {
        GetVolumeInformationW(&at, Some(&mut name), None, None, None, None).ok()?;
        // What this person may use, which can be less than there is.
        GetDiskFreeSpaceExW(&at, Some(&mut free), Some(&mut all), None).ok()?;
    }
    let end = name.iter().position(|c| *c == 0).unwrap_or(name.len());
    let name = String::from_utf16_lossy(&name[..end]);
    let name = if name.trim().is_empty() { plain_name(sort) } else { name.trim() };
    Some(Item {
        file: format!("{letter}:"),
        kind: Kind::Folder,
        size: Some(all),
        dressed: true,
        disk: Some(Disk { name: format!("{name} ({letter}:)"), free }),
        ..Default::default()
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_disk_is_a_letter_and_a_colon() {
        assert!(is_disk("C:") && is_disk("z:"));
        for bad in ["", "C", "C:\\", "CC:", ":", "1:", "é:", ".."] {
            assert!(!is_disk(bad), "{bad}");
        }
    }

    #[test]
    fn only_the_computer_begins_with_a_disk() {
        let way = ["C:".to_string(), "Users".into()];
        assert_eq!(begin("Computer", &way), Some((r"C:\".into(), &way[1..])));
        assert_eq!(begin(r"D:\a", &way), None);
        assert_eq!(begin("Computer", &way[1..]), None);
        assert_eq!(begin("Computer", &[]), None);
        let far = [r"\\nas".to_string(), "music".into(), "a".into()];
        assert_eq!(begin("Computer", &far), Some((r"\\nas\music\".into(), &far[2..])));
        assert_eq!((begin("Computer", &far[..1]), begin(r"D:\a", &far)), (None, None));
        let bin = [RECYCLE_BIN.to_string()];
        assert!(is_bin("Computer", &bin) && is_bin(RECYCLE_BIN, &[]) && !is_bin(r"D:\a", &bin));
        assert!(!is_bin("Computer", &[]) && !is_bin(RECYCLE_BIN, &bin) && begin("Computer", &bin).is_none());
    }

    #[test]
    fn the_disk_of_windows_is_in_the_list() {
        let here = std::env::var("SystemDrive").unwrap();
        let all = read(false).items;
        let d = all.iter().find(|i| i.file == here).expect("the disk of Windows");
        let more = d.disk.as_ref().unwrap();
        assert!(d.size.unwrap() > more.free && more.name.ends_with(&format!("({here})")), "{d:?}");
        assert!(d.name() == more.name);
    }
}
