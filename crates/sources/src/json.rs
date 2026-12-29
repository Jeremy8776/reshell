//! Takes what a skin wants out of an answer from the web.
//!
//! Invariants: whatever comes, this ends soon and gives either what was asked for or a sentence that says what is wrong.
//! Something that is not there, or not a text, a number or yes and no, is nothing.
use windows::Data::Json::{IJsonValue, JsonArray, JsonObject, JsonValue, JsonValueType};
use windows::core::{HSTRING, Interface};

/// Entries of a list.
pub const MOST: usize = 500;
/// Characters of a text.
const LONGEST: usize = 5000;
/// Things inside each other. Windows goes through them one inside the other, which needs room on the stack.
const DEEPEST: usize = 64;
/// Values in the whole answer. Each costs many times its letters while it is read.
const MOST_VALUES: usize = 200_000;

#[derive(Clone, Debug, Default, PartialEq)]
pub enum Fact {
    #[default]
    Nothing,
    Flag(bool),
    Num(f64),
    Text(String),
}

/// The names from the outside in. In a list a name is a number.
pub type Path = Vec<String>;

/// What to take out of an answer, by names of one's own.
#[derive(Clone, Debug, Default, PartialEq, Eq, PartialOrd, Ord)]
pub struct Cut {
    pub pick: Vec<(String, Path)>,
    /// Where the list is, and what to take from each entry.
    pub rows: Option<(Path, Vec<(String, Path)>)>,
}

/// In the order of the cut.
pub type Facts = Vec<(String, Fact)>;

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Found {
    pub values: Facts,
    pub list: Vec<Facts>,
}

impl Cut {
    pub fn take(&self, answer: &[u8]) -> Result<Found, String> {
        let whole = whole(answer)?;
        let values = self.pick.iter().map(|(n, p)| (n.clone(), fact(at(&whole, p)))).collect();
        let list = match &self.rows {
            None => vec![],
            Some((rows, row)) => at(&whole, rows).map_or(vec![], |rows| entries(&rows, row, MOST)),
        };
        Ok(Found { values, list })
    }
}

/// The entries of the list at the end of `rows`, at most so many. `None`: there is no list.
pub fn list(
    answer: &[u8],
    rows: &[String],
    row: &[(String, Path)],
    most: usize,
) -> Result<Option<Vec<Facts>>, String> {
    let found = at(&whole(answer)?, rows).filter(|v| v.ValueType() == Ok(JsonValueType::Array));
    Ok(found.map(|rows| entries(&rows, row, most)))
}

/// The entries of a list that can be long, and the name of its next page. `None`: there is no such list.
pub(crate) type Page = (Option<Vec<Facts>>, Option<String>);

pub(crate) fn page(
    answer: &[u8],
    rows: &[String],
    row: &[(String, Path)],
    next: Option<&[String]>,
    most: usize,
) -> Result<Page, String> {
    let all = whole(answer)?;
    let found = at(&all, rows).filter(|v| v.ValueType() == Ok(JsonValueType::Array));
    let next = next.and_then(|n| text_at(&all, n)).filter(|t| !t.is_empty());
    Ok((found.map(|rows| entries(&rows, row, most)), next))
}

/// A text of any length.
pub(crate) fn text_at(from: &IJsonValue, path: &[String]) -> Option<String> {
    let v = at(from, path)?;
    if v.ValueType().ok()? != JsonValueType::String {
        None
    } else {
        Some(v.GetString().ok()?.to_string_lossy())
    }
}

pub(crate) fn number_at(from: &IJsonValue, path: &[String]) -> Option<f64> {
    match fact(at(from, path)) {
        Fact::Num(n) => Some(n),
        _ => None,
    }
}

pub(crate) fn whole(answer: &[u8]) -> Result<IJsonValue, String> {
    let bad = || "The answer is not JSON".to_string();
    let text = std::str::from_utf8(answer).map_err(|_| bad())?;
    let text = text.strip_prefix('\u{feff}').unwrap_or(text);
    measure(text)?;
    JsonValue::Parse(&HSTRING::from(text)).and_then(|w| w.cast::<IJsonValue>()).map_err(|_| bad())
}

/// Refuse what would cost too much to read.
fn measure(text: &str) -> Result<(), String> {
    let (mut deep, mut values, mut quoted, mut skip) = (0usize, 0usize, false, false);
    for b in text.bytes() {
        match b {
            _ if skip => skip = false,
            b'\\' if quoted => skip = true,
            b'"' => quoted = !quoted,
            _ if quoted => {}
            b'[' | b'{' => {
                deep += 1;
                values += 1;
                if deep > DEEPEST {
                    return Err("The answer has too many things inside each other".into());
                }
            }
            b']' | b'}' => deep = deep.saturating_sub(1),
            b',' => values += 1,
            _ => {}
        }
        if values > MOST_VALUES {
            return Err("The answer has too many values".into());
        }
    }
    Ok(())
}

pub(crate) fn at(from: &IJsonValue, path: &[String]) -> Option<IJsonValue> {
    let Some((first, rest)) = path.split_first() else { return Some(from.clone()) };
    let next = match from.ValueType().ok()? {
        JsonValueType::Object => {
            let (o, name) = (from.GetObject().ok()?, HSTRING::from(first));
            o.HasKey(&name).ok()?.then(|| o.Lookup(&name).ok()).flatten()?
        }
        JsonValueType::Array => item(&from.GetArray().ok()?, first.parse().ok()?)?,
        _ => return None,
    };
    at(&next, rest)
}

pub(crate) fn item(all: &JsonArray, i: usize) -> Option<IJsonValue> {
    ((i as u64) < all.Size().ok()? as u64).then(|| all.GetAt(i as u32).ok()).flatten()
}

fn fact(v: Option<IJsonValue>) -> Fact {
    let get = |v: IJsonValue| {
        Some(match v.ValueType().ok()? {
            JsonValueType::Boolean => Fact::Flag(v.GetBoolean().ok()?),
            JsonValueType::Number => Fact::Num(v.GetNumber().ok().filter(|n| n.is_finite())?),
            JsonValueType::String => {
                Fact::Text(v.GetString().ok()?.to_string_lossy().chars().take(LONGEST).collect())
            }
            _ => return None,
        })
    };
    v.and_then(get).unwrap_or_default()
}

fn entries(rows: &IJsonValue, row: &[(String, Path)], most: usize) -> Vec<Facts> {
    let one = |get: &dyn Fn(&[String]) -> Option<IJsonValue>| -> Facts {
        row.iter().map(|(n, p)| (n.clone(), fact(get(p)))).collect()
    };
    if let Ok(all) = rows.GetArray() {
        let all = (0..most).map_while(|i| item(&all, i));
        return all.map(|e| one(&|p| at(&e, p))).collect();
    }
    let Ok(group) = rows.GetObject() else { return vec![] };
    // A group of lists: the first name says which list, and the rest goes on from its entry.
    let column = |p: &[String], group: &JsonObject| {
        let (first, rest) = p.split_first()?;
        let name = HSTRING::from(first);
        let list = group.HasKey(&name).ok()?.then(|| group.GetNamedArray(&name).ok()).flatten()?;
        Some((list, rest.to_vec()))
    };
    let columns: Vec<_> = row.iter().map(|(n, p)| (n, column(p, &group))).collect();
    let lengths = columns.iter().filter_map(|c| c.1.as_ref()?.0.Size().ok());
    let long = lengths.max().unwrap_or(0) as usize;
    let one = |i: usize| -> Facts {
        let of = |c: &Option<(JsonArray, Path)>| c.as_ref().and_then(|(l, rest)| at(&item(l, i)?, rest));
        columns.iter().map(|(n, c)| (n.to_string(), fact(of(c)))).collect()
    };
    (0..long.min(most)).map(one).collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use Fact::*;

    fn path(p: &str) -> Path {
        if p == "." { vec![] } else { p.split('.').map(String::from).collect() }
    }
    fn pick(from: &str, p: &str) -> Result<Fact, String> {
        let cut = Cut { pick: vec![("x".into(), path(p))], rows: None };
        cut.take(from.as_bytes()).map(|f| f.values[0].1.clone())
    }
    fn list(from: &str, rows: &str, row: &[&str]) -> Vec<Vec<Fact>> {
        let row = row.iter().map(|p| (p.to_string(), path(p))).collect();
        let cut = Cut { pick: vec![], rows: Some((path(rows), row)) };
        let all = cut.take(from.as_bytes()).unwrap().list;
        all.into_iter().map(|e| e.into_iter().map(|f| f.1).collect()).collect()
    }
    fn text(t: &str) -> Fact {
        Text(t.into())
    }

    #[test]
    fn a_path_leads_to_a_value() {
        let j = r#"{"a":{"b":3.5,"n":null,"t":"é \u00fc \" [","yes":true},"items":[{"name":"one"},7],"":{}}"#;
        for (p, want) in [
            ("a.b", Num(3.5)),
            ("a.t", text("é ü \" [")),
            ("a.yes", Flag(true)),
            ("items.0.name", text("one")),
            ("items.1", Num(7.0)),
            ("a.n", Nothing),
            ("a", Nothing),
            ("items", Nothing),
            ("a.c", Nothing),
            ("a.b.c", Nothing),
            ("items.2", Nothing),
            ("items.-1", Nothing),
            ("items.99999999999999999999", Nothing),
            ("items.4294967296", Nothing),
            ("items.x", Nothing),
        ] {
            assert_eq!(pick(j, p), Ok(want), "{p}");
        }
        assert_eq!(pick("\u{feff}12", "."), Ok(Num(12.0)));
    }

    #[test]
    fn both_kinds_of_lists() {
        let rows = r#"{"r":[{"t":"a","v":{"w":1}},{"t":"b"},3]}"#;
        let want = [[text("a"), Num(1.0)], [text("b"), Nothing], [Nothing, Nothing]];
        assert_eq!(list(rows, "r", &["t", "v.w"]), want);
        assert_eq!(list("[1,2]", ".", &["."]), [[Num(1.0)], [Num(2.0)]]);
        // As the weather comes.
        let group = r#"{"daily":{"time":["d1","d2","d3"],"high":[1,2],"o":[{"p":5}],"unit":"C"}}"#;
        let want = [
            [text("d1"), Num(1.0), Num(5.0), Nothing],
            [text("d2"), Num(2.0), Nothing, Nothing],
            [text("d3"), Nothing, Nothing, Nothing],
        ];
        assert_eq!(list(group, "daily", &["time", "high", "o.p", "unit"]), want);
        for nothing in ["gone", "daily.unit", "daily.time.7"] {
            assert_eq!(list(group, nothing, &["time"]), Vec::<Vec<Fact>>::new(), "{nothing}");
        }
        let long = format!("[{}0]", "0,".repeat(700));
        assert_eq!(list(&long, ".", &["."]).len(), MOST);
        assert_eq!(list(&format!("{{\"a\":{long}}}"), ".", &["a"]).len(), MOST);
    }

    #[test]
    fn harmful_answers_end_soon() {
        for bad in ["", "<html>", "{", "{\"a\":1", "nan", "{\"a\":1}}", "\u{0}", "[1,,2]"] {
            assert_eq!(pick(bad, "."), Err("The answer is not JSON".into()), "{bad}");
        }
        assert!(Cut::default().take(&[b'"', 0xff, 0xfe, b'"']).is_err());
        // Half of a letter that takes two.
        assert!(matches!(pick(r#""\ud800x""#, "."), Ok(Text(_)) | Err(_)));
        let deep = |n: usize| format!("{}1{}", "[".repeat(n), "]".repeat(n));
        assert!(pick(&deep(64), ".").is_ok());
        assert!(pick(&deep(65), ".").unwrap_err().contains("inside each other"));
        assert!(pick(&"[".repeat(1 << 20), ".").unwrap_err().contains("inside each other"));
        assert!(pick(&"{\"a\":".repeat(100_000), ".").unwrap_err().contains("inside each other"));
        assert!(pick(&format!("[{}1]", "1,".repeat(500_000)), ".").unwrap_err().contains("too many values"));
        assert!(matches!(pick("1e999", "."), Ok(Nothing) | Err(_)));
        let Ok(Text(t)) = pick(&format!("\"{}\"", "é".repeat(400_000)), ".") else { panic!() };
        assert_eq!(t.chars().count(), 5000);
    }
}
