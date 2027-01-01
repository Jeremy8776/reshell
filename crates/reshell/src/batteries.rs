//! How full the batteries of mice, headsets and so on are, as a skin sees it.
use crate::files::Seen;
use reshell_skin::{MOST_ENTRIES, Record, Val};
use reshell_sources::{Battery, Powered};

fn kind(k: Powered) -> &'static str {
    match k {
        Powered::Mouse => "mouse",
        Powered::Keyboard => "keyboard",
        Powered::Headphones => "headphones",
        Powered::Controller => "controller",
        Powered::Other => "other",
    }
}

/// What the source says about the emptiest one, and each entry about its own.
fn short(b: &Battery) -> Record {
    let of = |f: &dyn Fn(f64) -> f64| b.percent.map_or(Val::Nothing, |p| Val::Num(f(p.into())));
    Record::from([
        ("name".into(), Val::Text(b.name.clone())),
        ("kind".into(), Val::Text(kind(b.kind).into())),
        ("level".into(), of(&|p| p / 100.0)),
        ("percent".into(), of(&|p| p)),
        ("charging".into(), Val::Flag(b.charging)),
        ("low".into(), Val::Flag(b.low())),
    ])
}

/// `all` has the emptiest one first. The way to a device stays here but for what tells its entry apart, which only scripts see.
pub fn from_batteries(all: &[Battery]) -> Seen {
    let entry = |(i, b): (usize, &Battery)| {
        let mut r = short(b);
        // Two can have the same name.
        let same = all[..i].iter().filter(|o| o.name == b.name).count();
        r.extend([
            ("id".into(), Val::Text(format!("{} {same}", b.name))),
            ("rough".into(), Val::Flag(b.rough)),
            ("away".into(), Val::Flag(b.away)),
        ]);
        r
    };
    // One that has not said its level is no reason to worry, and it comes last. `low` is about any of them.
    let mut values = all.first().map(short).unwrap_or_default();
    if let Some(b) = all.iter().find(|b| b.low()) {
        values = short(b);
    }
    values.insert("count".into(), Val::Num(all.len() as f64));
    (values, all.iter().enumerate().take(MOST_ENTRIES).map(entry).collect(), vec![])
}

#[cfg(test)]
mod tests {
    use super::*;

    fn battery(name: &str, percent: Option<u8>, charging: bool) -> Battery {
        let (rough, away) = (false, false);
        Battery {
            id: "046D:C53A/1".into(),
            name: name.into(),
            kind: Powered::Mouse,
            percent,
            rough,
            charging,
            away,
        }
    }

    #[test]
    fn the_source_speaks_of_the_one_that_needs_the_cable() {
        // The emptiest one hangs on it already.
        let all = [battery("A", Some(4), true), battery("B", Some(9), false), battery("B", None, true)];
        let (values, list, cards) = from_batteries(&all);
        assert_eq!(values["name"], Val::Text("B".into()));
        assert_eq!((&values["low"], &values["level"]), (&Val::Flag(true), &Val::Num(0.09)));
        assert_eq!(values["count"], Val::Num(3.0));
        let ids: Vec<_> = list.iter().map(|r| r["id"].clone()).collect();
        assert_eq!(ids, ["A 0", "B 0", "B 1"].map(|t| Val::Text(t.into())));
        assert_eq!(list[2]["percent"], Val::Nothing);
        assert!(cards.is_empty());
        assert!(!list.iter().flat_map(|r| r.values()).any(|v| format!("{v:?}").contains("046D")));
    }

    #[test]
    fn without_any_there_is_only_their_number() {
        let (values, list, _) = from_batteries(&[]);
        assert_eq!(values, Record::from([("count".into(), Val::Num(0.0))]));
        assert!(list.is_empty());
    }
}
