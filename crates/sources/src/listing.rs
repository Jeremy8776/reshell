//! Reads the names in one folder. Only what Windows keeps in the list of the folder itself is used: names, sizes, times
//! and kinds. No file in it is ever opened, so one that is only online stays there.
//!
//! Invariant: what is read lies in the allowed folder. Windows says where an opened folder really is, and the
//! names are read from that same opened folder. So neither `..` nor a link that somebody puts there leads out.
use crate::order;
use crate::stamp::Stamp;
use std::fs::{File, OpenOptions};
use std::os::windows::fs::OpenOptionsExt;
use std::os::windows::io::AsRawHandle;
use std::path::{Path, PathBuf};
use windows::Win32::Foundation::{ERROR_NO_MORE_FILES, FILETIME, HANDLE, SYSTEMTIME};
use windows::Win32::Storage::FileSystem::*;
use windows::Win32::System::Com::CoTaskMemFree;
use windows::Win32::System::Time::{FileTimeToSystemTime, SystemTimeToTzSpecificLocalTime};
use windows::Win32::UI::Shell::*;
use windows::core::GUID;

/// Entries that are kept of one folder.
pub const MOST: usize = 2000;
/// Folders inside each other.
const DEEPEST: usize = 40;

const KNOWN: [(&str, GUID); 6] = [
    ("Desktop", FOLDERID_Desktop),
    ("Documents", FOLDERID_Documents),
    ("Downloads", FOLDERID_Downloads),
    ("Pictures", FOLDERID_Pictures),
    ("Music", FOLDERID_Music),
    ("Videos", FOLDERID_Videos),
];

/// What to read. Whoever wants the same gets the same answer.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct Look {
    /// One of Windows' own folders by its English name, such as "Desktop", or a full path. Nothing outside it is read.
    pub root: String,
    /// The way from there to the folder that is wanted, one name after the other.
    pub inside: Vec<String>,
    pub sort: Sort,
    /// Files with these endings only, in small letters. Empty: all of them. Folders always stay.
    pub only: Vec<String>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Sort {
    /// Folders first.
    Name,
    /// The newest first.
    Changed,
    /// The largest first.
    Size,
    /// Folders first, then by ending.
    Kind,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Folder,
    File,
    /// A shortcut, or a folder or file that really is somewhere else.
    Link,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Item {
    /// As it is called on the disk.
    pub file: String,
    pub kind: Kind,
    /// In small letters, without the point. Empty for a folder.
    pub ending: String,
    /// Bytes. `None` for a folder.
    pub size: Option<u64>,
    /// By the clock on the wall, as `2026-12-27T12:30:05`.
    pub changed: String,
    /// What is in it is not on this computer.
    pub online: bool,
    /// A folder that may have an icon of its own.
    pub dressed: bool,
    /// Tells it from another one that gets its name later.
    pub stamp: Stamp,
}

impl Item {
    /// As people know it: Windows never shows the ending of a shortcut.
    pub fn name(&self) -> &str {
        let short = matches!(self.ending.as_str(), "lnk" | "url") && self.kind == Kind::Link;
        let end = self.file.len().saturating_sub(self.ending.len() + 1);
        if short { self.file.get(..end).unwrap_or(&self.file) } else { &self.file }
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Listing {
    pub items: Vec<Item>,
    /// How many were left out.
    pub more: usize,
}

/// An entry as the folder has it.
pub(crate) struct Raw {
    pub file: String,
    pub key: String,
    pub kind: Kind,
    pub ending: String,
    pub size: u64,
    pub time: i64,
    pub stamp: Stamp,
    attributes: u32,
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
        }
    }
}

/// Whether this can be one name in a folder, and nothing that leads elsewhere. Windows itself takes a point or a space
/// at the end away, so such a name would mean another file.
pub fn plain(name: &str) -> bool {
    let odd = |c: char| c.is_control() || r#"\/:*?"<>|"#.contains(c);
    !name.is_empty() && !name.contains(odd) && !name.ends_with(['.', ' '])
}

fn known(name: &str) -> Option<PathBuf> {
    let id = KNOWN.iter().find(|k| k.0 == name)?.1;
    unsafe {
        let p = SHGetKnownFolderPath(&id, KF_FLAG_DEFAULT, None).ok()?;
        let out = p.to_string().ok().map(PathBuf::from);
        CoTaskMemFree(Some(p.0 as _));
        out
    }
}

fn is_known(root: &str) -> bool {
    KNOWN.iter().any(|k| k.0 == root)
}

/// Where the allowed folder is. `None`: there is no such folder of Windows, or it is no full path on this computer.
pub(crate) fn root(root: &str) -> Option<PathBuf> {
    if is_known(root) {
        return known(root);
    }
    let b = root.as_bytes();
    let drive = b.len() >= 3 && b[0].is_ascii_alphabetic() && &b[1..3] == br":\";
    let rest = root.get(3..).unwrap_or_default().trim_end_matches('\\');
    (drive && (rest.is_empty() || rest.split('\\').all(plain))).then(|| PathBuf::from(root))
}

/// `firm`: until it is closed nobody can rename or delete it, nor any folder around it.
fn open(p: &Path, firm: bool) -> std::io::Result<File> {
    let mut o = OpenOptions::new();
    o.access_mode(FILE_LIST_DIRECTORY.0 | SYNCHRONIZE.0);
    let share = FILE_SHARE_READ | FILE_SHARE_WRITE;
    o.share_mode(if firm { share } else { share | FILE_SHARE_DELETE }.0);
    o.custom_flags(FILE_FLAG_BACKUP_SEMANTICS.0).open(p)
}

/// Where it really is, after all links.
fn really(f: &File) -> Option<PathBuf> {
    let mut buf = vec![0u16; 32_768];
    let n = unsafe { GetFinalPathNameByHandleW(HANDLE(f.as_raw_handle()), &mut buf, FILE_NAME_NORMALIZED) };
    let all = buf.get(..n as usize).filter(|b| !b.is_empty())?;
    Some(PathBuf::from(String::from_utf16(all).ok()?))
}

/// The folder that is wanted, opened, and where it is.
fn reach(from: &str, inside: &[String], firm: bool) -> Result<(File, PathBuf), String> {
    let gone = "The folder is not there, or Windows does not let you read it";
    let start = root(from).ok_or(gone)?;
    let first = open(&start, firm).map_err(|_| gone)?;
    let home = really(&first).ok_or(gone)?;
    if !is_known(from) && home.to_string_lossy().starts_with(r"\\?\UNC\") {
        return Err("The folder is on another computer".into());
    }
    if inside.is_empty() {
        return Ok((first, home));
    }
    if inside.len() > DEEPEST || !inside.iter().all(|n| plain(n)) {
        return Err(gone.into());
    }
    let f = open(&inside.iter().fold(home.clone(), |p, n| p.join(n)), firm).map_err(|_| gone)?;
    let at = really(&f).ok_or(gone)?;
    if at == home || !at.starts_with(&home) {
        return Err("The folder lies outside the one that was allowed".into());
    }
    Ok((f, at))
}

/// What to watch for it: the folder itself, and the one above it.
pub(crate) fn places(look: &Look) -> (Option<PathBuf>, Option<PathBuf>) {
    match reach(&look.root, &look.inside, false) {
        Ok((_, at)) => (Some(at.clone()), at.parent().map(Path::to_path_buf)),
        // It may come back.
        Err(_) => (None, root(&look.root).and_then(|p| p.parent().map(Path::to_path_buf))),
    }
}

/// The full path of something in a folder, for opening it. An error when the folder is no longer inside the allowed one.
pub fn path_of(root: &str, inside: &[String], file: &str) -> Result<PathBuf, String> {
    if !plain(file) {
        return Err("Windows cannot open a file with this name".into());
    }
    Ok(for_shell(reach(root, inside, false)?.1.join(file)))
}

/// Without Windows' own way to write a path that can be long. The shell does not understand it.
fn for_shell(at: PathBuf) -> PathBuf {
    match at.to_str().and_then(|p| p.strip_prefix(r"\\?\")) {
        Some(p) => p.strip_prefix(r"UNC\").map_or(PathBuf::from(p), |p| PathBuf::from(format!(r"\\{p}"))),
        None => at,
    }
}

/// A folder that stays where it is for as long as this lives, so nobody can put another one in its place while something
/// is changed in it.
pub struct Held {
    pub path: PathBuf,
    _open: File,
}

/// The folder at the end of `inside`. An error when it is not inside the allowed one.
pub fn hold(root: &str, inside: &[String]) -> Result<Held, String> {
    let (open, at) = reach(root, inside, true)?;
    Ok(Held { path: for_shell(at), _open: open })
}

pub(crate) fn read(look: &Look) -> Result<Listing, String> {
    let (f, _) = reach(&look.root, &look.inside, false)?;
    let wanted = |r: &Raw| r.kind == Kind::Folder || look.only.is_empty() || look.only.contains(&r.ending);
    let mut all = vec![];
    entries(&f, true, &mut |r| {
        if wanted(&r) {
            all.push(r);
        }
    })
    .map_err(|e| format!("The folder cannot be read: {e}"))?;
    let more = all.len().saturating_sub(MOST);
    order::first(&mut all, look.sort, MOST);
    Ok(Listing { items: all.into_iter().map(item).collect(), more })
}

fn item(r: Raw) -> Item {
    let has = |a: FILE_FLAGS_AND_ATTRIBUTES| r.attributes & a.0 != 0;
    let away = FILE_ATTRIBUTE_RECALL_ON_DATA_ACCESS | FILE_ATTRIBUTE_RECALL_ON_OPEN | FILE_ATTRIBUTE_OFFLINE;
    Item {
        size: (!has(FILE_ATTRIBUTE_DIRECTORY)).then_some(r.size),
        changed: local(r.time).unwrap_or_default(),
        online: has(away),
        // How Windows marks a folder that somebody has given another look.
        dressed: r.kind == Kind::Folder && has(FILE_ATTRIBUTE_READONLY),
        file: r.file,
        kind: r.kind,
        ending: r.ending,
        stamp: r.stamp,
    }
}

pub fn local(time: i64) -> Option<String> {
    let t = FILETIME { dwLowDateTime: time as u32, dwHighDateTime: (time >> 32) as u32 };
    let (mut utc, mut s) = (SYSTEMTIME::default(), SYSTEMTIME::default());
    unsafe {
        FileTimeToSystemTime(&t, &mut utc).ok()?;
        SystemTimeToTzSpecificLocalTime(None, &utc, &mut s).ok()?;
    }
    let day = format!("{:04}-{:02}-{:02}", s.wYear, s.wMonth, s.wDay);
    Some(format!("{day}T{:02}:{:02}:{:02}", s.wHour, s.wMinute, s.wSecond))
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

/// Every entry that is not hidden. `numbered`: with the numbers of the files, if this disk can say them.
fn entries(f: &File, mut numbered: bool, take: &mut dyn FnMut(Raw)) -> windows::core::Result<()> {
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
    let hidden = (FILE_ATTRIBUTE_HIDDEN | FILE_ATTRIBUTE_SYSTEM).0;
    if h.attributes & hidden != 0 || file == "." || file == ".." {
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
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_name_is_one_name() {
        for good in ["a", "a.b", ".git", "..a", "日本", "a b"] {
            assert!(plain(good), "{good}");
        }
        for bad in ["", ".", "..", "...", "a.", "a ", "a/b", r"a\b", "a:b", "C:", "a*", "a\n"] {
            assert!(!plain(bad), "{bad}");
        }
    }

    #[test]
    fn a_folder_is_one_of_windows_or_a_full_path_here() {
        for good in ["Desktop", "Downloads", r"C:\", r"C:\a", r"C:\a b\c\"] {
            assert!(root(good).is_some(), "{good}");
        }
        for bad in [
            "",
            "desktop",
            "Secrets",
            "C:",
            "C:a",
            r"\a",
            r"\\server\a",
            r"\\?\C:\a",
            r"C:\a\..\b",
            r"C:\a\\b",
        ] {
            assert!(root(bad).is_none(), "{bad}");
        }
    }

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
    fn a_shortcut_has_no_ending() {
        let one = |file: &str, ending: &str, kind| Item {
            file: file.into(),
            kind,
            ending: ending.into(),
            size: None,
            changed: String::new(),
            online: false,
            dressed: false,
            stamp: Stamp::default(),
        };
        assert_eq!(one("Game.lnk", "lnk", Kind::Link).name(), "Game");
        assert_eq!(one("Page.URL", "url", Kind::Link).name(), "Page");
        assert_eq!(one("a.txt", "txt", Kind::File).name(), "a.txt");
        assert_eq!(one("a.txt", "txt", Kind::Link).name(), "a.txt");
        assert_eq!(one("folder.lnk", "", Kind::Folder).name(), "folder.lnk");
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

    #[test]
    fn times_are_those_of_the_clock_on_the_wall() {
        // The first second of 2026 by universal time, wherever this runs.
        let t = local(134_116_992_000_000_000).unwrap();
        assert!(t.starts_with("2026-01-01T") || t.starts_with("2025-12-31T"), "{t}");
        assert_eq!((t.len(), local(-1)), (19, None));
    }
}
