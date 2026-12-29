//! What Windows keeps in the list of an opened folder: a name, a size, a time, a kind and a mark for each entry. Asking for that opens no
//! file, so one that is only online stays there.
use crate::binned::Binned;
use crate::listing::{Kind, name};
use crate::stamp::Stamp;
use std::fs::File;
use std::os::windows::io::AsRawHandle;
use windows::Win32::Foundation::{ERROR_NO_MORE_FILES, HANDLE};
use windows::Win32::Storage::FileSystem::*;

/// An entry as the folder has it.
#[derive(Clone)]
pub(crate) struct Raw {
    pub file: String,
    pub key: String,
    pub kind: Kind,
    pub ending: String,
    pub size: u64,
    pub time: i64,
    pub stamp: Stamp,
    pub attributes: u32,
    /// It is in the Recycle Bin. Then `file` is its whole path there, and the rest is as it was before.
    pub binned: Option<Box<Binned>>,
}

impl Raw {
    /// As people know it.
    pub fn name(&self) -> &str {
        name(self.binned.as_ref().map_or(&self.file, |b| &b.name), self.kind, &self.ending)
    }
    /// Windows does not show it, unless the person wants to see such files.
    pub fn hidden(&self) -> bool {
        self.attributes & FILE_ATTRIBUTE_HIDDEN.0 != 0
    }
    /// What is in it is not on this computer.
    pub fn online(&self) -> bool {
        let away =
            FILE_ATTRIBUTE_RECALL_ON_DATA_ACCESS | FILE_ATTRIBUTE_RECALL_ON_OPEN | FILE_ATTRIBUTE_OFFLINE;
        self.attributes & away.0 != 0
    }
}

#[cfg(test)]
impl Raw {
    pub fn made(file: &str, kind: Kind, ending: &str, size: u64, time: i64) -> Raw {
        let (file, ending) = (file.to_string(), ending.to_string());
        Raw {
            key: file.to_lowercase(),
            file,
            kind,
            ending,
            size,
            time,
            stamp: Stamp::default(),
            attributes: 0,
            binned: None,
        }
    }
}

/// What the attributes and the mark of a link make of an entry. Cloud files have a mark too, and are no links.
fn kind(attributes: u32, mark: u32, ending: &str) -> Kind {
    const ELSEWHERE: u32 = 0x2000_0000;
    let link = attributes & FILE_ATTRIBUTE_REPARSE_POINT.0 != 0 && mark & ELSEWHERE != 0;
    match attributes & FILE_ATTRIBUTE_DIRECTORY.0 != 0 {
        _ if link => Kind::Link,
        true => Kind::Folder,
        false if matches!(ending, "lnk" | "url") => Kind::Link,
        false => Kind::File,
    }
}

/// What Windows says about one entry of a folder.
struct Head {
    next: u32,
    attributes: u32,
    /// For a link, Windows keeps its mark here.
    mark: u32,
    size: i64,
    written: i64,
    stamp: Stamp,
    /// Where the name begins, and its length in bytes.
    name: (usize, u32),
}

fn head(rest: &[u8], numbered: bool) -> Option<Head> {
    macro_rules! read {
        ($t:ty, $number:expr) => {{
            let e = rest.get(..size_of::<$t>())?.as_ptr() as *const $t;
            let e = unsafe { std::ptr::read_unaligned(e) };
            Head {
                next: e.NextEntryOffset,
                attributes: e.FileAttributes,
                mark: e.EaSize,
                size: e.EndOfFile,
                written: e.LastWriteTime,
                stamp: Stamp::new($number(&e), e.CreationTime),
                name: (std::mem::offset_of!($t, FileName), e.FileNameLength),
            }
        }};
    }
    Some(match numbered {
        true => read!(FILE_ID_BOTH_DIR_INFO, |e: &FILE_ID_BOTH_DIR_INFO| e.FileId as u64),
        false => read!(FILE_FULL_DIR_INFO, |_: &FILE_FULL_DIR_INFO| 0),
    })
}

/// Every entry, but for the files of Windows itself that nobody is to see. `numbered`: with the numbers of the files, if this disk can say them.
pub(crate) fn entries(f: &File, mut numbered: bool, take: &mut dyn FnMut(Raw)) -> windows::core::Result<()> {
    // Eight bytes each, because that is how the entries have to lie.
    let mut buf = vec![0u64; 8192];
    let mut begun = false;
    loop {
        let size = (buf.len() * 8) as u32;
        let h = HANDLE(f.as_raw_handle());
        let what = if numbered { FileIdBothDirectoryInfo } else { FileFullDirectoryInfo };
        if let Err(e) = unsafe { GetFileInformationByHandleEx(h, what, buf.as_mut_ptr() as _, size) } {
            if e.code() == ERROR_NO_MORE_FILES.to_hresult() {
                return Ok(());
            }
            if numbered && !begun {
                numbered = false;
                continue;
            }
            return Err(e);
        }
        begun = true;
        let bytes = unsafe { std::slice::from_raw_parts(buf.as_ptr() as *const u8, buf.len() * 8) };
        let mut at = 0;
        while let Some(rest) = bytes.get(at..)
            && let Some(h) = head(rest, numbered)
        {
            let Some(name) = rest.get(h.name.0..h.name.0 + h.name.1 as usize) else { break };
            let name: Vec<u16> = name.as_chunks::<2>().0.iter().map(|c| u16::from_le_bytes(*c)).collect();
            take_one(&h, String::from_utf16_lossy(&name), take);
            if h.next == 0 {
                break;
            }
            at += h.next as usize;
        }
    }
}

fn take_one(h: &Head, file: String, take: &mut dyn FnMut(Raw)) {
    // Only both together mean that. A folder with an icon of its own can have the second one alone.
    let own = (FILE_ATTRIBUTE_HIDDEN | FILE_ATTRIBUTE_SYSTEM).0;
    if h.attributes & own == own || file == "." || file == ".." {
        return;
    }
    let folder = h.attributes & FILE_ATTRIBUTE_DIRECTORY.0 != 0;
    let ending = file.rsplit_once('.').filter(|_| !folder).map_or(String::new(), |e| e.1.to_lowercase());
    take(Raw {
        key: file.to_lowercase(),
        kind: kind(h.attributes, h.mark, &ending),
        ending,
        size: if folder { 0 } else { h.size.max(0) as u64 },
        time: h.written,
        stamp: h.stamp,
        attributes: h.attributes,
        file,
        binned: None,
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::listing::open;
    use std::path::Path;

    #[test]
    fn kinds() {
        let (dir, link) = (FILE_ATTRIBUTE_DIRECTORY.0, FILE_ATTRIBUTE_REPARSE_POINT.0);
        const JUNCTION: u32 = 0xA000_0003;
        const SYMLINK: u32 = 0xA000_000C;
        const CLOUD: u32 = 0x9000_701A;
        assert_eq!(kind(dir, 0, ""), Kind::Folder);
        assert_eq!(kind(dir | link, JUNCTION, ""), Kind::Link);
        assert_eq!(kind(link, SYMLINK, "txt"), Kind::Link);
        assert_eq!(kind(dir | link, CLOUD, ""), Kind::Folder);
        assert_eq!(kind(link, CLOUD, "txt"), Kind::File);
        assert_eq!(kind(0, 0, "lnk"), Kind::Link);
        assert_eq!(
            kind(0, JUNCTION, "txt"),
            Kind::File,
            "without the attribute the mark means something else"
        );
    }

    #[test]
    fn a_disk_that_has_no_numbers_for_its_files_is_read_as_well() {
        let of = |numbered| {
            let mut all = vec![];
            let here = open(Path::new(env!("CARGO_MANIFEST_DIR")), false).unwrap();
            entries(&here, numbered, &mut |r| all.push((r.file, r.size, r.time, r.stamp))).unwrap();
            all
        };
        let (with, without) = (of(true), of(false));
        assert!(with.iter().any(|e| e.0 == "Cargo.toml") && with.len() == without.len());
        for (a, b) in with.iter().zip(&without) {
            assert_eq!((&a.0, a.1, a.2), (&b.0, b.1, b.2));
            assert!(a.3.same(b.3) && a.3 != b.3);
        }
    }
}
