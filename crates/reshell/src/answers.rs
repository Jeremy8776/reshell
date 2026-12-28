//! What the person has filled in for the skins, such as a town or a key. Kept beside the settings of the program, so a
//! skin that is passed on has none of it.
//!
//! Invariants:
//! - A secret is kept only as Windows encrypts it for this account, tied to the skin, the question and the host that may
//!   get it. A line that was moved to another skin, or a skin that names another host, has no secret any more.
//! - No secret is in a message, and nothing with one in it can be printed.
use crate::settings::quoted;
use crate::store;
use crate::watch::plain;
use reshell_skin::{Ask, AskKind};
use std::path::{Path, PathBuf};
use windows::Win32::Foundation::{HLOCAL, LocalFree};
use windows::Win32::Security::Cryptography::{
    CRYPT_INTEGER_BLOB, CRYPTPROTECT_UI_FORBIDDEN, CryptProtectData, CryptUnprotectData,
};
use windows::core::{PCWSTR, w};

const NAME: &str = "answers.toml";

#[derive(Clone, PartialEq)]
enum Said {
    Plain(String),
    /// As Windows gave it.
    Secret {
        sealed: Vec<u8>,
        to: String,
    },
}

#[derive(Clone, PartialEq)]
struct Kept {
    /// The skin file.
    skin: String,
    name: String,
    said: Said,
}

/// All that is known, and the folder of its file.
#[derive(Default)]
pub struct Answers {
    folder: PathBuf,
    all: Vec<Kept>,
}

impl Answers {
    pub fn read(folder: &Path) -> Answers {
        let text = std::fs::read(folder.join(NAME)).unwrap_or_default();
        let (all, whole) = parse(&String::from_utf8_lossy(&text));
        if !whole {
            eprintln!(
                "Not all of {} makes sense, so some of it has to be filled in again",
                folder.join(NAME).display()
            );
        }
        Answers { folder: folder.into(), all }
    }

    fn find(&self, skin: &Path, name: &str) -> Option<&Said> {
        let skin = plain(skin);
        self.all.iter().find(|k| k.skin == skin && k.name == name).map(|k| &k.said)
    }

    /// What the person said, when it still belongs to this question.
    pub fn of(&self, skin: &Path, ask: &Ask) -> Option<String> {
        match (self.find(skin, &ask.name)?, &ask.kind) {
            (Said::Secret { sealed, to }, AskKind::Secret { to: now }) if to == now => {
                open(sealed, &tie(&plain(skin), &ask.name, to))
            }
            (Said::Plain(t), kind) if !matches!(kind, AskKind::Secret { .. }) => Some(t.clone()),
            _ => None,
        }
    }

    /// Keep what was typed, or say why it cannot be the answer.
    pub fn set(&mut self, skin: &Path, ask: &Ask, typed: &str) -> Result<(), String> {
        let text = ask.accept(typed)?;
        let skin = plain(skin);
        let said = match &ask.kind {
            AskKind::Secret { to } => {
                let sealed = seal(&text, &tie(&skin, &ask.name, to));
                Said::Secret {
                    sealed: sealed.ok_or("Windows cannot encrypt it, so it was not kept")?,
                    to: to.clone(),
                }
            }
            _ => Said::Plain(text),
        };
        let mut all = self.all.clone();
        all.retain(|k| k.skin != skin || k.name != ask.name);
        all.push(Kept { skin, name: ask.name.clone(), said });
        self.put(all)
    }

    pub fn remove(&mut self, skin: &Path, name: &str) -> Result<(), String> {
        let skin = plain(skin);
        let mut all = self.all.clone();
        all.retain(|k| k.skin != skin || k.name != name);
        self.put(all)
    }

    /// A copy of a skin begins with the same answers, but without the secrets. Those were given to the first one.
    pub fn copy(&mut self, from: &Path, to: &Path) -> Result<(), String> {
        let (from, to) = (plain(from), plain(to));
        let mut all = self.all.clone();
        all.retain(|k| k.skin != to);
        let its = self.all.iter().filter(|k| k.skin == from && matches!(k.said, Said::Plain(_)));
        all.extend(its.map(|k| Kept { skin: to.clone(), ..k.clone() }));
        if all == self.all { Ok(()) } else { self.put(all) }
    }

    fn put(&mut self, all: Vec<Kept>) -> Result<(), String> {
        store::write(&self.folder, NAME, &written(&all), |old| parse(old).1)?;
        self.all = all;
        Ok(())
    }
}

fn written(all: &[Kept]) -> String {
    let mut text = String::from("# What you have filled in for your skins. Reshell writes this file.\n");
    for k in all {
        text += &format!("\n[[answer]]\nskin = {}\nname = {}\n", quoted(&k.skin), quoted(&k.name));
        text += &match &k.said {
            Said::Plain(t) => format!("value = {}\n", quoted(t)),
            Said::Secret { sealed, to } => {
                let hex: String = sealed.iter().map(|b| format!("{b:02x}")).collect();
                format!("to = {}\nsecret = \"{hex}\"\n", quoted(to))
            }
        };
    }
    text
}

/// The answers, and whether everything made sense.
fn parse(text: &str) -> (Vec<Kept>, bool) {
    let Ok(all) = toml::de::DeTable::parse(text) else { return (vec![], false) };
    let Some(list) = all.get_ref().get("answer") else { return (vec![], true) };
    let Some(list) = list.get_ref().as_array() else { return (vec![], false) };
    let one = |v: &toml::de::DeValue| {
        let t = v.as_table()?;
        let text = |n: &str| Some(t.get(n)?.get_ref().as_str()?.to_string());
        let said = match text("secret") {
            Some(hex) => Said::Secret { sealed: bytes(&hex)?, to: text("to")? },
            None => Said::Plain(text("value")?),
        };
        Some(Kept { skin: plain(Path::new(&text("skin")?)), name: text("name")?, said })
    };
    let good: Vec<Kept> = list.iter().filter_map(|v| one(v.get_ref())).collect();
    let whole = good.len() == list.len();
    (good, whole)
}

fn bytes(hex: &str) -> Option<Vec<u8>> {
    let hex = hex.as_bytes();
    let one = |two: &[u8]| u8::from_str_radix(std::str::from_utf8(two).ok()?, 16).ok();
    if hex.len() % 2 == 1 { None } else { hex.chunks(2).map(one).collect() }
}

/// Windows needs the same text again to open it.
fn tie(skin: &str, name: &str, to: &str) -> Vec<u8> {
    [skin, name, to].join("\n").into_bytes()
}

fn blob(b: &[u8]) -> CRYPT_INTEGER_BLOB {
    CRYPT_INTEGER_BLOB { cbData: b.len() as u32, pbData: b.as_ptr() as *mut u8 }
}

/// Take over what Windows made. It is wiped before it goes back, because it can be the secret itself.
fn taken(b: CRYPT_INTEGER_BLOB) -> Vec<u8> {
    // SAFETY: Windows says how long it is, and it is ours to free.
    unsafe {
        let made = std::slice::from_raw_parts_mut(b.pbData, b.cbData as usize);
        let out = made.to_vec();
        for v in made {
            std::ptr::write_volatile(v, 0);
        }
        LocalFree(Some(HLOCAL(b.pbData as _)));
        out
    }
}

fn seal(text: &str, tie: &[u8]) -> Option<Vec<u8>> {
    let mut out = CRYPT_INTEGER_BLOB::default();
    let (text, tie) = (blob(text.as_bytes()), blob(tie));
    let what: PCWSTR = w!("Reshell");
    // SAFETY: Windows only reads both, and they live until it is done.
    let done =
        unsafe { CryptProtectData(&text, what, Some(&tie), None, None, CRYPTPROTECT_UI_FORBIDDEN, &mut out) };
    done.ok().map(|_| taken(out))
}

fn open(sealed: &[u8], tie: &[u8]) -> Option<String> {
    let mut out = CRYPT_INTEGER_BLOB::default();
    let (sealed, tie) = (blob(sealed), blob(tie));
    // SAFETY: as above.
    let done = unsafe {
        CryptUnprotectData(&sealed, None, Some(&tie), None, None, CRYPTPROTECT_UI_FORBIDDEN, &mut out)
    };
    done.ok().and_then(|_| String::from_utf8(taken(out)).ok())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn asks(to: &str) -> reshell_skin::Skin {
        let src = format!(
            "[permissions]\nweb=['{to}']\n[ask.town]\n[ask.size]\nkind='choice'\nof=['small','large']\n\
             [ask.key]\nkind='secret'\nto='{to}'"
        );
        reshell_skin::parse(&src).unwrap_or_else(|e| panic!("{e}"))
    }

    #[test]
    fn answers_are_there_again_and_a_secret_only_where_it_belongs() {
        let folder = std::env::temp_dir().join(format!("reshell-answers-{}", std::process::id()));
        let (one, two) = (Path::new(r"E:\it's\one\skin.toml"), Path::new(r"E:\it's\two\skin.toml"));
        let skin = asks("api.example.org");
        let ask = |n: &str| skin.asked(n).unwrap();
        let mut a = Answers::read(&folder);
        a.set(one, ask("town"), "  St. \"John's\" \\ ").unwrap();
        a.set(one, ask("key"), "hunter2-hunter2").unwrap();
        assert_eq!(a.set(one, ask("size"), "huge").unwrap_err(), "It has to be one of small, large");
        a.set(one, ask("size"), "small").unwrap();
        a.set(one, ask("size"), "large").unwrap();

        let text = std::fs::read_to_string(folder.join(NAME)).unwrap();
        assert!(!text.contains("hunter2") && text.contains("api.example.org"), "{text}");
        let mut a = Answers::read(&folder);
        assert_eq!(a.of(one, ask("town")).unwrap(), "St. \"John's\" \\");
        assert_eq!(a.of(Path::new("E:/it's/one/skin.toml"), ask("size")).unwrap(), "large");
        assert_eq!(a.of(one, ask("key")).unwrap(), "hunter2-hunter2");
        assert_eq!(a.of(two, ask("town")), None);

        // The skin says now that another host gets the key.
        assert_eq!(a.of(one, asks("evil.example.org").asked("key").unwrap()), None);
        // Or somebody has changed the file, so that it is for another skin or another host.
        for (from, to) in [("one", "two"), ("api.example", "evil.example")] {
            std::fs::write(folder.join(NAME), text.replace(from, to)).unwrap();
            let moved = Answers::read(&folder);
            let evil = asks("evil.example.org");
            assert_eq!(moved.of(two, ask("key")), None);
            assert_eq!(moved.of(one, evil.asked("key").unwrap()), None);
        }
        // A question that is no secret any more would show it.
        let open = reshell_skin::parse("[ask.key]").unwrap();
        assert_eq!(a.of(one, open.asked("key").unwrap()), None);

        a.copy(one, two).unwrap();
        assert_eq!(a.of(two, ask("size")).unwrap(), "large");
        assert_eq!(a.of(two, ask("key")), None);
        assert!(a.find(two, "key").is_none(), "nor is it in the file");
        a.remove(one, "key").unwrap();
        let a = Answers::read(&folder);
        assert!(a.of(one, ask("key")).is_none() && a.of(one, ask("town")).is_some());
        std::fs::remove_dir_all(folder).unwrap();
    }

    #[test]
    fn a_broken_file_takes_only_what_is_broken() {
        for text in
            ["x", "answer = 1", "[[answer]]\nskin='a'", "[[answer]]\nskin='a'\nname='b'\nsecret='0'\nto='c'"]
        {
            let (all, whole) = parse(text);
            assert!(all.is_empty() && !whole, "{text}");
        }
        assert!(parse("").1);
        let (all, whole) = parse("[[answer]]\nskin='a'\n[[answer]]\nskin='a'\nname='b'\nvalue='c'");
        assert_eq!((all.len(), whole), (1, false));
        // Not made by this account.
        assert_eq!(open(&[1, 2, 3], b"x"), None);
    }
}
