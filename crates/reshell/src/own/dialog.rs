//! Windows' own windows for choosing a folder or a file. `None`: the person has changed their mind.
use windows::Win32::Foundation::HWND;
use windows::Win32::System::Com::{CLSCTX_INPROC_SERVER, CoCreateInstance, CoTaskMemFree};
use windows::Win32::UI::Shell::Common::COMDLG_FILTERSPEC;
use windows::Win32::UI::Shell::{
    FILEOPENDIALOGOPTIONS, FOS_FILEMUSTEXIST, FOS_FORCEFILESYSTEM, FOS_PICKFOLDERS, FileOpenDialog,
    IFileOpenDialog, SIGDN_FILESYSPATH,
};
use windows::core::{HSTRING, PCWSTR, Result, w};

pub fn choose_folder(owner: HWND, title: &str) -> Option<String> {
    choose(owner, title, w!("Choose this folder"), FOS_PICKFOLDERS, &[]).ok()
}

/// One with a calendar or JSON in it.
pub fn choose_file(owner: HWND, title: &str) -> Option<String> {
    let kinds = [
        COMDLG_FILTERSPEC { pszName: w!("Calendars and lists"), pszSpec: w!("*.ics;*.ical;*.json") },
        COMDLG_FILTERSPEC { pszName: w!("All files"), pszSpec: w!("*.*") },
    ];
    choose(owner, title, w!("Connect this file"), FOS_FILEMUSTEXIST, &kinds).ok()
}

fn choose(
    owner: HWND,
    title: &str,
    button: PCWSTR,
    how: FILEOPENDIALOGOPTIONS,
    kinds: &[COMDLG_FILTERSPEC],
) -> Result<String> {
    // SAFETY: plain calls of COM on the thread that has the windows. All that is handed over lives until they are done.
    unsafe {
        let d: IFileOpenDialog = CoCreateInstance(&FileOpenDialog, None, CLSCTX_INPROC_SERVER)?;
        d.SetOptions(d.GetOptions()? | how | FOS_FORCEFILESYSTEM)?;
        if !kinds.is_empty() {
            d.SetFileTypes(kinds)?;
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
