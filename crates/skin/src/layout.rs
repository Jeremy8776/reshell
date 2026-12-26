//! Turns a skin and the current state into a [`Scene`].
//!
//! Everything is laid out along the bar ("along") and across it ("across"); only [`Axis`] knows
//! which of them is left to right.
use crate::layout_apps::fit;
use crate::*;

/// Space between a label and what it belongs to.
const LABEL_GAP: f32 = 6.0;

#[derive(Clone, Copy)]
struct Axis {
    vertical: bool,
}

impl Axis {
    fn rect(self, along: f32, across: f32, len: f32, thick: f32) -> Rect {
        if self.vertical { rect(across, along, thick, len) } else { rect(along, across, len, thick) }
    }
    fn split(self, (w, h): (f32, f32)) -> (f32, f32) {
        if self.vertical { (h, w) } else { (w, h) }
    }
}

/// What an item needs before its place is known.
struct Block {
    len: f32,
    thick: f32,
    flex: bool,
    make: Make,
}

enum Make {
    Nothing,
    One { key: Key, name: String, parts: Vec<Part> },
    Apps,
}

/// Lay a skin out on a screen whose usable part has the size `area`.
pub fn build(skin: &Skin, world: &World, area: (f32, f32), m: &dyn Measure) -> Scene {
    let bar = &skin.bar;
    let axis = Axis { vertical: bar.edge.vertical() };
    let (screen_len, screen_thick) = axis.split(area);
    let most = (screen_len - 2.0 * bar.margin).max(1.0);
    let thick = bar.thickness.min(screen_thick);
    let limit = match bar.length {
        Length::Fixed(n) => n.min(most),
        _ => most,
    };
    let room = (limit - 2.0 * bar.padding).max(0.0);

    let mut blocks: Vec<Block> =
        skin.items.iter().map(|i| measure_item(i, world.data, axis, thick, m)).collect();
    blocks.retain(|b| !(matches!(b.make, Make::Apps) && world.apps.is_empty()));
    let gaps = bar.gap * blocks.len().saturating_sub(1) as f32;
    let others: f32 = blocks.iter().map(|b| b.len).sum::<f32>() + gaps;
    let mut buttons = None;
    if let (Some(a), Some(b)) = (skin.apps(), blocks.iter_mut().find(|b| matches!(b.make, Make::Apps))) {
        let label = (a.labels && !axis.vertical).then_some(a.label_width);
        let f = fit(world.apps.len(), room - others, a.icon_size + 2.0 * a.padding, a.gap, label, LABEL_GAP);
        b.len = f.len;
        buttons = Some((a, f));
    }

    let used: f32 = blocks.iter().map(|b| b.len).sum::<f32>() + gaps;
    let len = match bar.length {
        Length::Fit => (used + 2.0 * bar.padding).min(limit),
        _ => limit,
    };
    let flexes = blocks.iter().filter(|b| b.flex).count().max(1) as f32;
    let spare = (len - 2.0 * bar.padding - used).max(0.0) / flexes;
    let start = match bar.align {
        Align::Start => bar.margin,
        Align::Center => (screen_len - len) / 2.0,
        Align::End => screen_len - bar.margin - len,
    };
    let across = match bar.edge {
        Edge::Top | Edge::Left => bar.margin.min(screen_thick - thick),
        Edge::Bottom | Edge::Right => (screen_thick - bar.margin - thick).max(0.0),
    };

    let mut scene = Scene { panel: axis.rect(start, across, len, thick), ..Default::default() };
    let mut at = start + bar.padding;
    for b in blocks {
        let place = |along: f32, len: f32| axis.rect(along, across + (thick - b.thick) / 2.0, len, b.thick);
        match b.make {
            Make::Nothing => {}
            Make::One { key, name, parts } => {
                scene.elements.push(Element { key, rect: place(at, b.len), parts, action: None, name });
            }
            Make::Apps => {
                if let Some((a, f)) = buttons {
                    app_buttons(a, &f, world, &mut scene, |along, len| place(at + along, len));
                }
            }
        }
        at += b.len + bar.gap + if b.flex { spare } else { 0.0 };
    }
    scene
}

fn measure_item(item: &Item, data: &Data, axis: Axis, thick: f32, m: &dyn Measure) -> Block {
    let one = |len, thick, name, parts| Block {
        len,
        thick,
        flex: false,
        make: Make::One { key: Key::Item(item.id.clone()), name, parts },
    };
    match &item.kind {
        ItemKind::Space(size) => {
            Block { len: size.unwrap_or(0.0), thick: 0.0, flex: size.is_none(), make: Make::Nothing }
        }
        ItemKind::Line(l) => {
            let r = axis.rect(0.0, 0.0, l.thickness, l.length.min(thick));
            let part = Part::Fill { rect: r, radius: l.thickness / 2.0, color: l.color };
            one(l.thickness, l.length.min(thick), String::new(), vec![part])
        }
        ItemKind::Text(t) => {
            let shown = t.text.show(data);
            let lines = lines(&shown, &t.look, axis.vertical.then_some(thick - 4.0), m);
            let (w, h) = lines.size;
            let w = if axis.vertical { thick - 4.0 } else { w.max(t.min_width) };
            let (len, across) = axis.split((w, h));
            one(len, across, shown.replace('\n', " "), lines.parts(&t.look, rect(0.0, 0.0, w, h), t.align))
        }
        ItemKind::Meter(i) => meter(i, data, axis, thick, m, one),
        ItemKind::Apps(a) => Block {
            len: 0.0,
            thick: (a.icon_size + 2.0 * a.padding).min(thick),
            flex: false,
            make: Make::Apps,
        },
    }
}

fn meter(
    i: &MeterItem,
    data: &Data,
    axis: Axis,
    thick: f32,
    m: &dyn Measure,
    one: impl Fn(f32, f32, String, Vec<Part>) -> Block,
) -> Block {
    let percent = match i.value {
        MeterValue::Cpu => data.cpu,
        MeterValue::Memory => data.memory.map(|m| m.percent()),
    };
    let value = percent.unwrap_or(0) as f32 / 100.0;
    let (gw, gh) = match i.shape {
        MeterShape::Ring => (i.length.min(thick), i.length.min(thick)),
        // Along the text in both directions: a load bar is read from left to right.
        MeterShape::Bar if axis.vertical => (i.length.min(thick - 8.0).max(1.0), i.thickness),
        MeterShape::Bar => (i.length, i.thickness.min(thick)),
    };
    let label = i.label.as_ref().map(|l| l.show(data)).filter(|l| !l.is_empty());
    let mut parts = vec![];
    let (size, at) = match &label {
        None => ((gw, gh), (0.0, 0.0)),
        Some(text) if axis.vertical => {
            let l = lines(text, &i.look, Some(thick - 4.0), m);
            let w = thick - 4.0;
            parts = l.parts(&i.look, rect(0.0, 0.0, w, l.size.1), Align::Center);
            ((w, l.size.1 + 3.0 + gh), ((w - gw) / 2.0, l.size.1 + 3.0))
        }
        Some(text) => {
            let l = lines(text, &i.look, None, m);
            let (w, h) = (l.size.0.max(i.label_width), l.size.1.max(gh));
            parts = l.parts(&i.look, rect(0.0, (h - l.size.1) / 2.0, w, l.size.1), Align::Start);
            ((w + LABEL_GAP + gw, h), (w + LABEL_GAP, (h - gh) / 2.0))
        }
    };
    let g = rect(at.0, at.1, gw, gh);
    match i.shape {
        MeterShape::Ring => {
            let width = i.thickness.min(gw / 2.0);
            parts.push(Part::Ring { rect: g, width, value, color: i.fill, track: i.track });
        }
        MeterShape::Bar => {
            let radius = gh / 2.0;
            parts.push(Part::Fill { rect: g, radius, color: i.track });
            if value > 0.0 {
                // Never shorter than it is high, or the round ends would look squashed.
                let w = (gw * value).max(gh.min(gw));
                parts.push(Part::Fill { rect: rect(g.x, g.y, w, gh), radius, color: i.fill });
            }
        }
    }
    let what = if i.value == MeterValue::Cpu { "Processor" } else { "Memory" };
    let name = percent.map_or(format!("{what} load not known yet"), |p| format!("{what} load {p} per cent"));
    let (len, across) = axis.split(size);
    one(len, across, name, parts)
}

struct Lines {
    all: Vec<(String, f32)>,
    size: (f32, f32),
}

/// Break text at line breaks and, when `width` is given, also at spaces.
fn lines(text: &str, look: &TextLook, width: Option<f32>, m: &dyn Measure) -> Lines {
    let mut all: Vec<String> = vec![];
    for line in text.split('\n') {
        let Some(max) = width else {
            all.push(line.into());
            continue;
        };
        let mut now = String::new();
        for word in line.split(' ') {
            let longer = if now.is_empty() { word.to_string() } else { format!("{now} {word}") };
            if !now.is_empty() && m.line(&longer, look.size, look.weight).0 > max {
                all.push(std::mem::replace(&mut now, word.into()));
            } else {
                now = longer;
            }
        }
        all.push(now);
    }
    let mut size = (0f32, 0f32);
    let all = all
        .into_iter()
        .map(|l| {
            // An empty line still takes its height.
            let (w, h) = m.line(if l.is_empty() { " " } else { &l }, look.size, look.weight);
            let h = h.ceil();
            size = (size.0.max(w.ceil() + 1.0), size.1 + h);
            (l, h)
        })
        .collect();
    Lines { all, size }
}

impl Lines {
    fn parts(&self, look: &TextLook, r: Rect, align: Align) -> Vec<Part> {
        let mut y = r.y;
        let mut out = vec![];
        for (text, h) in &self.all {
            let place = rect(r.x, y, r.w, *h);
            y += *h;
            if !text.is_empty() {
                let (size, weight, color) = (look.size, look.weight, look.color);
                out.push(Part::Text { text: text.clone(), rect: place, size, weight, color, align });
            }
        }
        out
    }
}

/// `place` gives the rectangle for a stretch of the item, measured from its start.
fn app_buttons(
    a: &AppsItem,
    f: &layout_apps::Fit,
    world: &World,
    scene: &mut Scene,
    place: impl Fn(f32, f32) -> Rect,
) {
    let button = a.icon_size + 2.0 * a.padding;
    let len = button + f.label.map_or(0.0, |l| l + LABEL_GAP);
    let mut shown: Vec<&App> = world.apps.iter().take(f.shown).collect();
    // The window in use always has a button.
    let focused = world.apps.iter().find(|w| Some(w.id) == world.active);
    if let (Some(w), Some(last)) = (focused, shown.last_mut())
        && !world.apps[..f.shown].iter().any(|s| s.id == w.id)
    {
        *last = w;
    }
    let mut at = 0.0;
    for w in shown {
        let r = place(at, len);
        at += len + a.gap;
        let icon = a.icon_size.min(r.h);
        let spot = rect(a.padding, (r.h - icon) / 2.0, icon, icon);
        let opacity = if w.minimised { a.minimised_opacity } else { 1.0 };
        let mut parts = vec![match w.icon {
            Some(version) => Part::Icon { app: w.id, version, rect: spot, opacity },
            None => letter(w, spot, a, opacity),
        }];
        if let Some(l) = f.label {
            let color = a.look.color.alpha(a.look.color.a * opacity);
            let rect = rect(a.padding + a.icon_size + LABEL_GAP, 0.0, l, r.h);
            let (size, weight) = (a.look.size, a.look.weight);
            parts.push(Part::Text { text: w.title.clone(), rect, size, weight, color, align: Align::Start });
        }
        let key = Key::App(w.id);
        if world.active == Some(w.id) {
            scene.active = Some(key.clone());
            if a.indicator.a > 0.0 {
                let w = (a.icon_size * 0.6).round();
                let r = rect(a.padding + (a.icon_size - w) / 2.0, r.h - 3.0, w, 2.0);
                parts.push(Part::Fill { rect: r, radius: 1.0, color: a.indicator });
            }
        }
        let name = if w.minimised { format!("{}, minimised", w.title) } else { w.title.clone() };
        scene.elements.push(Element { key, rect: r, parts, action: Some(Action::ToggleApp(w.id)), name });
    }
    if f.more > 0 {
        let r = place(at, button);
        let text = Part::Text {
            text: format!("+{}", f.more),
            rect: rect(0.0, 0.0, r.w, r.h),
            size: a.look.size,
            weight: a.look.weight,
            color: a.look.color,
            align: Align::Center,
        };
        let name = format!("{} more windows", f.more);
        scene.elements.push(Element { key: Key::More, rect: r, parts: vec![text], action: None, name });
    }
}

/// Stands in until the icon has been read.
fn letter(w: &App, r: Rect, a: &AppsItem, opacity: f32) -> Part {
    let first = w.title.chars().find(|c| c.is_alphanumeric()).unwrap_or('?');
    let color = a.look.color.alpha(a.look.color.a * opacity * 0.7);
    let text = first.to_uppercase().collect();
    Part::Text { text, rect: r, size: (r.h * 0.6).max(6.0), weight: 600, color, align: Align::Center }
}
