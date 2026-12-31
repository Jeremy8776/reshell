//! Signs that are written as a name or a number, as in `&amp;` and `&#8217;`, and text out of HTML.
//!
//! Invariants: nothing in HTML is ever drawn or followed. What comes out is plain text in one line, of a bounded length.
use super::xml::resolved;

/// The names that texts really have. XML knows only the first five.
const SIGNS: [(&str, char); 63] = [
    ("amp", '&'),
    ("lt", '<'),
    ("gt", '>'),
    ("quot", '"'),
    ("apos", '\''),
    ("nbsp", ' '),
    ("ndash", '\u{2013}'),
    ("mdash", '\u{2014}'),
    ("lsquo", '\u{2018}'),
    ("rsquo", '\u{2019}'),
    ("sbquo", '\u{201a}'),
    ("ldquo", '\u{201c}'),
    ("rdquo", '\u{201d}'),
    ("bdquo", '\u{201e}'),
    ("laquo", '\u{ab}'),
    ("raquo", '\u{bb}'),
    ("hellip", '\u{2026}'),
    ("bull", '\u{2022}'),
    ("middot", '\u{b7}'),
    ("copy", '\u{a9}'),
    ("reg", '\u{ae}'),
    ("trade", '\u{2122}'),
    ("deg", '\u{b0}'),
    ("euro", '\u{20ac}'),
    ("pound", '\u{a3}'),
    ("cent", '\u{a2}'),
    ("yen", '\u{a5}'),
    ("sect", '\u{a7}'),
    ("times", '\u{d7}'),
    ("frac12", '\u{bd}'),
    ("frac14", '\u{bc}'),
    ("frac34", '\u{be}'),
    ("iexcl", '\u{a1}'),
    ("iquest", '\u{bf}'),
    ("szlig", 'ß'),
    ("agrave", 'à'),
    ("aacute", 'á'),
    ("acirc", 'â'),
    ("atilde", 'ã'),
    ("auml", 'ä'),
    ("aring", 'å'),
    ("aelig", 'æ'),
    ("ccedil", 'ç'),
    ("egrave", 'è'),
    ("eacute", 'é'),
    ("ecirc", 'ê'),
    ("euml", 'ë'),
    ("igrave", 'ì'),
    ("iacute", 'í'),
    ("icirc", 'î'),
    ("iuml", 'ï'),
    ("ntilde", 'ñ'),
    ("ograve", 'ò'),
    ("oacute", 'ó'),
    ("ocirc", 'ô'),
    ("otilde", 'õ'),
    ("ouml", 'ö'),
    ("oslash", 'ø'),
    ("ugrave", 'ù'),
    ("uacute", 'ú'),
    ("ucirc", 'û'),
    ("uuml", 'ü'),
    ("yacute", 'ý'),
];

/// What stands between `&` and `;`.
pub fn sign(name: &str) -> Option<char> {
    if let Some(n) = name.strip_prefix('#') {
        let n = match n.strip_prefix(['x', 'X']) {
            Some(hex) if hex.bytes().all(|b| b.is_ascii_hexdigit()) => u32::from_str_radix(hex, 16).ok()?,
            None if n.bytes().all(|b| b.is_ascii_digit()) => n.parse().ok()?,
            _ => return None,
        };
        // Old programs write the signs of Windows by their numbers there.
        let c = match u8::try_from(n) {
            Ok(b @ 0x80..=0x9f) => super::letters::windows(b),
            _ => char::from_u32(n).unwrap_or('\u{fffd}'),
        };
        return Some(if c.is_control() && !c.is_whitespace() { '\u{fffd}' } else { c });
    }
    if let Some(s) = SIGNS.iter().find(|s| s.0 == name) {
        return Some(s.1);
    }
    // `&Eacute;`
    let low = name.to_ascii_lowercase();
    let first = name.starts_with(|c: char| c.is_ascii_uppercase()) && low[1..] == name[1..];
    let c = SIGNS.iter().find(|s| first && s.0 == low).map(|s| s.1)?;
    c.is_alphabetic().then(|| c.to_uppercase().next()).flatten()
}

/// In one line, with one space between words, and at most so many letters.
pub fn line(text: &str, most: usize) -> String {
    let mut out = String::new();
    let mut count = 0;
    let shown = |c: &char| {
        !c.is_control()
            && !matches!(*c, '\u{200b}'..='\u{200f}' | '\u{202a}'..='\u{202e}' | '\u{2060}'..='\u{2069}' | '\u{feff}')
    };
    for word in text.split_whitespace() {
        let word: String = word.chars().filter(shown).take(most + 1).collect();
        let long = word.chars().count();
        if long == 0 {
            continue;
        }
        let space = (count > 0) as usize;
        if count + space + long > most {
            // The end of a word that is longer than everything together is still better than nothing.
            let part = if count == 0 { word.chars().take(most - 1).collect() } else { String::new() };
            return out + &part + "\u{2026}";
        }
        if space == 1 {
            out.push(' ');
        }
        out += &word;
        count += space + long;
    }
    out
}

/// The words of HTML without anything else, as [`line`].
pub fn words(html: &str, most: usize) -> String {
    let mut out = String::new();
    let mut rest = html;
    while let Some(at) = rest.find('<') {
        out += &resolved(&rest[..at]);
        rest = &rest[at..];
        // Every letter that is shown takes at least one byte, and white space can be left out: far more than needed.
        if out.len() > most * 40 {
            rest = "";
            break;
        }
        if !rest[1..].starts_with(|c: char| c.is_ascii_alphabetic() || "/!?".contains(c)) {
            // "a < b"
            out.push('<');
            rest = &rest[1..];
            continue;
        }
        let end = if rest.starts_with("<!--") { rest.find("-->").map(|e| e + 2) } else { rest.find('>') };
        let Some(end) = end else {
            // A tag that was cut off.
            rest = "";
            break;
        };
        let tag = rest[1..end].to_ascii_lowercase();
        rest = &rest[end + 1..];
        let name =
            tag.trim_start_matches('/').split(|c: char| !c.is_ascii_alphanumeric()).next().unwrap_or("");
        if ["script", "style"].contains(&name) && !tag.starts_with('/') && !tag.ends_with('/') {
            let close = format!("</{name}");
            rest = find_plain(rest, &close).map_or("", |at| &rest[at..]);
        }
        // Between these a word goes on.
        if ![
            "a", "abbr", "b", "code", "em", "font", "i", "mark", "s", "small", "span", "strong", "sub",
            "sup", "u",
        ]
        .contains(&name)
        {
            out.push(' ');
        }
    }
    out += &resolved(rest);
    line(&out, most)
}

/// Where `what`, in small letters, begins, whatever the size of the letters.
fn find_plain(text: &str, what: &str) -> Option<usize> {
    text.as_bytes().windows(what.len()).position(|w| w.eq_ignore_ascii_case(what.as_bytes()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn signs_have_names_and_numbers() {
        for (name, c) in [
            ("amp", '&'),
            ("#39", '\''),
            ("#x2019", '\u{2019}'),
            ("#146", '\u{2019}'),
            ("Eacute", 'É'),
            ("eacute", 'é'),
            ("#0", '\u{fffd}'),
            ("#xD800", '\u{fffd}'),
            ("#7", '\u{fffd}'),
        ] {
            assert_eq!(sign(name), Some(c), "{name}");
        }
        for bad in ["", "#", "#x", "#-1", "#+5", "#x+5", "AMP", "Copy", "é", "foo", "#99999999999"] {
            assert_eq!(sign(bad), None, "{bad}");
        }
    }

    #[test]
    fn html_becomes_words() {
        for (html, text) in [
            ("<p>One <b>t</b>wo</p><p>three&nbsp;&amp; four</p>", "One two three & four"),
            ("a<br/>b<!-- <c> -->d", "a b d"),
            ("x<script>alert('<p>')</SCRIPT>y<style>a{}</style>z", "x y z"),
            ("x<script>alert(1)", "x"),
            ("1 < 2 and &lt;b&gt;", "1 < 2 and <b>"),
            ("cut <a href='x", "cut"),
            ("", ""),
            ("a\u{202e}b\u{0}c\n\td", "abc d"),
        ] {
            assert_eq!(words(html, 100), text, "{html}");
        }
        assert_eq!(words("one two three", 9), "one two\u{2026}");
        assert_eq!(words("abcdefghij", 5), "abcd\u{2026}");
    }

    #[test]
    fn even_a_megabyte_of_nothing_ends_soon() {
        let start = std::time::Instant::now();
        for piece in ["<", "<a", "<a>", "<!--", "&", "<script>", " ", "</", "\u{200b}"] {
            assert!(words(&piece.repeat(1_000_000 / piece.len()), 1000).chars().count() <= 1000, "{piece}");
        }
        assert!(start.elapsed().as_secs() < 20);
    }
}
