//! Writing a skin file without ever leaving half of one behind, and copying a skin.
use super::packs::root_of;
use crate::{base, fonts, theme};
use reshell_skin::MAX_BYTES;
use std::collections::HashSet;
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
    put(&file, new).map_err(fail)
}

/// The same for any file, and whatever is in it now.
pub fn put(file: &Path, new: &[u8]) -> std::io::Result<()> {
    let mut beside = file.as_os_str().to_owned();
    beside.push(".new");
    let beside = PathBuf::from(beside);
    let done = (|| {
        let mut f = std::fs::File::create(&beside)?;
        f.write_all(new)?;
        f.sync_all()?;
        drop(f);
        // Something that has just looked at the file, such as a virus scanner, may hold it for a moment.
        let mut tries = 0;
        loop {
            match std::fs::rename(&beside, file) {
                Err(_) if tries < 4 => {
                    tries += 1;
                    std::thread::sleep(Duration::from_millis(30));
                }
                done => return done,
            }
        }
    })();
    done.inspect_err(|_| _ = std::fs::remove_file(&beside))
}

/// More copies than this of one skin are no accident.
const MOST: usize = 99;
const MOST_FILES: usize = 500;

/// Copy the skin with its scripts, pictures, fonts and `sample.json` to a new folder beside it, or beside its pack: the copy is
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
    for (name, f) in parts(file).map_err(fail)? {
        let new = to.join(name);
        std::fs::create_dir_all(new.parent().unwrap_or(&to)).map_err(fail)?;
        std::fs::copy(f, new).map_err(fail)?;
    }
    // The copy is there and works, also when it cannot follow what it was made from.
    if let Err(e) = base::take_along(file, &to) {
        eprintln!("{} does not follow {}: {e}", to.display(), file.display());
    }
    Ok(to.join(file.file_name().unwrap_or_default()))
}

/// Everything that a skin is made of: its file, the scripts, pictures, fonts and `sample.json` beside it, and the
/// themes and fonts of its pack. With the name of each in a folder that has nothing else, with `/` between folders.
pub fn parts(file: &Path) -> std::io::Result<Vec<(String, PathBuf)>> {
    let kind = |f: &Path| f.extension().map(|x| x.to_string_lossy().to_lowercase()).unwrap_or_default();
    let called = |f: &Path| f.file_name().unwrap_or_default().to_string_lossy().into_owned();
    let from = file.parent().unwrap_or(Path::new(""));
    let mut out = vec![(called(file), file.to_path_buf())];
    for f in std::fs::read_dir(from)?.flatten().take(MOST_FILES).map(|e| e.path()).filter(|f| f.is_file()) {
        let sample = called(&f) == crate::render::SAMPLE;
        if sample || matches!(&kind(&f)[..], "luau" | "png" | "jpg" | "jpeg" | "svg" | "ttf" | "otf") {
            out.push((called(&f), f));
        }
    }
    // The fonts of the pack lie beside a skin that has left it. One of its own with the same name counts for more.
    for f in fonts::own::folders(file).iter().skip(1).flat_map(|p| fonts::own::files_in(p)) {
        let name = called(&f);
        if !out.iter().any(|(n, _)| n.eq_ignore_ascii_case(&name)) {
            out.push((name, f));
        }
    }
    // Its own come first, so one of the pack with the same folder is not taken.
    let mut been = HashSet::new();
    for theme in theme::places_of(file).iter().flat_map(|p| theme::files_in(p)) {
        let Some(from) = theme.parent().filter(|f| been.insert(called(f).to_lowercase())) else { continue };
        for f in std::fs::read_dir(from)?.flatten().take(MOST_FILES).map(|e| e.path()).filter(|f| f.is_file())
        {
            if f == theme || matches!(&kind(&f)[..], "png" | "jpg" | "jpeg") {
                out.push((format!("themes/{}/{}", called(from), called(&f)), f));
            }
        }
    }
    Ok(out)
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
    fn a_copy_brings_its_themes() {
        let top = std::env::temp_dir().join(format!("reshell-copy-themes-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&top);
        let pack = top.join("skins/neon");
        for (f, text) in [
            ("clock/skin.toml", "a"),
            ("clock/themes/rose/theme.toml", "own"),
            ("clock/themes/rose/hills.png", "p"),
            ("clock/themes/rose/run.exe", "x"),
            ("themes/rose/theme.toml", "of the pack"),
            ("themes/mint/theme.toml", "mint"),
        ] {
            std::fs::create_dir_all(pack.join(f).parent().unwrap()).unwrap();
            std::fs::write(pack.join(f), text).unwrap();
        }
        let from = pack.join("clock/skin.toml");
        let new = copy(&from).unwrap();
        let its = |f: &str| std::fs::read_to_string(new.parent().unwrap().join("themes").join(f)).ok();
        assert_eq!(
            (its("rose/theme.toml").as_deref(), its("mint/theme.toml").as_deref()),
            (Some("own"), Some("mint"))
        );
        assert!(its("rose/hills.png").is_some() && its("rose/run.exe").is_none());
        // What was picked for the first is picked for the copy, but from its own folder.
        let pick = |f: PathBuf| theme::Pick::File(f);
        let got = theme::copied(Some(&pick(pack.join("themes/mint/theme.toml"))), &from, &new);
        assert_eq!(got, Some(pick(new.parent().unwrap().join("themes/mint/theme.toml"))));
        let all = pick(top.join("themes/moss/theme.toml"));
        assert_eq!(theme::copied(Some(&all), &from, &new), Some(all));
        std::fs::remove_dir_all(top).unwrap();
    }

    #[test]
    fn a_copy_brings_its_fonts_and_those_of_its_pack() {
        let top = std::env::temp_dir().join(format!("reshell-copy-fonts-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&top);
        let pack = top.join("skins/neon");
        for (f, text) in [
            ("clock/skin.toml", "a"),
            ("clock/one.ttf", "own"),
            ("fonts/one.ttf", "of the pack"),
            ("fonts/two.OTF", "two"),
            ("fonts/OFL.txt", "a licence"),
        ] {
            std::fs::create_dir_all(pack.join(f).parent().unwrap()).unwrap();
            std::fs::write(pack.join(f), text).unwrap();
        }
        let new = copy(&pack.join("clock/skin.toml")).unwrap();
        let its = |f: &str| std::fs::read_to_string(new.parent().unwrap().join(f)).ok();
        assert_eq!((its("one.ttf").as_deref(), its("two.OTF").as_deref()), (Some("own"), Some("two")));
        assert!(fonts::own::folders(&new).len() == 1, "it is in no pack any more");
        std::fs::remove_dir_all(top).unwrap();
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
