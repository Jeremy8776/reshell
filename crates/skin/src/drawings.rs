//! Where drawings (`.svg`) are used in a skin, and whether they can be. What may be in one is up to `svg`.
use crate::check::parts_of;
use crate::live::Files;
use crate::props::Props;
use crate::read::Seen;
use crate::reader::{Problem, Problems, Reader};
use crate::skin::{Kind, Part, Skin};
use crate::svg::is_drawing;
use std::collections::BTreeSet;

/// Every set of settings of a part.
fn sets(p: &Part) -> impl Iterator<Item = &Props> {
    let more = p.when.iter().map(|w| &w.1);
    std::iter::once(&p.base).chain(more).chain(&p.new).chain(&p.gone)
}

/// Only a drawing can take a colour. A photo would become one plain box.
pub(crate) fn check(rd: &Reader, skin: &Skin, seen: &Seen) {
    for (p, at) in skin.parts.iter().zip(&seen.parts) {
        let drawn = || sets(p).filter_map(|s| s.file.as_ref()).any(|f| is_drawing(f));
        if matches!(p.kind, Kind::Image { .. }) && sets(p).any(|s| s.color.is_some()) && !drawn() {
            rd.report(*at, "color only works for a drawing, such as file = \"heart.svg\"");
        }
    }
}

/// The mistakes in the drawings that this skin shows. One that is not there is as empty as any other picture that is missing.
pub(crate) fn wrong(skin: &Skin, read: &Files) -> Result<(), Problems> {
    let shown: BTreeSet<usize> = (0..skin.panels.len()).flat_map(|p| parts_of(skin, p)).collect();
    let files = shown.iter().flat_map(|p| sets(&skin.parts[*p])).filter_map(|s| s.file.as_ref());
    let files: BTreeSet<&String> = files.filter(|f| is_drawing(f)).collect();
    let of = |name: &&String| {
        let found = read.drawings.iter().find(|d| d.0.eq_ignore_ascii_case(name))?;
        Some(Problem { file: (*name).clone(), ..found.1.clone()? })
    };
    let all: Vec<Problem> = files.iter().filter_map(of).collect();
    if all.is_empty() { Ok(()) } else { Err(Problems(all)) }
}
