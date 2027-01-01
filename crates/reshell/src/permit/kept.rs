//! The file with what the person has said about each skin, beside the settings of the program and out of reach of any skin.
//!
//! Invariant: what makes no sense allows nothing, so the person is asked again. It takes no other answer with it.
use crate::settings::quoted;
use crate::store;
use reshell_skin::{Asks, Control, Copied, ItemKind};
use std::path::Path;

const NAME: &str = "permissions.toml";

/// One answer of the person.
#[derive(Clone, Debug, PartialEq)]
pub struct Answer {
    /// The folder of the skin. Its name would not do: any skin can call itself anything.
    pub folder: String,
    pub asks: Asks,
    pub allowed: bool,
}

/// The same for changing files in one folder. It stands apart, so an answer from before to what is shown still counts.
#[derive(Clone, Debug, PartialEq)]
pub struct ChangeAnswer {
    pub skin: String,
    /// As the skin names it.
    pub folder: String,
    pub allowed: bool,
}

/// And for showing what the person has copied.
#[derive(Clone, Debug, PartialEq)]
pub struct ClipAnswer {
    pub skin: String,
    /// Nothing but the texts, in an answer from before there was more.
    pub more: Copied,
    pub allowed: bool,
}

/// And for looking for files, for just these folders.
#[derive(Clone, Debug, PartialEq)]
pub struct SearchAnswer {
    pub skin: String,
    /// As the skin names them.
    pub folders: Vec<String>,
    pub allowed: bool,
}

/// And for going to another computer.
#[derive(Clone, Debug, PartialEq)]
pub struct ServerAnswer {
    pub skin: String,
    /// Such as `\\server`, in small letters.
    pub server: String,
    pub allowed: bool,
}

/// And for running a helper. That belongs to no skin.
#[derive(Clone, Debug, PartialEq)]
pub struct HelperAnswer {
    /// The name of its folder.
    pub name: String,
    /// What it was that the person has read. See `helpers.rs`.
    pub mark: String,
    pub allowed: bool,
}

/// All answers in the file.
#[derive(Debug, Default, PartialEq)]
pub struct Kept {
    pub skins: Vec<Answer>,
    pub changes: Vec<ChangeAnswer>,
    pub clips: Vec<ClipAnswer>,
    pub searches: Vec<SearchAnswer>,
    pub servers: Vec<ServerAnswer>,
    pub helpers: Vec<HelperAnswer>,
}

/// An answer that cannot be understood allows nothing, so the person is asked again. The others stay.
pub fn answers(place: &Path) -> Result<Kept, String> {
    let file = place.join(NAME);
    match std::fs::read(&file) {
        Ok(t) => Ok(parse(&String::from_utf8_lossy(&t)).0),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(Kept::default()),
        Err(e) => Err(format!("{} cannot be read: {e}", file.display())),
    }
}

/// The answers, and whether everything made sense.
fn parse(text: &str) -> (Kept, bool) {
    let Ok(all) = toml::de::DeTable::parse(text) else { return (Kept::default(), false) };
    let one = |v: &toml::de::DeValue| {
        let t = v.as_table()?;
        let texts = |v: &toml::de::DeValue| -> Option<Vec<String>> {
            v.as_array()?.iter().map(|p| Some(p.get_ref().as_str()?.to_string())).collect()
        };
        // Answers from before there was anything to control have only programs.
        let controls = t.get("control").map_or(Some(vec![]), |c| texts(c.get_ref()))?;
        let known = |n: &String| Control::ALL.iter().find(|c| c.0 == n).map(|c| c.1);
        let kinds = |v: Option<&toml::Spanned<toml::de::DeValue>>| -> Option<Vec<ItemKind>> {
            let all = v.map_or(Some(vec![]), |v| texts(v.get_ref()))?;
            all.iter().map(|k| ItemKind::parse(k)).collect()
        };
        let asks = Asks {
            programs: texts(t.get("programs")?.get_ref())?,
            controls: controls.iter().map(known).collect::<Option<_>>()?,
            launch: t.get("launch").map_or(Some(false), |l| l.get_ref().as_bool())?,
            tray: t.get("tray").map_or(Some(false), |l| l.get_ref().as_bool())?,
            folders: t.get("folders").map_or(Some(vec![]), |f| texts(f.get_ref()))?,
            notifications: t.get("notifications").map_or(Some(false), |n| n.get_ref().as_bool())?,
            windows: t.get("windows").map_or(Some(false), |w| w.get_ref().as_bool())?,
            items: kinds(t.get("items"))?,
            keep: kinds(t.get("keep"))?,
            web: t.get("web").map_or(Some(vec![]), |w| texts(w.get_ref()))?,
            helpers: t.get("helpers").map_or(Some(vec![]), |h| texts(h.get_ref()))?,
        };
        Some(Answer {
            folder: t.get("folder")?.get_ref().as_str()?.into(),
            asks,
            allowed: t.get("allowed")?.get_ref().as_bool()?,
        })
    };
    let change = |v: &toml::de::DeValue| {
        let t = v.as_table()?;
        let text = |n| Some(t.get(n)?.get_ref().as_str()?.to_string());
        let allowed = t.get("allowed")?.get_ref().as_bool()?;
        Some(ChangeAnswer { skin: text("skin")?, folder: text("folder")?, allowed })
    };
    let clip = |v: &toml::de::DeValue| {
        let t = v.as_table()?;
        let skin = t.get("skin")?.get_ref().as_str()?.to_string();
        let flag = |n| t.get(n).is_some_and(|v| v.get_ref().as_bool() == Some(true));
        let more = Copied { pictures: flag("pictures"), pins: flag("pins") };
        Some(ClipAnswer { skin, more, allowed: t.get("allowed")?.get_ref().as_bool()? })
    };
    let search = |v: &toml::de::DeValue| {
        let t = v.as_table()?;
        let folders = t.get("folders")?.get_ref().as_array()?.iter();
        let folders = folders.map(|f| Some(f.get_ref().as_str()?.to_string())).collect::<Option<_>>()?;
        let skin = t.get("skin")?.get_ref().as_str()?.to_string();
        Some(SearchAnswer { skin, folders, allowed: t.get("allowed")?.get_ref().as_bool()? })
    };
    let server = |v: &toml::de::DeValue| {
        let t = v.as_table()?;
        let text = |n| Some(t.get(n)?.get_ref().as_str()?.to_string());
        let allowed = t.get("allowed")?.get_ref().as_bool()?;
        Some(ServerAnswer { skin: text("skin")?, server: text("name")?, allowed })
    };
    let helper = |v: &toml::de::DeValue| {
        let t = v.as_table()?;
        let text = |n| Some(t.get(n)?.get_ref().as_str()?.to_string());
        let allowed = t.get("allowed")?.get_ref().as_bool()?;
        Some(HelperAnswer { name: text("name")?, mark: text("mark")?, allowed })
    };
    let (skins, whole) = list(all.get_ref(), "skin", one);
    let (changes, also) = list(all.get_ref(), "change", change);
    let (clips, too) = list(all.get_ref(), "clipboard", clip);
    let (searches, more) = list(all.get_ref(), "search", search);
    let (servers, nearly) = list(all.get_ref(), "computer", server);
    let (helpers, last) = list(all.get_ref(), "helper", helper);
    let kept = Kept { skins, changes, clips, searches, servers, helpers };
    (kept, whole && also && too && more && nearly && last)
}

/// All in this list that make sense, and whether that is all of them.
fn list<T>(
    all: &toml::de::DeTable,
    name: &str,
    one: impl Fn(&toml::de::DeValue) -> Option<T>,
) -> (Vec<T>, bool) {
    let Some(list) = all.get(name) else { return (vec![], true) };
    let Some(list) = list.get_ref().as_array() else { return (vec![], false) };
    let good: Vec<T> = list.iter().filter_map(|v| one(v.get_ref())).collect();
    let whole = good.len() == list.len();
    (good, whole)
}

pub fn write(place: &Path, all: &Kept) -> Result<(), String> {
    let mut text = String::from("# What each skin may do. Reshell writes this file when you answer.\n");
    let kinds = |all: &[ItemKind]| all.iter().map(|k| quoted(k.name())).collect::<Vec<_>>().join(", ");
    for a in &all.skins {
        let programs: Vec<String> = a.asks.programs.iter().map(|p| quoted(p)).collect();
        let folders: Vec<String> = a.asks.folders.iter().map(|f| quoted(f)).collect();
        let web: Vec<String> = a.asks.web.iter().map(|h| quoted(h)).collect();
        let helpers: Vec<String> = a.asks.helpers.iter().map(|h| quoted(h)).collect();
        let controls: Vec<String> = a.asks.controls.iter().map(|c| quoted(c.name())).collect();
        text += &format!(
            "\n[[skin]]\nfolder = {}\nprograms = [{}]\ncontrol = [{}]\nlaunch = {}\ntray = {}\nfolders = [{}]\nnotifications = {}\nwindows = {}\nweb = [{}]\nhelpers = [{}]\nitems = [{}]\nkeep = [{}]\nallowed = {}\n",
            quoted(&a.folder),
            programs.join(", "),
            controls.join(", "),
            a.asks.launch,
            a.asks.tray,
            folders.join(", "),
            a.asks.notifications,
            a.asks.windows,
            web.join(", "),
            helpers.join(", "),
            kinds(&a.asks.items),
            kinds(&a.asks.keep),
            a.allowed
        );
    }
    for c in &all.changes {
        let (skin, folder) = (quoted(&c.skin), quoted(&c.folder));
        text += &format!("\n[[change]]\nskin = {skin}\nfolder = {folder}\nallowed = {}\n", c.allowed);
    }
    for c in &all.clips {
        let flag = |on: bool, name: &str| if on { format!("{name} = true\n") } else { String::new() };
        let more = flag(c.more.pictures, "pictures") + &flag(c.more.pins, "pins");
        text += &format!("\n[[clipboard]]\nskin = {}\n{more}allowed = {}\n", quoted(&c.skin), c.allowed);
    }
    for s in &all.searches {
        let folders: Vec<String> = s.folders.iter().map(|f| quoted(f)).collect();
        let (skin, folders) = (quoted(&s.skin), folders.join(", "));
        text += &format!("\n[[search]]\nskin = {skin}\nfolders = [{folders}]\nallowed = {}\n", s.allowed);
    }
    for s in &all.servers {
        let (skin, name) = (quoted(&s.skin), quoted(&s.server));
        text += &format!("\n[[computer]]\nskin = {skin}\nname = {name}\nallowed = {}\n", s.allowed);
    }
    for h in &all.helpers {
        let (name, mark) = (quoted(&h.name), quoted(&h.mark));
        text += &format!("\n[[helper]]\nname = {name}\nmark = {mark}\nallowed = {}\n", h.allowed);
    }
    store::write(place, NAME, &text, |old| parse(old).1)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn answers_are_kept_as_they_were_given() {
        let place = std::env::temp_dir().join(format!("reshell-permits-{}", std::process::id()));
        assert_eq!(answers(&place), Ok(Kept::default()));
        let one = |folder: &str, allowed| Answer {
            folder: folder.into(),
            asks: Asks {
                programs: vec!["notepad".into(), r"C:\Program Files\a b.exe".into()],
                controls: vec![Control::Volume, Control::Wifi],
                launch: allowed,
                tray: !allowed,
                folders: vec!["Desktop".into(), r"D:\it's".into()],
                notifications: allowed,
                windows: !allowed,
                web: vec!["api.example.org".into(), "localhost:8085".into()],
                helpers: vec!["gpu".into()],
                items: vec![ItemKind::Event, ItemKind::Task],
                keep: vec![ItemKind::Task],
            },
            allowed,
        };
        let change =
            |folder: &str, allowed| ChangeAnswer { skin: r"E:\it's".into(), folder: folder.into(), allowed };
        let all = Kept {
            skins: vec![one(r"E:\skins\it's", true), one(r"\\?\C:\new", false)],
            changes: vec![change("Desktop", true), change(r"D:\a b", false)],
            clips: vec![ClipAnswer {
                skin: r"E:\it's".into(),
                more: Copied { pictures: true, pins: true },
                allowed: true,
            }],
            searches: vec![SearchAnswer {
                skin: r"E:\it's".into(),
                folders: vec!["Music".into(), r"D:\it's".into()],
                allowed: false,
            }],
            servers: vec![ServerAnswer { skin: r"E:\it's".into(), server: r"\\nas".into(), allowed: true }],
            helpers: vec![HelperAnswer { name: "gpu".into(), mark: "a-b_c".into(), allowed: true }],
        };
        write(&place, &all).unwrap();
        assert_eq!(answers(&place), Ok(all));
        std::fs::remove_dir_all(place).unwrap();
    }

    #[test]
    fn a_broken_file_allows_nothing() {
        for text in [
            "x",
            "skin = 1",
            "[[skin]]\nfolder = 'a'",
            "[[skin]]\nfolder='a'\nprograms=[1]\nallowed=true",
            "[[skin]]\nfolder='a'\nprograms=[]\ncontrol=['all']\nallowed=true",
            "[[skin]]\nfolder='a'\nprograms=[]\nweb='all'\nallowed=true",
            "change = 1",
            "[[change]]\nskin='a'\nallowed=true",
            "[[change]]\nskin='a'\nfolder='b'\nallowed='yes'",
            "[[clipboard]]\nskin='a'",
            "[[computer]]\nskin='a'\nallowed=true",
            "[[search]]\nskin='a'\nallowed=true",
            "[[helper]]\nname='gpu'\nallowed=true",
            "[[skin]]\nfolder='a'\nprograms=[]\nhelpers=[1]\nallowed=true",
            "[[search]]\nskin='a'\nfolders=[1]\nallowed=true",
        ] {
            assert_eq!(parse(text), (Kept::default(), false), "{text}");
        }
        assert_eq!(parse(""), (Kept::default(), true));
        // One that makes no sense takes no other with it.
        let (good, whole) = parse("[[skin]]\nfolder='a'\n[[skin]]\nfolder='b'\nprograms=[]\nallowed=true");
        assert_eq!((good.skins.len(), &good.skins[0].folder[..], whole), (1, "b", false));
        let old = parse("[[skin]]\nfolder='a'\nprograms=['b']\nallowed=true").0;
        assert_eq!(old.skins[0].asks, Asks { programs: vec!["b".into()], ..Default::default() });
    }

    #[test]
    fn answers_from_before_still_count() {
        // As it was written before there was anything from the web, and before there was the clipboard.
        let one = "folder='a'\nprograms=[]\ncontrol=['volume']\nlaunch=true\ntray=false\nfolders=['Desktop']\n\
                   notifications=true\nwindows=false\nallowed=true";
        let asks = Asks {
            controls: vec![Control::Volume],
            launch: true,
            folders: vec!["Desktop".into()],
            notifications: true,
            ..Default::default()
        };
        let (old, whole) = parse(&format!("[[skin]]\n{one}\n[[clipboard]]\nskin='a'\nallowed=true"));
        assert!(whole && old.skins[0].asks == asks && old.skins[0].allowed && old.clips[0].allowed);
        let (old, whole) = parse(&format!("[[skin]]\n{one}\nweb=['a.example']"));
        assert_eq!(old.skins[0].asks, Asks { web: vec!["a.example".into()], ..asks });
        assert!(whole && old.clips.is_empty());
    }
}
