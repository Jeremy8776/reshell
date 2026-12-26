//! Text with live values in it: `CPU {cpu}%`, `{time:HH:mm}`.
use crate::scene::Data;
use crate::time::{ClockStep, TimeFormat};

/// What a skin wants to know. Nothing else is read from the system.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Needs {
    pub clock: Option<ClockStep>,
    pub cpu: bool,
    pub memory: bool,
}

impl Needs {
    pub fn add(&mut self, o: Needs) {
        self.clock = self.clock.max(o.clock);
        self.cpu |= o.cpu;
        self.memory |= o.memory;
    }
    pub fn load(&self) -> bool {
        self.cpu || self.memory
    }
}

#[derive(Clone, Debug, PartialEq)]
enum Piece {
    Text(String),
    Cpu,
    Memory,
    MemoryUsed,
    MemoryFree,
    MemoryTotal,
    Time(TimeFormat),
}

#[derive(Clone, Debug, PartialEq)]
pub struct Template(Vec<Piece>);

const NAMES: &str = "{cpu}, {memory}, {memory.used}, {memory.free}, {memory.total} or {time:HH:mm}";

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
            out.push(Self::value(&after[..end])?);
            rest = &after[end + 1..];
        }
        text.push_str(rest);
        if !text.is_empty() {
            out.push(Piece::Text(text));
        }
        Ok(Template(out))
    }

    fn value(name: &str) -> Result<Piece, String> {
        Ok(match name.trim() {
            "cpu" => Piece::Cpu,
            "memory" => Piece::Memory,
            "memory.used" => Piece::MemoryUsed,
            "memory.free" => Piece::MemoryFree,
            "memory.total" => Piece::MemoryTotal,
            "time" => Piece::Time(TimeFormat::parse("HH:mm")?),
            n => match n.strip_prefix("time:") {
                Some(f) => Piece::Time(TimeFormat::parse(f)?),
                None => return Err(format!("{{{n}}} is not a value. Use {NAMES}")),
            },
        })
    }

    pub fn needs(&self) -> Needs {
        let mut n = Needs::default();
        for p in &self.0 {
            match p {
                Piece::Text(_) => {}
                Piece::Cpu => n.cpu = true,
                Piece::Time(f) => n.clock = n.clock.max(Some(f.step())),
                _ => n.memory = true,
            }
        }
        n
    }

    /// A value that has not been read yet shows as a dash.
    pub fn show(&self, d: &Data) -> String {
        let mut out = String::new();
        let gb =
            |v: Option<u64>| v.map_or("–".into(), |b| format!("{:.1}", b as f64 / (1u64 << 30) as f64));
        for p in &self.0 {
            match p {
                Piece::Text(s) => out.push_str(s),
                Piece::Cpu => out.push_str(&d.cpu.map_or("–".into(), |v| v.to_string())),
                Piece::Memory => out.push_str(&d.memory.map_or("–".into(), |m| m.percent().to_string())),
                Piece::MemoryUsed => out.push_str(&gb(d.memory.map(|m| m.used))),
                Piece::MemoryFree => out.push_str(&gb(d.memory.map(|m| m.total.saturating_sub(m.used)))),
                Piece::MemoryTotal => out.push_str(&gb(d.memory.map(|m| m.total))),
                Piece::Time(f) => f.show(&d.time, &mut out),
            }
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{LocalTime, Memory};

    fn data() -> Data {
        Data {
            cpu: Some(7),
            memory: Some(Memory { used: 12 << 30, total: 64 << 30 }),
            time: LocalTime { hour: 9, minute: 5, ..Default::default() },
        }
    }
    fn show(s: &str) -> String {
        Template::parse(s).unwrap().show(&data())
    }

    #[test]
    fn values_and_words_mix() {
        assert_eq!(show("CPU {cpu}% · {memory}%"), "CPU 7% · 19%");
        assert_eq!(show("{memory.used}/{memory.total} GB, {memory.free} free"), "12.0/64.0 GB, 52.0 free");
        assert_eq!(show("{time}|{ time:H.mm }"), "09:05|9.05");
        assert_eq!(show("{{cpu}} é"), "{cpu} é");
        assert_eq!(show(""), "");
    }

    #[test]
    fn unread_values_show_a_dash() {
        assert_eq!(Template::parse("{cpu}% {memory.used}").unwrap().show(&Data::default()), "–% –");
    }

    #[test]
    fn mistakes_are_explained() {
        assert!(Template::parse("{gpu}").unwrap_err().contains("{gpu} is not a value"));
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
