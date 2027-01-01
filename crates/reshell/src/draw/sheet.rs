//! A panel: shadow, what shines through from behind, its background, its parts and the line around it.
//!
//! The parts of a panel have places on the screen, not in the panel. So the panel can grow, shrink and
//! move over them, and only covers and uncovers what is there.
use super::drive::{C, N, Numbers, tone};
use super::neck::{self, Neck};
use super::piece::{CORNER, Kids, border, rounded};
use super::{Ctx, Way, bent, frost, hollow};
use super::{badge, ring};
use reshell_skin::flight::Flight;
use reshell_skin::frost::is_dark;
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
    /// The clip of what shines through from behind.
    behind: CompositionGeometricClip,
    neck: Neck,
    pub(super) kids: Kids,
    dressed: Option<Dress>,
    /// Only there once the panel has been chosen.
    ring: Option<ShapeVisual>,
    /// Only there once the mouse was on it while it was pinned.
    badge: Option<ShapeVisual>,
    /// The hand has it, and it can be a little away from it.
    in_hand: bool,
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
        nums.also(&[N::Sx, N::Sy])?;
        nums.tie(&root, h!("Offset"), "Vector3(p.dx + p.sx, p.dy + p.sy, 0)")?;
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
        // Background below the parts, line above them.
        face.Shapes()?.RemoveAt(1)?;
        rim.Shapes()?.RemoveAt(0)?;
        let all = root.Children()?;
        all.InsertAtTop(&shadow)?;
        all.InsertAtTop(&backdrop)?;
        all.InsertAtTop(&bent)?;
        all.InsertAtTop(&face)?;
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
            inside,
            face,
            rim,
            edge,
            behind,
            neck,
            kids: Kids::new(held),
            dressed: None,
            ring: None,
            badge: None,
            in_hand: false,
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
        if s.marked && self.ring.is_none() {
            self.ring = Some(ring::ring(&self.root, &self.nums, c)?);
        }
        if self.ring.is_some() {
            self.nums.set(N::Ring, if s.marked { 1.0 } else { 0.0 }, c.on(ring::SPRING))?;
        }
        if s.pin > 0.0 && self.badge.is_none() {
            self.badge = Some(badge::badge(&self.root, &self.nums, c)?);
        }
        if self.badge.is_some() {
            self.nums.set(N::Pin, s.pin, c.on(badge::SPRING))?;
        }
        if self.neck.follow(s, &mut self.nums, (way, glass), c)? {
            self.show_neck()?;
        }
        self.kids.update(old.map_or(&[], |o| &o.body.kids), &b.kids, (0.0, 0.0), 0.0, b.motion.stagger, c)
    }

    /// `glass`: how the glass gets there.
    fn look(&mut self, l: &Look, k: f32, (way, glass): (Way, Way), c: &Ctx) -> Result<()> {
        let calm = way.calm();
        let spring = c.place_way(way);
        if c.held {
            self.nums.stop();
        }
        // In the hand the panel is exactly where that is, and on a spring of its own it goes from there to the place nearby
        // that it snaps to. Let go, both parts of the way are on the same spring, so together they are one smooth way.
        let to = ((l.x * k).round(), (l.y * k).round());
        let hand = c.hand.map_or(to, |h| ((h.0 * k).round(), (h.1 * k).round()));
        if c.hand.is_some() && !std::mem::replace(&mut self.in_hand, true) {
            // It may still have been on its way when the hand took it.
            let now = self.moved(c.now);
            self.nums.set(N::Sx, now.0 - hand.0, Way::jump(c.now))?;
            self.nums.set(N::Sy, now.1 - hand.1, Way::jump(c.now))?;
        }
        self.in_hand &= c.hand.is_some();
        let place = if c.held { Way::jump(c.now) } else { spring };
        self.nums.set(N::Dx, hand.0, place)?;
        self.nums.set(N::Dy, hand.1, place)?;
        self.nums.set(N::Sx, to.0 - hand.0, spring)?;
        self.nums.set(N::Sy, to.1 - hand.1, spring)?;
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
        match (d.backdrop, d.clear) {
            (Backdrop::Frost, true) => self.backdrop.SetBrush(&frost::behind(comp, s.body.look.top)?)?,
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
        let at = |n, s| self.nums.at(n, now) + self.nums.at(s, now);
        (at(N::Dx, N::Sx), at(N::Dy, N::Sy))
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

#[cfg(test)]
mod tests {
    use super::super::trial;
    use super::*;
    use reshell_skin::Spring;
    use std::time::Duration;

    /// A widget that has snapped there.
    fn at(x: f32) -> Scene {
        let skin =
            "[panel.p]\nplace='free'\ndrag=true\nwidth=100\nheight=50\ncontent=['t']\n[part.t]\ntext='x'\n";
        trial::scene(skin, |s| _ = s.spots.insert("p".into(), (x, 100.0)))
    }

    #[test]
    fn a_widget_goes_to_where_it_snaps_and_to_its_rest_without_a_jump() {
        trial::with(|c| {
            let mut sheet = Sheet::new(c).unwrap();
            let mut old = at(100.0);
            sheet.update(None, &old, (1200.0, 900.0), &Ctx { first: true, ..*c }).unwrap();
            let start = sheet.moved(c.now).0;
            assert_eq!(start, 150.0);
            let mut now = c.now;
            let mut last = start;
            // The hand goes on by 2 pixels of the skin every 8 ms, and the widget snaps to every 40th.
            let mut hand = 100.0;
            let mut furthest: f32 = 0.0;
            for _ in 0..60 {
                (now, hand) = (now + Duration::from_millis(8), hand + 2.0);
                let held = Ctx {
                    now,
                    held: true,
                    hand: Some((hand, 100.0)),
                    place: Some(Spring::new(50.0, 0.85)),
                    ..*c
                };
                let new = at((hand / 40.0_f32).round() * 40.0);
                sheet.update(Some(&old), &new, (1200.0, 900.0), &held).unwrap();
                old = new;
                let seen = sheet.moved(now).0;
                // The hand does 3 physical pixels in that time.
                assert!((seen - last).abs() < 14.0, "{last} to {seen}");
                furthest = furthest.max((seen - hand * 1.5).abs());
                last = seen;
            }
            assert!(
                furthest > 10.0 && furthest < 45.0,
                "it gives way to the place nearby, and stays with the hand"
            );
            // Let go: from there on it is on its own.
            let rest = Ctx { now, place: Some(Spring::new(24.0, 0.78)), ..*c };
            sheet.update(Some(&old), &old, (1200.0, 900.0), &rest).unwrap();
            assert!((sheet.moved(now).0 - last).abs() < 0.01);
            let goal = old.body.look.x * 1.5;
            for _ in 0..125 {
                now += Duration::from_millis(8);
                let seen = sheet.moved(now).0;
                assert!((seen - last).abs() < 6.0, "{last} to {seen}");
                last = seen;
            }
            assert!((last - goal).abs() < 0.1, "{last} is not {goal}");
        });
    }

    #[test]
    fn a_pinned_one_has_a_pin_while_the_mouse_is_on_it() {
        trial::with(|c| {
            let mut sheet = Sheet::new(c).unwrap();
            let pin = |pin| Scene { pin, ..at(100.0) };
            sheet.update(None, &pin(0.0), (1200.0, 900.0), c).unwrap();
            assert!(sheet.badge.is_none());
            let mut now = c.now;
            for (from, to) in [(0.0, 1.0), (1.0, 1.4), (1.4, 0.0)] {
                sheet.update(Some(&pin(from)), &pin(to), (1200.0, 900.0), &Ctx { now, ..*c }).unwrap();
                now += Duration::from_secs(1);
                assert!((sheet.nums.at(N::Pin, now) - to).abs() < 0.01, "{from} to {to}");
            }
        });
    }

    #[test]
    fn the_line_around_a_chosen_one_comes_and_goes() {
        trial::with(|c| {
            let mut sheet = Sheet::new(c).unwrap();
            let (plain, marked) = (at(100.0), Scene { marked: true, ..at(100.0) });
            sheet.update(None, &plain, (1200.0, 900.0), c).unwrap();
            assert!(sheet.ring.is_none(), "nobody pays for it who chooses nothing");
            sheet.update(Some(&plain), &marked, (1200.0, 900.0), c).unwrap();
            let later = Ctx { now: c.now + Duration::from_secs(1), ..*c };
            assert!(sheet.ring.is_some() && sheet.nums.at(N::Ring, later.now) > 0.99);
            sheet.update(Some(&marked), &plain, (1200.0, 900.0), &later).unwrap();
            assert!(sheet.nums.at(N::Ring, later.now + Duration::from_secs(1)) < 0.01);
        });
    }
}
