//! Reads what is in an account, as the description of its service says it.
//!
//! Invariants:
//! - One part that the service does not let us read takes nothing from the others, and the book says which it is. Anything
//!   else that goes wrong, such as no connection or that it was asked too often, fails as a whole, so that the last answer stays.
//! - Whatever a service answers, this ends: so many pages, so many entries, so much time.
use super::back::allowed;
use super::keys::{Keys, NoKey, ask};
use super::refused::understood;
use crate::Answer;
use crate::fetch::{Refusal, Trouble, fetch_signed};
use crate::json::{Fact, Facts, Path, page};
use reshell_address::Url;
use reshell_items::{Book, Day, Given, MOST, sentences};
use reshell_service::{Client, Means, Read, Service, entry, renewal};
use std::sync::Arc;
use std::time::{Duration, Instant, SystemTime};

const LONGEST: Duration = Duration::from_secs(120);
/// Bytes of one page.
const LARGEST: usize = 8 << 20;
const MOST_PAGES: usize = 50;
const MOST_LISTS: usize = 100;
/// Pages to open, for all parts together.
const MOST_LINKS: usize = 3;

/// An account that the person has signed in to.
pub struct Account {
    pub service: Arc<Service>,
    pub client: Client,
    /// The secret that was kept. There can be a newer one in [`Keys`].
    pub renew: String,
    pub scopes: Option<Vec<String>>,
    /// Another number after each sign-in.
    pub signed: u32,
}

/// A newer secret makes no other account of it, or each new one would have it read again.
impl PartialEq for Account {
    fn eq(&self, o: &Account) -> bool {
        (&self.service, &self.client, self.signed) == (&o.service, &o.client, o.signed)
    }
}
impl Eq for Account {}

pub struct Outcome {
    pub book: Answer<Book>,
    pub how: Result<(), Option<Duration>>,
    /// A new sign-in can help.
    pub sign_again: bool,
    /// Pages of the service where something can be put right, each once.
    pub links: Vec<Url>,
    pub keys: Keys,
}

struct Reader<'a> {
    a: &'a Account,
    keys: Keys,
    until: Instant,
    sign_again: bool,
    links: Vec<Url>,
}

pub fn read(a: &Account, keys: Keys) -> Outcome {
    let now = SystemTime::now().duration_since(SystemTime::UNIX_EPOCH).map_or(0, |d| d.as_secs());
    let mut r = Reader { a, keys, until: Instant::now() + LONGEST, sign_again: false, links: vec![] };
    let book = r.all(Day((now / 86_400) as i32));
    let (book, how) = match book {
        Ok(b) => (Ok(b), Ok(())),
        Err(n) => {
            r.learn(&n);
            (Err(n.trouble.why), Err(n.trouble.wait))
        }
    };
    Outcome { book, how, sign_again: r.sign_again, links: r.links, keys: r.keys }
}

/// Whether the service does not let us see just this. Some say it like this too when they are asked too often.
fn shut(n: &NoKey) -> bool {
    matches!(n.trouble.status, Some(403 | 404 | 410)) && n.means != Some(Means::Often)
}

impl Reader<'_> {
    /// What the person can do about it.
    fn learn(&mut self, n: &NoKey) {
        self.sign_again |= n.sign_again;
        if let Some(l) = &n.link
            && self.links.len() < MOST_LINKS
            && !self.links.contains(l)
        {
            self.links.push(Url::clone(l));
        }
    }

    fn key(&mut self) -> Result<String, NoKey> {
        if let Some((key, until)) = &self.keys.access
            && *until > Instant::now()
        {
            return Ok(key.clone());
        }
        let renew = self.keys.renew.as_ref().unwrap_or(&self.a.renew);
        let g = ask(&self.a.service, &renewal(&self.a.service, &self.a.client, renew))?;
        let key = g.access.clone();
        self.keys.learn(g);
        Ok(key)
    }

    fn get(&mut self, read: &Read, url: &Url) -> Result<Vec<u8>, NoKey> {
        let key = self.key()?;
        let got = fetch_signed(url, &key, LARGEST, self.until);
        if !matches!(&got, Err(r) if r.trouble.status == Some(401)) {
            return got.map_err(|r| self.refused(read, r, &key));
        }
        // The key has ended before its time. A new one is tried once.
        self.keys.access = None;
        let key = self.key()?;
        fetch_signed(url, &key, LARGEST, self.until).map_err(|r| self.refused(read, r, &key))
    }

    fn refused(&self, read: &Read, r: Refusal, key: &str) -> NoKey {
        let c = &self.a.client;
        let new = self.keys.renew.as_deref().unwrap_or_default();
        let secret = [key, &self.a.renew, new, &c.id, c.secret.as_deref().unwrap_or_default()];
        understood(&self.a.service, read, r, &secret)
    }

    /// All pages of a list. `most`: entries.
    fn rows(
        &mut self,
        read: &Read,
        rows: &Path,
        row: &[(String, Path)],
        most: usize,
        address: &dyn Fn(Option<&str>) -> Result<Url, String>,
    ) -> Result<Vec<Facts>, NoKey> {
        let trouble = |why: String| NoKey::from(Trouble::from(why));
        let (mut out, mut next) = (vec![], None::<String>);
        for _ in 0..MOST_PAGES {
            let answer = self.get(read, &address(next.as_deref()).map_err(trouble)?)?;
            let to = read.next.as_ref().map(|n| &n.0[..]);
            // An empty list is often left out.
            let (found, more) = page(&answer, rows, row, to, most - out.len()).map_err(trouble)?;
            out.extend(found.unwrap_or_default());
            if more.is_none() || more == next || out.len() >= most {
                break;
            }
            next = more;
        }
        Ok(out)
    }

    /// The names of the lists that this one goes through. Without any there is one without a name.
    fn lists(&mut self, read: &Read, today: Day) -> Result<Vec<String>, NoKey> {
        let Some(l) = &read.lists else { return Ok(vec![String::new()]) };
        let row =
            [("id".to_string(), l.id.clone()), ("only".to_string(), l.only.clone().unwrap_or_default())];
        let address = |p: Option<&str>| read.lists_address(today, p).unwrap_or(Err(String::new()));
        let found = self.rows(read, &l.rows, &row, MOST_LISTS, &address)?;
        let wanted = found.into_iter().filter(|f| l.only.is_none() || f[1].1 == Fact::Flag(true));
        Ok(wanted.filter_map(|f| if let Fact::Text(t) = &f[0].1 { Some(t.clone()) } else { None }).collect())
    }

    fn all(&mut self, today: Day) -> Result<Book, NoKey> {
        let service = self.a.service.clone();
        let mut book = Book::default();
        let (mut lacks, mut read_any) = (vec![], false);
        for read in &service.reads {
            if !allowed(&read.needs, self.a.scopes.as_deref()) {
                lacks.push(format!("{} was not ticked at the sign-in", read.what));
                self.sign_again = true;
                continue;
            }
            let lists = match self.lists(read, today) {
                Err(n) if shut(&n) => {
                    self.learn(&n);
                    lacks.push(format!("{}: {}", read.what, n.trouble.why));
                    continue;
                }
                l => l?,
            };
            read_any |= lists.is_empty();
            // An empty way leads to the whole row, which is no text and so counts as nothing.
            let row: Vec<_> = read.take.paths().into_iter().map(|p| (String::new(), p)).collect();
            for list in &lists {
                let most = MOST - book.entries.len();
                let address = |p: Option<&str>| read.address(list, today, p);
                match self.rows(read, &read.rows, &row, most, &address) {
                    Err(n) if shut(&n) => {
                        self.learn(&n);
                        lacks.push(format!("{}: {}", read.what, n.trouble.why));
                    }
                    found => {
                        read_any = true;
                        for facts in found? {
                            match entry(
                                read,
                                list,
                                &facts.into_iter().map(|f| given(f.1)).collect::<Vec<_>>(),
                            ) {
                                Ok(e) => book.entries.push(e),
                                Err(why) => book.leave_out(format!("in {}: {why}", read.what)),
                            }
                        }
                    }
                }
            }
        }
        lacks.dedup();
        if !read_any && !lacks.is_empty() {
            return Err(Trouble::from(sentences(&lacks)).into());
        }
        book.lacks = (!lacks.is_empty()).then(|| sentences(&lacks));
        Ok(book)
    }
}

pub fn given(f: Fact) -> Given {
    match f {
        Fact::Nothing => Given::Nothing,
        Fact::Text(t) => Given::Text(t),
        Fact::Flag(f) => Given::Flag(f),
        Fact::Num(_) => Given::Other,
    }
}
