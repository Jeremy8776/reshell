//! Windows' own window with the properties of files, for one or for several together.
use std::path::PathBuf;
use windows::Win32::System::Com::IDataObject;
use windows::Win32::UI::Shell::Common::ITEMIDLIST;
use windows::Win32::UI::Shell::*;
use windows::core::{HSTRING, PCWSTR, Result};

pub fn show(files: &[PathBuf]) -> Result<()> {
    unsafe {
        if let [one] = files {
            let name = HSTRING::from(one.as_path());
            return SHObjectProperties(None, SHOP_FILEPATH, &name, PCWSTR::null()).ok();
        }
        let all: Vec<*mut ITEMIDLIST> = files
            .iter()
            .map(|f| ILCreateFromPathW(&HSTRING::from(f.as_path())))
            .filter(|i| !i.is_null())
            .collect();
        let list: Vec<*const ITEMIDLIST> = all.iter().map(|i| *i as _).collect();
        let done = SHCreateShellItemArrayFromIDLists(&list)
            .and_then(|a| a.BindToHandler::<_, IDataObject>(None, &BHID_DataObject))
            .and_then(|d| SHMultiFileProperties(&d, 0));
        all.iter().for_each(|i| ILFree(Some(*i)));
        done
    }
}
