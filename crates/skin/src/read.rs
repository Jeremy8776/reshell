//! From the text of a skin file to a [`Skin`]. The settings a state can change are read in `read_props`,
//! triggers and actions in `read_on`; `check` looks at how everything fits together.
use crate::check;
use crate::condition::Cond;
use crate::props::Props;
use crate::read_on;
use crate::read_props::{self, Names, Sort, spring};
use crate::reader::{Problems, Reader, Section};
use crate::skin::*;
use crate::value::{Name, Record, Val};
use smooth_shapes::color::Color;
use std::cell::RefCell;
use toml::Spanned;
use toml::de::{DeTable, DeValue};

const MOST_PANELS: usize = 32;
const MOST_PARTS: usize = 400;
const TYPES: [&str; 13] = [
    "text", "row", "column", "grid", "stack", "list", "icon", "image", "shape", "meter", "slider", "field",
    "space",
];

/// Where things stand in the file, for mistakes that only show when everything has been read.
#[derive(Default)]
pub struct Seen {
    pub panels: Vec<usize>,
    pub parts: Vec<usize>,
    pub conditions: RefCell<Vec<(usize, Cond)>>,
    pub actions: RefCell<Vec<(usize, Action)>>,
}

pub fn parse(src: &str) -> Result<Skin, Problems> {
    let mut rd = Reader::new(src);
    let doc = match DeTable::parse(src) {
        Ok(d) => d,
        Err(e) => {
            // The parser may stop right after a line break; the mistake is on the line before.
            let at = e.span().map_or(0, |s| s.start.min(src.len()));
            let at = if at == src.len() { src.trim_end().len() } else { at };
            let message = match e.message().trim() {
                "duplicate key" => "this name is already set further up in the same section".into(),
                m => m.replace('\n', ", "),
            };
            rd.report(at, message);
            return Err(rd.problems().unwrap_or_else(|| Problems::general("unreadable")));
        }
    };
    let doc = doc.get_ref();
    if let Some(old) = first_format(doc) {
        rd.report(
            old,
            "this skin is in format 1, which had one bar and [[items]]. Format 2 is made of panels and \
             parts, so it has to be written again. Start from skins/starter and docs/SKIN-SETTINGS.md",
        );
        return Err(rd.problems().unwrap_or_else(|| Problems::general("format 1")));
    }
    read_colors(&mut rd, doc);
    let (skin, seen) = read_skin(&rd, doc);
    if rd.problems().is_none() {
        check::check(&rd, src, &skin, &seen);
    }
    match rd.problems() {
        Some(p) => Err(p),
        None => Ok(skin),
    }
}

/// Every setting the format has, as (section, name). Used to check that the guide is complete.
pub fn known_settings() -> Vec<(String, String)> {
    let mut src =
        String::from("[springs.a]\n[panel.p]\ndrag=true\nthrow={}\n[panel.p.on]\ntimer={}\nchange={}\n");
    for t in TYPES {
        src += &format!("[part.{t}]\ntype='{t}'\nnear={{}}\n[part.{t}.on]\n[part.{t}.when.new]\n");
    }
    src += "[part.figure]\ntype='shape'\nshape='figure'\n[part.ring]\ntype='meter'\nshape='ring'\n";
    let rd = Reader::new(&src);
    if let Ok(doc) = DeTable::parse(&src) {
        read_skin(&rd, doc.get_ref());
    }
    let mut all = rd.asked();
    all.sort();
    all.dedup();
    all
}

fn first_format(doc: &DeTable) -> Option<usize> {
    let one = |v: &&Spanned<DeValue>| matches!(v.get_ref(), DeValue::Integer(i) if i.as_str() == "1");
    if let Some(f) = doc.get("format") {
        return Some(f).filter(one).map(|f| f.span().start);
    }
    let old = doc.iter().find(|(k, _)| matches!(k.get_ref().as_ref(), "items" | "bar"));
    old.map(|(k, _)| k.span().start)
}

/// Colours may refer to colours defined above them.
fn read_colors<'s>(rd: &mut Reader<'s>, doc: &DeTable<'s>) {
    let Some(DeValue::Table(t)) = doc.get("colors").map(Spanned::get_ref) else { return };
    let mut in_order: Vec<_> = t.iter().collect();
    in_order.sort_by_key(|(k, _)| k.span().start);
    for (k, v) in in_order {
        let name = k.get_ref().as_ref();
        if name == "none" || name.starts_with('#') || name.starts_with('{') {
            rd.report(k.span().start, format!("a colour cannot be called \"{name}\""));
            continue;
        }
        let made = match v.get_ref() {
            DeValue::String(s) => rd.parse_color(s),
            _ => Err("a colour is written in \"quotes\", such as \"#336699\"".into()),
        };
        // A stand-in keeps one bad colour from being reported again wherever it is used.
        let c = made.unwrap_or_else(|e| {
            rd.report(v.span().start, format!("{name}: {e}"));
            Color::WHITE
        });
        rd.colors.insert(name.into(), c);
    }
}

fn read_skin<'s>(rd: &Reader<'s>, doc: &DeTable<'s>) -> (Skin, Seen) {
    let top = Section::new(rd, "", 0, Some(doc));
    let name = top.text("name").map_or("Unnamed", |t| t.0).to_string();
    let font = top.text("font").map_or("", |t| t.0).to_string();
    if let Some(v) = top.get("format") {
        top.as_number("format", v, 2.0..=2.0);
    }
    top.sub("colors");
    let springs = top.sub("springs");
    let springs = tables(&springs, "a spring, such as { speed = 18, damping = 0.8 }")
        .into_iter()
        .map(|(name, s)| {
            let made = spring(&s);
            s.finish();
            (name, made)
        })
        .collect();
    let data = top.sub("data");
    let load_every = data.number("load_every", 0.5..=60.0).unwrap_or(2.0);
    data.finish();
    let my = read_my(&top.sub("my"));
    let asks = top.sub("permissions");
    let programs = read_programs(&asks);
    asks.finish();

    let (panels, parts) = (top.sub("panel"), top.sub("part"));
    let panels = tables(&panels, "a panel, written as [panel.name]");
    let parts = tables(&parts, "a part, written as [part.name]");
    let first = |all: &[(&'_ str, Section)]| all.first().map_or(0, |p| p.1.at);
    if panels.len() > MOST_PANELS {
        rd.report(first(&panels), format!("a skin can have at most {MOST_PANELS} panels"));
    }
    if parts.len() > MOST_PARTS {
        rd.report(first(&parts), format!("a skin can have at most {MOST_PARTS} parts"));
    }
    let names = Names {
        panels: panels.iter().map(|p| p.0).collect(),
        parts: parts.iter().map(|p| p.0).collect(),
        springs,
    };
    let mut seen = Seen {
        panels: panels.iter().map(|p| p.1.at).collect(),
        parts: parts.iter().map(|p| p.1.at).collect(),
        ..Default::default()
    };
    let skin = Skin {
        name,
        font,
        load_every,
        colors: rd.colors.clone(),
        panels: panels.into_iter().map(|(n, s)| read_panel(n, s, &names, &mut seen)).collect(),
        parts: parts.into_iter().filter_map(|(n, s)| read_part(n, s, &names, &mut seen)).collect(),
        my,
        programs,
    };
    top.finish();
    (skin, seen)
}

/// The named groups in a section, in the order of the file.
fn tables<'r, 's>(s: &Section<'r, 's>, what: &str) -> Vec<(&'r str, Section<'r, 's>)> {
    let mut out = vec![];
    for (name, span, v) in s.in_order() {
        if name.is_empty() || !name.chars().all(|c| c.is_alphanumeric() || c == '_') {
            s.rd.report(span.start, format!("\"{name}\" cannot be a name. Use letters, digits and _"));
            continue;
        }
        match v.get_ref() {
            DeValue::Table(t) => {
                out.push((name, Section::new(s.rd, &format!("{}.{name}", s.name), span.start, Some(t))));
            }
            _ => s.wrong(name, v, what),
        }
    }
    out
}

fn read_my(s: &Section) -> Record {
    let mut out = Record::new();
    for (name, span, v) in s.entries() {
        if let Err(e) = Name::parse(&format!("my.{name}")) {
            s.rd.report(span.start, e);
        }
        let val = match v.get_ref() {
            DeValue::String(t) => Val::Text(t.to_string()),
            DeValue::Boolean(b) => Val::Flag(*b),
            DeValue::Integer(_) | DeValue::Float(_) => {
                let n = s.as_number(name, v, -1e9..=1e9);
                Val::Num(n.unwrap_or(0.0) as f64)
            }
            DeValue::Array(all) if all.iter().all(|e| e.get_ref().is_str()) => Val::List(
                all.iter()
                    .filter_map(|e| {
                        Some(Record::from([("text".into(), Val::Text(e.get_ref().as_str()?.into()))]))
                    })
                    .collect(),
            ),
            _ => {
                s.wrong(name, v, "text, a number, true, false or a list of texts");
                continue;
            }
        };
        out.insert(name.into(), val);
    }
    out
}

/// The person is shown exactly these names, so nothing in them may be hidden from sight.
fn read_programs(s: &Section) -> Vec<String> {
    let all = s.texts("programs").unwrap_or_default();
    if let Some(p) = all.get(20) {
        s.rd.report(p.1, "a skin can ask for at most 20 programs");
    }
    for (p, at) in &all {
        let odd = |c: char| c.is_control() || (!c.is_ascii() && !c.is_alphanumeric()) || c == '"';
        let far = p.starts_with("\\\\") || p.starts_with("//");
        if p.trim() != *p || p.is_empty() || p.len() > 200 || p.contains(odd) || far {
            s.rd.report(
                *at,
                "a program must be a plain name or path on this computer, of at most 200 characters",
            );
        }
    }
    all.into_iter().map(|p| p.0.to_string()).collect()
}

/// The settings for each condition, in the order of the file.
fn read_when(s: &Section, sort: Sort, names: &Names, seen: &Seen) -> Vec<(Cond, Props)> {
    let mut out = vec![];
    for (key, span, v) in s.in_order() {
        if sort != Sort::Panel && s.name.ends_with(".when") && matches!(key, "new" | "gone") {
            continue;
        }
        let DeValue::Table(t) = v.get_ref() else {
            s.wrong(key, v, &format!("a group of settings, written as [{}.{key}]", s.name));
            continue;
        };
        let cond = Cond::parse(key).map_err(|e| s.rd.report(span.start, e)).ok();
        let sub = Section::new(s.rd, &format!("{}.{key}", s.name), span.start, Some(t));
        let props = read_props::read(&sub, sort, names);
        sub.finish();
        if let Some(c) = cond {
            seen.conditions.borrow_mut().push((span.start, c.clone()));
            out.push((c, props));
        }
    }
    out
}

fn read_panel(name: &str, s: Section, names: &Names, seen: &mut Seen) -> Panel {
    let base = read_props::read(&s, Sort::Panel, names);
    let when = read_when(&s.sub("when"), Sort::Panel, names, seen);
    let glide = read_when(&s.sub("glide"), Sort::Glide, names, seen);
    let layers = [("desktop", Layer::Desktop), ("normal", Layer::Normal), ("top", Layer::Top)];
    let side = matches!(base.place, Some(crate::Place::Edge(e)) if !e.vertical());
    let throw = s.get("throw").and_then(|v| match v.get_ref() {
        DeValue::Boolean(true) => Some(Throw { friction: 1.6, bounce: 0.6 }),
        DeValue::Boolean(false) => None,
        _ => {
            let t = s.sub("throw");
            let made = Throw {
                friction: t.number("friction", 0.2..=20.0).unwrap_or(1.6),
                bounce: t.number("bounce", 0.0..=1.0).unwrap_or(0.6),
            };
            t.finish();
            Some(made)
        }
    });
    let panel = Panel {
        name: name.into(),
        screens: screens(&s),
        layer: s.choice("layer", &layers).unwrap_or(Layer::Top),
        open: s.flag("open").unwrap_or(true),
        reserve: s.flag("reserve").unwrap_or(false),
        drag: s.flag("drag").unwrap_or(false),
        throw,
        flow: s.choice("direction", &FLOWS).unwrap_or(if side { Flow::Row } else { Flow::Column }),
        on: read_on::read(&s.sub("on"), None, names, seen),
        script: script(&s),
        base,
        when,
        glide,
    };
    s.finish();
    panel
}

const FLOWS: [(&str, Flow); 4] =
    [("row", Flow::Row), ("column", Flow::Column), ("grid", Flow::Grid), ("stack", Flow::Stack)];

fn script(s: &Section) -> Option<String> {
    let (t, at) = s.text("script")?;
    let stem = t.strip_suffix(".luau").unwrap_or("");
    if stem.is_empty() || !stem.chars().all(|c| c.is_alphanumeric() || c == '-' || c == '_') {
        s.rd.report(at, "script must be the name of a .luau file in the folder of the skin");
        return None;
    }
    Some(t.into())
}

fn screens(s: &Section) -> Option<Screens> {
    let v = s.get("screens")?;
    let DeValue::Array(list) = v.get_ref() else {
        return match s.text("screens")? {
            ("primary", _) => Some(Screens::Primary),
            ("all", _) => Some(Screens::All),
            ("others", _) => Some(Screens::Others),
            (_, at) => {
                s.rd.report(at, "screens must be \"primary\", \"all\", \"others\" or numbers such as [1, 3]");
                None
            }
        };
    };
    let all = list.iter().filter_map(|e| s.as_number("screens", e, 1.0..=16.0));
    Some(Screens::Numbers(all.map(|n| n as usize).collect()))
}

fn read_part(name: &str, s: Section, names: &Names, seen: &mut Seen) -> Option<Part> {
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
        "shape" => match s.choice("shape", &shapes).unwrap_or(Sort::Shape) {
            Sort::Slider => {
                circle = true;
                Sort::Shape
            }
            other => other,
        },
        "meter" => s.choice("shape", &[("bar", Sort::Bar), ("ring", Sort::Ring)]).unwrap_or(Sort::Bar),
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
        ("image", _) => Kind::Image,
        ("shape", Sort::Figure) => Kind::Shape(Shape::Figure(points(&s))),
        ("shape", _) => Kind::Shape(if circle { Shape::Circle } else { Shape::Box }),
        ("meter", _) => Kind::Meter { value: name_of(&s, "value")?, ring: sort == Sort::Ring },
        ("slider", _) => Kind::Slider(own(&s)?),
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
    let of = match s.text("of") {
        Some(("apps", _)) => Some(Source::Apps),
        Some((t, at)) => match Name::parse(t) {
            Ok(Name::My(n)) => Some(Source::My(n)),
            _ => {
                s.rd.report(
                    at,
                    format!("of must be \"apps\" or a list of your own such as \"my.notes\", not \"{t}\""),
                );
                None
            }
        },
        None => {
            missing(s, "of", "a list needs of = \"apps\", or a list of your own such as \"my.notes\"");
            None
        }
    };
    let each = s.text("each").and_then(|n| names.part(s, n));
    missing(s, "each", "a list needs each = and the part to repeat");
    let more = s.text("more").and_then(|n| names.part(s, n));
    let flow = s.choice("direction", &FLOWS[..3]);
    Some(Kind::List { of: of?, each: each?, more, flow })
}

fn missing(s: &Section, key: &str, message: &str) {
    if !s.has(key) {
        s.rd.report(s.at, message);
    }
}

fn icon(s: &Section) -> Kind {
    let window = match s.text("of") {
        Some(("item", _)) => true,
        Some((_, at)) => {
            s.rd.report(at, "of must be \"item\": the window of this list entry");
            false
        }
        None => false,
    };
    if !window && !s.has("symbol") {
        s.rd.report(s.at, "an icon needs of = \"item\" for a window, or a symbol such as \"E713\"");
    }
    Kind::Icon { window }
}

fn name_of(s: &Section, key: &'static str) -> Option<Name> {
    missing(s, key, "this part needs a value, such as value = \"cpu\"");
    let (t, at) = s.text(key)?;
    Name::parse(t).map_err(|e| s.rd.report(at, format!("{key}: {e}"))).ok()
}
/// A value that the person changes by hand, so it has to be one of the skin's own.
fn own(s: &Section) -> Option<String> {
    missing(s, "value", "this part needs a value of your own, such as value = \"my.size\"");
    let (t, at) = s.text("value")?;
    match Name::parse(t) {
        Ok(Name::My(n)) => Some(n),
        _ => {
            s.rd.report(at, format!("value must be one of your own, such as \"my.size\", not \"{t}\""));
            None
        }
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
