//! What the person has connected: calendars, accounts and files with events, tasks and notes. Kept in `connections.toml` beside the
//! settings of Reshell. Skins never learn of it, only of what is in them.
//!
//! Invariants:
//! - The address of a calendar is a secret, because whoever has it sees all that is in it. It is kept only as Windows
//!   encrypts it, tied to the connection and its host. No message, page or skin has more of it than the host.
//! - The same goes for the key to an account. It is tied to every host that its service names, so a changed description
//!   does not get it.
//! - Nothing goes over the open internet without https.
use super::services::{Services, whole_name};
use crate::sealed::{bytes, hex, open, seal};
use crate::settings::quoted;
use crate::store;
use reshell_address::Url;
use reshell_items::cut;
use reshell_service::{Grant, Service};
use reshell_sources::{Account, Place};
use std::path::{Path, PathBuf};
use std::sync::Arc;

const NAME: &str = "connections.toml";
const TOP: &str = "# The calendars, accounts and files that you have connected. Reshell writes this file.\n";
/// So many can be connected.
const MOST: usize = 50;
const LONGEST_NAME: usize = 60;

#[derive(Clone, PartialEq)]
pub enum From {
    File(PathBuf),
    Web { host: String, sealed: Vec<u8> },
    Account(SignedIn),
}

#[derive(Clone, PartialEq)]
pub struct SignedIn {
    /// The name of its description.
    pub service: String,
    /// One more after each sign-in.
    signed: u32,
    /// What the person has said yes to, when the service has said it.
    scopes: Option<Vec<String>>,
    sealed: Vec<u8>,
}

#[derive(Clone, PartialEq)]
pub struct Connection {
    /// Never used for another one.
    pub number: u32,
    pub name: String,
    pub from: From,
}

impl Connection {
    /// What to read. `None`: it was not made by this account, or somebody has changed the file.
    pub fn place(&self, services: &Services) -> Option<Place> {
        Some(match &self.from {
            From::File(f) => Place::File(f.clone()),
            From::Web { host, sealed } => {
                let to = Url::parse(&open(sealed, &tie(self.number, host))?).ok()?;
                (to.host.to_string() == *host).then_some(Place::Web(to))?
            }
            From::Account(a) => {
                let (service, renew) = self.key(services)?;
                let client = services.client(&service)?;
                let (scopes, signed) = (a.scopes.clone(), a.signed);
                Place::Account(Arc::new(Account { service, client, renew, scopes, signed }))
            }
        })
    }
    /// The key to an account, and whose it is.
    pub fn key(&self, services: &Services) -> Option<(Arc<Service>, String)> {
        let From::Account(a) = &self.from else { return None };
        let service = services.get(&a.service)?;
        Some((service.clone(), open(&a.sealed, &tie_account(self.number, service))?))
    }
    /// Where it comes from, as far as anybody may see it.
    pub fn shown(&self, services: &Services) -> String {
        match &self.from {
            From::File(f) => f.display().to_string(),
            From::Web { host, .. } => host.clone(),
            From::Account(a) => {
                format!("Signed in at {}", services.get(&a.service).map_or(&a.service, |s| &s.name))
            }
        }
    }
}

/// Windows needs the same text again to open it.
fn tie(number: u32, host: &str) -> Vec<u8> {
    format!("connection\n{number}\n{host}").into_bytes()
}

fn tie_account(number: u32, s: &Service) -> Vec<u8> {
    format!("account\n{number}\n{}", whole_name(s)).into_bytes()
}

#[derive(Default)]
pub struct Connected {
    folder: PathBuf,
    pub all: Vec<Connection>,
    /// The highest number that was ever used.
    last: u32,
}

impl Connected {
    pub fn read(folder: &Path) -> Connected {
        let text = std::fs::read(folder.join(NAME)).unwrap_or_default();
        let (all, last, whole) = parse(&String::from_utf8_lossy(&text));
        if !whole {
            eprintln!("Not all of {} makes sense. What does not is left out", folder.join(NAME).display());
        }
        Connected { folder: folder.into(), all, last }
    }

    pub fn name(&self, number: u32) -> Option<&str> {
        self.all.iter().find(|c| c.number == number).map(|c| &c.name[..])
    }

    /// A name that no other has. Without one of its own it is called after where it comes from.
    fn new_name(&self, typed: &str, other: &str) -> String {
        let typed = typed.split_whitespace().collect::<Vec<_>>().join(" ");
        let first = cut(if typed.is_empty() { other } else { &typed }, LONGEST_NAME);
        let taken = |n: &str| self.all.iter().any(|c| c.name.eq_ignore_ascii_case(n));
        let more = (2..).map(|i| format!("{first} {i}"));
        std::iter::once(first.clone()).chain(more).find(|n| !taken(n)).unwrap_or(first)
    }

    /// Connect the calendar at an address. The message never has the address in it.
    pub fn add_address(&mut self, typed: &str, address: &str) -> Result<(), String> {
        let address = address.trim();
        // Calendar programs write them like this, and mean the web.
        let start = address.get(..9).filter(|s| s.eq_ignore_ascii_case("webcal://"));
        let address = start.map_or(address.to_string(), |_| format!("https://{}", &address[9..]));
        let to = Url::parse(&address).map_err(|e| format!("That is no address of a calendar: {e}."))?;
        if self.all.iter().any(|c| c.place(&Services::default()) == Some(Place::Web(to.clone()))) {
            return Err("This calendar is connected already.".into());
        }
        let host = to.host.to_string();
        let sealed = seal(&address, &tie(self.last + 1, &host));
        let sealed = sealed.ok_or("Windows cannot encrypt the address, so it was not kept.")?;
        let name = self.new_name(typed, to.host.name());
        self.add(name, From::Web { host, sealed })
    }

    pub fn add_file(&mut self, typed: &str, file: &Path) -> Result<(), String> {
        if self.all.iter().any(|c| c.from == From::File(file.into())) {
            return Err("This file is connected already.".into());
        }
        let stem = file.file_stem().unwrap_or_default().to_string_lossy();
        self.add(self.new_name(typed, &stem), From::File(file.into()))
    }

    /// Whether there is room for one more. A sign-in asks before it begins.
    pub fn room(&self) -> Result<(), String> {
        if self.all.len() < MOST { Ok(()) } else { Err(format!("At most {MOST} can be connected.")) }
    }

    /// Keep what came of a sign-in. `again`: it is for this one, which was there before.
    pub fn add_account(
        &mut self,
        typed: &str,
        s: &Service,
        g: Grant,
        again: Option<u32>,
    ) -> Result<(), String> {
        let before = again.and_then(|n| self.all.iter().find(|c| c.number == n));
        let signed = match before.map(|c| &c.from) {
            Some(From::Account(a)) if a.service == s.id => a.signed + 1,
            None if again.is_none() => 1,
            _ => return Err("This connection is not there any more.".into()),
        };
        let number = again.unwrap_or(self.last + 1);
        let sealed = seal_key(number, s, g.renew.as_deref().unwrap_or_default())?;
        let from = From::Account(SignedIn { service: s.id.clone(), signed, scopes: g.scopes, sealed });
        if again.is_none() {
            return self.add(self.new_name(typed, &s.name), from);
        }
        self.change(number, from)
    }

    /// The service has given a new key in place of the one before. `signed`: the sign-in that it belongs to.
    pub fn renew(&mut self, number: u32, signed: u32, s: &Service, renew: &str) -> Result<(), String> {
        let one = self.all.iter().find(|c| c.number == number);
        let Some(From::Account(a)) =
            one.map(|c| &c.from).filter(|f| matches!(f, From::Account(a) if a.signed == signed))
        else {
            return Ok(());
        };
        let from = From::Account(SignedIn { sealed: seal_key(number, s, renew)?, ..a.clone() });
        self.change(number, from)
    }

    fn change(&mut self, number: u32, from: From) -> Result<(), String> {
        let mut all = self.all.clone();
        all.iter_mut().filter(|c| c.number == number).for_each(|c| c.from = from.clone());
        self.put(all, self.last)
    }

    fn add(&mut self, name: String, from: From) -> Result<(), String> {
        self.room()?;
        let new = Connection { number: self.last + 1, name, from };
        self.put(self.all.iter().cloned().chain([new]).collect(), self.last + 1)
    }

    pub fn remove(&mut self, number: u32) -> Result<(), String> {
        let all = self.all.iter().filter(|c| c.number != number).cloned().collect();
        self.put(all, self.last)
    }

    fn put(&mut self, all: Vec<Connection>, last: u32) -> Result<(), String> {
        store::write(&self.folder, NAME, &written(&all, last), |old| parse(old).2)?;
        (self.all, self.last) = (all, last);
        Ok(())
    }
}

fn seal_key(number: u32, s: &Service, renew: &str) -> Result<Vec<u8>, String> {
    let sealed = seal(renew, &tie_account(number, s));
    sealed.ok_or("Windows cannot encrypt the key to the account, so it was not kept.".into())
}

fn written(all: &[Connection], last: u32) -> String {
    let mut out = format!("{TOP}last = {last}\n");
    for c in all {
        out += &format!("\n[[connection]]\nnumber = {}\nname = {}\n", c.number, quoted(&c.name));
        out += &match &c.from {
            From::File(f) => format!("file = {}\n", quoted(&f.to_string_lossy())),
            From::Web { host, sealed } => {
                format!("host = {}\nsecret = \"{}\"\n", quoted(host), hex(sealed))
            }
            From::Account(a) => {
                let list = |all: &Vec<String>| all.iter().map(|s| quoted(s)).collect::<Vec<_>>().join(", ");
                let scopes = a.scopes.as_ref().map(|s| format!("scopes = [{}]\n", list(s)));
                format!(
                    "service = {}\nsigned = {}\n{}secret = \"{}\"\n",
                    quoted(&a.service),
                    a.signed,
                    scopes.unwrap_or_default(),
                    hex(&a.sealed)
                )
            }
        };
    }
    out
}

/// All that make sense, the highest number, and whether everything did.
fn parse(text: &str) -> (Vec<Connection>, u32, bool) {
    let Ok(all) = toml::de::DeTable::parse(text) else { return (vec![], 0, false) };
    let number = |v: &toml::de::DeValue| v.as_integer()?.as_str().parse::<u32>().ok();
    let last = all.get_ref().get("last").and_then(|v| number(v.get_ref())).unwrap_or(0);
    let Some(list) = all.get_ref().get("connection") else { return (vec![], last, true) };
    let Some(list) = list.get_ref().as_array() else { return (vec![], last, false) };
    let mut good: Vec<Connection> = vec![];
    for v in list {
        let one = || {
            let t = v.get_ref().as_table()?;
            let text = |n: &str| Some(t.get(n)?.get_ref().as_str()?.to_string());
            let texts = |v: &toml::Spanned<toml::de::DeValue<'_>>| -> Option<Vec<String>> {
                v.get_ref().as_array()?.iter().map(|s| Some(s.get_ref().as_str()?.to_string())).collect()
            };
            let from = match (text("file"), text("service")) {
                (Some(f), _) => From::File(f.into()),
                (None, None) => From::Web { host: text("host")?, sealed: bytes(&text("secret")?)? },
                (None, Some(service)) => From::Account(SignedIn {
                    service,
                    signed: number(t.get("signed")?.get_ref())?,
                    scopes: if let Some(v) = t.get("scopes") { Some(texts(v)?) } else { None },
                    sealed: bytes(&text("secret")?)?,
                }),
            };
            let number = number(t.get("number")?.get_ref())?;
            let name = cut(&text("name")?, LONGEST_NAME);
            Some(Connection { number, name, from })
        };
        // Two with one number would be read as one.
        good.extend(one().filter(|c| !good.iter().any(|g| g.number == c.number)));
    }
    let whole = good.len() == list.len();
    let last = good.iter().map(|c| c.number).max().unwrap_or(0).max(last);
    (good, last, whole)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn folder(name: &str) -> PathBuf {
        let f = std::env::temp_dir().join(format!("reshell-connected-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&f);
        f
    }

    #[test]
    fn an_address_is_there_again_and_never_in_the_file() {
        let place = folder("address");
        let mut c = Connected::read(&place);
        c.add_address("  My  work ", " webcal://cal.example.org/made-up-key/basic.ics\n").unwrap();
        c.add_address("", "https://cal.example.org/other.ics").unwrap();
        c.add_address("", "https://cal.example.org/third.ics").unwrap();
        let names: Vec<_> = c.all.iter().map(|c| &c.name[..]).collect();
        assert_eq!(names, ["My work", "cal.example.org", "cal.example.org 2"]);
        let text = std::fs::read_to_string(place.join(NAME)).unwrap();
        assert!(!text.contains("made-up-key") && !text.contains("basic.ics"), "{text}");

        let none = Services::default();
        let again = Connected::read(&place);
        assert!(again.all == c.all);
        let Some(Place::Web(to)) = again.all[0].place(&none) else { panic!() };
        assert_eq!((to.https, to.path()), (true, "/made-up-key/basic.ics"));
        assert_eq!(again.all[0].shown(&none), "cal.example.org");
        // Somebody has changed the file, so that another host or another connection gets the address.
        for (from, to) in [("cal.example", "evil.example"), ("number = 1", "number = 9")] {
            std::fs::write(place.join(NAME), text.replacen(from, to, 1)).unwrap();
            assert!(Connected::read(&place).all[0].place(&none).is_none(), "{to}");
        }
        std::fs::remove_dir_all(place).unwrap();
    }

    #[test]
    fn mistakes_say_what_is_wrong_and_not_the_address() {
        let place = folder("mistakes");
        let mut c = Connected::read(&place);
        for bad in ["", "hello secret", "http://cal.example.org/secret.ics", "file:///secret", "webcal://"] {
            let e = c.add_address("", bad).unwrap_err();
            assert!(e.starts_with("That is no address") && !e.contains("secret"), "{e}");
        }
        c.add_address("", "http://localhost:8791/a.ics").unwrap();
        assert_eq!(
            c.add_address("", "http://localhost:8791/a.ics").unwrap_err(),
            "This calendar is connected already."
        );
        let file = Path::new(r"D:\it's\boats.json");
        c.add_file("", file).unwrap();
        assert!(c.add_file("again", file).is_err());
        assert_eq!(
            (&c.all[1].name[..], c.all[1].shown(&Services::default())),
            ("boats", file.display().to_string())
        );
        assert!(Connected::read(&place).all == c.all);
        // A number is not used again, or an old answer could be taken for one of the new one.
        c.remove(2).unwrap();
        c.add_file("", file).unwrap();
        assert_eq!((c.all[1].number, Connected::read(&place).last), (3, 3));
        std::fs::remove_dir_all(place).unwrap();
    }

    #[test]
    fn an_account_is_kept_for_its_own_service_and_no_other() {
        let place = super::super::services::tests::with_boats("account");
        let mut services = Services::read(&place);
        let boats = services.get("boats").unwrap().clone();
        let mut c = Connected::read(&place);
        let grant = |renew: &str, scopes: Option<&str>| Grant {
            access: "made-up-access".into(),
            seconds: 1,
            renew: Some(renew.into()),
            scopes: scopes.map(|s| vec![s.into()]),
        };
        c.add_account("", &boats, grant("made-up-1", None), None).unwrap();
        c.add_account(" Club ", &boats, grant("made-up-2", Some("trips")), None).unwrap();
        assert_eq!((&c.all[0].name[..], &c.all[1].name[..]), ("Boats", "Club"));
        let text = std::fs::read_to_string(place.join(NAME)).unwrap();
        assert!(!text.contains("made-up"), "{text}");
        let again = Connected::read(&place);
        assert!(again.all == c.all && again.all[1].shown(&services) == "Signed in at Boats");
        // Without a client it cannot be read.
        assert!(again.all[1].place(&services).is_none());
        let client = reshell_service::Client { id: "me".into(), secret: None };
        services.keep_client(&boats, &client).unwrap();
        let read = |c: &Connected, i: usize| match c.all[i].place(&services) {
            Some(Place::Account(a)) => (a.renew.clone(), a.signed),
            _ => panic!(),
        };
        assert_eq!(read(&again, 1), ("made-up-2".into(), 1));

        // A new key belongs to its own sign-in only, and a new sign-in makes another one of it.
        c.renew(2, 1, &boats, "made-up-3").unwrap();
        assert_eq!(read(&c, 1), ("made-up-3".into(), 1));
        c.add_account("", &boats, grant("made-up-4", None), Some(2)).unwrap();
        c.renew(2, 1, &boats, "made-up-old").unwrap();
        assert_eq!((read(&c, 1), c.all.len()), (("made-up-4".into(), 2), 2));
        assert!(c.add_account("", &boats, grant("x", None), Some(9)).is_err());

        // Somebody has changed the description, or put the key of one in the place of another.
        for (from, to) in [("number = 2", "number = 3"), ("service = \"boats\"", "service = \"google\"")] {
            let text = std::fs::read_to_string(place.join(NAME)).unwrap();
            std::fs::write(place.join(NAME), text.replace(from, to)).unwrap();
            assert!(Connected::read(&place).all[1].key(&services).is_none(), "{to}");
            std::fs::write(place.join(NAME), text).unwrap();
        }
        std::fs::remove_dir_all(place).unwrap();
    }

    #[test]
    fn a_broken_file_takes_only_what_is_broken() {
        for text in [
            "x",
            "connection = 1",
            "[[connection]]\nname='a'",
            "[[connection]]\nnumber=1\nname='a'\nhost='h'",
            "[[connection]]\nnumber=1\nname='a'\nservice='s'\nsecret='00'",
            "[[connection]]\nnumber=1\nname='a'\nservice='s'\nsigned=1\nscopes='x'\nsecret='00'",
        ] {
            let (all, _, whole) = parse(text);
            assert!(all.is_empty() && !whole, "{text}");
        }
        let two =
            "[[connection]]\nnumber=4\nname='a'\nfile='x'\n[[connection]]\nnumber=4\nname='b'\nfile='y'";
        let (all, last, whole) = parse(two);
        assert_eq!((all.len(), last, whole), (1, 4, false));
    }
}
