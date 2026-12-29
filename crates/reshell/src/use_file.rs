//! Opens a file that was clicked as Explorer would, shows it there, or puts it on the clipboard. Whether a skin may is decided before.
use crate::events::{Event, post};
use crate::helper::{self, Job};
use reshell_skin::FileUse;
use std::path::PathBuf;
use windows::Win32::System::Com::{
    COINIT_APARTMENTTHREADED, COINIT_DISABLE_OLE1DDE, CoInitializeEx, IDataObject,
};
use windows::Win32::System::Ole::{OleFlushClipboard, OleInitialize, OleSetClipboard, OleUninitialize};
use windows::Win32::System::SystemServices::SFGAO_FOLDER;
use windows::Win32::UI::Shell::Common::ITEMIDLIST;
use windows::Win32::UI::Shell::*;
use windows::Win32::UI::WindowsAndMessaging::SW_SHOWNORMAL;
use windows::core::{HSTRING, PCWSTR};

/// Opens files as Explorer would, with all of Windows' own questions and warnings, or shows them there, or copies them. `find` gives its path, on the same
/// thread, because the folder may be on a disk that sleeps. `at`: where on the desktop the person has clicked.
pub fn use_file(
    how: FileUse,
    at: (i32, i32),
    find: impl FnOnce() -> Result<Vec<PathBuf>, String> + Send + 'static,
) {
    let _ = std::thread::Builder::new().name("open".into()).spawn(move || unsafe {
        let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED | COINIT_DISABLE_OLE1DDE);
        // It went away after the click. The panel shows that by itself.
        let Ok(paths) = find() else { return };
        // The file itself, and not its name: Windows would look for a name in other places too, and with other endings.
        let all =
            paths.iter().map(|p| ILCreateFromPathW(&HSTRING::from(p.as_path()))).filter(|i| !i.is_null());
        let all: Vec<*mut ITEMIDLIST> = all.collect();
        let Some(path) = paths.first().filter(|_| !all.is_empty()) else { return };
        match how {
            FileUse::Copy => _ = copy(&all),
            FileUse::Show => {
                let beside = |p: &&PathBuf| p.parent() == path.parent();
                let its = paths.iter().zip(&all).filter(|(p, _)| beside(p)).map(|(_, i)| *i);
                _ = show(&its.collect::<Vec<_>>());
            }
            FileUse::Path => post(Event::Copied(as_text(&paths))),
            FileUse::Properties => _ = helper::start(Job::Properties, &paths, at),
            FileUse::Menu => _ = helper::start(Job::Menu, &paths, at),
            FileUse::Open => paths.iter().zip(&all).for_each(|(path, id)| {
                let folder = HSTRING::from(path.parent().unwrap_or(path));
                let mut i = SHELLEXECUTEINFOW {
                    cbSize: size_of::<SHELLEXECUTEINFOW>() as u32,
                    // This thread ends right after.
                    fMask: SEE_MASK_IDLIST | SEE_MASK_NOASYNC,
                    lpIDList: *id as _,
                    lpDirectory: PCWSTR(folder.as_ptr()),
                    nShow: SW_SHOWNORMAL.0,
                    ..Default::default()
                };
                let _ = ShellExecuteExW(&mut i);
            }),
        }
        all.iter().for_each(|i| ILFree(Some(*i)));
    });
}

/// A folder in a window of Explorer. `name`: its path, or one of the names that Windows has for its own, such as `shell:RecycleBinFolder`.
pub fn in_explorer(name: String) {
    let _ = std::thread::Builder::new().name("open".into()).spawn(move || unsafe {
        let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED | COINIT_DISABLE_OLE1DDE);
        let (mut id, mut is) = (std::ptr::null_mut(), 0);
        let folder = SFGAO_FOLDER.0;
        if SHParseDisplayName(&HSTRING::from(name), None, &mut id, folder, Some(&mut is)).is_err() {
            return;
        }
        // A program could have come in its place, and nothing is to be started here.
        if is & folder != 0 {
            let mut i = SHELLEXECUTEINFOW {
                cbSize: size_of::<SHELLEXECUTEINFOW>() as u32,
                fMask: SEE_MASK_IDLIST | SEE_MASK_NOASYNC,
                lpIDList: id as _,
                nShow: SW_SHOWNORMAL.0,
                ..Default::default()
            };
            let _ = ShellExecuteExW(&mut i);
        }
        ILFree(Some(id));
    });
}

/// As Explorer writes them, so that a path with a space in it works in a command.
fn as_text(paths: &[PathBuf]) -> String {
    paths.iter().map(|p| format!("\"{}\"", p.display())).collect::<Vec<_>>().join("\r\n")
}

/// In Explorer, all marked that are in the folder of the first one.
unsafe fn show(all: &[*mut ITEMIDLIST]) -> windows::core::Result<()> {
    unsafe {
        let folder = ILClone(all[0]);
        let _ = ILRemoveLastID(Some(folder));
        let inside: Vec<*const ITEMIDLIST> = all.iter().map(|i| ILFindLastID(*i) as _).collect();
        let done = SHOpenFolderAndSelectItems(folder, Some(&inside), 0);
        ILFree(Some(folder));
        done
    }
}

/// Puts files on the clipboard with everything that Explorer gives, so they can be pasted wherever files can.
unsafe fn copy(all: &[*mut ITEMIDLIST]) -> windows::core::Result<()> {
    unsafe {
        OleInitialize(None)?;
        let all: Vec<*const ITEMIDLIST> = all.iter().map(|i| *i as _).collect();
        let done = SHCreateShellItemArrayFromIDLists(&all)
            .and_then(|a| a.BindToHandler::<_, IDataObject>(None, &BHID_DataObject))
            .and_then(|d| {
                OleSetClipboard(&d)?;
                // It has to stay when this thread ends.
                OleFlushClipboard()
            });
        OleUninitialize();
        done
    }
}
