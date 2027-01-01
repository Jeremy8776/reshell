//! Which skins belong together in the list: those that come with Reshell, the person's own, and packs. A pack is a
//! folder in a folder called `skins` that holds skins instead of being one:
//!
//!     skins/dock/skin.toml          comes with Reshell
//!     skins/dock-mine/skin.toml     the person's own
//!     skins/neon/clock/skin.toml    `clock` of the pack `neon`, which skins/neon/pack.toml may give a name
use super::save;
use super::shelf::folder_of;
use crate::{base, package, permit};
use reshell_skin::Pack;
use std::path::{Path, PathBuf};

/// The folders that come with Reshell.
const DEFAULT: [&str; 30] = [
    "bubble", "calendar", "charge", "clips", "controls", "desktop", "dock", "explorer", "files", "island",
    "launcher", "mixer", "news", "notes", "notices", "overview", "player", "quick", "sound", "stack",
    "start", "starter", "system", "tasks", "tiles", "toss", "tray", "tuck", "weather", "zones",
];

/// In the order of the list.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Group {
    Default,
    Yours,
    /// What to call it.
    Pack(String),
}

/// Whether a skin that comes with Reshell is in a folder of this name.
pub fn is_default(folder: &str) -> bool {
    DEFAULT.contains(&folder)
}

fn is_skins(folder: &Path) -> bool {
    folder.file_name().is_some_and(|n| n.eq_ignore_ascii_case("skins"))
}

/// The folder of the pack that this skin file is in.
pub fn pack_of(file: &Path) -> Option<&Path> {
    let around = file.parent()?.parent()?;
    (!is_skins(around) && is_skins(around.parent()?)).then_some(around)
}

/// The icon of the pack that this skin file is in.
pub fn icon_of(file: &Path) -> Option<PathBuf> {
    package::icon_in(pack_of(file)?)
}

/// The folder that this skin was put into, by itself or with its pack.
pub fn root_of(file: &Path) -> &Path {
    let around = file.parent().and_then(Path::parent).unwrap_or(Path::new(""));
    pack_of(file).and_then(Path::parent).unwrap_or(around)
}

pub fn group_of(file: &Path) -> Group {
    if let Some(pack) = pack_of(file) {
        return Group::Pack(title(pack));
    }
    let folder = folder_of(file).to_lowercase();
    let ours = is_skins(root_of(file)) && is_default(&folder);
    if ours { Group::Default } else { Group::Yours }
}

/// What the pack calls itself with its maker, or else its folder.
fn title(pack: &Path) -> String {
    let (name, author) = said(pack);
    if author.is_empty() {
        name
    } else {
        crate::words::say!("{name}, by {author}", name = name, author = author)
    }
}

/// The same without the maker.
pub fn name_of(pack: &Path) -> String {
    said(pack).0
}

fn said(pack: &Path) -> (String, String) {
    let folder = pack.file_name().unwrap_or_default().to_string_lossy().to_string();
    let file = pack.join("pack.toml");
    if !file.is_file() {
        return (folder, String::new());
    }
    match Pack::read(&save::read(&file).map_err(|e| e.to_string())) {
        Ok(p) => {
            // Both can be a stranger's.
            let name = if p.name.is_empty() { folder } else { permit::name(&p.name) };
            (name, if p.author.is_empty() { String::new() } else { permit::name(&p.author) })
        }
        // It is only a name, so the skins are there all the same.
        Err(p) => {
            crate::terminal::complain(format!("{}: {p}", file.display()));
            (folder, String::new())
        }
    }
}

/// The skin files in this folder and in the packs in it. Not more than `most` folders are looked at in each.
pub fn files_in(root: &Path, most: usize) -> Vec<PathBuf> {
    let folders =
        |p: &Path| std::fs::read_dir(p).into_iter().flatten().flatten().take(most).map(|e| e.path());
    let mut out = vec![];
    for one in folders(root) {
        let file = one.join("skin.toml");
        if file.is_file() {
            out.push(file);
        } else if is_skins(root) {
            // What a skin was made from is none itself.
            let skins = folders(&one).filter(|f| !base::is_record(f)).map(|f| f.join("skin.toml"));
            out.extend(skins.filter(|f| f.is_file()).take(most));
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_folder_with_skins_in_it_is_a_pack() {
        let place = std::env::temp_dir().join(format!("reshell-packs-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&place);
        let root = place.join("Skins");
        for f in ["dock", "dock-mine", "neon/clock", "neon/dock", "plain/clock", "broken/a", "no skin/x/deep"]
        {
            std::fs::create_dir_all(root.join(f)).unwrap();
            std::fs::write(root.join(f).join("skin.toml"), "").unwrap();
        }
        std::fs::write(root.join("neon/pack.toml"), "name = 'Neon'\nauthor = 'Ann'").unwrap();
        std::fs::write(root.join("broken/pack.toml"), "nam = 'x'").unwrap();
        let all = files_in(&root, 50);
        assert_eq!(all.len(), 6, "one deeper than a pack is not looked for: {all:?}");
        assert!(all.iter().all(|f| root_of(f) == root));
        let of = |f: &str| group_of(&root.join(f).join("skin.toml"));
        assert_eq!((of("dock"), of("dock-mine")), (Group::Default, Group::Yours));
        assert_eq!(of("neon/dock"), Group::Pack("Neon, by Ann".into()), "only its folder is called that");
        assert_eq!(of("plain/clock"), Group::Pack("plain".into()));
        assert_eq!(of("broken/a"), Group::Pack("broken".into()));
        // An icon is there for all skins of a pack, and one that is no picture is none.
        let png = b"\x89PNG\r\n\x1a\nand more";
        for (f, bytes) in [("neon", &png[..]), ("plain", b"GIF89a, not one"), ("broken", b"")] {
            std::fs::write(root.join(f).join("icon.png"), bytes).unwrap();
        }
        std::fs::write(root.join("icon.png"), png).unwrap();
        let icon = |f: &str| icon_of(&root.join(f).join("skin.toml"));
        assert_eq!(icon("neon/dock"), Some(root.join("neon/icon.png")));
        assert_eq!([icon("plain/clock"), icon("broken/a"), icon("dock")], [None, None, None]);
        // Elsewhere a folder of skins is just that, and its skins are the person's.
        let other = place.join("mine/dock/skin.toml");
        assert_eq!((root_of(&other), group_of(&other)), (place.join("mine").as_path(), Group::Yours));
        std::fs::remove_dir_all(place).unwrap();
    }

    #[test]
    fn those_that_come_with_reshell_are_known() {
        let skins = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../skins");
        let there = std::fs::read_dir(skins).unwrap().flatten();
        let names = there.map(|e| e.file_name().to_string_lossy().to_string());
        // A copy that somebody made while working on Reshell is not in the package.
        let mut names: Vec<String> = names.filter(|n| !n.contains("-mine")).collect();
        names.sort();
        assert_eq!(names, DEFAULT);
    }
}
