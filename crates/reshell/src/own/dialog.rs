//! Windows' own windows for choosing a folder or a file. `None`: the person has changed their mind.
use crate::words::say;
use windows::Win32::Foundation::HWND;
use windows::Win32::System::Com::{CLSCTX_INPROC_SERVER, CoCreateInstance, CoTaskMemFree};
use windows::Win32::UI::Shell::Common::COMDLG_FILTERSPEC;
use windows::Win32::UI::Shell::{
    FILEOPENDIALOGOPTIONS, FOS_FILEMUSTEXIST, FOS_FORCEFILESYSTEM, FOS_OVERWRITEPROMPT, FOS_PICKFOLDERS,
    FOS_STRICTFILETYPES, FileOpenDialog, FileSaveDialog, IFileDialog, SIGDN_FILESYSPATH,
};
use windows::core::{HSTRING, PCWSTR, Result, w};

/// The kinds of file that it shows, each with a name for people.
type Kinds<'a> = &'a [(String, PCWSTR)];

const PACKAGES: PCWSTR = w!("*.reskin");

pub fn choose_folder(owner: HWND, title: &str) -> Option<String> {
    choose(owner, title, say!("Choose this folder"), FOS_PICKFOLDERS, &[], None).ok()
}

/// One with a calendar or JSON in it.
pub fn choose_file(owner: HWND, title: &str) -> Option<String> {
    let lists = (say!("Calendars and lists"), w!("*.ics;*.ical;*.json"));
    let all = (say!("All files"), w!("*.*"));
    choose(owner, title, say!("Connect this file"), FOS_FILEMUSTEXIST, &[lists, all], None).ok()
}

/// One with skins in it, to look at.
pub fn choose_package(owner: HWND) -> Option<String> {
    let kinds = [(say!("Reshell packages"), PACKAGES)];
    choose(owner, &say!("A package with skins"), say!("Look at it"), FOS_FILEMUSTEXIST, &kinds, None).ok()
}

/// Where a new package goes. Windows asks before one takes the place of another.
pub fn save_package(owner: HWND, name: &str) -> Option<String> {
    let kinds = [(say!("Reshell packages"), PACKAGES)];
    let how = FOS_OVERWRITEPROMPT | FOS_STRICTFILETYPES;
    choose(owner, &say!("Save the package"), say!("Save"), how, &kinds, Some(name)).ok()
}

/// `new`: the name of a file that is to be written. Otherwise one that is there is chosen.
fn choose(
    owner: HWND,
    title: &str,
    button: String,
    how: FILEOPENDIALOGOPTIONS,
    kinds: Kinds,
    new: Option<&str>,
) -> Result<String> {
    let class = if new.is_some() { &FileSaveDialog } else { &FileOpenDialog };
    // SAFETY: plain calls of COM on the thread that has the windows. All that is handed over lives until they are done.
    unsafe {
        let d: IFileDialog = CoCreateInstance(class, None, CLSCTX_INPROC_SERVER)?;
        d.SetOptions(d.GetOptions()? | how | FOS_FORCEFILESYSTEM)?;
        if !kinds.is_empty() {
            let names: Vec<HSTRING> = kinds.iter().map(|k| HSTRING::from(&k.0)).collect();
            let one = |(name, k): (&HSTRING, &(String, PCWSTR))| COMDLG_FILTERSPEC {
                pszName: PCWSTR(name.as_ptr()),
                pszSpec: k.1,
            };
            d.SetFileTypes(&names.iter().zip(kinds).map(one).collect::<Vec<_>>())?;
        }
        if let Some(name) = new {
            d.SetFileName(&HSTRING::from(name))?;
            // A version has a dot in it too, and what comes after that is no ending.
            d.SetDefaultExtension(w!("reskin"))?;
        }
        let _ = d.SetTitle(&HSTRING::from(title));
        let _ = d.SetOkButtonLabel(&HSTRING::from(button));
        d.Show(Some(owner))?;
        let name = d.GetResult()?.GetDisplayName(SIGDN_FILESYSPATH)?;
        let path = name.to_string();
        CoTaskMemFree(Some(name.0 as _));
        Ok(path?)
    }
}
