//! Puts a new version of a package in the place of the old one, so that what the person has allowed, filled in, arranged and
//! switched on goes on: all of that is kept by the path of a skin.
//!
//! Invariants:
//! - Nothing that the person has changed is lost. The old files are kept in Reshell's own folder first, and the person is told
//!   before. What they have put there themselves, such as a theme, is not touched.
//! - All of it or nothing, see `swap.rs`.
//! - An update gives no permission. What a skin wants for the first time is asked as ever.
use super::install::{file_of, plain_name};
use super::record::{self, Installed};
use super::{Package, SKIN, last};
use crate::home;
use crate::swap::{self, KEPT, there};
use crate::watch::plain;
use std::collections::HashSet;
use std::path::{Path, PathBuf};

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
    let kept = free(&own.join(KEPT), &installed)?;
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

fn free(place: &Path, old: &Installed) -> Result<PathBuf, String> {
    let folder = old.folder.file_name().unwrap_or_default().to_string_lossy();
    swap::free(place, &plain_name(&format!("{folder} {}", old.version)))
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
        swap::keep(&old.kept, &was)?;
    }
    swap::swap(folder, &was, &|name| p.files.get(name).cloned())?;
    if let Err(e) = record::add(own, Installed::new(folder, p.several, &p.pack, &p.files)) {
        return Err(swap::undone(folder, &was, &e));
    }
    Ok(p.skins.iter().map(|s| file_of(folder, &s.folder)).collect())
}
