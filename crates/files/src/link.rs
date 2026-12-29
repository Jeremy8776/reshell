//! Makes a shortcut to a file, beside it, with the name that Explorer would give it.
//!
//! Invariant: nothing is written over. The name is taken with an empty file of ours first, and only that one is filled.
use crate::undo::Step;
use crate::{Named, Place, Problem, Tried, find_all, name_of};
use reshell_sources::Stamp;
use std::fs::{File, OpenOptions};
use std::io::ErrorKind;
use std::path::{Path, PathBuf};
use windows::Win32::System::Com::{CLSCTX_INPROC_SERVER, CoCreateInstance, IPersistFile};
use windows::Win32::UI::Shell::{IShellLinkW, ShellLink};
use windows::core::{HSTRING, Interface};

/// Names that are tried before giving up.
const MOST_TRIES: usize = 1000;

pub(crate) fn link(at: &Place, what: &[Named], steps: &mut Vec<Step>) -> Tried {
    let found = find_all(at, what)?;
    for p in found.paths.iter() {
        let of = name_of(p);
        let (_, now) = free(p.parent().unwrap_or(p), &|n| format!("{of} - Shortcut{n}.lnk"))?;
        if let Err(e) = write(p, &now) {
            // It is the empty one from a moment ago.
            let _ = std::fs::remove_file(&now);
            return Err(Problem::Other(format!(
                "Windows made no shortcut to \"{}\": {}",
                name_of(p),
                e.message()
            )));
        }
        let stamp = Stamp::of(&now).map_err(|e| Problem::Other(e.to_string()))?;
        steps.push(Step::Made { now, stamp });
    }
    Ok(())
}

/// An empty file with the first name that nobody has. `name` gets nothing, then " (2)" and so on.
pub(crate) fn free(folder: &Path, name: &dyn Fn(&str) -> String) -> Result<(File, PathBuf), Problem> {
    for n in 1..=MOST_TRIES {
        let number = if n == 1 { String::new() } else { format!(" ({n})") };
        let p = folder.join(name(&number));
        match OpenOptions::new().write(true).create_new(true).open(&p) {
            Ok(f) => return Ok((f, p)),
            Err(e) if e.kind() == ErrorKind::AlreadyExists => {}
            Err(e) => return Err(Problem::Other(format!("Windows lets nobody write in this folder: {e}"))),
        }
    }
    Err(Problem::Taken(name("")))
}

fn write(to: &Path, link: &Path) -> windows::core::Result<()> {
    unsafe {
        let made: IShellLinkW = CoCreateInstance(&ShellLink, None, CLSCTX_INPROC_SERVER)?;
        made.SetPath(&HSTRING::from(to))?;
        if let Some(folder) = to.parent().filter(|_| !to.is_dir()) {
            made.SetWorkingDirectory(&HSTRING::from(folder))?;
        }
        made.cast::<IPersistFile>()?.Save(&HSTRING::from(link), true)
    }
}
