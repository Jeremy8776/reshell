//! Builds the [`Scene`] of one panel on one screen: tree, sizes, place, and the look of every node.
use crate::grid;
use crate::join::Glass;
use crate::layout::{Layout, inner, turn};
use crate::nodes::Nodes;
use crate::place::{self, Anchor};
use crate::props::*;
use crate::scene::*;
use crate::session::Session;
use crate::skin::*;
use crate::tree::{Builder, Inst, Root};
use crate::value::World;
use smooth_motion::Spring;
use smooth_shapes::color::{Color, rgb};
use smooth_shapes::rect;

/// So large is the pin on a pinned panel while somebody pulls at it.
const TUGGED: f32 = 1.45;

/// Movement when the skin says nothing about it.
pub const PANEL: Spring = Spring::new(15.0, 0.78);
/// Shrinking back without a bounce: on the way out one reads as a mistake.
pub const LEAVE: Spring = Spring::new(19.0, 1.0);
pub const PART: Spring = Spring::new(18.0, 0.8);
pub const GLIDE: Spring = Spring::new(22.0, 0.82);

/// One screen, in device-independent pixels.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Area {
    pub id: isize,
    /// Of its usable part.
    pub size: (f32, f32),
}

pub struct Stage<'a> {
    pub skin: &'a Skin,
    pub session: &'a Session,
    pub world: &'a World<'a>,
    pub m: &'a dyn Measure,
}

/// How the inside of a panel is laid out.
struct Frame {
    flow: Flow,
    gap: f32,
    columns: Option<f32>,
    room: (f32, f32),
    pad: [f32; 4],
    /// Given by the skin, else it follows the content.
    want: (Option<f32>, Option<f32>),
    limit: (f32, f32),
}

impl Frame {
    fn size<'a>(&self, layout: &mut Layout<'_, 'a>, kids: &mut [Inst<'a>]) -> (f32, f32) {
        let (c, p) = (layout.line(kids, self.flow, self.gap, self.columns, self.room), self.pad);
        let fit = |want: Option<f32>, c: f32, most: f32| want.unwrap_or(c.min(most)).max(0.0);
        (fit(self.want.0, c.0 + p[1] + p[3], self.limit.0), fit(self.want.1, c.1 + p[0] + p[2], self.limit.1))
    }
    fn share<'a>(&self, layout: &mut Layout<'_, 'a>, kids: &mut [Inst<'a>], size: (f32, f32)) {
        let (room, at) = (inner(size, self.pad), (self.pad[3], self.pad[0]));
        layout.share(kids, self.flow, self.gap, self.columns, room, at);
    }
}

impl Stage<'_> {
    /// `others` are the scenes on the same screen that were built before this one.
    pub fn build(&self, panel: usize, area: Area, others: &[Scene]) -> Scene {
        let def = &self.skin.panels[panel];
        let mut builder = Builder::new(self.skin, self.session, self.world, panel, area.id);
        let mut root = builder.root();
        let is_open = self.session.is_open(self.skin, panel);
        // As large as the screen lets it be, whatever its skin and the person said before.
        let full = def.window && self.session.full.contains(&def.name);
        let margin = root.open.margin.filter(|_| !full).unwrap_or(if def.window { 0.0 } else { 8.0 });
        let limit = ((area.size.0 - 2.0 * margin).max(1.0), (area.size.1 - 2.0 * margin).max(1.0));
        let gap = root.open.gap.unwrap_or(10.0);
        let columns = root.open.columns;
        let pad = root.open.padding.unwrap_or([12.0; 4]);

        // The content is laid out for the open panel, also while the panel is closed. So it stays where it
        // is, and is covered and uncovered by the panel.
        let number = |s: &Option<Size>, most: f32| match s {
            Some(Size::Fill) => Some(most),
            Some(Size::Is(n)) => n.get(&root.scope).map(|n| n.min(most)),
            _ => None,
        };
        let said = (number(&root.open.width, limit.0), number(&root.open.height, limit.1));
        let sized = if full { Some(&area.size) } else { self.session.sizes.get(&def.name) };
        let sized = sized.filter(|_| def.window);
        let want = sized.map_or(said, |s| (Some(s.0.min(limit.0)), Some(s.1.min(limit.1))));
        let room = inner((want.0.unwrap_or(limit.0), want.1.unwrap_or(limit.1)), pad);
        let mut layout = Layout { m: self.m, builder: &mut builder, cut: false };
        let frame = Frame { flow: root.flow, gap, columns, room, pad, want, limit };
        let mut kids = std::mem::take(&mut root.kids);
        let edge = self.session.edge(self.skin, panel);
        let upright = edge.is_some_and(Edge::vertical);
        let join = self.session.join(&def.name, area.id);
        // Joined to a thicker bar it is as thick as that one, and its content stays in the middle.
        let grown = |(w, h): (f32, f32)| match join.thick {
            Some(t) if upright => (w.max(t), h),
            Some(t) => (w, h.max(t)),
            None => (w, h),
        };
        let mut open_size = grown(frame.size(&mut layout, &mut kids));
        frame.share(&mut layout, &mut kids, open_size);

        let place = root.open.place.clone().unwrap_or(Place::Spot(0.5, 0.5));
        let anchor = self.anchor(&place, others, self.session.windows.get(&def.name).map(|a| &a.from[..]));
        let mouse = self.session.home.get(&def.name).map_or(self.session.mouse, |h| h.1);
        let spot = |place: &Place, size: (f32, f32)| {
            // A bar that was dragged is at the edge it was dragged to, whatever state it is in.
            let moved = self.session.moved_to(self.skin, panel).map(|m| m.edge);
            let edge = if let Place::Edge(e) = place { Some(moved.unwrap_or(*e)) } else { None };
            let place = edge.map_or(place.clone(), Place::Edge);
            place::spot(&place, size, margin, area.size, anchor.as_ref(), mouse)
        };
        let mut at = spot(&place, open_size);
        // All of it is moved by this much: a bar that makes way, or a panel that was dragged.
        let free = place == Place::Free;
        // An ordinary window begins in the middle, unless its skin says where.
        let middle = def.window && free && root.open.x.is_none() && root.open.y.is_none();
        let middle = middle && !full && !self.session.spots.contains_key(&def.name);
        let (rx, ry) = Nodes(self).xy(&def.base, &root.scope);
        let by = match edge {
            Some(e) => {
                let mut s = self.session.stand(&def.name, area.id);
                s.shift += join.push;
                let to = place::stand(e, at, open_size, area.size, s);
                (to.0 - at.0, to.1 - at.1)
            }
            None if full => (0.0, 0.0),
            None if free => match self.session.spots.get(&def.name) {
                // One that is thrown lands wherever it lands. An ordinary window is as free as those of other programs, and
                // on the grid its far edges would jump while a near one is pulled.
                Some(s)
                    if self.session.on_grid
                        && def.drag
                        && def.throw.is_none()
                        && !def.window
                        && !self.session.laid.contains(&def.name) =>
                {
                    // The grid is the same for all skins, however large the person wants to see this one.
                    let k = self.session.zoom.unwrap_or(1.0);
                    let one = |at, long, all| grid::snap(at * k, long * k, all * k, grid::STEP) / k;
                    (one(s.0, open_size.0, area.size.0), one(s.1, open_size.1, area.size.1))
                }
                Some(s) if self.session.dragged.as_ref() == Some(&root.key) => *s,
                // The screen may have become smaller since, or its scale higher.
                Some(s) => place::on_screen(*s, open_size, area.size),
                None if middle => ((area.size.0 - open_size.0) / 2.0, (area.size.1 - open_size.1) / 2.0),
                None => (rx, ry),
            },
            None => (0.0, 0.0),
        };
        let aside = self.session.aside.get(&def.name);
        let by = aside.map_or(by, |a| (by.0 + a.by.0 + if is_open { 0.0 } else { a.tuck }, by.1 + a.by.1));
        if self.session.hover.as_ref().is_some_and(|h| within(h, &root.key)) {
            let real = (self.session.mouse.0 - by.0, self.session.mouse.1 - by.1);
            let mouse = (real.0 - at.0, real.1 - at.1);
            let before = crate::near::zoom(&mut kids, root.flow, mouse);
            if !before.is_empty() {
                layout.cut = true;
                open_size = grown(frame.size(&mut layout, &mut kids));
                frame.share(&mut layout, &mut kids, open_size);
                at = spot(&place, open_size);
                // What is under the mouse stays under it while its neighbours make room.
                let m = turn(root.flow, real).0;
                let off = crate::near::drift(&kids, &before, root.flow, m - turn(root.flow, at).0, mouse);
                let (dx, dy) = turn(root.flow, (off, 0.0));
                at = (at.0 + dx, at.1 + dy);
            }
        }

        let body_size = grown((
            number(&root.now.width, limit.0).filter(|_| sized.is_none()).unwrap_or(open_size.0),
            number(&root.now.height, limit.1).filter(|_| sized.is_none()).unwrap_or(open_size.1),
        ));
        let body_at = if root.now == root.open {
            at
        } else {
            spot(root.now.place.as_ref().unwrap_or(&place), body_size)
        };
        let nodes = Nodes(self);
        let mut look = nodes.panel_look(&root, body_size);
        join.onto(&mut look);
        if !free || middle {
            (look.x, look.y) = (look.x + by.0, look.y + by.1);
        } else if full || aside.is_some() || self.session.spots.contains_key(&def.name) {
            (look.x, look.y) = by;
        }
        if !is_open && !root.closed_look.1 {
            look.opacity = 0.0;
            if !root.closed_look.0 {
                look.scale *= 0.96;
            }
        }
        let mut strip = None;
        if let Some(edge) = edge.filter(|_| def.slide_away && is_open) {
            let bar = rect(body_at.0 + look.x, body_at.1 + look.y, body_size.0, body_size.1);
            let (way, left) = crate::hide::out(edge, bar, area.size);
            strip = Some(left);
            if self.session.is_away(&root.key) {
                // Faded out as well, or it would lie over a taskbar or on the next screen.
                (look.x, look.y, look.opacity) = (look.x + way.0, look.y + way.1, 0.0);
            }
        }
        let out = nodes.kids(&kids, &root.glides, at, None);
        let default = if is_open { PANEL } else { LEAVE };
        let marked = is_open && self.session.marked.contains(&def.name);
        let pinned = is_open && self.session.pinned.contains(&def.name);
        let pin = match (&self.session.tugged, &self.session.hover) {
            (Some(t), _) if pinned && *t == def.name => TUGGED,
            (_, Some(h)) if pinned && within(h, &root.key) => 1.0,
            _ => 0.0,
        };
        let mut body = Node {
            key: root.key.clone(),
            part: None,
            app: self.session.windows.get(&def.name).map(|a| a.id),
            rect: rect(body_at.0, body_at.1, body_size.0, body_size.1),
            border_width: join.face.map_or(root.now.border_width.unwrap_or(1.0), |f| f.border_width),
            zoom: 1.0,
            sharp: 1.0,
            motion: motion(&root.now, default),
            art: Art::None,
            from: None,
            to: None,
            resting: false,
            through: false,
            touch: rect(body_at.0, body_at.1, body_size.0, body_size.1),
            chosen: None,
            says: Some((Role::Text, self.label(&root).unwrap_or_else(|| def.name.clone()))),
            scroll: None,
            rows: None,
            steady: false,
            thumbnail: false,
            kids: out,
            look,
        };
        // It lies on the glass of a neighbour.
        let bare = join.glass == Glass::Elsewhere;
        self.session.hold_up(&mut body);
        body.kids.extend(self.session.band_in(self.skin, &body));
        Scene {
            key: root.key,
            panel,
            screen: area.id,
            open: is_open,
            shadow: join
                .face
                .map(|f| f.shadow)
                .or(root.now.shadow.as_ref().and_then(|s| s.get(&root.scope)))
                .unwrap_or(0.5)
                * if bare { 0.0 } else { 1.0 },
            backdrop: join
                .face
                .map(|f| f.backdrop)
                .or(root.now.backdrop)
                .filter(|_| !bare)
                .unwrap_or(if bare { Backdrop::None } else { Backdrop::Blur }),
            clip: root.now.clip.unwrap_or(true),
            rest: if free { (look.x, look.y) } else { (rx + by.0, ry + by.1) },
            by,
            ends: join.outline(),
            glass: join.glass,
            upright,
            strip,
            marked,
            pin,
            pinned,
            body,
        }
    }

    fn label(&self, root: &Root) -> Option<String> {
        root.now.label.as_ref().map(|l| l.show(&root.scope)).filter(|l| !l.is_empty())
    }

    /// `from` is the button that the panel was opened from. Of a part that is there many times it stands beside that one.
    fn anchor(&self, place: &Place, others: &[Scene], from: Option<&str>) -> Option<Anchor> {
        let Place::Beside { panel, part } = place else { return None };
        let s = others.iter().find(|s| s.panel == *panel)?;
        let moved = |r: smooth_shapes::Rect| match self.skin.panels[*panel].base.place {
            Some(Place::Free) => r.offset(s.body.look.x, s.body.look.y),
            _ => r.offset(s.by.0, s.by.1),
        };
        let mut at = s.body.rect;
        if let Some(name) = part {
            let (mut found, mut exact) = (None, false);
            s.body.walk(&mut |n| {
                let this = from.is_some_and(|f| within(f, &n.key));
                if (found.is_none() || this && !exact)
                    && n.part.is_some_and(|p| self.skin.parts[p].name == *name)
                {
                    (found, exact) = (Some(n.touch), this);
                }
            });
            at = found.unwrap_or(at);
        }
        // A window is large, and its menus belong to their buttons, so there they may lie over it.
        let whole = if self.skin.panels[*panel].window { at } else { s.body.rect };
        Some(Anchor { panel: moved(whole), at: moved(at), edge: self.session.edge(self.skin, *panel) })
    }
}

pub fn motion(p: &Props, default: Spring) -> Motion {
    Motion {
        spring: p.movement.map_or(Some(default), |m| m.0),
        delay: p.delay.unwrap_or(0.0),
        stagger: p.stagger.unwrap_or(0.0),
    }
}

/// Backgrounds of meters and sliders, their filled part, and what panels are made of by default.
pub const TRACK: Color = Color::WHITE.alpha(0.14);
pub const ACCENT: Color = rgb(0x7aa2f7);
pub const PAPER: Color = rgb(0x16161c).alpha(0.8);
