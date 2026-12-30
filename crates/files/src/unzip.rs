//! Reads a ZIP file that a stranger may have made: only the format, and only the plain part of it that `zip.rs` and the usual
//! programs write. It works on bytes and touches no disk.
//!
//! Invariants:
//! - What is odd is refused, never guessed at: two readings of one file are how a check gets fooled. So the list at the end and
//!   the head of each file have to agree, no two files share bytes, and nothing stands before the first or after the last.
//! - Nothing is unpacked before its name and its size are known, and never more than the size that the list gave. So a small file
//!   that unpacks to a huge one costs nothing.
use crate::zip::sum_of;
use miniz_oxide::inflate::decompress_to_vec_with_limit;
use std::ops::Range;

/// One file in it. Its name is as it stands there: whoever makes a path out of it looks at it first.
#[derive(Clone, Debug, PartialEq)]
pub struct Entry {
    pub name: String,
    /// Unpacked, in bytes, as the list says.
    pub size: usize,
    /// Where it lies in the archive, packed.
    at: Range<usize>,
    pressed: bool,
    sum: u32,
}

const NO_ZIP: &str = "it is no ZIP file, or it is not whole";
const ODD: &str = "it is a kind of ZIP file that is not read here";
const HEAD: usize = 30;
const LINE: usize = 46;
const END: usize = 22;
/// Encrypted, patched, or with its names hidden.
const REFUSED: u16 = 1 | 1 << 5 | 1 << 6 | 1 << 13;
const UTF8: u16 = 1 << 11;

struct Bytes<'a>(&'a [u8]);

impl<'a> Bytes<'a> {
    fn cut(&self, at: usize, long: usize) -> Result<&'a [u8], String> {
        at.checked_add(long).and_then(|end| self.0.get(at..end)).ok_or_else(|| NO_ZIP.into())
    }
    fn n2(&self, at: usize) -> Result<usize, String> {
        self.cut(at, 2).map(|b| u16::from_le_bytes([b[0], b[1]]).into())
    }
    fn n4(&self, at: usize) -> Result<u32, String> {
        self.cut(at, 4).map(|b| u32::from_le_bytes([b[0], b[1], b[2], b[3]]))
    }
    fn long(&self, at: usize) -> Result<usize, String> {
        self.n4(at)?.try_into().map_err(|_| ODD.into())
    }
}

/// All files in it, not more than `most`. Folders are left out: a file says itself where it belongs.
pub fn list(archive: &[u8], most: usize) -> Result<Vec<Entry>, String> {
    let b = Bytes(archive);
    let end = archive.len().checked_sub(END).ok_or(NO_ZIP)?;
    if b.n4(end)? != 0x0605_4b50 || b.n2(end + 20)? != 0 {
        return Err(NO_ZIP.into());
    }
    let (count, long, begin) = (b.n2(end + 10)?, b.long(end + 12)?, b.long(end + 16)?);
    if b.n4(end + 4)? != 0 || b.n2(end + 8)? != count || begin.checked_add(long) != Some(end) {
        return Err(ODD.into());
    }
    if count > most {
        return Err(format!("there are {count} files in it, and {most} is the most"));
    }
    let (mut at, mut out, mut taken) = (begin, vec![], vec![]);
    for _ in 0..count {
        let (entry, whole, next) = line(&b, at, begin)?;
        taken.push(whole);
        if let Some(e) = entry {
            out.push(e);
        }
        at = next;
    }
    taken.sort_by_key(|t| t.start);
    let apart = taken.windows(2).all(|t| t[0].end <= t[1].start);
    if at != end || !apart || taken.first().is_some_and(|t| t.start != 0) {
        return Err(ODD.into());
    }
    Ok(out)
}

/// A file of the list at `at`, all the bytes that belong to it, and where the next line begins. `None`: it is a folder.
fn line(b: &Bytes, at: usize, begin: usize) -> Result<(Option<Entry>, Range<usize>, usize), String> {
    if b.n4(at)? != 0x0201_4b50 {
        return Err(NO_ZIP.into());
    }
    let (flags, method) = (b.n2(at + 8)? as u16, b.n2(at + 10)?);
    let (sum, packed, size) = (b.n4(at + 16)?, b.n4(at + 20)?, b.n4(at + 24)?);
    let (name_long, extra, note) = (b.n2(at + 28)?, b.n2(at + 30)?, b.n2(at + 32)?);
    let head = b.long(at + 42)?;
    let bytes = b.cut(at + LINE, name_long)?;
    let name = std::str::from_utf8(bytes).map_err(|_| ODD)?;
    // Without this flag the letters could be those of any old code page.
    let known = name.is_ascii() || flags & UTF8 != 0;
    // These stand for numbers that have no room here, in files far larger than any of ours.
    let large = [packed, size].contains(&u32::MAX);
    if flags & REFUSED != 0 || !known || large || b.n2(at + 34)? != 0 || ![0, 8].contains(&method) {
        return Err(ODD.into());
    }
    // The head in front of the file has to say the same. Its sizes may be missing there.
    if b.n4(head)? != 0x0403_4b50 || b.n2(head + 8)? != method || b.n2(head + 6)? as u16 & REFUSED != 0 {
        return Err(ODD.into());
    }
    if b.n2(head + 26)? != name_long || b.cut(head + HEAD, name_long)? != bytes {
        return Err(ODD.into());
    }
    let first = head + HEAD + name_long + b.n2(head + 28)?;
    let (packed, size) = (packed as usize, size as usize);
    b.cut(first, packed)?;
    if first + packed > begin || method == 0 && packed != size {
        return Err(ODD.into());
    }
    let (whole, next) = (head..first + packed, at + LINE + name_long + extra + note);
    if name.ends_with('/') {
        return if size == 0 { Ok((None, whole, next)) } else { Err(ODD.into()) };
    }
    let entry = Entry { name: name.into(), size, at: first..first + packed, pressed: method == 8, sum };
    Ok((Some(entry), whole, next))
}

/// What is in this file. `archive` is the one that the entry is from.
pub fn unpack(archive: &[u8], e: &Entry) -> Result<Vec<u8>, String> {
    let packed = archive.get(e.at.clone()).ok_or(NO_ZIP)?;
    let out = match e.pressed {
        false => packed.to_vec(),
        true => decompress_to_vec_with_limit(packed, e.size)
            .map_err(|_| format!("\"{}\" in it is damaged, or larger than it says", e.name))?,
    };
    if out.len() != e.size || sum_of(&out) != e.sum {
        return Err(format!("\"{}\" in it is damaged", e.name));
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::zip::Zip;
    use std::io::Cursor;

    fn zip(all: &[(&str, &[u8])]) -> Vec<u8> {
        let mut z = Zip::new(Cursor::new(vec![]));
        for (name, bytes) in all {
            z.file(name, (33, 0), bytes.len() as u64, &mut &bytes[..], &mut |_| true).unwrap();
        }
        z.end().unwrap().into_inner()
    }
    /// Where this first stands in it.
    fn find(all: &[u8], what: &[u8]) -> usize {
        all.windows(what.len()).position(|w| w == what).unwrap()
    }

    #[test]
    fn what_was_packed_comes_out_again() {
        let long = b"the same again and again. ".repeat(500);
        let mut z = Zip::new(Cursor::new(vec![]));
        z.folder("in", (33, 0)).unwrap();
        for (n, b) in [("in/a.txt", &long[..]), ("ü.png", b"\x89PNG"), ("empty.txt", b"")] {
            z.file(n, (33, 0), b.len() as u64, &mut &b[..], &mut |_| true).unwrap();
        }
        let made = z.end().unwrap().into_inner();
        assert!(made.len() < 1000);
        let all = list(&made, 9).unwrap();
        let names: Vec<_> = all.iter().map(|e| (&e.name[..], e.size)).collect();
        assert_eq!(names, [("in/a.txt", long.len()), ("ü.png", 4), ("empty.txt", 0)]);
        assert_eq!(unpack(&made, &all[0]).unwrap(), long);
        assert_eq!(
            (unpack(&made, &all[1]).unwrap(), unpack(&made, &all[2]).unwrap()),
            (b"\x89PNG".to_vec(), vec![])
        );
        assert!(list(&zip(&[]), 9).unwrap().is_empty());
        assert!(list(&made, 3).unwrap_err().contains("3 is the most"), "folders count as well");
    }

    #[test]
    fn half_a_file_or_one_with_more_in_it_is_refused() {
        let made = zip(&[("a.txt", b"some text that is here"), ("b.txt", b"more")]);
        for end in 0..made.len() {
            assert!(list(&made[..end], 9).is_err(), "{end}");
        }
        // Something in front, as in a program that unpacks itself, and something behind.
        assert!(list(&[b"MZ", &made[..]].concat(), 9).is_err());
        assert!(list(&[&made[..], b"x"].concat(), 9).is_err());
    }

    #[test]
    fn no_byte_can_be_changed_to_make_it_crash() {
        let made = zip(&[("a.txt", &b"abc ".repeat(40)), ("b.png", b"more")]);
        let sound = |b: &[u8]| {
            let all = list(b, 9)?;
            all.iter().map(|e| Ok((e.name.clone(), unpack(b, e)?))).collect::<Result<Vec<_>, String>>()
        };
        for i in 0..made.len() {
            for to in [0, 1, 0x7F, 0xFF, made[i] ^ 0x20] {
                let mut b = made.clone();
                b[i] = to;
                if let Ok(all) = sound(&b) {
                    assert!(all[0].1.starts_with(b"abc ") && all[1].1 == b"more", "{i}");
                }
            }
        }
    }

    #[test]
    fn a_file_that_says_two_things_is_refused() {
        let made = zip(&[("a.txt", b"abc"), ("b.txt", b"defg")]);
        // Another name in the head than in the list.
        let mut b = made.clone();
        let at = find(&b, b"a.txt");
        b[at] = b'c';
        assert_eq!(list(&b, 9), Err(ODD.into()));
        // Both lines lead to the same bytes.
        let mut b = made.clone();
        let line = find(&b, &0x0201_4b50_u32.to_le_bytes());
        let second = line + LINE + 5;
        let (first, rest) = b.split_at_mut(second);
        rest[..LINE + 5].copy_from_slice(&first[line..]);
        assert_eq!(list(&b, 9), Err(ODD.into()));
        // Encrypted.
        let mut b = made;
        b[line + 8] |= 1;
        assert_eq!(list(&b, 9), Err(ODD.into()));
    }

    #[test]
    fn nothing_grows_beyond_its_size() {
        let mut made = zip(&[("a.txt", &vec![b'a'; 1 << 20])]);
        let line = find(&made, &0x0201_4b50_u32.to_le_bytes());
        // It says that it is small, and is not.
        made[line + 24..line + 28].copy_from_slice(&100_u32.to_le_bytes());
        let e = &list(&made, 9).unwrap()[0];
        assert_eq!(e.size, 100);
        assert!(unpack(&made, e).unwrap_err().contains("larger than it says"));
    }
}
