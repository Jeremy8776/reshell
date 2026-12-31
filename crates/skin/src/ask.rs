//! `[ask.name]`: what the person fills in, such as a town or a key. A skin that is passed on has the questions and not
//! the answers. Reshell keeps those, and only the person can change them, on the page of the skin in the control panel.
//!
//! Invariants:
//! - A secret never becomes a value: it is not in the record that text, conditions and scripts are given. It only goes
//!   into the address or header of a source at the one host that `to` names.
//! - A folder that was filled in stands in the skin like one that was written there, before the person is asked about it.
//!   So the question names the real folder, and another folder is another question.
//! - A web address that was filled in is a whole one, and its host stands in the skin in the same way. It is the only
//!   answer that decides where something goes. No other answer can.
use crate::feed::Origin;
use crate::read::named;
use crate::read_feed::folder_name;
use crate::reader::{Reader, Section, did_you_mean};
use crate::skin::Skin;
use crate::value::{Name, Record, Val};
use reshell_address::{Host, Url};
use toml::de::DeValue;

/// In one skin.
const MOST_ASKS: usize = 20;
const MOST_CHOICES: usize = 50;
/// Letters of an answer.
const LONGEST: usize = 500;
const LONGEST_SECRET: usize = 1000;

#[derive(Clone, Debug, PartialEq)]
pub struct Ask {
    pub name: String,
    /// What the person reads.
    pub label: String,
    pub kind: AskKind,
    /// Until somebody says otherwise. Empty: none.
    pub default: String,
}

#[derive(Clone, Debug, PartialEq)]
pub enum AskKind {
    Text,
    Number,
    Choice(Vec<String>),
    Folder,
    /// Of something on the web, whole. Its host is a part of the question.
    Address,
    /// Such as a key. `to`: the only host that gets it, as [`Host`] writes it.
    Secret {
        to: String,
    },
}

impl Ask {
    pub fn secret(&self) -> bool {
        matches!(self.kind, AskKind::Secret { .. })
    }

    /// What was typed, as it is kept, or why it cannot be the answer. The message never has the answer in it.
    pub fn accept(&self, typed: &str) -> Result<String, String> {
        let t = typed.trim();
        let most = match self.kind {
            AskKind::Secret { .. } => LONGEST_SECRET,
            AskKind::Address => reshell_address::LONGEST,
            _ => LONGEST,
        };
        if t.is_empty() {
            return Err("It is empty".into());
        }
        if t.chars().count() > most {
            return Err(format!("It is longer than {most} characters"));
        }
        if t.chars().any(char::is_control) {
            return Err("It has more than one line, or something that cannot be seen".into());
        }
        match &self.kind {
            AskKind::Text => {}
            AskKind::Number => {
                let n = t.replace(',', ".").parse::<f64>().ok().filter(|n| n.abs() <= 1e15);
                return n.map(|n| n.to_string()).ok_or_else(|| "It is not a number".into());
            }
            AskKind::Choice(all) if !all.iter().any(|c| c == t) => {
                return Err(format!("It has to be one of {}", all.join(", ")));
            }
            AskKind::Choice(_) => {}
            AskKind::Folder => folder_name(t)?,
            AskKind::Address => return address(t),
            AskKind::Secret { .. } if t.chars().any(|c| !c.is_ascii_graphic() && c != ' ') => {
                return Err("It has letters that no key has".into());
            }
            AskKind::Secret { .. } => {}
        }
        Ok(t.into())
    }

    /// What counts: what the person said, when it still fits, or else the default.
    pub fn answer(&self, said: Option<&str>) -> Option<String> {
        let said = said.and_then(|s| self.accept(s).ok());
        said.or_else(|| Some(self.default.clone()).filter(|d| !d.is_empty()))
    }
}

/// A whole address, as it is asked. The message does not have it in it.
fn address(typed: &str) -> Result<String, String> {
    // People leave out how it begins, as they may in a browser. What comes after # never goes out.
    let t = typed.split('#').next().unwrap_or("");
    let whole = if t.contains("://") { t.to_string() } else { format!("https://{t}") };
    Url::parse(&whole)
        .map(|u| u.whole())
        .map_err(|why| format!("It is not an address that can be asked: {why}"))
}

pub fn read(s: &Section) -> Vec<(Ask, usize)> {
    let mut out = vec![];
    for (name, span, v) in s.in_order() {
        if !named(s, name, span.start) {
            continue;
        }
        let DeValue::Table(t) = v.get_ref() else {
            s.wrong(name, v, &format!("a question, written as [ask.{name}]"));
            continue;
        };
        if out.len() == MOST_ASKS {
            s.rd.report(span.start, format!("a skin can ask for at most {MOST_ASKS} things"));
            break;
        }
        let one = Section::new(s.rd, &format!("ask.{name}"), span.start, Some(t));
        out.push((ask(&one, name), span.start));
        one.finish();
    }
    out
}

fn ask(s: &Section, name: &str) -> Ask {
    #[derive(Clone, Copy, PartialEq)]
    enum Sort {
        Text,
        Number,
        Choice,
        Folder,
        Address,
        Secret,
    }
    let all = [
        ("text", Sort::Text),
        ("number", Sort::Number),
        ("choice", Sort::Choice),
        ("folder", Sort::Folder),
        ("address", Sort::Address),
        ("secret", Sort::Secret),
    ];
    let sort = s.choice("kind", &all).unwrap_or(Sort::Text);
    let label = s.text("label").map_or(name, |(l, at)| {
        if l.trim().is_empty() || l.chars().count() > 60 || l.chars().any(char::is_control) {
            s.rd.report(at, "label must be one line of 1 to 60 characters");
        }
        l
    });
    let (of, to) = (s.texts("of"), s.text("to"));
    for (key, has, right) in [("of", s.has("of"), Sort::Choice), ("to", s.has("to"), Sort::Secret)] {
        if has && sort != right {
            let kind = if right == Sort::Choice { "choice" } else { "secret" };
            s.rd.report(s.at, format!("{key} only belongs to kind = \"{kind}\""));
        }
    }
    let kind = match sort {
        Sort::Text => AskKind::Text,
        Sort::Number => AskKind::Number,
        Sort::Folder => AskKind::Folder,
        Sort::Address => AskKind::Address,
        Sort::Choice => {
            let of = of.unwrap_or_default();
            if of.len() < 2 || of.len() > MOST_CHOICES {
                let how = "such as of = [\"small\", \"large\"]";
                s.rd.report(s.at, format!("a choice needs 2 to {MOST_CHOICES} things to choose from, {how}"));
            }
            for (c, at) in &of {
                if c.trim() != *c || c.is_empty() || c.len() > 100 || c.chars().any(char::is_control) {
                    s.rd.report(*at, "each choice must be one line of 1 to 100 characters");
                }
            }
            AskKind::Choice(of.into_iter().map(|c| c.0.into()).collect())
        }
        Sort::Secret => {
            if !s.has("to") {
                s.rd.report(s.at, "a secret needs to = and the one host that gets it");
            }
            let host = to.and_then(|(t, at)| Host::parse(t).map_err(|e| s.rd.report(at, e)).ok());
            AskKind::Secret { to: host.map_or(String::new(), |h| h.to_string()) }
        }
    };
    let mut out = Ask { name: name.into(), label: label.into(), kind, default: String::new() };
    if let Some(v) = s.get("default") {
        let at = v.span().start;
        let text = match v.get_ref() {
            DeValue::String(t) => t.to_string(),
            DeValue::Integer(_) | DeValue::Float(_) if out.kind == AskKind::Number => {
                s.as_number("default", v, -1e9..=1e9);
                match v.get_ref() {
                    DeValue::Integer(i) => i.as_str().into(),
                    DeValue::Float(f) => f.as_str().into(),
                    _ => String::new(),
                }
            }
            _ => {
                s.wrong("default", v, "text in \"quotes\"");
                return out;
            }
        };
        match out.accept(&text) {
            _ if out.secret() => {
                s.rd.report(at, "a secret has no default, because everybody can read the skin")
            }
            Ok(t) => out.default = t,
            Err(e) => s.rd.report(at, format!("default does not fit. {e}")),
        }
    }
    out
}

/// The name in `"{ask.place}"`, when a folder or a host is written like that.
pub(crate) fn placeholder(written: &str) -> Option<&str> {
    let n = written.strip_prefix("{ask.")?.strip_suffix('}')?;
    Some(n).filter(|n| !n.is_empty() && n.chars().all(|c| c.is_alphanumeric() || c == '_'))
}

pub(crate) fn missing(skin: &Skin, name: &str) -> String {
    let hint = did_you_mean(name, skin.ask.iter().map(|a| a.name.as_str()));
    format!("there is nothing called \"{name}\" to fill in. Write it as [ask.{name}]{hint}")
}

/// Where a panel or part has this value. A source may have it too, and there it can be right.
fn mention(src: &str, name: &str) -> usize {
    let part = |at: &usize| {
        let group = src[..*at].lines().rev().find(|l| l.trim_start().starts_with('['));
        !group.is_some_and(|g| g.trim_start().starts_with("[data"))
    };
    let full = format!("ask.{name}");
    let mut all = src.match_indices(&full).map(|m| m.0).filter(part);
    // In front of the first of them is only the group with its name.
    all.find(|at| !src[..*at].ends_with('[')).unwrap_or(0)
}

/// What only shows when the whole file has been read. `at`: where each stands.
pub fn check(rd: &Reader, src: &str, skin: &Skin, at: &[usize]) {
    for (a, at) in skin.ask.iter().zip(at) {
        if let AskKind::Secret { to } = &a.kind
            && !to.is_empty()
            && !skin.asks.web.contains(to)
        {
            rd.report(*at, format!("this needs permission: add web = [\"{to}\"] under [permissions]"));
        }
    }
    check_hosts(rd, src, skin);
    for n in skin.names() {
        let Name::Ask(n) = n else { continue };
        let at = mention(src, n);
        match skin.asked(n) {
            None => rd.report(at, missing(skin, n)),
            Some(a) if a.secret() => {
                let only = "It works only in address and header of a source";
                rd.report(at, format!("\"ask.{n}\" is a secret, which nothing can show or compare. {only}"));
            }
            _ => {}
        }
    }
}

/// A folder of a source, or one in `folders`.
pub(crate) fn check_folder(rd: &Reader, skin: &Skin, at: usize, folder: &str) {
    let Some(n) = placeholder(folder) else { return };
    match skin.asked(n).map(|a| &a.kind) {
        None => rd.report(at, missing(skin, n)),
        Some(AskKind::Folder) => {}
        Some(_) => rd.report(at, format!("\"ask.{n}\" needs kind = \"folder\" to stand here")),
    }
}

/// Those in `web` of `[permissions]`.
fn check_hosts(rd: &Reader, src: &str, skin: &Skin) {
    for (host, n) in skin.asks.web.iter().filter_map(|h| Some((h, placeholder(h)?))) {
        let group = |at: usize| src[..at].lines().rev().find(|l| l.trim_start().starts_with('['));
        let its = |at: &usize| group(*at).is_some_and(|g| g.contains("permissions"));
        let at = src.match_indices(&host[..]).map(|m| m.0).find(its).unwrap_or(0);
        match skin.asked(n).map(|a| &a.kind) {
            None => rd.report(at, missing(skin, n)),
            Some(AskKind::Address) => {}
            Some(_) => rd.report(at, format!("\"ask.{n}\" needs kind = \"address\" to stand here")),
        }
    }
}

/// Each once, in the same order.
fn once(all: &mut Vec<String>) {
    let mut seen = vec![];
    all.retain(|f| {
        !seen.contains(f) && {
            seen.push(f.clone());
            true
        }
    });
}

impl Skin {
    pub fn asked(&self, name: &str) -> Option<&Ask> {
        self.ask.iter().find(|a| a.name == name)
    }

    /// The values of `ask.`, from what the person has said. A secret is never among them.
    pub fn answers(&self, said: &dyn Fn(&str) -> Option<String>) -> Record {
        let open = self.ask.iter().filter(|a| !a.secret());
        open.filter_map(|a| Some((a.name.clone(), Val::Text(a.answer(said(&a.name).as_deref())?)))).collect()
    }

    /// Put the folders and the hosts that the person has chosen in their places. One that is not chosen yet stays as it is
    /// written, and no source is read for it.
    pub(crate) fn put_places(&mut self, answers: &Record) {
        let real = |f: &mut String| {
            if let Some(Val::Text(t)) = placeholder(f).and_then(|n| answers.get(n)) {
                *f = t.clone();
            }
        };
        for f in &mut self.feeds {
            match &mut f.from {
                Origin::Folder { folder, .. } => real(folder),
                Origin::Search { folders, .. } => folders.iter_mut().for_each(real),
                _ => {}
            }
        }
        for all in [&mut self.asks.folders, &mut self.change, &mut self.search] {
            all.iter_mut().for_each(real);
            once(all);
        }
        for h in &mut self.asks.web {
            let said = placeholder(h).and_then(|n| answers.get(n));
            if let Some(Ok(u)) = said.map(|a| Url::parse(&a.show())) {
                *h = u.host.to_string();
            }
        }
        once(&mut self.asks.web);
    }

    /// The questions that have to be answered before this source can be read. `has`: whether there is an answer.
    pub fn unanswered(&self, from: &Origin, has: &dyn Fn(&str) -> bool) -> Vec<&Ask> {
        let names = match from {
            Origin::Web(w) => w.asks(),
            Origin::Folder { folder, .. } => placeholder(folder).into_iter().collect(),
            Origin::Search { folders, .. } => folders.iter().filter_map(|f| placeholder(f)).collect(),
            _ => vec![],
        };
        names.into_iter().filter(|n| !has(n)).filter_map(|n| self.asked(n)).collect()
    }
}
