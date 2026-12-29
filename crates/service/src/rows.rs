//! Makes an entry out of a row in an answer.
use crate::{Path, Read, Take};
use reshell_items::{
    Day, Entry, Given, Item, Kind, LONGEST_TEXT, LONGEST_TITLE, Time, cut, mark, moment, timed,
};

/// What stands in a row, in the order of [`Take::paths`].
pub type Row = Vec<Given>;

const NAMES: usize = 10;

impl Take {
    /// What to take from each row, always as many. An empty one is not wanted.
    pub fn paths(&self) -> [Path; NAMES] {
        let maybe = |p: &Option<Path>| p.clone().unwrap_or_default();
        [
            self.id.clone(),
            self.title.clone(),
            maybe(&self.text),
            maybe(&self.place),
            maybe(&self.day),
            maybe(&self.last),
            maybe(&self.before),
            maybe(&self.start),
            maybe(&self.end),
            maybe(&self.done),
        ]
    }
}

/// `list`: where it was, because two lists can have entries with one name. The message has nothing of the row in it.
pub fn entry(read: &Read, list: &str, row: &[Given]) -> Result<Entry, String> {
    let text = |i: usize| match row.get(i) {
        Some(Given::Text(t)) => Some(t.trim()).filter(|t| !t.is_empty()),
        _ => None,
    };
    let Some(id) = text(0) else { return Err("it has no id".into()) };
    // The time after the day means nothing here, and must not make another day of it.
    let day = |i: usize, what: &str| match text(i) {
        None => Ok(None),
        Some(t) => t.get(..10).and_then(Day::parse).map(Some).ok_or(format!("its {what} is no day")),
    };
    let at = |i: usize, what: &str| match text(i) {
        None => Ok(None),
        Some(t) => moment(t).map(Some).ok_or(format!("its {what} is no time")),
    };
    let time = match (at(7, "start")?, day(4, "day")?) {
        (Some(start), _) => Time::Moments(start, at(8, "end")?),
        (None, Some(first)) => {
            let last = day(5, "last day")?.or(day(6, "last day")?.map(|d| d.plus(-1)));
            Time::Days(first, last.unwrap_or(first).max(first))
        }
        (None, None) if read.kind == Kind::Event => return Err("it has no day".into()),
        (None, None) => Time::Never,
    };
    let done = match (row.get(9), &read.take.done_is) {
        (Some(Given::Flag(f)), None) => *f,
        (Some(Given::Text(t)), Some(yes)) => t == yes,
        _ => false,
    };
    let title = cut(text(1).unwrap_or("No title"), LONGEST_TITLE);
    let item = Item {
        id: mark(&["service", list, id]),
        kind: read.kind,
        title,
        text: cut(text(2).unwrap_or_default(), LONGEST_TEXT),
        place: cut(text(3).unwrap_or_default(), LONGEST_TITLE),
        day: None,
        last: None,
        time: None,
        until: None,
        done,
    };
    Ok(timed(item, time))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{OURS, Service};

    fn row(all: &[(usize, &str)]) -> Row {
        let mut out = vec![Given::Nothing; NAMES];
        all.iter().for_each(|(i, t)| out[*i] = Given::Text(t.to_string()));
        out
    }

    #[test]
    fn rows_of_google_become_entries() {
        let s = Service::parse("google", OURS[0].1).unwrap();
        let (calendar, tasks) = (&s.reads[0], &s.reads[1]);
        let e = entry(calendar, "me", &row(&[(0, "a"), (1, "Fair"), (4, "2027-01-03"), (6, "2027-01-05")]));
        let e = e.unwrap();
        assert_eq!((&e.item.title[..], e.days, e.when.unwrap().minute), ("Fair", 1, None));
        let timed = [(0, "a"), (7, "2027-01-03T10:00:00+01:00"), (8, "2027-01-03T11:30:00+01:00")];
        let e = entry(calendar, "other", &row(&timed)).unwrap();
        assert_eq!((&e.item.title[..], e.minutes), ("No title", Some(90)));
        assert_ne!(e.item.id, entry(calendar, "me", &row(&timed)).unwrap().item.id);

        let e = entry(tasks, "l", &row(&[(0, "t"), (1, "Paint"), (4, "2027-01-03T00:00:00.000Z")])).unwrap();
        assert_eq!(e.when.unwrap().day.to_string(), "2027-01-03");
        assert_eq!(entry(tasks, "l", &row(&[(0, "t"), (1, "Paint")])).unwrap().when, None);

        for (bad, why) in [
            (vec![(1, "secret")], "no id"),
            (vec![(0, "a"), (1, "secret")], "no day"),
            (vec![(0, "a"), (4, "secret")], "is no day"),
            (vec![(0, "a"), (7, "secret")], "is no time"),
        ] {
            let e = entry(calendar, "me", &row(&bad)).unwrap_err();
            assert!(e.contains(why) && !e.contains("secret"), "{e}");
        }
    }

    #[test]
    fn done_is_a_flag_or_a_word() {
        let mut read = Service::parse("google", OURS[0].1).unwrap().reads.remove(1);
        let mut r = row(&[(0, "t"), (1, "Paint"), (9, "completed")]);
        assert!(!entry(&read, "", &r).unwrap().item.done);
        read.take.done_is = Some("completed".into());
        assert!(entry(&read, "", &r).unwrap().item.done);
        (r[9], read.take.done_is) = (Given::Flag(true), None);
        assert!(entry(&read, "", &r).unwrap().item.done);
    }
}
