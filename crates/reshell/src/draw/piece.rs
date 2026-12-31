//! One part on the screen, with everything in it. It is told what the part was and what it is now, paints
//! what has new content, and sends the rest on its way.
use super::art::{self, Shown};
use super::below::Below;
use super::drive::{C, N, Numbers, tone};
use super::{Ctx, Lies, Way};
use reshell_skin::{Art, Look, Motion, Node, Spring};
use smooth_compose::glass::ui_color;
use smooth_shapes::color::Color;
use std::time::Instant;
use windows::UI::Composition::*;
use windows::core::*;
use windows_numerics::Vector2;

/// How things leave when the skin does not say.
const LEAVE: Spring = Spring::new(19.0, 1.0);

/// Point on the screen where a holder begins, in pixels of the skin.
type At = (f32, f32);

pub struct Piece {
    pub(super) key: String,
    root: ContainerVisual,
    /// The box and its border. Made when there is something to see of them.
    boxed: Option<ShapeVisual>,
    /// What is in it is cut off at its edge.
    pub(super) cut: bool,
    /// What Windows lays over it.
    pub(super) lies: Option<Lies>,
    /// Thickness of the border as it is drawn now.
    line: f32,
    art: Option<Shown>,
    /// The shadow and the outline of its text.
    below: Option<Below>,
    pub(super) nums: Numbers,
    pub kids: Kids,
}

/// What is in a holder, from back to front.
pub struct Kids {
    root: ContainerVisual,
    pub(super) all: Vec<Piece>,
    /// No longer in the skin's picture, but still to be seen.
    pub(super) leaving: Vec<(Piece, Instant)>,
}

impl Kids {
    pub fn new(root: ContainerVisual) -> Kids {
        Kids { root, all: vec![], leaving: vec![] }
    }

    /// `old` is what was shown before, or nothing. `at` is where the holder begins, `wait` what it adds to
    /// every delay, `stagger` the time from one child to the next.
    pub fn update(
        &mut self,
        old: &[Node],
        new: &[Node],
        at: At,
        wait: f32,
        stagger: f32,
        c: &Ctx,
    ) -> Result<()> {
        let mut before = std::mem::take(&mut self.all);
        let order: Vec<String> = before.iter().map(|p| p.key.clone()).collect();
        let mut turn = 0.0;
        for n in new {
            let was = old.iter().find(|o| o.key == n.key);
            let piece = before.iter().position(|p| p.key == n.key).map(|i| before.swap_remove(i));
            let was = was.filter(|_| piece.is_some());
            let mine = wait + turn * stagger;
            if n.part.is_some() && was != Some(n) {
                turn += 1.0;
            }
            let mut piece = match piece {
                Some(p) => p,
                None => Piece::new(n, c)?,
            };
            if was != Some(n) || c.repaint {
                piece.update(was, n, at, mine, c)?;
            }
            self.all.push(piece);
        }
        let mut changed = !order.iter().eq(self.all.iter().map(|p| &p.key));
        for mut p in before {
            changed = true;
            let last = old.iter().find(|o| o.key == p.key);
            if let Some(done) = p.leave(last, wait, c)?.filter(|_| self.leaving.len() < 200) {
                self.leaving.push((p, done));
            }
        }
        if changed { self.arrange() } else { Ok(()) }
    }

    fn arrange(&self) -> Result<()> {
        let all = self.root.Children()?;
        all.RemoveAll()?;
        self.leaving.iter().map(|l| &l.0).chain(&self.all).try_for_each(|p| all.InsertAtTop(&p.root))
    }

    /// Take away what has left. Gives the time of the next one to go.
    pub fn sweep(&mut self, now: Instant) -> Result<Option<Instant>> {
        let mut next: Option<Instant> = None;
        for (gone, _) in self.leaving.extract_if(.., |l| l.1 <= now) {
            self.root.Children()?.Remove(&gone.root)?;
        }
        for (_, t) in &self.leaving {
            next = Some(next.map_or(*t, |n| n.min(*t)));
        }
        for p in &mut self.all {
            if let Some(t) = p.kids.sweep(now)? {
                next = Some(next.map_or(t, |n| n.min(t)));
            }
        }
        Ok(next)
    }

    /// When everything in here has arrived.
    pub fn done(&self, now: Instant) -> Option<Instant> {
        self.all.iter().flat_map(|p| [p.nums.done(now), p.kids.done(now)]).flatten().max()
    }
}

impl Piece {
    fn new(n: &Node, c: &Ctx) -> Result<Piece> {
        let comp = &c.gfx.compositor;
        let nums = Numbers::new(c.gfx)?;
        let (root, inside) = (comp.CreateContainerVisual()?, comp.CreateContainerVisual()?);
        root.Children()?.InsertAtTop(&inside)?;
        nums.tie(&root, h!("Offset"), "Vector3(p.x + p.dx, p.y + p.dy, 0)")?;
        nums.tie(&root, h!("CenterPoint"), "Vector3(p.w / 2, p.h / 2, 0)")?;
        nums.tie(&root, h!("Scale"), "Vector3(Max(p.s, 0), Max(p.s, 0), 1)")?;
        nums.tie(&root, h!("RotationAngleInDegrees"), "p.t")?;
        nums.tie(&root, h!("Opacity"), "Clamp(p.o, 0, 1)")?;
        Ok(Piece {
            key: n.key.clone(),
            root,
            boxed: None,
            cut: false,
            lies: None,
            line: -1.0,
            art: None,
            below: None,
            nums,
            kids: Kids::new(inside),
        })
    }

    fn update(&mut self, old: Option<&Node>, n: &Node, at: At, wait: f32, c: &Ctx) -> Result<()> {
        // At the start only what the skin wants to come from somewhere does so.
        let still = (c.first || n.steady && old.is_none()) && !(old.is_none() && n.from.is_some());
        let motion = n.from.filter(|_| old.is_none()).map_or(n.motion, |f| f.1);
        let way = if still { Way::jump(c.now) } else { c.way(&motion, wait) };
        let jump = Way::jump(c.now);
        let k = c.scale;
        let abs = (at.0 + n.rect.x, at.1 + n.rect.y);
        // Whole pixels on the screen, not in the holder, or text would get blurred.
        let px = |v: f32| (v * k).round();
        let place = [px(abs.0) - px(at.0), px(abs.1) - px(at.1), px(n.rect.w), px(n.rect.h)];

        if old.is_none() {
            // Where it comes from. Without a word about it things fade in, but not all at the start.
            let from = n.from.map_or(n.look, |f| f.0);
            let unseen = n.resting || (n.from.is_none() && !c.first && !n.steady);
            self.look(&Look { opacity: if unseen { 0.0 } else { from.opacity }, ..from }, n, k, jump)?;
        }
        // A highlight that was away appears in place.
        let back = old.is_some_and(|o| o.resting) && !n.resting;
        let to = if old.is_none() || back { jump } else { way };
        if !n.resting {
            for (i, v) in [N::X, N::Y, N::W, N::H].into_iter().zip(place) {
                self.nums.set(i, v, to)?;
            }
            let look = if back { Look { opacity: self.nums.goal(N::Opacity), ..n.look } } else { n.look };
            self.look(&look, n, k, if back { jump } else { way })?;
        }
        self.nums.set(N::Opacity, n.look.opacity, way.calm())?;

        self.dress(n, k, c)?;
        if n.scroll.is_some() && !self.cut {
            self.nums.tie(&self.kids.root, h!("Size"), "Vector2(Max(p.w, 0), Max(p.h, 0))")?;
            self.kids.root.SetClip(&c.gfx.compositor.CreateInsetClip()?)?;
            self.cut = true;
        }
        self.lies = match n.art {
            Art::Window { app } => Some(Lies::Window(app)),
            Art::Preview { file, .. } => Some(Lies::File(file)),
            _ => None,
        };
        let place = art::show(&mut self.art, old, n, &mut self.nums, way, c)?;
        if place | Below::show(&mut self.below, old, n, &self.nums, way, c)? {
            let all = self.root.Children()?;
            all.RemoveAll()?;
            if let Some(b) = &self.boxed {
                all.InsertAtTop(b)?;
            }
            if let Some(b) = &self.below {
                all.InsertAtTop(&b.visual)?;
            }
            if let Some(a) = &self.art {
                all.InsertAtTop(&a.visual)?;
            }
            all.InsertAtTop(&self.kids.root)?;
        }
        let wait = wait + n.motion.delay;
        self.kids.update(old.map_or(&[], |o| &o.kids), &n.kids, abs, wait, n.motion.stagger, c)
    }

    fn look(&mut self, l: &Look, n: &Node, k: f32, way: Way) -> Result<()> {
        let calm = way.calm();
        self.nums.set(N::Dx, l.x * k, way)?;
        self.nums.set(N::Dy, l.y * k, way)?;
        self.nums.set(N::Scale, l.scale * n.zoom, way)?;
        self.nums.set(N::Turn, l.rotate, way)?;
        self.nums.set(N::Opacity, l.opacity, calm)?;
        self.nums.set(N::Radius, l.radius * k, calm)?;
        self.below.iter_mut().try_for_each(|b| b.look(l, calm))?;
        let edge = [(C::Border, l.border), (C::Under, l.under)];
        edge.into_iter().try_for_each(|(c, to)| self.nums.color(c, to, calm))?;
        let colours = [(C::Top, l.top), (C::Bottom, l.bottom), (C::Ink, l.ink)];
        colours.into_iter().try_for_each(|(c, to)| self.nums.color(c, to, calm))
    }

    /// Make the box once it has a colour.
    fn dress(&mut self, n: &Node, k: f32, c: &Ctx) -> Result<()> {
        let looks = [Some(&n.look), n.from.as_ref().map(|f| &f.0)].into_iter().flatten();
        let seen = |l: &Look| l.top.a > 0.0 || l.bottom.a > 0.0 || l.border.a > 0.0 || l.under.a > 0.0;
        if self.boxed.is_none() && looks.into_iter().any(seen) {
            let v = rounded(&self.nums, c, false)?;
            self.root.Children()?.InsertAtBottom(&v)?;
            self.boxed = Some(v);
        }
        let wide = n.border_width * k;
        if let Some(v) = self.boxed.as_ref().filter(|_| self.line != wide) {
            border(v, 1, wide, &self.nums)?;
            self.line = wide;
        }
        Ok(())
    }

    /// Set out to where it goes when it leaves. Gives the time when it is gone, or nothing when it is now.
    fn leave(&mut self, last: Option<&Node>, wait: f32, c: &Ctx) -> Result<Option<Instant>> {
        let Some(n) = last.filter(|n| !n.resting && !n.steady) else { return Ok(None) };
        let fade = Motion { spring: Some(LEAVE), ..Default::default() };
        let (look, motion) = n.to.unwrap_or((Look { opacity: 0.0, ..n.look }, fade));
        self.look(&look, n, c.scale, c.way(&motion, wait))?;
        Ok(self.nums.done(c.now))
    }
}

/// A box with round corners, two colours from top to bottom, and a line around it. With `sheet` it has its
/// own place, otherwise it starts at the corner of its visual.
pub fn rounded(nums: &Numbers, c: &Ctx, sheet: bool) -> Result<ShapeVisual> {
    let comp = &c.gfx.compositor;
    let v = comp.CreateShapeVisual()?;
    nums.tie(&v, h!("Size"), "Vector2(Max(p.w, 0), Max(p.h, 0))")?;
    if sheet {
        nums.tie(&v, h!("Offset"), "Vector3(p.x, p.y, 0)")?;
    }
    let fill = comp.CreateRoundedRectangleGeometry()?;
    nums.tie(&fill, h!("Size"), "Vector2(Max(p.w, 0), Max(p.h, 0))")?;
    nums.tie(&fill, h!("CornerRadius"), &format!("Vector2({CORNER}, {CORNER})"))?;
    let shape = comp.CreateSpriteShapeWithGeometry(&fill)?;
    shape.SetFillBrush(&gradient(nums, c, [&tone(C::Top), &tone(C::Bottom)])?)?;
    v.Shapes()?.Append(&shape)?;

    let line = comp.CreateSpriteShapeWithGeometry(&comp.CreateRoundedRectangleGeometry()?)?;
    line.SetStrokeBrush(&gradient(nums, c, [&tone(C::Border), &tone(C::Under)])?)?;
    v.Shapes()?.Append(&line)?;
    Ok(v)
}

/// The roundness that fits, however the size swings.
pub const CORNER: &str = "Clamp(p.r, 0, Max(Min(p.w, p.h), 0) / 2)";

/// Give the line around a box its thickness, in physical pixels. `which` is its place among the shapes.
pub fn border(v: &ShapeVisual, which: u32, wide: f32, nums: &Numbers) -> Result<()> {
    let shape: CompositionSpriteShape = v.Shapes()?.GetAt(which)?.cast()?;
    let half = wide / 2.0;
    shape.SetStrokeThickness(wide)?;
    shape.SetOffset(Vector2 { X: half, Y: half })?;
    let geo: CompositionRoundedRectangleGeometry = shape.Geometry()?.cast()?;
    nums.tie(&geo, h!("Size"), &format!("Vector2(Max(p.w - {wide}, 0), Max(p.h - {wide}, 0))"))?;
    let corner = format!("Max({CORNER} - {half}, 0)");
    nums.tie(&geo, h!("CornerRadius"), &format!("Vector2({corner}, {corner})"))
}

fn gradient(nums: &Numbers, c: &Ctx, tones: [&str; 2]) -> Result<CompositionLinearGradientBrush> {
    let comp = &c.gfx.compositor;
    let b = comp.CreateLinearGradientBrush()?;
    b.SetStartPoint(Vector2 { X: 0.0, Y: 0.0 })?;
    b.SetEndPoint(Vector2 { X: 0.0, Y: 1.0 })?;
    for (i, t) in tones.into_iter().enumerate() {
        let s =
            comp.CreateColorGradientStopWithOffsetAndColor(i as f32, ui_color(Color::BLACK.alpha(0.0)))?;
        nums.tie(&s, h!("Color"), t)?;
        b.ColorStops()?.Append(&s)?;
    }
    Ok(b)
}
