//! The disks of this computer, as the entries of a folder called "Computer". The way to a folder on one of them begins
//! with the name of the disk, such as `C:`, and goes on with one name after the other.
//!
//! Invariants:
//! - Only disks of this computer count. One of another computer in the network is neither listed nor opened.
//! - A drive with nothing in it is left out, and Windows does not ask the person to put something in.
use crate::listing::{Item, Kind, Listing, root};
use crate::stamp::Stamp;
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

/// The disk where a way through the computer begins, and the way on from there. `None`: this is no such way.
pub(crate) fn begin<'a>(from: &str, inside: &'a [String]) -> Option<(String, &'a [String])> {
    match inside {
        [disk, rest @ ..] if from == COMPUTER && is_disk(disk) => Some((format!(r"{disk}\"), rest)),
        _ => None,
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

pub(crate) fn read() -> Listing {
    let mut before = THREAD_ERROR_MODE::default();
    unsafe {
        let _ = SetThreadErrorMode(SEM_FAILCRITICALERRORS, Some(&mut before));
    }
    let there = unsafe { GetLogicalDrives() };
    let items = (0..26u8).filter(|n| there & 1 << n != 0).filter_map(|n| one((b'A' + n) as char)).collect();
    unsafe {
        let _ = SetThreadErrorMode(before, None);
    }
    Listing { items, more: 0 }
}

fn one(letter: char) -> Option<Item> {
    let at = HSTRING::from(format!(r"{letter}:\"));
    let sort = unsafe { GetDriveTypeW(PCWSTR(at.as_ptr())) };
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
        ending: String::new(),
        size: Some(all),
        changed: String::new(),
        online: false,
        hidden: false,
        dressed: true,
        stamp: Stamp::default(),
        disk: Some(Disk { name: format!("{name} ({letter}:)"), free }),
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
    }

    #[test]
    fn the_disk_of_windows_is_in_the_list() {
        let here = std::env::var("SystemDrive").unwrap();
        let all = read().items;
        let d = all.iter().find(|i| i.file == here).expect("the disk of Windows");
        let more = d.disk.as_ref().unwrap();
        assert!(d.size.unwrap() > more.free && more.name.ends_with(&format!("({here})")), "{d:?}");
        assert!(d.name() == more.name);
    }
}
