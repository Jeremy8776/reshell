//! Makes the pictures of files that a list shows large: what is in them, or the large icon of their kind. For the first,
//! Windows calls code that other programs have brought along, which is why it happens in here.
//!
//! Reshell writes one line for each picture and gets one answer, in the same order: width, height, and the pixels. A width
//! of 0 says that there is none.
//!
//! Invariants:
//! - Of a file that is only online, or that stands for another one, there is no picture. See `preview/trust.rs`.
//! - It ends when Reshell does, because then nobody writes any more.
use crate::events::Image;
use crate::file_icons;
use crate::preview;
use std::io::{BufRead, Read, Result, Write};
use std::path::{Path, PathBuf};

/// Nothing that is asked for is larger.
const LARGEST: u32 = 1024;

/// What to make a picture of.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Of {
    /// What is in this file.
    Inside(PathBuf),
    /// The icon of this file or folder alone.
    Icon(PathBuf),
    /// The one of all files with this ending, or of folders.
    Ending(String),
    Folder,
}

/// `None`: nobody can write that down, so there is no picture of it.
pub fn line(of: &Of, pixels: u32) -> Option<String> {
    let (how, what) = match of {
        Of::Inside(p) => ("inside", p.to_str()?),
        Of::Icon(p) => ("icon", p.to_str()?),
        Of::Ending(e) => ("ending", &e[..]),
        Of::Folder => ("folder", ""),
    };
    // Windows allows neither of them in a name.
    (!what.contains(['\n', '\r', '\t'])).then(|| format!("{pixels}\t{how}\t{what}\n"))
}

fn parse(line: &str) -> Option<(Of, u32)> {
    let mut all = line.trim_end_matches(['\r', '\n']).splitn(3, '\t');
    let pixels = all.next()?.parse().ok().filter(|p| (1..=LARGEST).contains(p))?;
    let (how, what) = (all.next()?, all.next()?);
    let of = match how {
        "inside" => Of::Inside(what.into()),
        "icon" => Of::Icon(what.into()),
        "ending" => Of::Ending(what.into()),
        "folder" => Of::Folder,
        _ => return None,
    };
    Some((of, pixels))
}

pub fn write(to: &mut impl Write, image: Option<&Image>) -> Result<()> {
    let (w, h) = image.map_or((0, 0), |i| (i.w, i.h));
    to.write_all(&w.to_le_bytes())?;
    to.write_all(&h.to_le_bytes())?;
    to.write_all(image.map_or(&[], |i| &i.bgra))?;
    to.flush()
}

/// The next answer. An error when there will be none.
pub fn read(from: &mut impl Read) -> Result<Option<Image>> {
    let mut number = || {
        let mut b = [0; 4];
        from.read_exact(&mut b).map(|_| u32::from_le_bytes(b))
    };
    let (w, h) = (number()?, number()?);
    if w == 0 || h == 0 {
        return Ok(None);
    }
    if w > LARGEST || h > LARGEST {
        return Err(std::io::ErrorKind::InvalidData.into());
    }
    let mut bgra = vec![0; (w * h * 4) as usize];
    from.read_exact(&mut bgra)?;
    Ok(Some(Image { w, h, bgra }))
}

/// Until Reshell has no more to ask.
pub fn work() -> Result<()> {
    let (mut from, mut to) = (std::io::stdin().lock(), std::io::stdout().lock());
    let mut line = String::new();
    while from.read_line(&mut line)? > 0 {
        let image = parse(&line).and_then(|(of, pixels)| make(&of, pixels));
        write(&mut to, image.as_ref())?;
        line.clear();
    }
    Ok(())
}

fn make(of: &Of, pixels: u32) -> Option<Image> {
    let side = pixels as i32;
    match of {
        Of::Inside(p) => preview::picture_of(p, (side, side)),
        Of::Icon(p) => file_icons::large(p, &ending(p), side),
        Of::Ending(e) => file_icons::large_kind(e, false),
        Of::Folder => file_icons::large_kind("", true),
    }
}

fn ending(p: &Path) -> String {
    p.extension().map(|e| e.to_string_lossy().to_lowercase()).unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn both_sides_mean_the_same() {
        let all = [
            Of::Inside(r"C:\made\ä b.png".into()),
            Of::Icon(r"C:\made\a.exe".into()),
            Of::Ending(String::new()),
            Of::Ending("txt".into()),
            Of::Folder,
        ];
        for of in all {
            assert_eq!(parse(&line(&of, 96).unwrap()), Some((of, 96)));
        }
        for bad in ["", "96", "96\ticon", "0\tfolder\t", "9999\tfolder\t", "96\tdelete\tC:\\a"] {
            assert_eq!(parse(bad), None, "{bad}");
        }
        assert_eq!(line(&Of::Icon("a\nb".into()), 96), None);
    }

    #[test]
    fn answers_come_back_as_they_were() {
        let i = Image { w: 2, h: 1, bgra: (1..=8).collect() };
        let mut pipe = vec![];
        write(&mut pipe, Some(&i)).unwrap();
        write(&mut pipe, None).unwrap();
        write(&mut pipe, Some(&i)).unwrap();
        let mut from = &pipe[..pipe.len() - 1];
        assert_eq!(read(&mut from).unwrap().unwrap().bgra, i.bgra);
        assert!(read(&mut from).unwrap().is_none());
        assert!(read(&mut from).is_err(), "it ended in the middle");
        assert!(read(&mut &[255u8; 8][..]).is_err(), "no picture is as large as that");
    }
}
