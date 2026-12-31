//! For whoever updates with the ZIP file: its files are written over the old ones before anything of the new version runs. So
//! Reshell remembers what the person has changed in the skins and themes that came with it, in its own folder, while that is
//! still there: at each start and each end. The first start of a new version finds what was replaced and keeps it for good.
//!
//! Known limit: what somebody changes after Reshell has ended, and replaces before it starts again, is not remembered.
//!
//! Invariants:
//! - Each folder with a program has a memory of its own, because several copies can share the settings.
//! - A memory is whole: its list is written last. Without one it counts as none.
//! - What belongs to another version than the one that is there now is never written over. It is only taken away when it is kept.
use super::changed::{self, Groups, there};
use super::shipped::{self, Shipped};
use crate::home;
use crate::package;
use crate::watch::plain;
use std::path::{Path, PathBuf};
use std::sync::Mutex;

/// In Reshell's own folder.
const PLACE: &str = "changed";

/// The start remembers on a thread of its own, and may not be done when the end does it.
static ONE: Mutex<()> = Mutex::new(());

fn place(folder: &Path, own: &Path) -> PathBuf {
    let real = std::fs::canonicalize(folder).unwrap_or(folder.into());
    own.join(PLACE).join(format!("{:016x}", home::mark_in(plain(&real).as_bytes())))
}

pub fn remember(folder: &Path, own: &Path) {
    let _one = ONE.lock().unwrap_or_else(|e| e.into_inner());
    if let Err(e) = try_to(folder, own) {
        eprintln!("What you have changed in the skins of Reshell cannot be remembered: {e}");
    }
}

fn try_to(folder: &Path, own: &Path) -> Result<(), String> {
    let Some(list) = shipped::read(folder) else { return Ok(()) };
    let place = place(folder, own);
    let was = shipped::read(&place);
    if was.is_some_and(|w| w != list) {
        // A new version was put here while the old one ran. Its first start looks after it.
        return Ok(());
    }
    let changed = changed::changed(folder, None, &list)?;
    let groups = changed::whole(folder, &changed, &[&list])?;
    if groups == remembered(&place, &list)? {
        return Ok(());
    }
    forget(folder, own);
    if groups.is_empty() {
        return Ok(());
    }
    let put = |name: &str, bytes: &[u8]| package::put(&place.join(name), bytes).map_err(|e| e.to_string());
    groups.values().flatten().try_for_each(|(name, bytes)| put(name, bytes))?;
    put(shipped::NAME, &std::fs::read(folder.join(shipped::NAME)).map_err(|e| e.to_string())?)
}

/// What is in the memory of this list.
fn remembered(place: &Path, list: &Shipped) -> Result<Groups, String> {
    let all: Vec<String> =
        if place.join(shipped::NAME).is_file() { list.files.keys().cloned().collect() } else { vec![] };
    changed::whole(place, &all, &[list])
}

/// It is kept elsewhere, or there is nothing to remember.
pub fn forget(folder: &Path, own: &Path) {
    let place = place(folder, own);
    // The list goes first, so that half a memory is none.
    let _ = std::fs::remove_file(place.join(shipped::NAME));
    let _ = std::fs::remove_dir_all(&place);
    // Fails when another copy has a memory as well.
    let _ = std::fs::remove_dir(own.join(PLACE));
}

/// If another version has come since, and has replaced something: keep it, and say so.
pub fn arrived(folder: &Path, own: &Path) -> Option<String> {
    let place = place(folder, own);
    let was = shipped::read(&place)?;
    if shipped::read(folder)? == was {
        return None;
    }
    let done = || {
        let mut groups = remembered(&place, &was)?;
        let mut lost = vec![];
        for (name, bytes) in groups.values().flatten() {
            // What came with the old version is in the memory too, only to make the skin whole.
            if !was.is(name, bytes) && there(&folder.join(name))?.as_ref() != Some(bytes) {
                lost.push(shipped::group(name).to_string());
            }
        }
        groups.retain(|g, _| lost.contains(g));
        changed::put_away(&groups, &was.version, own)
    };
    match done() {
        Ok(kept) => {
            forget(folder, own);
            Some(changed::told(&kept, own)).filter(|t| !t.is_empty())
        }
        // The memory stays, and the next start tries again.
        Err(e) => {
            eprintln!("{e}");
            None
        }
    }
}

#[cfg(test)]
mod tests {
    use super::super::tests::Place;
    use super::*;

    const DOCK: &str = "skins/dock/skin.toml";
    const RUN: &str = "skins/dock/run.luau";
    const PAPER: &str = "themes/paper/theme.toml";

    impl Place {
        fn remember(&self) {
            remember(&self.app(), &self.own());
        }
        fn arrived(&self) -> Option<String> {
            arrived(&self.app(), &self.own())
        }
    }

    #[test]
    fn a_zip_file_over_the_old_version_loses_nothing() {
        let p = Place::new();
        p.ship("0.3.0", &[(DOCK, "1"), (RUN, "1"), (PAPER, "1")]);
        p.remember();
        assert!(!p.own().exists(), "nothing was changed, so there is nothing to remember");
        p.put("app/skins/dock/skin.toml", "mine");
        p.remember();
        assert_eq!(p.arrived(), None, "it is still the same version");
        p.put("app/skins/dock/skin.toml", "mine, and better");
        p.remember();
        p.ship("0.4.0", &[(DOCK, "2"), (RUN, "2"), (PAPER, "2")]);
        // The old program was still running, and ends only now.
        p.remember();
        let said = p.arrived().unwrap();
        assert!(said.contains("replaces them: dock."), "{said}");
        assert_eq!(p.text("own/replaced/dock-0-3-0/skin.toml").as_deref(), Some("mine, and better"));
        assert_eq!(p.text("own/replaced/dock-0-3-0/run.luau").as_deref(), Some("1"));
        assert_eq!(p.arrived(), None, "it is said once");
        assert!(!p.own().join("changed").exists());
    }

    #[test]
    fn what_the_person_has_put_back_is_not_lost_and_not_kept() {
        let p = Place::new();
        p.ship("0.3.0", &[(DOCK, "1"), (RUN, "1")]);
        p.put("app/skins/dock/skin.toml", "mine");
        p.remember();
        p.ship("0.4.0", &[(DOCK, "2"), (RUN, "2")]);
        p.put("app/skins/dock/skin.toml", "mine");
        assert_eq!(p.arrived(), None);
        assert!(!p.own().join("replaced").exists() && !p.own().join("changed").exists());
        // It is a change to the new version now.
        p.remember();
        assert!(p.own().join("changed").exists());
    }

    #[test]
    fn a_change_that_is_taken_back_is_forgotten() {
        let p = Place::new();
        p.ship("0.3.0", &[(DOCK, "1")]);
        p.put("app/skins/dock/skin.toml", "mine");
        p.remember();
        p.put("app/skins/dock/skin.toml", "1");
        p.remember();
        p.ship("0.4.0", &[(DOCK, "2")]);
        assert_eq!(p.arrived(), None);
    }

    #[test]
    fn a_program_without_a_list_touches_nothing() {
        let p = Place::new();
        p.put("app/skins/dock/skin.toml", "mine");
        p.remember();
        assert_eq!(p.arrived(), None);
        assert!(!p.own().exists());
    }

    #[test]
    fn half_a_memory_is_none() {
        let p = Place::new();
        p.ship("0.3.0", &[(DOCK, "1")]);
        p.put("app/skins/dock/skin.toml", "mine");
        p.remember();
        let list = place(&p.app(), &p.own()).join(shipped::NAME);
        std::fs::remove_file(&list).unwrap();
        p.remember();
        assert!(list.is_file(), "it is made anew");
    }
}
