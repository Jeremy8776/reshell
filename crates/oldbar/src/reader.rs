//! Reads settings out of a TOML file and collects every mistake with its line, instead of stopping
//! at the first one. Unknown names are mistakes too, because a typo would otherwise do nothing.
use smooth_shapes::color::Color;
use std::cell::RefCell;
use std::collections::BTreeMap;
use std::fmt;
use std::ops::{Range, RangeInclusive};
use toml::Spanned;
use toml::de::{DeTable, DeValue};

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Problem {
    /// Counted from 1. Zero when the problem has no place in the file.
    pub line: usize,
    pub column: usize,
    pub message: String,
}

impl fmt::Display for Problem {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        if self.line > 0 {
            write!(f, "line {}, column {}: ", self.line, self.column)?;
        }
        f.write_str(&self.message)
    }
}

/// Never empty; in the order of the file.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Problems(pub Vec<Problem>);

impl Problems {
    pub fn general(message: impl Into<String>) -> Problems {
        Problems(vec![Problem { line: 0, column: 0, message: message.into() }])
    }
}

impl fmt::Display for Problems {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        for (i, p) in self.0.iter().enumerate() {
            write!(f, "{}{p}", if i > 0 { "\n" } else { "" })?;
        }
        Ok(())
    }
}

type Entry<'s> = Spanned<DeValue<'s>>;

pub struct Reader<'s> {
    src: &'s str,
    pub colors: BTreeMap<String, Color>,
    problems: RefCell<Vec<(usize, String)>>,
    /// Every setting that was looked for: (section, name).
    asked: RefCell<Vec<(String, String)>>,
}

impl<'s> Reader<'s> {
    pub fn new(src: &'s str) -> Self {
        Reader { src, colors: BTreeMap::new(), problems: RefCell::default(), asked: RefCell::default() }
    }
    pub fn report(&self, at: usize, message: impl Into<String>) {
        self.problems.borrow_mut().push((at, message.into()));
    }
    pub fn asked(self) -> Vec<(String, String)> {
        self.asked.into_inner()
    }
    pub fn problems(&self) -> Option<Problems> {
        let mut all = self.problems.borrow().clone();
        all.sort_by_key(|p| p.0);
        all.dedup();
        let list = all.into_iter().map(|(at, message)| {
            let before = &self.src.as_bytes()[..at.min(self.src.len())];
            let start = before.iter().rposition(|b| *b == b'\n').map_or(0, |i| i + 1);
            Problem {
                line: before.iter().filter(|b| **b == b'\n').count() + 1,
                column: String::from_utf8_lossy(&before[start..]).chars().count() + 1,
                message,
            }
        });
        let list: Vec<_> = list.collect();
        (!list.is_empty()).then_some(Problems(list))
    }

    /// `#rgb`, `#rrggbb`, `#rrggbbaa`, `none`, or a name from `[colors]`.
    pub fn parse_color(&self, s: &str) -> Result<Color, String> {
        if s == "none" {
            return Ok(Color::BLACK.alpha(0.0));
        }
        let Some(h) = s.strip_prefix('#') else {
            return self.colors.get(s).copied().ok_or_else(|| {
                let hint = nearest(s, self.colors.keys().map(String::as_str))
                    .map_or(String::new(), |n| format!(". Did you mean \"{n}\"?"));
                format!("\"{s}\" is not a colour. Use \"#rrggbb\", \"none\" or a name from [colors]{hint}")
            });
        };
        let wrong = || format!("\"{s}\" is not a colour. After # come 3, 6 or 8 digits from 0-9 and a-f");
        if !h.bytes().all(|b| b.is_ascii_hexdigit()) {
            return Err(wrong());
        }
        let wide: String = if h.len() == 3 { h.chars().flat_map(|c| [c, c]).collect() } else { h.into() };
        if wide.len() != 6 && wide.len() != 8 {
            return Err(wrong());
        }
        let byte = |i: usize| u8::from_str_radix(&wide[i..i + 2], 16).unwrap_or(0) as f32 / 255.0;
        let a = if wide.len() == 8 { byte(6) } else { 1.0 };
        Ok(Color { r: byte(0), g: byte(2), b: byte(4), a })
    }
}

/// One table of the file. A missing one behaves like an empty one.
pub struct Section<'r, 's> {
    pub rd: &'r Reader<'s>,
    pub name: String,
    pub at: usize,
    table: Option<&'r DeTable<'s>>,
    known: RefCell<Vec<&'static str>>,
}

fn kind(v: &DeValue) -> &'static str {
    match v {
        DeValue::String(_) => "text",
        DeValue::Integer(_) | DeValue::Float(_) => "a number",
        DeValue::Boolean(_) => "true or false",
        DeValue::Datetime(_) => "a date",
        DeValue::Array(_) => "a list",
        DeValue::Table(_) => "a group of settings",
    }
}

impl<'r, 's> Section<'r, 's> {
    pub fn new(rd: &'r Reader<'s>, name: &str, at: usize, table: Option<&'r DeTable<'s>>) -> Self {
        Section { rd, name: name.into(), at, table, known: RefCell::default() }
    }
    pub fn get(&self, key: &'static str) -> Option<&'r Entry<'s>> {
        self.known.borrow_mut().push(key);
        self.rd.asked.borrow_mut().push((self.name.clone(), key.into()));
        self.table?.get(key)
    }
    pub fn entries(&self) -> impl Iterator<Item = (&'r str, Range<usize>, &'r Entry<'s>)> + use<'r, 's> {
        self.table.into_iter().flat_map(|t| t.iter()).map(|(k, v)| (k.get_ref().as_ref(), k.span(), v))
    }
    fn wrong(&self, key: &str, v: &Entry, want: &str) {
        self.rd.report(v.span().start, format!("{key} must be {want}, not {}", kind(v.get_ref())));
    }

    pub fn sub(&self, key: &'static str) -> Section<'r, 's> {
        let name = if self.name.is_empty() { key.into() } else { format!("{}.{key}", self.name) };
        let (at, table) = match self.get(key) {
            None => (self.at, None),
            Some(v) => match v.get_ref() {
                DeValue::Table(t) => (v.span().start, Some(t)),
                _ => {
                    self.wrong(key, v, &format!("a group of settings, written as [{name}]"));
                    (v.span().start, None)
                }
            },
        };
        Section::new(self.rd, &name, at, table)
    }

    pub fn text(&self, key: &'static str) -> Option<(&'r str, usize)> {
        let v = self.get(key)?;
        match v.get_ref() {
            DeValue::String(s) if s.len() > 500 => {
                self.rd.report(v.span().start, format!("{key} is longer than 500 characters"));
                None
            }
            DeValue::String(s) => Some((s.as_ref(), v.span().start)),
            _ => {
                self.wrong(key, v, "text in \"quotes\"");
                None
            }
        }
    }

    pub fn number(&self, key: &'static str, default: f32, range: RangeInclusive<f32>) -> f32 {
        let Some(v) = self.get(key) else { return default };
        self.as_number(key, v, range).unwrap_or(default)
    }
    pub fn as_number(&self, key: &str, v: &Entry, range: RangeInclusive<f32>) -> Option<f32> {
        let n = match v.get_ref() {
            DeValue::Integer(i) if i.radix() == 10 => i.as_str().parse::<f32>().ok(),
            DeValue::Float(f) => f.as_str().parse::<f32>().ok(),
            _ => {
                self.wrong(key, v, "a number");
                return None;
            }
        };
        match n.filter(|n| range.contains(n)) {
            None => {
                let (lo, hi) = range.into_inner();
                self.rd.report(v.span().start, format!("{key} must be a number from {lo} to {hi}"));
                None
            }
            n => n,
        }
    }

    pub fn flag(&self, key: &'static str, default: bool) -> bool {
        match self.get(key).map(|v| (v, v.get_ref())) {
            None => default,
            Some((_, DeValue::Boolean(b))) => *b,
            Some((v, _)) => {
                self.wrong(key, v, "true or false");
                default
            }
        }
    }

    pub fn choice<T: Copy>(&self, key: &'static str, default: T, all: &[(&str, T)]) -> T {
        let Some((s, at)) = self.text(key) else { return default };
        all.iter().find(|c| c.0 == s).map_or_else(
            || {
                let names: Vec<_> = all.iter().map(|c| format!("\"{}\"", c.0)).collect();
                self.rd.report(at, format!("{key} must be {}, not \"{s}\"", names.join(" or ")));
                default
            },
            |c| c.1,
        )
    }

    pub fn color(&self, key: &'static str, default: Color) -> Color {
        let Some((s, at)) = self.text(key) else { return default };
        self.rd.parse_color(s).unwrap_or_else(|e| {
            self.rd.report(at, format!("{key}: {e}"));
            default
        })
    }

    /// One colour, or a list of two: top and bottom.
    pub fn colors(&self, key: &'static str, default: (Color, Color)) -> (Color, Color) {
        let Some(v) = self.table.and_then(|t| t.get(key)) else {
            self.get(key);
            return default;
        };
        let DeValue::Array(list) = v.get_ref() else {
            let c = self.color(key, default.0);
            return (c, c);
        };
        self.get(key);
        let mut out = vec![];
        for e in list.iter() {
            match e.get_ref() {
                DeValue::String(s) => match self.rd.parse_color(s) {
                    Ok(c) => out.push(c),
                    Err(m) => self.rd.report(e.span().start, format!("{key}: {m}")),
                },
                _ => self.wrong(key, e, "a colour in \"quotes\""),
            }
        }
        if list.len() != 2 {
            self.rd.report(
                v.span().start,
                format!("{key} must be one colour, or a list of two: top and bottom"),
            );
        }
        if let [a, b] = out[..] { (a, b) } else { default }
    }

    /// Report every name nobody asked for.
    pub fn finish(self) {
        let known = self.known.borrow();
        for (k, span, _) in self.entries() {
            if known.contains(&k) {
                continue;
            }
            let place = if self.name.is_empty() { "a skin".into() } else { format!("[{}]", self.name) };
            let hint = nearest(k, known.iter().copied())
                .map_or(format!(". Known here: {}", known.join(", ")), |n| {
                    format!(". Did you mean \"{n}\"?")
                });
            self.rd.report(span.start, format!("{place} has no setting \"{k}\"{hint}"));
        }
    }
}

fn nearest<'a>(s: &str, all: impl Iterator<Item = &'a str>) -> Option<&'a str> {
    all.map(|n| (distance(s, n), n)).filter(|(d, n)| *d <= 1 + n.len() / 4).min().map(|x| x.1)
}

/// How many letters have to change to get from one word to the other.
fn distance(a: &str, b: &str) -> usize {
    let b: Vec<char> = b.chars().collect();
    let mut row: Vec<usize> = (0..=b.len()).collect();
    for (i, x) in a.chars().take(64).enumerate() {
        let mut before = row[0];
        row[0] = i + 1;
        for (j, y) in b.iter().enumerate() {
            let cost = before + (x != *y) as usize;
            before = row[j + 1];
            row[j + 1] = cost.min(before + 1).min(row[j] + 1);
        }
    }
    row[b.len()]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn colours() {
        let mut r = Reader::new("");
        r.colors.insert("ink".into(), Color::WHITE);
        let hex = |s: &str| r.parse_color(s).map(|c| (c.hex(), (c.a * 255.0).round() as u8));
        assert_eq!(hex("#f00"), Ok(("#ff0000".into(), 255)));
        assert_eq!(hex("#336699"), Ok(("#336699".into(), 255)));
        assert_eq!(hex("#33669980"), Ok(("#336699".into(), 128)));
        assert_eq!(hex("ink"), Ok(("#ffffff".into(), 255)));
        assert_eq!(hex("none").unwrap().1, 0);
        assert!(hex("#12345").is_err() && hex("#ggg").is_err() && hex("#ééé").is_err() && hex("").is_err());
        assert!(hex("inkk").unwrap_err().contains("Did you mean \"ink\""));
    }

    #[test]
    fn near_names() {
        assert_eq!(nearest("colour", ["color", "size"].into_iter()), Some("color"));
        assert_eq!(nearest("zzz", ["color", "size"].into_iter()), None);
        assert_eq!(distance("padding", "pading"), 1);
    }
}
