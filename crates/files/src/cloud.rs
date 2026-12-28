//! Files of OneDrive and others that are only online. Copying one downloads it, and so does moving it away.
use std::os::windows::fs::MetadataExt;
use std::path::Path;
use windows::Win32::Storage::CloudFilters::*;
use windows::Win32::Storage::FileSystem::*;
use windows::core::HSTRING;

/// To look at more takes longer than anybody waits.
// shortcut: in a folder with more entries, one that is only online can be missed, and nobody is told before the
// download. Look on another thread with a window of its own when that turns out to happen.
const MOST: usize = 100_000;

fn away(attributes: u32) -> bool {
    let all = FILE_ATTRIBUTE_RECALL_ON_DATA_ACCESS | FILE_ATTRIBUTE_RECALL_ON_OPEN | FILE_ATTRIBUTE_OFFLINE;
    attributes & all.0 != 0
}

/// Whether this is only online, or anything in it. Nothing is opened or downloaded for that.
pub(crate) fn online(p: &Path) -> bool {
    let Ok(first) = p.symlink_metadata() else { return false };
    if away(first.file_attributes()) {
        return true;
    }
    let mut left = MOST;
    let mut folders = vec![];
    if first.is_dir() {
        folders.push(p.to_path_buf());
    }
    while let Some(f) = folders.pop() {
        let Ok(all) = f.read_dir() else { continue };
        for e in all.flatten() {
            left -= 1;
            if left == 0 {
                return false;
            }
            // From the list of the folder itself. A link counts as what it is.
            let Ok(m) = e.metadata() else { continue };
            if away(m.file_attributes()) {
                return true;
            }
            if m.is_dir() {
                folders.push(e.path());
            }
        }
    }
    false
}

/// The number of the folder that is kept the same online, for something in it.
fn root(p: &Path) -> Option<i64> {
    let mut i = CF_SYNC_ROOT_BASIC_INFO::default();
    let size = size_of_val(&i) as u32;
    let p = HSTRING::from(p);
    unsafe { CfGetSyncRootInfoByPath(&p, CF_SYNC_ROOT_INFO_BASIC, &raw mut i as _, size, None).ok()? };
    Some(i.SyncRootFileId)
}

/// Whether it stays online when it moves into this folder.
pub(crate) fn stays(p: &Path, to: &Path) -> bool {
    crate::bin::disk(p) == crate::bin::disk(to) && root(p).is_some_and(|r| root(to) == Some(r))
}
