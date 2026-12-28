//! A panel: shadow, what shines through from behind, its background, its parts and the line around it.
//!
//! The parts of a panel have places on the screen, not in the panel. So the panel can grow, shrink and
//! move over them, and only covers and uncovers what is there.
use super::drive::{C, N, Numbers, tone};
use super::piece::{CORNER, Kids, border, rounded};
use super::{Ctx, Way, bent};
use reshell_skin::flight::Flight;
use reshell_skin::{Backdrop, Look, Scene};
use smooth_compose::effect::Effect;
use smooth_compose::{Backdrop as Behind, GlassStyle};
use std::time::Instant;
use windows::Graphics::Effects::IGraphicsEffectSource;
use windows::UI::Composition::*;
use windows::core::*;
use windows_numerics::Vector2;

pub struct Sheet {
    pub root: ContainerVisual,
    pub(super) nums: Numbers,
    shadow: SpriteVisual,
    backdrop: SpriteVisual,
    /// In place of it, for bent glass.
    bent: ContainerVisual,
    /// Holds the parts, and cuts them off at the edge of the panel if the skin wants that.
    inside: ContainerVisual,
    face: ShapeVisual,
    rim: ShapeVisual,
    edge: CompositionGeometricClip,
    pub(super) kids: Kids,
    dressed: Option<Dress>,
}

/// What does not glide. New brushes are only made when this changes.
#[derive(Clone, Copy, PartialEq)]
struct Dress {
    shadow: f32,
    backdrop: Backdrop,
    clear: bool,
    dark: bool,
    clip: bool,
    border: f32,
    scale: f32,
}

impl Sheet {
    pub fn new(c: &Ctx) -> Result<Sheet> {
        let comp = &c.gfx.compositor;
        let nums = Numbers::new(c.gfx)?;
        let root = comp.CreateContainerVisual()?;
        nums.tie(&root, h!("Offset"), "Vector3(p.dx, p.dy, 0)")?;
        nums.tie(&root, h!("CenterPoint"), "Vector3(p.x + p.w / 2, p.y + p.h / 2, 0)")?;
        nums.tie(&root, h!("Scale"), "Vector3(Max(p.s, 0), Max(p.s, 0), 1)")?;
        nums.tie(&root, h!("RotationAngleInDegrees"), "p.t")?;
        nums.tie(&root, h!("Opacity"), "Clamp(p.o, 0, 1)")?;

        let clip = |place: &str| -> Result<CompositionGeometricClip> {
            let geo = comp.CreateRoundedRectangleGeometry()?;
            nums.tie(&geo, h!("Offset"), place)?;
            nums.tie(&geo, h!("Size"), "Vector2(Max(p.w, 0), Max(p.h, 0))")?;
            nums.tie(&geo, h!("CornerRadius"), &format!("Vector2({CORNER}, {CORNER})"))?;
            comp.CreateGeometricClipWithGeometry(&geo)
        };
        let shadow = comp.CreateSpriteVisual()?;
        let (backdrop, bent) = (comp.CreateSpriteVisual()?, comp.CreateContainerVisual()?);
        nums.tie(&backdrop, h!("Offset"), "Vector3(p.x, p.y, 0)")?;
        nums.tie(&backdrop, h!("Size"), "Vector2(Max(p.w, 0), Max(p.h, 0))")?;
        backdrop.SetClip(&clip("Vector2(0, 0)")?)?;
        let edge = clip("Vector2(p.x, p.y)")?;
        let (inside, face, rim) =
            (comp.CreateContainerVisual()?, rounded(&nums, c, true)?, rounded(&nums, c, true)?);
        // Background below the parts, line above them.
        face.Shapes()?.RemoveAt(1)?;
        rim.Shapes()?.RemoveAt(0)?;
        let all = root.Children()?;
        all.InsertAtTop(&shadow)?;
        all.InsertAtTop(&backdrop)?;
        all.InsertAtTop(&bent)?;
        all.InsertAtTop(&face)?;
        all.InsertAtTop(&inside)?;
        all.InsertAtTop(&rim)?;
        let held = comp.CreateContainerVisual()?;
        inside.Children()?.InsertAtTop(&held)?;
        Ok(Sheet {
            root,
            nums,
            shadow,
            backdrop,
            bent,
            inside,
            face,
            rim,
            edge,
            kids: Kids::new(held),
            dressed: None,
        })
    }

    /// `old` is the scene before, if this one follows it.
    pub fn update(&mut self, old: Option<&Scene>, s: &Scene, size: (f32, f32), c: &Ctx) -> Result<()> {
        let b = &s.body;
        let k = c.scale;
        let way = if c.first { Way::jump(c.now) } else { c.way(&b.motion, 0.0) };
        // The compositor cuts off what is outside, so this has to hold all of the panel's window.
        self.inside.SetSize(Vector2 { X: size.0, Y: size.1 })?;
        let r = b.rect;
        let px = |v: f32| (v * k).round();
        for (n, v) in [(N::X, px(r.x)), (N::Y, px(r.y)), (N::W, px(r.w)), (N::H, px(r.h))] {
            self.nums.set(n, v, way)?;
        }
        self.look(&b.look, k, way, c)?;
        self.dress(s, c)?;
        self.kids.update(old.map_or(&[], |o| &o.body.kids), &b.kids, (0.0, 0.0), 0.0, b.motion.stagger, c)
    }

    fn look(&mut self, l: &Look, k: f32, way: Way, c: &Ctx) -> Result<()> {
        let calm = way.calm();
        let place = if c.held { Way::jump(c.now) } else { way };
        if c.held {
            self.nums.stop();
        }
        self.nums.set(N::Dx, (l.x * k).round(), place)?;
        self.nums.set(N::Dy, (l.y * k).round(), place)?;
        self.nums.set(N::Scale, l.scale, way)?;
        self.nums.set(N::Turn, l.rotate, way)?;
        self.nums.set(N::Opacity, l.opacity, calm)?;
        // A panel that swings in size has corners that swing along.
        self.nums.set(N::Radius, l.radius * k, way)?;
        let colours = [(C::Top, l.top), (C::Bottom, l.bottom), (C::Border, l.border), (C::Under, l.under)];
        colours.into_iter().try_for_each(|(n, to)| self.nums.color(n, to, calm))
    }

    fn dress(&mut self, s: &Scene, c: &Ctx) -> Result<()> {
        // Without the wallpaper, or without transparency, it is like any other glass.
        let wall = c.wall.filter(|_| s.backdrop == Backdrop::Bent && c.effects.transparency);
        let plain = s.backdrop == Backdrop::Bent && wall.is_none();
        let d = Dress {
            shadow: s.shadow,
            backdrop: if plain { Backdrop::Blur } else { s.backdrop },
            clear: c.effects.transparency,
            dark: s.body.look.top.luminance() < 0.4,
            clip: s.clip,
            border: s.body.border_width,
            scale: c.scale,
        };
        if self.dressed == Some(d) && !c.repaint {
            return Ok(());
        }
        self.dressed = Some(d);
        let comp = &c.gfx.compositor;
        border(&self.rim, 0, d.border * c.scale, &self.nums)?;
        self.inside
            .SetClip(if d.clip { Some(self.edge.cast::<CompositionClip>()?) } else { None }.as_ref())?;
        if d.shadow > 0.0 {
            let made = GlassStyle::new(c.gfx, Behind::Solid, c.scale, d.shadow)?;
            self.shadow.SetBrush(&made.shadow)?;
            let r = made.shadow_reach;
            let down = (r * 0.18).round();
            self.nums.tie(
                &self.shadow,
                h!("Offset"),
                &format!("Vector3(p.x - {r}, p.y - {r} + {down}, 0)"),
            )?;
            let more = r * 2.0;
            let size = format!("Vector2(Max(p.w, 0) + {more}, Max(p.h, 0) + {more})");
            self.nums.tie(&self.shadow, h!("Size"), &size)?;
        }
        self.shadow.SetIsVisible(d.shadow > 0.0)?;
        self.face.SetIsVisible(true)?;
        self.bent.Children()?.RemoveAll()?;
        if let Some((wall, off)) = wall {
            bent::fill(&self.bent, wall, off, &self.nums, c.gfx, c.scale)?;
        }
        match (d.backdrop, d.clear) {
            (Backdrop::Blur, true) => {
                let behind = comp.CreateHostBackdropBrush()?;
                // Blur washes colours out. Put some life back.
                let from = CompositionEffectSourceParameter::Create(h!("behind"))?;
                let fx = Effect::saturation(
                    from.cast::<IGraphicsEffectSource>()?,
                    if d.dark { 1.55 } else { 1.35 },
                );
                let brush = comp.CreateEffectFactory(&fx)?.CreateBrush()?;
                brush.SetSourceParameter(h!("behind"), &behind)?;
                self.backdrop.SetBrush(&brush)?;
            }
            // Windows is set to show no transparency: the background colour, solid.
            (Backdrop::Blur, false) => {
                let brush = comp.CreateColorBrush()?;
                let solid = tone(C::Top).replacen("Clamp(p.ta, 0, 255)", "p.ta > 0 ? 255.0 : 0.0", 1);
                self.nums.tie(&brush, h!("Color"), &solid)?;
                self.backdrop.SetBrush(&brush)?;
            }
            (Backdrop::None | Backdrop::Bent, _) => {}
        }
        self.backdrop.SetIsVisible(d.backdrop == Backdrop::Blur)
    }

    /// Whether its parts are cut off at its edge.
    pub(super) fn clips(&self) -> bool {
        self.dressed.is_some_and(|d| d.clip)
    }

    /// Where a free panel is on its way right now, in physical pixels.
    pub fn moved(&self, now: Instant) -> (f32, f32) {
        (self.nums.at(N::Dx, now), self.nums.at(N::Dy, now))
    }
    pub fn fly(&mut self, x: Flight, y: Flight, now: Instant) -> Result<()> {
        self.nums.fly(N::Dx, x, now)?;
        self.nums.fly(N::Dy, y, now)
    }
    /// A flight ends anywhere. Lie still on whole pixels, or text would stay blurred.
    pub fn land(&mut self, now: Instant) -> Result<()> {
        self.nums.land(now)
    }
    pub fn flying(&self, now: Instant) -> bool {
        self.nums.flying(now)
    }

    /// When the panel and everything in it has arrived.
    pub fn done(&self, now: Instant) -> Option<Instant> {
        self.nums.done(now).max(self.kids.done(now))
    }
    pub fn sweep(&mut self, now: Instant) -> Result<Option<Instant>> {
        self.kids.sweep(now)
    }
}
