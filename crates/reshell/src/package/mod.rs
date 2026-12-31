//! A package: one file with a skin or a pack of skins in it, to be passed on. It is a ZIP file called `.reskin`, with a `pack.toml`
//! that says what it is, whose, which version, and what others may do with it. `docs/SHARING.md` tells people about it.
//!
//! `rules.rs` says what may be in one, `make.rs` makes one out of a folder, `install.rs` puts one among the skins, `renew.rs` puts a
//! new version in the place of the old one, and `record.rs` remembers what was installed.
//!
//! Invariants:
//! - A package is a stranger's. All of it is read and checked here before a single byte of it gets to the disk.
//! - One thing that does not belong there refuses the whole package. Nothing is left out in silence, or a person would have
//!   something else than what they were shown.
//! - Our own packages go through the same check, so whatever Reshell makes, Reshell takes.
mod install;
mod make;
mod record;
mod renew;
mod rules;

pub use install::{install, plain_name};
pub use make::{Made, file_name, keep, make, said_by};
pub use renew::{Older, older, update};
pub use rules::{belongs, is_drawing, is_whole, sound};

use crate::fonts::{self, shape};
use crate::permit::{self, Wish};
use crate::scripts;
use crate::update::Version;
use reshell_files::unzip;
use reshell_skin::{Files, LiveSkin, Pack, Skin, Theme};
use std::collections::{BTreeMap, BTreeSet};
use std::io::Read;
use std::path::{Path, PathBuf};

/// The ending of its name.
pub const ENDING: &str = "reskin";
/// Says what a pack is, beside its skins.
pub const PACK: &str = "pack.toml";
const SKIN: &str = "skin.toml";
const THEME: &str = "theme.toml";
/// What a skin looks like, for the control panel.
const PICTURE: &str = "preview.png";
/// The icon of a pack, beside its `pack.toml`. It is a file and no line in there, so a pack says the same with it and without.
const ICON: &str = "icon.png";

/// What came out of a package. It is sound, and nothing of it is on the disk yet.
pub struct Package {
    pub pack: Pack,
    /// By name, with `/` between folders.
    files: BTreeMap<String, Vec<u8>>,
    /// Several skins are a pack, each in a folder of its own. One that comes alone has none.
    pub several: bool,
    pub skins: Vec<Inside>,
}

/// One skin in it.
pub struct Inside {
    /// Empty when it comes alone.
    pub folder: String,
    live: LiveSkin,
}

/// Whether this is the name of a package.
pub fn is_package(file: &Path) -> bool {
    file.extension().is_some_and(|e| e.eq_ignore_ascii_case(ENDING))
}

/// The icon in the folder of a pack. One that is no picture counts as none: the pack is there all the same.
pub fn icon_in(pack: &Path) -> Option<PathBuf> {
    let icon = pack.join(ICON);
    let mut first = [0; 8];
    std::fs::File::open(&icon).and_then(|mut f| f.read_exact(&mut first)).ok()?;
    rules::is_what_it_says(ICON, &first).is_ok().then_some(icon)
}

pub fn open(file: &Path) -> Result<Package, String> {
    let mut all = vec![];
    let from = std::fs::File::open(file).map_err(|e| format!("The package cannot be read: {e}"))?;
    let most = rules::MOST_IN_ALL as u64;
    from.take(most + 1).read_to_end(&mut all).map_err(|e| format!("The package cannot be read: {e}"))?;
    if all.len() as u64 > most {
        return Err(format!("This package is larger than {} MB, which no skin needs.", most >> 20));
    }
    read(&all).map_err(|e| format!("This package cannot be used: {e}"))
}

/// The same for its bytes.
fn read(all: &[u8]) -> Result<Package, String> {
    let list = unzip::list(all, rules::MOST_FILES)?;
    let several = !list.iter().any(|e| e.name == SKIN);
    rules::fit(&list, several)?;
    // First what it is. One that was made for a newer Reshell can be right and still look wrong here.
    let about = list.iter().find(|e| e.name == PACK).ok_or(format!("there is no {PACK} in it"))?;
    let pack = Pack::read(&Ok(unzip::unpack(all, about)?)).map_err(|p| format!("{PACK} in it: {p}"))?;
    if let Some(lack) = pack.lacks() {
        return Err(format!("{PACK} in it does not say enough. {lack}"));
    }
    if !pack.reshell.is_empty() {
        let needs = Version::of_release(&pack.reshell);
        let needs = needs.ok_or(format!("\"{}\" is no version of Reshell", permit::name(&pack.reshell)))?;
        if needs > Version::mine() {
            return Err(format!("it needs Reshell {needs} or newer, and this is {}", Version::mine()));
        }
    }
    let mut files = BTreeMap::new();
    for e in &list {
        let bytes = unzip::unpack(all, e)?;
        rules::is_what_it_says(&e.name, &bytes)?;
        files.insert(e.name.clone(), bytes);
    }
    for (name, bytes) in files.iter().filter(|f| last(f.0) == THEME) {
        Theme::read(&Ok(bytes.clone())).map_err(|p| format!("the theme {name} has mistakes:\n{p}"))?;
    }
    let mut skins = vec![];
    for name in files.keys().filter(|n| last(n) == SKIN) {
        let folder = name.strip_suffix(SKIN).unwrap_or_default();
        skins.push(inside(&files, folder)?);
    }
    Ok(Package { pack, files, several, skins })
}

fn last(name: &str) -> &str {
    name.rsplit_once('/').map_or(name, |n| n.1)
}

/// The skin in this folder, which ends with `/` if it is not empty, read as if it were to be shown.
fn inside(files: &BTreeMap<String, Vec<u8>>, folder: &str) -> Result<Inside, String> {
    let its = files.iter().filter_map(|(n, b)| Some((n.strip_prefix(folder)?, b)));
    let its: BTreeMap<&str, &Vec<u8>> = its.filter(|f| !f.0.contains('/')).collect();
    let mut read = Files::only(its.get(SKIN).map(|b| b.to_vec()).ok_or(format!("{SKIN} is missing")));
    for (name, bytes) in &its {
        if rules::ending(name) == "luau" {
            read.scripts.insert(name.to_string(), Ok(bytes.to_vec()));
        } else if rules::is_drawing(name) {
            // It would not have come so far with a mistake.
            read.pictures.insert(name.to_string(), 1);
            read.drawings.insert(name.to_string(), None);
        } else if rules::is_picture(name) {
            read.pictures.insert(name.to_string(), 1);
        }
    }
    let mut live = LiveSkin::new(Skin::default());
    live.offer(read, &reshell_script::check);
    let folder = folder.trim_end_matches('/');
    match live.problems() {
        Some(p) => {
            let which = if folder.is_empty() { "the skin".into() } else { format!("the skin in {folder}") };
            Err(format!("{which} has mistakes, or was made for a newer Reshell:\n{p}"))
        }
        None => Ok(Inside { folder: folder.into(), live }),
    }
}

impl Package {
    /// The picture that its maker has put beside this skin.
    pub fn picture(&self, skin: &Inside) -> Option<&[u8]> {
        let name = if skin.folder.is_empty() { PICTURE.into() } else { format!("{}/{PICTURE}", skin.folder) };
        self.files.get(&name).map(Vec::as_slice)
    }

    /// The icon of the whole pack. A skin that comes alone has only its picture.
    pub fn icon(&self) -> Option<&[u8]> {
        self.files.get(ICON).filter(|_| self.several).map(Vec::as_slice)
    }

    /// The names of the font files in it, each once.
    pub fn fonts(&self) -> Vec<&str> {
        let all: BTreeSet<&str> = self.files.keys().map(|n| last(n)).filter(|n| shape::is_font(n)).collect();
        all.into_iter().collect()
    }

    /// The fonts that this skin names and that are not in here.
    fn lacks(&self, skin: &Inside) -> Vec<String> {
        let near = if skin.folder.is_empty() { String::new() } else { format!("{}/", skin.folder) };
        let shared = format!("{}/", fonts::own::FOLDER);
        let of = |folder: &str| -> Vec<(PathBuf, &[u8])> {
            let its = |n: &str| n.strip_prefix(folder).is_some_and(|n| !n.contains('/') && shape::is_font(n));
            self.files.iter().filter(|f| its(f.0)).map(|(n, b)| (n.into(), &b[..])).collect()
        };
        let folders = [Some(of(&near)), self.several.then(|| of(&shared))];
        fonts::not_among(skin.live.skin(), &folders.into_iter().flatten().collect::<Vec<_>>())
    }

    /// Run the scripts of all skins once, with nothing in reach, to find what goes wrong in them.
    pub fn try_out(&self) -> Result<(), String> {
        for s in &self.skins {
            if let Some(p) = scripts::try_out(s.live.skin(), s.live.scripts()) {
                return Err(format!("A script of the skin \"{}\" does not work:\n{p}", s.name()));
            }
        }
        Ok(())
    }

    /// All that there is to know about it, for a terminal.
    pub fn told(&self) -> String {
        let p = &self.pack;
        let mut out = format!(
            "{}, by {}\nVersion {}, licence: {}\n",
            permit::name(&p.name),
            permit::name(&p.author),
            permit::name(&p.version),
            permit::name(&p.licence)
        );
        let fonts = self.fonts();
        if !fonts.is_empty() {
            out += &format!("It brings fonts, which only it uses: {}\n", fonts.join(", "));
        }
        for s in &self.skins {
            out += &format!("\n{}\n", s.name());
            let wants = s.wants();
            if wants.is_empty() {
                out += "  It asks for nothing.\n";
            }
            wants.iter().for_each(|w| out += &format!("  It will ask to {w}\n"));
            s.online().iter().for_each(|o| out += &format!("  {o}\n"));
            for f in self.lacks(s) {
                out += &format!(
                    "  It uses the font \"{}\", which is not in the package. Where nobody has installed that, the Windows font takes its place.\n",
                    permit::name(&f)
                );
            }
        }
        out
    }
}

impl Inside {
    pub fn name(&self) -> String {
        permit::name(&self.live.skin().name)
    }

    /// In the words of its maker.
    pub fn about(&self) -> &str {
        &self.live.skin().about
    }

    /// What it will want to do once it is on.
    pub fn wishes(&self) -> Vec<Wish> {
        Wish::all(self.live.skin())
    }

    /// The same, one line for each thing.
    pub fn wants(&self) -> Vec<String> {
        self.wishes().iter().flat_map(Wish::lines).collect()
    }

    /// What there is to know about it when it goes online.
    pub fn online(&self) -> Option<String> {
        let mut needs = self.live.skin().needs();
        self.live.scripts().values().for_each(|s| needs.add(reshell_script::needs(s)));
        permit::online(self.live.skin(), &needs)
    }
}

#[cfg(test)]
mod tests;
