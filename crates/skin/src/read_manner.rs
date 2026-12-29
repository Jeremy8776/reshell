//! Reads how a folder is shown: `sort`, `hidden`, `find`, `deep`, `filter` and `group` of a source with `from = "folder"`.
use crate::folder_view::{FILTERS, FileSort, Manner, SortBy, Whether, Words};
use crate::reader::{Section, did_you_mean};
use crate::value::Name;

pub(crate) fn read(s: &Section) -> Manner {
    let find = s.has("find").then(|| find(s)).flatten();
    if !s.has("find") && s.has("deep") {
        s.rd.report(s.at, "deep needs the text that has the letters, such as find = \"my.find\"");
    }
    Manner {
        sort: order(s, "sort").unwrap_or(SortBy::Is(FileSort::Name)),
        hidden: whether(s, "hidden"),
        find,
        deep: whether(s, "deep"),
        filter: words(s),
        group: order(s, "group"),
        // Known when the lists have been read.
        tree: false,
    }
}

/// The value of the skin that is named here.
fn own(s: &Section, key: &'static str) -> Option<String> {
    match s.get(key).and_then(|v| v.get_ref().as_str()).map(Name::parse) {
        Some(Ok(Name::My(n))) => Some(n),
        _ => None,
    }
}

/// One of the orders, or a text of the skin that names one.
fn order(s: &Section, key: &'static str) -> Option<SortBy> {
    own(s, key).map(SortBy::Own).or_else(|| s.choice(key, &FileSort::ALL).map(SortBy::Is))
}

/// `true`, `false`, or a value of the skin that says so.
fn whether(s: &Section, key: &'static str) -> Whether {
    own(s, key).map_or_else(|| Whether::Is(s.flag(key).unwrap_or(false)), Whether::Own)
}

/// The text of the skin that has the letters.
pub(crate) fn find(s: &Section) -> Option<String> {
    let (text, at) = s.text("find")?;
    let Ok(Name::My(n)) = Name::parse(text) else {
        let what = "find must be a text of your own, such as \"my.search\"";
        s.rd.report(at, format!("{what}, not \"{text}\""));
        return None;
    };
    Some(n)
}

/// A list of them, or a text of the skin that has them with spaces between.
fn words(s: &Section) -> Words {
    if let Some(n) = own(s, "filter") {
        return Words::Own(n);
    }
    let all = s.texts("filter").unwrap_or_default();
    for (w, at) in all.iter().filter(|w| !FILTERS.contains(&w.0)) {
        let hint = did_you_mean(w, FILTERS.into_iter());
        s.rd.report(*at, format!("there is no filter \"{w}\"{hint}. It can be {}", FILTERS.join(", ")));
    }
    Words::Are(all.into_iter().map(|w| w.0.to_string()).collect())
}
