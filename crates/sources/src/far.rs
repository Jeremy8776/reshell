//! Folders on other computers. The way to one begins with the name of the computer, such as `\\server`, and goes on with the
//! folder that it shares and one name after the other. A disk with a letter can be such a folder as well.
//!
//! Invariants:
//! - Another computer can take half a minute to say nothing. What asks one here says so, and only threads that nobody waits
//!   for call it. See `lanes.rs`.
//! - Nothing is asked by itself. Whoever uses this crate has the leave of the person for just this computer.
//! - Windows signs in with what it knows. No name and no password is ever asked for or seen here.
use crate::drives::is_disk;
use crate::entries::Raw;
use crate::listing::{Kind, plain};
use crate::stamp::Stamp;
use windows::Win32::NetworkManagement::NetManagement::NetApiBufferFree;
use windows::Win32::NetworkManagement::WNet::WNetGetConnectionW;
use windows::Win32::Storage::FileSystem::*;
use windows::core::{HSTRING, PCWSTR, PWSTR};

/// What `GetDriveTypeW` says of a disk that is a folder of another computer.
pub(crate) const REMOTE: u32 = 4;

pub(crate) const SILENT: &str = "The other computer does not answer, or it has no such folder";
pub(crate) const LOCKED: &str = "The other computer does not let you read this folder. If it wants a name and a password, open it \
                                 once in Windows Explorer, which asks for them";

/// Whether this is the name of another computer: `\\` and nothing that could mean a device or a way over the web.
pub(crate) fn is_server(name: &str) -> bool {
    let good = |c: char| c.is_alphanumeric() || "-_.$".contains(c);
    name.strip_prefix(r"\\").is_some_and(|n| {
        n.len() <= 253 && n.starts_with(char::is_alphanumeric) && !n.ends_with('.') && n.chars().all(good)
    })
}

/// Whether this disk is a folder of another computer. Windows knows that without asking there.
pub(crate) fn is_far_disk(name: &str) -> bool {
    let at = HSTRING::from(format!(r"{name}\"));
    is_disk(name) && unsafe { GetDriveTypeW(PCWSTR(at.as_ptr())) } == REMOTE
}

/// Whether the way through the computer that begins like this leads to another one.
pub(crate) fn is_far(first: &str) -> bool {
    first.starts_with(r"\\") || is_far_disk(first)
}

/// The folder of another computer behind the letter of a disk, such as `\\server\music`.
pub(crate) fn behind(disk: &str) -> Option<String> {
    let mut buf = [0u16; 1024];
    let mut n = buf.len() as u32;
    let got = unsafe { WNetGetConnectionW(&HSTRING::from(disk), Some(PWSTR(buf.as_mut_ptr())), &mut n) };
    let end = buf.iter().position(|c| *c == 0)?;
    (got.0 == 0 && end > 0).then(|| String::from_utf16_lossy(&buf[..end]))
}

/// Why another computer did not give what was asked for.
pub(crate) fn why(e: &std::io::Error) -> &'static str {
    // No access, a wrong password, an unknown name, or another sign-in than the one that is in use.
    const NO: [i32; 6] = [5, 86, 1219, 1326, 1327, 1909];
    if e.raw_os_error().is_some_and(|n| NO.contains(&n)) { LOCKED } else { SILENT }
}

/// The folders that this computer shares, as the entries of a folder. As in Explorer, one with `$` at its end counts as hidden.
pub(crate) fn shares(server: &str, take: &mut dyn FnMut(Raw)) -> Result<(), String> {
    if !is_server(server) {
        return Err(SILENT.into());
    }
    let name = HSTRING::from(server);
    let (mut buf, mut n, mut all) = (std::ptr::null_mut::<u8>(), 0, 0);
    // All in one go. A computer that shares more than fit is not known.
    let got = unsafe { NetShareEnum(&name, 1, &mut buf, u32::MAX, &mut n, &mut all, None) };
    if got != 0 {
        return Err(why(&std::io::Error::from_raw_os_error(got as i32)).into());
    }
    if buf.is_null() {
        return Ok(());
    }
    let found = unsafe { std::slice::from_raw_parts(buf as *const SHARE_INFO_1, n as usize) };
    // Folders, without printers. What is above the mask says that Windows itself shares it.
    for s in found.iter().filter(|s| s.shi1_type.0 & STYPE_MASK.0 == STYPE_DISKTREE.0) {
        let file = unsafe { s.shi1_netname.to_string() }.unwrap_or_default();
        if plain(&file) {
            let hidden = if file.ends_with('$') { FILE_ATTRIBUTE_HIDDEN.0 } else { 0 };
            take(Raw {
                key: file.to_lowercase(),
                file,
                kind: Kind::Folder,
                ending: String::new(),
                size: 0,
                time: 0,
                stamp: Stamp::default(),
                attributes: FILE_ATTRIBUTE_DIRECTORY.0 | hidden,
                binned: None,
            });
        }
    }
    unsafe { NetApiBufferFree(Some(buf as _)) };
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_name_of_a_computer_is_nothing_else() {
        for good in [r"\\server", r"\\nas-2.home", r"\\wsl.localhost", r"\\wsl$", r"\\192.168.0.9"] {
            assert!(is_server(good) && is_far(good), "{good}");
        }
        for bad in [
            "", r"\\", r"\\.", r"\\?", r"\\a\b", "server", r"\server", r"\\a@SSL", r"\\a b", r"\\-a", r"\\a.",
        ] {
            assert!(!is_server(bad), "{bad}");
        }
        let here = std::env::var("SystemDrive").unwrap();
        assert!(!is_far(&here) && behind(&here).is_none() && !is_far("Recycle Bin"));
    }

    #[test]
    fn this_computer_shares_like_any_other() {
        let mut all = vec![];
        shares(r"\\localhost", &mut |r| all.push(r)).unwrap();
        // Windows itself shares each disk, unless somebody has switched that off.
        assert!(all.iter().all(|r| r.kind == Kind::Folder && r.hidden() == r.file.ends_with('$')));
        assert!(all.iter().all(|r| r.file != "IPC$"));
        assert!(shares(r"\\.\pipe", &mut |_| panic!()).is_err());
    }
}
