//! The services at which the person can sign in: those that come with Reshell, and those that somebody has described in the
//! folder `services` beside the settings. And the clients that the person has made there for Reshell, in `clients.toml`.
//!
//! Invariants:
//! - A client is kept only as Windows encrypts it, tied to its service and to every host that may get a key. When the
//!   description names other hosts, what was kept for the old ones does not open any more.
//! - A description of one's own never stands in the place of one of ours.
use crate::sealed::{bytes, hex, open, seal};
use crate::settings::quoted;
use crate::store;
use reshell_service::{Client, OURS, Service};
use std::io::Read;
use std::path::{Path, PathBuf};
use std::sync::Arc;

const NAME: &str = "clients.toml";
const FOLDER: &str = "services";
const TOP: &str = "# What services on the web know Reshell by. Reshell writes this file, and Windows has encrypted what is in it.\n";
/// Descriptions of one's own, and bytes of one.
const MOST: usize = 50;
const LARGEST: u64 = 64 << 10;

#[derive(Default)]
pub struct Services {
    folder: PathBuf,
    pub all: Vec<Arc<Service>>,
    /// What is wrong with the first description that makes no sense.
    pub wrong: Option<String>,
    /// The name of the service, and what Windows has made of its client.
    clients: Vec<(String, Vec<u8>)>,
}

/// Windows needs the same text again to open it.
fn tie(s: &Service) -> Vec<u8> {
    format!("client\n{}", whole_name(s)).into_bytes()
}

/// A service and all that may get a key from us, in one text.
pub fn whole_name(s: &Service) -> String {
    format!("{}\n{}", s.id, s.hosts().join("\n"))
}

impl Services {
    pub fn read(folder: &Path) -> Services {
        let text = std::fs::read_to_string(folder.join(NAME)).unwrap_or_default();
        let mut out = Services { folder: folder.into(), clients: parse(&text).0, ..Default::default() };
        out.look();
        out
    }

    /// Read the descriptions again, because somebody can be writing one.
    pub fn look(&mut self) {
        let ours = OURS.iter().filter_map(|(id, text)| Service::parse(id, text).ok());
        self.all = ours.map(Arc::new).collect();
        self.wrong = None;
        let files = std::fs::read_dir(self.folder.join(FOLDER)).into_iter().flatten().flatten();
        let mut files: Vec<PathBuf> = files.map(|f| f.path()).collect();
        files.retain(|f| f.extension().is_some_and(|e| e.eq_ignore_ascii_case("toml")));
        files.sort();
        for f in files.iter().take(MOST) {
            let id = f.file_stem().unwrap_or_default().to_string_lossy().to_lowercase();
            let made = match self.all.iter().any(|s| s.id == id) {
                true => Err("Reshell has one with this name itself".into()),
                false => described(f).and_then(|t| Service::parse(&id, &t)),
            };
            match made {
                Ok(s) => self.all.push(Arc::new(s)),
                Err(why) => {
                    let why = format!("{FOLDER}\\{}: {why}.", f.file_name().unwrap_or_default().display());
                    self.wrong.get_or_insert(why);
                }
            }
        }
    }

    pub fn get(&self, id: &str) -> Option<&Arc<Service>> {
        self.all.iter().find(|s| s.id == id)
    }

    /// `None`: there is none, or it was made for other hosts or by another account of Windows.
    pub fn client(&self, s: &Service) -> Option<Client> {
        let sealed = &self.clients.iter().find(|c| c.0 == s.id)?.1;
        let text = open(sealed, &tie(s))?;
        let (id, secret) = text.split_once('\n')?;
        Some(Client { id: id.into(), secret: Some(secret.to_string()).filter(|t| !t.is_empty()) })
    }

    pub fn keep_client(&mut self, s: &Service, c: &Client) -> Result<(), String> {
        let text = format!("{}\n{}", c.id, c.secret.as_deref().unwrap_or_default());
        let sealed = seal(&text, &tie(s)).ok_or("Windows cannot encrypt the client, so it was not kept.")?;
        let mut all = self.clients.clone();
        all.retain(|c| c.0 != s.id);
        all.push((s.id.clone(), sealed));
        let one = |c: &(String, Vec<u8>)| {
            format!("\n[[client]]\nservice = {}\nsecret = \"{}\"\n", quoted(&c.0), hex(&c.1))
        };
        let text = format!("{TOP}{}", all.iter().map(one).collect::<String>());
        store::write(&self.folder, NAME, &text, |old| parse(old).1)?;
        self.clients = all;
        Ok(())
    }
}

fn described(f: &Path) -> Result<String, String> {
    let mut text = String::new();
    let open = std::fs::File::open(f).and_then(|f| f.take(LARGEST + 1).read_to_string(&mut text));
    open.map_err(|_| "it cannot be read as a text".to_string())?;
    if text.len() as u64 > LARGEST { Err("it is larger than 64 KB".into()) } else { Ok(text) }
}

/// All that make sense, and whether everything did.
fn parse(text: &str) -> (Vec<(String, Vec<u8>)>, bool) {
    let Ok(all) = toml::de::DeTable::parse(text) else { return (vec![], false) };
    let Some(list) = all.get_ref().get("client") else { return (vec![], true) };
    let Some(list) = list.get_ref().as_array() else { return (vec![], false) };
    let one = |v: &toml::Spanned<toml::de::DeValue<'_>>| {
        let t = v.get_ref().as_table()?;
        let text = |n: &str| Some(t.get(n)?.get_ref().as_str()?.to_string());
        Some((text("service")?, bytes(&text("secret")?)?))
    };
    let good: Vec<_> = list.iter().filter_map(one).collect();
    let whole = good.len() == list.len();
    (good, whole)
}

#[cfg(test)]
pub mod tests {
    use super::*;

    /// A service of one's own.
    pub const BOATS: &str = r#"
name = "Boats"
[sign_in]
allow = "https://boats.example.org/allow"
token = "https://boats.example.org/token"
back = "http://localhost"
[[read]]
what = "Trips"
kind = "event"
from = "https://boats.example.org/trips"
[read.take]
id = "id"
title = "name"
start = "at"
"#;

    pub fn with_boats(name: &str) -> PathBuf {
        let f = std::env::temp_dir().join(format!("reshell-services-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&f);
        std::fs::create_dir_all(f.join(FOLDER)).unwrap();
        std::fs::write(f.join(FOLDER).join("Boats.toml"), BOATS).unwrap();
        f
    }

    #[test]
    fn descriptions_of_ones_own_stand_beside_ours() {
        let place = with_boats("own");
        let write = |n: &str, t: &str| std::fs::write(place.join(FOLDER).join(n), t).unwrap();
        write("google.toml", BOATS);
        write("notes.txt", "no");
        let s = Services::read(&place);
        let names: Vec<_> = s.all.iter().map(|s| (&s.id[..], &s.name[..])).collect();
        assert_eq!(names, [("google", "Google"), ("boats", "Boats")]);
        assert_eq!(s.wrong.unwrap(), r"services\google.toml: Reshell has one with this name itself.");
        write("google.toml", "");
        std::fs::remove_file(place.join(FOLDER).join("google.toml")).unwrap();
        write("x.toml", "name = 'X'");
        assert_eq!(Services::read(&place).wrong.unwrap(), r"services\x.toml: [sign_in] is missing.");
        std::fs::remove_dir_all(place).unwrap();
    }

    #[test]
    fn a_client_is_encrypted_and_only_for_its_own_hosts() {
        let place = with_boats("client");
        let mut s = Services::read(&place);
        let boats = s.get("boats").unwrap().clone();
        assert!(s.client(&boats).is_none());
        for secret in [None, Some("made-up-secret".to_string())] {
            let c = Client { id: "made-up-id".into(), secret };
            s.keep_client(&boats, &c).unwrap();
            assert!(Services::read(&place).client(&boats) == Some(c));
        }
        let text = std::fs::read_to_string(place.join(NAME)).unwrap();
        assert!(!text.contains("made-up") && text.matches("[[client]]").count() == 1, "{text}");
        // Somebody has changed the description, so that the key goes somewhere else.
        let evil = BOATS.replacen("boats.example.org/token", "evil.example.org/token", 1);
        std::fs::write(place.join(FOLDER).join("Boats.toml"), evil).unwrap();
        s.look();
        assert!(s.client(s.get("boats").unwrap()).is_none());
        std::fs::remove_dir_all(place).unwrap();
    }
}
