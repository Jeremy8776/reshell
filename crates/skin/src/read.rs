//! From the text of a skin file to a [`Skin`]. The settings a state can change are read in `read_props`,
//! triggers and actions in `read_on`, the kinds of parts in `read_part`; `check` looks at how everything fits together.
use crate::check;
use crate::condition::Cond;
use crate::control::{Asks, Control};
use crate::feed::Feed;
use crate::props::{Backdrop, Props};
use crate::read_feed;
use crate::read_on;
use crate::read_part::read_part;
use crate::read_props::{self, Names, Sort, spring};
use crate::read_tiles;
use crate::reader::{LeftOut, Problems, Reader, Section, color, did_you_mean};
use crate::skin::*;
use crate::theme::Colors;
use crate::value::{Name, Record, Val};
use smooth_shapes::color::Color;
use std::cell::RefCell;
use toml::Spanned;
use toml::de::{DeTable, DeValue};

const MOST_PANELS: usize = 32;
const MOST_PARTS: usize = 400;
pub const TYPES: [&str; 16] = [
    "text", "row", "column", "grid", "stack", "list", "icon", "image", "window", "preview", "shape", "meter",
    "graph", "slider", "field", "space",
];

/// Where things stand in the file, for mistakes that only show when everything has been read.
#[derive(Default)]
pub struct Seen {
    pub panels: Vec<usize>,
    pub parts: Vec<usize>,
    pub feeds: Vec<usize>,
    pub windows: Vec<usize>,
    pub ask: Vec<usize>,
    pub conditions: RefCell<Vec<(usize, Cond)>>,
    pub actions: RefCell<Vec<(usize, Action)>>,
}

/// The file as TOML. A mistake in that is the only one that can be told.
pub fn table<'s>(rd: &Reader, src: &'s str) -> Result<Spanned<DeTable<'s>>, Problems> {
    DeTable::parse(src).map_err(|e| {
        // The parser may stop right after a line break; the mistake is on the line before.
        let at = e.span().map_or(0, |s| s.start.min(src.len()));
        let at = if at == src.len() { src.trim_end().len() } else { at };
        let message = match e.message().trim() {
            "duplicate key" => "this name is already set further up in the same section".into(),
            m => m.replace('\n', ", "),
        };
        rd.report(at, message);
        rd.problems().unwrap_or_else(|| Problems::general("unreadable"))
    })
}

pub fn parse(src: &str) -> Result<Skin, Problems> {
    parse_under(src, &Colors::new())
}

/// The same with the colours of a theme over those that the skin has under the same names.
pub fn parse_under(src: &str, theme: &Colors) -> Result<Skin, Problems> {
    parse_telling(src, theme).map(|made| made.0)
}

/// The same, with what was left out of it.
pub fn parse_telling(src: &str, theme: &Colors) -> Result<(Skin, Vec<LeftOut>), Problems> {
    read_all(Reader::new(src), src, theme)
}

/// A window that comes inside Reshell, such as the control panel. It may have more parts than a skin. Never for a file,
/// though its texts can come from one with a language.
pub fn parse_own(src: &str) -> Result<Skin, Problems> {
    parse_own_under(src, &Colors::new())
}

/// The same, with these colours over its own.
pub fn parse_own_under(src: &str, theme: &Colors) -> Result<Skin, Problems> {
    let mut rd = Reader::new(src);
    rd.own = true;
    read_all(rd, src, theme).map(|made| made.0)
}

fn read_all(mut rd: Reader, src: &str, theme: &Colors) -> Result<(Skin, Vec<LeftOut>), Problems> {
    let doc = table(&rd, src)?;
    let doc = doc.get_ref();
    if let Some(old) = first_format(doc) {
        rd.report(
            old,
            "this skin is in format 1, which had one bar and [[items]]. Format 2 is made of panels and \
             parts, so it has to be written again. Start from skins/starter and docs/SKIN-SETTINGS.md",
        );
        return Err(rd.problems().unwrap_or_else(|| Problems::general("format 1")));
    }
    rd.colors = read_colors(&rd, doc, theme);
    let (mut skin, seen) = read_skin(&rd, doc);
    if rd.problems().is_none() {
        check::check(&rd, src, &skin, &seen);
    }
    match rd.problems() {
        Some(p) => Err(p),
        None => {
            crate::graph::settle(&mut skin);
            let left_out = rd.left_out(&check::loose(&skin));
            Ok((skin, left_out))
        }
    }
}

/// Every setting the format has, as (section, name). Used to check that the guide is complete.
pub fn known_settings() -> Vec<(String, String)> {
    let mut src = String::from(
        "[windows.a]\nzones='a'\n[windows.b]\nlayout='main'\n[data.a]\nfrom='media'\n[data.b]\nfrom='counter'\n[data.c]\nfrom='folder'\n[data.d]\nfrom='web'\n[data.e]\nfrom='ping'\n[data.f]\nfrom='sound'\n[data.g]\nfrom='helper'\n[ask.a]\n[springs.a]\n[panel.p]\ndrag=true\nthrow={}\n",
    );
    src += "[panel.p.on]\ntimer={}\nchange={}\n";
    for t in TYPES {
        src += &format!(
            "[part.{t}]\ntype='{t}'\nnear={{}}\ntext_shadow={{}}\n[part.{t}.on]\n[part.{t}.when.new]\n"
        );
    }
    src += "[part.figure]\ntype='shape'\nshape='figure'\n[part.ring]\ntype='meter'\nshape='ring'\n";
    src += "[part.arc]\ntype='meter'\nshape='arc'\n";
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

/// Colours may refer to colours defined above them, and then they follow the theme as those do.
pub fn read_colors(rd: &Reader, doc: &DeTable, theme: &Colors) -> Colors {
    let mut out = Colors::new();
    let Some(DeValue::Table(t)) = doc.get("colors").map(Spanned::get_ref) else { return out };
    let mut in_order: Vec<_> = t.iter().collect();
    in_order.sort_by_key(|(k, _)| k.span().start);
    for (k, v) in in_order {
        let name = k.get_ref().as_ref();
        if name == "none" || name.starts_with('#') || name.starts_with('{') {
            rd.report(k.span().start, format!("a colour cannot be called \"{name}\""));
            continue;
        }
        let made = match v.get_ref() {
            DeValue::String(s) => color(s, &out),
            _ => Err("a colour is written in \"quotes\", such as \"#336699\"".into()),
        };
        // A stand-in keeps one bad colour from being reported again wherever it is used.
        let c = made.unwrap_or_else(|e| {
            rd.report(v.span().start, format!("{name}: {e}"));
            Color::WHITE
        });
        out.insert(name.into(), theme.get(name).copied().unwrap_or(c));
    }
    out
}

fn read_skin<'s>(rd: &Reader<'s>, doc: &DeTable<'s>) -> (Skin, Seen) {
    let top = Section::new(rd, "", 0, Some(doc));
    let name = top.text("name").map_or("Unnamed", |t| t.0).to_string();
    let about = top.text("about").map_or("", |t| t.0).to_string();
    let kind = top.choice("kind", &crate::sort::KINDS);
    let font = top.text("font").map_or("", |t| t.0).to_string();
    let language = top.text("language").map(|(t, at)| {
        crate::day_names::language(t).unwrap_or_else(|e| rd.report(at, e));
        t.to_string()
    });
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
        .collect::<std::collections::BTreeMap<&str, smooth_motion::Spring>>();
    let data = top.sub("data");
    let load_every = data.number("load_every", 0.5..=60.0).unwrap_or(2.0);
    let (mut feeds, feeds_at): (Vec<Feed>, _) = read_feed::read(&data).into_iter().unzip();
    data.finish_except(|v| matches!(v, DeValue::Table(_)));
    let (ask, ask_at) = crate::ask::read(&top.sub("ask")).into_iter().unzip();
    let my = read_my(&top.sub("my"));
    let asks = top.sub("permissions");
    let (items, keep) = crate::items::permissions(&asks);
    let wants = Asks {
        programs: read_programs(&asks),
        controls: read_controls(&asks),
        launch: asks.flag("launch").unwrap_or(false),
        tray: asks.flag("tray").unwrap_or(false),
        folders: read_feed::allowed(&asks),
        web: crate::read_web::hosts(&asks),
        helpers: crate::helper::allowed(&asks),
        notifications: asks.flag("notifications").unwrap_or(false),
        windows: asks.flag("windows").unwrap_or(false),
        items,
        keep,
    };
    crate::items::fill(&mut feeds, &wants.items);
    let change = read_feed::change(&asks, &wants.folders);
    let clipboard = crate::copied::permissions(&asks);
    crate::copied::fill(&mut feeds, clipboard);
    let search = read_feed::folders(&asks, "search");
    read_feed::no_bin(&asks, "search");
    asks.finish();
    let remember = crate::remember::read(&top, &my, clipboard.is_some() || wants.notifications);
    let (windows, windows_at) = read_tiles::read(&top.sub("windows"), screens, &springs).into_iter().unzip();

    let (panels, parts) = (top.sub("panel"), top.sub("part"));
    let panels = tables(&panels, "a panel, written as [panel.name]");
    let parts = tables(&parts, "a part, written as [part.name]");
    let first = |all: &[(&'_ str, Section)]| all.first().map_or(0, |p| p.1.at);
    if panels.len() > MOST_PANELS {
        rd.report(first(&panels), format!("a skin can have at most {MOST_PANELS} panels"));
    }
    if parts.len() > MOST_PARTS && !rd.own {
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
        feeds: feeds_at,
        windows: windows_at,
        ask: ask_at,
        ..Default::default()
    };
    let mut skin = Skin {
        name,
        about,
        kind,
        font,
        language,
        load_every,
        feeds,
        ask,
        colors: rd.colors.clone(),
        panels: panels.into_iter().map(|(n, s)| read_panel(n, s, &names, &mut seen)).collect(),
        parts: parts.into_iter().filter_map(|(n, s)| read_part(n, s, &names, &mut seen)).collect(),
        windows,
        my,
        remember,
        asks: wants,
        change,
        clipboard,
        search,
    };
    top.finish();
    crate::branches::mark(&mut skin);
    (skin, seen)
}

/// Whether something may have this name. If not, that is reported.
pub fn named(s: &Section, name: &str, at: usize) -> bool {
    let good = !name.is_empty() && name.chars().all(|c| c.is_alphanumeric() || c == '_');
    if !good {
        s.rd.report(at, format!("\"{name}\" cannot be a name. Use letters, digits and _"));
    }
    good
}

/// The named groups in a section, in the order of the file.
fn tables<'r, 's>(s: &Section<'r, 's>, what: &str) -> Vec<(&'r str, Section<'r, 's>)> {
    let mut out = vec![];
    for (name, span, v) in s.in_order() {
        if !named(s, name, span.start) {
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
        let odd =
            |c: char| c.is_control() || (!c.is_ascii() && !c.is_alphanumeric()) || "\"?*<>|".contains(c);
        // Windows takes / for \, so any two of them lead to another computer. A : anywhere but behind the letter of a disk
        // makes an address of it, such as https: or search-ms:, and that would be a way out that nobody is told about.
        let far = p.starts_with(['\\', '/']) && p[1..].starts_with(['\\', '/']);
        let bytes = p.as_bytes();
        let disk = bytes.len() > 2 && bytes[0].is_ascii_alphabetic() && bytes[1] == b':';
        let address = if disk { p[2..].contains(':') } else { p.contains(':') };
        if p.trim() != *p || p.is_empty() || p.len() > 200 || p.contains(odd) || far || address {
            s.rd.report(
                *at,
                "a program must be a plain name or path on this computer, of at most 200 characters",
            );
        }
    }
    all.into_iter().map(|p| p.0.to_string()).collect()
}

fn read_controls(s: &Section) -> Vec<Control> {
    let mut out = vec![];
    for (name, at) in s.texts("control").unwrap_or_default() {
        match Control::ALL.iter().find(|c| c.0 == name) {
            Some(c) => out.push(c.1),
            None => {
                let all = Control::ALL.map(|c| c.0);
                let hint = did_you_mean(name, all.into_iter());
                s.rd.report(at, format!("\"{name}\" is nothing to control. Use {}{hint}", all.join(", ")));
            }
        }
    }
    out.sort();
    out.dedup();
    out
}

/// The settings for each condition, in the order of the file.
pub fn read_when(s: &Section, sort: Sort, names: &Names, seen: &Seen) -> Vec<(Cond, Props)> {
    let mut out = vec![];
    for (key, span, v) in s.in_order() {
        if sort != Sort::Panel && s.name.ends_with(".when") && matches!(key, "new" | "gone") {
            continue;
        }
        let DeValue::Table(t) = v.get_ref() else {
            s.wrong(key, v, &format!("a group of settings, written as [{}.{key}]", s.name));
            continue;
        };
        let known = |n: &str| names.panels.contains(&n) || names.parts.contains(&n);
        let cond = Cond::parse(key).map_err(|e| s.rd.report(span.start, e)).ok().map(|c| c.settled(&known));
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
    let mut base = read_props::read(&s, Sort::Panel, names);
    let window = s.flag("window").unwrap_or(false);
    if window {
        base.place.get_or_insert(crate::Place::Free);
    }
    let when = read_when(&s.sub("when"), Sort::Panel, names, seen);
    let glide = read_when(&s.sub("glide"), Sort::Glide, names, seen);
    let layers = [("desktop", Layer::Desktop), ("normal", Layer::Normal), ("top", Layer::Top)];
    let layer = s.choice("layer", &layers).unwrap_or(if window { Layer::Normal } else { Layer::Top });
    let bent = std::iter::once(&base).chain(when.iter().map(|w| &w.1));
    if layer != Layer::Desktop && bent.into_iter().any(|p| p.backdrop == Some(Backdrop::Bent)) {
        let at = s.text("backdrop").map_or(s.at, |t| t.1);
        s.rd.report(at, "backdrop = \"bent\" shows the wallpaper, so the panel needs layer = \"desktop\"");
    }
    let at_edge = matches!(base.place, Some(crate::Place::Edge(_)));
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
    let peek = s.flag("peek").unwrap_or(false);
    let open = s.flag("open").unwrap_or(!peek);
    let mouse = s.flag("mouse").unwrap_or(true);
    let panel = Panel {
        name: name.into(),
        screens: screens(&s),
        layer,
        open,
        reserve: s.flag("reserve").unwrap_or(false),
        slide_away: s.flag("slide_away").unwrap_or(false),
        // A bar belongs where the person wants it.
        drag: s.flag("drag").unwrap_or(window || at_edge && open && mouse),
        mouse,
        handle: s.text("handle").map(|t| t.0.to_string()),
        window,
        explorer: s.text("explorer").map(|t| t.0.to_string()),
        about: about(&s),
        peek,
        keys: s.flag("keys").unwrap_or(window),
        shortcut: s.flag("shortcut").unwrap_or(false),
        windows_key: s.flag("windows_key").unwrap_or(false),
        alt_tab: s.flag("alt_tab").unwrap_or(false),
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

pub const FLOWS: [(&str, Flow); 4] =
    [("row", Flow::Row), ("column", Flow::Column), ("grid", Flow::Grid), ("stack", Flow::Stack)];

/// `of = "item"`.
fn about(s: &Section) -> bool {
    let Some((t, at)) = s.text("of") else { return false };
    if t != "item" {
        s.rd.report(at, "of must be \"item\" in a panel: the entry of a list that opens it");
    }
    t == "item"
}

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
