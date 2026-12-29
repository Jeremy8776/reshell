//! The values that skins want to have again after a restart (`remember = [...]`), in a file beside the settings. Which ones
//! that may be, the crate `skin` says: see `remember.rs` there.
use crate::app::{App, KEEP};
use crate::home;
use crate::store;
use crate::watch::plain;
use reshell_skin::{Record, Val};
use std::collections::BTreeMap;
use std::path::Path;
use toml::de::{DeTable, DeValue};

const NAME: &str = "remembered.toml";
/// A slider that is dragged changes its value many times a second. The file is written once it rests.
const REST_MS: u32 = 1000;

/// By the file of the skin.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Remembered {
    all: BTreeMap<String, Record>,
    /// The file does not say this yet.
    news: bool,
}

/// As TOML has it. A number of 0 to 9 letters without a point would come back as another kind of number, which is all the same.
fn written(v: &Val) -> Option<String> {
    Some(match v {
        Val::Flag(b) => b.to_string(),
        Val::Num(n) => format!("{n:?}"),
        Val::Text(t) => quoted(t),
        Val::List(l) => {
            let one = |r: &Record| {
                let all = r.iter().filter_map(|(n, v)| Some(format!("{} = {}", quoted(n), written(v)?)));
                format!("{{ {} }}", all.collect::<Vec<_>>().join(", "))
            };
            format!("[{}]", l.iter().map(one).collect::<Vec<_>>().join(", "))
        }
        _ => return None,
    })
}

/// Any text, also one with the end of a line in it.
fn quoted(t: &str) -> String {
    let one = |c: char| match c {
        '"' | '\\' => format!("\\{c}"),
        c if c.is_control() => format!("\\U{:08X}", c as u32),
        c => c.into(),
    };
    format!("\"{}\"", t.chars().map(one).collect::<String>())
}

fn value(v: &DeValue) -> Option<Val> {
    Some(match v {
        DeValue::String(t) => Val::Text(t.to_string()),
        DeValue::Boolean(b) => Val::Flag(*b),
        DeValue::Integer(n) => Val::Num(n.as_str().parse().ok()?),
        DeValue::Float(n) => Val::Num(n.as_str().parse().ok().filter(|n: &f64| n.is_finite())?),
        DeValue::Array(l) => {
            Val::List(l.iter().map(|r| record(r.get_ref().as_table()?)).collect::<Option<_>>()?)
        }
        _ => return None,
    })
}

fn record(t: &DeTable) -> Option<Record> {
    t.iter().map(|(n, v)| Some((n.get_ref().to_string(), value(v.get_ref())?))).collect()
}

impl Remembered {
    pub fn read(folder: &Path) -> Remembered {
        let text = std::fs::read(folder.join(NAME)).unwrap_or_default();
        Remembered::parse(&String::from_utf8_lossy(&text)).0
    }

    /// And whether everything made sense.
    fn parse(text: &str) -> (Remembered, bool) {
        let mut out = Remembered::default();
        let Ok(t) = DeTable::parse(text) else { return (out, false) };
        let Some(list) = t.get_ref().get("skin") else { return (out, true) };
        let Some(list) = list.get_ref().as_array() else { return (out, false) };
        let one = |v: &DeValue| {
            let t = v.as_table()?;
            let file = plain(Path::new(t.get("file")?.get_ref().as_str()?));
            Some((file, record(t.get("my")?.get_ref().as_table()?)?))
        };
        out.all = list.iter().filter_map(|v| one(v.get_ref())).collect();
        let whole = out.all.len() == list.len();
        (out, whole)
    }

    fn text(&self) -> String {
        let mut out =
            "# What skins remember for you, such as a view. Reshell writes this file.\n".to_string();
        for (file, my) in &self.all {
            out += &format!("\n[[skin]]\nfile = {}\n[skin.my]\n", quoted(file));
            for (n, v) in my {
                out += &written(v).map(|v| format!("{} = {v}\n", quoted(n))).unwrap_or_default();
            }
        }
        out
    }

    pub fn of(&self, skin: &Path) -> Option<&Record> {
        self.all.get(&plain(skin))
    }

    /// True: that is new. A skin that remembers nothing any more is forgotten.
    fn keep(&mut self, skin: &Path, my: Record) -> bool {
        let skin = plain(skin);
        let new = if my.is_empty() {
            self.all.remove(&skin).is_some()
        } else {
            self.all.insert(skin, my.clone()).is_none_or(|old| old != my)
        };
        self.news |= new;
        new
    }

    /// Write what is new.
    fn write(&mut self, folder: &Path) -> Result<(), String> {
        if !std::mem::take(&mut self.news) {
            return Ok(());
        }
        store::write(folder, NAME, &self.text(), |old| Remembered::parse(old).1)
    }
}

/// What is kept from now on of a skin that names these. What is not among the news stays: another window of the skin may have
/// kept it meanwhile, or it is too long now to be kept.
fn with_news(known: Option<&Record>, kept: impl Fn(&str) -> bool, news: Record) -> Record {
    let old = known.into_iter().flatten().filter(|v| kept(v.0));
    let mut all: Record = old.map(|(n, v)| (n.clone(), v.clone())).collect();
    all.extend(news);
    all
}

impl App {
    /// The skin at hand begins: what it wants to have again.
    pub fn recall_values(&mut self) {
        if let Some(r) = self.remembered.of(&self.desk.file) {
            self.desk.session.recall(self.desk.live.skin(), r);
        }
    }

    /// After each round of events.
    pub fn follow_values(&mut self) {
        let mut new = false;
        let mut told = vec![];
        let own = self.panel.as_deref_mut();
        let all = std::iter::once(&mut self.desk).chain(&mut self.rest).chain(own);
        for d in all.filter(|d| d.shown && (d.read || d.own)) {
            let Some((news, lists)) = d.values_news() else { continue };
            let all = with_news(self.remembered.of(&d.file), |n| d.live.skin().remembers(n), news);
            new |= self.remembered.keep(&d.file, all);
            if !lists.is_empty() {
                told.push((d.number, d.file.clone(), lists));
            }
        }
        for (number, file, lists) in told {
            for d in self.desks_mut().filter(|d| !d.own && d.shown && d.number != number && d.file == file) {
                d.session.my.extend(lists.clone());
                d.remembers.extend(lists.clone());
                d.changed = true;
            }
        }
        if new {
            self.timer(KEEP, REST_MS);
        }
    }

    pub fn keep_values(&mut self) {
        self.stop(KEEP);
        if let Err(e) = self.remembered.write(&home::folder()) {
            eprintln!("{e}");
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_is_not_new_stays_as_long_as_the_skin_names_it() {
        let one = |n: &str, v: f64| Record::from([(n.to_string(), Val::Num(v))]);
        let mut known = one("pins", 1.0);
        known.extend(one("view", 2.0));
        known.extend(one("gone", 3.0));
        let kept = |n: &str| ["pins", "view", "new"].contains(&n);
        // The pins are too many now, so nothing is said of them.
        let got = with_news(Some(&known), kept, one("view", 4.0));
        assert_eq!(got, Record::from([("pins".into(), Val::Num(1.0)), ("view".into(), Val::Num(4.0))]));
        assert_eq!(with_news(None, kept, one("new", 5.0)), one("new", 5.0));
    }

    #[test]
    fn values_are_there_again() {
        let folder = std::env::temp_dir().join(format!("reshell-remembered-{}", std::process::id()));
        assert_eq!(Remembered::read(&folder), Remembered::default());
        let text = |t: &str| Val::Text(t.into());
        let pin = Record::from([("name".into(), text("it's \"a\"\\ \n ü")), ("at".into(), Val::Num(-0.25))]);
        let my = Record::from([
            ("view".into(), text("large")),
            ("hidden".into(), Val::Flag(true)),
            ("size".into(), Val::Num(1e9)),
            ("pins".into(), Val::List(vec![pin, Record::new()])),
            ("none".into(), Val::List(vec![])),
        ]);
        let (a, mut r) = (Path::new(r"E:\it's\Skin.toml"), Remembered::default());
        assert!(r.keep(a, my.clone()) && !r.keep(a, my.clone()));
        r.keep(Path::new("b.toml"), Record::from([("x".into(), Val::Flag(false))]));
        r.write(&folder).unwrap();
        let again = Remembered::read(&folder);
        assert_eq!((again.of(Path::new("E:/it's/skin.toml")), &again), (Some(&my), &r));
        assert!(r.keep(a, Record::new()) && r.of(a).is_none() && !r.keep(a, Record::new()));
        std::fs::remove_dir_all(folder).unwrap();
        for bad in
            ["x", "skin = 1", "[[skin]]\nfile = 'a'", "[[skin]]\nfile = 'a'\n[skin.my]\nx = 2026-01-01"]
        {
            assert!(!Remembered::parse(bad).1, "{bad}");
        }
    }
}
