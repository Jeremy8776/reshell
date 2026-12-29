//! Changes one setting in the text of a skin file, and nothing else: comments, order, spaces and line ends
//! stay as the person wrote them. The parser says where each value stands, so nothing is guessed.
//!
//! What comes out is still only text. Whoever uses it reads it as a skin before anything is saved.
use std::ops::Range;
use toml::Spanned;
use toml::de::{DeTable, DeValue};

type Table<'a> = DeTable<'a>;
type Value<'a> = Spanned<DeValue<'a>>;

/// The value at a path such as `part`, `clock`, `padding`, `0`. A number counts the entries of a list.
pub fn find<'t, 's>(doc: &'t Table<'s>, path: &[String]) -> Option<&'t Value<'s>> {
    let (first, rest) = path.split_first()?;
    let mut at = doc.get(first.as_str())?;
    for name in rest {
        at = match at.get_ref() {
            DeValue::Table(t) => t.get(name.as_str())?,
            DeValue::Array(a) => a.get(name.parse::<usize>().ok()?)?,
            _ => return None,
        };
    }
    Some(at)
}

/// How a group of settings is written.
#[derive(Clone, Copy, PartialEq)]
enum Way {
    /// `[part.clock]` on a line of its own.
    Header,
    /// `{ speed = 18 }`
    Inline,
    /// Only through names with dots, such as `when.hover.scale`.
    Dotted,
}

fn way(src: &str, v: &Value) -> Way {
    match src.as_bytes().get(v.span().start) {
        Some(b'[') => Way::Header,
        Some(b'{') => Way::Inline,
        _ => Way::Dotted,
    }
}

const NOT_HERE: &str =
    "This setting is written in a way that only a text editor can change. Open the skin file";

fn read(src: &str) -> Result<Spanned<Table<'_>>, String> {
    Table::parse(src).map_err(|e| format!("The file cannot be read: {}", e.message()))
}

/// Give a setting this value, written as TOML. One that is not there yet is added at the end of its section.
/// The section itself must be there.
pub fn set(src: &str, path: &[String], literal: &str) -> Result<String, String> {
    let doc = read(src)?;
    let doc = doc.get_ref();
    let out = match find(doc, path) {
        Some(v) if matches!(v.get_ref(), DeValue::Table(_)) && way(src, v) != Way::Inline => {
            return Err(NOT_HERE.into());
        }
        Some(v) => replace(src, v.span(), literal),
        None => insert(src, doc, path, literal)?,
    };
    // Proof that it went where it belongs.
    let new = read(&out).map_err(|_| NOT_HERE)?;
    match find(new.get_ref(), path) {
        Some(v) if out[v.span()] == *literal => {}
        _ => return Err(NOT_HERE.into()),
    }
    Ok(out)
}

fn splice(src: &str, at: Range<usize>, new: &str) -> String {
    format!("{}{new}{}", &src[..at.start], &src[at.end..])
}

/// A comment behind the value stays in its column, as long as there is room.
fn replace(src: &str, at: Range<usize>, literal: &str) -> String {
    let rest = &src[at.end..];
    let gap = rest.len() - rest.trim_start_matches(' ').len();
    if gap < 2 || !rest[gap..].starts_with('#') || src[at.clone()].contains('\n') {
        return splice(src, at, literal);
    }
    let wide = src[at.clone()].chars().count() + gap;
    let left = wide.saturating_sub(literal.chars().count()).max(1);
    splice(src, at.start..at.end + gap, &format!("{literal}{}", " ".repeat(left)))
}

fn line_start(src: &str, at: usize) -> usize {
    src[..at].rfind('\n').map_or(0, |i| i + 1)
}
/// Without the line end itself.
fn line_end(src: &str, at: usize) -> usize {
    let end = src[at..].find('\n').map_or(src.len(), |i| at + i);
    if src[at..end].ends_with('\r') { end - 1 } else { end }
}
fn newline(src: &str) -> &'static str {
    if src.contains("\r\n") { "\r\n" } else { "\n" }
}

/// Where every header stands, and where every value that is not a header begins and ends.
#[derive(Default)]
struct Places {
    headers: Vec<Range<usize>>,
    /// From the key to the end of the value.
    values: Vec<Range<usize>>,
}

impl Places {
    fn walk(&mut self, src: &str, t: &Table) {
        for (k, v) in t.iter() {
            match (v.get_ref(), way(src, v)) {
                (DeValue::Table(t), Way::Header) => {
                    self.headers.push(v.span());
                    self.walk(src, t);
                }
                (DeValue::Table(t), Way::Dotted) => self.walk(src, t),
                _ => self.values.push(k.span().start..v.span().end),
            }
        }
    }
}

fn insert(src: &str, doc: &Table, path: &[String], literal: &str) -> Result<String, String> {
    let (key, group) = path.split_last().ok_or(NOT_HERE)?;
    let parent = find(doc, group).ok_or(NOT_HERE)?;
    let DeValue::Table(t) = parent.get_ref() else { return Err(NOT_HERE.into()) };
    let key = key_text(key);
    match way(src, parent) {
        Way::Inline => {
            let mut inside = Places::default();
            inside.walk(src, t);
            Ok(match inside.values.iter().map(|v| v.end).max() {
                Some(end) => splice(src, end..end, &format!(", {key} = {literal}")),
                None => splice(src, parent.span(), &format!("{{ {key} = {literal} }}")),
            })
        }
        Way::Header => {
            let mut all = Places::default();
            all.walk(src, doc);
            let head = parent.span();
            let next = all.headers.iter().map(|h| h.start).filter(|s| *s > head.start).min();
            let its = all.values.iter().filter(|v| v.start > head.end && next.is_none_or(|n| v.start < n));
            let last = its.max_by_key(|v| v.end);
            let from = last.map_or(head.start, |v| v.start);
            let line = &src[line_start(src, from)..];
            let indent = &line[..line.len() - line.trim_start_matches([' ', '\t']).len()];
            let end = line_end(src, last.map_or(head.end, |v| v.end));
            Ok(splice(src, end..end, &format!("{}{indent}{key} = {literal}", newline(src))))
        }
        Way::Dotted => {
            // Beside a neighbour, with the same words in front.
            let near = t.iter().filter(|(_, v)| !matches!(v.get_ref(), DeValue::Table(_)));
            let (k, v) = near.max_by_key(|(k, _)| k.span().start).ok_or(NOT_HERE)?;
            let front = &src[line_start(src, k.span().start)..k.span().start];
            if !dotted(front) {
                return Err(NOT_HERE.into());
            }
            let end = line_end(src, v.span().end);
            Ok(splice(src, end..end, &format!("{}{front}{key} = {literal}", newline(src))))
        }
    }
}

/// What stands before the last word of a key on its line: spaces, or the words before it with their dots.
fn dotted(front: &str) -> bool {
    front.trim().is_empty() || front.trim_end().ends_with('.') && !front.contains(['{', '=', '#', '['])
}

fn key_text(key: &str) -> String {
    let plain = !key.is_empty() && key.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_' || b == b'-');
    if plain { key.into() } else { quoted(key, None) }
}

/// Take a setting out, so that it has its default again. A comment on its line stays, on a line of its own.
pub fn remove(src: &str, path: &[String]) -> Result<String, String> {
    let doc = read(src)?;
    let doc = doc.get_ref();
    let (key, group) = path.split_last().ok_or(NOT_HERE)?;
    let parent = find(doc, group).ok_or(NOT_HERE)?;
    let DeValue::Table(t) = parent.get_ref() else { return Err(NOT_HERE.into()) };
    let (k, v) = t.iter().find(|(k, _)| k.get_ref() == key.as_str()).ok_or("It is not set")?;
    if matches!(v.get_ref(), DeValue::Table(_)) && way(src, v) != Way::Inline {
        return Err(NOT_HERE.into());
    }
    let out = if way(src, parent) == Way::Inline {
        let mut all: Vec<Range<usize>> = vec![];
        for (k, v) in t.iter() {
            if matches!(v.get_ref(), DeValue::Table(_)) && way(src, v) != Way::Inline {
                return Err(NOT_HERE.into());
            }
            all.push(k.span().start..v.span().end);
        }
        all.sort_by_key(|r| r.start);
        let i = all.iter().position(|r| r.start == k.span().start).ok_or(NOT_HERE)?;
        let cut = match (i, all.get(i + 1)) {
            (0, None) => return check_gone(splice(src, parent.span(), "{}"), path),
            (0, Some(next)) => all[0].start..next.start,
            _ => all[i - 1].end..all[i].end,
        };
        splice(src, cut, "")
    } else {
        let start = line_start(src, k.span().start);
        let end = line_end(src, v.span().end);
        let (front, behind) = (&src[start..k.span().start], src[v.span().end..end].trim());
        if !dotted(front) || !(behind.is_empty() || behind.starts_with('#')) {
            return Err(NOT_HERE.into());
        }
        if behind.is_empty() {
            let after = src[end..].find('\n').map_or(src.len(), |i| end + i + 1);
            splice(src, start..after, "")
        } else {
            splice(src, start..end, behind)
        }
    };
    check_gone(out, path)
}

fn check_gone(out: String, path: &[String]) -> Result<String, String> {
    let gone = read(&out).is_ok_and(|d| find(d.get_ref(), path).is_none());
    if gone { Ok(out) } else { Err(NOT_HERE.into()) }
}

/// The text with every value of this group as it is in another version of the same file. What only one of the two has
/// stays as it is.
pub fn take_group(src: &str, from: &str, group: &str) -> Result<String, String> {
    let theirs = read(from)?;
    let Some(DeValue::Table(all)) = theirs.get_ref().get(group).map(Spanned::get_ref) else {
        return Ok(src.into());
    };
    let mut out = src.to_string();
    for (name, value) in all {
        let path = [group.to_string(), name.get_ref().to_string()];
        let (new, now) = (&from[value.span()], read(&out)?);
        let Some(v) = find(now.get_ref(), &path) else { continue };
        if out[v.span()] != *new {
            out = set(&out, &path, new)?;
        }
    }
    Ok(out)
}

/// Text as TOML writes it. In the same kind of quotes as before, when it can be.
pub fn quoted(s: &str, before: Option<&str>) -> String {
    let single = before.is_some_and(|b| b.starts_with('\'') && !b.starts_with("'''"));
    if single && !s.contains('\'') && !s.contains(char::is_control) {
        return format!("'{s}'");
    }
    let mut out = String::from("\"");
    for c in s.chars() {
        match c {
            '"' | '\\' => out.extend(['\\', c]),
            c if c.is_control() => out += &format!("\\u{:04x}", c as u32),
            c => out.push(c),
        }
    }
    out + "\""
}

#[cfg(test)]
mod tests {
    use super::*;

    fn path(p: &str) -> Vec<String> {
        p.split('/').map(String::from).collect()
    }
    fn put(src: &str, p: &str, v: &str) -> String {
        set(src, &path(p), v).unwrap_or_else(|e| panic!("{p}: {e}"))
    }
    fn cut(src: &str, p: &str) -> String {
        remove(src, &path(p)).unwrap_or_else(|e| panic!("{p}: {e}"))
    }

    const FILE: &str = "# top\n[springs]\nsoft = { speed = 12, damping = 1 } # calm\n\n[part.a]  # head\n\
        text = \"[x]\" # not a header\npadding = [1, 2]\nheight = 44      # leave out\n# end of a\n\n\
        [part.a.when.\"cpu > 8\"]\n[part.b]\n  type = 'row'\n  when.hover.x = 1\n";

    #[test]
    fn a_value_is_replaced_and_nothing_else_moves() {
        assert_eq!(put(FILE, "springs/soft/speed", "7.5"), FILE.replace("speed = 12", "speed = 7.5"));
        assert_eq!(put(FILE, "part/a/padding/1", "30"), FILE.replace("[1, 2]", "[1, 30]"));
        assert_eq!(put(FILE, "part/a/padding", "4"), FILE.replace("[1, 2]", "4"));
        assert_eq!(put(FILE, "springs/soft", "{ speed = 1 }"), {
            FILE.replace("{ speed = 12, damping = 1 }", "{ speed = 1 }")
        });
        // The comment keeps its column.
        assert_eq!(put(FILE, "part/a/height", "144"), FILE.replace("44      #", "144     #"));
        assert_eq!(put(FILE, "part/a/height", "\"a long one\""), {
            FILE.replace("44      #", "\"a long one\" #")
        });
    }

    #[test]
    fn a_new_setting_goes_to_the_end_of_its_section() {
        let more = |after: &str, new: &str| FILE.replace(after, &format!("{after}{new}"));
        assert_eq!(put(FILE, "part/a/gap", "3"), more("# leave out", "\ngap = 3"));
        assert_eq!(put(FILE, "part/a/when/cpu > 8/x", "3"), more("\"cpu > 8\"]", "\nx = 3"));
        assert_eq!(put(FILE, "part/b/gap", "3"), more("when.hover.x = 1", "\n  gap = 3"));
        assert_eq!(put(FILE, "part/b/when/hover/y", "3"), more("when.hover.x = 1", "\n  when.hover.y = 3"));
        assert_eq!(put(FILE, "springs/new", "{}"), more("# calm", "\nnew = {}"));
        let short = put("[springs]\na = {}", "springs/a/speed", "3");
        assert_eq!(short, "[springs]\na = { speed = 3 }");
        assert_eq!(put(&short, "springs/a/damping", "1"), "[springs]\na = { speed = 3, damping = 1 }");
        // Line ends of Windows stay what they are, also at the end of a file without one.
        assert_eq!(put("[part.a]\r\ntext='a'", "part/a/x", "1"), "[part.a]\r\ntext='a'\r\nx = 1");
        assert_eq!(put("[part.a]\r\n", "part/a/x", "1"), "[part.a]\r\nx = 1\r\n");
        // No section, nowhere to put it.
        assert!(set(FILE, &path("part/c/x"), "1").is_err());
        assert!(set(FILE, &path("part/a"), "1").is_err());
    }

    #[test]
    fn taking_out_keeps_the_comment() {
        assert_eq!(cut(FILE, "part/a/padding"), FILE.replace("padding = [1, 2]\n", ""));
        assert_eq!(cut(FILE, "part/a/height"), FILE.replace("height = 44      # leave", "# leave"));
        assert_eq!(cut(FILE, "part/b/when/hover/x"), FILE.replace("  when.hover.x = 1\n", ""));
        assert_eq!(cut(FILE, "springs/soft/speed"), FILE.replace("speed = 12, ", ""));
        assert_eq!(cut(FILE, "springs/soft/damping"), FILE.replace(", damping = 1", ""));
        assert_eq!(cut("[a]\nb = { c = 1 }", "a/b/c"), "[a]\nb = {}");
        for p in ["part/a/gap", "part/a/padding/0", "part/a", "part/a/when"] {
            assert!(remove(FILE, &path(p)).is_err(), "{p}");
        }
    }

    #[test]
    fn what_cannot_be_done_safely_is_refused() {
        assert!(set("[part]\na = { when.b.x = 1 }", &path("part/a/when/b/y"), "1").is_err());
        assert!(remove("[part]\na = { when.b = 1, c = 1 }", &path("part/a/c")).is_err());
        assert!(set("a = ", &path("a"), "1").is_err());
        // A value that would break out of its place.
        assert!(set(FILE, &path("part/a/height"), "1\nx = 2").is_err());
        assert!(set(FILE, &path("part/a/height"), "").is_err());
    }

    #[test]
    fn quotes() {
        assert_eq!(quoted("a", Some("'b'")), "'a'");
        assert_eq!(quoted("it's", Some("'b'")), "\"it's\"");
        assert_eq!(quoted("a\"\\\n", None), "\"a\\\"\\\\\\u000a\"");
    }

    #[test]
    fn a_group_goes_back_and_the_rest_stays() {
        let first =
            "[colors]\nink = '#fff'  # white\n\"a b\" = 'ink'\ngone = '#111'\n[panel.a]\nradius = 1\n";
        let now =
            "[colors]\nink = '#123456' # white\n\"a b\" = '#222'\nnew = '#333'\n[panel.a]\nradius = 9\n";
        let back = take_group(now, first, "colors").unwrap();
        let doc = DeTable::parse(&back).unwrap();
        let of = |p: [&str; 2]| find(doc.get_ref(), &p.map(String::from)).map(|v| back[v.span()].to_string());
        assert_eq!(of(["colors", "ink"]).as_deref(), Some("'#fff'"));
        assert_eq!(of(["colors", "a b"]).as_deref(), Some("'ink'"));
        assert_eq!((of(["colors", "new"]).as_deref(), of(["colors", "gone"])), (Some("'#333'"), None));
        assert!(back.contains("radius = 9") && back.contains("# white"));
        assert_eq!(take_group(first, first, "colors").unwrap(), first);
        assert_eq!(take_group("a = 1", "b = 1", "colors").unwrap(), "a = 1");
    }
}
