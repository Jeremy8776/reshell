//! The folder with the program's own files, and what follows from it: copies of Reshell with different folders can run
//! side by side. Whatever Windows knows by a name that only one of them can have carries the mark of its folder. Only
//! the taskbar belongs to one of all (`crates/taskbar/src/keeper.rs`).
//!
//! The usual folder has no mark, so an older version is still found.
use std::path::{Path, PathBuf};
use std::sync::OnceLock;

/// Moves the folder. For trying things out beside a real setup.
pub const VARIABLE: &str = "RESHELL_HOME";

fn set(name: &str) -> Option<PathBuf> {
    std::env::var_os(name).filter(|v| !v.is_empty()).map(PathBuf::from)
}
fn usual() -> PathBuf {
    set("LOCALAPPDATA").unwrap_or_else(std::env::temp_dir).join("Reshell")
}

/// Where the program keeps its own files. Looked up once, because the current folder changes later.
pub fn folder() -> PathBuf {
    static HERE: OnceLock<PathBuf> = OnceLock::new();
    let find = || set(VARIABLE).and_then(|p| std::path::absolute(p).ok()).unwrap_or_else(usual);
    HERE.get_or_init(find).clone()
}

/// Whether this is a copy beside a real setup.
pub fn trying_out() -> bool {
    set(VARIABLE).is_some()
}

/// Something that only this folder has. Nothing for the usual one.
pub fn mark() -> &'static str {
    static MARK: OnceLock<String> = OnceLock::new();
    MARK.get_or_init(|| {
        // The same folder has to have the same mark on the first start.
        let _ = std::fs::create_dir_all(folder());
        mark_of(&folder(), &usual())
    })
}

fn mark_of(folder: &Path, usual: &Path) -> String {
    // However it is written: with other letters, a short name or a link on the way.
    let real = |p: &Path| crate::watch::plain(&std::fs::canonicalize(p).unwrap_or(p.into()));
    let (folder, usual) = (real(folder), real(usual));
    if folder == usual {
        return String::new();
    }
    format!(".{:016x}", mark_in(folder.as_bytes()))
}

/// Tells one content from another, and is the same in every version of Reshell. It is no proof against somebody who wants two to
/// have the same.
pub fn mark_in(bytes: &[u8]) -> u64 {
    // FNV-1a, because the one of the standard library can change with another version of Rust.
    bytes.iter().fold(0xcbf2_9ce4_8422_2325_u64, |h, b| (h ^ *b as u64).wrapping_mul(0x100_0000_01b3))
}

/// A name for Windows that no copy with another folder has.
pub fn own(name: &str) -> String {
    format!("Reshell.{name}{}", mark())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_folder_has_a_mark_of_its_own() {
        let (a, b, usual) = (Path::new(r"C:\try\One"), Path::new(r"C:\try\two"), Path::new(r"C:\Reshell"));
        let mark = |p: &Path| mark_of(p, usual);
        assert_eq!(mark(usual), "");
        assert_eq!(mark(Path::new("c:/reshell")), "");
        assert_eq!(mark(a), mark(Path::new("c:/TRY/one")));
        assert!(mark(a) != mark(b) && mark(a).len() == 17);
    }
}
