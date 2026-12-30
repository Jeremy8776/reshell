//! Reads a description, and says in a sentence what is wrong with one.
use crate::{Path, Refused};
use reshell_address::{Url, escaped};
use reshell_items::{Day, Kind};
use toml::de::{DeTable, DeValue};

/// Before and after today.
pub const MOST_DAYS: i64 = 3660;
const LONGEST_NAME: usize = 40;

#[derive(Clone, Debug, PartialEq)]
pub struct Service {
    /// The name of its file.
    pub id: String,
    pub name: String,
    /// What the person has to do before the first sign-in.
    pub about: String,
    /// The page where a client is made.
    pub register: Option<Url>,
    pub sign_in: SignIn,
    pub reads: Vec<Read>,
    pub refused: Refused,
}

#[derive(Clone, Debug, PartialEq)]
pub struct SignIn {
    /// The page in the browser.
    pub allow: Url,
    pub token: Url,
    pub withdraw: Option<Url>,
    /// `127.0.0.1` or `localhost`, as the service wants it. The port comes later.
    pub back: String,
    /// From the first `/` on, or nothing.
    pub back_path: String,
    /// Whether its clients have a secret.
    pub secret: bool,
    /// Where the client stands in the file that the service gives out.
    pub client_file: Option<String>,
    /// Besides those that the reads need.
    pub scopes: Vec<String>,
    /// More for the address of the page.
    pub extra: Vec<(String, String)>,
}

/// One kind of thing to read.
#[derive(Clone, Debug, PartialEq)]
pub struct Read {
    pub what: String,
    pub kind: Kind,
    /// The person can say no to some of these. Without all of them it is not read.
    pub needs: Vec<String>,
    /// What to look at when the service does not let us in, and its answer has no reason that we can read.
    pub hint: Option<String>,
    /// Days before and after today, for `{from}` and `{to}`.
    pub days: (i32, i32),
    pub from: String,
    pub rows: Path,
    /// Where the answer names its next page, and how to ask for it.
    pub next: Option<(Path, String)>,
    pub lists: Option<Lists>,
    pub take: Take,
}

/// `from` of the read is asked once for each of these.
#[derive(Clone, Debug, PartialEq)]
pub struct Lists {
    pub from: String,
    pub rows: Path,
    pub id: Path,
    /// Only those where this is true.
    pub only: Option<Path>,
}

/// Where each thing stands in an entry.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Take {
    pub id: Path,
    pub title: Path,
    pub text: Option<Path>,
    pub place: Option<Path>,
    /// The first day, and the last one or the one after it.
    pub day: Option<Path>,
    pub last: Option<Path>,
    pub before: Option<Path>,
    /// A day, a time and a zone.
    pub start: Option<Path>,
    pub end: Option<Path>,
    /// True or false, or the text that means true.
    pub done: Option<Path>,
    pub done_is: Option<String>,
}

type Table<'a> = DeTable<'a>;

/// A table, and which of its names have been asked for.
pub(crate) struct Look<'a> {
    t: &'a Table<'a>,
    at: &'static str,
    known: std::cell::RefCell<Vec<&'static str>>,
}

impl<'a> Look<'a> {
    pub(crate) fn new(t: &'a Table<'a>, at: &'static str) -> Look<'a> {
        Look { t, at, known: Default::default() }
    }
    fn get(&self, n: &'static str) -> Option<&'a DeValue<'a>> {
        self.known.borrow_mut().push(n);
        self.t.get(n).map(|v| v.get_ref())
    }
    pub(crate) fn wrong<T>(&self, n: &str, why: &str) -> Result<T, String> {
        Err(format!("{n}{} {why}", self.at))
    }
    fn maybe(&self, n: &'static str) -> Result<Option<String>, String> {
        match self.get(n) {
            None => Ok(None),
            Some(v) => match v.as_str().map(str::trim) {
                Some(t) if !t.is_empty() => Ok(Some(t.into())),
                _ => self.wrong(n, "has to be a text in \"quotes\""),
            },
        }
    }
    pub(crate) fn text(&self, n: &'static str) -> Result<String, String> {
        self.maybe(n)?.map_or_else(|| self.wrong(n, "is missing"), Ok)
    }
    fn flag(&self, n: &'static str) -> Result<bool, String> {
        match self.get(n) {
            None => Ok(false),
            Some(v) => v.as_bool().map_or_else(|| self.wrong(n, "is true or false"), Ok),
        }
    }
    pub(crate) fn texts(&self, n: &'static str) -> Result<Vec<String>, String> {
        let Some(v) = self.get(n) else { return Ok(vec![]) };
        let all = v.as_array().map(|a| a.iter().map(|v| v.get_ref().as_str().map(String::from)).collect());
        all.flatten().map_or_else(|| self.wrong(n, "is a list of texts, such as [\"read\"]"), Ok)
    }
    fn table(&self, n: &'static str) -> Result<Option<&'a Table<'a>>, String> {
        match self.get(n) {
            None => Ok(None),
            Some(v) => v.as_table().map_or_else(|| self.wrong(n, "has to be a table"), |t| Ok(Some(t))),
        }
    }
    /// Those that are written as `[[name]]`.
    pub(crate) fn tables(&self, n: &'static str) -> Result<Vec<&'a Table<'a>>, String> {
        let Some(v) = self.get(n) else { return Ok(vec![]) };
        let all = v.as_array().map(|a| a.iter().map(|v| v.get_ref().as_table()).collect::<Option<Vec<_>>>());
        all.flatten().map_or_else(|| self.wrong(n, "has to be written in [[two brackets]]"), Ok)
    }
    fn path(&self, n: &'static str) -> Result<Option<Path>, String> {
        Ok(self.maybe(n)?.map(|p| p.split('.').map(String::from).collect()))
    }
    fn a_path(&self, n: &'static str) -> Result<Path, String> {
        self.path(n)?.map_or_else(|| self.wrong(n, "is missing"), Ok)
    }
    fn maybe_url(&self, n: &'static str) -> Result<Option<Url>, String> {
        let Some(t) = self.maybe(n)? else { return Ok(None) };
        match Url::parse(&t) {
            Ok(u) if safe(&u) => Ok(Some(u)),
            Ok(_) => self.wrong(n, "has to begin with https://"),
            Err(e) => self.wrong(n, &format!("is no address: {e}")),
        }
    }
    fn url(&self, n: &'static str) -> Result<Url, String> {
        self.maybe_url(n)?.map_or_else(|| self.wrong(n, "is missing"), Ok)
    }
    /// An address with gaps such as `{list}` in it.
    fn gaps(&self, n: &'static str, may: &[&str]) -> Result<String, String> {
        let t = self.text(n)?;
        let path = t.split_once("//").and_then(|(_, r)| r.find('/').map(|i| t.len() - r.len() + i));
        let Some(path) = path else { return self.wrong(n, "has to have a / after its host") };
        if t[..path].contains(['{', '}']) {
            return self.wrong(n, "can only have {gaps} after its host");
        }
        let plain = may.iter().fold(t.clone(), |t, gap| t.replace(gap, "x"));
        match Url::parse(&plain) {
            _ if plain.contains(['{', '}']) => {
                self.wrong(n, &format!("can only have these gaps: {}", may.join(", ")))
            }
            Ok(u) if safe(&u) => Ok(t),
            Ok(_) => self.wrong(n, "has to begin with https://"),
            Err(e) => self.wrong(n, &format!("is no address: {e}")),
        }
    }
    /// A name that means nothing is most likely a mistake.
    pub(crate) fn end(&self) -> Result<(), String> {
        let known = self.known.borrow();
        match self.t.keys().map(|k| k.get_ref()).find(|k| !known.iter().any(|n| *n == &k[..])) {
            None => Ok(()),
            Some(k) => Err(format!("{}{} is no name that Reshell knows", k, self.at)),
        }
    }
}

/// Also a device at home could be another one tomorrow, so only this computer does without https.
fn safe(u: &Url) -> bool {
    u.https || u.host.this_computer()
}

impl Service {
    /// `id`: the name of its file.
    pub fn parse(id: &str, text: &str) -> Result<Service, String> {
        let all = Table::parse(text).map_err(|e| format!("it is not TOML: {}", e.message()))?;
        let top = Look::new(all.get_ref(), "");
        let name = top.text("name")?;
        if name.chars().count() > LONGEST_NAME {
            return Err(format!("name is longer than {LONGEST_NAME} letters"));
        }
        let Some(sign) = top.table("sign_in")? else { return Err("[sign_in] is missing".into()) };
        let sign_in = sign_in(&Look::new(sign, " in [sign_in]"))?;
        let reads = match top.get("read").and_then(|v| v.as_array()) {
            Some(all) if !all.is_empty() => {
                let one = |v: &toml::Spanned<DeValue<'_>>| match v.get_ref().as_table() {
                    Some(t) => read(&Look::new(t, " in [[read]]")),
                    None => Err("read has to be written as [[read]]".into()),
                };
                all.iter().map(one).collect::<Result<_, _>>()?
            }
            _ => return Err("[[read]] is missing, so there is nothing to show".into()),
        };
        let refused = top.table("refused")?.map(|t| Refused::read(&Look::new(t, " in [refused]")));
        let refused = refused.transpose()?.unwrap_or_default();
        let about = top.maybe("about")?.unwrap_or_default();
        let register = top.maybe_url("register")?;
        top.end()?;
        Ok(Service { id: id.into(), name, about, register, sign_in, reads, refused })
    }

    /// Everything that may get a key to the account, each once. The pages in the browser get none.
    pub fn hosts(&self) -> Vec<String> {
        let sign = [Some(&self.sign_in.token), self.sign_in.withdraw.as_ref()];
        let from = self.reads.iter().flat_map(|r| [Some(&r.from), r.lists.as_ref().map(|l| &l.from)]);
        let from = from.flatten().filter_map(|f| Url::parse(&f.replace(['{', '}'], "")).ok());
        let mut all: Vec<_> = sign.into_iter().flatten().map(whole).chain(from.map(|u| whole(&u))).collect();
        all.sort();
        all.dedup();
        all
    }

    /// All that the person is asked for, each once.
    pub fn scopes(&self) -> Vec<&str> {
        let mut out: Vec<&str> = vec![];
        for s in self.reads.iter().flat_map(|r| &r.needs).chain(&self.sign_in.scopes) {
            if !out.contains(&&s[..]) {
                out.push(s);
            }
        }
        out
    }
}

fn whole(u: &Url) -> String {
    format!("{}://{}", if u.https { "https" } else { "http" }, u.host)
}

fn sign_in(t: &Look) -> Result<SignIn, String> {
    let back = t.text("back")?;
    let rest = back.strip_prefix("http://").unwrap_or_default();
    let (host, path) = rest.split_at(rest.find('/').unwrap_or(rest.len()));
    let plain = |c: char| c.is_ascii_alphanumeric() || "/-_.".contains(c);
    if !["127.0.0.1", "localhost"].contains(&host) || !path.chars().all(plain) {
        return t.wrong("back", "is \"http://127.0.0.1\" or \"http://localhost\", and can have a path");
    }
    let extra = match t.table("extra")? {
        None => vec![],
        Some(all) => {
            let one = |(n, v): (&_, &toml::Spanned<DeValue<'_>>)| {
                let n: &toml::Spanned<std::borrow::Cow<str>> = n;
                Some((n.get_ref().to_string(), v.get_ref().as_str()?.to_string()))
            };
            let all: Option<Vec<_>> = all.iter().map(one).collect();
            all.map_or_else(|| t.wrong("extra", "has only texts in it"), Ok)?
        }
    };
    let out = SignIn {
        allow: t.url("allow")?,
        token: t.url("token")?,
        withdraw: t.maybe_url("withdraw")?,
        back: host.into(),
        back_path: path.into(),
        secret: t.flag("secret")?,
        client_file: t.maybe("client_file")?,
        scopes: t.texts("scopes")?,
        extra,
    };
    t.end()?;
    Ok(out)
}

fn read(t: &Look) -> Result<Read, String> {
    let days = match t.get("days") {
        None => (180, 400),
        Some(v) => {
            let n = |v: &toml::Spanned<DeValue<'_>>| {
                let n = v.get_ref().as_integer()?.as_str().parse::<i64>().ok()?;
                (0..=MOST_DAYS).contains(&n).then_some(n as i32)
            };
            match v.as_array().map(|a| a.iter().map(n).collect::<Vec<_>>()).as_deref() {
                Some([Some(a), Some(b)]) => (*a, *b),
                _ => {
                    let why = format!("is two numbers up to {MOST_DAYS}, such as [180, 400]");
                    return t.wrong("days", &why);
                }
            }
        }
    };
    let lists = match t.table("lists")? {
        None => None,
        Some(l) => {
            let l = Look::new(l, " in [read.lists]");
            let (from, rows) = (l.gaps("from", &["{from}", "{to}"])?, l.path("rows")?.unwrap_or_default());
            let out = Lists { from, rows, id: l.a_path("id")?, only: l.path("only")? };
            l.end()?;
            Some(out)
        }
    };
    let kind = Kind::parse(&t.text("kind")?);
    let kind = kind.map_or_else(|| t.wrong("kind", "is \"event\", \"task\" or \"note\""), Ok)?;
    let next = match (t.path("next")?, t.maybe("page")?) {
        (Some(n), Some(p)) => Some((n, p)),
        (None, None) => None,
        _ => return t.wrong("next", "and page belong together"),
    };
    let gaps: &[&str] = if lists.is_some() { &["{from}", "{to}", "{list}"] } else { &["{from}", "{to}"] };
    let Some(take) = t.table("take")? else { return t.wrong("take", "is missing") };
    let take = take_from(&Look::new(take, " in [read.take]"))?;
    if kind == Kind::Event && take.day.is_none() && take.start.is_none() {
        return Err("an event needs day or start in [read.take]".into());
    }
    let what = t.text("what")?;
    let (needs, hint) = (t.texts("needs")?, t.maybe("hint")?);
    let (from, rows) = (t.gaps("from", gaps)?, t.path("rows")?.unwrap_or_default());
    t.end()?;
    Ok(Read { what, kind, needs, hint, days, from, rows, next, lists, take })
}

fn take_from(t: &Look) -> Result<Take, String> {
    let out = Take {
        id: t.a_path("id")?,
        title: t.a_path("title")?,
        text: t.path("text")?,
        place: t.path("place")?,
        day: t.path("day")?,
        last: t.path("last")?,
        before: t.path("before")?,
        start: t.path("start")?,
        end: t.path("end")?,
        done: t.path("done")?,
        done_is: t.maybe("done_is")?,
    };
    t.end()?;
    Ok(out)
}

/// An address with its gaps filled in, and with the page it is about.
fn filled(from: &str, list: &str, days: (Day, Day), page: Option<(&str, &str)>) -> Result<Url, String> {
    let from = from
        .replace("{from}", &format!("{}T00:00:00Z", days.0))
        .replace("{to}", &format!("{}T00:00:00Z", days.1))
        .replace("{list}", &escaped(list));
    let page = page.map(|(name, value)| {
        format!("{}{}={}", if from.contains('?') { '&' } else { '?' }, escaped(name), escaped(value))
    });
    Url::parse(&(from + &page.unwrap_or_default()))
}

impl Read {
    fn page<'a>(&'a self, page: Option<&'a str>) -> Option<(&'a str, &'a str)> {
        Some((&self.next.as_ref()?.1, page?))
    }
    fn span(&self, today: Day) -> (Day, Day) {
        (today.plus(-self.days.0), today.plus(self.days.1))
    }
    /// Where its entries are. `list`: the one of [`Lists`] that is wanted.
    pub fn address(&self, list: &str, today: Day, page: Option<&str>) -> Result<Url, String> {
        filled(&self.from, list, self.span(today), self.page(page))
    }
    pub fn lists_address(&self, today: Day, page: Option<&str>) -> Option<Result<Url, String>> {
        Some(filled(&self.lists.as_ref()?.from, "", self.span(today), self.page(page)))
    }
}

#[cfg(test)]
#[path = "read_tests.rs"]
mod tests;
