//! For the tests: the texts that stand in the source of Reshell. It reads just as much of Rust as is needed to tell a text from a
//! comment, and leaves out the tests at the end of a file.
use std::path::{Path, PathBuf};

/// A text, and what stands right before it.
pub struct Literal {
    /// It is the text of `say!`.
    pub said: bool,
    pub text: String,
}

/// All files with code below this folder of the project, such as `crates/reshell/src`.
pub fn files(folder: &str) -> Vec<PathBuf> {
    let mut out = vec![];
    let mut next = vec![Path::new(env!("CARGO_MANIFEST_DIR")).join("../..").join(folder)];
    while let Some(at) = next.pop() {
        if at.is_dir() {
            next.extend(std::fs::read_dir(at).unwrap().map(|f| f.unwrap().path()));
        } else if at.extension().is_some_and(|x| x == "rs") && !at.ends_with("tests.rs") {
            out.push(at);
        }
    }
    out.sort();
    out
}

/// The texts of this file without those of its tests.
pub fn literals(file: &Path) -> Vec<Literal> {
    let all = std::fs::read_to_string(file).unwrap().replace("\r\n", "\n");
    let end = ["\n#[cfg(test)]\nmod tests {", "\n#[cfg(test)]\npub mod tests {"]
        .iter()
        .filter_map(|t| all.find(t))
        .min();
    read(&all[..end.unwrap_or(all.len())])
}

fn read(src: &str) -> Vec<Literal> {
    let (mut out, mut at) = (vec![], 0);
    // What came before the text, without spaces.
    let mut before = String::new();
    while let Some(c) = src[at..].chars().next() {
        let rest = &src[at..];
        let raw = rest.strip_prefix('r').map(|r| r.len() - r.trim_start_matches('#').len());
        // `br"..."` is a text as well, and the `r` at the end of a name is none.
        let word = before.rsplit(|c: char| !c.is_alphanumeric() && c != '_').next();
        let is_name = word.is_some_and(|w| !w.is_empty() && w != "b");
        if rest.starts_with("//") {
            at += rest.find('\n').unwrap_or(rest.len());
        } else if let Some(n) = raw.filter(|n| !is_name && rest[1 + n..].starts_with('"')) {
            let end = format!("\"{}", "#".repeat(n));
            let from = &rest[n + 2..];
            let len = from.find(&end).unwrap();
            out.push(Literal { said: false, text: from[..len].into() });
            at += n + 2 + len + end.len();
            before.clear();
        } else if c == '"' {
            let (text, len) = quoted(&rest[1..]);
            out.push(Literal { said: before.ends_with("say!("), text });
            at += 1 + len;
            before.clear();
        } else if c == '\'' {
            // A letter in quotes, or the name of a lifetime.
            let mut next = rest[1..].char_indices();
            let long = match (next.next(), next.next()) {
                (Some((_, '\\')), _) => rest[3..].find('\'').map(|e| e + 4),
                (_, Some((e, '\''))) => Some(e + 2),
                _ => None,
            };
            at += long.unwrap_or(1);
            before.push('\'');
        } else {
            if !c.is_whitespace() {
                before.push(c);
            }
            at += c.len_utf8();
        }
    }
    out
}

/// What a text in quotes says, and how much of the source it takes with the quote at its end.
fn quoted(src: &str) -> (String, usize) {
    let (mut out, mut all) = (String::new(), src.char_indices().peekable());
    while let Some((at, c)) = all.next() {
        match c {
            '"' => return (out, at + 1),
            '\\' => match all.next().unwrap().1 {
                'n' => out.push('\n'),
                't' => out.push('\t'),
                'r' => out.push('\r'),
                '0' => out.push('\0'),
                '\n' => while all.next_if(|c| c.1.is_whitespace()).is_some() {},
                'u' => {
                    let hex: String = all.by_ref().map(|c| c.1).take_while(|c| *c != '}').skip(1).collect();
                    out.extend(u32::from_str_radix(&hex, 16).ok().and_then(char::from_u32));
                }
                c => out.push(c),
            },
            c => out.push(c),
        }
    }
    panic!("a text without an end: {}", &src[..src.len().min(80)])
}

#[test]
fn texts_are_told_from_everything_else() {
    let src = "// \"no\"\nfn a<'a>(b: &'a str) { say!(\n  \"one \\\n     \\\"two\\\"\", c = '\"'); r\"\\d\"; r#\"a\"b\"#; '\\''; \"\\u{e9}\\n\"; \
               '\\u{ab}'; for x in y {} }";
    let got: Vec<_> = read(src).into_iter().map(|l| (l.said, l.text)).collect();
    let one = |said, t: &str| (said, t.to_string());
    assert_eq!(got, [one(true, "one \"two\""), one(false, "\\d"), one(false, "a\"b"), one(false, "é\n")]);
}
