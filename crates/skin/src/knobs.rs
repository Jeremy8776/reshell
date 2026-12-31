//! What the skin editor offers: everything in a skin that has a look, and for each its colours, sizes, places
//! and movement, with the value that is in the file now. Which settings a kind of part has comes from the
//! reader itself, so the two cannot drift apart. Nothing is changed here; that is `write`.
use crate::svg::is_drawing;
use crate::topics::Topic;
use crate::words;
use crate::write::{find, quoted};
use std::sync::LazyLock;
use toml::de::{DeTable, DeValue};

/// How a setting is changed by hand.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Means {
    /// A slider over what is usual, in steps. The reader accepts more, and it can be typed.
    Slider {
        lo: f32,
        hi: f32,
        step: f32,
    },
    Color,
    /// One of a few words, see [`choices`].
    Choice,
}

/// Something with settings: the colours, the springs, a panel or a part.
#[derive(Clone, Debug, PartialEq)]
pub struct Thing {
    pub path: Vec<String>,
    pub name: String,
    /// "Panel", or what kind of part it is.
    pub kind: String,
}

/// One value that can be changed.
#[derive(Clone, Debug, PartialEq)]
pub struct Knob {
    pub path: Vec<String>,
    pub label: String,
    /// The heading it stands under.
    pub group: String,
    pub means: Means,
    /// As it is written in the file. `None`: it is not there.
    pub written: Option<String>,
    /// For people: without quotes, or the default. Empty when there is nothing to say.
    pub shown: String,
}

impl Knob {
    /// The value as TOML: a number, or a word in the same quotes as before.
    pub fn literal(&self, typed: &str) -> String {
        let typed = typed.trim();
        match (self.means, typed.parse::<f32>()) {
            (Means::Slider { .. }, Ok(n)) if n.is_finite() => number(n),
            (Means::Choice, _) if self.is_flag() => typed.into(),
            _ => quoted(typed, self.written.as_deref()),
        }
    }
    /// Its words are true and false, which have no quotes.
    fn is_flag(&self) -> bool {
        self.path.last().is_some_and(|k| k == "italic")
    }
    /// Can go back to its default.
    pub fn optional(&self) -> bool {
        // A shadow that says more than its colour cannot do without the colour.
        let bound = self.path.ends_with(&["text_shadow".into(), "color".into()]);
        self.written.is_some()
            && self.path[0] != "colors"
            && !bound
            && self.path.last().is_some_and(|l| !is_index(l))
    }
}

fn is_index(name: &str) -> bool {
    name.parse::<usize>().is_ok()
}

/// Whole when it is whole, and three digits after the point at most.
pub fn number(n: f32) -> String {
    let s = format!("{:.3}", if n.abs() < 0.0005 { 0.0 } else { n });
    s.trim_end_matches('0').trim_end_matches('.').into()
}

const fn slider(lo: f32, hi: f32, step: f32) -> Means {
    Means::Slider { lo, hi, step }
}

const COLORS: &str = "Colours";
/// The named colours, which everything in a skin shares.
const THEME: &str = "Theme colours";
const SIZES: &str = "Size";
const PLACES: &str = "Place";
const MOVES: &str = "Movement";

/// Setting, what people read, heading, how it is changed. In the order in which they are shown.
const ALL: [(&str, &str, &str, Means); 39] = [
    ("background", "Background", COLORS, Means::Color),
    ("text_color", "Text", COLORS, Means::Color),
    ("color", "Text, symbols", COLORS, Means::Color),
    ("text_shadow", "Shadow of the text", COLORS, Means::Color),
    ("text_outline", "Outline of the text", COLORS, Means::Color),
    ("fill", "Filled part", COLORS, Means::Color),
    ("border", "Outline", COLORS, Means::Color),
    ("bar", "Scroll bar", COLORS, Means::Color),
    ("opacity", "Opacity", COLORS, slider(0.0, 1.0, 0.01)),
    ("shadow", "Shadow", COLORS, slider(0.0, 1.0, 0.01)),
    ("size", "Size", SIZES, slider(0.0, 200.0, 1.0)),
    ("width", "Width", SIZES, slider(0.0, 600.0, 1.0)),
    ("height", "Height", SIZES, slider(0.0, 400.0, 1.0)),
    ("padding", "Space inside", SIZES, slider(0.0, 60.0, 1.0)),
    ("gap", "Space between", SIZES, slider(0.0, 60.0, 1.0)),
    ("radius", "Round corners", SIZES, slider(0.0, 60.0, 1.0)),
    ("border_width", "Outline thickness", SIZES, slider(0.0, 10.0, 0.5)),
    ("text_size", "Text size", SIZES, slider(6.0, 80.0, 0.5)),
    ("text_weight", "Text weight", SIZES, slider(100.0, 900.0, 100.0)),
    ("italic", "Italic", SIZES, Means::Choice),
    ("letter_spacing", "Space between letters", SIZES, slider(-2.0, 20.0, 0.5)),
    ("text_outline_width", "Thickness of the text outline", SIZES, slider(0.5, 8.0, 0.5)),
    ("thickness", "Ring thickness", SIZES, slider(0.5, 20.0, 0.5)),
    ("most_height", "Highest, then it scrolls", SIZES, slider(20.0, 1000.0, 5.0)),
    ("line", "Line thickness", SIZES, slider(0.0, 20.0, 0.5)),
    ("knob", "Slider button", SIZES, slider(0.0, 40.0, 1.0)),
    ("scale", "Scale", SIZES, slider(0.0, 3.0, 0.01)),
    ("place", "Place", PLACES, Means::Choice),
    ("align", "Place in its row", PLACES, Means::Choice),
    ("text_align", "Text starts", PLACES, Means::Choice),
    ("x", "Moved right", PLACES, slider(-200.0, 200.0, 1.0)),
    ("y", "Moved down", PLACES, slider(-200.0, 200.0, 1.0)),
    ("margin", "Space around", PLACES, slider(0.0, 80.0, 1.0)),
    ("from", "Begins at, in degrees", PLACES, slider(-360.0, 360.0, 1.0)),
    ("to", "Ends at, in degrees", PLACES, slider(-360.0, 360.0, 1.0)),
    ("rotate", "Turned", PLACES, slider(-180.0, 180.0, 1.0)),
    ("move", "Spring", MOVES, Means::Choice),
    ("delay", "Waits, in ms", MOVES, slider(0.0, 1000.0, 10.0)),
    ("stagger", "Between children, in ms", MOVES, slider(0.0, 300.0, 5.0)),
];

const SPEED: (&str, &str, Means) = ("speed", "Speed", slider(1.0, 60.0, 0.5));
const DAMPING: (&str, &str, Means) = ("damping", "Damping", slider(0.1, 2.0, 0.01));

type Pair = [(&'static str, &'static str, Means); 2];
/// Settings that can be a small group of their own.
const NESTED: [(&str, Pair); 3] = [
    ("move", [SPEED, DAMPING]),
    (
        "near",
        [
            ("reach", "Feels the mouse from", slider(1.0, 400.0, 1.0)),
            ("zoom", "Grows to", slider(0.1, 3.0, 0.01)),
        ],
    ),
    (
        "throw",
        [("friction", "Slows down", slider(0.2, 20.0, 0.1)), ("bounce", "Bounces", slider(0.0, 1.0, 0.01))],
    ),
];

/// The shadow of a text when it says more than its colour.
const SHADOW: [(&str, &str, Means, &str); 4] = [
    ("color", "Shadow of the text", Means::Color, ""),
    ("blur", "Its softness", slider(0.0, 20.0, 0.5), "4"),
    ("x", "Shadow moved right", slider(-20.0, 20.0, 0.5), "0"),
    ("y", "Shadow moved down", slider(-20.0, 20.0, 0.5), "1"),
];

/// What counts when a setting is left out. Empty: it depends on what is in it or around it.
fn default_of(key: &str, sort: &str) -> &'static str {
    let panel = sort == "panel";
    match key {
        "opacity" | "scale" | "border_width" | "text_outline_width" | "damping" => "1",
        "italic" => "false",
        "text_shadow" | "text_outline" => "none",
        "shadow" => "0.5",
        "bounce" => "0.6",
        "friction" => "1.6",
        "reach" => "120",
        "zoom" => "1.5",
        "speed" => "18",
        "size" => match sort {
            "image" => "64",
            "ring" | "arc" => "20",
            _ => "",
        },
        "width" | "height"
            if matches!(
                sort,
                "image"
                    | "window"
                    | "preview"
                    | "icon"
                    | "ring"
                    | "arc"
                    | "bar"
                    | "meter"
                    | "graph"
                    | "slider"
            ) =>
        {
            ""
        }
        "width" | "height" => "fit",
        "padding" => ["0", "12"][panel as usize],
        "gap" => ["6", "10"][panel as usize],
        "radius" if panel => "14",
        "radius" if matches!(sort, "meter" | "slider" | "shape") => "",
        "text_size" => "13",
        "text_weight" => "400",
        "thickness" => "3",
        "from" => "-135",
        "to" => "135",
        "line" if sort == "graph" => "1.5",
        "knob" => "16",
        "place" | "align" => "center",
        "text_align" if sort == "field" => "left",
        "text_align" => "center",
        "margin" => "8",
        "x" | "y" | "rotate" | "radius" | "line" | "letter_spacing" | "delay" | "stagger" => "0",
        _ => "",
    }
}

/// Which settings there are for a panel and for each kind of part, from the reader.
static KNOWN: LazyLock<Vec<(String, String)>> = LazyLock::new(crate::known_settings);

fn has(sort: &str, key: &str) -> bool {
    let section = if sort == "panel" { "panel.p".into() } else { format!("part.{sort}") };
    KNOWN.iter().any(|(s, k)| *s == section && k == key)
}

fn table<'a, 's>(doc: &'a DeTable<'s>, path: &[String]) -> Option<&'a DeTable<'s>> {
    match find(doc, path)?.get_ref() {
        DeValue::Table(t) => Some(t),
        _ => None,
    }
}

/// The names in a group, in the order of the file.
fn names(t: &DeTable) -> Vec<String> {
    let mut all: Vec<_> = t.iter().map(|(k, _)| (k.span().start, k.get_ref().to_string())).collect();
    all.sort();
    all.into_iter().map(|n| n.1).collect()
}

fn with(path: &[String], more: &str) -> Vec<String> {
    path.iter().cloned().chain([more.to_string()]).collect()
}

/// Everything that has settings here, in the order of the file: first the colours and the springs.
pub fn things(src: &str) -> Vec<Thing> {
    let Ok(doc) = DeTable::parse(src) else { return vec![] };
    let doc = doc.get_ref();
    let mut out = vec![];
    for (key, name, kind) in [("colors", THEME, "whole skin"), ("springs", "Springs", "whole skin")] {
        if table(doc, &[key.into()]).is_some_and(|t| !t.is_empty()) {
            out.push(Thing { path: vec![key.into()], name: name.into(), kind: kind.into() });
        }
    }
    let mut rest = vec![];
    for group in ["panel", "part"] {
        let group = [group.to_string()];
        for (k, _) in table(doc, &group).into_iter().flatten() {
            let path = with(&group, k.get_ref());
            let sort = if group[0] == "panel" { "Panel".into() } else { word(doc, &path, "type", "text") };
            rest.push((k.span().start, Thing { path, name: k.get_ref().to_string(), kind: sort }));
        }
    }
    rest.sort_by_key(|r| r.0);
    out.extend(rest.into_iter().map(|r| r.1));
    out
}

fn word(doc: &DeTable, path: &[String], key: &str, otherwise: &str) -> String {
    let v = find(doc, &with(path, key)).and_then(|v| v.get_ref().as_str());
    v.unwrap_or(otherwise).to_string()
}

struct Page<'a, 's> {
    src: &'a str,
    doc: &'a DeTable<'s>,
    out: Vec<Knob>,
}

impl Page<'_, '_> {
    fn add(&mut self, path: Vec<String>, label: &str, group: &str, means: Means, default: &str) {
        let v = find(self.doc, &path);
        let shown = match v.map(|v| v.get_ref()) {
            None => default.into(),
            Some(DeValue::String(s)) => s.to_string(),
            Some(DeValue::Integer(i)) => i.as_str().parse().map(number).unwrap_or_default(),
            Some(DeValue::Float(f)) => f.as_str().parse().map(number).unwrap_or_default(),
            Some(DeValue::Boolean(b)) => b.to_string(),
            Some(DeValue::Table(_)) => "its own".into(),
            Some(_) => String::new(),
        };
        let written = v.map(|v| self.src[v.span()].to_string());
        self.out.push(Knob { path, label: label.into(), group: group.into(), means, written, shown });
    }

    /// The settings of one section. `all`: also those that are not set yet. `heading` takes the place of the
    /// usual ones.
    fn section(&mut self, path: &[String], sort: &str, all: bool, heading: Option<&str>) {
        for (key, label, group, means) in ALL {
            let at = with(path, key);
            let v = find(self.doc, &at).map(|v| v.get_ref());
            // Only a drawing takes a colour, not a photo.
            let photo = sort == "image" && key == "color" && !is_drawing(&word(self.doc, path, "file", ""));
            if !has(sort, key) || v.is_none() && (!all || photo) {
                continue;
            }
            // Two names for the same thing: only the one that is used.
            let there = |k: &str| find(self.doc, &with(path, k)).is_some();
            if key == "size" && v.is_none() && (there("width") || there("height")) {
                continue;
            }
            if key == "text_outline_width" && v.is_none() && !there("text_outline") {
                continue;
            }
            let group = heading.unwrap_or(group);
            let sides: &[&str] = match (key, v) {
                ("background" | "border", Some(DeValue::Array(_))) => &["top", "bottom"],
                ("padding", Some(DeValue::Array(a))) if a.len() == 2 => &["above, below", "left, right"],
                ("padding", Some(DeValue::Array(_))) => &["above", "right", "below", "left"],
                ("text_shadow", Some(DeValue::Table(_))) => {
                    for (key, label, means, default) in SHADOW {
                        self.add(with(&at, key), label, group, means, default);
                    }
                    &[]
                }
                _ => {
                    self.add(at, label, group, means, default_of(key, sort));
                    &[]
                }
            };
            for (i, side) in sides.iter().enumerate() {
                let at = with(&with(path, key), &i.to_string());
                self.add(at, &format!("{label}, {side}"), group, means, "");
            }
        }
        for (key, inside) in NESTED {
            let at = with(path, key);
            if table(self.doc, &at).is_some() {
                for (key, label, means) in inside {
                    self.add(with(&at, key), label, heading.unwrap_or(MOVES), means, default_of(key, ""));
                }
            }
        }
    }
}

/// All that can be changed about one thing. States have only what they set, below the rest.
pub fn knobs(src: &str, thing: &[String]) -> Vec<Knob> {
    DeTable::parse(src).map(|doc| of(src, doc.get_ref(), thing)).unwrap_or_default()
}

/// The things that have a setting of this topic in the file, which is what one looks for first. The rest of what they
/// could have is in [`Topic::All`].
pub fn things_with(src: &str, topic: Topic) -> Vec<Thing> {
    let Ok(doc) = DeTable::parse(src) else { return vec![] };
    let mut all = things(src);
    all.retain(|t| {
        let its = || of(src, doc.get_ref(), &t.path);
        topic == Topic::All || topic.of(&its()).iter().any(|k| k.written.is_some())
    });
    all
}

fn of(src: &str, doc: &DeTable, thing: &[String]) -> Vec<Knob> {
    let mut page = Page { src, doc, out: vec![] };
    let Some(its) = table(doc, thing) else { return vec![] };
    match thing[0].as_str() {
        "colors" => {
            let mut all = names(its);
            all.sort_by_key(|n| words::color_rank(n));
            for name in &all {
                page.add(with(thing, name), &words::color(name, &all), "", Means::Color, "");
            }
        }
        "springs" => {
            for name in names(its) {
                for (key, label, means) in [SPEED, DAMPING] {
                    let path = with(&with(thing, &name), key);
                    page.add(path, label, &name, means, default_of(key, ""));
                }
            }
        }
        group => {
            let sort = if group == "panel" { "panel".into() } else { word(doc, thing, "type", "text") };
            let sort = match (&sort[..], &word(doc, thing, "shape", "")[..]) {
                ("meter", shape @ ("ring" | "arc")) => shape.into(),
                ("shape", "figure") => "figure".into(),
                _ => sort,
            };
            page.section(thing, &sort, true, None);
            for key in ["when", "glide"] {
                let at = with(thing, key);
                for state in table(doc, &at).map(names).unwrap_or_default() {
                    let heading = match (key, &state[..]) {
                        ("glide", s) => format!("Highlight: {s}"),
                        (_, "new") => "As it appears".into(),
                        (_, "gone") => "As it leaves".into(),
                        (_, s) => format!("When {s}"),
                    };
                    page.section(&with(&at, &state), &sort, false, Some(&heading));
                }
            }
        }
    }
    page.out
}

const PLACE: [&str; 11] = [
    "top left",
    "top",
    "top right",
    "left",
    "center",
    "right",
    "bottom left",
    "bottom",
    "bottom right",
    "free",
    "mouse",
];

/// The words that a setting can have.
pub fn choices(src: &str, path: &[String]) -> Vec<String> {
    let Ok(doc) = DeTable::parse(src) else { return vec![] };
    let all = |key: &str| table(doc.get_ref(), &[key.into()]).map(names).unwrap_or_default();
    let words = |w: &[&str]| w.iter().map(|w| w.to_string()).collect::<Vec<_>>();
    match path.last().map(String::as_str) {
        Some("place") => {
            let others = all("panel").into_iter().filter(|p| Some(p) != path.get(1));
            words(&PLACE).into_iter().chain(others.map(|p| format!("beside {p}"))).collect()
        }
        Some("align") => [words(&PLACE[..9]), words(&["fill"])].concat(),
        Some("text_align") => {
            let text = path.get(..2).is_some_and(|p| word(doc.get_ref(), p, "type", "text") == "text");
            let sides = ["left", "center", "right", "justify"];
            words(&sides[..if text { 4 } else { 3 }])
        }
        Some("italic") => words(&["true", "false"]),
        Some("move") => [all("springs"), words(&["none"])].concat(),
        _ => vec![],
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::write;

    const SKINS: [&str; 9] = [
        include_str!("../../../skins/starter/skin.toml"),
        include_str!("../../../skins/bubble/skin.toml"),
        include_str!("../../../skins/dock/skin.toml"),
        include_str!("../../../skins/toss/skin.toml"),
        include_str!("../../../skins/notes/skin.toml"),
        include_str!("../../../skins/quick/skin.toml"),
        include_str!("../../../skins/launcher/skin.toml"),
        include_str!("../../../skins/tuck/skin.toml"),
        include_str!("../../../skins/player/skin.toml"),
    ];

    fn path(p: &str) -> Vec<String> {
        p.split('/').map(String::from).collect()
    }
    fn get(all: &[Knob], p: &str) -> Knob {
        let found = all.iter().find(|k| k.path == path(p));
        found
            .unwrap_or_else(|| panic!("no {p} in {:?}", all.iter().map(|k| &k.path).collect::<Vec<_>>()))
            .clone()
    }

    #[test]
    fn letters_can_be_slanted_and_have_a_shadow() {
        let src =
            "[panel.p]\ncontent = ['t']\n[part.t]\ntext = 'x'\ntext_shadow = { color = '#000', blur = 6 }\n";
        let t = path("part/t");
        let all = knobs(src, &t);
        let one = |last: &str| all.iter().find(|k| k.path.last().unwrap() == last);
        let italic = one("italic").unwrap();
        assert_eq!((&italic.shown[..], italic.literal("true")), ("false", "true".into()));
        let made = write::set(src, &italic.path, &italic.literal("true")).unwrap();
        assert_eq!(crate::parse(&made).unwrap().parts[0].base.italic, Some(true), "{made}");
        let shadow = |last: &str| {
            all.iter().find(|k| k.path == [&t[..], &path(&format!("text_shadow/{last}"))].concat()).unwrap()
        };
        assert!(shadow("blur").optional() && !shadow("color").optional());
        assert!(
            one("text_outline").is_some() && one("text_outline_width").is_none(),
            "no line, no thickness"
        );
        let side = path("part/t/text_align");
        assert_eq!(choices(src, &side).last().unwrap(), "justify");
        assert_eq!(choices("[part.t]\ntype = 'field'\nvalue = 'my.x'\n", &side).last().unwrap(), "right");
    }

    #[test]
    fn the_starter_skin_as_the_editor_sees_it() {
        let src = SKINS[0];
        let all = things(src);
        let first: Vec<_> = all.iter().take(4).map(|t| (&t.name[..], &t.kind[..])).collect();
        assert_eq!(first[2..], [("bar", "Panel"), ("apps", "list")]);
        let bar = knobs(src, &path("panel/bar"));
        assert_eq!(get(&bar, "panel/bar/height").shown, "44");
        assert_eq!(get(&bar, "panel/bar/padding/1").label, "Space inside, left, right");
        // Not in the file, so it shows what counts.
        let width = get(&bar, "panel/bar/width");
        assert_eq!((width.written, &width.shown[..]), (None, "fit"));
        assert!(!bar.iter().any(|k| k.path.last().unwrap() == "align"));
        let app = knobs(src, &path("part/app"));
        let pressed = get(&app, "part/app/when/pressed/scale");
        assert_eq!((&pressed.group[..], &pressed.shown[..]), ("When pressed", "0.86"));
        assert!(!app.iter().any(|k| k.path == path("part/app/when/pressed/width")));
        assert_eq!(get(&knobs(src, &path("springs")), "springs/press/speed").group, "press");
        assert_eq!(choices(src, &path("part/app/move")), ["panel", "part", "glide", "press", "none"]);
        assert!(choices(SKINS[1], &path("panel/today/place")).contains(&"beside bar".to_string()));
    }

    /// Whatever the editor offers can be done, in every skin that comes with the program.
    #[test]
    fn every_knob_of_every_skin_turns() {
        for src in SKINS {
            for k in things(src).iter().flat_map(|t| knobs(src, &t.path)) {
                let new = match k.means {
                    Means::Slider { lo, hi, .. } => number(lo + (hi - lo) * 0.25),
                    Means::Color => "#12345678".into(),
                    Means::Choice => match choices(src, &k.path) {
                        all if k.path.last().unwrap() == "place" => all[0].clone(),
                        all => all.last().unwrap().clone(),
                    },
                };
                let out = write::set(src, &k.path, &k.literal(&new)).unwrap_or_else(|e| panic!("{k:?}: {e}"));
                // Only `place` can be wrong for other reasons, such as `drag`, which needs a free one.
                if let Err(e) = crate::parse(&out) {
                    assert_eq!(k.path.last().unwrap(), "place", "{k:?}: {e}");
                }
                let comments = |s: &str| s.matches('#').count() - s.matches("\"#").count();
                assert_eq!(comments(&out), comments(src), "{k:?}");
                assert!(out.lines().count() - src.lines().count() <= 1);
                if k.optional() {
                    let out = write::remove(src, &k.path).unwrap_or_else(|e| panic!("{k:?}: {e}"));
                    assert_eq!(comments(&out), comments(src), "{k:?}");
                }
            }
        }
    }

    #[test]
    fn typed_values() {
        let all = knobs(SKINS[0], &path("panel/bar"));
        let height = get(&all, "panel/bar/height");
        let typed = |t| height.literal(t);
        assert_eq!([typed("50"), typed(" 1.50 "), typed("fit")], ["50", "1.5", "\"fit\""]);
        assert_eq!(get(&all, "panel/bar/background").literal("#123"), "\"#123\"");
        assert_eq!([number(-0.0001), number(2.0), number(0.12345)], ["0", "2", "0.123"]);
    }
}
