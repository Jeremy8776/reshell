//! What an entry in a JSON file of one's own may have. Whoever reads the JSON hands the values over one by one.
use crate::book::{Book, Entry, When};
use crate::day::minute;
use crate::item::{LONGEST_TEXT, LONGEST_TITLE, cut, mark};
use crate::{Day, Item, Kind, MOST};

/// The names, in the order in which [`read`] gets the values.
pub const FIELDS: [&str; 10] =
    ["id", "kind", "title", "text", "place", "day", "last", "time", "until", "done"];

/// One value of an entry.
#[derive(Clone, Debug, Default, PartialEq)]
pub enum Given {
    #[default]
    Nothing,
    Text(String),
    Flag(bool),
    /// Something else, such as a number where a text belongs.
    Other,
}

/// Each entry has as many values as there are [`FIELDS`]. One that makes no sense is left out, and the book says why.
pub fn read(all: impl Iterator<Item = Vec<Given>>) -> Book {
    let mut out = Book::default();
    let mut used = std::collections::BTreeSet::new();
    for (i, given) in all.enumerate() {
        if out.entries.len() == MOST {
            out.leave_out(format!("there are more than {MOST}"));
            break;
        }
        match item(&given) {
            Ok((mut item, own)) => {
                // Without an id of its own, one that changes is another one.
                item.id = match &own {
                    Some(id) => mark(&["id", id]),
                    None => mark(&["of", &item.title, &item.text, &format!("{:?}{:?}", item.day, item.time)]),
                };
                if !used.insert(item.id.clone()) {
                    item.id = mark(&[&item.id, &i.to_string()]);
                    used.insert(item.id.clone());
                }
                out.entries.push(entry(item));
            }
            Err(why) => out.leave_out(format!("entry {}: {why}", i + 1)),
        }
    }
    out
}

/// One entry without an `id`, and the one that it was given. Or what is wrong with it.
pub fn item(given: &[Given]) -> Result<(Item, Option<String>), String> {
    let get =
        |n: &str| FIELDS.iter().position(|f| *f == n).and_then(|i| given.get(i)).unwrap_or(&Given::Nothing);
    let text = |n: &str| match get(n) {
        Given::Text(t) => Ok(Some(t.trim()).filter(|t| !t.is_empty())),
        Given::Nothing => Ok(None),
        _ => Err(format!("{n} has to be a text in \"quotes\"")),
    };
    let day = |n: &str| match text(n)? {
        None => Ok(None),
        Some(t) => Day::parse(t).map(Some).ok_or(format!("{n} is a day written as \"2027-01-03\"")),
    };
    let time = |n: &str| match text(n)? {
        None => Ok(None),
        Some(t) => minute(t).map(Some).ok_or(format!("{n} is a time written as \"14:30\"")),
    };
    let kind = match text("kind")? {
        None => return Err("kind is missing. It is \"event\", \"task\" or \"note\"".into()),
        Some(k) => Kind::parse(k).ok_or("kind is \"event\", \"task\" or \"note\"")?,
    };
    let title = cut(text("title")?.unwrap_or_default(), LONGEST_TITLE);
    if title.is_empty() {
        return Err("title is missing".into());
    }
    let (first, last) = (day("day")?, day("last")?);
    if first.is_none() && (kind == Kind::Event || last.is_some() || time("time")?.is_some()) {
        return Err("day is missing".into());
    }
    let last = last.or(first);
    if last < first {
        return Err("last is before day".into());
    }
    let done = match get("done") {
        Given::Nothing => false,
        Given::Flag(f) => *f,
        _ => return Err("done is true or false".into()),
    };
    let item = Item {
        id: String::new(),
        kind,
        title,
        text: cut(text("text")?.unwrap_or_default(), LONGEST_TEXT),
        place: cut(text("place")?.unwrap_or_default(), LONGEST_TITLE),
        day: first,
        last,
        time: time("time")?,
        until: time("until")?,
        done,
    };
    Ok((item, text("id")?.map(String::from)))
}

/// Something that is there once, as it is.
pub fn entry(item: Item) -> Entry {
    let when = item.day.map(|d| When::here(d, item.time));
    Entry {
        days: item.last.zip(item.day).map_or(0, |(l, f)| l.0 - f.0),
        minutes: None,
        when,
        item,
        ..Entry::none()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn given(all: &[(&str, &str)]) -> Vec<Given> {
        let one = |f: &&str| match all.iter().find(|a| a.0 == *f) {
            None => Given::Nothing,
            Some((_, "true")) => Given::Flag(true),
            Some((_, "7")) => Given::Other,
            Some((_, t)) => Given::Text(t.to_string()),
        };
        FIELDS.iter().map(one).collect()
    }

    #[test]
    fn entries_of_ones_own_are_read_and_bad_ones_say_why() {
        let good = [
            given(&[("kind", "task"), ("title", " Buy paint "), ("done", "true")]),
            given(&[
                ("id", "a"),
                ("kind", "event"),
                ("title", "Fair"),
                ("day", "2027-01-03"),
                ("last", "2027-01-05"),
            ]),
            given(&[
                ("id", "a"),
                ("kind", "event"),
                ("title", "Fair"),
                ("day", "2027-01-03"),
                ("time", "14:30"),
            ]),
        ];
        let b = read(good.into_iter());
        assert_eq!((b.entries.len(), b.left, b.why.as_deref()), (3, 0, None));
        assert_eq!(
            (&b.entries[0].item.title[..], b.entries[0].item.done, b.entries[1].days),
            ("Buy paint", true, 2)
        );
        assert_ne!(b.entries[1].item.id, b.entries[2].item.id, "two with one id are still two");

        for (bad, why) in [
            (vec![], "kind is missing"),
            (vec![("kind", "party"), ("title", "x")], "kind is \"event\""),
            (vec![("kind", "task")], "title is missing"),
            (vec![("kind", "event"), ("title", "x")], "day is missing"),
            (vec![("kind", "task"), ("title", "x"), ("time", "10:00")], "day is missing"),
            (vec![("kind", "task"), ("title", "x"), ("day", "3 Jan")], "day is a day written as"),
            (vec![("kind", "task"), ("title", "x"), ("day", "7")], "day has to be a text"),
            (vec![("kind", "task"), ("title", "x"), ("done", "yes")], "done is true or false"),
            (
                vec![("kind", "event"), ("title", "x"), ("day", "2027-01-03"), ("last", "2027-01-02")],
                "last is before",
            ),
            (
                vec![("kind", "event"), ("title", "x"), ("day", "2027-01-03"), ("time", "25:00")],
                "time is a time",
            ),
        ] {
            let b = read([given(&bad)].into_iter());
            assert!(b.entries.is_empty() && b.left == 1, "{bad:?}");
            let said = b.why.unwrap();
            assert!(said.starts_with("entry 1: ") && said.contains(why), "{said}");
        }
    }
}
