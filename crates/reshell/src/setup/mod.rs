//! What happens around Reshell and not in it: a new version takes the place of an old one, and Reshell goes from a
//! computer. The installer (`packaging/reshell.iss`) uses the same as a person with the ZIP file, so nothing of it is told twice.
//!
//! `shipped.rs` knows which files came with Reshell, `changed.rs` keeps those that the person has changed, `memory.rs` does so
//! for whoever updates with the ZIP file, `end.rs` lets a running Reshell end, and `remove.rs` takes everything back.
//!
//! Invariants:
//! - Nothing that the person has changed or made is lost, whichever way a new version comes.
//! - Without a list of what came with it, which only a package has, a Reshell does none of this. So one that was just built
//!   keeps its hands off the folder of the project.
mod changed;
mod end;
mod memory;
mod remove;
mod shipped;

pub use remove::remove;

use crate::{home, package, takeover};
use std::path::{Path, PathBuf};

/// The folder of this program.
fn here() -> Option<PathBuf> {
    std::env::current_exe().ok()?.parent().map(Path::to_path_buf)
}

/// When Reshell starts. The text is for the person: a new version has replaced something of theirs.
pub fn begin() -> Option<String> {
    let folder = here()?;
    let own = home::folder();
    let told = memory::arrived(&folder, &own);
    // Two megabytes are read for it, and nothing waits for that.
    let _ = std::thread::Builder::new().name("shipped".into()).spawn(move || memory::remember(&folder, &own));
    told
}

/// When it ends. Not when Windows does: then there is no time, and the next start does the same.
pub fn finish() {
    if let Some(folder) = here().filter(|_| !takeover::session_is_over()) {
        memory::remember(&folder, &home::folder());
    }
}

/// The installer is about to put this version into the folder. A running Reshell ends first, in the ordinary way, and what the
/// person has changed is kept. Nothing in the folder is written. Says what was kept, or nothing.
pub fn before_update(folder: &Path) -> Result<String, String> {
    if let Some(r) = end::running() {
        r.end()?;
    }
    end::all_gone(&folder.join(PROGRAM))?;
    let new = here().and_then(|f| shipped::read(&f)).ok_or(format!("{} is missing", shipped::NAME))?;
    let own = home::folder();
    let kept = changed::keep(folder, shipped::read(folder).as_ref(), &new, &own)?;
    // It is kept for good now, so the first start of the new version has nothing to say about it.
    memory::forget(folder, &own);
    Ok(changed::told(&kept, &own))
}

const PROGRAM: &str = "reshell.exe";

/// The folders with old files, one for each time.
fn replaced(own: &Path) -> PathBuf {
    own.join(package::KEPT)
}

/// What to do with them. The page and the installer say the same.
const GO_ON: &str = "To go on with one, copy its folder into the folder \"skins\" (or \"themes\") under a name of your own, and switch it \
                     on in the control panel.";

/// Such as `dock, paper`.
fn names<'a>(all: impl Iterator<Item = &'a str>) -> String {
    all.map(|g| shipped::last(g)).collect::<Vec<_>>().join(", ")
}

/// Something that only tests need: folders with files in them, gone at the end.
#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicU32, Ordering};

    use shipped::Shipped;

    pub struct Place(pub PathBuf);
    impl Drop for Place {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.0);
        }
    }
    impl Place {
        pub fn new() -> Place {
            static NEXT: AtomicU32 = AtomicU32::new(0);
            let one = NEXT.fetch_add(1, Ordering::Relaxed);
            let p = std::env::temp_dir().join(format!("reshell-setup-{}-{one}", std::process::id()));
            let _ = std::fs::remove_dir_all(&p);
            std::fs::create_dir_all(&p).unwrap();
            Place(p)
        }
        pub fn put(&self, name: &str, text: &str) {
            let f = self.0.join(name);
            std::fs::create_dir_all(f.parent().unwrap()).unwrap();
            std::fs::write(f, text).unwrap();
        }
        pub fn text(&self, name: &str) -> Option<String> {
            std::fs::read_to_string(self.0.join(name)).ok()
        }
        pub fn app(&self) -> PathBuf {
            self.0.join("app")
        }
        pub fn own(&self) -> PathBuf {
            self.0.join("own")
        }
        /// As a package brings them, by the ZIP file or the installer: they are written over what is there.
        pub fn ship(&self, version: &str, files: &[(&str, &str)]) -> Shipped {
            files.iter().for_each(|(name, text)| self.put(&format!("app/{name}"), text));
            let list = list(version, files);
            self.put("app/shipped.txt", &list);
            shipped::parse(&list).unwrap()
        }
    }

    /// As `tools/make-release.py` writes it.
    pub fn list(version: &str, files: &[(&str, &str)]) -> String {
        let line = |(n, t): &(&str, &str)| format!("{:016x} {n}\n", home::mark_in(t.as_bytes()));
        format!("# What came with it.\nversion {version}\n{}", files.iter().map(line).collect::<String>())
    }
}
