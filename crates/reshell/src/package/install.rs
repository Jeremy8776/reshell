//! Puts a package among the skins.
//!
//! Invariants:
//! - It always gets a folder that was not there before, so nothing of the person is ever written over. When it cannot be finished, that
//!   folder goes again, and nothing else. A new version in the place of the old one is another thing: `renew.rs`.
//! - Nothing that the person has said about another skin counts for this one: a name that stands in any of Reshell's own files is
//!   taken, also when its folder is long gone. So it begins switched off and without any permission, answer or key.
//! - The skin files come last, so nobody finds half a skin.
use super::record::{self, Installed};
use super::{Package, SKIN, last};
use crate::own::packs;
use std::io::{ErrorKind, Write};
use std::path::{Path, PathBuf};

/// More of one name are no accident.
const MOST: usize = 99;
/// Letters of the name of a folder.
const LONGEST: usize = 40;
/// Of Reshell's own files. More than any of them has.
const MOST_BYTES: u64 = 16 << 20;

/// `root` is the folder called `skins`, `own` the one with Reshell's own files. Gives the files of the new skins.
pub fn install(p: &Package, root: &Path, own: &Path) -> Result<Vec<PathBuf>, String> {
    let known = known(own)?;
    let to = new_folder(root, &folder_name(&p.pack.name), &known)?;
    let mut all: Vec<_> = p.files.iter().collect();
    all.sort_by_key(|f| last(f.0) == SKIN);
    for (name, bytes) in all {
        if let Err(e) = put(&to.join(name), bytes) {
            // It is the new one from a moment ago.
            let _ = std::fs::remove_dir_all(&to);
            return Err(format!("The package cannot be installed, so nothing of it is there: {e}"));
        }
    }
    if let Err(e) = record::add(own, Installed::new(&to, p.several, &p.pack, &p.files)) {
        let _ = std::fs::remove_dir_all(&to);
        return Err(format!("The package cannot be installed, so nothing of it is there: {e}"));
    }
    Ok(p.skins.iter().map(|s| file_of(&to, &s.folder)).collect())
}

/// The file of the skin that is in this folder of the package.
pub(super) fn file_of(package: &Path, skin: &str) -> PathBuf {
    if skin.is_empty() { package.join(SKIN) } else { package.join(skin).join(SKIN) }
}

/// A new file, with its folder. It fails when there is one already.
pub fn put(file: &Path, bytes: &[u8]) -> std::io::Result<()> {
    if let Some(folder) = file.parent() {
        std::fs::create_dir_all(folder)?;
    }
    let mut f = std::fs::File::create_new(file)?;
    f.write_all(bytes)?;
    f.sync_all()
}

/// Plain letters, so that it is easy to type and the same everywhere.
pub(super) fn plain_name(name: &str) -> String {
    let plain = |c: char| if c.is_ascii_alphanumeric() { c.to_ascii_lowercase() } else { ' ' };
    let words: String = name.chars().map(plain).take(LONGEST).collect();
    words.split_whitespace().collect::<Vec<_>>().join("-")
}

fn folder_name(name: &str) -> String {
    let name = plain_name(name);
    // `themes` is a folder beside skins in every other place, and Windows keeps names such as `con` for itself.
    if name.is_empty() || name == "themes" || !super::rules::sound(&name) {
        format!("skin-{name}")
    } else {
        name
    }
    .trim_end_matches('-')
    .into()
}

fn new_folder(root: &Path, name: &str, known: &str) -> Result<PathBuf, String> {
    for i in 1..=MOST {
        let name = if i == 1 { name.to_string() } else { format!("{name}-{i}") };
        if packs::is_default(&name) || is_known(known, root, &name) {
            continue;
        }
        let to = root.join(name);
        // Fails when there is one already.
        match std::fs::create_dir(&to) {
            Ok(()) => return Ok(to),
            Err(e) if e.kind() == ErrorKind::AlreadyExists => {}
            Err(e) => return Err(format!("There can be no new folder in {}: {e}", root.display())),
        }
    }
    Err(format!("There are too many skins called {name}. Delete some of them first."))
}

/// All that Reshell's own files say, with paths written in one way.
fn known(own: &Path) -> Result<String, String> {
    let mut out = String::new();
    let all = match std::fs::read_dir(own) {
        Ok(all) => all,
        Err(e) if e.kind() == ErrorKind::NotFound => return Ok(out),
        Err(e) => return Err(format!("{} cannot be read: {e}", own.display())),
    };
    for file in all.flatten().map(|e| e.path()) {
        // What was installed is no answer to anything. A skin that was deleted can come back under its name.
        let ours = file.extension().is_some_and(|e| e == "toml" || e == "txt")
            && file.file_name().is_some_and(|n| n != record::NAME);
        if ours && file.metadata().is_ok_and(|m| m.is_file() && m.len() <= MOST_BYTES) {
            // Without having looked, an old answer could count for the new skin.
            let text = std::fs::read(&file).map_err(|e| format!("{} cannot be read: {e}", file.display()))?;
            out += &String::from_utf8_lossy(&text).to_lowercase().replace('/', "\\").replace("\\\\", "\\");
            out.push('\n');
        }
    }
    Ok(out)
}

/// Whether a folder of this name in `root` is in there. The end of the path is enough: better one number too many.
fn is_known(known: &str, root: &Path, name: &str) -> bool {
    let place = root.file_name().unwrap_or_default().to_string_lossy().to_lowercase();
    let end = format!("\\{place}\\{name}");
    known.match_indices(&end).any(|(i, _)| {
        let next = known[i + end.len()..].chars().next();
        next.is_none_or(|c| !c.is_alphanumeric() && c != '-' && c != '_')
    })
}
