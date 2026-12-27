//! Reads `[data.name]`, and looks for mistakes about sources that only show when the whole file has been read.
use crate::feed::*;
use crate::read::{Seen, named};
use crate::reader::{Reader, Section, did_you_mean};
use crate::skin::{Kind, Skin, Source};
use crate::value::Name;
use toml::de::DeValue;

/// Everything in `[data]` that is a group is a source.
pub fn read(data: &Section) -> Vec<Feed> {
    let mut out = vec![];
    for (name, span, v) in data.in_order() {
        let DeValue::Table(t) = v.get_ref() else { continue };
        if !named(data, name, span.start) {
            continue;
        }
        let taken = SCRIPT_DATA.contains(&name) || name == "load_every";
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
        out.extend(one(&s).map(|from| Feed { name: name.into(), from }));
        s.finish();
    }
    out
}

fn one(s: &Section) -> Option<Origin> {
    #[derive(Clone, Copy)]
    enum From {
        Counter,
        Media,
    }
    if !s.has("from") {
        s.rd.report(s.at, "a source needs from = \"counter\" or \"media\"");
    }
    Some(match s.choice("from", &[("counter", From::Counter), ("media", From::Media)])? {
        From::Media => Origin::Media,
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

pub fn check(rd: &Reader, src: &str, skin: &Skin, seen: &Seen) {
    let hint = |n: &str| did_you_mean(n, skin.feeds.iter().map(|f| f.name.as_str()));
    let missing = |n: &str| format!("there is no source called \"{n}\". Write it as [data.{n}]{}", hint(n));
    for (p, at) in skin.panels.iter().map(|p| &p.name).zip(&seen.panels) {
        reserved(rd, p, *at);
    }
    for (p, at) in skin.parts.iter().zip(&seen.parts) {
        reserved(rd, &p.name, *at);
        match &p.kind {
            Kind::List { of: Source::Data(n), .. } => match skin.feed(n) {
                None => rd.report(*at, missing(n)),
                Some(f) if !f.from.lists() => {
                    let why = match &f.from {
                        Origin::Counter { join: Some(_), .. } => {
                            "join makes one number of it. Leave join out for a list"
                        }
                        _ => "it is one number. A list needs a * in the counter",
                    };
                    rd.report(*at, format!("\"data.{n}\" is no list: {why}"));
                }
                _ => {}
            },
            Kind::Image { of: Some(n) } if !matches!(n, Name::Data(_, f) | Name::Item(f) if f == "cover") => {
                rd.report(
                    *at,
                    "of must be a picture, such as \"data.song.cover\" of a source with from = \"media\"",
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
        let known = || f.from.values().iter().chain(&STATES).copied();
        if known().any(|k| k == field) {
            continue;
        }
        if f.from.values().is_empty() && field == "value" {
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
    if name == "data" {
        rd.report(at, "\"data\" stands for the sources of a skin. Use another name for this");
    }
}

#[cfg(test)]
mod tests {
    use super::counter;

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
