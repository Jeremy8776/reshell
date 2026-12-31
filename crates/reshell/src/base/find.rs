//! Finds the base of a skin as it is today, and says whether it has changed since.
use super::record::{FOLDER, Kept, Record};
use crate::args;
use crate::own::packs::{self, Group};
use std::path::{Path, PathBuf};

/// What a base that comes with Reshell says it is from.
pub const DEFAULT: &str = "Default";
/// Folders that are looked at in one place.
const MOST: usize = 500;

/// How a skin stands to its base.
pub enum State {
    /// It follows none.
    Free,
    Same(Record),
    Changed(Box<Changed>),
    /// It follows one, but nothing can be said about it, or done. In a sentence.
    Fault(String),
}

pub struct Changed {
    /// What the skin was made from.
    pub old: Kept,
    /// The same skin today.
    pub now: Kept,
}

/// What a copy of this skin would follow: the name of its folder, and where it is from. One of the person's own is no base.
pub fn origin(skin: &Path) -> Option<(String, String)> {
    let from = match packs::group_of(skin) {
        Group::Default => DEFAULT.to_string(),
        Group::Yours => return None,
        Group::Pack(_) => packs::name_of(packs::pack_of(skin)?),
    };
    // A pack that calls itself like that could take the place of a skin that comes with Reshell.
    let honest = packs::pack_of(skin).is_none() || !from.eq_ignore_ascii_case(DEFAULT);
    let name = skin.parent()?.file_name()?.to_string_lossy().into_owned();
    honest.then_some((name, from))
}

/// The skin file of this base, first among the skins beside the copy.
fn find(r: &Record, copy: &Path) -> Option<PathBuf> {
    let mut places = vec![packs::root_of(copy).to_path_buf()];
    places.extend(args::places());
    let is = |f: &PathBuf| {
        let same = |a: &str, b: &str| a.to_lowercase() == b.to_lowercase();
        origin(f).is_some_and(|(name, from)| same(&name, &r.name) && same(&from, &r.from))
    };
    let named = |f: &PathBuf| {
        let folder = f.parent().and_then(Path::file_name);
        folder.is_some_and(|n| n.to_string_lossy().to_lowercase() == r.name.to_lowercase())
    };
    let mut all = places.iter().flat_map(|p| packs::files_in(p, MOST));
    all.find(|f| named(f) && crate::watch::plain(f) != crate::watch::plain(copy) && is(f))
}

/// `skin` is the file. All of its base is read, so this is nothing for every moment.
pub fn look(skin: &Path) -> State {
    let folder = skin.parent().unwrap_or(Path::new(""));
    let old = match Kept::read(folder) {
        Ok(Some(k)) => k,
        Ok(None) => return State::Free,
        Err(e) => {
            return State::Fault(format!(
                "What this skin was made from is damaged: {e}. Get the folder {FOLDER} back as it was, or begin again \
                     with reshell --base and --on."
            ));
        }
    };
    let Some(base) = find(&old.record, skin) else {
        let why = format!(
            "The base of this skin, {}, is not there. It has another name now, or was taken away. The skin works as before.",
            old.record.called()
        );
        return State::Fault(why);
    };
    match Kept::of(&base, &old.record.name, &old.record.from) {
        Err(e) => State::Fault(format!("The base of this skin cannot be read. {e}")),
        Ok(now) if now.mark() == old.mark() => State::Same(old.record),
        Ok(now) => State::Changed(Box::new(Changed { old, now })),
    }
}
