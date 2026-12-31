//! Reads one part: what kind it is, and what only that kind has.
use crate::branches::tree_name;
use crate::chosen::chosen_name;
use crate::control::Dial;
use crate::go::way_name;
use crate::read::{FLOWS, Seen, TYPES, read_when};
use crate::read_on;
use crate::read_props::{self, Names, Sort};
use crate::reader::Section;
use crate::skin::*;
use crate::tabs::tabs_name;
use crate::value::Name;
use toml::Spanned;
use toml::de::DeValue;

pub fn read_part(name: &str, s: Section, names: &Names, seen: &mut Seen) -> Option<Part> {
    let kind_name = s.text("type");
    let (kind_name, at) = kind_name.unwrap_or(("text", s.at));
    if !s.has("type") && !s.has("text") {
        s.rd.report(s.at, format!("this part needs a type: {}", TYPES.join(", ")));
        return None;
    }
    let shapes = [("box", Sort::Shape), ("circle", Sort::Slider), ("figure", Sort::Figure)];
    let mut circle = false;
    let sort = match kind_name {
        "text" => Sort::Text,
        "row" | "column" => Sort::Line,
        "grid" => Sort::Grid,
        "stack" => Sort::Stack,
        "list" => Sort::List,
        "icon" => Sort::Icon,
        "image" => Sort::Image,
        "window" => Sort::Window,
        "preview" => Sort::Preview,
        "shape" => match s.choice("shape", &shapes).unwrap_or(Sort::Shape) {
            Sort::Slider => {
                circle = true;
                Sort::Shape
            }
            other => other,
        },
        "meter" => s
            .choice("shape", &[("bar", Sort::Bar), ("ring", Sort::Ring), ("arc", Sort::Arc)])
            .unwrap_or(Sort::Bar),
        "graph" => Sort::Graph,
        "slider" => Sort::Slider,
        "field" => Sort::Field,
        "space" => Sort::Space,
        other => {
            s.rd.report(at, format!("type must be one of {}, not \"{other}\"", TYPES.join(", ")));
            return None;
        }
    };
    let base = read_props::read(&s, sort, names);
    let kind = match (kind_name, sort) {
        ("row", _) => Kind::Holder(Flow::Row),
        ("column", _) => Kind::Holder(Flow::Column),
        ("grid", _) => Kind::Holder(Flow::Grid),
        ("stack", _) => Kind::Holder(Flow::Stack),
        ("list", _) => list(&s, names)?,
        ("icon", _) => icon(&s),
        ("image", _) => Kind::Image { of: picture(&s), files: s.rd.own },
        ("window", _) => Kind::Window,
        ("preview", _) => Kind::Preview,
        ("shape", Sort::Figure) => Kind::Shape(Shape::Figure(points(&s))),
        ("shape", _) => Kind::Shape(if circle { Shape::Circle } else { Shape::Box }),
        ("meter", _) => {
            let shape = gauge(&s, sort);
            Kind::Meter { value: name_of(&s, "value")?, shape }
        }
        ("graph", _) => Kind::Graph(Box::new(crate::graph::read(&s)?)),
        ("slider", _) => Kind::Slider(dial(&s)?),
        ("field", _) => Kind::Field(own(&s)?),
        ("space", _) => Kind::Space,
        _ => Kind::Text,
    };
    let sub = s.sub("when");
    let when = read_when(&sub, sort, names, seen);
    let end = |key: &'static str| {
        sub.has(key).then(|| {
            let e = sub.sub(key);
            let p = read_props::read(&e, sort, names);
            e.finish();
            p
        })
    };
    let (new, gone) = (end("new"), end("gone"));
    let holder = matches!(sort, Sort::Line | Sort::Grid | Sort::Stack | Sort::List);
    let glide = if holder { read_when(&s.sub("glide"), Sort::Glide, names, seen) } else { vec![] };
    let on = read_on::read(&s.sub("on"), Some(sort), names, seen);
    s.finish();
    Some(Part { name: name.into(), kind, base, when, new, gone, glide, on })
}

fn list(s: &Section, names: &Names) -> Option<Kind> {
    // `data.song` alone is no value, but it is a list. So are the way to a folder, `data.files.way`, its tabs and
    // what is chosen in it, and the tree that begins there.
    let data = |t: &str| {
        let n = t.strip_prefix("data.")?;
        let good = |n: &str| !n.is_empty() && !n.contains(['.', '/']);
        let kept = |end: &str, name: fn(&str) -> String| n.strip_suffix(end).filter(|n| good(n)).map(name);
        let plain = || good(n).then(|| n.to_string());
        let beside = kept(".way", way_name).or_else(|| kept(".tabs", tabs_name));
        let beside = beside.or_else(|| kept(".chosen", chosen_name)).or_else(|| kept(".tree", tree_name));
        beside.or_else(plain).map(Source::Data)
    };
    let of = match s.text("of") {
        Some((t, at)) => match (Source::NAMED.iter().find(|n| n.0 == t), Name::parse(t)) {
            (Some(n), _) => Some(n.1.clone()),
            (_, Ok(Name::My(n))) => Some(Source::My(n)),
            _ if data(t).is_some() => data(t),
            _ => {
                let all = Source::NAMED.map(|n| format!("\"{}\"", n.0)).join(", ");
                let what = format!(
                    "of must be {all}, a list of your own such as \"my.notes\" or a source such as \"data.song\", not \"{t}\""
                );
                s.rd.report(at, what);
                None
            }
        },
        None => {
            missing(
                s,
                "of",
                "a list needs of = \"apps\", \"programs\", \"tray\" or \"screens\", or a list of your own such as \"my.notes\"",
            );
            None
        }
    };
    let each = s.text("each").and_then(|n| names.part(s, n));
    missing(s, "each", "a list needs each = and the part to repeat");
    let more = s.text("more").and_then(|n| names.part(s, n));
    let heads = s.text("heads").and_then(|n| names.part(s, n));
    let none = s.text("none").and_then(|n| names.part(s, n));
    let find = s.text("find").and_then(|(t, at)| match Name::parse(t) {
        Ok(Name::My(n)) => Some(n),
        _ => {
            s.rd.report(at, format!("find must be a text of your own, such as \"my.search\", not \"{t}\""));
            None
        }
    });
    let most = s.number("most", 1.0..=crate::feed::MOST_FILES as f32).unwrap_or(200.0) as usize;
    let choose = choosing(s);
    let [drag, drop] = ["drag", "drop"].map(|n| s.flag(n).unwrap_or(false));
    let indent = s.number("indent", 0.0..=200.0);
    if indent.is_some() && s.text("of").is_some_and(|t| !t.0.ends_with(".tree")) {
        s.rd.report(s.at, "indent only works in a tree, such as of = \"data.places.tree\"");
    }
    let indent = indent.unwrap_or(14.0);
    let flow = s.choice("direction", &FLOWS[..3]);
    Some(Kind::List { of: of?, each: each?, more, heads, none, find, most, choose, drag, drop, indent, flow })
}

/// true, false or "click".
fn choosing(s: &Section) -> Choosing {
    match s.get("choose").map(|v| (v.get_ref(), v.span().start)) {
        None | Some((DeValue::Boolean(false), _)) => Choosing::No,
        Some((DeValue::Boolean(true), _)) => Choosing::Keys,
        Some((DeValue::String(t), _)) if t == "click" => Choosing::Click,
        Some((_, at)) => {
            s.rd.report(at, "choose must be true, false or \"click\"");
            Choosing::No
        }
    }
}

fn missing(s: &Section, key: &str, message: &str) {
    if !s.has(key) {
        s.rd.report(s.at, message);
    }
}

/// The value that a picture comes from. `check` looks whether it is one.
fn picture(s: &Section) -> Option<Name> {
    let (t, at) = s.text("of")?;
    match Name::parse(t) {
        Ok(n @ (Name::Data(..) | Name::Item(_))) => Some(n),
        Ok(n @ Name::My(_)) if s.rd.own => Some(n),
        _ => {
            s.rd.report(at, format!("of must be a picture, such as \"data.song.cover\", not \"{t}\""));
            None
        }
    }
}

fn icon(s: &Section) -> Kind {
    let window = match s.text("of") {
        Some(("item", _)) => true,
        Some((_, at)) => {
            s.rd.report(at, "of must be \"item\": the window, program or tray icon of this list entry");
            false
        }
        None => false,
    };
    if !window && !s.has("symbol") {
        s.rd.report(
            s.at,
            "an icon needs of = \"item\" for a window or program, or a symbol such as \"E713\"",
        );
    }
    let thumbnail = s.flag("thumbnail").unwrap_or(false);
    if thumbnail && !window {
        s.rd.report(s.at, "thumbnail = true needs of = \"item\", in a list of files");
    }
    Kind::Icon { window, thumbnail }
}

/// How a meter is drawn.
fn gauge(s: &Section, sort: Sort) -> Gauge {
    let ways = [("right", Toward::Right), ("left", Toward::Left), ("up", Toward::Up), ("down", Toward::Down)];
    match sort {
        Sort::Ring => Gauge::Round { from: 0.0, sweep: 360.0 },
        Sort::Arc => {
            let from = s.number("from", -360.0..=360.0).unwrap_or(-135.0);
            let to = s.number("to", -360.0..=360.0).unwrap_or(135.0);
            let sweep = to - from;
            if sweep == 0.0 || sweep.abs() > 360.0 {
                let what = "from and to must differ, by 360 degrees at most";
                s.rd.report(s.at, format!("{what}. They are {from} and {to}"));
            }
            Gauge::Round { from, sweep }
        }
        _ => Gauge::Bar(s.choice("direction", &ways).unwrap_or(Toward::Right)),
    }
}

fn name_of(s: &Section, key: &'static str) -> Option<Name> {
    missing(s, key, "this part needs a value, such as value = \"cpu\"");
    let (t, at) = s.text(key)?;
    Name::parse(t).map_err(|e| s.rd.report(at, format!("{key}: {e}"))).ok()
}
/// A value that the person changes by hand, so it has to be one of the skin's own, or of an entry in a list
/// of its own.
fn own(s: &Section) -> Option<Name> {
    missing(s, "value", "this part needs a value of your own, such as value = \"my.size\"");
    let (t, at) = s.text("value")?;
    match Name::parse(t) {
        Ok(n @ (Name::My(_) | Name::Item(_))) => Some(n),
        _ => {
            s.rd.report(at, format!("value must be one of your own, such as \"my.size\", not \"{t}\""));
            None
        }
    }
}

/// The same, or one of the two levels of the computer.
fn dial(s: &Section) -> Option<Name> {
    match s.text("value").map(|v| Name::parse(v.0)) {
        Some(Ok(n)) if Dial::of(&n).is_some() => Some(n),
        _ => own(s),
    }
}

fn points(s: &Section) -> Vec<(f32, f32)> {
    let wrong = |at| {
        s.rd.report(at, "points must be a list of at least 2 places, such as [[0, 0], [20, 0], [10, 15]]")
    };
    let Some(v) = s.get("points") else {
        wrong(s.at);
        return vec![];
    };
    let DeValue::Array(all) = v.get_ref() else {
        wrong(v.span().start);
        return vec![];
    };
    let one = |e: &Spanned<DeValue>| match e.get_ref() {
        DeValue::Array(xy) if xy.len() == 2 => {
            Some((s.as_number("points", &xy[0], 0.0..=4000.0)?, s.as_number("points", &xy[1], 0.0..=4000.0)?))
        }
        _ => None,
    };
    let out: Vec<_> = all.iter().filter_map(one).collect();
    if out.len() != all.len() || !(2..=200).contains(&out.len()) {
        wrong(v.span().start);
    }
    out
}
