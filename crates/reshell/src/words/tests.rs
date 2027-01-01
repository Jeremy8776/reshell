//! German has every text of the panel, and nothing else. The texts are found in the source itself: in the files of the panel, in
//! `say!`, and for sentences of other parts in the files that make them. So nobody has to keep a list, and none of these tests
//! depends on the language of the PC.
use super::file::{Entries, Read};
use super::matching::{fill, places};
use super::{Language, OURS, skin, sources, speak};
use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

/// For as long as it is there, this thread speaks German. All others speak English.
pub struct German;
impl German {
    pub fn new() -> German {
        speak(ours().language());
        German
    }
}
impl Drop for German {
    fn drop(&mut self) {
        speak(Language::default());
    }
}

fn ours() -> Read {
    Read::of(OURS[0].1)
}

fn keys(all: &Entries, part: &str) -> BTreeSet<String> {
    all[part].keys().cloned().collect()
}

/// A place in the project.
fn root(at: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..").join(at)
}

/// Something to translate: it has a letter outside of its places.
fn has_words(text: &str) -> bool {
    let empty: Vec<_> = places(text).unwrap_or_default().into_iter().map(|p| (p, String::new())).collect();
    fill(text, &empty).chars().any(char::is_alphabetic)
}

/// Nothing is missing, and nothing is there that nobody looks up.
fn same(wanted: BTreeSet<String>, has: BTreeSet<String>) {
    let list =
        |a: &BTreeSet<String>, b: &BTreeSet<String>| a.difference(b).cloned().collect::<Vec<_>>().join("\n");
    let (lacks, odd) = (list(&wanted, &has), list(&has, &wanted));
    assert!(lacks.is_empty() && odd.is_empty(), "German lacks:\n{lacks}\n\nNothing uses:\n{odd}");
}

#[test]
fn every_german_text_has_the_places_of_the_english() {
    let de = ours();
    assert_eq!((de.name.as_str(), de.decimal.as_deref()), ("Deutsch", Some(",")));
    assert!(de.wrong.is_empty(), "{}", de.wrong.join("\n"));
    let parts: Vec<&str> = de.entries.keys().map(String::as_str).collect();
    assert_eq!(parts, ["editor", "keys", "sentences", "texts"]);
    for (english, text) in de.entries.values().flatten() {
        let ends = |t: &str| (t.starts_with(' '), t.ends_with(' '));
        assert_eq!(ends(english), ends(text), "a space at an end counts: {english}");
        assert!(!text.contains(['\u{2013}', '\u{2014}']), "{text}");
    }
}

#[test]
fn german_has_every_text_of_the_panel_and_no_other() {
    let mut wanted: BTreeSet<String> = skin::texts(crate::own::SKIN).into_iter().map(|t| t.1).collect();
    assert!(wanted.len() > 250, "{}", wanted.len());
    let said = sources::files("crates/reshell/src")
        .into_iter()
        .flat_map(|f| sources::literals(&f))
        .filter(|l| l.said);
    // The other side of the macro itself has no text of the panel.
    wanted.extend(said.map(|l| l.text));
    assert!(wanted.len() > 600, "{}", wanted.len());
    same(wanted.into_iter().filter(|t| has_words(t)).collect(), keys(&ours().entries, "texts"));
}

/// The texts of `say!` are looked up as they are, so a text that is said twice is one text. Nothing may go around that.
#[test]
fn nothing_looks_a_text_up_that_the_tests_cannot_see() {
    for f in sources::files("crates/reshell/src") {
        if f.components().any(|c| c.as_os_str() == "words") {
            continue;
        }
        let code = std::fs::read_to_string(&f).unwrap();
        assert!(!code.contains("words::said(") && !code.contains("say!(concat!"), "{}", f.display());
    }
}

/// The names of settings, colours and topics stand in the crate that reads skins, and all of them begin with a large letter there.
/// What kind a part is has a small one, and the skins that come with Reshell have every kind.
#[test]
fn german_has_every_word_of_the_editor_and_no_other() {
    use reshell_skin::{knobs, words};
    let of = |name: &str| {
        sources::literals(&root(&format!("crates/skin/src/{name}.rs"))).into_iter().map(|l| l.text)
    };
    let all: BTreeSet<String> = ["knobs", "topics", "words"].into_iter().flat_map(of).collect();
    let named = |t: &&String| t.starts_with(char::is_uppercase) && !t.contains('{') && *t != "Panel";
    let mut wanted: BTreeSet<String> = all.iter().filter(named).cloned().collect();
    // The sides behind the name of a setting.
    let sides = ["top", "bottom", "above", "right", "below", "left", "above, below", "left, right"];
    assert!(sides.iter().all(|s| all.contains(*s)));
    wanted.extend(sides.map(String::from));
    let mut next = vec![root("skins")];
    while let Some(at) = next.pop() {
        if at.is_dir() {
            next.extend(std::fs::read_dir(at).unwrap().map(|f| f.unwrap().path()));
        } else if at.ends_with("skin.toml") {
            let src = std::fs::read_to_string(at).unwrap();
            wanted.extend(knobs::things(&src).iter().map(|t| words::kind(&t.kind)));
        }
    }
    same(wanted, keys(&ours().entries, "editor"));
    let _german = German::new();
    assert_eq!(super::label("Space inside, left, right"), "Innenabstand, links, rechts");
    assert_eq!(
        (super::label("Highest, then it scrolls"), super::label("x, left")),
        ("Höchstens, dann Bildlauf".into(), "x, left".into())
    );
}

#[test]
fn german_has_every_key_that_has_a_name() {
    use crate::combo::NAMES;
    let wanted = NAMES.iter().copied().chain(["Win", "Ctrl", "Alt", "Shift"]).map(String::from).collect();
    same(wanted, keys(&ours().entries, "keys"));
    let _german = German::new();
    assert_eq!(
        (super::keys("Ctrl + Page Up"), super::keys("Win + F5")),
        ("Strg + Bild auf".into(), "Win + F5".into())
    );
}

/// A sentence as both its maker and a language can write it: places without names, and no full stop at the end.
fn plain(text: &str) -> String {
    let text = text.replace("{PROXY_SETTING}", reshell_sources::PROXY_SETTING).replace(['\n', '\r'], " ");
    let (mut out, mut rest) = (String::new(), &text[..]);
    while let Some((before, more)) = rest.split_once('{') {
        out = out + before + "{}";
        rest = more.split_once('}').map_or("", |m| m.1);
    }
    out += rest;
    let out = out.replace("{}/{}", "{}").split_whitespace().collect::<Vec<_>>().join(" ");
    out.strip_suffix('.').unwrap_or(&out).into()
}

/// Every text in the code of these folders that can be a sentence, as a whole and one sentence at a time.
fn sentences(folders: &[&str]) -> BTreeSet<String> {
    let mut out = BTreeSet::new();
    for l in folders.iter().flat_map(|f| sources::files(f)).flat_map(|f| sources::literals(&f)) {
        let whole = plain(&l.text);
        out.extend(whole.split(". ").map(plain));
        // `books.rs` says it like this of a file.
        out.insert(whole.replace("The answer ", "The file "));
        out.insert(whole);
    }
    // And what Reshell says about the services that come with it.
    for f in std::fs::read_dir(root("crates/service/services")).unwrap().map(|f| f.unwrap().path()) {
        let text = std::fs::read_to_string(f).unwrap();
        let value = |l: &str| Some(plain(&l.split_once(" = \"")?.1.strip_suffix('"')?.replace("\\\"", "\"")));
        out.extend(text.lines().filter_map(value));
    }
    out
}

/// Somebody who changes a sentence finds out here that German does not know it any more.
#[test]
fn every_sentence_that_german_knows_is_said_somewhere() {
    let said = sentences(&["crates"]);
    // Some are put together from two texts, each long enough to tell what is meant.
    let long: Vec<&String> = said.iter().filter(|s| s.len() > 15).collect();
    let joined = |k: &str| long.iter().any(|s| k.starts_with(&s[..]) || k.ends_with(&s[..]));
    let odd: Vec<_> = keys(&ours().entries, "sentences")
        .into_iter()
        .filter(|k| !said.contains(&plain(k)) && !joined(&plain(k)))
        .collect();
    assert!(odd.is_empty(), "Nothing says:\n{}", odd.join("\n"));
}

/// Where sentences come from that the panel shows.
const SAY: [&str; 26] = [
    "crates/skin/src/control.rs",
    "crates/reshell/src/permit/wish.rs",
    "crates/reshell/src/combo.rs",
    "crates/reshell/src/shortcut.rs",
    "crates/reshell/src/layouts.rs",
    "crates/reshell/src/also",
    "crates/reshell/src/own/also_page.rs",
    "crates/reshell/src/base/find.rs",
    "crates/reshell/src/base/plan.rs",
    "crates/reshell/src/base/record.rs",
    "crates/reshell/src/items",
    "crates/reshell/src/own/save.rs",
    "crates/reshell/src/own/edits.rs",
    "crates/reshell/src/package/install.rs",
    "crates/reshell/src/package/make.rs",
    "crates/reshell/src/package/rules.rs",
    "crates/reshell/src/theme_wall",
    "crates/service/src/sign.rs",
    "crates/sources/src/books.rs",
    "crates/sources/src/feed",
    "crates/sources/src/fetch.rs",
    "crates/sources/src/helper/mod.rs",
    "crates/sources/src/ping.rs",
    "crates/sources/src/proxy.rs",
    "crates/sources/src/signing",
    "crates/sources/src/wire.rs",
];

/// What in these files the panel never shows, or shows as it is: names of threads, what is printed, questions, names for mistakes
/// in the code, and what is written about a file that somebody makes by hand.
const STAYS: [&str; 36] = [
    "battery saver",
    "best power efficiency",
    "better performance",
    "best performance",
    "game mode",
    "mixed reality",
    "{} and {last}",
    "A skin without a name",
    "Page Up",
    "Page Down",
    "Num {}",
    "there is no key \"{last}\"",
    "\"{p}\" is none of win, ctrl, alt and shift",
    "Another skin",
    "{name} base",
    "A skin cannot be its own base.",
    "Only a skin that comes with Reshell, or one in a pack, can be a base. Nobody expects that a change to one of their own skins \
     is a new version for another.",
    "Reshell keeps at most {MOST} tasks and notes. Remove some first.",
    "{} does not follow {}: {e}",
    "a client",
    "a key",
    "a file",
    "The file",
    "an account at {}",
    "news of {}",
    "Bearer {key}",
    "one ping",
    "web proxy",
    "web name",
    "sign in",
    "give back",
    // The page in the browser after a sign-in.
    "There is nothing here",
    "Reshell is connected to {}",
    "You can close this page and go back to Reshell.",
    "200 OK",
    "404 Not Found",
];

#[test]
fn german_knows_what_other_parts_say_in_the_panel() {
    let language = ours().language();
    let known: Vec<String> = keys(&ours().entries, "sentences").iter().map(|k| plain(k)).collect();
    let mut lacks = vec![];
    for l in SAY.iter().flat_map(|f| sources::files(f)).flat_map(|f| sources::literals(&f)) {
        // What is written into a file or sent has a line of its own, and one word is no sentence.
        let sent = l.text.contains(['\n', '=', '#', '\r', '<']);
        let text = plain(&l.text.replace("{see}", "")).replace("{}", "X");
        let text = text.trim_matches([' ', '.', ',']);
        if l.said || sent || !text.contains(' ') || !has_words(&l.text) || STAYS.contains(&&l.text[..]) {
            continue;
        }
        // Or it is a piece of a longer one.
        let bare = text.trim_start_matches(['X', ',', ' ']);
        let piece = || {
            known
                .iter()
                .any(|k| *k == plain(&l.text) || bare.len() > 8 && k.replace("{}", "X").contains(bare))
        };
        if language.sentence(text, 0) == text && !piece() {
            lacks.push(l.text);
        }
    }
    assert!(lacks.is_empty(), "German lacks:\n{}", lacks.join("\n"));
}

/// Of two that fit a sentence, the right one has to win.
#[test]
fn no_german_sentence_stands_in_the_way_of_another() {
    let de = ours();
    let language = Read::of(OURS[0].1).language();
    for (english, german) in &de.entries["sentences"] {
        let names = places(english).unwrap();
        let values: Vec<_> = names.iter().enumerate().map(|(i, n)| (*n, format!("X{i}"))).collect();
        assert_eq!(language.sentence(&fill(english, &values), 0), fill(german, &values), "{english}");
    }
}

#[test]
fn sentences_with_others_inside_come_out_whole() {
    let _german = German::new();
    let of = super::of;
    assert_eq!(
        of(
            "see the names of the files in your folder Desktop and in all folders inside it, and open those you click"
        ),
        "die Namen der Dateien in Ihrem Ordner Desktop und in allen Ordnern darin sehen und die öffnen, auf die Sie klicken"
    );
    assert_eq!(
        of(
            "Of yours it sends only what you fill in as \"Your town\". It also sees what you copy and the names of your files. \
            Reshell puts none of that into what it sends, but allow it only if you know where this skin comes from."
        ),
        "Von Ihnen sendet er nur, was Sie hier ausfüllen: \"Your town\". Er sieht auch was Sie kopieren und die Namen Ihrer \
         Dateien. Reshell nimmt nichts davon in das auf, was er sendet, aber erlauben Sie es nur, wenn Sie wissen, woher dieser \
         Skin kommt."
    );
    assert_eq!(
        of("Trips was not ticked at the sign-in. Jobs: api.example.org does not answer"),
        "Bei der Anmeldung fehlte das Häkchen für Trips. Jobs: api.example.org antwortet nicht"
    );
    assert_eq!(
        of("This package cannot be used: there is no skin in it"),
        "Dieses Paket ist nicht verwendbar: Darin ist kein Skin"
    );
    assert_eq!(
        of("add, change and remove tasks and notes in Reshell when you click"),
        "in Reshell hinzufügen, ändern und entfernen, wenn Sie klicken: Aufgaben und Notizen"
    );
}

/// The files of the panel in German make the same skin, but for what a person reads.
#[test]
fn the_panel_in_german_has_the_same_parts() {
    let names = || {
        let s = reshell_skin::parse_own(&skin::whole(crate::own::SKIN)).unwrap();
        (s.parts.iter().map(|p| p.name.clone()).collect::<Vec<_>>(), s.panels.len())
    };
    let english = names();
    let _german = German::new();
    assert!(skin::whole(crate::own::SKIN).contains("Startseite"));
    assert_eq!(names(), english);
}
