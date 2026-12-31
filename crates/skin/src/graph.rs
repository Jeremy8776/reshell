//! `type = "graph"`: how a value went over time. What it is made of, how it is read, and what it looks like. The samples are
//! in `trail`, the lines in `curve`.
//!
//! Invariant: when a skin has been read, `every` of each graph is a time that makes sense. See [`settle`].
use crate::build::ACCENT;
use crate::check::all_in;
use crate::curve::Plot;
use crate::feed::{Origin, source_of};
use crate::nodes::{plain, still};
use crate::props::Props;
use crate::read::Seen;
use crate::reader::{Reader, Section};
use crate::scene::{Art, Look, Node};
use crate::skin::{Kind, Skin, Source};
use crate::trail::followed;
use crate::tree::Inst;
use crate::value::{Name, Val};
use smooth_shapes::color::Color;
use smooth_shapes::rect;
use toml::de::DeValue;

/// Values in one graph.
pub const MOST_VALUES: usize = 4;
const LINE: f32 = 1.5;
/// How much of its colour an area below a line has.
const AREA: f32 = 0.25;
/// The same for the second value and those after it, when the skin gives them no colours.
const FAINTER: [f32; MOST_VALUES] = [1.0, 0.65, 0.45, 0.3];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Drawn {
    Line,
    Area,
    Bars,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Graph {
    /// One to [`MOST_VALUES`].
    pub values: Vec<Name>,
    pub drawn: Drawn,
    /// So many samples.
    pub keep: usize,
    /// Seconds between two of them.
    pub every: f32,
    pub least: f32,
    /// `None`: the largest one that is shown.
    pub most: Option<f32>,
    /// The skin says nothing about `most`.
    pub usual: bool,
    /// New ones come in on the left.
    pub left: bool,
    pub smooth: bool,
}

pub(crate) fn read(s: &Section) -> Option<Graph> {
    let drawn = [("line", Drawn::Line), ("area", Drawn::Area), ("bars", Drawn::Bars)];
    let drawn = s.choice("shape", &drawn).unwrap_or(Drawn::Line);
    let keep = s.number("keep", 10.0..=600.0).unwrap_or(60.0).round() as usize;
    let every = s.number("every", 0.5..=3600.0).unwrap_or(0.0);
    let left = s.choice("direction", &[("right", false), ("left", true)]).unwrap_or(false);
    let smooth = s.flag("smooth").unwrap_or(false);
    let least = s.number("least", -1e12..=1e12).unwrap_or(0.0);
    let values = values(s);
    // Values of the skin's own go from 0 to 1, as in a meter, and readings are in per cent.
    let own = |n: &Name| matches!(n, Name::My(_) | Name::Item(_) | Name::Ask(_));
    let usual = if !values.is_empty() && values.iter().all(own) { 1.0 } else { 100.0 };
    let most = match s.get("most").map(|v| (v.get_ref(), v)) {
        None => Some(usual),
        Some((DeValue::String(t), _)) if t == "fit" => None,
        Some((DeValue::String(t), v)) => {
            let what = "most must be a number, or \"fit\" for the largest one that is shown";
            s.rd.report(v.span().start, format!("{what}, not \"{t}\""));
            None
        }
        Some((_, v)) => s.as_number("most", v, -1e12..=1e12),
    };
    if let Some(m) = most.filter(|m| *m <= least) {
        s.rd.report(s.at, format!("most must be more than least, and {m} is not more than {least}"));
    }
    (!values.is_empty()).then_some(Graph {
        values,
        drawn,
        keep,
        every,
        least,
        most,
        usual: !s.has("most"),
        left,
        smooth,
    })
}

fn values(s: &Section) -> Vec<Name> {
    let (one, several) = (s.text("value"), s.texts("values"));
    if one.is_some() && several.is_some() {
        s.rd.report(s.at, "a graph has value for one, or values for several, and not both");
    }
    let all = several.unwrap_or(one.into_iter().collect());
    if all.is_empty() && !s.has("value") {
        s.rd.report(s.at, "a graph needs a value, such as value = \"cpu\"");
    }
    if let Some(e) = all.get(MOST_VALUES) {
        s.rd.report(e.1, format!("a graph can have at most {MOST_VALUES} values"));
    }
    let name =
        |(t, at): (&str, usize)| Name::parse(t).map_err(|e| s.rd.report(at, format!("value: {e}"))).ok();
    all.into_iter().filter_map(name).collect()
}

/// The lists that this part is in the entries of.
fn lists(skin: &Skin, part: usize) -> impl Iterator<Item = &Source> {
    skin.parts.iter().filter_map(move |p| match &p.kind {
        Kind::List { of, each, .. } => all_in(skin, vec![*each]).contains(&part).then_some(of),
        _ => None,
    })
}

pub(crate) fn check(rd: &Reader, skin: &Skin, seen: &Seen) {
    for (i, (p, at)) in skin.parts.iter().zip(&seen.parts).enumerate() {
        let Kind::Graph(g) = &p.kind else { continue };
        let Some(Name::Item(n)) = g.values.iter().find(|v| matches!(v, Name::Item(_))) else { continue };
        let mut all = lists(skin, i).peekable();
        if all.peek().is_none() || all.any(|l| followed(l).is_none()) {
            let how = "a list of a source such as \"data.cores\", of \"screens\" or of your own";
            rd.report(*at, format!("a graph of \"item.{n}\" works only in {how}"));
        }
    }
}

/// Give a time to the graphs that have none of their own: as often as the value is read, and every 2 seconds when it comes by
/// itself.
pub(crate) fn settle(skin: &mut Skin) {
    let of = |name: &str| {
        let feed = skin.feed(source_of(name))?;
        match &feed.from {
            Origin::Counter { every, .. } => Some(*every),
            Origin::Web(w) => Some(w.every.min(3600.0)),
            Origin::Ping { every, .. } => Some(*every),
            _ => None,
        }
    };
    let pace = |part: usize, n: &Name| match n {
        Name::Cpu | Name::Memory | Name::MemoryUsed | Name::MemoryFree => Some(skin.load_every),
        Name::Data(s, _) => of(s),
        Name::Item(_) => lists(skin, part)
            .filter_map(|l| if let Source::Data(n) = l { of(n) } else { None })
            .reduce(f32::min),
        _ => None,
    };
    let one = |(i, p): (usize, &crate::skin::Part)| match &p.kind {
        Kind::Graph(g) if g.every <= 0.0 => {
            Some((i, g.values.iter().map(|n| pace(i, n).unwrap_or(2.0)).fold(3600.0, f32::min)))
        }
        _ => None,
    };
    let all: Vec<(usize, f32)> = skin.parts.iter().enumerate().filter_map(one).collect();
    for (i, every) in all {
        if let Kind::Graph(g) = &mut skin.parts[i].kind {
            g.every = every;
        }
    }
    // How loud it is goes from 0 to 1 as well, and only now is it known where a value comes from.
    let feeds = &skin.feeds;
    let share = |n: &Name| match n {
        Name::My(_) | Name::Item(_) | Name::Ask(_) => true,
        Name::Data(s, _) => {
            feeds.iter().any(|f| f.name == source_of(s) && matches!(f.from, Origin::Sound { .. }))
        }
        _ => false,
    };
    for p in &mut skin.parts {
        if let Kind::Graph(g) = &mut p.kind
            && g.usual
            && g.least < 1.0
            && g.values.iter().all(share)
        {
            g.most = Some(1.0);
        }
    }
}

/// The colour of each value. `fill` and `fills` are those that the skin gives.
fn colors(fill: Option<Color>, fills: Vec<Option<Color>>, many: usize) -> Vec<Color> {
    let first = fill.or(fills.first().copied().flatten()).unwrap_or(ACCENT);
    let own = |i: usize| fills.get(i).copied().flatten();
    (0..many).map(|i| own(i).unwrap_or(first.alpha(first.a * FAINTER[i.min(MOST_VALUES - 1)]))).collect()
}

/// What is drawn on the box of a graph: an area and a line for each value, or its bars.
pub(crate) fn drawn(
    g: &Graph,
    k: &Inst,
    n: &Node,
    trails: &[Vec<Option<f32>>],
    given: (Option<Color>, Vec<Option<Color>>),
) -> Vec<Node> {
    let (w, h) = k.size;
    let pad = k.props.padding.unwrap_or([0.0; 4]);
    let room = crate::layout::inner(k.size, pad);
    let shown = || trails.iter().flatten().flatten().copied();
    let plot = Plot {
        at: (pad[3], pad[0], room.0.max(0.0), room.1.max(0.0)),
        keep: g.keep,
        least: g.least,
        most: g.most.unwrap_or_else(|| shown().fold(g.least, f32::max)),
        left: g.left,
        smooth: g.smooth,
    };
    let line = k.props.line.unwrap_or(LINE);
    let mut out = vec![];
    let mut add = |name: String, runs, line, ink| {
        let look = Look { ink, ..still(n.look) };
        // The box has the ground. This is only what lies on it.
        let look = Look { top: ink.alpha(0.0), bottom: ink.alpha(0.0), radius: 0.0, ..look };
        let r = rect(0.0, 0.0, w, h);
        out.push(Node {
            art: Art::Curve { runs, line },
            ..plain(format!("{}/~{name}", k.key), r, look, n.motion)
        });
    };
    let colors = colors(given.0, given.1, g.values.len());
    for (i, (samples, ink)) in trails.iter().zip(colors).enumerate() {
        match g.drawn {
            Drawn::Bars => add(format!("bars{i}"), plot.bars(samples, i, trails.len()), 0.0, ink),
            Drawn::Area if line <= 0.0 => add(format!("area{i}"), plot.areas(samples, 0.0), 0.0, ink),
            Drawn::Area => {
                add(format!("area{i}"), plot.areas(samples, line), 0.0, ink.alpha(ink.a * AREA));
                add(format!("line{i}"), plot.lines(samples, line), line, ink);
            }
            Drawn::Line => add(format!("line{i}"), plot.lines(samples, line), line, ink),
        }
    }
    out
}

/// For a screen reader: the newest sample of each value, and not what is read between two of them, so that it changes only
/// together with the picture.
pub(crate) fn says(g: &Graph, trails: &[Vec<Option<f32>>]) -> String {
    let one = |(name, samples): (&Name, &Vec<Option<f32>>)| {
        let last =
            samples.last().copied().flatten().map(|v| Val::Num((f64::from(v) * 100.0).round() / 100.0));
        let what = match name {
            Name::Cpu => "Processor load",
            Name::Memory => "Memory load",
            _ => return last.map_or("not known yet".into(), |v| v.show()),
        };
        last.map_or(format!("{what} not known yet"), |v| format!("{what} {} per cent", v.show()))
    };
    g.values.iter().zip(trails).map(one).collect::<Vec<_>>().join(", ")
}

/// The colours that a skin gives to its values, for looking at how well they can be seen.
pub(crate) fn paints(p: &Props) -> Vec<&crate::props::Paint> {
    p.fills.iter().flat_map(|f| f.iter()).chain(p.fill.as_ref()).collect()
}
