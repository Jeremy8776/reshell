//! Whether a file is a font, before Windows sees any of it. A font can come with the package of a stranger, so its
//! head and its table of contents have to be right: every table lies inside the file, none is there twice, and those
//! without which no letter can be painted are there. What is in the tables is for DirectWrite, which checks it itself.
use std::collections::BTreeSet;

/// Of one file.
pub const MOST_BYTES: u64 = 16 << 20;

/// More tables than this has no font. The largest ones have about thirty.
const MOST_TABLES: usize = 64;
const NEEDED: [&[u8; 4]; 6] = [b"cmap", b"head", b"hhea", b"hmtx", b"maxp", b"name"];

/// By its name.
pub fn is_font(name: &str) -> bool {
    let end = name.rsplit_once('.').map(|e| e.1.to_lowercase());
    end.is_some_and(|e| matches!(&e[..], "ttf" | "otf"))
}

fn number(b: &[u8], at: usize) -> Option<u32> {
    Some(u32::from_be_bytes(b.get(at..at + 4)?.try_into().ok()?))
}

/// `Err` says what is wrong, to go on after the name of the file.
pub fn looked_at(b: &[u8]) -> Result<(), &'static str> {
    const BROKEN: &str = "is damaged, or no font";
    if b.len() as u64 > MOST_BYTES {
        return Err("is larger than 16 MB");
    }
    match b.get(..4).ok_or(BROKEN)? {
        [0, 1, 0, 0] | b"true" | b"OTTO" => {}
        b"ttcf" => return Err("has several fonts in it, and a skin can only bring files with one"),
        b"wOFF" | b"wOF2" => {
            return Err("is made for websites. Bring the .ttf or .otf file of the same font");
        }
        _ => return Err(BROKEN),
    }
    let count = b.get(4..6).map(|n| usize::from(u16::from_be_bytes([n[0], n[1]]))).ok_or(BROKEN)?;
    if !(1..=MOST_TABLES).contains(&count) {
        return Err(BROKEN);
    }
    let mut seen = BTreeSet::new();
    for i in 0..count {
        let at = 12 + i * 16;
        let tag: [u8; 4] = b.get(at..at + 4).and_then(|t| t.try_into().ok()).ok_or(BROKEN)?;
        let (from, long) = number(b, at + 8).zip(number(b, at + 12)).ok_or(BROKEN)?;
        let (from, end) = (u64::from(from), u64::from(from) + u64::from(long));
        if from < (12 + count * 16) as u64 || end > b.len() as u64 || !seen.insert(tag) {
            return Err(BROKEN);
        }
        // The head has a sign of its own.
        if &tag == b"head" && (long < 54 || number(b, from as usize + 12) != Some(0x5f0f_3cf5)) {
            return Err(BROKEN);
        }
    }
    let has = |t: &[u8; 4]| seen.contains(t);
    let drawn = has(b"glyf") && has(b"loca") || has(b"CFF ") || has(b"CFF2");
    if NEEDED.iter().all(|t| has(t)) && drawn { Ok(()) } else { Err("has no letters that can be painted") }
}

#[cfg(test)]
pub mod tests {
    use super::*;

    /// Something with the head and the tables of a font, and nothing in them. Only this check takes it for one.
    pub fn made_up() -> Vec<u8> {
        with(&[b"cmap", b"glyf", b"head", b"hhea", b"hmtx", b"loca", b"maxp", b"name"])
    }

    fn with(tables: &[&[u8; 4]]) -> Vec<u8> {
        let mut b = vec![0, 1, 0, 0, 0, tables.len() as u8, 0, 0, 0, 0, 0, 0];
        let start = 12 + tables.len() * 16;
        for (i, t) in tables.iter().enumerate() {
            b.extend_from_slice(*t);
            b.extend([0; 4]);
            b.extend(((start + i * 56) as u32).to_be_bytes());
            b.extend(56u32.to_be_bytes());
        }
        for t in tables {
            let mut data = [0u8; 56];
            if *t == b"head" {
                data[12..16].copy_from_slice(&[0x5f, 0x0f, 0x3c, 0xf5]);
            }
            b.extend(data);
        }
        b
    }

    #[test]
    fn a_font_is_known_by_its_table_of_contents() {
        assert_eq!(looked_at(&made_up()), Ok(()));
        let few = with(&[b"cmap", b"head", b"hhea", b"hmtx", b"maxp", b"name"]);
        assert!(looked_at(&few).unwrap_err().contains("no letters"));
        let twice = with(&[b"cmap", b"cmap", b"glyf", b"head", b"hhea", b"hmtx", b"loca", b"maxp", b"name"]);
        assert!(looked_at(&twice).is_err());
    }

    #[test]
    fn nothing_that_only_looks_like_one_gets_through() {
        let good = made_up();
        for short in 0..good.len() {
            assert!(looked_at(&good[..short]).is_err(), "cut off after {short}");
        }
        // A table that goes on past the end, also when that is more than a number can hold.
        for far in [good.len() as u32, u32::MAX] {
            let mut b = good.clone();
            b[12 + 12..12 + 16].copy_from_slice(&far.to_be_bytes());
            assert!(looked_at(&b).is_err());
        }
        let mut b = good.clone();
        b[4] = 255;
        assert!(looked_at(&b).is_err(), "far too many tables");
        for (head, says) in [(b"wOF2", "websites"), (b"ttcf", "several"), (b"MZ\0\0", "no font")] {
            let mut b = good.clone();
            b[..4].copy_from_slice(head);
            assert!(looked_at(&b).unwrap_err().contains(says));
        }
        assert!(looked_at(&vec![0; MOST_BYTES as usize + 1]).unwrap_err().contains("16 MB"));
        assert!(is_font("A.TTF") && is_font("b.otf") && !is_font("c.woff2") && !is_font("ttf"));
    }

    #[test]
    fn the_fonts_of_windows_are_fonts() {
        let folder = std::path::PathBuf::from(std::env::var_os("WINDIR").unwrap()).join("Fonts");
        for f in ["arial.ttf", "ariali.ttf", "SegUIVar.ttf"] {
            if let Ok(b) = std::fs::read(folder.join(f)) {
                assert_eq!(looked_at(&b), Ok(()), "{f}");
            }
        }
    }
}
