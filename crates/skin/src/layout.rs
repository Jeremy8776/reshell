//! Sizes and places inside a panel. First every part says how large it wants to be (`measure`), then each
//! holder shares out what there is (`arrange`).
use crate::lettering::Letters;
use crate::long::Rows;
use crate::props::{AS_FIT, Align, Num, Size};
use crate::pull;
use crate::scene::Measure;
use crate::skin::{Flow, Gauge, Kind, Shape, Toward};
use crate::tree::{Builder, Inst};

/// Titles narrower than this say nothing, so they are dropped.
const LEAST_TEXT: f32 = 28.0;
/// Size of sliders and text fields that are to fill a holder which itself follows its content.
const LEAST_FILL: f32 = 120.0;

/// Room below something that scrolls.
const ENDLESS: f32 = 1e6;

type Pair = (f32, f32);

/// Along the flow and across it, from width and height, and back.
pub fn turn(flow: Flow, (w, h): Pair) -> Pair {
    if flow == Flow::Column { (h, w) } else { (w, h) }
}

pub struct Layout<'b, 'a> {
    pub m: &'b dyn Measure,
    pub builder: &'b mut Builder<'a>,
    /// Lists have been cut to what fits. The second time, when the mouse makes parts larger, they stay so.
    pub cut: bool,
}

/// Top, right, bottom, left.
pub fn inner((w, h): Pair, p: [f32; 4]) -> Pair {
    ((w - p[1] - p[3]).max(0.0), (h - p[0] - p[2]).max(0.0))
}

pub(crate) fn fixed(s: &Option<Size>, n: &Inst) -> Option<f32> {
    match s {
        Some(Size::Is(v)) => Num::get(v, &n.scope),
        _ => None,
    }
}

/// Whether it takes what is left, in width and in height.
pub(crate) fn fills(n: &Inst) -> (bool, bool) {
    let by_hand = matches!(n.part.kind, Kind::Slider(_) | Kind::Field(_) | Kind::Space);
    let one = |s: &Option<Size>, default: bool| s.as_ref().map_or(default, |s| *s == Size::Fill);
    (one(&n.props.width, by_hand), one(&n.props.height, false))
}

fn scrolls(n: &Inst) -> bool {
    n.props.scroll == Some(true)
}

/// Lists, what scrolls, and what holds one of them, can do with less. So the others get their room first, and
/// what scrolls comes last, because it can show all of itself in any room. 0 is what cannot give way.
fn patience(n: &Inst) -> u8 {
    match n.part.kind {
        _ if scrolls(n) => 2,
        Kind::List { .. } => 1,
        _ if cut_short(n) => 1,
        _ => n.kids.iter().map(patience).max().unwrap_or(0),
    }
}
/// One line of text that fills what is there: with less room it ends in dots.
fn cut_short(n: &Inst) -> bool {
    matches!(n.part.kind, Kind::Text) && n.props.wrap == Some(false) && fills(n).0
}
fn gives_way(n: &Inst) -> bool {
    patience(n) > 0
}

/// Whether text in it goes on in a new line when there is less width.
fn wraps(n: &Inst, around: Flow) -> bool {
    match n.part.kind {
        // Beside other things text stays on one line, below other things it may break.
        Kind::Text => n.props.wrap.unwrap_or(around == Flow::Column),
        _ => n.kids.iter().any(|k| !k.absent && wraps(k, n.flow)),
    }
}

impl<'a> Layout<'_, 'a> {
    /// The size it wants, when there is this much room.
    pub fn measure(&mut self, n: &mut Inst<'a>, room: Pair, around: Flow) -> Pair {
        let (w, h) = (fixed(&n.props.width, n), fixed(&n.props.height, n));
        let pad = n.props.padding.unwrap_or([0.0; 4]);
        let room = inner((w.unwrap_or(room.0), h.unwrap_or(room.1)), pad);
        if scrolls(n) {
            // As high as what is in it, until there is no more room.
            let c = match n.long.is_some() {
                true => self.long_size(n, room.0),
                false => self.kids(n, (room.0, ENDLESS)),
            };
            n.tall = c.1;
            let high = (c.1.min(room.1) + pad[0] + pad[2]).min(n.props.most_height.unwrap_or(ENDLESS));
            n.size = (w.unwrap_or(c.0 + pad[1] + pad[3]), h.unwrap_or(high));
            return n.size;
        }
        let c = match &n.part.kind {
            Kind::Space => {
                // The same size in both directions would make a bar thicker, so it only counts along it.
                let len = w.unwrap_or(0.0);
                n.size = turn(around, (len, 0.0));
                return n.size;
            }
            Kind::Text => self.text(n, room, w, h.map(|_| room.1), around),
            Kind::Field(_) => {
                let l = &n.letters;
                (LEAST_FILL, self.m.faced("Ag", l.size, l.weight, &l.face).1.ceil())
            }
            Kind::Slider(_) => (LEAST_FILL, 8.0),
            Kind::Icon { window: true, .. } => (24.0, 24.0),
            Kind::Icon { window: false, .. } => (16.0, 16.0),
            Kind::Image { .. } => (64.0, 64.0),
            Kind::Window => (240.0, 150.0),
            Kind::Preview => (480.0, 360.0),
            Kind::Shape(Shape::Figure(points)) => {
                points.iter().fold((0.0, 0.0), |s: Pair, p| (s.0.max(p.0), s.1.max(p.1)))
            }
            Kind::Shape(_) | Kind::Meter { shape: Gauge::Round { .. }, .. } => (20.0, 20.0),
            Kind::Meter { shape: Gauge::Bar(Toward::Up | Toward::Down), .. } => (4.0, 48.0),
            Kind::Meter { .. } => (48.0, 4.0),
            Kind::Graph(_) => (120.0, 40.0),
            Kind::List { .. } => {
                if !self.cut {
                    self.fit(n, room);
                }
                self.kids(n, room)
            }
            Kind::Holder(_) => self.kids(n, room),
        };
        n.size = (w.unwrap_or(c.0 + pad[1] + pad[3]), h.unwrap_or(c.1 + pad[0] + pad[2]));
        n.size
    }

    fn kids(&mut self, n: &mut Inst<'a>, room: Pair) -> Pair {
        let (gap, columns) = (n.props.gap.unwrap_or(6.0), n.props.columns);
        self.line(&mut n.kids, n.flow, gap, columns, room)
    }

    /// Children beside or below each other, on top of each other, or in a grid.
    pub fn line(
        &mut self,
        kids: &mut [Inst<'a>],
        flow: Flow,
        gap: f32,
        columns: Option<f32>,
        room: Pair,
    ) -> Pair {
        let there = |k: &Inst| !k.absent;
        match flow {
            Flow::Stack => kids.iter_mut().filter(|k| there(k)).fold((0.0, 0.0), |s: Pair, k| {
                let (w, h) = self.outer(k, room, flow);
                (s.0.max(w), s.1.max(h))
            }),
            Flow::Grid => {
                let mut cell = (0f32, 0f32);
                for k in kids.iter_mut().filter(|k| there(k)) {
                    let (w, h) = self.outer(k, room, flow);
                    cell = (cell.0.max(w), cell.1.max(h));
                }
                let n = kids.iter().filter(|k| there(k)).count();
                let across = columns_for(n, columns, (room.0, cell.0, gap)).min(n.max(1));
                let down = n.div_ceil(across.max(1));
                let all = |n: usize, one: f32| if n == 0 { 0.0 } else { n as f32 * (one + gap) - gap };
                (all(across, cell.0), all(down, cell.1))
            }
            Flow::Row | Flow::Column => {
                let sides = flow == Flow::Row && pull::fit(self.builder.session, kids, gap, room.0);
                let rest = |k: &Inst| sides && pull::takes_rest(k);
                let whole = turn(flow, room);
                let (mut long, mut thick, mut shown) = (0f32, 0f32, 0);
                for pass in 0..=2 {
                    let giving = pass > 0;
                    if pass == 1 && flow == Flow::Row {
                        long -= self.narrow(kids, gap, room);
                        // More lines are higher.
                        let high = |k: &Inst| if k.absent { 0.0 } else { k.size.1 * k.zoom };
                        thick = kids.iter().filter(|k| !gives_way(k)).map(high).fold(thick, f32::max);
                    }
                    for i in 0..kids.len() {
                        let its = if rest(&kids[i]) { 2 } else { patience(&kids[i]) };
                        if kids[i].absent || its != pass {
                            continue;
                        }
                        // What comes later is not measured yet, but its gaps are known.
                        let gaps = gap * kids.iter().filter(|k| there(k)).count().saturating_sub(1) as f32;
                        let left = if giving { (whole.0 - long - gaps).max(0.0) } else { whole.0 };
                        let mut s = self.outer(&mut kids[i], turn(flow, (left, whole.1)), flow);
                        if rest(&kids[i]) && s.0 > left {
                            s.0 = left;
                            kids[i].size.0 = left / kids[i].zoom;
                        }
                        let s = turn(flow, s);
                        // A list without entries leaves no hole.
                        if matches!(kids[i].part.kind, Kind::List { .. }) && kids[i].kids.is_empty() {
                            kids[i].absent = true;
                            continue;
                        }
                        shown += 1;
                        long += s.0;
                        thick = thick.max(s.1);
                    }
                }
                turn(flow, (long + gap * (shown as f32 - 1.0).max(0.0), thick))
            }
        }
    }

    /// Every part of a row was measured as if it had the whole row. When that is too long, text that may break
    /// shares what the others leave, and what is short enough stays as it is. Returns how much was saved.
    fn narrow(&mut self, kids: &mut [Inst<'a>], gap: f32, room: Pair) -> f32 {
        let wide = |k: &Inst| k.size.0 * k.zoom;
        let gaps = gap * kids.iter().filter(|k| !k.absent).count().saturating_sub(1) as f32;
        let (mut may, others): (Vec<_>, Vec<_>) =
            kids.iter_mut().filter(|k| !k.absent && !gives_way(k)).partition(|k| wraps(k, Flow::Row));
        let mut left = room.0 - gaps - others.iter().map(|k| wide(k)).sum::<f32>();
        if may.iter().map(|k| wide(k)).sum::<f32>() <= left {
            return 0.0;
        }
        may.sort_by(|a, b| wide(a).total_cmp(&wide(b)));
        let (n, mut saved) = (may.len(), 0.0);
        for (i, k) in may.into_iter().enumerate() {
            let (before, share) = (wide(k), (left / (n - i) as f32).max(0.0));
            if before > share {
                self.outer(k, (share, room.1), Flow::Row);
            }
            left -= wide(k);
            saved += before - wide(k);
        }
        saved
    }

    /// With the room it takes because the mouse is near.
    fn outer(&mut self, k: &mut Inst<'a>, room: Pair, flow: Flow) -> Pair {
        let (w, h) = self.measure(k, room, flow);
        (w * k.zoom, h * k.zoom)
    }

    /// `width` and `high`: the ones that the skin gives it.
    fn text(&self, n: &mut Inst, room: Pair, width: Option<f32>, high: Option<f32>, around: Flow) -> Pair {
        let shown = shown(n);
        let l = n.letters.clone();
        let shown = l.case.of(&shown);
        let wrap = wraps(n, around);
        let mut most = width.map_or(room.0, |w| w.min(room.0));
        if let Some(cap) = n.cap {
            most = most.min(cap);
        }
        n.lines = lines(&shown, &l, wrap.then_some(most), self.m);
        if let (true, Some(high), Some(one)) = (wrap, high, n.lines.first().map(|x| x.1)) {
            // Lines without room would lie over other parts. The last one gets the rest, and ends with dots.
            let fits = ((high / one.max(1.0)) as usize).max(1);
            if n.lines.len() > fits {
                let rest = n.lines.split_off(fits - 1);
                let rest: Vec<String> = rest.into_iter().map(|x| x.0).collect();
                n.lines.push((rest.join(" "), one));
            }
        }
        let wide = |t: &str| self.m.faced(t, l.size, l.weight, &l.face).0.ceil() + 1.0;
        let w = n.lines.iter().map(|x| wide(&x.0)).fold(0.0, f32::max);
        let h = n.lines.iter().map(|x| x.1).sum();
        (if n.cap.is_some() || wrap || cut_short(n) { w.min(most) } else { w }, h)
    }

    /// Too many entries for the room: titles get narrower, then go, and then the last entries go.
    fn fit(&mut self, n: &mut Inst<'a>, room: Pair) {
        let gap = n.props.gap.unwrap_or(6.0);
        let (flow, columns) = (n.flow, n.props.columns);
        let most = turn(flow, room).0 + 0.01;
        if flow == Flow::Grid {
            let (_, h) = self.line(&mut n.kids, flow, gap, columns, room);
            let cell = n.kids.iter().map(|k| k.size.0 * k.zoom).fold(0.0, f32::max);
            let across = columns_for(n.kids.len(), columns, (room.0, cell, gap)).min(n.kids.len().max(1));
            let down = n.kids.len().div_ceil(across.max(1)).max(1);
            let one = (h + gap) / down as f32;
            let places = ((room.1 + gap + 0.01) / one).floor().max(1.0) as usize * across;
            if places < n.kids.len() {
                self.shorten(n, places, room, None);
            }
            return;
        }
        let len = |me: &mut Self, kids: &mut Vec<Inst<'a>>, cap: Option<f32>| {
            kids.iter_mut().for_each(|k| limit(k, cap));
            turn(flow, me.line(kids, flow, gap, columns, room)).0
        };
        if len(self, &mut n.kids, None) <= most {
            return;
        }
        let widest = n.kids.iter().map(widest).fold(0.0, f32::max);
        if widest > 0.0 {
            let least = LEAST_TEXT.min(widest);
            if len(self, &mut n.kids, Some(least)) <= most {
                let (mut lo, mut hi) = (least, widest);
                while hi - lo > 0.5 {
                    let mid = (lo + hi) / 2.0;
                    if len(self, &mut n.kids, Some(mid)) <= most { lo = mid } else { hi = mid }
                }
                len(self, &mut n.kids, Some(lo.floor().max(least)));
                return;
            }
            if len(self, &mut n.kids, Some(0.0)) <= most {
                return;
            }
        }
        let sizes: Vec<f32> = n.kids.iter().map(|k| turn(flow, k.size).0).collect();
        self.shorten(n, 0, room, Some((most, gap, sizes)));
    }

    /// Keep the first entries and the one in use, and let one part stand for the others. How many: either
    /// `places` with that part, or as many as go into a length.
    fn shorten(&mut self, n: &mut Inst<'a>, places: usize, room: Pair, by: Option<(f32, f32, Vec<f32>)>) {
        let all = n.kids.len();
        let Kind::List { more, .. } = n.part.kind else { return };
        let mut rest = more.map(|m| self.builder.rest(n, m, all));
        let keep = match by {
            None => places.saturating_sub(rest.is_some() as usize),
            Some((most, gap, sizes)) => {
                let last = rest.as_mut().map_or(-gap, |r| turn(n.flow, self.measure(r, room, n.flow)).0);
                let mut len = last;
                sizes
                    .iter()
                    .take_while(|s| {
                        len += **s + gap;
                        len <= most
                    })
                    .count()
            }
        };
        let active = n.kids.iter().position(|k| k.scope.item.is_some_and(|i| i.active()));
        if let Some(a) = active.filter(|a| *a >= keep && keep > 0) {
            n.kids.swap(a, keep - 1);
        }
        n.kids.truncate(keep);
        if let Some(m) = more {
            n.kids.push(self.builder.rest(n, m, all - keep));
        }
        // A highlight goes where its entry went.
        for (at, _) in &mut n.glides {
            *at = match *at {
                a if a == active && active.is_some_and(|a| a >= keep) && keep > 0 => Some(keep - 1),
                a => a.filter(|a| *a < keep),
            };
        }
    }

    /// The size of all entries of a long list, by the one that is there to be measured.
    fn long_size(&mut self, n: &mut Inst<'a>, wide: f32) -> Pair {
        let (flow, gap, columns) = (n.flow, n.props.gap.unwrap_or(6.0), n.props.columns);
        // The first entry, and the part above a group if there are any.
        let mut sizes = n.kids.iter_mut().map(|k| self.outer(k, (wide, ENDLESS), flow));
        let Some(one) = sizes.next() else { return (0.0, 0.0) };
        let head = sizes.next();
        let Some(long) = &n.long else { return (0.0, 0.0) };
        let mut rows = Rows::new(long.count, columns, flow, one, gap, wide);
        if let Some(h) = head {
            rows = rows.with(&long.groups, h.1);
        }
        let across = if flow == Flow::Grid { rows.across.min(rows.count).max(1) } else { 1 };
        let size = (across as f32 * (one.0 + gap) - gap, rows.high());
        n.rows = Some(rows);
        size
    }

    /// Make those of its entries that are near what is seen, which is `high`, and give them their places.
    fn long_kids(&mut self, n: &mut Inst<'a>, wide: f32, at: Pair, high: f32) {
        let (flow, gap) = (n.flow, n.props.gap.unwrap_or(6.0));
        let Some(long) = n.long.clone() else { return };
        let mut sizes = n.kids.iter().map(|k| (k.size.0 * k.zoom, k.size.1 * k.zoom));
        let Some(one) = sizes.next() else { return };
        let mut rows = Rows::new(long.count, n.props.columns, flow, one, gap, wide);
        if let Some(h) = sizes.next() {
            rows = rows.with(&long.groups, h.1);
        }
        drop(sizes);
        let made = long.made(rows.near(n.scroll.0, high), &n.key, self.builder.session);
        let heads = if long.steady() { rows.heads(n.scroll.0, high) } else { 0..rows.sections.len() };
        self.builder.some(n, &long, &made, heads.clone());
        let rows = Rows { first: rows.first.offset(at.0, at.1), ..rows };
        let entries = made.len();
        for (k, i) in n.kids.iter_mut().zip(made) {
            self.outer(k, (rows.first.w, ENDLESS), flow);
            let r = rows.spot(i);
            if flow == Flow::Grid {
                share_room(k, n.props.columns);
            }
            self.put(k, (r.w, r.h), (r.x, r.y));
        }
        for (k, i) in n.kids.iter_mut().skip(entries).zip(heads) {
            self.outer(k, (wide, ENDLESS), Flow::Column);
            self.put(k, (wide, rows.head - gap), (at.0, at.1 + rows.sections[i].top));
        }
        n.rows = Some(rows);
    }

    /// Give a part its final size and its children their places.
    pub fn arrange(&mut self, n: &mut Inst<'a>, size: Pair) {
        n.size = size;
        let p = n.props.padding.unwrap_or([0.0; 4]);
        let gap = n.props.gap.unwrap_or(6.0);
        let (mut room, mut at) = (inner(size, p), (p[3], p[0]));
        if scrolls(n) {
            let most = (n.tall - room.1).max(0.0);
            let gone = self.builder.session.scrolls.get(&n.key).copied().unwrap_or(0.0);
            n.scroll = (gone.clamp(0.0, most), most);
            room.1 += most;
            at.1 -= n.scroll.0;
            if n.long.is_some() {
                return self.long_kids(n, room.0, at, size.1);
            }
        }
        self.share(&mut n.kids, n.flow, gap, n.props.columns, room, at);
    }

    pub fn share(
        &mut self,
        kids: &mut [Inst<'a>],
        flow: Flow,
        gap: f32,
        columns: Option<f32>,
        room: Pair,
        at: Pair,
    ) {
        let kids: Vec<&mut Inst<'a>> = kids.iter_mut().filter(|k| !k.absent).collect();
        let n = kids.len();
        if flow == Flow::Grid {
            let natural = kids
                .iter()
                .fold((0f32, 0f32), |s, k| (s.0.max(k.size.0 * k.zoom), s.1.max(k.size.1 * k.zoom)));
            let all = columns_for(n, columns, (room.0, natural.0, gap));
            let across = all.min(n.max(1));
            // In a wide grid the places that nobody has taken yet stay free, so nothing moves when more comes.
            let share = |across: f32| (room.0 + gap) / across - gap;
            let named = columns.map(|_| share(all as f32)).filter(|w| *w >= natural.0);
            let w = named.unwrap_or(share(across as f32).max(natural.0));
            for (i, k) in kids.into_iter().enumerate() {
                let place = ((i % across) as f32 * (w + gap), (i / across) as f32 * (natural.1 + gap));
                share_room(k, columns);
                self.put(k, (w, natural.1), (at.0 + place.0, at.1 + place.1));
            }
            return;
        }
        if flow == Flow::Stack {
            kids.into_iter().for_each(|k| self.put(k, room, at));
            return;
        }
        let (long, thick) = turn(flow, room);
        let used: f32 =
            kids.iter().map(|k| turn(flow, k.size).0 * k.zoom).sum::<f32>() + gap * (n as f32 - 1.0).max(0.0);
        let takes = |k: &Inst| {
            let (w, h) = fills(k);
            // A space has one size, along the flow.
            if flow == Flow::Row || matches!(k.part.kind, Kind::Space) { w } else { h }
        };
        let share = (long - used).max(0.0) / kids.iter().filter(|k| takes(k)).count().max(1) as f32;
        let mut along = 0.0;
        for k in kids {
            let mut len = turn(flow, k.size).0 * k.zoom;
            if takes(k) {
                len += share;
            }
            let (x, y) = turn(flow, (along, 0.0));
            self.put(k, turn(flow, (len, thick)), (at.0 + x, at.1 + y));
            along += len + gap;
        }
    }

    /// Into a cell, as large as it wants or as the cell, where its `align` says.
    fn put(&mut self, k: &mut Inst<'a>, cell: Pair, at: Pair) {
        let (fw, fh) = fills(k);
        let (ax, ay, all) = match k.props.align {
            Some(Align::At(x, y)) => (x, y, false),
            Some(Align::Fill) => (0.5, 0.5, true),
            None => (0.5, 0.5, false),
        };
        let z = k.zoom;
        // Text that is too long for its place ends in dots instead of leaving it.
        let most = |v: f32, cell: f32| if matches!(k.part.kind, Kind::Text) { v.min(cell) } else { v };
        let w = if fw || (all && k.props.width.is_none()) { cell.0 / z } else { most(k.size.0, cell.0 / z) };
        let h = if fh || (all && k.props.height.is_none()) { cell.1 / z } else { k.size.1 };
        // It grows from its middle, so its place is the middle of the larger one made for it.
        let (left, top) = ((cell.0 - w * z) * ax, (cell.1 - h * z) * ay);
        k.at = (at.0 + left + w * (z - 1.0) / 2.0, at.1 + top + h * (z - 1.0) / 2.0);
        self.arrange(k, (w, h));
    }
}

/// With as many columns as fit, an entry with `align = "fill"` takes its share of the room. Its width is the least that it gets.
fn share_room(k: &mut Inst, columns: Option<f32>) {
    if columns == Some(AS_FIT) && k.props.align == Some(Align::Fill) {
        k.props.width = None;
    }
}

/// How many columns there is place for, also when there are fewer entries. `fit`: the room, the widest entry and the gap.
pub(crate) fn columns_for(n: usize, columns: Option<f32>, fit: (f32, f32, f32)) -> usize {
    let (room, one, gap) = fit;
    match columns {
        Some(AS_FIT) => (((room + gap + 0.01) / (one + gap).max(1.0)) as usize).max(1),
        Some(c) => c as usize,
        None => ((n as f32).sqrt().ceil() as usize).max(1),
    }
}

/// What may shrink gets at most this much room. No text of it stays when that is nothing, but a row keeps a little.
fn limit(n: &mut Inst, cap: Option<f32>) {
    if n.props.shrink == Some(true) && matches!(n.part.kind, Kind::Holder(_)) {
        n.props.width.clone_from(&n.width);
        if let (Some(c), Some(Size::Is(Num::Is(w)))) = (cap, &n.width) {
            n.props.width = Some(Size::Is(Num::Is(w.min(c.max(LEAST_TEXT)))));
        }
    } else if n.props.shrink == Some(true) {
        n.cap = cap;
        n.absent = cap == Some(0.0);
        if let Some(c) = cap
            && let Some(Size::Is(Num::Is(w))) = n.width
        {
            n.props.width = Some(Size::Is(Num::Is(w.min(c))));
        } else {
            n.props.width.clone_from(&n.width);
        }
    }
    n.kids.iter_mut().for_each(|k| limit(k, cap));
}
fn widest(n: &Inst) -> f32 {
    let own = if n.props.shrink == Some(true) { n.size.0 } else { 0.0 };
    n.kids.iter().map(widest).fold(own, f32::max)
}

/// The words of a text, as they were written.
pub(crate) fn shown(n: &Inst) -> String {
    n.props.text.as_ref().map(|t| t.show(&n.scope)).unwrap_or_default()
}

/// Break text at line breaks and, when `width` is given, also at spaces. Each line with its height.
fn lines(text: &str, l: &Letters, width: Option<f32>, m: &dyn Measure) -> Vec<(String, f32)> {
    let size = |t: &str| m.faced(t, l.size, l.weight, &l.face);
    let mut all: Vec<String> = vec![];
    for line in text.split('\n') {
        let Some(max) = width else {
            all.push(line.into());
            continue;
        };
        let mut now = String::new();
        for word in line.split(' ') {
            let longer = if now.is_empty() { word.to_string() } else { format!("{now} {word}") };
            if !now.is_empty() && size(&longer).0 > max {
                all.push(std::mem::replace(&mut now, word.into()));
            } else {
                now = longer;
            }
        }
        all.push(now);
    }
    // An empty line still takes its height.
    let high = |l: &str| size(if l.is_empty() { " " } else { l }).1.ceil();
    all.into_iter().map(|l| (l.clone(), high(&l))).collect()
}
