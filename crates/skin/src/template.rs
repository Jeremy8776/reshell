//! Text with live values in it: `CPU {cpu}%`, `{time:HH:mm}`, `{item.title}`, `{my.hits:0.0} hits`.
use crate::shown::How;
use crate::value::{Name, Needs, Scope};

#[derive(Clone, Debug, PartialEq)]
enum Piece {
    Text(String),
    Value(Name, Option<How>),
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Template(Vec<Piece>);

fn value(s: &str) -> Result<Piece, String> {
    // The colon of a clock belongs to its name.
    Ok(match s.split_once(':').filter(|s| s.0 != "time") {
        Some((name, how)) => {
            let name = Name::parse(name.trim_end())?;
            Piece::Value(name, Some(How::parse(how.trim_start())?))
        }
        None => Piece::Value(Name::parse(s)?, None),
    })
}

impl Template {
    pub fn parse(s: &str) -> Result<Template, String> {
        let mut out = vec![];
        let mut text = String::new();
        let mut rest = s;
        while let Some(i) = rest.find(['{', '}']) {
            text.push_str(&rest[..i]);
            let (at, after) = rest[i..].split_at(1);
            if after.starts_with(at) {
                text.push_str(at);
                rest = &after[1..];
                continue;
            }
            if at == "}" {
                return Err("there is a } without a { before it. Write }} to show a brace".into());
            }
            let Some(end) = after.find('}') else {
                return Err("a { is missing its closing }. Write {{ to show a brace".into());
            };
            if !text.is_empty() {
                out.push(Piece::Text(std::mem::take(&mut text)));
            }
            out.push(value(after[..end].trim())?);
            rest = &after[end + 1..];
        }
        text.push_str(rest);
        if !text.is_empty() {
            out.push(Piece::Text(text));
        }
        Ok(Template(out))
    }

    /// Its texts, and its values with whether they are shown as they are.
    pub(crate) fn pieces(&self) -> impl Iterator<Item = Result<&str, (&Name, bool)>> {
        self.0.iter().map(|p| match p {
            Piece::Text(t) => Ok(t.as_str()),
            Piece::Value(n, how) => Err((n, how.is_none())),
        })
    }

    /// The name, when the text is nothing but one value as it is.
    pub fn only(&self) -> Option<&Name> {
        match &self.0[..] {
            [Piece::Value(n, None)] => Some(n),
            _ => None,
        }
    }
    pub fn names(&self) -> impl Iterator<Item = &Name> {
        self.0.iter().filter_map(|p| match p {
            Piece::Value(n, _) => Some(n),
            Piece::Text(_) => None,
        })
    }
    pub fn needs(&self) -> Needs {
        let mut n = Needs::default();
        self.names().for_each(|v| n.add(v.needs()));
        n
    }
    /// A reading that is not there yet shows as a dash.
    pub fn show(&self, s: &Scope) -> String {
        self.0
            .iter()
            .map(|p| match p {
                Piece::Text(t) => t.clone(),
                Piece::Value(n, how) => {
                    how.as_ref().and_then(|h| h.show(&n.get(s))).unwrap_or_else(|| n.show(s))
                }
            })
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{ClockStep, Data, Fed, LocalTime, Memory, Record, Val, World};

    fn show_with(s: &str, data: &Data) -> String {
        let my = Record::from([("hits".into(), Val::Num(3.0))]);
        let world = World { data, apps: &[], programs: &[], tray: &[], active: None };
        Template::parse(s).unwrap().show(&Scope {
            world: &world,
            my: &my,
            ask: &my,
            fed: &Fed::new(),
            item: None,
            more: 2,
        })
    }
    fn show(s: &str) -> String {
        show_with(
            s,
            &Data {
                cpu: Some(7),
                memory: Some(Memory { used: 12 << 30, total: 64 << 30 }),
                time: LocalTime { hour: 9, minute: 5, ..Default::default() },
                ..Default::default()
            },
        )
    }

    #[test]
    fn values_and_words_mix() {
        assert_eq!(show("CPU {cpu}% · {memory}%"), "CPU 7% · 19%");
        assert_eq!(show("{memory.used}/{memory.total} GB, {memory.free} free"), "12.0/64.0 GB, 52.0 free");
        assert_eq!(show("{time}|{ time:H.mm }"), "09:05|9.05");
        assert_eq!(show("{{cpu}} é"), "{cpu} é");
        assert_eq!(show("{my.hits} hits, {my.none}+{more}"), "3 hits, +2");
        assert_eq!(show(""), "");
    }

    #[test]
    fn a_value_can_say_how_it_is_shown() {
        assert_eq!(show("{memory.used:0} {cpu:0.0} { my.hits : 0.00 }"), "12 7.0 3.00");
        // One that does not fit is shown as it is, and one that is not there as a dash.
        assert_eq!(show("{cpu:ddd} {data.x.y:0} {data.x.y:size}"), "7 – –");
        assert_eq!(Template::parse("{my.a:0}").unwrap().only(), None);
        assert!(Template::parse("{cpu:}").is_err() && Template::parse("{cpu:loud}").is_err());
    }

    #[test]
    fn unread_values_show_a_dash() {
        assert_eq!(show_with("{cpu}% {memory.used}", &Data::default()), "–% –");
    }

    #[test]
    fn mistakes_are_explained() {
        assert!(Template::parse("{gpu}").unwrap_err().contains("\"gpu\" is not a value"));
        assert!(Template::parse("{cpu").unwrap_err().contains("closing"));
        assert!(Template::parse("cpu}").unwrap_err().contains("without a {"));
        assert!(Template::parse("{time:QQ}").unwrap_err().contains("`QQ`"));
    }

    #[test]
    fn asks_only_for_what_it_shows() {
        let n = |s: &str| Template::parse(s).unwrap().needs();
        assert_eq!(n("hello"), Needs::default());
        assert_eq!(n("{memory.free}"), Needs { memory: true, ..Default::default() });
        assert_eq!(n("{time:HH:mm} {time:ss}").clock, Some(ClockStep::Second));
        assert_eq!(n("{time:HH:mm}").clock, Some(ClockStep::Minute));
    }
}
