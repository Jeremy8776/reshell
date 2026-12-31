//! The texts in the files of the control panel, `own/*.toml`, in the language that is in use. They are replaced in the one text
//! that the files make together, before it is read as a skin. So no file has to know of it, and each part keeps its place.
use super::now;
use std::borrow::Cow;
use std::ops::Range;
use toml::de::{DeTable, DeValue};

/// The settings of a skin whose value a person reads.
const READ: [&str; 3] = ["text", "label", "placeholder"];

/// Every text that a person reads, with its place in the file.
pub fn texts(src: &str) -> Vec<(Range<usize>, String)> {
    fn look(t: &DeTable, out: &mut Vec<(Range<usize>, String)>) {
        for (name, value) in t {
            match value.get_ref() {
                DeValue::String(s) if READ.contains(&&name.get_ref()[..]) => {
                    out.push((value.span(), s.to_string()))
                }
                DeValue::Table(t) => look(t, out),
                _ => {}
            }
        }
    }
    let mut out = vec![];
    if let Ok(doc) = DeTable::parse(src) {
        look(doc.get_ref(), &mut out);
    }
    out.sort_by_key(|t| t.0.start);
    out
}

/// As a file has it, also on more than one line.
fn quoted(text: &str) -> String {
    let one = |c: char| match c {
        '"' | '\\' => format!("\\{c}"),
        c if c.is_control() => format!("\\u{:04x}", c as u32),
        c => c.into(),
    };
    format!("\"{}\"", text.chars().map(one).collect::<String>())
}

/// The skin of the control panel in this language.
pub fn whole(src: &str) -> Cow<'_, str> {
    let now = now();
    if now.texts.is_empty() {
        return Cow::Borrowed(src);
    }
    let (mut out, mut done) = (String::with_capacity(src.len() * 5 / 4), 0);
    for (at, english) in texts(src) {
        if let Some(text) = now.texts.get(&english) {
            out += &src[done..at.start];
            out += &quoted(text);
            done = at.end;
        }
    }
    out += &src[done..];
    Cow::Owned(out)
}
