//! The look, the content and the name of every node, from settings that hold and sizes that are known.
use crate::build::{ACCENT, GLIDE, LEAVE, PAPER, PART, Stage, TRACK, motion};
use crate::entry::Thing;
use crate::graph;
use crate::layout::fills;
use crate::lettering::{self, Case};
use crate::long::Rows;
use crate::photos::Photo;
use crate::places::panel_of;
use crate::props::*;
use crate::pull;
use crate::scene::*;
use crate::skin::*;
use crate::svg::is_drawing;
use crate::tree::{Inst, Root};
use crate::value::{Name, Scope, Val};
use smooth_shapes::color::Color;
use smooth_shapes::{Rect, rect};

const NONE: Color = Color::BLACK.alpha(0.0);
const BAR: Color = Color::WHITE.alpha(0.25);
const BAR_WIDE: f32 = 3.0;
/// Anything thinner is hard to hit.
const LEAST_TOUCH: f32 = 20.0;

pub struct Nodes<'s, 'a>(pub &'s Stage<'a>);

impl Nodes<'_, '_> {
    fn paint(&self, p: &Option<Paint>, s: &Scope) -> Option<Color> {
        p.as_ref()?.get(s, &|n| self.0.skin.color(n))
    }
    fn num(&self, n: &Option<Num>, s: &Scope, default: f32) -> f32 {
        n.as_ref().and_then(|n| n.get(s)).unwrap_or(default)
    }
    pub fn xy(&self, p: &Props, s: &Scope) -> (f32, f32) {
        (self.num(&p.x, s, 0.0), self.num(&p.y, s, 0.0))
    }

    fn look(&self, p: &Props, s: &Scope, size: (f32, f32), ink: Color, back: Color, radius: f32) -> Look {
        let (x, y) = self.xy(p, s);
        let both = p.background.clone().map(|(a, b)| (Some(a), Some(b))).unwrap_or_default();
        let (over, under) = p.border.clone().map(|(a, b)| (Some(a), b)).unwrap_or_default();
        let border = self.paint(&over, s).unwrap_or(NONE);
        Look {
            x,
            y,
            scale: self.num(&p.scale, s, 1.0),
            rotate: self.num(&p.rotate, s, 0.0),
            opacity: self.num(&p.opacity, s, 1.0),
            radius: self.num(&p.radius, s, radius).min(size.0 / 2.0).min(size.1 / 2.0).max(0.0),
            top: self.paint(&both.0, s).unwrap_or(back),
            bottom: self.paint(&both.1, s).unwrap_or(back),
            border,
            under: self.paint(&under, s).unwrap_or(border),
            ink,
            shade: NONE,
            rim: NONE,
        }
    }

    pub fn panel_look(&self, root: &Root, size: (f32, f32)) -> Look {
        let look = self.look(&root.now, &root.scope, size, NONE, PAPER, 14.0);
        // The light on the edge of a panel comes from above, unless the skin has a colour for below.
        let own = root.now.border.as_ref().is_some_and(|b| b.1.is_some());
        let under = if own { look.under } else { Color { a: look.border.a * 0.3, ..look.border } };
        Look { under, ..look }
    }

    /// Children of one holder, with its highlights below them. `at` is where its inside begins on the
    /// screen; for children of a panel the places themselves start from there.
    pub fn kids(
        &self,
        kids: &[Inst],
        glides: &[(Option<usize>, &Props)],
        at: (f32, f32),
        holder: Option<&Inst>,
    ) -> Vec<Node> {
        let base = if holder.is_none() { at } else { (0.0, 0.0) };
        let mut out = vec![];
        let key = holder.map(|h| h.key.clone());
        for (i, (to, p)) in glides.iter().enumerate() {
            let key = key.clone().or_else(|| kids.first().and_then(|k| holder_of(&k.key)));
            let Some(key) = key else { continue };
            let over = to.map(|i| &kids[i]).filter(|k| !k.absent);
            let place = over.map_or(Rect::default(), |k| {
                let r = rect(base.0 + k.at.0, base.1 + k.at.1, k.size.0, k.size.1);
                r.inset((1.0 - k.zoom) * r.w / 2.0, (1.0 - k.zoom) * r.h / 2.0)
            });
            out.push(self.glide(format!("{key}/~glide{i}"), p, place, over));
        }
        for k in kids.iter().filter(|k| !k.absent) {
            out.push(self.node(k, base, at));
        }
        out
    }

    fn glide(&self, key: String, p: &Props, place: Rect, over: Option<&Inst>) -> Node {
        let empty = crate::value::Record::new();
        let fed = self.0.session.fed_of(panel_of(&key));
        let nothing = Scope { world: self.0.world, my: &empty, ask: &empty, fed, item: None, more: 0 };
        let scope = over.map_or(nothing, |k| k.scope);
        let mut look = self.look(p, &scope, (place.w, place.h), NONE, TRACK, 8.0);
        if over.is_none() {
            look.opacity = 0.0;
        }
        Node { resting: over.is_none(), ..plain(key, place, look, motion(p, GLIDE)) }
    }

    fn node(&self, k: &Inst, base: (f32, f32), at: (f32, f32)) -> Node {
        let (p, s) = (&k.props, &k.scope);
        let r = rect(base.0 + k.at.0, base.1 + k.at.1, k.size.0, k.size.1);
        // On the screen. `at` is the inside of the holder.
        let on_screen = rect(at.0 + k.at.0, at.1 + k.at.1, k.size.0, k.size.1);
        let sharp = p.near.map_or(1.0, |n| n.zoom.max(1.0));
        let half = k.size.0.min(k.size.1) / 2.0;
        let (back, radius) = match &k.part.kind {
            Kind::Meter { .. } | Kind::Slider(_) => (TRACK, half),
            Kind::Shape(Shape::Circle) => (NONE, half),
            _ => (NONE, 0.0),
        };
        let look = self.around(self.look(p, s, k.size, k.letters.color, back, radius), p, k);
        let motion = motion(p, PART);
        let mut n = Node {
            part: Some(k.index),
            app: k.thing.map(|t| t.id),
            border_width: p.border_width.unwrap_or(1.0),
            zoom: k.zoom,
            sharp,
            from: k.part.new.as_ref().filter(|_| !k.steady).map(|more| self.other(k, more, PART)),
            to: k.part.gone.as_ref().filter(|_| !k.steady).map(|more| self.other(k, more, LEAVE)),
            steady: k.steady,
            rows: k.rows.clone().map(|r| Rows { first: r.first.offset(on_screen.x, on_screen.y), ..r }),
            touch: self.touch(k, on_screen, look),
            says: self.says(k),
            chosen: self.0.session.chosen_entry(self.0.skin, &k.key),
            scroll: k.props.scroll.filter(|s| *s).map(|_| k.scroll),
            ..plain(k.key.clone(), r, look, motion)
        };
        self.content(k, &mut n);
        around_on_the_way(k, &mut n);
        n.kids.extend(self.kids(&k.kids, &k.glides, (on_screen.x, on_screen.y), Some(k)));
        n.kids.extend(self.seams(k, &n, on_screen));
        n.kids.extend(self.bar(k, &n));
        for kid in &mut n.kids {
            sharpen(kid, sharp);
        }
        if p.mouse == Some(false) {
            n.let_through();
        }
        n
    }

    /// The look of `when.new` or `when.gone`, and how to get from it or to it. A state without a `move` of
    /// its own uses the one of the part to arrive, and a calm one to leave.
    fn other(&self, k: &Inst, more: &Props, usual: crate::Spring) -> (Look, Motion) {
        let mut p = k.props.clone();
        p.lay(more);
        let look = self.around(self.look(&p, &k.scope, k.size, k.letters.color, NONE, 0.0), &p, k);
        let mut m = motion(&p, usual);
        if more.movement.is_none() && usual == LEAVE {
            m.spring = m.spring.and(Some(LEAVE));
        }
        (look, m)
    }

    /// With the colours of what is around the letters of a text.
    fn around(&self, l: Look, p: &Props, k: &Inst) -> Look {
        if !matches!(k.part.kind, Kind::Text | Kind::Field(_)) {
            return l;
        }
        let tone = |own, passed_on| self.paint(own, &k.scope).unwrap_or(passed_on);
        let a = &k.letters.around;
        Look { shade: tone(&p.text_shadow, a.shade), rim: tone(&p.text_outline, a.rim), ..l }
    }

    /// Where the mouse finds it: where it lies at rest and where its state has moved it, so it does not
    /// run away from under the mouse.
    fn touch(&self, k: &Inst, r: Rect, look: Look) -> Rect {
        let (bx, by) = self.xy(&k.part.base, &k.scope);
        let grown = |s: f32| r.inset((1.0 - s) * r.w / 2.0, (1.0 - s) * r.h / 2.0);
        let z = k.zoom;
        let mut out = joined(grown(z).offset(bx, by), grown(z * look.scale).offset(look.x, look.y));
        if matches!(k.part.kind, Kind::Slider(_)) {
            let more = |v: f32| ((LEAST_TOUCH - v) / 2.0).max(0.0);
            out = out.inset(-more(out.w), -more(out.h));
        }
        out
    }

    /// The picture that stands for it now.
    fn icon(&self, t: Thing, thumbnail: bool) -> Option<Photo> {
        let photos = &self.0.session.photos;
        match (t.file, thumbnail) {
            (false, _) => t.icon,
            (true, false) => photos.icon(t.icon),
            (true, true) => photos.best(t.id, t.icon),
        }
    }

    fn content(&self, k: &Inst, n: &mut Node) {
        let (p, s) = (&k.props, &k.scope);
        let (w, h) = k.size;
        let fill = self.paint(&p.fill, s).unwrap_or(ACCENT);
        match &k.part.kind {
            Kind::Text => n.art = self.text(k),
            Kind::Icon { window: true, thumbnail } => {
                n.thumbnail = *thumbnail && k.thing.is_some_and(|t| t.file);
                n.art = match k.thing.map(|t| (self.icon(t, *thumbnail), t.name)) {
                    Some((Some((app, version)), _)) => Art::Icon { app, version },
                    Some((None, title)) => letter(title, k),
                    None => Art::None,
                };
            }
            Kind::Icon { .. } => {
                if let Some(symbol) = p.symbol {
                    n.art = Art::Symbol { symbol, size: w.min(h) };
                }
            }
            Kind::Image { of, files } => {
                n.art = match of.as_ref().map(|o| o.get(s)) {
                    Some(Val::Picture(app, version)) => Art::Icon { app, version },
                    Some(Val::Text(file)) if *files && !file.is_empty() => Art::Photo(file),
                    _ => match p.file.clone() {
                        Some(file) if is_drawing(&file) => Art::Drawing { file, tint: p.color.is_some() },
                        file => file.map_or(Art::None, Art::Picture),
                    },
                }
            }
            Kind::Window => n.art = k.thing.map_or(Art::None, |t| Art::Window { app: t.id }),
            Kind::Preview => {
                n.art = k.thing.map_or(Art::None, |t| Art::Preview {
                    file: t.id,
                    ready: self.0.session.sights.contains(&t.id),
                    icon: self.icon(t, false),
                });
            }
            Kind::Shape(Shape::Figure(points)) => {
                n.look.ink = n.look.top;
                (n.look.top, n.look.bottom) = (NONE, NONE);
                n.art = Art::Figure { points: points.clone(), line: p.line.unwrap_or(0.0) };
            }
            Kind::Meter { value, shape: Gauge::Round { from, sweep } } => {
                let (from, sweep) = (*from, *sweep);
                let width = p.thickness.unwrap_or(3.0).min(w.min(h) / 2.0);
                let track = n.look.top;
                n.look.ink = fill;
                (n.look.top, n.look.bottom) = (NONE, NONE);
                n.art = Art::Ring { width, value: value.share(s), from, sweep };
                let look = Look { ink: track, ..still(n.look) };
                let r = rect(0.0, 0.0, w, h);
                let under = Node {
                    art: Art::Ring { width, value: 1.0, from, sweep },
                    ..plain(format!("{}/~track", k.key), r, look, n.motion)
                };
                n.kids.push(under);
            }
            Kind::Meter { value, shape: Gauge::Bar(way) } => {
                n.kids.push(self.filled(k, n, value.share(s), fill, *way))
            }
            Kind::Graph(g) => {
                let trails = self.0.session.trails_of(self.0.skin, &k.key, g);
                let one = |p: &Paint| p.get(s, &|n| self.0.skin.color(n));
                let fills = p.fills.iter().flat_map(|f| f.iter()).map(one).collect();
                n.kids.extend(graph::drawn(g, k, n, &trails, (self.paint(&p.fill, s), fills)));
            }
            Kind::Slider(name) => {
                let v = name.share(s);
                n.kids.push(self.filled(k, n, v, fill, Toward::Right));
                let d = p.knob.unwrap_or(16.0);
                let look = Look { top: fill, bottom: fill, radius: d / 2.0, ..still(n.look) };
                let r = rect(v * w - d / 2.0, (h - d) / 2.0, d, d);
                // Half of it hangs over the end of the slider at 0 and at 1.
                let t = n.touch;
                let touch = rect(t.x + v * t.w - d / 2.0, t.cy() - d / 2.0, d, d);
                n.kids.push(Node { touch, ..plain(format!("{}/~knob", k.key), r, look, n.motion) });
            }
            Kind::Field(name) => {
                // The hint is fainter than something typed.
                let hint;
                (n.art, hint) = self.field(k, name);
                if hint {
                    for c in [&mut n.look.ink, &mut n.look.shade, &mut n.look.rim] {
                        *c = c.alpha(c.a * 0.5);
                    }
                }
            }
            _ => {}
        }
    }

    /// What the hand takes to make a side of this row wider. A line shows it while the mouse or the keyboard is there.
    fn seams(&self, k: &Inst, n: &Node, on_screen: Rect) -> Vec<Node> {
        if k.flow != Flow::Row {
            return vec![];
        }
        let (gap, session) = (k.props.gap.unwrap_or(6.0), &self.0.session);
        let one = |(i, side): (usize, &Inst)| {
            // Towards what fills the row.
            let before = k.kids[i..].iter().skip(1).any(|o| !o.absent && fills(o).0);
            let x = side.at.0 + if before { side.size.0 + gap / 2.0 } else { -gap / 2.0 };
            let key = pull::key(&k.key, &side.part.name);
            let here =
                [&session.hover, &session.at, &session.pressed].into_iter().flatten().any(|h| *h == key);
            // Not by its opacity: what cannot be seen at all does not feel the mouse either.
            let line = n.look.ink.alpha(if here { 0.35 } else { 0.0 });
            let look = Look { top: line, bottom: line, radius: 1.0, ..still(n.look) };
            let of = side.props.label.as_ref().map(|l| l.show(&side.scope)).filter(|l| !l.is_empty());
            let says = format!("Width of {}", of.unwrap_or_else(|| side.part.name.replace('_', " ")));
            let (y, h) = (side.at.1, side.size.1);
            let touch = rect(on_screen.x + x - pull::REACH / 2.0, on_screen.y + y, pull::REACH, h);
            Node {
                touch,
                says: Some((Role::Slider(pull::share_of(side)), says)),
                ..plain(key, rect(x - 1.0, y, 2.0, h), look, n.motion)
            }
        };
        k.kids.iter().enumerate().filter(|(_, s)| pull::pulls(s)).map(one).collect()
    }

    /// Shows at the right side how far something has been scrolled. Nothing when all of it fits.
    fn bar(&self, k: &Inst, n: &Node) -> Option<Node> {
        let (gone, most) = n.scroll.filter(|s| s.1 > 0.5)?;
        let (w, h) = k.size;
        let long = (h * h / (h + most)).max(LEAST_TOUCH.min(h));
        let color = self.paint(&k.props.bar, &k.scope).unwrap_or(BAR);
        let look = Look { top: color, bottom: color, radius: BAR_WIDE / 2.0, ..still(n.look) };
        let r = rect(w - BAR_WIDE, gone / most * (h - long), BAR_WIDE, long);
        Some(plain(format!("{}/~bar", k.key), r, look, n.motion))
    }

    fn filled(&self, k: &Inst, n: &Node, v: f32, fill: Color, way: Toward) -> Node {
        let (w, h) = k.size;
        // Never shorter than it is thick, or the round ends would look squashed.
        let long = |all: f32| if v > 0.0 { (all * v).max(h.min(w)) } else { 0.0 };
        let r = match way {
            Toward::Right => rect(0.0, 0.0, long(w), h),
            Toward::Left => rect(w - long(w), 0.0, long(w), h),
            Toward::Down => rect(0.0, 0.0, w, long(h)),
            Toward::Up => rect(0.0, h - long(h), w, long(h)),
        };
        let look = Look { top: fill, bottom: fill, radius: n.look.radius, ..still(n.look) };
        let look = Look { opacity: if v > 0.0 { 1.0 } else { 0.0 }, ..look };
        plain(format!("{}/~fill", k.key), r, look, n.motion)
    }

    fn text(&self, k: &Inst) -> Art {
        let p = k.props.padding.unwrap_or([0.0; 4]);
        let (w, h) = crate::layout::inner(k.size, p);
        let high: f32 = k.lines.iter().map(|l| l.1).sum();
        let mut y = p[0] + (h - high) / 2.0;
        let lines = k.lines.iter().filter_map(|(t, high)| {
            let r = rect(p[3], y, w, *high);
            y += *high;
            (!t.is_empty()).then(|| (t.clone(), r))
        });
        let (l, align) = (&k.letters, k.props.text_align.unwrap_or(Align::At(0.5, 0.5)));
        let spread = if align == Align::Fill {
            let own = |t: &'_ str| self.0.m.faced(t, l.size, l.weight, &l.face).0;
            let lines = k.lines.iter().map(|x| (&x.0[..], own(&x.0)));
            // As they are painted, so without the empty ones.
            let all = lettering::spread(&l.case.of(&crate::layout::shown(k)), lines, w);
            all.into_iter().zip(&k.lines).filter(|x| !x.1.0.is_empty()).map(|x| x.0).collect()
        } else {
            vec![]
        };
        Art::Text(Text {
            lines: lines.collect(),
            size: l.size,
            weight: l.weight,
            face: l.face.clone(),
            align,
            spread,
            shadow: l.around.shadow(),
            outline: l.around.outline(),
            scroll: 0.0,
            caret: None,
            selected: None,
        })
    }

    /// Also whether it shows the hint, because nothing is typed.
    fn field(&self, k: &Inst, name: &Name) -> (Art, bool) {
        let l = &k.letters;
        let focus = self.0.session.focus.as_ref().filter(|f| f.key == k.key);
        let value = name.show(&k.scope);
        let shown = focus.map_or(value, |f| f.edit.text.clone());
        let p = k.props.padding.unwrap_or([0.0; 4]);
        let (w, h) = crate::layout::inner(k.size, p);
        let r = rect(p[3], p[0], w, h);
        let wide = |t: &str| if t.is_empty() { 0.0 } else { self.0.m.faced(t, l.size, l.weight, &l.face).0 };
        let mut text = Text {
            lines: vec![(shown.clone(), r)],
            size: l.size,
            weight: l.weight,
            face: l.face.clone(),
            align: k.props.text_align.unwrap_or(Align::At(0.0, 0.5)),
            spread: vec![],
            shadow: l.around.shadow(),
            outline: l.around.outline(),
            scroll: 0.0,
            caret: None,
            selected: None,
        };
        let empty = shown.is_empty();
        if empty {
            let hint = k.props.placeholder.as_ref().map(|t| t.show(&k.scope)).unwrap_or_default();
            text.lines = vec![(hint, r)];
        }
        if let Some(f) = focus {
            // While typing the text starts on the left, and moves aside when the caret would leave the field.
            let (a, b) = f.edit.selected();
            let x = wide(f.edit.before(f.edit.caret));
            text.align = Align::At(0.0, 0.5);
            text.scroll = (x + 2.0 - w).max(0.0);
            let high = (l.size * 1.3).min(h);
            let mark = |x: f32, wide: f32| rect(r.x + x - text.scroll, r.y + (h - high) / 2.0, wide, high);
            text.caret = Some(mark(x, 1.5));
            if a != b {
                let from = wide(f.edit.before(a));
                text.selected = Some(mark(from, wide(f.edit.before(b)) - from));
            }
        }
        (Art::Text(text), empty)
    }

    fn says(&self, k: &Inst) -> Option<(Role, String)> {
        let (p, s) = (&k.props, &k.scope);
        let label = p.label.as_ref().map(|l| l.show(s));
        let clicks = k.part.on.get(Trigger::Click).is_some();
        let role = match &k.part.kind {
            Kind::Slider(n) => Role::Slider(n.share(s)),
            Kind::Field(n) => Role::Field(n.show(s)),
            _ if clicks => Role::Button,
            _ => Role::Text,
        };
        let own = match &k.part.kind {
            // Said as it was written, or words in capitals would be spelt out.
            Kind::Text if k.letters.case != Case::None => {
                crate::layout::shown(k).split_whitespace().collect::<Vec<_>>().join(" ")
            }
            Kind::Text => k.lines.iter().map(|l| l.0.as_str()).collect::<Vec<_>>().join(" "),
            Kind::Meter { value, .. } => {
                let what = match value {
                    Name::Cpu => "Processor load",
                    Name::Memory => "Memory load",
                    _ => return label.map(|l| (role, l)),
                };
                match value.get(s).number() {
                    Some(n) => format!("{what} {n} per cent"),
                    None => format!("{what} not known yet"),
                }
            }
            Kind::Graph(g) => graph::says(g, &self.0.session.trails_of(self.0.skin, &k.key, g)),
            Kind::Slider(Name::Volume) => "Volume".into(),
            Kind::Slider(Name::Brightness) => "Brightness".into(),
            Kind::Field(_) => p.placeholder.as_ref().map(|t| t.show(s)).unwrap_or_default(),
            _ => String::new(),
        };
        let mut name = label.unwrap_or(own);
        if name.is_empty() && role != Role::Text {
            // Something that can be used must not be silent.
            name = k.thing.map_or_else(|| k.part.name.clone(), |t| t.name.into());
        }
        if role == Role::Button && k.thing.is_some_and(|t| t.minimised) {
            name.push_str(", minimised");
        }
        if role == Role::Button && k.thing.is_some_and(|t| t.attention) {
            name.push_str(", asks for attention");
        }
        (!name.is_empty()).then_some((role, name))
    }
}

/// A shadow or an outline that a text only has while it comes or goes needs its form from the start.
fn around_on_the_way(k: &Inst, n: &mut Node) {
    let Art::Text(t) = &mut n.art else { return };
    let ways = [(&n.from, &k.part.new), (&n.to, &k.part.gone)];
    for (look, more) in ways.iter().filter_map(|w| Some((w.0.as_ref()?.0, w.1.as_ref()?))) {
        let a = &k.letters.around;
        if look.shade.a > 0.0 {
            t.shadow.get_or_insert(more.text_cast.unwrap_or(a.cast));
        }
        if look.rim.a > 0.0 {
            t.outline.get_or_insert(more.text_outline_width.unwrap_or(a.width));
        }
    }
}

/// Without place, turn or size of its own.
pub(crate) fn still(l: Look) -> Look {
    Look { x: 0.0, y: 0.0, scale: 1.0, rotate: 0.0, opacity: 1.0, border: NONE, under: NONE, ..l }
}

pub(crate) fn plain(key: String, r: Rect, look: Look, motion: Motion) -> Node {
    Node {
        key,
        part: None,
        app: None,
        rect: r,
        look,
        border_width: 1.0,
        zoom: 1.0,
        sharp: 1.0,
        motion,
        art: Art::None,
        from: None,
        to: None,
        resting: false,
        through: false,
        touch: Rect::default(),
        says: None,
        chosen: None,
        scroll: None,
        rows: None,
        steady: false,
        thumbnail: false,
        kids: vec![],
    }
}

fn sharpen(n: &mut Node, by: f32) {
    if by != 1.0 {
        n.sharp *= by;
        n.kids.iter_mut().for_each(|k| sharpen(k, by));
    }
}

/// Stands in until the icon has been read.
fn letter(title: &str, k: &Inst) -> Art {
    let first = title.chars().find(|c| c.is_alphanumeric()).unwrap_or('?');
    let (w, h) = k.size;
    Art::Text(Text {
        lines: vec![(first.to_uppercase().collect(), rect(0.0, 0.0, w, h))],
        size: (h * 0.6).max(6.0),
        weight: 600,
        face: Default::default(),
        align: Align::At(0.5, 0.5),
        spread: vec![],
        shadow: None,
        outline: None,
        scroll: 0.0,
        caret: None,
        selected: None,
    })
}

fn holder_of(key: &str) -> Option<String> {
    key.rsplit_once('/').map(|k| k.0.to_string())
}
