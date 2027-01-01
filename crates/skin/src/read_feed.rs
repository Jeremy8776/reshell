//! Reads `[data.name]`, and looks for mistakes about sources that only show when the whole file has been read.
use crate::ask::{check_folder, placeholder};
use crate::branches::{files_of, tree_of};
use crate::copied::Copied;
use crate::feed::*;
use crate::mixer::Heard;
use crate::read::{Seen, named};
use crate::read_live;
use crate::read_web;
use crate::reader::{Reader, Section, did_you_mean};
use crate::skin::{Action, Choosing, Kind, Skin, Source};
use crate::value::Name;
use toml::de::DeValue;

/// In `only`.
const MOST_ENDINGS: usize = 50;

/// Everything in `[data]` that is a group is a source. With the place of each in the file.
pub fn read(data: &Section) -> Vec<(Feed, usize)> {
    let mut out = vec![];
    for (name, span, v) in data.in_order() {
        let DeValue::Table(t) = v.get_ref() else { continue };
        if !named(data, name, span.start) {
            continue;
        }
        let taken = SCRIPT_DATA.contains(&name) || ["load_every", "ask"].contains(&name);
        if taken {
            data.rd.report(
                span.start,
                format!("data.{name} has a meaning already. Give the source another name"),
            );
        }
        if out.len() == MOST_FEEDS {
            data.rd.report(span.start, format!("a skin can have at most {MOST_FEEDS} sources"));
            break;
        }
        let s = Section::new(data.rd, &format!("data.{name}"), span.start, Some(t));
        out.extend(one(&s).map(|from| (Feed { name: name.into(), from }, span.start)));
        s.finish();
    }
    out
}

fn one(s: &Section) -> Option<Origin> {
    #[derive(Clone, Copy)]
    enum From {
        Counter,
        Media,
        Folder,
        Search,
        Notices,
        Questions,
        Clips,
        NewFiles,
        Items,
        Web,
        Ping,
        Sound,
        Mixer,
        Outputs,
        Microphones,
        Batteries,
        Helper,
    }
    if !s.has("from") {
        let all = "\"counter\", \"media\", \"folder\", \"search\", \"notifications\", \"questions\", \"clipboard\", \"new_files\", \"items\", \"web\", \"ping\", \"sound\", \"mixer\", \"outputs\", \"microphones\", \"batteries\" or \"helper\"";
        s.rd.report(s.at, format!("a source needs from = {all}"));
    }
    let all = [
        ("counter", From::Counter),
        ("media", From::Media),
        ("folder", From::Folder),
        ("search", From::Search),
        ("notifications", From::Notices),
        ("questions", From::Questions),
        ("clipboard", From::Clips),
        ("new_files", From::NewFiles),
        ("items", From::Items),
        ("web", From::Web),
        ("ping", From::Ping),
        ("sound", From::Sound),
        ("mixer", From::Mixer),
        ("outputs", From::Outputs),
        ("microphones", From::Microphones),
        ("batteries", From::Batteries),
        ("helper", From::Helper),
    ];
    Some(match s.choice("from", &all)? {
        From::Media => Origin::Media,
        From::Notices => Origin::Notices,
        From::Questions => Origin::Questions,
        // What more it gets is in the permissions, which are read later.
        From::Clips => Origin::Clips(Copied::default()),
        From::NewFiles => Origin::NewFiles,
        From::Items => Origin::Items(crate::items::read(s)?),
        From::Web => Origin::Web(Box::new(read_web::read(s)?)),
        From::Ping => read_live::ping(s)?,
        From::Sound => read_live::sound(s),
        From::Mixer => Origin::Mixer(Heard::Programs),
        From::Outputs => Origin::Mixer(Heard::Outputs),
        From::Microphones => Origin::Mixer(Heard::Microphones),
        From::Batteries => Origin::Batteries,
        From::Helper => Origin::Helper(Box::new(crate::helper::read(s)?)),
        From::Folder => {
            let manner = crate::read_manner::read(s);
            let only = endings(s);
            if !s.has("folder") {
                s.rd.report(s.at, "a folder needs its name, such as folder = \"Desktop\"");
            }
            let (folder, at) = s.text("folder")?;
            known_folder(folder).unwrap_or_else(|e| s.rd.report(at, e));
            Origin::Folder { folder: folder.into(), only, manner }
        }
        From::Search => {
            if !s.has("folders") {
                s.rd.report(s.at, "a search needs its folders, such as folders = [\"Documents\"]");
            }
            let folders = folders(s, "folders");
            if s.has("folders") && folders.is_empty() {
                s.rd.report(s.at, "a search needs at least one folder");
            }
            if !s.has("find") {
                s.rd.report(
                    s.at,
                    "a search needs the text that has the letters, such as find = \"my.search\"",
                );
            }
            no_bin(s, "folders");
            Origin::Search { folders, find: crate::read_manner::find(s)? }
        }
        From::Counter => {
            let join = s.choice("join", &Join::ALL);
            let every = s.number("every", 1.0..=3600.0).unwrap_or(2.0);
            if !s.has("counter") {
                s.rd.report(s.at, "a counter needs its name, such as counter = '\\Memory\\Available MBytes'");
            }
            let (path, at) = s.text("counter")?;
            if let Err(e) = counter(path) {
                s.rd.report(at, e);
            }
            Origin::Counter { path: path.into(), join, every }
        }
    })
}

fn endings(s: &Section) -> Vec<String> {
    let all = s.texts("only").unwrap_or_default();
    if let Some(e) = all.get(MOST_ENDINGS) {
        s.rd.report(e.1, format!("only can have at most {MOST_ENDINGS} endings"));
    }
    for (e, at) in &all {
        if e.is_empty()
            || e.chars().count() > 20
            || !e.chars().all(|c| c.is_alphanumeric() || "_-~+".contains(c))
        {
            s.rd.report(
                *at,
                format!("\"{e}\" is not an ending. Write it without the point, such as \"png\""),
            );
        }
    }
    all.into_iter().map(|e| e.0.to_lowercase()).collect()
}

/// The folders in this list: what the skin wants to be allowed, or where a source looks.
pub fn folders(s: &Section, list: &'static str) -> Vec<String> {
    folder_names(s, list, known_folder)
}

fn folder_names(s: &Section, list: &'static str, known: fn(&str) -> Result<(), String>) -> Vec<String> {
    let all = s.texts(list).unwrap_or_default();
    if let Some(f) = all.get(MOST_FEEDS) {
        s.rd.report(f.1, format!("{list} can have at most {MOST_FEEDS} folders"));
    }
    for (f, at) in &all {
        known(f).unwrap_or_else(|e| s.rd.report(*at, e));
    }
    all.into_iter().map(|f| f.0.to_string()).collect()
}

/// The Recycle Bin has no folders to look in, and nothing in it can be opened.
pub fn no_bin(s: &Section, list: &'static str) {
    for (_, at) in s.texts(list).unwrap_or_default().iter().filter(|f| f.0 == RECYCLE_BIN) {
        s.rd.report(*at, "a search cannot look in the Recycle Bin. Use from = \"folder\" with find");
    }
}

/// What the skin wants to be allowed to show. Only here other computers can be named: no source begins at them.
pub fn allowed(s: &Section) -> Vec<String> {
    let all = s.texts("folders").unwrap_or_default();
    if let Some((_, at)) =
        all.iter().find(|f| f.0 == NETWORK).filter(|_| !all.iter().any(|f| f.0 == COMPUTER))
    {
        s.rd.report(*at, "\"Network\" only means something together with \"Computer\"");
    }
    folder_names(s, "folders", |f| if f == NETWORK { Ok(()) } else { known_folder(f) })
}

/// Those of them in which it wants to change files. The person is asked for each.
pub fn change(s: &Section, folders: &[String]) -> Vec<String> {
    let mut out: Vec<String> = vec![];
    for (f, at) in s.texts("change").unwrap_or_default() {
        if !folders.iter().any(|a| a == f) {
            let hint = did_you_mean(f, folders.iter().map(String::as_str));
            s.rd.report(at, format!("change can only name what is in folders as well, not \"{f}\"{hint}"));
        } else if !out.iter().any(|o| o == f) {
            out.push(f.into());
        }
    }
    out
}

/// A folder as it stands in a skin. Between double quotes a \ would have to stand twice.
pub fn written(folder: &str) -> String {
    let single = folder.contains('\\') && !folder.contains('\'');
    if single { format!("'{folder}'") } else { format!("{folder:?}") }
}

/// The same, or one that the person fills in.
fn known_folder(f: &str) -> Result<(), String> {
    if placeholder(f).is_some() { Ok(()) } else { folder_name(f) }
}

/// Whether this can be a folder of a source. The person is asked about exactly this text, so it has to say plainly which
/// one is meant, and nothing in it may be hidden from sight.
pub(crate) fn folder_name(f: &str) -> Result<(), String> {
    if [COMPUTER, RECYCLE_BIN].contains(&f) || FOLDERS.contains(&f) {
        return Ok(());
    }
    let odd =
        |c: char| c.is_control() || (!c.is_ascii() && !c.is_alphanumeric()) || r#"/:*?"<>|"#.contains(c);
    let rest = match f.as_bytes() {
        [d, b':', b'\\', ..] if d.is_ascii_alphabetic() => &f[3..],
        _ => {
            let hint = did_you_mean(f, FOLDERS.into_iter().chain([COMPUTER, RECYCLE_BIN]));
            let how = r"or a full path on this computer in 'single quotes', such as 'D:\Photos'";
            return Err(format!(
                "\"{f}\" is not a folder. Use {}, {COMPUTER}, {RECYCLE_BIN}, {how}{hint}",
                FOLDERS.join(", ")
            ));
        }
    };
    let good = |n: &str| !n.is_empty() && !n.contains(odd) && !n.ends_with(['.', ' ']) && !n.starts_with(' ');
    if f.chars().count() > 200 || !(rest.is_empty() || rest.split('\\').all(good)) {
        return Err(format!(
            "\"{f}\" is not a plain path. Leave out \"..\", a \\ at the end and anything that no folder has in its name"
        ));
    }
    Ok(())
}

/// Whether a counter is written as Windows wants it: `\Thing(which)\What`. `\\name\...` would be another computer.
fn counter(path: &str) -> Result<(), String> {
    let wrong = |why: &str| {
        let how = r"Write it in 'single quotes', as '\Processor(_Total)\% Processor Time'";
        Err(format!("\"{path}\" is not a counter: {why}. {how}"))
    };
    if path.starts_with(r"\\") {
        return wrong("only this computer can be asked, so it begins with one \\");
    }
    let Some(rest) = path.strip_prefix('\\') else { return wrong("it begins with \\") };
    let (thing, what) = match rest.split_once('(') {
        Some((thing, more)) if !thing.contains('\\') => match more.rsplit_once(r")\") {
            Some((which, what)) if !which.is_empty() => (thing, what),
            _ => return wrong("after the ( come a name or *, then )\\ and what to count"),
        },
        _ => match rest.split_once('\\') {
            Some(both) => both,
            None => return wrong("what to count is missing after another \\"),
        },
    };
    if thing.trim().is_empty() || what.trim().is_empty() || path.chars().any(char::is_control) {
        return wrong("a name in it is missing");
    }
    if thing.contains('*') || what.contains('*') {
        return wrong("a * can only stand between ( and )");
    }
    Ok(())
}

/// Whether this is the name of a source of this kind.
fn is(skin: &Skin, n: &str, from: Origin) -> bool {
    skin.feed(n).is_some_and(|f| f.from == from)
}

/// Whether a list shows a source that fits.
pub(crate) fn listed(skin: &Skin, fits: &dyn Fn(&str) -> bool) -> bool {
    skin.parts.iter().any(|p| matches!(&p.kind, Kind::List { of: Source::Data(n), .. } if fits(files_of(n))))
}

/// Those of files, notifications and copied texts: `"open item"`, `"enter item"`, `"up name"`, `"dismiss item"` and `"dismiss name"`.
pub fn entry_action(rd: &Reader, skin: &Skin, at: usize, a: &Action) {
    let folder = |n: &str| skin.feed(n).is_some_and(|f| matches!(f.from, Origin::Folder { .. }));
    let search = |n: &str| skin.feed(n).is_some_and(|f| matches!(f.from, Origin::Search { .. }));
    let (notices, clips) = (|n: &str| is(skin, n, Origin::Notices), |n: &str| skin.has_clips(n));
    let questions = |n: &str| skin.has_questions(n);
    let pages = |n: &str| matches!(skin.feed(n).map(|f| &f.from), Some(Origin::Web(w)) if w.link.is_some());
    let listed = |fits: &dyn Fn(&str) -> bool| listed(skin, fits);
    match a {
        Action::Up(n) if !folder(n) => {
            let all = skin.feeds.iter().map(|f| f.name.as_str()).filter(|n| folder(n));
            let hint = did_you_mean(n, all);
            rd.report(at, format!("\"up {n}\" needs a source called \"{n}\" with from = \"folder\"{hint}"));
        }
        Action::OpenItem if !listed(&|n| folder(n) || search(n) || notices(n) || questions(n)) => {
            let what = "only works in a list of a source with from = \"folder\", \"search\", \"notifications\" or \"questions\"";
            rd.report(at, format!("\"open item\" {what}"));
        }
        Action::RevealItem | Action::CopyPath | Action::Properties | Action::WindowsMenu
            if !listed(&|n| folder(n) || search(n)) =>
        {
            let what = "only works in a list of a source with from = \"folder\" or \"search\"";
            let word = match a {
                Action::RevealItem => "reveal",
                Action::CopyPath => "copy_path",
                Action::WindowsMenu => "windows_menu",
                _ => "properties",
            };
            rd.report(at, format!("\"{word} item\" {what}"));
        }
        Action::Choose(_)
            if !skin
                .parts
                .iter()
                .any(|p| matches!(&p.kind, Kind::List { choose, .. } if *choose != Choosing::No)) =>
        {
            rd.report(at, "\"choose …\" needs a list with choose = true or \"click\"");
        }
        Action::CopyItem if !listed(&|n| folder(n) || search(n) || clips(n)) => {
            let what = "only works in a list of a source with from = \"folder\", \"search\" or \"clipboard\"";
            rd.report(at, format!("\"copy item\" {what}"));
        }
        Action::VisitItem if !listed(&pages) => {
            let what = "only works in a list of a source with from = \"web\" and link";
            rd.report(at, format!("\"visit item\" {what}"));
        }
        Action::EnterItem if !listed(&folder) => {
            rd.report(at, "\"enter item\" only works in a list of a source with from = \"folder\"");
        }
        Action::DismissItem if !listed(&|n| notices(n) || clips(n) || questions(n)) => {
            let what = "only works in a list of a source with from = \"notifications\", \"questions\" or \"clipboard\"";
            rd.report(at, format!("\"dismiss item\" {what}"));
        }
        Action::DismissAll(n) if !notices(n) && !clips(n) => {
            let all = skin.feeds.iter().map(|f| f.name.as_str()).filter(|n| notices(n) || clips(n));
            let hint = did_you_mean(n, all);
            let from = "from = \"notifications\" or \"clipboard\"";
            rd.report(at, format!("\"dismiss {n}\" needs a source called \"{n}\" with {from}{hint}"));
        }
        _ => {}
    }
}

/// Whether this dismisses notifications, which is a thing to control. Taking out copied texts belongs to showing them.
pub fn dismisses_notices(skin: &Skin, a: &Action) -> bool {
    let notices = |n: &str| is(skin, n, Origin::Notices);
    if let Action::DismissAll(n) = a { notices(n) } else { listed(skin, &notices) }
}

pub fn check(rd: &Reader, src: &str, skin: &Skin, seen: &Seen) {
    for (f, at) in skin.feeds.iter().zip(&seen.feeds) {
        if matches!(f.from, Origin::Notices | Origin::Questions) && !skin.asks.notifications {
            rd.report(*at, "this needs permission: add notifications = true under [permissions]");
        }
        if matches!(f.from, Origin::Clips(_)) && skin.clipboard.is_none() {
            rd.report(*at, "this needs permission: add clipboard = true under [permissions]");
        }
        if let Origin::Items(i) = &f.from {
            crate::items::check(rd, skin, *at, i);
        }
        if let Origin::Web(w) = &f.from {
            read_web::check(rd, *at, skin, w);
        }
        if let Origin::Ping { host, .. } = &f.from {
            read_live::check(rd, *at, skin, host);
        }
        if let Origin::Helper(h) = &f.from {
            crate::helper::check(rd, *at, skin, h);
        }
        if let Origin::Search { folders, .. } = &f.from {
            for folder in folders.iter().filter(|f| !skin.search.contains(f)) {
                let name = written(folder);
                rd.report(*at, format!("this needs permission: add search = [{name}] under [permissions]"));
            }
            folders.iter().for_each(|f| check_folder(rd, skin, *at, f));
            if folders.iter().any(|f| f == COMPUTER) {
                rd.report(
                    *at,
                    "a search in all of \"Computer\" would take too long. Name the folders to look in",
                );
            }
        }
        let Origin::Folder { folder, .. } = &f.from else { continue };
        check_folder(rd, skin, *at, folder);
        if !skin.asks.folders.contains(folder) {
            let name = written(folder);
            rd.report(*at, format!("this needs permission: add folders = [{name}] under [permissions]"));
        }
    }
    let hint = |n: &str| did_you_mean(n, skin.feeds.iter().map(|f| f.name.as_str()));
    let missing = |n: &str| format!("there is no source called \"{n}\". Write it as [data.{n}]{}", hint(n));
    for (p, at) in skin.panels.iter().map(|p| &p.name).zip(&seen.panels) {
        reserved(rd, p, *at);
    }
    for (p, at) in skin.parts.iter().zip(&seen.parts) {
        reserved(rd, &p.name, *at);
        if let Kind::List { of, choose: Choosing::Keys | Choosing::Click, .. } = &p.kind
            && !matches!(of, Source::Data(n) if skin.feed(n).is_none_or(|f| matches!(f.from, Origin::Folder { .. })))
        {
            rd.report(*at, "choose only works in a list of a source with from = \"folder\"");
        }
        if let Kind::List { choose: Choosing::Keys | Choosing::Click, .. } = &p.kind
            && matches!(&p.kind, Kind::List { of: Source::Data(n), .. } if tree_of(n).is_some())
        {
            rd.report(*at, "choose does not work in a tree");
        }
        crate::carry::check(rd, skin, *at, &p.kind);
        crate::long::check(rd, skin, *at, p);
        match &p.kind {
            Kind::List { of: Source::Data(n), .. } if n.contains('/') => {
                let (of, what) = n.split_once('/').unwrap_or((n, ""));
                if !skin.feed(of).is_some_and(|f| matches!(f.from, Origin::Folder { .. })) {
                    let what =
                        format!("\"data.{of}.{what}\" needs a source called \"{of}\" with from = \"folder\"");
                    rd.report(*at, format!("{what}{}", hint(of)));
                }
            }
            Kind::List { of: Source::Data(n), .. } => match skin.feed(n) {
                None => rd.report(*at, missing(n)),
                Some(f) if !f.from.lists() => {
                    let why = match &f.from {
                        Origin::Counter { join: Some(_), .. } => {
                            "join makes one number of it. Leave join out for a list"
                        }
                        Origin::Ping { .. } => "it is one number",
                        Origin::Web(_) | Origin::Helper(_) => "it needs rows and row for that",
                        _ => "it is one number. A list needs a * in the counter",
                    };
                    rd.report(*at, format!("\"data.{n}\" is no list: {why}"));
                }
                _ => {}
            },
            Kind::Image { of: Some(n), files: false } if !picture(skin, n) => {
                let what = "such as \"data.song.cover\" of a source with from = \"media\"";
                rd.report(
                    *at,
                    format!("of must be a picture, {what}, or a name in pictures of one from the web"),
                );
            }
            _ => {}
        }
    }
    for n in skin.names() {
        let Name::Data(source, field) = n else { continue };
        let at = src.find(&format!("data.{source}.{field}")).unwrap_or(0);
        let Some(f) = skin.feed(source) else {
            rd.report(at, missing(source));
            continue;
        };
        let known = || f.from.values().into_iter().chain(STATES);
        if known().any(|k| k == field) {
            continue;
        }
        if matches!(f.from, Origin::Counter { .. }) && field == "value" {
            let how = "is a list. Add join = \"sum\", \"max\" or \"average\" for one number";
            rd.report(at, format!("\"data.{source}\" {how}"));
            continue;
        }
        let near = did_you_mean(field, known());
        let help = match near.is_empty() {
            true => format!(". It has {}", known().collect::<Vec<_>>().join(", ")),
            false => near,
        };
        rd.report(at, format!("\"data.{source}\" has no \"{field}\"{help}"));
    }
}

fn reserved(rd: &Reader, name: &str, at: usize) {
    match name {
        "data" => rd.report(at, "\"data\" stands for the sources of a skin. Use another name for this"),
        "ask" => rd.report(at, "\"ask\" stands for what the person fills in. Use another name for this"),
        _ => {}
    }
}

/// Whether this value is a picture. Any source of the skin can be the one of an entry.
fn picture(skin: &Skin, n: &Name) -> bool {
    match n {
        // That there is no such source is told once, for the name.
        Name::Data(s, f) => skin.feed(s).is_none_or(|s| s.from.pictures().contains(&&f[..])),
        Name::Item(f) => skin.feeds.iter().any(|s| s.from.pictures().contains(&&f[..])),
        _ => false,
    }
}

#[cfg(test)]
mod tests {
    use super::{counter, folder_name};

    #[test]
    fn a_folder_says_plainly_which_one_it_is() {
        for good in
            ["Desktop", "Videos", r"C:\", r"d:\Photos", r"E:\Größe\a b\.git", r"C:\Program Files (x86)"]
        {
            assert_eq!(folder_name(good), Ok(()), "{good}");
        }
        for bad in [
            "",
            "desktop",
            "Photos",
            r"..\Photos",
            r"\\server\photos",
            r"\\?\C:\a",
            "C:",
            "C:a",
            "C:/a",
            r"C:\a\",
            r"C:\a\..\b",
            r"C:\a\.\b",
            r"C:\a\\b",
            r"C:\a:b",
            r"C:\a.",
            r"C:\%USERPROFILE%\..",
            "C:\\a\u{202e}b",
            "{ask.place}",
            &format!(r"C:\{}", "a".repeat(200)),
        ] {
            assert!(folder_name(bad).is_err(), "{bad}");
        }
        assert!(folder_name("Desktp").unwrap_err().contains("Did you mean \"Desktop\""));
    }

    #[test]
    fn counters_are_written_as_windows_wants_them() {
        for good in [
            r"\GPU Engine(*engtype_3D)\Utilization Percentage",
            r"\Memory\Available MBytes",
            r"\Processor(_Total)\% Processor Time",
            r"\Paging File(\??\C:\pagefile.sys)\% Usage",
            r"\System\Things (total)",
        ] {
            assert_eq!(counter(good), Ok(()), "{good}");
        }
        for (bad, why) in [
            ("", "begins with"),
            ("Memory", "begins with"),
            (r"\\server\Memory\Available MBytes", "only this computer"),
            (r"\Memory", "missing"),
            (r"\Memory\", "missing"),
            (r"\\Available", "only this computer"),
            (r"\GPU Engine()\Usage", "after the ("),
            (r"\GPU Engine(*", "after the ("),
            (r"\*\Usage", "between"),
            (r"\Memory\*", "between"),
            ("\\Memory\\a\tb", "missing"),
        ] {
            let e = counter(bad).unwrap_err();
            assert!(e.contains(why), "{bad}: {e}");
        }
    }
}
