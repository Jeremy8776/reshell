//! Writes a ZIP file: only the format, and nothing about where the files come from. Windows has no way to make one that says when
//! it is done, and its `tar.exe` crashes on some names.
//!
//! Invariants:
//! - Names are in UTF-8 and say so, with `/` between folders, so every program reads the same.
//! - Files and archives may be larger than 4 GB, and there may be more than 65,535 of them (ZIP64). Small ones do without that, for
//!   old programs.
use miniz_oxide::deflate::core::{
    CompressorOxide, TDEFLFlush, TDEFLStatus, compress_to_output, create_comp_flags_from_zip_params,
};
use std::io::{Error, ErrorKind, Read, Result, Seek, SeekFrom, Write};

/// What is read at once.
const PIECE: usize = 1 << 18;
/// From this size on a file gets room for large numbers. Packing can make it a little larger than it was.
const LARGE: u64 = 0xF000_0000;
/// The value that stands for "see the large number".
const FULL: u32 = u32::MAX;
const UTF8: u16 = 1 << 11;
/// How hard it tries, from 1 to 10.
const LEVEL: i32 = 6;
/// These are packed already, and trying again only takes time.
const PACKED: [&str; 26] = [
    "7z", "avi", "bz2", "cab", "docx", "flac", "gif", "gz", "heic", "jpeg", "jpg", "m4a", "m4v", "mkv",
    "mov", "mp3", "mp4", "msix", "ogg", "png", "pptx", "rar", "webm", "webp", "xlsx", "zip",
];

struct Entry {
    name: String,
    /// The date and the time as DOS had them.
    when: (u16, u16),
    sum: u32,
    packed: u64,
    whole: u64,
    /// Where it begins in the archive.
    at: u64,
    pressed: bool,
}

impl Entry {
    fn folder(&self) -> bool {
        self.name.ends_with('/')
    }
}

pub struct Zip<W> {
    out: W,
    at: u64,
    all: Vec<Entry>,
}

#[derive(Default)]
struct Bytes(Vec<u8>);

impl Bytes {
    fn b2(mut self, all: &[u16]) -> Bytes {
        all.iter().for_each(|n| self.0.extend(n.to_le_bytes()));
        self
    }
    fn b4(mut self, all: &[u32]) -> Bytes {
        all.iter().for_each(|n| self.0.extend(n.to_le_bytes()));
        self
    }
    fn b8(mut self, all: &[u64]) -> Bytes {
        all.iter().for_each(|n| self.0.extend(n.to_le_bytes()));
        self
    }
}

fn small(n: u64) -> u32 {
    n.try_into().unwrap_or(FULL)
}

impl<W: Write + Seek> Zip<W> {
    /// `out` is empty.
    pub fn new(out: W) -> Zip<W> {
        Zip { out, at: 0, all: vec![] }
    }

    fn put(&mut self, b: &[u8]) -> Result<()> {
        self.at += b.len() as u64;
        self.out.write_all(b)
    }

    fn begin(&mut self, name: String, when: (u16, u16), pressed: bool, large: bool) -> Result<Entry> {
        let e = Entry { name, when, sum: 0, packed: 0, whole: 0, at: self.at, pressed };
        let long = e.name.len().try_into().map_err(|_| Error::from(ErrorKind::InvalidFilename))?;
        let extra: u16 = if large { 20 } else { 0 };
        let size = if large { FULL } else { 0 };
        let mut head = Bytes::default()
            .b4(&[0x0403_4b50])
            .b2(&[version(large), UTF8, u16::from(pressed) * 8, when.1, when.0])
            .b4(&[0, size, size])
            .b2(&[long, extra]);
        head.0.extend(e.name.as_bytes());
        if large {
            head = head.b2(&[1, 16]).b8(&[0, 0]);
        }
        self.put(&head.0)?;
        Ok(e)
    }

    /// `name` has `/` between its parts, and none at the end.
    pub fn folder(&mut self, name: &str, when: (u16, u16)) -> Result<()> {
        let e = self.begin(format!("{name}/"), when, false, false)?;
        self.all.push(e);
        Ok(())
    }

    /// `size`: as far as it is known before. `went` hears how many bytes were read, and false from it stops everything.
    pub fn file(
        &mut self,
        name: &str,
        when: (u16, u16),
        size: u64,
        from: &mut impl Read,
        went: &mut dyn FnMut(u64) -> bool,
    ) -> Result<()> {
        let ending = name.rsplit_once('.').map(|n| n.1.to_lowercase()).unwrap_or_default();
        let pressed = size > 0 && !PACKED.contains(&&ending[..]);
        let large = size >= LARGE;
        let mut e = self.begin(name.into(), when, pressed, large)?;
        let begin = self.at;
        let mut press =
            pressed.then(|| Box::new(CompressorOxide::new(create_comp_flags_from_zip_params(LEVEL, -15, 0))));
        let mut sum = Sum::default();
        let mut buf = vec![0; PIECE];
        loop {
            let n = from.read(&mut buf)?;
            if !went(n as u64) {
                return Err(ErrorKind::Interrupted.into());
            }
            sum.add(&buf[..n]);
            e.whole += n as u64;
            match &mut press {
                Some(p) => self.press(p, &buf[..n])?,
                None => self.put(&buf[..n])?,
            }
            if n == 0 {
                break;
            }
        }
        (e.sum, e.packed) = (sum.done(), self.at - begin);
        if !large && e.whole.max(e.packed) >= FULL.into() {
            return Err(Error::other("it has grown meanwhile"));
        }
        // Only now all of this is known.
        self.out.seek(SeekFrom::Start(e.at + 14))?;
        let sizes = if large { [FULL; 2] } else { [small(e.packed), small(e.whole)] };
        self.out.write_all(&Bytes::default().b4(&[e.sum]).b4(&sizes).0)?;
        if large {
            self.out.seek(SeekFrom::Start(e.at + 30 + e.name.len() as u64 + 4))?;
            self.out.write_all(&Bytes::default().b8(&[e.whole, e.packed]).0)?;
        }
        self.out.seek(SeekFrom::Start(self.at))?;
        self.all.push(e);
        Ok(())
    }

    /// Nothing in `from` is its end.
    fn press(&mut self, p: &mut CompressorOxide, from: &[u8]) -> Result<()> {
        let how = if from.is_empty() { TDEFLFlush::Finish } else { TDEFLFlush::None };
        let mut wrong = None;
        let (status, _) = compress_to_output(p, from, how, |b| {
            wrong = self.put(b).err();
            wrong.is_none()
        });
        match (wrong, status) {
            (Some(e), _) => Err(e),
            (None, TDEFLStatus::Okay | TDEFLStatus::Done) => Ok(()),
            _ => Err(Error::other("it could not be packed")),
        }
    }

    /// The list of all that is in it. Without that it is no ZIP file.
    pub fn end(mut self) -> Result<W> {
        let begin = self.at;
        for e in std::mem::take(&mut self.all) {
            let mut large = Bytes::default();
            for n in [e.whole, e.packed, e.at].into_iter().filter(|n| *n >= FULL.into()) {
                large = large.b8(&[n]);
            }
            let is = !large.0.is_empty();
            let extra = if is { large.0.len() as u16 + 4 } else { 0 };
            let mut b = Bytes::default()
                .b4(&[0x0201_4b50])
                .b2(&[version(is), version(is), UTF8, u16::from(e.pressed) * 8, e.when.1, e.when.0])
                .b4(&[e.sum, small(e.packed), small(e.whole)])
                .b2(&[e.name.len() as u16, extra, 0, 0, 0])
                .b4(&[u32::from(e.folder()) * 0x10, small(e.at)]);
            b.0.extend(e.name.as_bytes());
            if is {
                b = b.b2(&[1, large.0.len() as u16]);
                b.0.extend(large.0);
            }
            self.put(&b.0)?;
            self.all.push(e);
        }
        let (count, long, end) = (self.all.len() as u64, self.at - begin, self.at);
        if count >= 0xFFFF || end >= FULL.into() {
            let b = Bytes::default()
                .b4(&[0x0606_4b50])
                .b8(&[44])
                .b2(&[45, 45])
                .b4(&[0, 0])
                .b8(&[count, count, long, begin])
                .b4(&[0x0706_4b50, 0])
                .b8(&[end])
                .b4(&[1]);
            self.put(&b.0)?;
        }
        let few = count.try_into().unwrap_or(u16::MAX);
        let b = Bytes::default().b4(&[0x0605_4b50]).b2(&[0, 0, few, few]);
        self.put(&b.b4(&[small(long), small(begin)]).b2(&[0]).0)?;
        self.out.flush()?;
        Ok(self.out)
    }
}

fn version(large: bool) -> u16 {
    if large { 45 } else { 20 }
}

/// The sum that tells whether a file came out as it went in (CRC-32).
struct Sum(u32);

impl Default for Sum {
    fn default() -> Sum {
        Sum(u32::MAX)
    }
}

const TABLE: [[u32; 256]; 8] = {
    let mut t = [[0; 256]; 8];
    let mut i = 0;
    while i < 256 {
        let (mut n, mut k) = (i as u32, 0);
        while k < 8 {
            n = if n & 1 == 1 { 0xEDB8_8320 ^ (n >> 1) } else { n >> 1 };
            k += 1;
        }
        t[0][i] = n;
        i += 1;
    }
    let mut row = 1;
    while row < 8 {
        let mut i = 0;
        while i < 256 {
            let before = t[row - 1][i];
            t[row][i] = (before >> 8) ^ t[0][(before & 0xFF) as usize];
            i += 1;
        }
        row += 1;
    }
    t
};

impl Sum {
    fn add(&mut self, all: &[u8]) {
        // Eight at a time, which is several times as fast.
        let (eights, rest) = all.as_chunks::<8>();
        for c in eights {
            let n = self.0 ^ u32::from_le_bytes([c[0], c[1], c[2], c[3]]);
            let of = |row: usize, b: u32| TABLE[row][(b & 0xFF) as usize];
            self.0 = of(7, n)
                ^ of(6, n >> 8)
                ^ of(5, n >> 16)
                ^ of(4, n >> 24)
                ^ of(3, c[4].into())
                ^ of(2, c[5].into())
                ^ of(1, c[6].into())
                ^ of(0, c[7].into());
        }
        for b in rest {
            self.0 = (self.0 >> 8) ^ TABLE[0][((self.0 ^ u32::from(*b)) & 0xFF) as usize];
        }
    }
    fn done(self) -> u32 {
        !self.0
    }
}

/// Of something that is there as a whole.
pub(crate) fn sum_of(all: &[u8]) -> u32 {
    let mut s = Sum::default();
    s.add(all);
    s.done()
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Cursor;

    #[test]
    fn the_sum_is_the_known_one() {
        assert_eq!((sum_of(b"123456789"), sum_of(b"")), (0xCBF4_3926, 0));
        let mut two = Sum::default();
        two.add(b"1234567");
        two.add(b"89");
        assert_eq!(two.done(), 0xCBF4_3926);
    }

    #[test]
    fn whoever_stops_it_gets_no_archive() {
        let mut z = Zip::new(Cursor::new(vec![]));
        let e = z.file("a.txt", (0, 0), 3, &mut &b"abc"[..], &mut |_| false).unwrap_err();
        assert_eq!(e.kind(), ErrorKind::Interrupted);
    }

    #[test]
    fn a_large_one_has_room_for_large_numbers() {
        let mut z = Zip::new(Cursor::new(vec![]));
        // It says that it is large, and is not: the room is there all the same.
        z.file("a.mp4", (0, 0), LARGE, &mut &b"abc"[..], &mut |_| true).unwrap();
        let b = z.end().unwrap().into_inner();
        assert_eq!((&b[18..26], &b[28..30]), (&[0xFF; 8][..], &[20, 0][..]));
        assert_eq!(&b[35..55], &Bytes::default().b2(&[1, 16]).b8(&[3, 3]).0[..]);
        assert_eq!(&b[55..58], b"abc");
    }
}
