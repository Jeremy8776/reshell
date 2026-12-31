//! `sample.json` beside a skin: what its web sources and helpers say in a picture, and what is filled in there. It has the answers as
//! the servers send them, so a picture also shows whether the paths in the skin are right.
//!
//! Invariant: nothing here reads what the person has filled in, and nothing goes online.
use super::made_up;
use crate::web::{cut, records, value};
use reshell_skin::{Answer, Fed, Origin, Record, Skin, Val, keep};
use reshell_sources::{Cut, Fact, Found};
use std::path::Path;
use std::rc::Rc;

pub const NAME: &str = "sample.json";
const MOST_BYTES: u64 = 256 * 1024;

pub struct Given {
    pub ask: Record,
    pub fed: Fed,
}

/// With a note for each source that says nothing. A skin without web sources and questions needs no such file.
pub fn read(skin: &Skin, folder: &Path) -> Result<(Given, Vec<String>), String> {
    let file = folder.join(NAME);
    let bytes = match std::fs::metadata(&file) {
        Err(_) => None,
        Ok(m) if m.len() > MOST_BYTES => {
            return Err(format!("{} is larger than {} KiB", file.display(), MOST_BYTES / 1024));
        }
        Ok(_) => Some(std::fs::read(&file).map_err(|e| format!("{} cannot be read: {e}", file.display()))?),
    };
    given(skin, bytes.as_deref()).map_err(|e| format!("{}: {e}", file.display()))
}

fn given(skin: &Skin, sample: Option<&[u8]>) -> Result<(Given, Vec<String>), String> {
    let take = |cut: &Cut| sample.map_or(Ok(Found::default()), |s| cut.take(s));
    let way = |group: &str, name: &str| (name.to_string(), vec![group.to_string(), name.to_string()]);
    let filled = take(&Cut { pick: skin.ask.iter().map(|a| way("ask", &a.name)).collect(), rows: None })?;
    let said = |n: &str| {
        let f = filled.values.iter().find(|v| v.0 == n).map(|v| value(&v.1));
        f.filter(|v| *v != Val::Nothing).map(|v| v.show())
    };
    let ask = skin.answers(&said);
    let (mut fed, mut notes) = (Fed::new(), vec![]);
    for f in &skin.feeds {
        let within = std::slice::from_ref(&f.name);
        let asked = match &f.from {
            Origin::Web(w) => Some((cut(w, within), &w.pictures[..])),
            Origin::Helper(h) => Some((crate::helpers::cut(h, within), &[][..])),
            _ => None,
        };
        let answer = match (asked, &f.from) {
            (Some((cut, pictures)), _) => {
                let found = take(&cut)?;
                let known = !found.list.is_empty() || found.values.iter().any(|v| v.1 != Fact::Nothing);
                if !known {
                    let what = format!("data.{} says nothing in this picture", f.name);
                    notes.push(format!("{what}. Put an answer under \"{}\" in {NAME}", f.name));
                }
                let (values, list) = records(&found, pictures, &mut |t| letter(t));
                Answer { values, list, known, ..Default::default() }
            }
            (None, from) => {
                let mut made = made_up::answer(from);
                let own = Cut { pick: made.values.keys().map(|n| way(&f.name, n)).collect(), rows: None };
                let own = take(&own)?.values.into_iter().filter(|v| v.1 != Fact::Nothing);
                made.values.extend(own.map(|(n, v)| (n, value(&v))));
                made
            }
        };
        keep(&mut fed, &f.name, &Rc::new(answer));
    }
    Ok((Given { ask, fed }, notes))
}

/// The first letter in the name of the picture stands for it.
fn letter(address: &str) -> Val {
    let name = address.rsplit('/').next().unwrap_or_default();
    let c = name.chars().find(|c| c.is_alphanumeric()).and_then(|c| c.to_uppercase().next());
    c.map_or(Val::Nothing, |c| Val::Picture(made_up::WEB + c as u64, 0))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn skin() -> Skin {
        let src = "[permissions]\nweb=['a.example']\n[ask.town]\n[ask.unit]\ndefault='C'\n[ask.key]\nkind='secret'\nto='a.example'\n\
            [data.w]\nfrom='web'\naddress='https://a.example/{ask.town}'\npick={temp='now.t', icon='now.i'}\nrows='days'\n\
            row={high='max'}\npictures=['icon']\n[data.gpu]\nfrom='counter'\ncounter='\\A(*)\\B'\njoin='sum'";
        reshell_skin::parse(src).unwrap_or_else(|e| panic!("{e}"))
    }

    #[test]
    fn the_answer_goes_the_same_way_as_a_real_one() {
        let sample = r#"{"ask":{"town":"Bath","key":"hunter2"},"w":{"now":{"t":11.4,"i":"/icons/sun.png"},
            "days":[{"max":12},{"max":null}]},"gpu":{"value":88}}"#;
        let (g, notes) = given(&skin(), Some(sample.as_bytes())).unwrap();
        assert!(notes.is_empty());
        assert_eq!((g.ask["town"].show(), g.ask["unit"].show(), g.ask.len()), ("Bath".into(), "C".into(), 2));
        let w = &g.fed["w"];
        assert_eq!((&w.values["temp"], w.known, w.list.len()), (&Val::Num(11.4), true, 2));
        assert_eq!((&w.list[0]["high"], &w.list[1]["high"]), (&Val::Num(12.0), &Val::Nothing));
        assert_eq!(w.values["icon"], Val::Picture(made_up::WEB + 'S' as u64, 0));
        assert_eq!(made_up::letter(made_up::WEB + 'S' as u64), Some('S'));
        assert_eq!(g.fed["gpu"].values["value"], Val::Num(88.0));
    }

    #[test]
    fn without_a_sample_the_source_is_waited_for() {
        for s in [None, Some(&b"{}"[..])] {
            let (g, notes) = given(&skin(), s).unwrap();
            assert!(!g.fed["w"].known && g.fed["gpu"].known);
            assert!(notes.len() == 1 && notes[0].contains("data.w"), "{notes:?}");
        }
        assert!(given(&skin(), Some(b"{")).is_err());
    }
}
