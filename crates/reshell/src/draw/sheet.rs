//! A panel: shadow, what shines through from behind, its background, its parts and the line around it.
//!
//! The parts of a panel have places on the screen, not in the panel. So the panel can grow, shrink and
//! move over them, and only covers and uncovers what is there.
use super::drive::{C, N, Numbers, tone};
use super::neck::{self, Neck};
use super::piece::{CORNER, Kids, border, rounded};
use super::{Ctx, Way, bent, frost, hollow};
use reshell_skin::flight::Flight;
use reshell_skin::frost::is_dark;
use reshell_skin::{Backdrop, Look, Scene};
use smooth_compose::effect::Effect;
use smooth_compose::{Backdrop as Behind, GlassStyle, Layer};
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
    /// The light in the edge of frosted glass, and the picture of its grain, which lies in the backdrop.
    shine: ShapeVisual,
    dust: Option<Layer>,
    /// Holds the parts, and cuts them off at the edge of the panel if the skin wants that.
    inside: ContainerVisual,
    face: ShapeVisual,
    rim: ShapeVisual,
    edge: CompositionGeometricClip,
    /// The clip of what shines through from behind.
    behind: CompositionGeometricClip,
    neck: Neck,
    pub(super) kids: Kids,
    dressed: Option<Dress>,
}

/// What does not glide. New brushes are only made when this changes.
#[derive(Clone, Copy, PartialEq)]
struct Dress {
    shadow: f32,
    /// Blurred glass has no shadow below it, and this is how round the hole is, in physical pixels.
    hole: Option<f32>,
    backdrop: Backdrop,
    clear: bool,
    dark: bool,
    clip: bool,
    border: f32,
    scale: f32,
    /// It stands at the left or the right edge.
    upright: bool,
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
        let behind = clip("Vector2(0, 0)")?;
        uncover(&backdrop, &behind, &nums)?;
        let edge = clip("Vector2(p.x, p.y)")?;
        let (inside, face, rim) =
            (comp.CreateContainerVisual()?, rounded(&nums, c, true)?, rounded(&nums, c, true)?);
        let brushes = (sprite(&face, 0)?.FillBrush()?, sprite(&rim, 1)?.StrokeBrush()?);
        let neck = Neck::new(c, &brushes.0, &brushes.1)?;
        let shine = comp.CreateShapeVisual()?;
        nums.tie(&shine, h!("Offset"), "Vector3(p.x, p.y, 0)")?;
        nums.tie(&shine, h!("Size"), "Vector2(Max(p.w, 0), Max(p.h, 0))")?;
        // Background below the parts, line above them.
        face.Shapes()?.RemoveAt(1)?;
        rim.Shapes()?.RemoveAt(0)?;
        let all = root.Children()?;
        all.InsertAtTop(&shadow)?;
        all.InsertAtTop(&backdrop)?;
        all.InsertAtTop(&bent)?;
        all.InsertAtTop(&face)?;
        all.InsertAtTop(&shine)?;
        all.InsertAtTop(neck.face())?;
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
            shine,
            dust: None,
            inside,
            face,
            rim,
            edge,
            behind,
            neck,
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
        // Joined bars have one sheet of glass. When another one of them begins to paint it, it is there at once.
        let glass = if old.is_some_and(|o| o.glass.passes(&s.glass)) { Way::jump(c.now) } else { way };
        let r = s.sheet();
        let px = |v: f32| (v * k).round();
        for (n, v) in [(N::X, px(r.x)), (N::Y, px(r.y)), (N::W, px(r.w)), (N::H, px(r.h))] {
            self.nums.set(n, v, glass)?;
        }
        self.look(&b.look, k, (way, glass), c)?;
        self.dress(s, c)?;
        if self.neck.follow(s, &mut self.nums, (way, glass), c)? {
            self.show_neck()?;
        }
        self.kids.update(old.map_or(&[], |o| &o.body.kids), &b.kids, (0.0, 0.0), 0.0, b.motion.stagger, c)
    }

    /// `glass`: how the glass gets there.
    fn look(&mut self, l: &Look, k: f32, (way, glass): (Way, Way), c: &Ctx) -> Result<()> {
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
        self.nums.set(N::Radius, l.radius * k, glass)?;
        let colours = [(C::Top, l.top), (C::Bottom, l.bottom), (C::Border, l.border), (C::Under, l.under)];
        colours.into_iter().try_for_each(|(n, to)| self.nums.color(n, to, glass.calm()))
    }

    fn dress(&mut self, s: &Scene, c: &Ctx) -> Result<()> {
        // Without the wallpaper, or without transparency, it is like any other glass.
        let wall = c.wall.filter(|_| s.backdrop == Backdrop::Bent && c.effects.transparency);
        let plain = s.backdrop == Backdrop::Bent && wall.is_none();
        let backdrop = if plain { Backdrop::Blur } else { s.backdrop };
        let frosted = backdrop == Backdrop::Frost;
        let blurs = (backdrop == Backdrop::Blur || frosted) && c.effects.transparency;
        // As `CORNER` has it once the panel is at rest.
        let sheet = s.sheet();
        let round = s.body.look.radius.min(sheet.w.min(sheet.h) / 2.0) * c.scale;
        let d = Dress {
            shadow: s.shadow,
            hole: (blurs && s.shadow > 0.0).then_some(round),
            backdrop,
            clear: c.effects.transparency,
            dark: is_dark(s.body.look.top),
            clip: s.clip,
            border: s.body.border_width,
            scale: c.scale,
            upright: s.upright,
        };
        if self.dressed == Some(d) && !c.repaint {
            return Ok(());
        }
        self.dressed = Some(d);
        let comp = &c.gfx.compositor;
        let line = d.border * c.scale;
        border(&self.rim, 0, line, &self.nums)?;
        // The place of the line is in its geometry, which can go on over an end.
        let rim = sprite(&self.rim, 0)?;
        rim.SetOffset(Vector2::default())?;
        let on = |geo: CompositionGeometry, at: &str, line: f32| {
            neck::go_on(&geo.cast()?, at, d.upright, line, &self.nums)
        };
        on(rim.Geometry()?, "Vector2(0, 0)", line)?;
        on(sprite(&self.face, 0)?.Geometry()?, "Vector2(0, 0)", 0.0)?;
        on(self.behind.Geometry()?, "Vector2(0, 0)", 0.0)?;
        on(self.edge.Geometry()?, "Vector2(p.x, p.y)", 0.0)?;
        self.inside
            .SetClip(if d.clip { Some(self.edge.cast::<CompositionClip>()?) } else { None }.as_ref())?;
        if d.shadow > 0.0 {
            let (brush, reach, down) = if let Some(radius) = d.hole {
                hollow::hollow(c.gfx, c.scale, d.shadow, radius)?
            } else {
                let made = GlassStyle::new(c.gfx, Behind::Solid, c.scale, d.shadow)?;
                (made.shadow, made.shadow_reach, (made.shadow_reach * 0.18).round())
            };
            self.shadow.SetBrush(&brush)?;
            neck::shade(&self.shadow, c.gfx, d.upright, (reach, down), &self.nums)?;
        }
        self.shadow.SetIsVisible(d.shadow > 0.0)?;
        self.show_neck()?;
        self.bent.Children()?.RemoveAll()?;
        if let Some((wall, off)) = wall {
            bent::fill(&self.bent, wall, off, &self.nums, c.gfx, c.scale)?;
        }
        self.backdrop.Children()?.RemoveAll()?;
        self.dust = None;
        self.shine.Shapes()?.Clear()?;
        if frosted {
            frost::shine(&self.shine, d.upright, c, &self.nums)?;
        }
        match (d.backdrop, d.clear) {
            (Backdrop::Frost, true) => {
                self.backdrop.SetBrush(&frost::behind(comp, s.body.look.top)?)?;
                let (dust, layer) = frost::dust(c)?;
                self.backdrop.Children()?.InsertAtTop(&dust)?;
                self.dust = Some(layer);
            }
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
            (Backdrop::Blur | Backdrop::Frost, false) => {
                let brush = comp.CreateColorBrush()?;
                let solid = tone(C::Top).replacen("Clamp(p.ta, 0, 255)", "p.ta > 0 ? 255.0 : 0.0", 1);
                self.nums.tie(&brush, h!("Color"), &solid)?;
                self.backdrop.SetBrush(&brush)?;
            }
            (Backdrop::None | Backdrop::Bent, _) => {}
        }
        self.backdrop.SetIsVisible(frosted || d.backdrop == Backdrop::Blur)
    }

    /// The path of the neck in place of the box, or the box again.
    fn show_neck(&self) -> Result<()> {
        let on = self.neck.on;
        self.neck.face().SetIsVisible(on)?;
        self.face.SetIsVisible(!on)?;
        self.rim.SetIsVisible(!on)?;
        self.shine.SetIsVisible(!on)?;
        if on { self.neck.cover(&self.backdrop) } else { uncover(&self.backdrop, &self.behind, &self.nums) }
    }
    /// Two bars grow together. True: they are still about to.
    pub fn grow_together(&mut self, now: Instant) -> Result<bool> {
        if self.neck.tick(&self.nums, now)? {
            self.show_neck()?;
        }
        Ok(self.neck.moving(now))
    }

    /// The ends at which it still grows together with the next one.
    pub fn closing(&self, now: Instant) -> [bool; 2] {
        self.neck.closing(now)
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

fn sprite(v: &ShapeVisual, which: u32) -> Result<CompositionSpriteShape> {
    v.Shapes()?.GetAt(which)?.cast()
}

/// What shines through from behind is as large as the panel.
fn uncover(v: &SpriteVisual, clip: &CompositionGeometricClip, nums: &Numbers) -> Result<()> {
    nums.tie(v, h!("Offset"), "Vector3(p.x, p.y, 0)")?;
    nums.tie(v, h!("Size"), "Vector2(Max(p.w, 0), Max(p.h, 0))")?;
    v.SetClip(clip)
}
