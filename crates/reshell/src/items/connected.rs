//! What the person has connected: calendars and files with events, tasks and notes. Kept in `connections.toml` beside the
//! settings of Reshell. Skins never learn of it, only of what is in them.
//!
//! Invariants:
//! - The address of a calendar is a secret, because whoever has it sees all that is in it. It is kept only as Windows
//!   encrypts it, tied to the connection and its host. No message, page or skin has more of it than the host.
//! - Nothing goes over the open internet without https.
use crate::sealed::{bytes, hex, open, seal};
use crate::settings::quoted;
use crate::store;
use reshell_address::Url;
use reshell_items::cut;
use reshell_sources::Place;
use std::path::{Path, PathBuf};

const NAME: &str = "connections.toml";
const TOP: &str = "# The calendars and files that you have connected. Reshell writes this file.\n";
/// So many can be connected.
const MOST: usize = 50;
const LONGEST_NAME: usize = 60;

#[derive(Clone, PartialEq)]
pub enum From {
    File(PathBuf),
    Web { host: String, sealed: Vec<u8> },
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
    pub fn place(&self) -> Option<Place> {
        Some(match &self.from {
            From::File(f) => Place::File(f.clone()),
            From::Web { host, sealed } => {
                let to = Url::parse(&open(sealed, &tie(self.number, host))?).ok()?;
                (to.host.to_string() == *host).then_some(Place::Web(to))?
            }
        })
    }
    /// Where it comes from, as far as anybody may see it.
    pub fn shown(&self) -> String {
        match &self.from {
            From::File(f) => f.display().to_string(),
            From::Web { host, .. } => host.clone(),
        }
    }
}

/// Windows needs the same text again to open it.
fn tie(number: u32, host: &str) -> Vec<u8> {
    format!("connection\n{number}\n{host}").into_bytes()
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
        if self.all.iter().any(|c| c.place() == Some(Place::Web(to.clone()))) {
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

    fn add(&mut self, name: String, from: From) -> Result<(), String> {
        if self.all.len() >= MOST {
            return Err(format!("At most {MOST} can be connected."));
        }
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

fn written(all: &[Connection], last: u32) -> String {
    let mut out = format!("{TOP}last = {last}\n");
    for c in all {
        out += &format!("\n[[connection]]\nnumber = {}\nname = {}\n", c.number, quoted(&c.name));
        out += &match &c.from {
            From::File(f) => format!("file = {}\n", quoted(&f.to_string_lossy())),
            From::Web { host, sealed } => {
                format!("host = {}\nsecret = \"{}\"\n", quoted(host), hex(sealed))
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
            let from = match text("file") {
                Some(f) => From::File(f.into()),
                None => From::Web { host: text("host")?, sealed: bytes(&text("secret")?)? },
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

        let again = Connected::read(&place);
        assert!(again.all == c.all);
        let Some(Place::Web(to)) = again.all[0].place() else { panic!() };
        assert_eq!((to.https, to.path()), (true, "/made-up-key/basic.ics"));
        assert_eq!(again.all[0].shown(), "cal.example.org");
        // Somebody has changed the file, so that another host or another connection gets the address.
        for (from, to) in [("cal.example", "evil.example"), ("number = 1", "number = 9")] {
            std::fs::write(place.join(NAME), text.replacen(from, to, 1)).unwrap();
            assert!(Connected::read(&place).all[0].place().is_none(), "{to}");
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
        assert_eq!((&c.all[1].name[..], c.all[1].shown()), ("boats", file.display().to_string()));
        assert!(Connected::read(&place).all == c.all);
        // A number is not used again, or an old answer could be taken for one of the new one.
        c.remove(2).unwrap();
        c.add_file("", file).unwrap();
        assert_eq!((c.all[1].number, Connected::read(&place).last), (3, 3));
        std::fs::remove_dir_all(place).unwrap();
    }

    #[test]
    fn a_broken_file_takes_only_what_is_broken() {
        for text in [
            "x",
            "connection = 1",
            "[[connection]]\nname='a'",
            "[[connection]]\nnumber=1\nname='a'\nhost='h'",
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
