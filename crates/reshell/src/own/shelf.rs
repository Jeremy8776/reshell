//! The skins there are: every folder with a skin.toml in the folders called `skins` that are within reach,
//! and beside the skin in use.
use crate::{args, watch};
use reshell_skin::{LiveSkin, Skin};
use std::path::{Path, PathBuf};

/// More than anybody can look through, and a bound on what is read at once.
const MOST: usize = 200;

#[derive(Clone, Debug, PartialEq)]
pub struct Found {
    pub file: PathBuf,
    /// The name of its folder.
    pub folder: String,
    /// What it calls itself. Empty when it cannot be read.
    pub name: String,
    pub mistakes: usize,
}

/// In the order of their folders. `used` is the skin file in use; it is there even when it stands elsewhere.
pub fn list(used: &Path) -> Vec<Found> {
    let mut places: Vec<PathBuf> =
        used.parent().and_then(Path::parent).map(PathBuf::from).into_iter().collect();
    places.extend(args::places().into_iter().take(1));
    from(&places, used)
}

fn from(places: &[PathBuf], used: &Path) -> Vec<Found> {
    let mut files: Vec<PathBuf> = vec![used.into()];
    for p in places {
        let all = std::fs::read_dir(p).into_iter().flatten().flatten().take(MOST);
        files.extend(all.map(|e| e.path().join("skin.toml")).filter(|f| f.is_file()));
    }
    files.sort_by_key(|f| (folder_of(f).to_lowercase(), f.clone()));
    files.dedup();
    files.truncate(MOST);
    files.into_iter().map(look).collect()
}

fn folder_of(file: &Path) -> String {
    file.parent().and_then(Path::file_name).map(|n| n.to_string_lossy().into()).unwrap_or_default()
}

/// Read it as if it were to be shown.
fn look(file: PathBuf) -> Found {
    let mut live = LiveSkin::new(Skin::default());
    live.offer(watch::folder(&file), &reshell_script::check);
    let mistakes = live.problems().map_or(0, |p| p.0.len());
    Found { folder: folder_of(&file), name: live.skin().name.clone(), mistakes, file }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn skins_are_found_with_their_mistakes() {
        let place = std::env::temp_dir().join(format!("reshell-shelf-{}", std::process::id()));
        let skin = |folder: &str, text: &str| {
            let f = place.join(folder).join("skin.toml");
            std::fs::create_dir_all(f.parent().unwrap()).unwrap();
            std::fs::write(&f, text).unwrap();
            f
        };
        let good = skin("b", "name = 'Good'");
        skin("A", "nam = 'Bad'\nx = 1");
        std::fs::create_dir_all(place.join("no skin")).unwrap();
        let got = from(&[place.clone(), place.clone()], &good);
        let short: Vec<_> = got.iter().map(|f| (&f.folder[..], &f.name[..], f.mistakes)).collect();
        assert_eq!(short, [("A", "", 2), ("b", "Good", 0)]);
        std::fs::remove_dir_all(place).unwrap();
    }
}
