//! What may be in a package: only the kinds of file that a skin is made of, each in its place, and not too much of it.
//!
//! In front of all of them is the folder of the package. `docs/SHARING.md` has the same as a drawing.
//!
//! Invariant: a name that passes here can be put behind a folder of ours and leads to a new file inside it, on every Windows. So it
//! has no way up, no drive, no stream, no name of a device, and is not there twice in other letters.
use super::{ICON, PACK, SKIN, THEME};
use crate::fonts::own::FOLDER as FONTS;
use crate::fonts::shape::{self, is_font};
use crate::render::SAMPLE;
use reshell_files::unzip::Entry;
use reshell_skin::MAX_BYTES;
use reshell_skin::svg::{self, MOST_DRAWING};
use std::collections::HashSet;

/// Folders count as well.
pub const MOST_FILES: usize = 600;
/// Unpacked, all together. The package itself may not be larger either.
pub const MOST_IN_ALL: usize = 64 << 20;
const MOST_PICTURE: usize = 16 << 20;
const MOST_SKINS: usize = 50;
/// Letters of one name.
const LONGEST: usize = 80;
/// What stands for nothing but itself.
const SIGNS: &str = " -_.,()[]+&'!@#~";
/// Windows takes these for devices, whatever comes after a dot.
const DEVICES: [&str; 6] = ["con", "prn", "aux", "nul", "conin$", "conout$"];
/// Texts for people, with or without an ending. Many free fonts come with their licence in a file called `OFL.txt`.
const TEXTS: [&str; 5] = ["readme", "licence", "license", "credits", "ofl"];

pub fn ending(name: &str) -> String {
    name.rsplit_once('.').map(|n| n.1.to_lowercase()).unwrap_or_default()
}

/// Whether it counts only as a whole, and not line by line as a text does.
pub fn is_whole(name: &str) -> bool {
    is_picture(name) || is_drawing(name) || is_font(name)
}

pub fn is_picture(name: &str) -> bool {
    matches!(&ending(name)[..], "png" | "jpg" | "jpeg")
}

pub fn is_drawing(name: &str) -> bool {
    ending(name) == "svg"
}

/// Whether Windows, and a person, take this for what it says.
pub fn sound(part: &str) -> bool {
    let stem = part.split('.').next().unwrap_or_default().trim_end().to_lowercase();
    let mut port = stem.strip_prefix("com").or(stem.strip_prefix("lpt")).unwrap_or_default().chars();
    // Also the raised digits, which Windows counts among them.
    let port = port.next().is_some_and(|c| c.is_numeric()) && port.next().is_none();
    part.chars().all(|c| c.is_alphanumeric() || SIGNS.contains(c))
        && (1..=LONGEST).contains(&part.chars().count())
        && !part.starts_with([' ', '.'])
        && !part.ends_with([' ', '.'])
        && !DEVICES.contains(&&stem[..])
        && !port
}

/// Whether a file of this name belongs into a package. `several`: with a pack in it.
pub fn belongs(name: &str, several: bool) -> bool {
    let parts: Vec<&str> = name.split('/').collect();
    parts.iter().all(|p| sound(p))
        && match &parts[..] {
            [PACK] => true,
            [ICON] if several => true,
            [one] if several => is_text(one),
            ["themes", _, one] => in_theme(one),
            [_, inner @ ..] if several => in_skin(inner),
            inner => !several && in_skin(inner),
        }
}

fn in_skin(parts: &[&str]) -> bool {
    match parts {
        [SKIN | SAMPLE] => true,
        [one] => ending(one) == "luau" || is_picture(one) || is_drawing(one) || is_font(one) || is_text(one),
        ["themes", _, one] => in_theme(one),
        _ => false,
    }
}

fn in_theme(name: &str) -> bool {
    name == THEME || is_picture(name)
}

/// Whether it belongs into the folder with the fonts of a pack.
pub fn with_fonts(name: &str) -> bool {
    is_font(name) || is_text(name)
}

fn is_text(name: &str) -> bool {
    let name = name.to_lowercase();
    let (stem, kind) = name.split_once('.').unwrap_or((&name, "txt"));
    TEXTS.contains(&stem) && matches!(kind, "txt" | "md")
}

/// The whole list, before anything is unpacked.
pub fn fit(all: &[Entry], several: bool) -> Result<(), String> {
    let (mut been, mut room) = (HashSet::new(), MOST_IN_ALL);
    // One called like that can also be a skin.
    let shared = several && !all.iter().any(|e| e.name == format!("{FONTS}/{SKIN}"));
    for e in all {
        let odd =
            shared && e.name.split_once('/').is_some_and(|(folder, one)| folder == FONTS && !with_fonts(one));
        if odd || !belongs(&e.name, several) {
            // It can be anything, so it is shown with nothing in it that turns the sentence round.
            let name: String = e.name.escape_debug().take(LONGEST).collect();
            return Err(format!(
                "there is something in it that no skin needs, or in the wrong place: {name}"
            ));
        }
        if !been.insert(e.name.to_lowercase()) {
            return Err(format!("{} is in it twice", e.name));
        }
        let most = match () {
            _ if is_font(&e.name) => shape::MOST_BYTES as usize,
            _ if is_picture(&e.name) => MOST_PICTURE,
            _ if is_drawing(&e.name) => MOST_DRAWING,
            _ => MAX_BYTES,
        };
        if e.size > most {
            return Err(format!("{} is larger than {} KB", e.name, most >> 10));
        }
        room =
            room.checked_sub(e.size).ok_or(format!("there is more than {} MB in it", MOST_IN_ALL >> 20))?;
    }
    if !several {
        return Ok(());
    }
    let folders = all.iter().filter_map(|e| e.name.split_once('/')).map(|n| n.0);
    let folders: HashSet<&str> = folders.filter(|f| *f != "themes" && !(shared && *f == FONTS)).collect();
    if let Some(f) = folders.iter().find(|f| !all.iter().any(|e| e.name == format!("{f}/{SKIN}"))) {
        return Err(format!("there is no {SKIN} in {f}"));
    }
    match folders.len() {
        0 => Err("there is no skin in it".into()),
        n if n > MOST_SKINS => Err(format!("there are {n} skins in it, and {MOST_SKINS} is the most")),
        _ => Ok(()),
    }
}

/// A picture begins as pictures of its kind do. Windows would look at what is in it and not at its name, and then use any of the
/// many readers that programs have added to it. A drawing goes through the same check as when it is shown, also one that no
/// skin in the package shows: a browser would do what is in it. So does a font, because Windows reads all of it.
pub fn is_what_it_says(name: &str, bytes: &[u8]) -> Result<(), String> {
    if is_font(name) {
        return shape::looked_at(bytes).map_err(|why| format!("{name} {why}"));
    }
    let good = match &ending(name)[..] {
        "svg" => {
            return svg::drawing(bytes)
                .map(drop)
                .map_err(|p| format!("the drawing {name} cannot be used. {p}"));
        }
        "png" => bytes.starts_with(b"\x89PNG\r\n\x1a\n"),
        "jpg" | "jpeg" => bytes.starts_with(b"\xFF\xD8\xFF"),
        _ => std::str::from_utf8(bytes).is_ok_and(|t| !t.contains('\0')),
    };
    if good { Ok(()) } else { Err(format!("{name} is not what its name says")) }
}
