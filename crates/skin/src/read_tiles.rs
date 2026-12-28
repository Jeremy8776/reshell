//! Reads `[windows.name]`: how a skin arranges the windows of other programs.
use crate::read::named;
use crate::read_props::movement;
use crate::reader::{Reader, Section};
use crate::skin::{Screens, Skin};
use crate::tiles::*;
use smooth_motion::Spring;
use smooth_shapes::color::rgb;
use std::collections::BTreeMap;
use toml::de::DeValue;

/// Every screen can have one of its own.
const MOST: usize = 16;
/// Columns or rows.
const MOST_CELLS: usize = 12;

/// `screens` reads that setting as for a panel. With the place of each in the file.
pub fn read(
    all: &Section,
    screens: fn(&Section) -> Option<Screens>,
    springs: &BTreeMap<&str, Spring>,
) -> Vec<(Arrangement, usize)> {
    let mut out = vec![];
    for (name, span, v) in all.in_order() {
        if !named(all, name, span.start) {
            continue;
        }
        let DeValue::Table(t) = v.get_ref() else {
            all.wrong(name, v, "an arrangement of windows, written as [windows.name]");
            continue;
        };
        if out.len() == MOST {
            all.rd.report(span.start, format!("a skin can have at most {MOST} arrangements of windows"));
            break;
        }
        let s = Section::new(all.rd, &format!("windows.{name}"), span.start, Some(t));
        let way = way(&s);
        let holds = [("shift", Hold::Shift), ("ctrl", Hold::Ctrl), ("none", Hold::None)];
        let color = s
            .text("color")
            .and_then(|(t, at)| s.rd.parse_color(t).map_err(|e| s.rd.report(at, format!("color: {e}"))).ok());
        let made = Arrangement {
            name: name.into(),
            screens: screens(&s).unwrap_or(Screens::Primary),
            gap: s.number("gap", 0.0..=200.0).unwrap_or(8.0),
            margin: s.number("margin", 0.0..=400.0).unwrap_or(8.0),
            hold: s.choice("hold", &holds).unwrap_or(Hold::Shift),
            color: color.unwrap_or(rgb(0x7aa2f7)),
            radius: s.number("radius", 0.0..=100.0).unwrap_or(8.0),
            moves: movement(&s, springs).and_then(|m| m.0),
            way: way.unwrap_or(Way::Layout { form: Form::Columns, most: 1 }),
        };
        s.finish();
        out.push((made, span.start));
    }
    out
}

/// `None` is reported.
fn way(s: &Section) -> Option<Way> {
    #[derive(Clone, Copy)]
    enum Named {
        Columns,
        Rows,
        Grid,
        Main,
    }
    if s.has("zones") == s.has("layout") {
        s.rd.report(
            s.at,
            "windows need either zones = [\"left right\"] to drop them into, or layout = \"main\" to be \
             arranged by themselves",
        );
        // They belong to one of the two, so nothing more is wrong with them.
        for k in ["zones", "layout", "wide", "high", "share", "most"] {
            s.get(k);
        }
        return None;
    }
    if s.has("zones") {
        let drawing = s.texts("zones")?;
        let texts: Vec<&str> = drawing.iter().map(|d| d.0).collect();
        let made = Zones::parse(&texts)
            .map_err(|(row, e)| s.rd.report(drawing.get(row).map_or(s.at, |d| d.1), e))
            .ok();
        let (columns, rows) = (texts.first().map_or(0, |r| r.split_whitespace().count()), texts.len());
        if columns > MOST_CELLS || rows > MOST_CELLS {
            s.rd.report(s.at, format!("zones can have at most {MOST_CELLS} columns and {MOST_CELLS} rows"));
        }
        let (wide, high) = (shares(s, "wide", columns, "column"), shares(s, "high", rows, "row"));
        return Some(Way::Zones(Zones { all: made?, wide, high }));
    }
    let forms =
        [("columns", Named::Columns), ("rows", Named::Rows), ("grid", Named::Grid), ("main", Named::Main)];
    let form = match s.choice("layout", &forms)? {
        Named::Columns => Form::Columns,
        Named::Rows => Form::Rows,
        Named::Grid => Form::Grid,
        Named::Main => Form::Main(s.number("share", 0.1..=0.9).unwrap_or(0.6)),
    };
    let most = s.number("most", 1.0..=16.0).unwrap_or(4.0) as usize;
    Some(Way::Layout { form, most })
}

/// One number for each column or row. Without them all are the same.
fn shares(s: &Section, key: &'static str, n: usize, what: &str) -> Vec<f32> {
    let Some(v) = s.get(key) else { return vec![1.0; n] };
    let DeValue::Array(list) = v.get_ref() else {
        s.wrong(key, v, "a list of numbers, such as [1, 2]");
        return vec![1.0; n];
    };
    if list.len() != n {
        let is = list.len();
        s.rd.report(v.span().start, format!("{key} needs one number for each {what}: {n}, not {is}"));
        return vec![1.0; n];
    }
    list.iter().map(|e| s.as_number(key, e, 0.05..=100.0).unwrap_or(1.0)).collect()
}

/// Moving windows needs permission.
pub fn check(rd: &Reader, skin: &Skin, at: &[usize]) {
    if let Some(at) = at.first().filter(|_| !skin.asks.windows) {
        rd.report(*at, "this needs permission: add windows = true under [permissions]");
    }
}
