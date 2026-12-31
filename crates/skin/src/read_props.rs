//! Reads the settings a state can change. The names and limits of all of them are here. What makes no
//! sense for a kind of part is not known there, so using it is reported like a typing mistake.
use crate::props::*;
use crate::reader::{Section, did_you_mean};
use crate::value::Name;
use smooth_motion::Spring;
use smooth_shapes::color::Color;
use std::collections::BTreeMap;
use std::rc::Rc;
use toml::de::DeValue;

/// What the settings are for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Sort {
    Panel,
    Text,
    Line,
    Grid,
    Stack,
    List,
    Icon,
    Image,
    Window,
    Preview,
    Shape,
    Figure,
    Bar,
    Ring,
    Arc,
    Graph,
    Slider,
    Field,
    Space,
    /// The highlight that travels between children.
    Glide,
}

/// What a name in the file can point at.
pub struct Names<'a> {
    pub panels: Vec<&'a str>,
    pub parts: Vec<&'a str>,
    pub springs: BTreeMap<&'a str, Spring>,
}

impl Names<'_> {
    pub fn part(&self, s: &Section, (name, at): (&str, usize)) -> Option<usize> {
        find(s, name, at, &self.parts, "part")
    }
    /// The parts in a `content`. A name that no part has is left out, and that is told without refusing the file.
    pub fn held(&self, s: &Section, all: &[(&str, usize)]) -> Rc<[usize]> {
        let known = |name: &str| self.parts.iter().position(|n| *n == name);
        let find = |(name, at): &(&str, usize)| {
            known(name).or_else(|| {
                s.rd.leave_out(*at, name);
                None
            })
        };
        all.iter().filter_map(find).collect()
    }
    pub fn panel(&self, s: &Section, (name, at): (&str, usize)) -> Option<usize> {
        find(s, name, at, &self.panels, "panel")
    }
}

fn find(s: &Section, name: &str, at: usize, all: &[&str], what: &str) -> Option<usize> {
    let i = all.iter().position(|n| *n == name);
    if i.is_none() {
        let hint = did_you_mean(name, all.iter().copied());
        s.rd.report(at, format!("there is no [{what}.{name}]{hint}"));
    }
    i
}

/// Sizes and places can be larger than any screen, but not absurd.
const FAR: f32 = 16000.0;

pub fn read(s: &Section, sort: Sort, names: &Names) -> Props {
    use Sort::*;
    let is = |all: &[Sort]| all.contains(&sort);
    let mut p = Props::default();
    let holder = is(&[Panel, Line, Grid, Stack, List]);
    let letters = is(&[Text, Field]) || holder;

    p.opacity = num(s, "opacity", 0.0, 1.0);
    p.movement = movement(s, &names.springs);
    p.radius = num(s, "radius", 0.0, 4000.0);
    p.background = paints(s, "background");
    p.border = match s.get("border").map(|v| v.get_ref()) {
        Some(DeValue::Array(_)) => paints(s, "border").map(|(a, b)| (a, Some(b))),
        _ => paint(s, "border").map(|c| (c, None)),
    };
    p.border_width = s.number("border_width", 0.0..=40.0);
    if sort == Glide {
        return p;
    }
    p.delay = s.number("delay", 0.0..=10000.0);
    if sort == Space {
        p.width = size(s, "size", "flex");
        return p;
    }
    if is(&[Icon, Image, Shape, Figure, Ring, Arc]) {
        p.width = size(s, "size", "fill");
        p.height = p.width.clone();
    }
    p.width = size(s, "width", "fill").or(p.width);
    p.height = size(s, "height", "fill").or(p.height);
    p.x = num(s, "x", -FAR, FAR);
    p.y = num(s, "y", -FAR, FAR);
    p.scale = num(s, "scale", 0.0, 10.0);
    p.rotate = num(s, "rotate", -3600.0, 3600.0);
    p.label = s.template("label");
    p.padding = padding(s);
    if sort == Panel {
        panel(s, names, &mut p);
    } else {
        p.align = align(s, "align");
        p.near = near(s);
        p.mouse = s.flag("mouse");
    }
    if holder {
        p.gap = s.number("gap", 0.0..=1000.0);
        p.stagger = s.number("stagger", 0.0..=2000.0);
    }
    if is(&[Line, Grid, List]) {
        p.scroll = s.flag("scroll");
        p.most_height = s.number("most_height", 1.0..=10000.0);
        p.bar = paint(s, "bar");
    }
    if holder && sort != List {
        p.content = s.texts("content").map(|all| names.held(s, &all));
    }
    if is(&[Grid, List, Panel]) {
        p.columns = match s.get("columns").map(|v| v.get_ref()) {
            Some(DeValue::String(t)) if t == "fit" => Some(AS_FIT),
            _ => s.number("columns", 1.0..=100.0).map(f32::round),
        };
    }
    if letters {
        p.text_size = s.number("text_size", 6.0..=400.0);
        p.text_weight = s.number("text_weight", 100.0..=900.0).map(|w| w.round() as u16);
        crate::lettering::read(s, &mut p, sort == Field);
    }
    if letters || is(&[Icon, Image]) {
        p.color = paint(s, if sort == Panel { "text_color" } else { "color" });
    }
    if sort == Field {
        p.text_align = s.choice("text_align", &SIDES[..3]);
    }
    if sort == Text {
        p.text_align = s.choice("text_align", &TEXT_SIDES);
        p.text = s.template("text");
        p.wrap = s.flag("wrap");
    }
    if is(&[Text, Line]) {
        p.shrink = s.flag("shrink");
    }
    if is(&[Line, Grid, Stack, List]) {
        p.pull = s.flag("pull");
    }
    if is(&[Line, Grid, Stack, List, Field]) {
        p.least_width = s.number("least_width", 20.0..=800.0);
    }
    if sort == Field {
        p.placeholder = s.template("placeholder");
    }
    if sort == Icon {
        p.symbol = symbol(s);
    }
    if sort == Image {
        p.file = file(s);
    }
    if is(&[Bar, Ring, Arc, Slider, Graph]) {
        p.fill = paint(s, "fill");
    }
    if sort == Graph {
        p.fills = fills(s);
    }
    if is(&[Ring, Arc]) {
        p.thickness = s.number("thickness", 0.5..=200.0);
    }
    if sort == Slider {
        p.knob = s.number("knob", 0.0..=200.0);
    }
    if is(&[Figure, Graph]) {
        p.line = s.number("line", 0.0..=100.0);
    }
    p
}

fn panel(s: &Section, names: &Names, p: &mut Props) {
    p.place = place(s, names);
    p.margin = s.number("margin", 0.0..=2000.0);
    p.shadow = num(s, "shadow", 0.0, 1.0);
    let backdrops = [
        ("blur", Backdrop::Blur),
        ("frost", Backdrop::Frost),
        ("bent", Backdrop::Bent),
        ("none", Backdrop::None),
    ];
    p.backdrop = s.choice("backdrop", &backdrops);
    p.clip = s.flag("clip");
}

/// A setting that is nothing but a value, such as `"{my.angle}"`.
fn live(s: &Section, key: &str, text: &str, at: usize) -> Option<Name> {
    if !text.starts_with('{') {
        return None;
    }
    match crate::Template::parse(text) {
        Ok(t) => {
            let only = t.only().cloned();
            if only.is_none() {
                s.rd.report(at, format!("{key} takes one value and nothing else, such as \"{{my.angle}}\""));
            }
            only
        }
        Err(e) => {
            s.rd.report(at, format!("{key}: {e}"));
            None
        }
    }
}

fn num(s: &Section, key: &'static str, lo: f32, hi: f32) -> Option<Num> {
    let v = s.get(key)?;
    match v.get_ref() {
        DeValue::String(t) if t.starts_with('{') => {
            live(s, key, t, v.span().start).map(|n| Num::Live(n, lo, hi))
        }
        _ => s.as_number(key, v, lo..=hi).map(Num::Is),
    }
}

fn size(s: &Section, key: &'static str, all: &str) -> Option<Size> {
    let v = s.get(key)?;
    match v.get_ref().as_str() {
        Some("fit") if all == "fill" => Some(Size::Fit),
        Some(t) if t == all => Some(Size::Fill),
        Some(t) if !t.starts_with('{') => {
            let fit = if all == "fill" { "\"fit\", " } else { "" };
            s.rd.report(v.span().start, format!("{key} must be {fit}\"{all}\" or a number, not \"{t}\""));
            None
        }
        _ => num(s, key, 0.0, FAR).map(Size::Is),
    }
}

pub(crate) fn color(s: &Section, key: &str, text: &str, at: usize) -> Option<Paint> {
    if text.starts_with('{') {
        return live(s, key, text, at).map(Paint::Live);
    }
    match s.rd.parse_color(text) {
        Ok(c) => Some(Paint::Is(c)),
        Err(e) => {
            s.rd.report(at, format!("{key}: {e}"));
            // A stand-in: the mistake is reported, so the skin is not used.
            Some(Paint::Is(Color::WHITE))
        }
    }
}
pub(crate) fn paint(s: &Section, key: &'static str) -> Option<Paint> {
    let (text, at) = s.text(key)?;
    color(s, key, text, at)
}
/// One colour, or a list of two: top and bottom.
fn paints(s: &Section, key: &'static str) -> Option<(Paint, Paint)> {
    let v = s.get(key)?;
    let DeValue::Array(list) = v.get_ref() else {
        let c = paint(s, key)?;
        return Some((c.clone(), c));
    };
    if list.len() != 2 {
        s.rd.report(v.span().start, format!("{key} must be one colour, or a list of two: top and bottom"));
        return None;
    }
    let mut both = list.iter().map(|e| match e.get_ref() {
        DeValue::String(t) => color(s, key, t, e.span().start),
        _ => {
            s.wrong(key, e, "a colour in \"quotes\"");
            None
        }
    });
    Some((both.next()??, both.next()??))
}

/// One colour for each value of a graph.
fn fills(s: &Section) -> Option<Rc<[Paint]>> {
    let all = s.texts("fills")?;
    if let Some(e) = all.get(crate::graph::MOST_VALUES) {
        s.rd.report(e.1, format!("fills can have at most {} colours", crate::graph::MOST_VALUES));
    }
    Some(all.into_iter().filter_map(|(t, at)| color(s, "fills", t, at)).collect())
}

/// One number for all sides, two for above and below and for left and right, or four, clockwise from the top.
fn padding(s: &Section) -> Option<[f32; 4]> {
    const KEY: &str = "padding";
    let v = s.get(KEY)?;
    let DeValue::Array(list) = v.get_ref() else {
        return s.as_number(KEY, v, 0.0..=1000.0).map(|n| [n; 4]);
    };
    let n: Vec<f32> = list.iter().filter_map(|e| s.as_number(KEY, e, 0.0..=1000.0)).collect();
    match n[..] {
        _ if n.len() != list.len() => None,
        [a, b] => Some([a, b, a, b]),
        [a, b, c, d] => Some([a, b, c, d]),
        _ => {
            s.rd.report(v.span().start, "padding must be one number, two or four");
            None
        }
    }
}

const SIDES: [(&str, Align); 12] = [
    ("left", Align::At(0.0, 0.5)),
    ("center", Align::At(0.5, 0.5)),
    ("right", Align::At(1.0, 0.5)),
    ("top", Align::At(0.5, 0.0)),
    ("bottom", Align::At(0.5, 1.0)),
    ("top left", Align::At(0.0, 0.0)),
    ("top right", Align::At(1.0, 0.0)),
    ("bottom left", Align::At(0.0, 1.0)),
    ("bottom right", Align::At(1.0, 1.0)),
    ("fill", Align::Fill),
    ("start", Align::At(0.0, 0.0)),
    ("end", Align::At(1.0, 1.0)),
];

/// Where the lines of a text begin and end.
const TEXT_SIDES: [(&str, Align); 4] = [SIDES[0], SIDES[1], SIDES[2], ("justify", Align::Fill)];

fn align(s: &Section, key: &'static str) -> Option<Align> {
    s.choice(key, &SIDES)
}

pub fn spring(s: &Section) -> Spring {
    Spring::new(s.number("speed", 1.0..=200.0).unwrap_or(18.0), s.number("damping", 0.1..=4.0).unwrap_or(1.0))
}

pub fn movement(s: &Section, springs: &BTreeMap<&str, Spring>) -> Option<Move> {
    const KEY: &str = "move";
    let v = s.get(KEY)?;
    if let DeValue::Table(t) = v.get_ref() {
        let sub = Section::new(s.rd, &format!("{}.{KEY}", s.name), v.span().start, Some(t));
        let made = spring(&sub);
        sub.finish();
        return Some(Move(Some(made)));
    }
    let (name, at) = s.text(KEY)?;
    if name == "none" {
        return Some(Move(None));
    }
    let found = springs.get(name).copied();
    if found.is_none() {
        let hint = did_you_mean(name, springs.keys().copied());
        s.rd.report(at, format!("there is no \"{name}\" in [springs]{hint}"));
    }
    found.map(|f| Move(Some(f)))
}

fn near(s: &Section) -> Option<Near> {
    if !s.has("near") {
        s.get("near");
        return None;
    }
    let sub = s.sub("near");
    let near = Near {
        reach: sub.number("reach", 1.0..=2000.0).unwrap_or(120.0),
        zoom: sub.number("zoom", 0.1..=5.0).unwrap_or(1.5),
    };
    sub.finish();
    Some(near)
}

/// A character, or its code as the icon list of Windows gives it.
fn symbol(s: &Section) -> Option<char> {
    let (t, at) = s.text("symbol")?;
    let mut it = t.chars();
    if let (Some(c), None) = (it.next(), it.next()) {
        return Some(c);
    }
    let code = u32::from_str_radix(t, 16).ok().and_then(char::from_u32).filter(|_| t.len() <= 5);
    if code.is_none() {
        s.rd.report(at, "symbol must be one character or its code, such as \"E713\"");
    }
    code
}

/// A picture beside the skin file.
fn file(s: &Section) -> Option<String> {
    picture(s, "file", "skin")
}

/// A picture beside the file that names it. Neither a skin nor a theme may reach other folders, or the network.
pub fn picture(s: &Section, name: &'static str, whose: &str) -> Option<String> {
    let (t, at) = s.text(name)?;
    let plain = !t.is_empty()
        && !t.starts_with('.')
        && t.chars().all(|c| c.is_alphanumeric() || matches!(c, ' ' | '-' | '_' | '.'));
    let ends = |e: &str| t.to_lowercase().ends_with(e);
    // A wallpaper is a photo. Only a skin can have drawings.
    let drawing = whose == "skin" && crate::svg::is_drawing(t);
    if !plain || !(drawing || [".png", ".jpg", ".jpeg"].into_iter().any(ends)) {
        let kinds = if whose == "skin" { ".png, .jpg or .svg" } else { ".png or .jpg" };
        let still = if ends(".gif") { ". Pictures that move by themselves are not supported" } else { "" };
        let what =
            format!("{name} must be the name of a {kinds} picture in the folder of the {whose}{still}");
        s.rd.report(at, what);
        return None;
    }
    Some(t.into())
}

fn place(s: &Section, names: &Names) -> Option<Place> {
    let (t, at) = s.text("place")?;
    Some(match t {
        "top" => Place::Edge(Edge::Top),
        "bottom" => Place::Edge(Edge::Bottom),
        "left" => Place::Edge(Edge::Left),
        "right" => Place::Edge(Edge::Right),
        "center" => Place::Spot(0.5, 0.5),
        "top left" => Place::Spot(0.0, 0.0),
        "top right" => Place::Spot(1.0, 0.0),
        "bottom left" => Place::Spot(0.0, 1.0),
        "bottom right" => Place::Spot(1.0, 1.0),
        "mouse" => Place::Mouse,
        "free" => Place::Free,
        _ => {
            let Some(of) = t.strip_prefix("beside ") else {
                s.rd.report(
                    at,
                    format!(
                        "place must be an edge such as \"bottom\", a corner such as \"top left\", \
                         \"center\", \"mouse\", \"free\" or \"beside\" and a panel, not \"{t}\""
                    ),
                );
                return None;
            };
            let (panel, part) = of.trim().split_once('.').map_or((of.trim(), None), |(a, b)| (a, Some(b)));
            let panel = names.panel(s, (panel, at))?;
            if let Some(p) = part {
                names.part(s, (p, at))?;
            }
            Place::Beside { panel, part: part.map(String::from) }
        }
    })
}
