//! Whether something can go into the Recycle Bin. Without one Windows would delete it for good.
use std::path::Path;
use windows::Win32::Storage::FileSystem::{
    GetDriveTypeW, GetVolumeNameForVolumeMountPointW, GetVolumePathNameW,
};
use windows::Win32::System::Registry::*;
use windows::Win32::UI::Shell::{SHQUERYRBINFO, SHQueryRecycleBinW};
use windows::core::{HSTRING, PCWSTR, w};

/// An internal disk, and most that are plugged in. Sticks, cards, networks and discs have no bin.
const FIXED: u32 = 3;

const SETTINGS: &str = r"Software\Microsoft\Windows\CurrentVersion\Explorer\BitBucket";
const POLICY: PCWSTR = w!(r"Software\Microsoft\Windows\CurrentVersion\Policies\Explorer");

fn text(b: &[u16]) -> String {
    String::from_utf16_lossy(b.split(|c| *c == 0).next().unwrap_or(&[]))
}

/// The disk that this is on, such as `C:\`, or the folder that another disk is tied to.
pub(crate) fn disk(p: &Path) -> Option<HSTRING> {
    let mut buf = [0u16; 1024];
    unsafe { GetVolumePathNameW(&HSTRING::from(p), &mut buf).ok()? };
    Some(text(&buf).into())
}

fn on(root: HKEY, key: PCWSTR, name: PCWSTR) -> bool {
    let (mut value, mut size) = (0u32, 4u32);
    let got = unsafe {
        RegGetValueW(root, key, name, RRF_RT_REG_DWORD, None, Some(&raw mut value as _), Some(&mut size))
    };
    got.is_ok() && value != 0
}

/// Whether the disk that this is on has a bin that is in use. `engine` makes sure once more for each file.
pub(crate) fn there(p: &Path) -> bool {
    let Some(disk) = disk(p) else { return false };
    let mut i = SHQUERYRBINFO { cbSize: size_of::<SHQUERYRBINFO>() as u32, ..Default::default() };
    if unsafe { GetDriveTypeW(&disk) } != FIXED || unsafe { SHQueryRecycleBinW(&disk, &mut i) }.is_err() {
        return false;
    }
    // "Don't move files to the Recycle Bin", for this disk, for all, and as an administrator says it for everybody.
    let mut volume = [0u16; 64];
    let named = unsafe { GetVolumeNameForVolumeMountPointW(&disk, &mut volume) }.is_ok();
    let volume = text(&volume);
    let number = volume.find('{').and_then(|a| volume[a..].split('\\').next()).filter(|_| named);
    let its = number.map(|n| HSTRING::from(format!(r"{SETTINGS}\Volume\{n}")));
    let off = w!("NukeOnDelete");
    !its.is_some_and(|k| on(HKEY_CURRENT_USER, PCWSTR(k.as_ptr()), off))
        && ![HKEY_CURRENT_USER, HKEY_LOCAL_MACHINE].into_iter().any(|r| on(r, POLICY, w!("NoRecycleFiles")))
}

/// Something was moved out of the bin by its path. Windows leaves the note behind that says where it was, so it goes here.
/// Only the note, and only when the thing itself is not there any more.
pub(crate) fn tidy(was: &Path) {
    let rest = was.file_name().and_then(|n| n.to_str()).and_then(|n| n.strip_prefix("$R"));
    let gone = |p: &Path| p.symlink_metadata().is_err_and(|e| e.kind() == std::io::ErrorKind::NotFound);
    if let Some(rest) = rest.filter(|_| gone(was)) {
        // When it cannot go, the bin only says that it is fuller than it is.
        let _ = std::fs::remove_file(was.with_file_name(format!("$I{rest}")));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_disk_that_is_not_there_has_no_bin() {
        let free = (b'A'..=b'Z').map(|d| format!("{}:\\a.txt", d as char)).find(|p| {
            // 1: there is no such disk.
            let kind = unsafe { GetDriveTypeW(&HSTRING::from(&p[..3])) };
            kind == 1
        });
        assert!(!there(Path::new(&free.unwrap())));
        assert!(!there(Path::new(r"\\localhost\nothing\a.txt")));
    }
}
