//! The small files that Reshell keeps for itself, such as its settings. They are written in one step, so none is ever
//! half there. One with a mistake in it was changed by hand or by another version: before Reshell writes over it,
//! it is kept beside the new one with `.broken` after its name.
//!
//! Invariant: a file that is there and cannot be read, such as while another program holds it, never counts as an empty one. What
//! was in it is not known, so it is kept in the same way before anything is written over it, and while it still cannot be read
//! nothing is.
use std::collections::BTreeSet;
use std::io::ErrorKind;
use std::path::{Path, PathBuf};
use std::sync::Mutex;

/// Those that Reshell goes on without, because they could not be read.
static UNREAD: Mutex<BTreeSet<PathBuf>> = Mutex::new(BTreeSet::new());

fn unread(change: impl FnOnce(&mut BTreeSet<PathBuf>) -> bool) -> bool {
    change(&mut UNREAD.lock().unwrap_or_else(|e| e.into_inner()))
}

fn bytes(file: &Path) -> Result<Option<Vec<u8>>, String> {
    match std::fs::read(file) {
        Ok(b) => Ok(Some(b)),
        Err(e) if e.kind() == ErrorKind::NotFound => Ok(None),
        Err(e) => Err(format!("{} cannot be read: {e}", file.display())),
    }
}

/// What is in this file, for whoever is about to change it. Nothing when there is none.
pub fn try_read(folder: &Path, name: &str) -> Result<String, String> {
    Ok(String::from_utf8_lossy(&bytes(&folder.join(name))?.unwrap_or_default()).into_owned())
}

/// The same for whoever has to go on without it. The next [`write`] keeps what could not be read.
pub fn read(folder: &Path, name: &str) -> String {
    let text = try_read(folder, name);
    let file = folder.join(name);
    match text {
        Ok(t) => {
            unread(|u| u.remove(&file));
            t
        }
        Err(e) => {
            eprintln!("{e}");
            unread(|u| u.insert(file));
            String::new()
        }
    }
}

/// Put `text` in the place of this file. `sound` says whether everything in the old one was understood.
pub fn write(folder: &Path, name: &str, text: &str, sound: impl Fn(&str) -> bool) -> Result<(), String> {
    let (file, new) = (folder.join(name), folder.join(name).with_extension("new"));
    let old = bytes(&file)?;
    let unknown = unread(|u| u.contains(&file));
    let broken = old.is_some_and(|o| unknown || !std::str::from_utf8(&o).is_ok_and(sound));
    let keep =
        || if broken { std::fs::copy(&file, folder.join(broken_name(name))).map(|_| ()) } else { Ok(()) };
    std::fs::create_dir_all(folder)
        .and_then(|_| keep())
        .and_then(|_| std::fs::write(&new, text))
        .and_then(|_| std::fs::rename(&new, &file))
        .map_err(|e| format!("{} cannot be written: {e}", file.display()))?;
    unread(|u| u.remove(&file));
    Ok(())
}

pub fn broken_name(name: &str) -> String {
    format!("{name}.broken")
}

/// The line on which something in the file begins.
pub fn line(text: &str, at: usize) -> usize {
    text.bytes().take(at).filter(|b| *b == b'\n').count() + 1
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_broken_file_is_kept_and_a_sound_one_is_not() {
        let folder = std::env::temp_dir().join(format!("reshell-store-{}", std::process::id()));
        let read = |n: &str| std::fs::read(folder.join(n)).ok();
        let sound = |t: &str| t.starts_with("good");
        write(&folder, "a.toml", "good 1", sound).unwrap();
        write(&folder, "a.toml", "good 2", sound).unwrap();
        assert_eq!((read("a.toml"), read("a.toml.broken")), (Some(b"good 2".to_vec()), None));
        for bad in [&b"mine"[..], b"good \xff"] {
            std::fs::write(folder.join("a.toml"), bad).unwrap();
            write(&folder, "a.toml", "good 3", sound).unwrap();
            assert_eq!(
                (read("a.toml"), read("a.toml.broken")),
                (Some(b"good 3".to_vec()), Some(bad.to_vec()))
            );
        }
        std::fs::remove_dir_all(folder).unwrap();
    }

    #[test]
    fn a_file_that_cannot_be_read_is_not_an_empty_one() {
        use std::os::windows::fs::OpenOptionsExt;
        let folder = std::env::temp_dir().join(format!("reshell-unread-{}", std::process::id()));
        let there = |n: &str| std::fs::read_to_string(folder.join(n)).ok();
        assert_eq!((try_read(&folder, "a.toml"), read(&folder, "a.toml")), (Ok("".into()), "".into()));
        write(&folder, "a.toml", "all", |_| true).unwrap();
        // Another program has it for itself.
        let held = std::fs::OpenOptions::new().read(true).share_mode(0).open(folder.join("a.toml")).unwrap();
        assert!(try_read(&folder, "a.toml").is_err());
        assert_eq!(read(&folder, "a.toml"), "");
        assert!(write(&folder, "a.toml", "only the new one", |_| true).is_err());
        drop(held);
        assert_eq!((there("a.toml"), there("a.toml.broken")), (Some("all".into()), None));
        // Whoever writes now does not know what was in it.
        write(&folder, "a.toml", "only the new one", |_| true).unwrap();
        assert_eq!(there("a.toml.broken").as_deref(), Some("all"));
        write(&folder, "a.toml", "one more", |_| true).unwrap();
        assert_eq!(there("a.toml.broken").as_deref(), Some("all"), "once is enough");
        std::fs::remove_dir_all(folder).unwrap();
    }

    #[test]
    fn lines_are_counted_from_one() {
        assert_eq!([0, 1, 2, 9].map(|at| line("a\nb", at)), [1, 1, 2, 2]);
    }
}
