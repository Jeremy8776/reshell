//! Windows' own windows for choosing a folder or a file. `None`: the person has changed their mind.
use windows::Win32::Foundation::HWND;
use windows::Win32::System::Com::{CLSCTX_INPROC_SERVER, CoCreateInstance, CoTaskMemFree};
use windows::Win32::UI::Shell::Common::COMDLG_FILTERSPEC;
use windows::Win32::UI::Shell::{
    FILEOPENDIALOGOPTIONS, FOS_FILEMUSTEXIST, FOS_FORCEFILESYSTEM, FOS_OVERWRITEPROMPT, FOS_PICKFOLDERS,
    FOS_STRICTFILETYPES, FileOpenDialog, FileSaveDialog, IFileDialog, SIGDN_FILESYSPATH,
};
use windows::core::{HSTRING, PCWSTR, Result, w};

/// The kinds of file that it shows.
type Kinds<'a> = &'a [COMDLG_FILTERSPEC];

const PACKAGES: COMDLG_FILTERSPEC =
    COMDLG_FILTERSPEC { pszName: w!("Reshell packages"), pszSpec: w!("*.reskin") };
const ALL: COMDLG_FILTERSPEC = COMDLG_FILTERSPEC { pszName: w!("All files"), pszSpec: w!("*.*") };

pub fn choose_folder(owner: HWND, title: &str) -> Option<String> {
    choose(owner, title, w!("Choose this folder"), FOS_PICKFOLDERS, &[], None).ok()
}

/// One with a calendar or JSON in it.
pub fn choose_file(owner: HWND, title: &str) -> Option<String> {
    let lists = COMDLG_FILTERSPEC { pszName: w!("Calendars and lists"), pszSpec: w!("*.ics;*.ical;*.json") };
    choose(owner, title, w!("Connect this file"), FOS_FILEMUSTEXIST, &[lists, ALL], None).ok()
}

/// One with skins in it, to look at.
pub fn choose_package(owner: HWND) -> Option<String> {
    choose(owner, "A package with skins", w!("Look at it"), FOS_FILEMUSTEXIST, &[PACKAGES], None).ok()
}

/// Where a new package goes. Windows asks before one takes the place of another.
pub fn save_package(owner: HWND, name: &str) -> Option<String> {
    let title = "Save the package";
    choose(owner, title, w!("Save"), FOS_OVERWRITEPROMPT | FOS_STRICTFILETYPES, &[PACKAGES], Some(name)).ok()
}

/// `new`: the name of a file that is to be written. Otherwise one that is there is chosen.
fn choose(
    owner: HWND,
    title: &str,
    button: PCWSTR,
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
            d.SetFileTypes(kinds)?;
        }
        if let Some(name) = new {
            d.SetFileName(&HSTRING::from(name))?;
            // A version has a dot in it too, and what comes after that is no ending.
            d.SetDefaultExtension(w!("reskin"))?;
        }
        let _ = d.SetTitle(&HSTRING::from(title));
        let _ = d.SetOkButtonLabel(button);
        d.Show(Some(owner))?;
        let name = d.GetResult()?.GetDisplayName(SIGDN_FILESYSPATH)?;
        let path = name.to_string();
        CoTaskMemFree(Some(name.0 as _));
        Ok(path?)
    }
}
