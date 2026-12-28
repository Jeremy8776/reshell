//! Writing a skin file without ever leaving half of one behind, and copying a skin.
use super::packs::root_of;
use reshell_skin::MAX_BYTES;
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::time::Duration;

#[derive(Debug, PartialEq)]
pub enum Fault {
    /// Somebody else has saved the file in between.
    Changed,
    Failed(String),
}

/// Not more than a skin file may have, so that a wrong path costs nothing.
pub fn read(file: &Path) -> std::io::Result<Vec<u8>> {
    let mut out = vec![];
    std::fs::File::open(file)?.take(MAX_BYTES as u64 + 1).read_to_end(&mut out)?;
    Ok(out)
}

/// Put `new` in the place of `was`. The new text is complete on the disk before it takes the name of the old
/// one, and that is a single step for Windows. So there is always a whole file, whatever happens.
pub fn write(file: &Path, was: &[u8], new: &[u8]) -> Result<(), Fault> {
    let fail = |e: std::io::Error| Fault::Failed(format!("The skin file cannot be written: {e}"));
    // Behind a link stands the file that is meant.
    let file = std::fs::canonicalize(file).map_err(fail)?;
    if read(&file).map_err(fail)? != was {
        return Err(Fault::Changed);
    }
    let beside = file.with_extension("toml.new");
    let done = (|| {
        let mut f = std::fs::File::create(&beside)?;
        f.write_all(new)?;
        f.sync_all()?;
        drop(f);
        // Something that has just looked at the file, such as a virus scanner, may hold it for a moment.
        let mut tries = 0;
        loop {
            match std::fs::rename(&beside, &file) {
                Err(_) if tries < 4 => {
                    tries += 1;
                    std::thread::sleep(Duration::from_millis(30));
                }
                done => return done,
            }
        }
    })();
    done.map_err(|e| {
        let _ = std::fs::remove_file(&beside);
        fail(e)
    })
}

/// More copies than this of one skin are no accident.
const MOST: usize = 99;
const MOST_FILES: usize = 500;

/// Copy the skin with its scripts, pictures and `sample.json` to a new folder beside it, or beside its pack: the copy is
/// the person's own. Returns the new skin file.
pub fn copy(file: &Path) -> Result<PathBuf, String> {
    let fail = |e: std::io::Error| format!("The skin cannot be copied: {e}");
    let from = file.parent().ok_or("The skin has no folder")?;
    let name = from.file_name().ok_or("The skin has no folder")?.to_string_lossy();
    let mut to = None;
    for i in 1..=MOST {
        let place =
            root_of(file).join(if i == 1 { format!("{name}-mine") } else { format!("{name}-mine{i}") });
        // Fails when there is one already, so nothing is ever written over.
        match std::fs::create_dir(&place) {
            Ok(()) => {
                to = Some(place);
                break;
            }
            Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => {}
            Err(e) => return Err(fail(e)),
        }
    }
    let to = to.ok_or("There are too many copies of this skin")?;
    let mut all = vec![file.to_path_buf()];
    for e in std::fs::read_dir(from).map_err(fail)?.flatten().take(MOST_FILES) {
        let kind = e.path().extension().map(|x| x.to_string_lossy().to_lowercase()).unwrap_or_default();
        let sample = e.file_name() == crate::render::SAMPLE;
        if (sample || matches!(&kind[..], "luau" | "png" | "jpg" | "jpeg")) && e.path().is_file() {
            all.push(e.path());
        }
    }
    for f in &all {
        let Some(name) = f.file_name() else { continue };
        std::fs::copy(f, to.join(name)).map_err(fail)?;
    }
    Ok(to.join(file.file_name().unwrap_or_default()))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn place(name: &str) -> PathBuf {
        let p = std::env::temp_dir().join(format!("reshell-{name}-{}", std::process::id())).join("one");
        let _ = std::fs::remove_dir_all(p.parent().unwrap());
        std::fs::create_dir_all(&p).unwrap();
        p
    }

    #[test]
    fn a_file_is_replaced_whole_or_not_at_all() {
        let folder = place("save");
        let file = folder.join("skin.toml");
        std::fs::write(&file, "old").unwrap();
        assert_eq!(write(&file, b"old", b"new"), Ok(()));
        assert_eq!(read(&file).unwrap(), b"new");
        // Saved by somebody else in between: theirs stays.
        std::fs::write(&file, "theirs").unwrap();
        assert_eq!(write(&file, b"new", b"mine"), Err(Fault::Changed));
        assert_eq!(read(&file).unwrap(), b"theirs");
        // Held by a program that lets nobody change it: the old one stays, and nothing is left lying about.
        {
            use std::os::windows::fs::OpenOptionsExt;
            let held = std::fs::OpenOptions::new().read(true).share_mode(1).open(&file).unwrap();
            assert!(matches!(write(&file, b"theirs", b"mine"), Err(Fault::Failed(_))));
            drop(held);
        }
        assert_eq!(read(&file).unwrap(), b"theirs");
        assert_eq!(std::fs::read_dir(&folder).unwrap().count(), 1);
        std::fs::remove_file(&file).unwrap();
        assert!(matches!(write(&file, b"theirs", b"mine"), Err(Fault::Failed(_))));
        assert_eq!(std::fs::read_dir(&folder).unwrap().count(), 0, "a deleted file does not come back");
        std::fs::remove_dir_all(folder.parent().unwrap()).unwrap();
    }

    #[test]
    fn a_copy_has_everything_and_replaces_nothing() {
        let folder = place("copy");
        for (name, text) in [("skin.toml", "a"), ("x.luau", "b"), ("cat.PNG", "c"), ("other.exe", "d")] {
            std::fs::write(folder.join(name), text).unwrap();
        }
        let first = copy(&folder.join("skin.toml")).unwrap();
        assert!(first.ends_with("one-mine/skin.toml"), "{}", first.display());
        std::fs::write(&first, "changed").unwrap();
        let second = copy(&folder.join("skin.toml")).unwrap();
        assert!(second.ends_with("one-mine2/skin.toml"));
        assert_eq!((read(&first).unwrap(), read(&second).unwrap()), (b"changed".to_vec(), b"a".to_vec()));
        assert_eq!(std::fs::read_dir(second.parent().unwrap()).unwrap().count(), 3);
        std::fs::remove_dir_all(folder.parent().unwrap()).unwrap();
    }
}
