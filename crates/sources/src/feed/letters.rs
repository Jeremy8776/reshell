//! From the bytes of a feed to its letters.
//!
//! Invariants: a file says itself how it is written, by its first bytes or in its first line. One that says nothing, or
//! says UTF-8 and is not, is read as old programs write it. Nothing is guessed beyond that.

/// 0x80 to 0x9f as Windows has them. The five without a sign become one that stands for something unknown.
const WINDOWS: [char; 32] = [
    '\u{20ac}', '\u{fffd}', '\u{201a}', '\u{192}', '\u{201e}', '\u{2026}', '\u{2020}', '\u{2021}', '\u{2c6}',
    '\u{2030}', '\u{160}', '\u{2039}', '\u{152}', '\u{fffd}', '\u{17d}', '\u{fffd}', '\u{fffd}', '\u{2018}',
    '\u{2019}', '\u{201c}', '\u{201d}', '\u{2022}', '\u{2013}', '\u{2014}', '\u{2dc}', '\u{2122}', '\u{161}',
    '\u{203a}', '\u{153}', '\u{fffd}', '\u{17e}', '\u{178}',
];

/// A letter of windows-1252.
pub fn windows(b: u8) -> char {
    if (0x80..=0x9f).contains(&b) { WINDOWS[b as usize - 0x80] } else { b as char }
}

pub fn read(bytes: &[u8]) -> Result<String, String> {
    let two = |bytes: &[u8], one: fn([u8; 2]) -> u16| {
        let all: Vec<u16> = bytes.as_chunks::<2>().0.iter().map(|b| one(*b)).collect();
        String::from_utf16_lossy(&all)
    };
    let old = || bytes.iter().map(|b| windows(*b)).collect::<String>();
    match bytes {
        [0xef, 0xbb, 0xbf, rest @ ..] => return Ok(String::from_utf8_lossy(rest).into_owned()),
        [0xff, 0xfe, rest @ ..] => return Ok(two(rest, u16::from_le_bytes)),
        [0xfe, 0xff, rest @ ..] => return Ok(two(rest, u16::from_be_bytes)),
        [b'<', 0, ..] => return Ok(two(bytes, u16::from_le_bytes)),
        [0, b'<', ..] => return Ok(two(bytes, u16::from_be_bytes)),
        _ => {}
    }
    let said = said(bytes).unwrap_or_default().to_ascii_lowercase();
    match &said[..] {
        "windows-1252" | "cp1252" | "iso-8859-1" | "iso8859-1" | "iso_8859-1" | "latin1" => Ok(old()),
        // Those that say two bytes and have one were changed on their way, and are UTF-8 now.
        "" | "utf-8" | "utf8" | "us-ascii" | "ascii" | "utf-16" | "utf-16le" | "utf-16be" => {
            Ok(std::str::from_utf8(bytes).map_or_else(|_| old(), String::from))
        }
        // Plain letters are the same in nearly all of them.
        _ => std::str::from_utf8(bytes)
            .map(String::from)
            .map_err(|_| "The feed is written in letters that Reshell cannot read. It knows UTF-8, UTF-16 and windows-1252".into()),
    }
}

/// `encoding` in the first line.
fn said(bytes: &[u8]) -> Option<&str> {
    let start = bytes.trim_ascii_start();
    let first = &start[..start.len().min(200)];
    let first = first.strip_prefix(b"<?xml")?;
    let first = &first[..first.windows(2).position(|w| w == b"?>")?];
    let (_, rest) = std::str::from_utf8(first).ok()?.split_once("encoding")?;
    let rest = rest.trim_start().strip_prefix('=')?.trim_start();
    let quote = rest.chars().next().filter(|c| "\"'".contains(*c))?;
    rest[1..].split_once(quote).map(|r| r.0)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_file_says_how_it_is_written() {
        let text = "<a>é € “x”</a>";
        let old = |s: &str| -> Vec<u8> {
            let one = |c: char| (0..=255u8).find(|b| windows(*b) == c).unwrap();
            s.chars().map(one).collect()
        };
        let little: Vec<u8> = text.encode_utf16().flat_map(u16::to_le_bytes).collect();
        let big: Vec<u8> = text.encode_utf16().flat_map(u16::to_be_bytes).collect();
        for bytes in [
            text.as_bytes().to_vec(),
            [b"\xef\xbb\xbf", text.as_bytes()].concat(),
            little.clone(),
            big.clone(),
            [&[0xff, 0xfe], &little[..]].concat(),
            [&[0xfe, 0xff], &big[..]].concat(),
            old(text),
        ] {
            assert_eq!(read(&bytes).unwrap(), text);
        }
        let head = "<?xml version='1.0' encoding = \"ISO-8859-1\"?>";
        assert_eq!(read(&old(&format!("{head}{text}"))).unwrap(), format!("{head}{text}"));
        // It is what the file says, also when it could be read in another way.
        assert_eq!(read(format!("{head}é").as_bytes()).unwrap(), format!("{head}Ã©"));
    }

    #[test]
    fn broken_letters_are_no_trouble() {
        let head = "<?xml version='1.0' encoding='utf-8'?>";
        assert_eq!(
            read(&[head.as_bytes(), b"<a>caf\xe9</a>"].concat()).unwrap(),
            format!("{head}<a>café</a>")
        );
        let far = "<?xml version='1.0' encoding='shift_jis'?>";
        assert_eq!(read(far.as_bytes()).unwrap(), far);
        assert!(read(&[far.as_bytes(), b"\x83\x65"].concat()).unwrap_err().contains("windows-1252"));
        // Half a letter at the end, half a pair, and nothing at all.
        assert_eq!(read(&[0xff, 0xfe, b'a', 0, 0x00, 0xd8, 1]).unwrap(), "a\u{fffd}");
        for bytes in [&b""[..], b"\xff", b"<", b"<?xml encoding=", b"<?xml encoding='\xff'?>"] {
            read(bytes).unwrap();
        }
    }
}
