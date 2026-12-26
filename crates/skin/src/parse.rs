//! From the text of a skin file to a [`Skin`]. All defaults and limits of the format are here.
use crate::model::*;
use crate::reader::{Problems, Reader, Section};
use crate::template::Template;
use smooth_motion::Spring;
use smooth_shapes::color::{Color, rgb};
use std::collections::HashSet;
use toml::Spanned;
use toml::de::{DeTable, DeValue};

const MOST_ITEMS: usize = 64;
const TYPES: &str = "\"text\", \"meter\", \"apps\", \"line\" or \"space\"";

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
    read_colors(&mut rd, doc.get_ref());
    let skin = read_skin(&rd, doc.get_ref());
    match rd.problems() {
        Some(p) => Err(p),
        None => Ok(skin),
    }
}

/// Every setting the format has, as (section, name). Used to check that the guide is complete.
pub fn known_settings() -> Vec<(String, String)> {
    let src = "[[items]]\ntype='text'\n[[items]]\ntype='meter'\n[[items]]\ntype='apps'\n\
               [[items]]\ntype='line'\n[[items]]\ntype='space'\n";
    let rd = Reader::new(src);
    if let Ok(doc) = DeTable::parse(src) {
        read_skin(&rd, doc.get_ref());
    }
    let mut all = rd.asked();
    all.sort();
    all.dedup();
    all
}

/// Colours may refer to colours defined above them.
fn read_colors<'s>(rd: &mut Reader<'s>, doc: &DeTable<'s>) {
    let Some(DeValue::Table(t)) = doc.get("colors").map(Spanned::get_ref) else { return };
    let mut in_order: Vec<_> = t.iter().collect();
    in_order.sort_by_key(|(k, _)| k.span().start);
    for (k, v) in in_order {
        let name = k.get_ref().as_ref();
        if name == "none" || name.starts_with('#') {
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

fn read_skin<'s>(rd: &Reader<'s>, doc: &DeTable<'s>) -> Skin {
    let top = Section::new(rd, "", 0, Some(doc));
    let name = top.text("name").map_or("Unnamed", |t| t.0).to_string();
    if let Some(v) = top.get("format") {
        top.as_number("format", v, 1.0..=1.0);
    }
    top.sub("colors");
    let (bar, look) = read_bar(top.sub("bar"));
    let springs = read_springs(top.sub("springs"));
    let data = top.sub("data");
    let load_every = data.number("load_every", 2.0, 0.5..=60.0);
    data.finish();
    let items = read_items(rd, &top, look);
    top.finish();
    Skin { name, bar, springs, load_every, items }
}

fn read_look(s: &Section, base: TextLook) -> TextLook {
    TextLook {
        size: s.number("text_size", base.size, 6.0..=96.0),
        weight: s.number("text_weight", base.weight as f32, 100.0..=900.0).round() as u16,
        color: s.color("text_color", base.color),
    }
}

fn read_bar(s: Section) -> (Bar, TextLook) {
    let look = read_look(&s, TextLook { size: 13.0, weight: 400, color: rgb(0xf4f4f6) });
    let align = [("start", Align::Start), ("center", Align::Center), ("end", Align::End)];
    let edges = [("top", Edge::Top), ("bottom", Edge::Bottom), ("left", Edge::Left), ("right", Edge::Right)];
    let length = match s.get("length") {
        None => Length::Fit,
        Some(v) => match v.get_ref() {
            DeValue::String(t) if t == "fit" => Length::Fit,
            DeValue::String(t) if t == "fill" => Length::Fill,
            DeValue::String(_) => {
                s.rd.report(v.span().start, "length must be \"fit\", \"fill\" or a number");
                Length::Fit
            }
            _ => s.as_number("length", v, 40.0..=16000.0).map_or(Length::Fit, Length::Fixed),
        },
    };
    let bar = Bar {
        edge: s.choice("edge", Edge::Bottom, &edges),
        screens: s.choice(
            "screens",
            Screens::Primary,
            &[("primary", Screens::Primary), ("all", Screens::All)],
        ),
        length,
        align: s.choice("align", Align::Center, &align),
        thickness: s.number("thickness", 44.0, 16.0..=400.0),
        margin: s.number("margin", 8.0, 0.0..=400.0),
        padding: s.number("padding", 10.0, 0.0..=200.0),
        gap: s.number("gap", 10.0, 0.0..=200.0),
        radius: s.number("radius", 14.0, 0.0..=200.0),
        background: s.colors("background", (rgb(0x16161c).alpha(0.8), rgb(0x16161c).alpha(0.8))),
        backdrop: s.choice("backdrop", Backdrop::Blur, &[("blur", Backdrop::Blur), ("none", Backdrop::None)]),
        border: s.color("border", Color::WHITE.alpha(0.16)),
        shadow: s.number("shadow", 0.5, 0.0..=1.0),
        font: s.text("font").map_or("", |t| t.0).to_string(),
    };
    s.finish();
    (bar, look)
}

fn read_springs(s: Section) -> Springs {
    let one = |key: &'static str, speed: f32, damping: f32| {
        let s = s.sub(key);
        let spring =
            Spring::new(s.number("speed", speed, 1.0..=200.0), s.number("damping", damping, 0.1..=4.0));
        s.finish();
        spring
    };
    let springs = Springs {
        bar: one("bar", 15.0, 0.78),
        items: one("items", 18.0, 0.8),
        highlight: one("highlight", 22.0, 0.82),
        press: one("press", 32.0, 0.6),
    };
    s.finish();
    springs
}

fn read_items<'s>(rd: &Reader<'s>, top: &Section<'_, 's>, look: TextLook) -> Vec<Item> {
    let Some(v) = top.get("items") else { return vec![] };
    let DeValue::Array(list) = v.get_ref() else {
        rd.report(v.span().start, "items must be a list. Start each item with a line [[items]]");
        return vec![];
    };
    if list.len() > MOST_ITEMS {
        rd.report(v.span().start, format!("a bar can have at most {MOST_ITEMS} items"));
        return vec![];
    }
    let (mut out, mut ids, mut apps) = (vec![], HashSet::new(), 0);
    for e in list.iter() {
        let at = e.span().start;
        let DeValue::Table(t) = e.get_ref() else {
            rd.report(at, "an item must be a group of settings that starts with a line [[items]]");
            continue;
        };
        let kind_name = t.get("type").and_then(|v| v.get_ref().as_str()).unwrap_or("");
        let s = Section::new(rd, &format!("items: {kind_name}"), at, Some(t));
        let had_type = s.text("type");
        let id = s.text("id");
        let kind = match kind_name {
            "text" => read_text(&s, look),
            "meter" => read_meter(&s, look),
            "apps" => {
                apps += 1;
                if apps > 1 {
                    rd.report(at, "a bar can have only one item of type \"apps\"");
                }
                read_apps(&s, look)
            }
            "line" => ItemKind::Line(LineItem {
                length: s.number("length", 18.0, 1.0..=400.0),
                thickness: s.number("thickness", 1.0, 0.5..=40.0),
                color: s.color("color", Color::WHITE.alpha(0.16)),
            }),
            "space" => ItemKind::Space(match s.get("size") {
                None => None,
                Some(v) if v.get_ref().as_str() == Some("flex") => None,
                Some(v) if v.get_ref().is_str() => {
                    rd.report(v.span().start, "size must be \"flex\" or a number");
                    None
                }
                Some(v) => s.as_number("size", v, 0.0..=4000.0),
            }),
            other => {
                match had_type {
                    Some((_, at)) => rd.report(at, format!("type must be {TYPES}, not \"{other}\"")),
                    None if t.get("type").is_none() => {
                        rd.report(at, format!("this item needs a type: {TYPES}"))
                    }
                    None => {}
                }
                continue;
            }
        };
        s.finish();
        // Without a name of its own an item is, say, the second text.
        let count = out.iter().filter(|i: &&Item| i.id.starts_with(&format!("{kind_name}#"))).count();
        let id = match id {
            Some((name, at)) => {
                if name.is_empty() || name.contains('#') || !ids.insert(name.to_string()) {
                    rd.report(at, format!("id \"{name}\" must be used once, not be empty and not contain #"));
                }
                name.to_string()
            }
            None => format!("{kind_name}#{count}"),
        };
        out.push(Item { id, kind });
    }
    out
}

fn template(s: &Section, key: &'static str) -> Option<Template> {
    let (t, at) = s.text(key)?;
    Template::parse(t).map_err(|e| s.rd.report(at, format!("{key}: {e}"))).ok()
}

fn read_text(s: &Section, look: TextLook) -> ItemKind {
    let text = template(s, "text");
    let known = s.entries().any(|(k, ..)| k == "text");
    if !known {
        s.rd.report(s.at, "a text item needs text, such as text = \"{time:HH:mm}\"");
    }
    ItemKind::Text(TextItem {
        text: text.unwrap_or_else(|| Template::parse("").expect("empty text is valid")),
        look: read_look(s, look),
        align: s.choice(
            "align",
            Align::Center,
            &[("start", Align::Start), ("center", Align::Center), ("end", Align::End)],
        ),
        min_width: s.number("min_width", 0.0, 0.0..=4000.0),
    })
}

fn read_meter(s: &Section, look: TextLook) -> ItemKind {
    let value =
        s.choice("value", MeterValue::Cpu, &[("cpu", MeterValue::Cpu), ("memory", MeterValue::Memory)]);
    let shape = s.choice("shape", MeterShape::Bar, &[("bar", MeterShape::Bar), ("ring", MeterShape::Ring)]);
    let ring = shape == MeterShape::Ring;
    ItemKind::Meter(MeterItem {
        value,
        shape,
        label: template(s, "label"),
        label_width: s.number("label_width", 0.0, 0.0..=1000.0),
        look: read_look(s, look),
        length: s.number("length", if ring { 20.0 } else { 48.0 }, 4.0..=1000.0),
        thickness: s.number("thickness", if ring { 3.0 } else { 4.0 }, 1.0..=200.0),
        fill: s.color("fill", rgb(0x7aa2f7)),
        track: s.color("track", Color::WHITE.alpha(0.14)),
    })
}

fn read_apps(s: &Section, look: TextLook) -> ItemKind {
    ItemKind::Apps(AppsItem {
        icon_size: s.number("icon_size", 24.0, 8.0..=256.0),
        padding: s.number("padding", 6.0, 0.0..=100.0),
        gap: s.number("gap", 2.0, 0.0..=100.0),
        radius: s.number("radius", 8.0, 0.0..=200.0),
        labels: s.flag("labels", false),
        label_width: s.number("label_width", 120.0, 20.0..=1000.0),
        look: read_look(s, look),
        hover: s.color("hover", Color::WHITE.alpha(0.10)),
        active: s.color("active", Color::WHITE.alpha(0.14)),
        indicator: s.color("indicator", rgb(0x7aa2f7)),
        minimised_opacity: s.number("minimised_opacity", 0.5, 0.05..=1.0),
    })
}
