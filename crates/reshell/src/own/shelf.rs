//! The skins there are: every folder with a skin.toml in the folders called `skins` that are within reach,
//! and beside the chosen skin and those that are on. And how to tell them apart: by their place, and by their colours.
use super::packs::{self, Group, root_of};
use crate::args;
use crate::watch::{self, plain};
use reshell_skin::{Color, LiveSkin, PAPER, Paint, Skin, SkinKind};
use std::collections::HashSet;
use std::path::{Path, PathBuf};

/// More than anybody can look through, and a bound on what is read at once.
const MOST: usize = 200;
/// A colour with less than this between its strongest and its weakest light is a grey.
const GREY: f32 = 0.15;
/// What a skin looks like, for the control panel. `tools/make-previews.py` paints those of this project.
/// shortcut: it does not follow changes of the look, paint it here with `render.rs` when that gets in the way.
const PICTURE: &str = "preview.png";

#[derive(Clone, Debug, PartialEq)]
pub struct Found {
    pub file: PathBuf,
    pub group: Group,
    /// The name of its folder.
    pub folder: String,
    /// What it calls itself. Empty when it cannot be read.
    pub name: String,
    pub about: String,
    /// What it is for, if it says so.
    pub kind: Option<SkinKind>,
    pub mistakes: usize,
    /// `None` when it cannot be read.
    pub tile: Option<Tile>,
    /// A picture of it, which its maker put beside it.
    pub picture: Option<PathBuf>,
    /// The icon of the pack that it is in.
    pub icon: Option<PathBuf>,
}

impl Found {
    /// The folder that it was put into, by itself or with its pack.
    pub fn place(&self) -> &Path {
        root_of(&self.file)
    }
}

/// A skin in three colours, small enough for a list.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Tile {
    pub paper: Color,
    pub ink: Color,
    pub accent: Color,
}

impl Tile {
    /// The colours of its first panel, and the most colourful one that it has a name for.
    pub fn of(skin: &Skin) -> Tile {
        let solid = |c: Color| Color { a: 1.0, ..c };
        let is = |p: &Paint| match p {
            Paint::Is(c) if c.a > 0.0 => Some(solid(*c)),
            _ => None,
        };
        let first = skin.panels.first().map(|p| &p.base);
        let paper = first.and_then(|p| is(&p.background.as_ref()?.0)).unwrap_or(solid(PAPER));
        let ink = first.and_then(|p| is(p.color.as_ref()?)).unwrap_or(Color::WHITE);
        let strength = |c: &Color| c.r.max(c.g).max(c.b) - c.r.min(c.g).min(c.b);
        let named = skin.colors.values().filter(|c| c.a > 0.5).map(|c| solid(*c));
        let lively = named.filter(|c| *c != paper && *c != ink && strength(c) > GREY);
        let accent = lively.max_by(|a, b| strength(a).total_cmp(&strength(b))).unwrap_or(ink);
        Tile { paper, ink, accent }
    }
}

/// Place after place, each with its groups one after the other, in the order of their folders. `chosen` is the file of the skin the control panel is
/// about, `on` those of the skins that are on; they are there even when they stand elsewhere. `places` are those
/// from before: nothing may move or go because of a click.
pub fn list(places: &mut Vec<PathBuf>, chosen: &Path, on: &[PathBuf]) -> Vec<Found> {
    files(places, chosen, on).into_iter().map(look).collect()
}

/// The same without reading any of them.
pub fn files(places: &mut Vec<PathBuf>, chosen: &Path, on: &[PathBuf]) -> Vec<PathBuf> {
    let used: Vec<&Path> = on.iter().map(PathBuf::as_path).chain([chosen]).collect();
    let near = args::places().into_iter().take(1);
    for p in used.iter().map(|u| root_of(u).to_path_buf()).chain(near) {
        if !places.iter().any(|known| plain(known) == plain(&p)) {
            places.push(p);
        }
    }
    from(places, &used)
}

fn from(places: &[PathBuf], used: &[&Path]) -> Vec<PathBuf> {
    let mut been = HashSet::new();
    let mut files: Vec<PathBuf> = vec![];
    for p in places {
        // Those in use under the names by which they are in use.
        let named = used.iter().filter(|u| plain(p) == plain(root_of(u))).map(|u| u.to_path_buf());
        let its = named.chain(packs::files_in(p, MOST));
        let mut its: Vec<PathBuf> = its.filter(|f| been.insert(plain(f))).collect();
        its.sort_by_cached_key(|f| (packs::group_of(f), folder_of(f).to_lowercase()));
        files.extend(its);
    }
    // Those in use may be anywhere in the order, and they have to stay.
    let mut room = MOST.saturating_sub(files.iter().filter(|f| used.contains(&f.as_path())).count());
    files.retain(|f| {
        let stays = used.contains(&f.as_path()) || room > 0;
        if !used.contains(&f.as_path()) {
            room = room.saturating_sub(1);
        }
        stays
    });
    files
}

/// What a command calls it: its folder, with that of its pack before it, such as `neon/clock`.
pub fn id_of(file: &Path) -> String {
    let pack = packs::pack_of(file).and_then(Path::file_name);
    pack.map_or_else(|| folder_of(file), |p| format!("{}/{}", p.to_string_lossy(), folder_of(file)))
}

/// What it calls itself. Empty when it cannot be read.
pub fn title_of(file: &Path) -> String {
    read(file).skin().name.clone()
}

pub fn folder_of(file: &Path) -> String {
    file.parent().and_then(Path::file_name).map(|n| n.to_string_lossy().into()).unwrap_or_default()
}

/// Read it as if it were to be shown.
pub fn read(file: &Path) -> LiveSkin {
    let mut live = LiveSkin::new(Skin::default());
    live.offer(watch::folder(file), &reshell_script::check);
    live
}

fn look(file: PathBuf) -> Found {
    let live = read(&file);
    let mistakes = live.problems().map_or(0, |p| p.0.len());
    let skin = live.skin();
    Found {
        group: packs::group_of(&file),
        folder: folder_of(&file),
        name: skin.name.clone(),
        about: skin.about.clone(),
        kind: skin.kind,
        mistakes,
        tile: (mistakes == 0).then(|| Tile::of(skin)),
        picture: Some(file.with_file_name(PICTURE)).filter(|p| p.is_file()),
        icon: packs::icon_of(&file),
        file,
    }
}

/// The last folder of a place that says something.
pub fn folder_name(place: &Path) -> String {
    names(&[place]).pop().unwrap_or_default()
}

/// What to call places, so that each name is another one and no longer than it has to be. A folder called
/// `skins` says nothing, so the one around it counts.
pub fn names(places: &[&Path]) -> Vec<String> {
    let pieces = |p: &Path| -> Vec<String> {
        let text = p.display().to_string();
        let mut all: Vec<String> =
            text.split(['\\', '/']).filter(|s| !s.is_empty()).map(String::from).collect();
        if all.len() > 1 && all.last().is_some_and(|l| l.eq_ignore_ascii_case("skins")) {
            all.pop();
        }
        all
    };
    let all: Vec<Vec<String>> = places.iter().map(|p| pieces(p)).collect();
    let end = |p: &[String], n: usize| p[p.len().saturating_sub(n)..].join("\\");
    let one = |i: usize| {
        let alone = |n: &usize| {
            let mine = end(&all[i], *n).to_lowercase();
            all.iter().enumerate().all(|(j, p)| j == i || end(p, *n).to_lowercase() != mine)
        };
        end(&all[i], (1..all[i].len()).find(alone).unwrap_or(all[i].len()))
    };
    (0..all.len()).map(one).collect()
}

/// A path without its middle when it is longer than `most` letters. The end tells more than the beginning,
/// so whole folders go behind the drive.
pub fn short(path: &Path, most: usize) -> String {
    let all = path.display().to_string();
    let len = |s: &str| s.chars().count();
    let Some((drive, rest)) = all.split_once('\\').filter(|_| len(&all) > most) else { return all };
    let cuts = rest.match_indices('\\').map(|(i, _)| &rest[i..]);
    let ends: Vec<String> = cuts.map(|end| format!("{drive}\\…{end}")).collect();
    // Better too long than without the name of the folder.
    let least = ends.len().saturating_sub(2);
    ends.iter().enumerate().find(|(i, e)| len(e) <= most || *i == least).map_or(all, |e| e.1.clone())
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
        let good = skin("near/b", "name = 'Good'\nabout = 'Does it'");
        skin("near/C", "nam = 'Bad'\nx = 1");
        skin("far/A", "name = 'Far'");
        std::fs::create_dir_all(place.join("near/no skin")).unwrap();
        let (near, far) = (place.join("near"), place.join("far"));
        // The same place, written in another way.
        let again = PathBuf::from(near.display().to_string().to_uppercase());
        let got = from(&[near.clone(), again, far], &[&good]);
        let got: Vec<Found> = got.into_iter().map(look).collect();
        let brief: Vec<_> = got.iter().map(|f| (&f.folder[..], &f.name[..], f.mistakes)).collect();
        assert_eq!(brief, [("b", "Good", 0), ("C", "", 2), ("A", "Far", 0)]);
        assert_eq!((&got[0].about[..], got[0].place()), ("Does it", near.as_path()));
        assert_eq!((got[0].tile.is_some(), got[1].tile), (true, None));
        // Another one is chosen: everything stays where it is.
        let mut places = vec![near.clone()];
        let before = list(&mut places, &good, &[]);
        places.push(place.join("far"));
        let after = list(&mut places, &place.join("far/A/skin.toml"), std::slice::from_ref(&good));
        assert_eq!(after[..before.len()], before);
        assert_eq!(after.last().unwrap().name, "Far");
        std::fs::remove_dir_all(place).unwrap();
    }

    #[test]
    fn places_have_names_that_differ() {
        let of = |all: &[&str]| names(&all.iter().map(Path::new).collect::<Vec<_>>());
        assert_eq!(of(&[r"E:\Reshell\skins", r"C:\try\skins"]), ["Reshell", "try"]);
        assert_eq!(of(&[r"E:\a\Reshell\skins", r"C:\b\reshell\skins"]), [r"a\Reshell", r"b\reshell"]);
        assert_eq!(of(&[r"E:\mine", r"E:\skins", "skins", ""]), ["mine", "E:", "skins", ""]);
        // One that is the end of another.
        assert_eq!(of(&[r"E:\b\skins", r"E:\a\b\skins"]), [r"E:\b", r"a\b"]);
    }

    #[test]
    fn a_long_path_keeps_its_end() {
        let p = Path::new(r"C:\Users\somebody\things\skins\quick\skin.toml");
        assert_eq!(short(p, 60), p.display().to_string());
        assert_eq!(short(p, 36), r"C:\…\things\skins\quick\skin.toml");
        assert_eq!(short(p, 5), r"C:\…\quick\skin.toml");
        assert_eq!(short(Path::new("skin.toml"), 3), "skin.toml");
    }

    #[test]
    fn a_tile_has_the_colours_of_the_skin() {
        let tile = |text: &str| {
            let t = Tile::of(&reshell_skin::parse(text).unwrap());
            [t.paper, t.ink, t.accent].map(|c| c.hex())
        };
        let skin = "[colors]\npaper='#102030cc'\nink='#eeeeee'\nhot='#ff2040'\nfaint='#00ff0010'\n\
                    [panel.a]\nbackground='paper'\ntext_color='ink'\n";
        assert_eq!(tile(skin), ["#102030", "#eeeeee", "#ff2040"]);
        // Without a colour that stands out it is the one of the text, and nothing is needed at all.
        let plain = tile("[panel.a]\n");
        assert_eq!((&plain[1][..], &plain[2][..]), ("#ffffff", "#ffffff"));
        assert_eq!(tile(""), plain);
    }
}
