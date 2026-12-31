//! Reads `[data.name]` with `from = "web"`, and what a skin wants to be allowed on the web.
use crate::ask::{AskKind, placeholder};
use crate::feed::{MOST_FEEDS, STATES};
use crate::read::named;
use crate::reader::{Reader, Section, did_you_mean};
use crate::skin::Skin;
use crate::web::{Filling, Path, Reads, Web};
use reshell_address::{Host, Target};
use toml::de::DeValue;

/// Names in `pick` or in `row`.
const MOST_NAMES: usize = 40;
const MOST_HEADERS: usize = 10;
const DEEPEST: usize = 20;

/// Those that belong to whoever asks, not to the skin. Everything that begins with `Proxy-` or `Sec-` as well.
const TAKEN: [&str; 14] = [
    "host",
    "cookie",
    "user-agent",
    "content-length",
    "transfer-encoding",
    "connection",
    "upgrade",
    "te",
    "trailer",
    "expect",
    "accept-encoding",
    "referer",
    "origin",
    "range",
];

/// What the skin wants to be allowed, each as [`Host`] or [`Target::permission`] writes it.
pub fn hosts(s: &Section) -> Vec<String> {
    let all = s.texts("web").unwrap_or_default();
    if let Some(h) = all.get(MOST_FEEDS) {
        s.rd.report(h.1, format!("a skin can ask for at most {MOST_FEEDS} hosts"));
    }
    let mut out: Vec<String> = vec![];
    for (h, at) in all {
        if placeholder(h).is_some() {
            // Its host stands here as soon as the person has filled it in. See `Skin::put_places`.
            if !out.iter().any(|o| o == h) {
                out.push(h.into());
            }
            continue;
        }
        let read = match Target::permitted(h) {
            Some(t) => t.map(|t| t.permission()),
            None => Host::parse(h).map(|h| h.to_string()),
        };
        match read {
            Ok(h) if !out.contains(&h) => out.push(h),
            Ok(_) => {}
            Err(e) => s.rd.report(at, e),
        }
    }
    out
}

/// What a feed gives, from the feed itself and from each of its entries. The crate `sources` uses the very same names.
const FEED: [&str; 1] = ["title"];
const FEED_ENTRY: [&str; 6] = ["id", "title", "text", "when", "link", "picture"];

pub fn read(s: &Section) -> Option<Web> {
    match s.choice("read", &[("json", Reads::Json), ("feed", Reads::Feed)]).unwrap_or_default() {
        Reads::Json => json(s),
        Reads::Feed => feed(s),
    }
}

fn feed(s: &Section) -> Option<Web> {
    for name in ["pick", "rows", "row", "pictures", "link"] {
        if let Some(v) = s.get(name) {
            let all = format!("{} and in its entries {}", FEED.join(", "), FEED_ENTRY[1..].join(", "));
            s.rd.report(v.span().start, format!("a feed always gives {all}, so leave {name} out"));
        }
    }
    let every = s.number("every", 60.0..=86400.0).unwrap_or(900.0);
    let headers = headers(&s.sub("header"));
    let (address, host) = place(s)?;
    let all = |names: &[&str]| names.iter().map(|n| (n.to_string(), vec![n.to_string()])).collect();
    Some(Web {
        address,
        host,
        form: Reads::Feed,
        headers,
        every,
        pick: all(&FEED),
        // In sample.json. The feed itself has no such name.
        rows: Some(vec!["entries".into()]),
        row: all(&FEED_ENTRY),
        pictures: vec!["picture".into()],
        link: Some("link".into()),
    })
}

fn json(s: &Section) -> Option<Web> {
    let every = s.number("every", 60.0..=86400.0).unwrap_or(900.0);
    let headers = headers(&s.sub("header"));
    let Taken { pick, rows, row } = taken(s);
    let near = |n: &str, all: &[(String, Path)]| did_you_mean(n, all.iter().map(|p| p.0.as_str()));
    let mut pictures = vec![];
    for (n, at) in s.texts("pictures").unwrap_or_default() {
        if pick.iter().chain(&row).any(|p| p.0 == n) {
            pictures.push(n.to_string());
        } else {
            let all = [&pick[..], &row[..]].concat();
            let hint = near(n, &all);
            s.rd.report(at, format!("pictures can only have names from pick or row, not \"{n}\"{hint}"));
        }
    }
    let link = s.text("link").map(|(n, at)| {
        if !row.iter().any(|p| p.0 == n) {
            s.rd.report(at, format!("link can only be a name from row, not \"{n}\"{}", near(n, &row)));
        }
        n.to_string()
    });
    let (address, host) = place(s)?;
    Some(Web { address, host, form: Reads::Json, headers, every, pick, rows, row, pictures, link })
}

/// What to take out of an answer in JSON, by names of one's own.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Taken {
    /// Single values, and where they are.
    pub pick: Vec<(String, Path)>,
    /// Where the list is.
    pub rows: Option<Path>,
    /// The same as `pick` for each entry, from there on.
    pub row: Vec<(String, Path)>,
}

pub(crate) fn taken(s: &Section) -> Taken {
    let (pick, row) = (names(&s.sub("pick")), names(&s.sub("row")));
    let rows = s.text("rows").and_then(|(t, at)| path(t).map_err(|e| s.rd.report(at, e)).ok());
    match (s.has("rows"), s.has("row")) {
        (true, false) => s.rd.report(s.at, "rows needs row as well, such as row = { name = \"title\" }"),
        (false, true) => s.rd.report(s.at, "row needs rows as well: where the list is in the answer"),
        (false, false) if !s.has("pick") => s.rd.report(
            s.at,
            "this needs pick, such as pick = { temp = \"current.temperature\" }, or rows and row",
        ),
        _ => {}
    }
    Taken { pick, rows, row }
}

fn place(s: &Section) -> Option<(Filling, String)> {
    if !s.has("address") {
        s.rd.report(s.at, "this needs address = and what to ask, such as \"https://api.example.org/now\"");
    }
    let (text, at) = s.text("address")?;
    address(text).map_err(|e| s.rd.report(at, format!("address: {e}"))).ok()
}

/// The address, and its host as it stands in `web`.
fn address(text: &str) -> Result<(Filling, String), String> {
    let f = Filling::parse(text)?;
    if let Some(n) = f.whole() {
        return Ok((f.clone(), format!("{{ask.{n}}}")));
    }
    if text.contains('#') {
        return Err("a server never sees what comes after #, so leave it out".into());
    }
    // Before the first answer the host must be over.
    let before = f.before();
    let rest = before.split_once("//").map_or("", |r| r.1);
    if f.asks().next().is_some() && !rest.contains(['/', '?']) {
        return Err(
            "the host must stand here itself, because the person allows exactly that one. Answers can \
                    come after it, as in \"https://api.example.org/{ask.town}\". Only a whole address can be \
                    filled in, as in address = \"{ask.feed}\""
                .into(),
        );
    }
    let whole = f.address(&|_| Some("x".into())).unwrap_or_else(|| Err("it is empty".into()))?;
    Ok((f, whole.host.to_string()))
}

fn headers(s: &Section) -> Vec<(String, Filling)> {
    let mut out: Vec<(String, Filling)> = vec![];
    for (name, span, v) in s.in_order() {
        let low = name.to_ascii_lowercase();
        let good = !name.is_empty() && name.len() <= 100;
        if !good || !name.chars().all(|c| c.is_ascii_alphanumeric() || "-_".contains(c)) {
            s.rd.report(span.start, format!("\"{name}\" cannot be a header"));
        } else if TAKEN.contains(&&low[..]) || low.starts_with("proxy-") || low.starts_with("sec-") {
            s.rd.report(span.start, format!("Reshell itself looks after the header {name}, so leave it out"));
        } else if out.iter().any(|h| h.0.eq_ignore_ascii_case(name)) {
            s.rd.report(span.start, format!("the header {name} is there twice"));
        } else if out.len() == MOST_HEADERS {
            s.rd.report(span.start, format!("there can be at most {MOST_HEADERS} headers"));
        }
        let Some(text) = v.get_ref().as_str().filter(|t| t.len() <= 500) else {
            s.wrong(name, v, "text in \"quotes\", of at most 500 characters");
            continue;
        };
        let odd = |c: char| !(' '..='~').contains(&c);
        match Filling::parse(text) {
            _ if text.contains(odd) => {
                s.rd.report(v.span().start, "a header has only plain letters, digits and signs in one line");
            }
            Ok(f) => out.push((name.into(), f)),
            Err(e) => s.rd.report(v.span().start, format!("{name}: {e}")),
        }
    }
    out
}

/// `pick` and `row`.
fn names(s: &Section) -> Vec<(String, Path)> {
    let mut out = vec![];
    for (name, span, v) in s.in_order() {
        if !named(s, name, span.start) {
            continue;
        }
        if STATES.contains(&name) {
            s.rd.report(span.start, format!("every source has \"{name}\" already. Use another name"));
        }
        if out.len() == MOST_NAMES {
            s.rd.report(span.start, format!("there can be at most {MOST_NAMES} names here"));
            break;
        }
        match v.get_ref() {
            DeValue::String(t) => match path(t) {
                Ok(p) => out.push((name.into(), p)),
                Err(e) => s.rd.report(v.span().start, e),
            },
            _ => s.wrong(name, v, "where it is in the answer, such as \"current.temperature\""),
        }
    }
    out
}

fn path(t: &str) -> Result<Path, String> {
    if t == "." {
        return Ok(vec![]);
    }
    let all: Path = t.split('.').map(String::from).collect();
    if all.iter().any(String::is_empty) || all.len() > DEEPEST || t.chars().any(char::is_control) {
        return Err(format!(
            "\"{t}\" does not say where something is. Write names with points between them, such as \"items.0.name\", \
             or \".\" for the whole"
        ));
    }
    Ok(all)
}

/// What only shows when the whole file has been read.
pub fn check(rd: &Reader, at: usize, skin: &Skin, w: &Web) {
    let host = &w.host;
    if !skin.asks.web.contains(host) {
        rd.report(at, format!("this needs permission: add web = [\"{host}\"] under [permissions]"));
    }
    for n in w.asks() {
        match skin.asked(n).map(|a| &a.kind) {
            None => rd.report(at, crate::ask::missing(skin, n)),
            Some(AskKind::Folder) => {
                rd.report(at, format!("\"ask.{n}\" is a folder on this computer, which cannot go out"));
            }
            Some(AskKind::Address)
                if w.address.whole() != Some(n) || w.headers.iter().any(|h| h.1.asks().any(|a| a == n)) =>
            {
                rd.report(at, format!("\"ask.{n}\" is a whole address, so it can only be all of address ="));
            }
            Some(k) if *k != AskKind::Address && w.address.whole() == Some(n) => {
                let how = "needs kind = \"address\" to be the whole address. Otherwise the host must stand here itself";
                rd.report(at, format!("\"ask.{n}\" {how}"));
            }
            Some(AskKind::Secret { to }) if to != host => {
                rd.report(at, format!("the secret \"ask.{n}\" is only for {to}, and this asks {host}"));
            }
            _ => {}
        }
    }
}
