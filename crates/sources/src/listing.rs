//! Reads the names in one folder. Only what Windows keeps in the list of the folder itself is used: names, sizes, times
//! and kinds. No file in it is ever opened, so one that is only online stays there.
//!
//! Invariant: what is read lies in the allowed folder. Windows says where an opened folder really is, and the
//! names are read from that same opened folder. So neither `..` nor a link that somebody puts there leads out.
use crate::binned::{self, Binned, PUT_BACK_FIRST};
use crate::drives::{self, Disk};
use crate::entries::{Raw, entries};
use crate::far;
use crate::groups::{Days, Filter, Groups};
use crate::order;
use crate::search::Rank;
use crate::stamp::Stamp;
use std::fs::{File, OpenOptions};
use std::os::windows::fs::OpenOptionsExt;
use std::os::windows::io::AsRawHandle;
use std::path::{Path, PathBuf};
use windows::Win32::Foundation::{FILETIME, HANDLE, SYSTEMTIME};
use windows::Win32::Storage::FileSystem::*;
use windows::Win32::System::Com::CoTaskMemFree;
use windows::Win32::System::Time::{FileTimeToSystemTime, SystemTimeToTzSpecificLocalTime};
use windows::Win32::UI::Shell::*;
use windows::core::GUID;

/// Entries that are kept of one folder.
pub const MOST: usize = 20_000;
/// Folders inside each other.
pub(crate) const DEEPEST: usize = 40;

const KNOWN: [(&str, GUID); 7] = [
    ("Desktop", FOLDERID_Desktop),
    ("Documents", FOLDERID_Documents),
    ("Downloads", FOLDERID_Downloads),
    ("Pictures", FOLDERID_Pictures),
    ("Music", FOLDERID_Music),
    ("Videos", FOLDERID_Videos),
    // Windows keeps a shortcut there to everything that was opened lately.
    ("Recent", FOLDERID_Recent),
];

/// What to read. Whoever wants the same gets the same answer.
#[derive(Clone, Debug, Default, PartialEq, Eq, PartialOrd, Ord)]
pub struct Look {
    /// One of Windows' own folders by its English name, such as "Desktop", or a full path. Nothing outside it is read.
    /// "Computer" has all disks of this computer in it.
    pub root: String,
    /// The way from there to the folder that is wanted, one name after the other.
    pub inside: Vec<String>,
    pub sort: Sort,
    /// The other way round. Where folders come first they still do.
    pub turned: bool,
    /// Files with these endings only, in small letters. Empty: all of them. Folders always stay.
    pub only: Vec<String>,
    /// Also those that Windows hides.
    pub hidden: bool,
    /// Only names with these letters. Empty: all of them.
    pub find: String,
    /// Those in all folders inside as well. Only while something is to be found.
    pub deep: bool,
    /// Only what fits these words of [`crate::FILTERS`]. Empty: everything.
    pub filter: Vec<String>,
    /// What belongs together by this stands together. `true`: the last group comes first.
    pub group: Option<(Sort, bool)>,
    /// One of many that are shown together, one in the other. It is not held open, because while it is nobody could give the folders
    /// around it another name. News of it come a little later.
    pub loose: bool,
    /// Also what lies on other computers. Without it nothing is ever asked there.
    pub far: bool,
}

/// The other computer, when the way leads to it and to none of the folders that it shares.
fn server<'a>(root: &str, inside: &'a [String]) -> Option<&'a str> {
    match inside {
        [one] if root == drives::COMPUTER && far::is_server(one) => Some(one),
        _ => None,
    }
}

impl Look {
    /// Only the names of the folders that another computer shares.
    pub(crate) fn is_server(&self) -> bool {
        server(&self.root, &self.inside).is_some()
    }
    pub(crate) fn is_bin(&self) -> bool {
        drives::is_bin(&self.root, &self.inside)
    }
    /// Whether another computer has to be asked for it.
    pub fn is_far(&self) -> bool {
        self.root == drives::COMPUTER && self.inside.first().is_some_and(|f| far::is_far(f))
    }
    /// What answers late together, and holds up nothing else. Empty: the disks of this computer.
    pub(crate) fn lane(&self) -> String {
        match self.inside.first() {
            Some(first) if self.is_far() => first.to_lowercase(),
            _ if self.is_bin() => binned::RECYCLE_BIN.into(),
            _ => String::new(),
        }
    }
    /// The list of disks itself, and no folder on one of them.
    pub(crate) fn is_computer(&self) -> bool {
        self.root == drives::COMPUTER && self.inside.is_empty()
    }
    pub(crate) fn groups(&self, days: Days) -> Option<Groups> {
        // Sorted by the same thing the other way round, the groups go that way as well.
        let along = |by| self.turned && self.sort == by;
        self.group.map(|(by, turned)| Groups { by, turned: turned != along(by), days })
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord)]
pub enum Sort {
    /// Folders first.
    #[default]
    Name,
    /// The newest first.
    Changed,
    /// The largest first.
    Size,
    /// Folders first, then by ending.
    Kind,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Kind {
    Folder,
    #[default]
    File,
    /// A shortcut, or a folder or file that really is somewhere else.
    Link,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Item {
    /// As it is called on the disk. In the Recycle Bin, its whole path there.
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
    pub hidden: bool,
    /// A folder that may have an icon of its own.
    pub dressed: bool,
    /// Tells it from another one that gets its name later.
    pub stamp: Stamp,
    pub disk: Option<Disk>,
    /// What it was before it came into the Recycle Bin. Then `changed` is when that was.
    pub binned: Option<Binned>,
    /// What the group is called that it stands in. Empty without groups.
    pub group: &'static str,
    /// The way from the folder that is shown to the one that it is in, when it was found further down.
    pub below: Vec<String>,
}

impl Item {
    /// The whole name, also of something in the Recycle Bin.
    fn whole(&self) -> &str {
        self.binned.as_ref().map_or(&self.file, |b| &b.name)
    }
    /// Without its ending, as Windows shows it to those who want none.
    pub fn short(&self) -> &str {
        let end = match self.kind {
            Kind::Folder => None,
            _ => self
                .whole()
                .len()
                .checked_sub(self.ending.len() + 1)
                .filter(|n| *n > 0 && !self.ending.is_empty()),
        };
        end.and_then(|n| self.whole().get(..n)).unwrap_or_else(|| self.name())
    }
    /// As people know it: Windows never shows the ending of a shortcut.
    pub fn name(&self) -> &str {
        self.disk.as_ref().map_or_else(|| name(self.whole(), self.kind, &self.ending), |d| &d.name)
    }
}

pub(crate) fn name<'a>(file: &'a str, kind: Kind, ending: &str) -> &'a str {
    let short = matches!(ending, "lnk" | "url") && kind == Kind::Link;
    let end = file.len().saturating_sub(ending.len() + 1);
    if short { file.get(..end).unwrap_or(file) } else { file }
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Listing {
    pub items: Vec<Item>,
    /// How many were left out.
    pub more: usize,
    /// Somebody still looks for more in the folders inside.
    pub busy: bool,
    /// There may be more that nobody has looked for, because it would have taken too long.
    pub cut: bool,
}

/// Whether this can be one name in a folder, and nothing that leads elsewhere. Windows itself takes a point or a space
/// at the end away, so such a name would mean another file.
pub fn plain(name: &str) -> bool {
    let odd = |c: char| c.is_control() || r#"\/:*?"<>|"#.contains(c);
    !name.is_empty() && !name.contains(odd) && !name.ends_with(['.', ' '])
}

fn known(name: &str) -> Option<PathBuf> {
    known_folder(&KNOWN.iter().find(|k| k.0 == name)?.1)
}

pub(crate) fn known_folder(id: &GUID) -> Option<PathBuf> {
    unsafe {
        let p = SHGetKnownFolderPath(id, KF_FLAG_DEFAULT, None).ok()?;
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
pub(crate) fn open(p: &Path, firm: bool) -> std::io::Result<File> {
    let mut o = OpenOptions::new();
    o.access_mode(FILE_LIST_DIRECTORY.0 | SYNCHRONIZE.0);
    let share = FILE_SHARE_READ | FILE_SHARE_WRITE;
    o.share_mode(if firm { share } else { share | FILE_SHARE_DELETE }.0);
    o.custom_flags(FILE_FLAG_BACKUP_SEMANTICS.0).open(p)
}

/// Where it really is, after all links.
pub(crate) fn really(f: &File) -> Option<PathBuf> {
    let mut buf = vec![0u16; 32_768];
    let n = unsafe { GetFinalPathNameByHandleW(HANDLE(f.as_raw_handle()), &mut buf, FILE_NAME_NORMALIZED) };
    let all = buf.get(..n as usize).filter(|b| !b.is_empty())?;
    Some(PathBuf::from(String::from_utf16(all).ok()?))
}

const GONE: &str = "The folder is not there, or Windows does not let you read it";

/// The allowed folder, opened, and where it is.
fn first(from: &str, firm: bool) -> Result<(File, PathBuf), String> {
    let first = open(&root(from).ok_or(GONE)?, firm).map_err(|_| GONE)?;
    let home = really(&first).ok_or(GONE)?;
    if !is_known(from) && home.to_string_lossy().starts_with(r"\\?\UNC\") {
        return Err("The folder is on another computer".into());
    }
    Ok((first, home))
}

/// The folder that is wanted, opened, and where it is.
fn reach(from: &str, inside: &[String], firm: bool) -> Result<(File, PathBuf), String> {
    if drives::is_bin(from, inside) {
        return Err(PUT_BACK_FIRST.into());
    }
    let ((first, home), inside) = match drives::begin(from, inside) {
        Some((at, rest)) => {
            let f = open(Path::new(&at), firm).map_err(|e| refused(&at, &e))?;
            let home = really(&f).ok_or(GONE)?;
            ((f, home), rest)
        }
        None => (first(from, firm)?, inside),
    };
    if inside.is_empty() {
        return Ok((first, home));
    }
    below(&home, inside, firm)
}

/// Why a disk or the folder of another computer cannot be opened.
fn refused(at: &str, e: &std::io::Error) -> String {
    let far = far::is_far(at.strip_suffix('\\').unwrap_or(at));
    if far { far::why(e) } else { GONE }.into()
}

/// The folder at the end of this way down from `home`, which is where the allowed one really is.
fn below(home: &Path, inside: &[String], firm: bool) -> Result<(File, PathBuf), String> {
    if inside.len() > DEEPEST || !inside.iter().all(|n| plain(n)) {
        return Err(GONE.into());
    }
    let f = open(&inside.iter().fold(home.to_path_buf(), |p, n| p.join(n)), firm).map_err(|_| GONE)?;
    let at = really(&f).ok_or(GONE)?;
    if at == home || !at.starts_with(home) {
        return Err("The folder lies outside the one that was allowed".into());
    }
    Ok((f, at))
}

/// Where this folder really is, for looking into many folders inside it with [`names`].
pub(crate) fn home_of(look: &Look) -> Option<PathBuf> {
    Some(reach(&look.root, &look.inside, false).ok()?.1)
}

/// Every entry of the folder at the end of this way down from `home`. `hidden`: also what Windows hides.
pub(crate) fn names(
    home: &Path,
    inside: &[String],
    hidden: bool,
    take: &mut dyn FnMut(Raw),
) -> Result<(), String> {
    let f = match inside.is_empty() {
        true => open(home, false).map_err(|_| GONE)?,
        false => below(home, inside, false)?.0,
    };
    let mut seen = |r: Raw| {
        if hidden || !r.hidden() {
            take(r);
        }
    };
    entries(&f, true, &mut seen).map_err(|_| GONE.into())
}

/// When something in the folder came, went or got another name. `None`: nobody knows.
pub(crate) fn turned(look: &Look) -> Option<std::time::SystemTime> {
    if look.is_bin() {
        return binned::turned();
    }
    reach(&look.root, &look.inside, false).ok()?.0.metadata().ok()?.modified().ok()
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
    if drives::is_bin(root, inside) {
        return binned::path(file);
    }
    if root == drives::COMPUTER && inside.is_empty() {
        return drives::path(file).ok_or_else(|| GONE.into());
    }
    if !plain(file) {
        return Err("Windows cannot open a file with this name".into());
    }
    // Another computer is no folder that could be opened, but what it shares is.
    if let Some(server) = server(root, inside) {
        return Ok(format!(r"{server}\{file}").into());
    }
    Ok(for_shell(reach(root, inside, false)?.1.join(file)))
}

/// Without Windows' own way to write a path that can be long. The shell does not understand it.
pub(crate) fn for_shell(at: PathBuf) -> PathBuf {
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

/// Only those that fit the letters that somebody looks for.
fn fitting<T>(all: Vec<T>, name: impl Fn(&T) -> &str, look: &Look, rank: Rank) -> Vec<T> {
    if look.find.is_empty() {
        return all;
    }
    let mut fits = vec![false; all.len()];
    let names: Vec<&str> = all.iter().map(name).collect();
    rank(&names, &look.find).into_iter().for_each(|i| fits[i] = true);
    all.into_iter().zip(fits).filter(|e| e.1).map(|e| e.0).collect()
}

pub(crate) fn read(look: &Look, rank: Rank) -> Result<Listing, String> {
    if look.is_computer() {
        let all = drives::read(look.far);
        return Ok(Listing { items: fitting(all.items, Item::name, look, rank), ..all });
    }
    if look.is_far() && !look.far {
        return Err("The folder is on another computer".into());
    }
    let hides = |r: &Raw| r.hidden() && !look.hidden;
    let wanted = |r: &Raw| r.kind == Kind::Folder || look.only.is_empty() || look.only.contains(&r.ending);
    let days = Days::now();
    let filter = Filter::new(&look.filter, &days);
    let mut all = vec![];
    let mut take = |r: Raw| {
        if !hides(&r) && wanted(&r) && filter.takes(&r) {
            all.push(r);
        }
    };
    if look.is_bin() {
        binned::each(&mut take);
    } else if look.is_server() {
        far::shares(&look.inside[0], &mut take)?;
    } else {
        let (f, _) = reach(&look.root, &look.inside, false)?;
        entries(&f, true, &mut take).map_err(|e| format!("The folder cannot be read: {e}"))?;
    }
    let mut all = fitting(all, Raw::name, look, rank);
    let more = all.len().saturating_sub(MOST);
    let groups = look.groups(days);
    order::first(&mut all, (look.sort, look.turned), groups.as_ref(), MOST);
    let one = |r: Raw| Item { group: groups.map_or("", |g| g.name(&r)), ..item(r) };
    Ok(Listing { items: all.into_iter().map(one).collect(), more, ..Default::default() })
}

pub(crate) fn item(r: Raw) -> Item {
    let has = |a: FILE_FLAGS_AND_ATTRIBUTES| r.attributes & a.0 != 0;
    Item {
        size: (!has(FILE_ATTRIBUTE_DIRECTORY)).then_some(r.size),
        changed: if r.time == 0 { None } else { local(r.time) }.unwrap_or_default(),
        online: r.online(),
        hidden: r.hidden(),
        // How Windows marks a folder that somebody has given another look.
        dressed: r.kind == Kind::Folder && (has(FILE_ATTRIBUTE_READONLY) || has(FILE_ATTRIBUTE_SYSTEM)),
        file: r.file,
        kind: r.kind,
        ending: r.ending,
        stamp: r.stamp,
        binned: r.binned.map(|b| *b),
        ..Default::default()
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
    fn what_another_computer_shares_has_a_path() {
        let nas = [r"\\nas".to_string()];
        assert_eq!(path_of("Computer", &nas, "music"), Ok(r"\\nas\music".into()));
        for bad in ["", "..", r"a\b", "a "] {
            assert!(path_of("Computer", &nas, bad).is_err(), "{bad}");
        }
        assert!(
            path_of(r"C:\", &nas, "music").is_err() && path_of("Computer", &[r"\\.".into()], "a").is_err()
        );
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
    fn a_shortcut_has_no_ending() {
        let one = |file: &str, ending: &str, kind| Item {
            file: file.into(),
            kind,
            ending: ending.into(),
            ..Default::default()
        };
        assert_eq!(one("Game.lnk", "lnk", Kind::Link).name(), "Game");
        assert_eq!(one("Page.URL", "url", Kind::Link).name(), "Page");
        assert_eq!(one("a.txt", "txt", Kind::File).name(), "a.txt");
        assert_eq!(one("a.txt", "txt", Kind::Link).name(), "a.txt");
        assert_eq!(one("folder.lnk", "", Kind::Folder).name(), "folder.lnk");
        let short = |file: &str, ending: &str, kind| one(file, ending, kind).short().to_string();
        assert_eq!(short("a.b.TXT", "txt", Kind::File), "a.b");
        assert_eq!([short("Game.lnk", "lnk", Kind::Link), short("a", "", Kind::File)], ["Game", "a"]);
        assert_eq!([short(".git", "git", Kind::File), short("v1.2", "", Kind::Folder)], [".git", "v1.2"]);
    }

    #[test]
    fn times_are_those_of_the_clock_on_the_wall() {
        // The first second of 2026 by universal time, wherever this runs.
        let t = local(134_116_992_000_000_000).unwrap();
        assert!(t.starts_with("2026-01-01T") || t.starts_with("2025-12-31T"), "{t}");
        assert_eq!((t.len(), local(-1)), (19, None));
    }
}
