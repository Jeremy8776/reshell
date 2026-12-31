//! Reads the icons of files, on the thread of `icons.rs`. Most files have the icon of their kind, which Windows knows from
//! the ending alone. Only programs, shortcuts, icon files and folders that somebody has dressed up have one of their own.
//!
//! Invariants:
//! - A file that is only online is never opened, and neither is one that a shortcut leads to.
//! - A file that really is somewhere else gets the icon of its kind, because only opening it would tell where.
//! - A package of skins has our icon here, also while Windows does not open it with Reshell and has only an empty sheet for it.
//! - Nothing is fetched from another computer. An icon that is said to be there is replaced by the one of the kind.
//! - What is looked at is what Windows would go to. A shortcut can name one place and lead to another.
use crate::events::Image;
use crate::icons::{PACKAGE, PIXELS, ask, from_icon, installed, ours, picture};
use crate::package;
use reshell_sources::{is_far, path_of};
use std::path::Path;
use windows::Win32::Foundation::SIZE;
use windows::Win32::Storage::FileSystem::*;
use windows::Win32::System::Com::*;
use windows::Win32::System::Environment::ExpandEnvironmentStringsW;
use windows::Win32::System::WindowsProgramming::GetPrivateProfileStringW;
use windows::Win32::UI::Controls::{IImageList, ILD_TRANSPARENT};
use windows::Win32::UI::Shell::*;
use windows::Win32::UI::WindowsAndMessaging::DestroyIcon;
use windows::core::{HSTRING, Interface, PCWSTR, w};

/// Endings of files with an icon in them.
const DRESSED: [&str; 7] = ["exe", "lnk", "url", "ico", "cur", "scr", "appref-ms"];

/// Whose icon it is.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub enum Whose {
    /// Of all files with this ending.
    Ending(String),
    Folder,
    /// Of an installed program, by what Windows calls it. Empty when nobody knows which.
    Program(String),
    /// Of this file or folder in the folder at the end of this way.
    Own {
        root: String,
        inside: Vec<String>,
        file: String,
        /// When it changes there may be another icon.
        changed: String,
        folder: bool,
        ending: String,
    },
}

/// Whether files with this ending may have an icon of their own.
pub fn dressed(ending: &str) -> bool {
    DRESSED.contains(&ending)
}

pub fn read(whose: &Whose) -> Option<Image> {
    match whose {
        Whose::Ending(e) => of_kind(e, false),
        Whose::Folder => of_kind("", true),
        Whose::Program(id) => Some(id).filter(|id| !id.is_empty()).and_then(|id| installed(id)),
        Whose::Own { root, inside, file, folder, ending, .. } => {
            let own = path_of(root, inside, file).ok().filter(|p| stays_here(p, *folder, ending));
            let own = own.and_then(|p| unsafe {
                picture(&SHCreateItemFromParsingName(&HSTRING::from(&*p), None).ok()?)
            });
            own.or_else(|| of_kind(ending, *folder))
        }
    }
}

/// What Windows shows for any file with this ending. It looks at no file for that.
fn of_kind(ending: &str, folder: bool) -> Option<Image> {
    if !folder && ending == package::ENDING {
        return ours(PACKAGE, PIXELS);
    }
    // Large enough for most panels. The next size is 256, which Windows never lets go of.
    listed(ending, folder, SHIL_EXTRALARGE as i32)
}

fn listed(ending: &str, folder: bool, which: i32) -> Option<Image> {
    let name = if ending.is_empty() { "a".into() } else { format!("a.{ending}") };
    let kind = if folder { FILE_ATTRIBUTE_DIRECTORY } else { FILE_ATTRIBUTE_NORMAL };
    unsafe {
        let mut i = SHFILEINFOW::default();
        let how = SHGFI_USEFILEATTRIBUTES | SHGFI_SYSICONINDEX;
        let size = size_of::<SHFILEINFOW>() as u32;
        if SHGetFileInfoW(&HSTRING::from(name), kind, Some(&mut i), size, how) == 0 {
            return None;
        }
        let list: IImageList = SHGetImageList(which).ok()?;
        let icon = list.GetIcon(i.iIcon, ILD_TRANSPARENT.0).ok()?;
        let out = from_icon(icon);
        let _ = DestroyIcon(icon);
        out
    }
}

/// The icon of one file or folder, as large as this. As with the small ones, nothing is fetched for it.
pub fn large(p: &Path, ending: &str, side: i32) -> Option<Image> {
    let folder = p.is_dir();
    let own = Some(p).filter(|p| stays_here(p, folder, ending)).and_then(|p| unsafe {
        let item: IShellItemImageFactory = SHCreateItemFromParsingName(&HSTRING::from(p), None).ok()?;
        ask(&item, SIZE { cx: side, cy: side }, SIIGBF_ICONONLY)
    });
    own.or_else(|| large_kind(ending, folder))
}

/// The one of a kind with 256 pixels. `None`: there is only a small one. Only for a process that soon ends, see `icons.rs`.
pub fn large_kind(ending: &str, folder: bool) -> Option<Image> {
    if !folder && ending == package::ENDING {
        return ours(PACKAGE, 256);
    }
    let i = listed(ending, folder, SHIL_JUMBO as i32)?;
    // A small one lies in the corner of an empty picture.
    let used = |(n, p): (usize, &[u8; 4])| p[3] != 0 && (n as u32 % i.w).max(n as u32 / i.w) >= i.w / 4;
    i.bgra.as_chunks::<4>().0.iter().enumerate().any(used).then_some(i)
}

/// Whether Windows finds the icon on this computer.
fn stays_here(p: &Path, folder: bool, ending: &str) -> bool {
    if is_link(p) {
        return false;
    }
    let says = |file: &Path, group: &str, name: &str| here(&said(file, group, name));
    match ending {
        _ if folder => {
            let look = p.join("desktop.ini");
            // Windows would read this one as well.
            !is_link(&look)
                && here(&look.to_string_lossy())
                && ["IconResource", "IconFile", "Logo"].iter().all(|n| says(&look, ".ShellClassInfo", n))
        }
        "url" => says(p, "InternetShortcut", "IconFile"),
        // What has no path, such as "This PC", begins with two colons.
        "lnk" => shortcut(p)
            .is_some_and(|all| all.iter().all(|f| here(f) || f.starts_with("::") && !f.contains(r"\\"))),
        _ => true,
    }
}

/// Whether another path stands in its place. Neither of the two is opened.
pub fn is_link(p: &Path) -> bool {
    p.symlink_metadata().is_ok_and(|m| m.is_symlink())
}

/// Whether what stands there means a file on this computer, or none at all. What is behind it is not opened.
fn here(place: &str) -> bool {
    let whole = expanded(bare(place));
    let place = bare(&whole);
    // A : anywhere but behind the letter of a disk makes an address of it, such as `file:\\server\a.ico`.
    if place.starts_with(['\\', '/']) || place.find(':').is_some_and(|i| i != 1) {
        return false;
    }
    if place.is_empty() {
        return true;
    }
    if place.get(..2).is_some_and(|disk| is_far(&[disk.into()])) {
        return false;
    }
    let away = FILE_ATTRIBUTE_RECALL_ON_DATA_ACCESS | FILE_ATTRIBUTE_RECALL_ON_OPEN | FILE_ATTRIBUTE_OFFLINE;
    if is_link(Path::new(place)) {
        return false;
    }
    let is = unsafe { GetFileAttributesW(&HSTRING::from(place)) };
    is == INVALID_FILE_ATTRIBUTES || is & away.0 == 0
}

/// Without all that Windows takes away before it goes there, however often it is around it: blanks, quotes, an @, and the number
/// after a comma that says which of the icons in it.
fn bare(mut s: &str) -> &str {
    loop {
        let was = s;
        s = s.trim_matches(|c: char| c.is_whitespace() || c == '"').trim_start_matches('@');
        s = s.rsplit_once(',').filter(|p| p.1.trim().parse::<i32>().is_ok()).map_or(s, |p| p.0);
        if s == was {
            return s;
        }
    }
}

fn expanded(s: &str) -> String {
    let mut buf = vec![0u16; 2048];
    let n = unsafe { ExpandEnvironmentStringsW(&HSTRING::from(s), Some(&mut buf)) } as usize;
    // The end counts as well.
    buf.get(..n.saturating_sub(1)).filter(|b| !b.is_empty()).map_or(s.into(), String::from_utf16_lossy)
}

/// A setting in a file like `desktop.ini`. Empty when there is none.
fn said(file: &Path, group: &str, name: &str) -> String {
    let mut buf = vec![0u16; 2048];
    let (group, name, file) = (HSTRING::from(group), HSTRING::from(name), HSTRING::from(file));
    let n = unsafe { GetPrivateProfileStringW(&group, &name, w!(""), Some(&mut buf), &file) };
    String::from_utf16_lossy(&buf[..n as usize])
}

/// Where a shortcut says that it leads, where it really leads, and where its icon is. Windows takes the icon from the second one,
/// and the first can be anything. `None`: it cannot be read.
fn shortcut(p: &Path) -> Option<[String; 3]> {
    let text = |b: &[u16]| String::from_utf16_lossy(b.split(|c| *c == 0).next().unwrap_or_default());
    unsafe {
        let link: IShellLinkW = CoCreateInstance(&ShellLink, None, CLSCTX_INPROC_SERVER).ok()?;
        link.cast::<IPersistFile>().ok()?.Load(PCWSTR(HSTRING::from(p).as_ptr()), STGM_READ).ok()?;
        let (mut to, mut icon, mut which) = ([0u16; 1024], [0u16; 1024], 0);
        // Neither of them looks for anything.
        let _ = link.GetPath(&mut to, std::ptr::null_mut(), SLGP_RAWPATH.0 as u32);
        let _ = link.GetIconLocation(&mut icon, &mut which);
        let real = match link.GetIDList() {
            Ok(id) if !id.is_null() => {
                let name = SHGetNameFromIDList(id, SIGDN_DESKTOPABSOLUTEPARSING);
                ILFree(Some(id));
                let name = name.ok()?;
                let real = name.to_string();
                CoTaskMemFree(Some(name.0 as _));
                real.ok()?
            }
            _ => String::new(),
        };
        Some([text(&to), real, text(&icon)])
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs::write;

    #[test]
    fn only_what_is_on_this_computer_is_looked_at() {
        for good in [
            "",
            r"%SystemRoot%\System32\shell32.dll,-4",
            r"C:\Windows\explorer.exe",
            "shell32.dll",
            r#""C:\a b.exe",0"#,
            r#" "C:\a b.exe" , -3 "#,
        ] {
            assert!(here(good), "{good}");
        }
        for bad in [
            r"\\server\a.ico",
            r"\\server\a.ico,0",
            "//server/a.ico",
            "https://example.com/a.ico",
            r"@\\server\a.dll,-1",
            r#""\\server\a.ico""#,
            "file://server/a.ico",
            // Windows takes the blanks and the quotes away, and then goes to the server.
            r#""  \\server\a.ico",0"#,
            r#"" "\\server\a.ico" ",0"#,
            r"@ \\server\a.dll,-1",
            r"file:\\server\a.ico",
            r"FILE:/\server\a.ico",
        ] {
            assert!(!here(bad), "{bad}");
        }
    }

    #[test]
    fn shortcuts_and_folders_say_where_their_icon_is() {
        let _ = unsafe { CoInitializeEx(None, COINIT_APARTMENTTHREADED) };
        let p = std::env::temp_dir().join(format!("reshell-icons-{}", std::process::id()));
        std::fs::create_dir_all(p.join("in")).unwrap();
        let url = |icon: &str| {
            let f = p.join("a.url");
            write(&f, format!("[InternetShortcut]\r\nURL=https://example.com/\r\nIconFile={icon}\r\n"))
                .unwrap();
            stays_here(&f, false, "url")
        };
        assert!(url(r"C:\Windows\explorer.exe") && url(""));
        assert!(!url("https://example.com/favicon.ico") && !url(r"\\server\a.ico"));
        assert!(!url(r"file:\\server\a.ico"));
        let ini = |line: &str| {
            write(p.join("in/desktop.ini"), format!("[.ShellClassInfo]\r\n{line}\r\n")).unwrap();
            stays_here(&p.join("in"), true, "")
        };
        assert!(ini(r"IconResource=%SystemRoot%\system32\imageres.dll,-184"));
        assert!(!ini(r"IconResource=\\server\a.ico,0") && !ini(r"IconFile=\\server\a.ico"));
        let link = |to: &str, icon: &str| unsafe {
            let made: IShellLinkW = CoCreateInstance(&ShellLink, None, CLSCTX_INPROC_SERVER).unwrap();
            made.SetPath(&HSTRING::from(to)).unwrap();
            made.SetIconLocation(&HSTRING::from(icon), 0).unwrap();
            let f = HSTRING::from(p.join("a.lnk").as_path());
            made.cast::<IPersistFile>().unwrap().Save(&f, true).unwrap();
            stays_here(&p.join("a.lnk"), false, "lnk")
        };
        assert!(link(r"C:\Windows\explorer.exe", ""));
        assert!(!link(r"C:\Windows\explorer.exe", r"\\server\a.ico"));
        // It says that it leads to a program here, and leads to another computer. There is none at this address.
        let twofold = |to: &str| unsafe {
            assert!(link(r"C:\Windows\explorer.exe", ""));
            let mut b = std::fs::read(p.join("a.lnk")).unwrap()[..76].to_vec();
            // It has a list of places, texts in UTF-16, and a path with variables.
            b[20..24].copy_from_slice(&0x281u32.to_le_bytes());
            let id = SHSimpleIDListFromPath(&HSTRING::from(to));
            let size = ILGetSize(Some(id)) as usize;
            b.extend((size as u16).to_le_bytes());
            b.extend(std::slice::from_raw_parts(id as *const u8, size));
            ILFree(Some(id));
            b.extend([0x314u32.to_le_bytes(), 0xA000_0001u32.to_le_bytes()].concat());
            let says = r"C:\Windows\explorer.exe";
            let wide: Vec<u8> = says.encode_utf16().flat_map(u16::to_le_bytes).collect();
            for (text, room) in [(says.as_bytes(), 260), (&wide, 520)] {
                b.extend(text);
                b.resize(b.len() + room - text.len(), 0);
            }
            b.extend([0; 4]);
            write(p.join("a.lnk"), b).unwrap();
            stays_here(&p.join("a.lnk"), false, "lnk")
        };
        assert!(twofold(r"C:\Windows\notepad.exe") && !twofold(r"\\192.0.2.1\share\a.exe"));
        // One to a thing that is no file.
        unsafe {
            let made: IShellLinkW = CoCreateInstance(&ShellLink, None, CLSCTX_INPROC_SERVER).unwrap();
            let id = SHGetKnownFolderIDList(&FOLDERID_ComputerFolder, 0, None).unwrap();
            made.SetIDList(id).unwrap();
            ILFree(Some(id));
            let f = HSTRING::from(p.join("a.lnk").as_path());
            made.cast::<IPersistFile>().unwrap().Save(&f, true).unwrap();
        }
        assert!(stays_here(&p.join("a.lnk"), false, "lnk"));
        write(p.join("a.lnk"), "this is no shortcut").unwrap();
        assert!(!stays_here(&p.join("a.lnk"), false, "lnk"));
        std::fs::remove_dir_all(p).unwrap();
    }

    #[test]
    fn a_link_in_place_of_a_file_is_not_followed() {
        use std::os::windows::fs::symlink_file;
        let p = std::env::temp_dir().join(format!("reshell-links-{}", std::process::id()));
        std::fs::create_dir_all(&p).unwrap();
        let link = |name: &str| symlink_file(r"C:\Windows\explorer.exe", p.join(name));
        if link("a.exe").is_err() {
            println!("left out: Windows lets this account make no links");
        } else {
            link("a.lnk").unwrap();
            for ending in ["exe", "lnk"] {
                assert!(!stays_here(&p.join(format!("a.{ending}")), false, ending), "{ending}");
            }
            assert!(!here(p.join("a.exe").to_str().unwrap()), "also when an icon is said to be there");
        }
        assert!(stays_here(Path::new(r"C:\Windows\explorer.exe"), false, "exe"));
        std::fs::remove_dir_all(p).unwrap();
    }

    #[test]
    fn every_kind_has_an_icon() {
        let _ = unsafe { CoInitializeEx(None, COINIT_APARTMENTTHREADED) };
        let folder = read(&Whose::Folder).unwrap();
        for e in ["txt", "", "no such ending", "exe"] {
            let i = read(&Whose::Ending(e.into())).unwrap();
            assert!((32..=256).contains(&i.w) && i.w == i.h, "{e}: {}", i.w);
            assert!(i.bgra != folder.bgra, "{e}");
        }
        // A package has ours, whatever Windows knows about it, in both sizes.
        let package = read(&Whose::Ending(package::ENDING.into())).unwrap();
        assert!(package.w == PIXELS as u32 && package.bgra != read(&Whose::Ending("".into())).unwrap().bgra);
        assert_eq!(large_kind(package::ENDING, false).unwrap().w, 256);
        assert!(read(&Whose::Folder).unwrap().bgra == of_kind(package::ENDING, true).unwrap().bgra);
        // What is gone by now still gets the one of its kind.
        // A large one is really large, and there is none for what only has a small one.
        let large = large_kind("", true).unwrap();
        assert!(large.w == 256 && large.bgra.iter().any(|b| *b != 0));
        let root = std::env::temp_dir().to_str().unwrap().trim_end_matches('\\').to_string();
        let own = Whose::Own {
            root,
            inside: vec![],
            file: "reshell no such file.exe".into(),
            changed: String::new(),
            folder: false,
            ending: "exe".into(),
        };
        assert_eq!(read(&own).unwrap().bgra, read(&Whose::Ending("exe".into())).unwrap().bgra);
    }
}
