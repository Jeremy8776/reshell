//! Puts a new version of a package in the place of the old one, so that what the person has allowed, filled in, arranged and
//! switched on goes on: all of that is kept by the path of a skin.
//!
//! Invariants:
//! - Nothing that the person has changed is lost. The old files are kept in Reshell's own folder first, and the person is told
//!   before. What they have put there themselves, such as a theme, is not touched.
//! - All of it or nothing: when one file cannot be written, the others get back what was in them.
//! - Files are replaced one by one and the folder stays, because Windows gives no other name to one that is being watched.
//! - An update gives no permission. What a skin wants for the first time is asked as ever.
use super::install::{file_of, plain_name};
use super::record::{self, Installed};
use super::{Package, SKIN, last};
use crate::home;
use crate::own::save;
use crate::watch::plain;
use std::collections::HashSet;
use std::io::ErrorKind;
use std::path::{Path, PathBuf};

/// Where old versions with changes in them are kept, in Reshell's own folder.
pub const KEPT: &str = "replaced";
/// More copies of one version are no accident.
const MOST: usize = 99;

/// The version that is there, and what an update would do to it.
#[derive(Debug, PartialEq)]
pub struct Older {
    installed: Installed,
    /// The files that the person has changed and that the update replaces.
    pub changed: Vec<String>,
    /// Where the old files go when there are any of these.
    pub kept: PathBuf,
}

impl Older {
    pub fn folder(&self) -> &Path {
        &self.installed.folder
    }
    pub fn version(&self) -> &str {
        &self.installed.version
    }
}

/// The version of this package that is in `root` already. Of several, one that is switched on counts, or else the last.
pub fn older(p: &Package, root: &Path, own: &Path, on: &[PathBuf]) -> Result<Option<Older>, String> {
    let near = |i: &Installed| i.folder.parent().is_some_and(|r| plain(r) == plain(root));
    let mut all = record::read(own);
    all.retain(|i| near(i) && i.is(&p.pack, p.several) && i.folder.is_dir());
    let used = |i: &Installed| on.iter().any(|f| plain(f).starts_with(&format!("{}\\", plain(&i.folder))));
    let which = all.iter().rposition(used).or(all.len().checked_sub(1));
    let Some(installed) = which.map(|i| all.swap_remove(i)) else { return Ok(None) };
    let mut changed = vec![];
    for name in touched(p, &installed) {
        let Some(now) = there(&installed.folder.join(&name))? else { continue };
        let was = installed.files.iter().find(|f| f.0.to_lowercase() == name.to_lowercase());
        if was.map(|f| *f.1) != Some(home::mark_in(&now)) && p.files.get(&name) != Some(&now) {
            changed.push(name);
        }
    }
    let its = installed.folder.file_name().unwrap_or_default().to_string_lossy();
    let kept = room_for(own, &format!("{its} {}", installed.version))?;
    Ok(Some(Older { installed, changed, kept }))
}

/// Every file that an update writes or deletes. The files of skins come after what they need, and what goes comes last.
fn touched(p: &Package, old: &Installed) -> Vec<String> {
    let mut all: Vec<String> = p.files.keys().cloned().collect();
    all.sort_by_key(|f| last(f) == SKIN);
    // To Windows a name in other letters is the same file.
    let new: HashSet<String> = all.iter().map(|n| n.to_lowercase()).collect();
    all.extend(old.files.keys().filter(|n| !new.contains(&n.to_lowercase())).cloned());
    all
}

/// What is in the file, if there is one.
fn there(file: &Path) -> Result<Option<Vec<u8>>, String> {
    match std::fs::read(file) {
        Ok(b) => Ok(Some(b)),
        Err(e) if e.kind() == ErrorKind::NotFound => Ok(None),
        Err(e) => Err(format!("{} cannot be read: {e}", file.display())),
    }
}

/// A folder for old files that is not there yet, called after what they are, such as `dock 1.0`.
pub fn room_for(own: &Path, what: &str) -> Result<PathBuf, String> {
    let (place, name) = (own.join(KEPT), plain_name(what));
    let one = |i: usize| place.join(if i == 1 { name.clone() } else { format!("{name}-{i}") });
    let free = (1..=MOST).map(one).find(|f| !f.exists());
    free.ok_or(format!("There are too many old versions in {}. Delete some of them first.", place.display()))
}

/// Do what [`older`] has found. Gives the files of the skins.
pub fn update(p: &Package, old: &Older, own: &Path) -> Result<Vec<PathBuf>, String> {
    let folder = old.folder();
    let mut was = vec![];
    for name in touched(p, &old.installed) {
        let before = there(&folder.join(&name))?;
        was.push((name, before));
    }
    if !old.changed.is_empty() {
        keep(&old.kept, &was).map_err(|e| {
            let _ = std::fs::remove_dir_all(&old.kept);
            format!("Your changes cannot be kept in {}, so nothing was updated: {e}", old.kept.display())
        })?;
    }
    for (i, (name, before)) in was.iter().enumerate() {
        let new = p.files.get(name).map(Vec::as_slice);
        if new != before.as_deref()
            && let Err(e) = set(folder, name, new)
        {
            return Err(undone(folder, &was[..=i], &format!("{name} cannot be replaced: {e}")));
        }
    }
    if let Err(e) = record::add(own, Installed::new(folder, p.several, &p.pack, &p.files)) {
        return Err(undone(folder, &was, &e));
    }
    Ok(p.skins.iter().map(|s| file_of(folder, &s.folder)).collect())
}

fn keep(to: &Path, was: &[(String, Option<Vec<u8>>)]) -> std::io::Result<()> {
    for (name, bytes) in was {
        if let Some(bytes) = bytes {
            super::install::put(&to.join(name), bytes)?;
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
fn undone(folder: &Path, was: &[(String, Option<Vec<u8>>)], why: &str) -> String {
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
