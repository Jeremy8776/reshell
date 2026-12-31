//! Finds the skins and themes that came with Reshell and that the person has changed, and keeps them in Reshell's own folder
//! before a new version is written over them. That is the same folder in which `package/renew.rs` keeps the old skins of a package.
//!
//! Invariants:
//! - A skin is kept whole, also the files in it that nobody has changed. So it still works when it is copied back.
//! - All of it or nothing. When something cannot be kept, there is an error, and the installer replaces nothing.
//! - Nothing in the folder of the program is written.
use super::shipped::{Shipped, group, last};
use super::{GO_ON, names, replaced};
use crate::{package, swap};
use std::collections::{BTreeMap, BTreeSet};
use std::io::ErrorKind;
use std::path::{Path, PathBuf};

/// One skin or theme that was kept.
#[derive(Debug, PartialEq)]
pub struct Kept {
    /// Such as `skins/dock`.
    pub what: String,
    pub at: PathBuf,
}

/// What is in the files of each group, by the names of the files.
pub type Groups = BTreeMap<String, BTreeMap<String, Vec<u8>>>;

/// What is in the file, if there is one.
pub fn there(file: &Path) -> Result<Option<Vec<u8>>, String> {
    match std::fs::read(file) {
        Ok(b) => Ok(Some(b)),
        Err(e) if matches!(e.kind(), ErrorKind::NotFound | ErrorKind::NotADirectory) => Ok(None),
        Err(e) => Err(format!("{} cannot be read: {e}", file.display())),
    }
}

/// The files that `new` is about to replace and that somebody has changed, or put there themselves. Without a list of what
/// was there before, everything counts that is not as in the new one.
pub fn changed(folder: &Path, old: Option<&Shipped>, new: &Shipped) -> Result<Vec<String>, String> {
    let mut out = vec![];
    for name in new.files.keys() {
        let Some(now) = there(&folder.join(name))? else { continue };
        if !new.is(name, &now) && !old.is_some_and(|o| o.is(name, &now)) {
            out.push(name.clone());
        }
    }
    Ok(out)
}

/// All files of the skins and themes that these belong to, as they are now.
pub fn whole(folder: &Path, changed: &[String], lists: &[&Shipped]) -> Result<Groups, String> {
    let groups: BTreeSet<&str> = changed.iter().map(|c| group(c)).collect();
    let mut out = Groups::new();
    for name in lists.iter().flat_map(|l| l.files.keys()).filter(|n| groups.contains(group(n))) {
        if let Some(bytes) = there(&folder.join(name))? {
            out.entry(group(name).into()).or_default().insert(name.clone(), bytes);
        }
    }
    Ok(out)
}

/// Put each of them into a folder of its own.
pub fn put_away(groups: &Groups, version: &str, own: &Path) -> Result<Vec<Kept>, String> {
    let mut kept: Vec<Kept> = vec![];
    for (what, files) in groups {
        let done = one(what, files, version, own);
        match done {
            Ok(at) => kept.push(Kept { what: what.clone(), at }),
            Err(e) => {
                // They are the new ones from a moment ago.
                kept.iter().for_each(|k| _ = std::fs::remove_dir_all(&k.at));
                return Err(format!("Your changes cannot be kept in {}: {e}", replaced(own).display()));
            }
        }
    }
    Ok(kept)
}

fn one(what: &str, files: &BTreeMap<String, Vec<u8>>, version: &str, own: &Path) -> Result<PathBuf, String> {
    let kind = if what.starts_with("themes/") { "theme " } else { "" };
    let at =
        swap::free(&own.join(swap::KEPT), &package::plain_name(&format!("{kind}{} {version}", last(what))))?;
    for (name, bytes) in files {
        let inside = name.strip_prefix(what).unwrap_or(name).trim_start_matches('/');
        if let Err(e) = swap::new(&at.join(inside), bytes) {
            let _ = std::fs::remove_dir_all(&at);
            return Err(e.to_string());
        }
    }
    Ok(at)
}

/// Keep what `new` is about to replace.
pub fn keep(folder: &Path, old: Option<&Shipped>, new: &Shipped, own: &Path) -> Result<Vec<Kept>, String> {
    let changed = changed(folder, old, new)?;
    let lists: Vec<&Shipped> = old.into_iter().chain([new]).collect();
    put_away(&whole(folder, &changed, &lists)?, old.map_or("old", |o| &o.version), own)
}

/// For the person. Nothing when there was nothing.
pub fn told(kept: &[Kept], own: &Path) -> String {
    if kept.is_empty() {
        return String::new();
    }
    format!(
        "You had changed skins or themes that come with Reshell, and the new version replaces them: {}.\n\nYour old files are in {}\n\n{GO_ON}",
        names(kept.iter().map(|k| &k.what[..])),
        replaced(own).display()
    )
}

#[cfg(test)]
mod tests {
    use super::super::tests::Place;
    use super::*;

    const DOCK: &str = "skins/dock/skin.toml";
    const RUN: &str = "skins/dock/run.luau";
    const ICE: &str = "skins/start/themes/ice/theme.toml";
    const PAPER: &str = "themes/paper/theme.toml";

    #[test]
    fn only_what_the_person_has_changed_is_kept_and_it_is_whole() {
        let p = Place::new();
        let old = p.ship("0.3.0", &[(DOCK, "1"), (RUN, "1"), (ICE, "1"), (PAPER, "1")]);
        let new = Place::new().ship("0.4.0", &[(DOCK, "2"), (RUN, "2"), (ICE, "2"), (PAPER, "2")]);
        assert_eq!(keep(&p.app(), Some(&old), &new, &p.own()), Ok(vec![]));
        assert!(!p.own().exists(), "nothing was changed, so nothing is kept");
        p.put("app/skins/dock/skin.toml", "mine");
        p.put("app/skins/dock/themes/mine/theme.toml", "it is not replaced");
        p.put("app/themes/paper/theme.toml", "mine");
        p.put("app/skins/dock-mine/skin.toml", "it is not replaced");
        let kept = keep(&p.app(), Some(&old), &new, &p.own()).unwrap();
        let of = |what: &str, at: &str| Kept { what: what.into(), at: p.own().join("replaced").join(at) };
        assert_eq!(kept, [of("skins/dock", "dock-0-3-0"), of("themes/paper", "theme-paper-0-3-0")]);
        assert_eq!(p.text("own/replaced/dock-0-3-0/skin.toml").as_deref(), Some("mine"));
        assert_eq!(p.text("own/replaced/dock-0-3-0/run.luau").as_deref(), Some("1"));
        assert!(!p.own().join("replaced/dock-0-3-0/themes").exists());
        assert_eq!(p.text("app/skins/dock/skin.toml").as_deref(), Some("mine"), "the installer replaces it");
        assert!(told(&kept, &p.own()).contains(": dock, paper."));
        // Once more gives another folder, and nothing is written over.
        assert_eq!(keep(&p.app(), Some(&old), &new, &p.own()).unwrap()[0], of("skins/dock", "dock-0-3-0-2"));
    }

    #[test]
    fn a_file_of_the_person_where_the_new_version_has_one_is_kept() {
        let p = Place::new();
        let old = p.ship("0.3.0", &[(DOCK, "1")]);
        let new = Place::new().ship("0.4.0", &[(DOCK, "2"), (RUN, "2")]);
        p.put("app/skins/dock/run.luau", "mine");
        assert_eq!(keep(&p.app(), Some(&old), &new, &p.own()).unwrap().len(), 1);
        assert_eq!(p.text("own/replaced/dock-0-3-0/run.luau").as_deref(), Some("mine"));
        // A file that nobody can tell anything about is no reason to stop: it is just not there any more.
        std::fs::remove_file(p.app().join(DOCK)).unwrap();
        assert_eq!(changed(&p.app(), Some(&old), &new).unwrap(), [RUN]);
    }

    #[test]
    fn without_a_list_everything_that_differs_is_kept() {
        let p = Place::new();
        p.put("app/skins/dock/skin.toml", "of 0.2.1, or changed. Nobody knows");
        p.put("app/themes/paper/theme.toml", "2");
        let new = Place::new().ship("0.4.0", &[(DOCK, "2"), (PAPER, "2")]);
        let kept = keep(&p.app(), None, &new, &p.own()).unwrap();
        assert_eq!(kept.len(), 1);
        assert!(kept[0].at.ends_with("dock-old"));
        // A folder that is empty is a new installation.
        assert_eq!(keep(&p.0.join("new"), None, &new, &p.own()), Ok(vec![]));
    }

    #[test]
    fn when_one_cannot_be_kept_none_is() {
        let p = Place::new();
        let old = p.ship("0.3.0", &[(DOCK, "1"), (PAPER, "1")]);
        p.put("app/skins/dock/skin.toml", "mine");
        p.put("app/themes/paper/theme.toml", "mine");
        // Where the folder would have to be there is a file.
        p.put("own/replaced", "");
        let new = Place::new().ship("0.4.0", &[(DOCK, "2"), (PAPER, "2")]);
        let said = keep(&p.app(), Some(&old), &new, &p.own()).unwrap_err();
        assert!(said.contains("cannot be kept"), "{said}");
    }
}
