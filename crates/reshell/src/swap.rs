//! Replaces several files in a folder of the person, so that all of them are new or none is, and what was in them is kept.
//! A new version of a package and a new base of a skin go this way.
//!
//! Invariants:
//! - Nothing is written before everything that was there has been read, and kept when somebody may want it back.
//! - When one file cannot be written, the others get back what was in them.
//! - Files are replaced one by one and the folder stays, because Windows gives no other name to one that is being watched.
use crate::own::save;
use std::io::ErrorKind;
use std::path::{Path, PathBuf};

/// Where old files with work of the person in them are kept, in Reshell's own folder.
pub const KEPT: &str = "replaced";
/// More copies under one name are no accident.
const MOST: usize = 99;

/// Files by their name, with `/` between folders, and what is in them. Nothing: there is no such file.
pub type Files = Vec<(String, Option<Vec<u8>>)>;

/// What is in the file, if there is one.
pub fn there(file: &Path) -> Result<Option<Vec<u8>>, String> {
    match std::fs::read(file) {
        Ok(b) => Ok(Some(b)),
        Err(e) if e.kind() == ErrorKind::NotFound => Ok(None),
        Err(e) => Err(format!("{} cannot be read: {e}", file.display())),
    }
}

/// A folder that is not there yet. `name` is one of plain letters.
pub fn free(place: &Path, name: &str) -> Result<PathBuf, String> {
    let one = |i: usize| place.join(if i == 1 { name.to_string() } else { format!("{name}-{i}") });
    let free = (1..=MOST).map(one).find(|f| !f.exists());
    free.ok_or(format!("There are too many old versions in {}. Delete some of them first.", place.display()))
}

/// All of these to a folder of their own. When that cannot be done, nothing is left of it.
pub fn keep(to: &Path, was: &Files) -> Result<(), String> {
    let mut all = was.iter().filter_map(|(name, bytes)| Some((name, bytes.as_ref()?)));
    let done = all.try_for_each(|(name, bytes)| new(&to.join(name), bytes));
    done.map_err(|e| {
        let _ = std::fs::remove_dir_all(to);
        format!("Your changes cannot be kept in {}, so nothing was updated: {e}", to.display())
    })
}

/// A file that is not there yet, with the folders that it needs.
pub fn new(file: &Path, bytes: &[u8]) -> std::io::Result<()> {
    use std::io::Write;
    if let Some(folder) = file.parent() {
        std::fs::create_dir_all(folder)?;
    }
    let mut f = std::fs::File::create_new(file)?;
    f.write_all(bytes)?;
    f.sync_all()
}

/// Put this into each of the files, in their order. `was` is what is in them. In the way of a fault all of them stay as they were.
pub fn swap(folder: &Path, was: &Files, new: &dyn Fn(&str) -> Option<Vec<u8>>) -> Result<(), String> {
    for (i, (name, before)) in was.iter().enumerate() {
        let new = new(name);
        if new != *before
            && let Err(e) = set(folder, name, new.as_deref())
        {
            return Err(undone(folder, &was[..=i], &format!("{name} cannot be replaced: {e}")));
        }
    }
    Ok(())
}

/// Put this into the file, or take the file away, with its folder when nothing else is in there.
fn set(folder: &Path, name: &str, bytes: Option<&[u8]>) -> std::io::Result<()> {
    let file = folder.join(name);
    let Some(bytes) = bytes else {
        match std::fs::remove_file(&file) {
            Err(e) if e.kind() != ErrorKind::NotFound => return Err(e),
            _ => {}
        }
        let inside = file.ancestors().skip(1).take_while(|f| *f != folder);
        // Fails when there is still something in it, and then it stays.
        inside.take_while(|f| std::fs::remove_dir(f).is_ok()).for_each(drop);
        return Ok(());
    };
    std::fs::create_dir_all(file.parent().unwrap_or(folder))?;
    save::put(&file, bytes)
}

/// The files get back what was in them. Says how that went.
pub fn undone(folder: &Path, was: &[(String, Option<Vec<u8>>)], why: &str) -> String {
    let mut lost = vec![];
    for (name, before) in was {
        let file = folder.join(name);
        if there(&file).ok().as_ref() != Some(before) && set(folder, name, before.as_deref()).is_err() {
            lost.push(&name[..]);
        }
    }
    if lost.is_empty() {
        format!("The update did not work, so the old version is there as before. {why}")
    } else {
        format!("The update did not work, and these files could not be put back: {}. {why}", lost.join(", "))
    }
}
