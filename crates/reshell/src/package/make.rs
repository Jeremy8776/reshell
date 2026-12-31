//! Makes a package out of the folder of a skin or of a pack. The folder stays as it is.
//!
//! Invariants:
//! - What does not belong into a package stays out, and is named. A link that leads out of the folder is not followed.
//! - It is read again like the one of a stranger before it gets its name, so nobody passes on one that does not work.
//! - The same folder always gives the same bytes. When something was made is nobody's business.
use super::{ENDING, PACK, PICTURE, Package, SKIN, read, rules};
use crate::base;
use crate::fonts::own::FOLDER as FONTS;
use crate::render;
use crate::store;
use crate::update::Version;
use reshell_files::Zip;
use reshell_skin::Pack;
use std::io::Cursor;
use std::path::{Path, PathBuf};

/// The first day that a ZIP file knows.
const NO_DAY: (u16, u16) = (1 << 5 | 1, 0);
/// Files and folders that are looked at. A skin that is in the wrong place could have the whole disk below it.
const MOST_LOOKED_AT: usize = 5000;
/// Folders below each other: a skin, `themes`, and a theme.
const DEEPEST: usize = 3;

/// How it went.
pub struct Made {
    pub package: Package,
    /// The files that stayed out.
    pub left_out: Vec<String>,
}

/// What the folder says about itself. Nothing when there is no such file yet.
pub fn said_by(folder: &Path) -> Result<Pack, String> {
    let file = folder.join(PACK);
    if !file.is_file() {
        return Ok(Pack::default());
    }
    let bytes = crate::watch::read(&file);
    Pack::read(&bytes).map_err(|p| format!("{}\n{p}", file.display()))
}

/// Write into the folder what it is, for the next time. Nothing happens when it says so already.
pub fn keep(folder: &Path, about: &Pack) -> Result<(), String> {
    if said_by(folder).is_ok_and(|old| Pack { reshell: String::new(), ..old } == *about) {
        return Ok(());
    }
    store::write(folder, PACK, &about.write(), |old| Pack::parse(old).is_ok())
}

/// What to call the file, such as `Neon_1.0.reskin`.
pub fn file_name(pack: &Pack) -> String {
    let safe = |t: &str| t.chars().map(|c| if c.is_alphanumeric() || c == '.' { c } else { '-' }).collect();
    let [name, version]: [String; 2] = [&pack.name, &pack.version].map(|t| safe(t));
    let whole = format!("{}_{}", name.trim_matches(['-', '.']), version.trim_matches(['-', '.']));
    format!("{whole}.{ENDING}")
}

/// `folder` is the one of the skin or of the pack. This thread needs a dispatcher queue and COM, because skins without a picture get
/// one painted. An older file at `to` is replaced.
pub fn make(folder: &Path, about: &Pack, to: &Path) -> Result<Made, String> {
    if let Some(lack) = about.lacks() {
        return Err(lack);
    }
    let (bytes, left_out) = packed(folder, about, &painted)?;
    let package = read(&bytes).map_err(|e| format!("There is no package yet: {e}"))?;
    package.try_out()?;
    // It gets its name when it is whole. Nobody else has a file called like the unfinished one.
    let mut new = to.as_os_str().to_owned();
    new.push(format!(".{}.part", std::process::id()));
    std::fs::write(&new, &bytes)
        .and_then(|_| std::fs::rename(&new, to))
        .inspect_err(|_| _ = std::fs::remove_file(&new))
        .map_err(|e| format!("{} cannot be written: {e}", to.display()))?;
    Ok(Made { package, left_out })
}

/// Its picture, or nothing when Windows cannot paint one: the skin works without.
fn painted(skin: &Path) -> Option<Vec<u8>> {
    let to = std::env::temp_dir().join(format!("reshell-picture-{}.png", std::process::id()));
    let done = render::preview(skin, &to).inspect_err(|e| eprintln!("There is no picture of it: {e}")).ok();
    let bytes = done.and_then(|_| std::fs::read(&to).ok());
    let _ = std::fs::remove_file(to);
    bytes
}

pub(super) fn packed(
    folder: &Path,
    about: &Pack,
    paint: &dyn Fn(&Path) -> Option<Vec<u8>>,
) -> Result<(Vec<u8>, Vec<String>), String> {
    let several = !folder.join(SKIN).is_file();
    let (mut all, mut left_out) = (vec![], vec![]);
    find(folder, "", 0, &mut 0, &mut all)?;
    all.sort();
    // What a skin was made from is a matter of its maker. It stays out without a word, because it is meant to.
    let records = all.iter().filter_map(|n| n.strip_suffix("/base.toml"));
    let records: Vec<String> =
        records.filter(|f| base::is_record(&folder.join(f))).map(|f| format!("{f}/")).collect();
    all.retain(|n| !records.iter().any(|f| n.starts_with(f)));
    let is_skin = |f: &str| f == "themes" || folder.join(f).join(SKIN).is_file();
    all.retain(|n| {
        let shared = |f: &str, one: &str| f == FONTS && rules::with_fonts(one);
        let lost = several && n.split_once('/').is_some_and(|(f, one)| !is_skin(f) && !shared(f, one));
        let stays = n != PACK && !lost && rules::belongs(n, several);
        if !stays && n != PACK {
            left_out.push(n.clone());
        }
        stays
    });
    let mut zip = Zip::new(Cursor::new(vec![]));
    let mut put = |name: &str, bytes: &[u8]| {
        zip.file(name, NO_DAY, bytes.len() as u64, &mut &bytes[..], &mut |_| true)
            .map_err(|e| format!("{name} cannot be packed: {e}"))
    };
    let reshell = Version::mine().to_string();
    put(PACK, Pack { reshell, ..about.clone() }.write().as_bytes())?;
    let mut room = rules::MOST_IN_ALL as u64;
    for name in &all {
        let file = folder.join(name);
        let failed = |e| format!("{} cannot be read: {e}", file.display());
        let size = std::fs::metadata(&file).map_err(failed)?.len();
        let most = rules::MOST_IN_ALL >> 20;
        room = room.checked_sub(size).ok_or(format!("There is more than {most} MB in this folder."))?;
        put(name, &std::fs::read(&file).map_err(failed)?)?;
    }
    for name in all.iter().filter(|n| super::last(n) == SKIN) {
        let picture = name.replace(SKIN, PICTURE);
        if !all.contains(&picture)
            && let Some(bytes) = paint(&folder.join(name))
        {
            put(&picture, &bytes)?;
        }
    }
    let done = zip.end().map_err(|e| format!("The package cannot be made: {e}"))?;
    Ok((done.into_inner(), left_out))
}

/// All files in here, with `/` between folders.
fn find(
    top: &Path,
    below: &str,
    deep: usize,
    looked: &mut usize,
    out: &mut Vec<String>,
) -> Result<(), String> {
    let place: PathBuf = top.join(below);
    let all = std::fs::read_dir(&place).map_err(|e| format!("{} cannot be read: {e}", place.display()))?;
    for e in all.flatten() {
        *looked += 1;
        if *looked > MOST_LOOKED_AT {
            return Err(
                "There is far too much in this folder for a skin. Put the skin into one of its own.".into()
            );
        }
        let name = e.file_name().to_string_lossy().into_owned();
        let name = if below.is_empty() { name } else { format!("{below}/{name}") };
        let Ok(kind) = e.file_type() else { continue };
        if kind.is_file() {
            out.push(name);
        } else if kind.is_dir() && deep < DEEPEST {
            find(top, &name, deep + 1, looked, out)?;
        } else {
            // A link, or deeper than anything of a skin.
            out.push(format!("{name}/"));
        }
    }
    Ok(())
}
