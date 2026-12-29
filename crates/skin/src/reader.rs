//! Reads settings out of a TOML file and collects every mistake with its line, instead of stopping
//! at the first one. Unknown names are mistakes too, because a typo would otherwise do nothing.
use crate::Template;
use smooth_shapes::color::Color;
use std::cell::RefCell;
use std::collections::BTreeMap;
use std::fmt;
use std::ops::{Range, RangeInclusive};
use toml::Spanned;
use toml::de::{DeTable, DeValue};

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Problem {
    /// Empty: the skin file itself. Otherwise the name of a file beside it.
    pub file: String,
    /// Counted from 1. Zero when the problem has no place in the file.
    pub line: usize,
    pub column: usize,
    pub message: String,
}

impl fmt::Display for Problem {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        if !self.file.is_empty() {
            write!(f, "{}, ", self.file)?;
        }
        match (self.line, self.column) {
            (0, _) => {}
            (l, 0) => write!(f, "line {l}: ")?,
            (l, c) => write!(f, "line {l}, column {c}: ")?,
        }
        f.write_str(&self.message)
    }
}

/// Never empty; in the order of the file.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Problems(pub Vec<Problem>);

impl Problems {
    pub fn general(message: impl Into<String>) -> Problems {
        Problems(vec![Problem { file: String::new(), line: 0, column: 0, message: message.into() }])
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

/// A name in a `content` that no part has. It is left out and the rest is shown, so that a part can be deleted
/// without looking for every place that holds it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LeftOut {
    pub what: Problem,
    /// A part that nothing holds has nearly this name, so it was hardly deleted on purpose.
    pub typo: bool,
}

pub type Entry<'s> = Spanned<DeValue<'s>>;

pub struct Reader<'s> {
    src: &'s str,
    /// What kind of file it is, for messages.
    pub what: &'static str,
    /// It comes inside Reshell, so the limits for what others make are not for it.
    pub own: bool,
    pub colors: BTreeMap<String, Color>,
    problems: RefCell<Vec<(usize, String)>>,
    left_out: RefCell<Vec<(usize, String)>>,
    /// Every setting that was looked for: (section, name).
    asked: RefCell<Vec<(String, String)>>,
}

impl<'s> Reader<'s> {
    pub fn new(src: &'s str) -> Self {
        Reader {
            src,
            what: "a skin",
            own: false,
            colors: BTreeMap::new(),
            problems: RefCell::default(),
            left_out: RefCell::default(),
            asked: RefCell::default(),
        }
    }
    pub fn report(&self, at: usize, message: impl Into<String>) {
        self.problems.borrow_mut().push((at, message.into()));
    }
    pub fn leave_out(&self, at: usize, name: &str) {
        self.left_out.borrow_mut().push((at, name.into()));
    }
    /// In the order of the file. `loose` are the parts that nothing holds. Only one of those can be what was meant: beside
    /// a "lock" that has its place, a "clock" was deleted.
    pub fn left_out(&self, loose: &[&str]) -> Vec<LeftOut> {
        let mut all = self.left_out.borrow().clone();
        all.sort_by_key(|l| l.0);
        let one = |(at, name): (usize, String)| {
            let hint = did_you_mean(&name, loose.iter().copied());
            let message = format!("there is no [part.{name}], so it is left out{hint}");
            LeftOut { what: self.problem(at, message), typo: !hint.is_empty() }
        };
        all.into_iter().map(one).collect()
    }
    pub fn asked(self) -> Vec<(String, String)> {
        self.asked.into_inner()
    }
    pub fn problems(&self) -> Option<Problems> {
        let mut all = self.problems.borrow().clone();
        all.sort_by_key(|p| p.0);
        all.dedup();
        let list: Vec<_> = all.into_iter().map(|(at, message)| self.problem(at, message)).collect();
        (!list.is_empty()).then_some(Problems(list))
    }
    fn problem(&self, at: usize, message: String) -> Problem {
        let before = &self.src.as_bytes()[..at.min(self.src.len())];
        let start = before.iter().rposition(|b| *b == b'\n').map_or(0, |i| i + 1);
        Problem {
            file: String::new(),
            line: before.iter().filter(|b| **b == b'\n').count() + 1,
            column: String::from_utf8_lossy(&before[start..]).chars().count() + 1,
            message,
        }
    }

    pub fn parse_color(&self, s: &str) -> Result<Color, String> {
        color(s, &self.colors)
    }
}

/// `#rgb`, `#rrggbb`, `#rrggbbaa`, `none`, or a name from `[colors]`.
pub fn color(s: &str, named: &BTreeMap<String, Color>) -> Result<Color, String> {
    if s == "none" {
        return Ok(Color::BLACK.alpha(0.0));
    }
    let Some(h) = s.strip_prefix('#') else {
        return named.get(s).copied().ok_or_else(|| {
            let hint = did_you_mean(s, named.keys().map(String::as_str));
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
        let mut known = self.known.borrow_mut();
        if !known.contains(&key) {
            known.push(key);
        }
        self.rd.asked.borrow_mut().push((self.name.clone(), key.into()));
        self.table?.get(key)
    }
    pub fn entries(&self) -> impl Iterator<Item = (&'r str, Range<usize>, &'r Entry<'s>)> + use<'r, 's> {
        self.table.into_iter().flat_map(|t| t.iter()).map(|(k, v)| (k.get_ref().as_ref(), k.span(), v))
    }
    pub fn wrong(&self, key: &str, v: &Entry, want: &str) {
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

    /// Everything in it, in the order of the file.
    pub fn in_order(&self) -> Vec<(&'r str, Range<usize>, &'r Entry<'s>)> {
        let mut all: Vec<_> = self.entries().collect();
        all.sort_by_key(|e| e.1.start);
        all
    }
    pub fn has(&self, key: &str) -> bool {
        self.table.is_some_and(|t| t.contains_key(key))
    }

    /// Like the other readers here: `None` when it is missing, or wrong and reported.
    pub fn number(&self, key: &'static str, range: RangeInclusive<f32>) -> Option<f32> {
        let v = self.get(key)?;
        self.as_number(key, v, range)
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

    pub fn flag(&self, key: &'static str) -> Option<bool> {
        let v = self.get(key)?;
        let b = v.get_ref().as_bool();
        if b.is_none() {
            self.wrong(key, v, "true or false");
        }
        b
    }

    pub fn choice<T: Copy>(&self, key: &'static str, all: &[(&str, T)]) -> Option<T> {
        let (s, at) = self.text(key)?;
        let found = all.iter().find(|c| c.0 == s).map(|c| c.1);
        if found.is_none() {
            let names: Vec<_> = all.iter().map(|c| format!("\"{}\"", c.0)).collect();
            self.rd.report(at, format!("{key} must be {}, not \"{s}\"", names.join(" or ")));
        }
        found
    }
    pub fn template(&self, key: &'static str) -> Option<Template> {
        let (t, at) = self.text(key)?;
        Template::parse(t).map_err(|e| self.rd.report(at, format!("{key}: {e}"))).ok()
    }
    /// A list of texts, or a single one.
    pub fn texts(&self, key: &'static str) -> Option<Vec<(&'r str, usize)>> {
        let v = self.get(key)?;
        match v.get_ref() {
            DeValue::Array(list) => {
                for e in list.iter().filter(|e| !e.get_ref().is_str()) {
                    self.wrong(key, e, "a list of names in \"quotes\"");
                }
                Some(list.iter().filter_map(|e| Some((e.get_ref().as_str()?, e.span().start))).collect())
            }
            _ => self.text(key).map(|t| vec![t]),
        }
    }

    /// Report every name nobody asked for.
    pub fn finish(self) {
        self.finish_ref();
    }
    pub fn finish_ref(&self) {
        self.finish_except(|_| false);
    }
    /// The same, but not for those that have been read already in another way.
    pub fn finish_except(&self, read: impl Fn(&DeValue) -> bool) {
        let known = self.known.borrow();
        for (k, span, v) in self.entries() {
            if known.contains(&k) || read(v.get_ref()) {
                continue;
            }
            let place = if self.name.is_empty() { self.rd.what.into() } else { format!("[{}]", self.name) };
            let hint = nearest(k, known.iter().copied())
                .map_or(format!(". Known here: {}", known.join(", ")), |n| {
                    format!(". Did you mean \"{n}\"?")
                });
            self.rd.report(span.start, format!("{place} has no setting \"{k}\"{hint}"));
        }
    }
}

/// The end of a message about a name that does not exist.
pub fn did_you_mean<'a>(s: &str, all: impl Iterator<Item = &'a str>) -> String {
    nearest(s, all).map_or(String::new(), |n| format!(". Did you mean \"{n}\"?"))
}

pub fn nearest<'a>(s: &str, all: impl Iterator<Item = &'a str>) -> Option<&'a str> {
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
