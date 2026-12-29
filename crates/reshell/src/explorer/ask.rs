//! Asks Explorer which folder is in one of its windows, with the interfaces that Microsoft documents for that (`IShellWindows`).
//! Explorer answers from another process and may be busy, so nobody who must not wait calls this.
use reshell_sources::RECYCLE_BIN;
use windows::Win32::System::Com::{CLSCTX_ALL, CoCreateInstance, CoTaskMemFree, IServiceProvider};
use windows::Win32::System::Ole::READYSTATE_COMPLETE;
use windows::Win32::System::Variant::VARIANT;
use windows::Win32::UI::Shell::*;
use windows::core::{Interface, PWSTR, Result};

/// More chosen files than this are not worth waiting for. Explorer is asked for each.
const MOST: u32 = 50;

/// The names of Home and of This PC, which are no folders on a disk.
const START: [&str; 2] =
    ["::{F874310E-B6B7-47DC-BC84-B9E6B38F5903}", "::{20D04FE0-3AEA-1069-A2D8-08002B30309D}"];

const BIN: &str = "::{645FF040-5081-101B-9F08-00AA002F954E}";

#[derive(Debug, PartialEq)]
pub enum Answer {
    /// It is still loading.
    NotYet,
    /// The way to a folder that our own window can show, and the names of the files that a program has chosen there, as
    /// "Show in Explorer" does.
    Folder(Vec<String>, Vec<String>),
    /// Something that only Explorer can show.
    Other,
}

pub struct Asker(IShellWindows);

impl Asker {
    /// This thread has to be ready for COM.
    pub fn new() -> Result<Asker> {
        unsafe { CoCreateInstance(&ShellWindows, None, CLSCTX_ALL) }.map(Asker)
    }

    pub fn ask(&self, window: isize) -> Answer {
        match self.look(window) {
            // It has no folder yet, or it is not on the list yet.
            Err(_) | Ok(None) => Answer::NotYet,
            Ok(Some((name, chosen))) => judge(&name, chosen),
        }
    }

    /// The name of the folder, and those of the files that are chosen in it.
    fn look(&self, window: isize) -> Result<Option<(String, Vec<String>)>> {
        unsafe {
            for i in 0..self.0.Count()? {
                // One that has just closed leaves a gap.
                let Ok(one) = self.0.Item(&VARIANT::from(i)).and_then(|w| w.cast::<IWebBrowser2>()) else {
                    continue;
                };
                if !one.HWND().is_ok_and(|h| h.0 == window) {
                    continue;
                }
                // Before that, nobody knows whether a file will be chosen.
                if one.ReadyState()? != READYSTATE_COMPLETE || one.Busy()?.as_bool() {
                    return Ok(None);
                }
                let browser: IShellBrowser =
                    one.cast::<IServiceProvider>()?.QueryService(&SID_STopLevelBrowser)?;
                let view: IFolderView = browser.QueryActiveShellView()?.cast()?;
                let chosen = if view.ItemCount(SVGIO_SELECTION)? > 0 { names(&view)? } else { vec![] };
                let place = view.GetFolder::<IPersistFolder2>()?.GetCurFolder()?;
                let name = SHGetNameFromIDList(place, SIGDN_DESKTOPABSOLUTEPARSING);
                CoTaskMemFree(Some(place as _));
                return Ok(Some((text(name?)?, chosen)));
            }
        }
        Ok(None)
    }
}

/// As they are called on the disk.
unsafe fn names(view: &IFolderView) -> Result<Vec<String>> {
    unsafe {
        let all: IShellItemArray = view.Items(SVGIO_SELECTION)?;
        let one = |i| text(all.GetItemAt(i)?.GetDisplayName(SIGDN_PARENTRELATIVEPARSING)?);
        (0..all.GetCount()?.min(MOST)).map(one).collect()
    }
}

/// Windows' text, which it gives us to give back.
fn text(theirs: PWSTR) -> Result<String> {
    unsafe {
        let ours = theirs.to_string();
        CoTaskMemFree(Some(theirs.0 as _));
        Ok(ours?)
    }
}

fn judge(name: &str, chosen: Vec<String>) -> Answer {
    if START.iter().any(|s| s.eq_ignore_ascii_case(name)) {
        // A disk that a program shows there. It has no name that our list knows.
        return if chosen.is_empty() { Answer::Folder(vec![], chosen) } else { Answer::Other };
    }
    if BIN.eq_ignore_ascii_case(name) && chosen.is_empty() {
        return Answer::Folder(vec![RECYCLE_BIN.into()], chosen);
    }
    // A ZIP file is a folder for Explorer, but not for us.
    if !std::path::Path::new(name).is_dir() {
        return Answer::Other;
    }
    reshell_sources::way_of(name).map_or(Answer::Other, |way| Answer::Folder(way, chosen))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_folders_on_a_disk_are_ours() {
        let here = env!("CARGO_MANIFEST_DIR");
        let Answer::Folder(way, _) = judge(here, vec![]) else { panic!("{here}") };
        assert_eq!(way.last().map(String::as_str), Some("reshell"));
        for start in START {
            assert_eq!(judge(start, vec![]), Answer::Folder(vec![], vec![]));
        }
        let file = format!(r"{here}\Cargo.toml");
        assert_eq!(judge(BIN, vec![]), Answer::Folder(vec![RECYCLE_BIN.into()], vec![]));
        let phone =
            r"::{20D04FE0-3AEA-1069-A2D8-08002B30309D}\\\?\usb#vid_1#{6ac27878-a6fa-4155-ba85-f98f491d4f33}";
        for other in [&file, phone, r"\\?\Volume{a}\", "search-ms:query=a", ""] {
            assert_eq!(judge(other, vec![]), Answer::Other, "{other}");
        }
    }

    #[test]
    fn a_chosen_file_comes_along() {
        let one = || vec!["Cargo.toml".to_string()];
        let Answer::Folder(_, chosen) = judge(env!("CARGO_MANIFEST_DIR"), one()) else { panic!() };
        assert_eq!(chosen, one());
        assert_eq!(judge(START[1], one()), Answer::Other, "a disk");
    }
}
