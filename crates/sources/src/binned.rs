//! What is in the Recycle Bin of this person, on all disks of this computer. Windows gives everything there another name,
//! such as `$RA1B2C3.txt`, and keeps a note beside it, `$IA1B2C3.txt`, which says where it was, when it went and how large it is.
//!
//! Invariants:
//! - Only the notes are read, and never what is in a deleted file.
//! - Nothing is changed here. What is taken out of the bin again is the matter of the crate `files`.
//! - A name is only taken for something in the bin when it lies right in one of the person's own bins.
use crate::entries::{Raw, entries};
use crate::listing::{open, plain, root};
use crate::person::person;
use std::io::Read;
use std::path::{Path, PathBuf};
use std::sync::OnceLock;
use std::time::SystemTime;
use windows::Win32::Storage::FileSystem::{GetDriveTypeW, GetLogicalDrives};
use windows::core::{HSTRING, PCWSTR};

/// The name of the folder that has all of it.
pub const RECYCLE_BIN: &str = "Recycle Bin";
pub(crate) const PUT_BACK_FIRST: &str = "This is in the Recycle Bin. Put it back first";

const FIXED: u32 = 3;
/// More than the longest path takes.
const LONGEST_NOTE: u64 = 70_000;

/// What something in the bin was before.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Binned {
    /// How it was called.
    pub name: String,
    /// The folder that it was in.
    pub from: String,
}

/// The bins of this person, one for each disk that has been given something.
fn bins() -> Vec<PathBuf> {
    static OWN: OnceLock<Option<String>> = OnceLock::new();
    let Some(own) = OWN.get_or_init(|| person().ok()) else { return vec![] };
    let there = unsafe { GetLogicalDrives() };
    let disks = (0..26u8).filter(|n| there & 1 << n != 0).map(|n| format!(r"{}:\", (b'A' + n) as char));
    let fixed = |d: &String| unsafe { GetDriveTypeW(PCWSTR(HSTRING::from(d.as_str()).as_ptr())) } == FIXED;
    disks.filter(fixed).map(|d| Path::new(&d).join("$Recycle.Bin").join(own)).filter(|p| p.is_dir()).collect()
}

/// When something last came or went.
pub(crate) fn turned() -> Option<SystemTime> {
    bins().iter().filter_map(|b| b.metadata().ok()?.modified().ok()).max()
}

struct Note {
    size: u64,
    time: i64,
    /// The whole path that it had.
    was: String,
}

/// Two forms are known: with the length of the path, since Windows 10, and with room for 260 letters before that.
fn note(b: &[u8]) -> Option<Note> {
    let eight = |at: usize| Some(u64::from_le_bytes(b.get(at..at + 8)?.try_into().ok()?));
    let text = match eight(0)? {
        1 => b.get(24..)?,
        2 => {
            let letters = u32::from_le_bytes(b.get(24..28)?.try_into().ok()?) as usize;
            b.get(28..)?.get(..letters.checked_mul(2)?)?
        }
        _ => return None,
    };
    let text: Vec<u16> = text.as_chunks::<2>().0.iter().map(|c| u16::from_le_bytes(*c)).collect();
    let was = String::from_utf16(text.split(|c| *c == 0).next()?).ok()?;
    // A way with `..` in it, or one that is none, leads nowhere.
    root(&was).filter(|_| was.len() > 3)?;
    Some(Note { size: eight(8)?, time: eight(16)? as i64, was })
}

fn note_of(bin: &Path, file: &str) -> Option<Note> {
    let f = std::fs::File::open(bin.join(format!("$I{}", file.strip_prefix("$R")?))).ok()?;
    let mut all = vec![];
    f.take(LONGEST_NOTE).read_to_end(&mut all).ok()?;
    note(&all)
}

/// Everything in the bin, by the name that it had. Its time is when it was deleted. What Windows has no note of is left out, as in
/// Explorer.
pub(crate) fn each(take: &mut dyn FnMut(Raw)) {
    for bin in bins() {
        let Ok(f) = open(&bin, false) else { continue };
        let _ = entries(&f, true, &mut |r| {
            let Some(n) = note_of(&bin, &r.file) else { return };
            let was = Path::new(&n.was);
            let (Some(name), Some(from)) = (was.file_name(), was.parent()) else { return };
            let (name, from) = (name.to_string_lossy().into_owned(), from.to_string_lossy().into_owned());
            take(Raw {
                key: name.to_lowercase(),
                size: if r.size == 0 { n.size } else { r.size },
                time: n.time,
                file: bin.join(&r.file).to_string_lossy().into_owned(),
                binned: Some(Box::new(Binned { name, from })),
                ..r
            });
        });
    }
}

/// Whether this whole path is that of something right in one of the bins of this person.
fn is_in(at: &Path) -> bool {
    let name = at.file_name().and_then(|n| n.to_str());
    name.is_some_and(|n| plain(n) && n.starts_with("$R"))
        && at.parent().is_some_and(|p| bins().iter().any(|b| b == p))
}

/// Where it lies now. `file`: as in the list.
pub(crate) fn path(file: &str) -> Result<PathBuf, String> {
    let at = PathBuf::from(file);
    if is_in(&at) { Ok(at) } else { Err("This is not in the Recycle Bin".into()) }
}

/// Where something in the bin lies now, and the whole path that it had. The note is read again for it.
pub fn came_from(file: &str) -> Result<(PathBuf, PathBuf), String> {
    let at = path(file)?;
    let note = at.parent().and_then(|bin| note_of(bin, at.file_name()?.to_str()?));
    let note = note.ok_or("Windows does not know any more where this was")?;
    Ok((at, note.was.into()))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn made(version: u64, path: &str, room: usize) -> Vec<u8> {
        let mut out: Vec<u8> = [version, 7, 9].iter().flat_map(|n| n.to_le_bytes()).collect();
        let mut text: Vec<u16> = path.encode_utf16().chain([0]).collect();
        text.resize(text.len().max(room), 0);
        if version == 2 {
            out.extend((text.len() as u32).to_le_bytes());
        }
        out.extend(text.iter().flat_map(|c| c.to_le_bytes()));
        out
    }

    #[test]
    fn both_forms_of_a_note_are_read() {
        for (version, room) in [(1, 260), (2, 0)] {
            let n = note(&made(version, r"C:\a\日本 b.txt", room)).unwrap();
            assert_eq!((n.size, n.time, n.was.as_str()), (7, 9, r"C:\a\日本 b.txt"));
        }
        for bad in [r"C:\", r"C:\a\..\b.txt", r"\\server\a\b", "b.txt", ""] {
            assert!(note(&made(2, bad, 0)).is_none(), "{bad}");
        }
        let good = made(2, r"C:\a.txt", 0);
        assert!(
            note(&made(3, r"C:\a.txt", 0)).is_none() && (0..good.len()).all(|n| note(&good[..n]).is_none())
        );
    }

    #[test]
    fn nothing_outside_the_bin_is_in_it() {
        for bad in ["", "a.txt", r"C:\Windows\win.ini", r"C:\$Recycle.Bin\$RABC.txt", r"C:\$RABC.txt"] {
            assert!(path(bad).is_err() && came_from(bad).is_err(), "{bad}");
        }
        if let Some(b) = bins().first() {
            for bad in ["desktop.ini", "$IABC.txt", r"$RABC\a.txt", r"..\$RABC.txt"] {
                assert!(!is_in(&b.join(bad)), "{bad}");
            }
            assert!(is_in(&b.join("$RABC.txt")));
        }
    }
}
