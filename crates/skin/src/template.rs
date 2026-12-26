//! Text with live values in it: `CPU {cpu}%`, `{time:HH:mm}`, `{item.title}`, `{my.hits} hits`.
use crate::value::{Name, Needs, Scope};

#[derive(Clone, Debug, PartialEq)]
enum Piece {
    Text(String),
    Value(Name),
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Template(Vec<Piece>);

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
            out.push(Piece::Value(Name::parse(after[..end].trim())?));
            rest = &after[end + 1..];
        }
        text.push_str(rest);
        if !text.is_empty() {
            out.push(Piece::Text(text));
        }
        Ok(Template(out))
    }

    /// The name, when the text is nothing but one value.
    pub fn only(&self) -> Option<&Name> {
        match &self.0[..] {
            [Piece::Value(n)] => Some(n),
            _ => None,
        }
    }
    pub fn names(&self) -> impl Iterator<Item = &Name> {
        self.0.iter().filter_map(|p| match p {
            Piece::Value(n) => Some(n),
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
                Piece::Value(n) => n.show(s),
            })
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{ClockStep, Data, LocalTime, Memory, Record, Val, World};

    fn show_with(s: &str, data: &Data) -> String {
        let my = Record::from([("hits".into(), Val::Num(3.0))]);
        let world = World { data, apps: &[], programs: &[], tray: &[], active: None };
        Template::parse(s).unwrap().show(&Scope { world: &world, my: &my, item: None, more: 2 })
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
