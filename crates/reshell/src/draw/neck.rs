//! How bars grow together. Two that come close reach out for each other: each draws its own half of the neck between
//! them, up to the middle of the gap, so the halves of two windows make one shape. Once they are joined the ends where
//! they meet are straight.
//!
//! The neck is a path that has to be made anew for each gap, so it is only there while two come together. At rest the
//! panel is the rounded box of `sheet.rs`, whose round corners are pushed out over the end where it goes on. There the
//! box is cut off. That follows any change of size without us.
use super::drive::{N, Numbers};
use super::piece::CORNER;
use super::{Ctx, Way, figure};
use reshell_skin::track::Track;
use reshell_skin::{Joint, REACH, Scene, TOUCH};
use smooth_compose::Gfx;
use std::rc::Rc;
use std::time::Instant;
use windows::UI::Composition::*;
use windows::core::*;
use windows_numerics::Vector2;

/// How far the outline goes on over the middle of the gap, so that its line is not seen where it is cut off.
const OVER: f32 = 4.0;
/// So many points for a round corner, and for the way into the neck.
const POINTS: usize = 14;

type Point = (f32, f32);

/// What one end reaches out for: the gap, and how thick the two are where they meet.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Arm {
    pub gap: f32,
    pub thick: f32,
}

fn soft(x: f32) -> f32 {
    let x = x.clamp(0.0, 1.0);
    x * x * (3.0 - 2.0 * x)
}

/// The upper half of one end of a panel this `high`: from where its corner begins to the middle of the gap. Along is
/// counted from the end of the panel, outwards. `k`: pixels for each pixel of the skin.
fn half(high: f32, radius: f32, arm: Option<Arm>, k: f32) -> Vec<Point> {
    let r = radius.clamp(0.0, high / 2.0);
    let (lean, touch, gap, thick) = match arm {
        Some(a) => {
            let lean = soft((REACH * k - a.gap) / ((REACH - TOUCH) * k));
            (lean, soft((TOUCH * k - a.gap) / (TOUCH * k)), a.gap, a.thick)
        }
        None => (0.0, 0.0, 0.0, 0.0),
    };
    // The more of a neck there is, the earlier it leaves the round corner.
    let last = std::f32::consts::FRAC_PI_2 * (1.0 - 0.25 * lean - 0.75 * touch);
    let mut out: Vec<Point> = (0..=POINTS)
        .map(|i| last * i as f32 / POINTS as f32)
        .map(|a| (r * a.sin() - r, r - r * a.cos()))
        .collect();
    let from = out[POINTS];
    let to = (gap / 2.0 * lean, (high - thick * touch) / 2.0);
    let far = (to.0 - from.0).hypot(to.1 - from.1);
    let (a, b) = (
        (from.0 + last.cos() * far * 0.45, from.1 + last.sin() * far * 0.45),
        (to.0 - (to.0 - from.0).max(0.0) * 0.6, to.1),
    );
    for i in 1..=POINTS {
        let t = i as f32 / POINTS as f32;
        let u = 1.0 - t;
        let mix = |p: [f32; 4]| {
            u * u * u * p[0] + 3.0 * u * u * t * p[1] + 3.0 * u * t * t * p[2] + t * t * t * p[3]
        };
        out.push((mix([from.0, a.0, b.0, to.0]), mix([from.1, a.1, b.1, to.1])));
    }
    if touch > 0.0 {
        out.push((to.0 + OVER, to.1));
    }
    out
}

/// The outline of a panel of this length and height, with what its two ends reach out for.
fn outline((long, high): Point, radius: f32, arms: [Option<Arm>; 2], k: f32) -> Vec<Point> {
    let [before, after] = arms.map(|a| half(high, radius, a, k));
    let mut out: Vec<Point> = after.iter().map(|p| (long + p.0, p.1)).collect();
    out.extend(after.iter().rev().map(|p| (long + p.0, high - p.1)));
    out.extend(before.iter().map(|p| (-p.0, high - p.1)));
    out.extend(before.iter().rev().map(|p| (-p.0, p.1)));
    out
}

/// The path that takes the place of the box for as long as two bars come together.
struct Path {
    face: ShapeVisual,
    fill: CompositionPathGeometry,
    line: CompositionPathGeometry,
    line_shape: CompositionSpriteShape,
    /// Of what shines through from behind.
    clip: CompositionPathGeometry,
    clipped: CompositionGeometricClip,
}

pub struct Neck {
    gfx: Rc<Gfx>,
    path: Path,
    ends: [Joint; 2],
    /// How wide each gap still is, in physical pixels, on its way to nothing once the two are joined.
    gaps: [Track; 2],
    thick: [f32; 2],
    upright: bool,
    scale: f32,
    border: f32,
    /// The path is shown, and not the box.
    pub on: bool,
}

impl Neck {
    /// `fill` and `line` are the brushes of the box.
    pub fn new(c: &Ctx, fill: &CompositionBrush, line: &CompositionBrush) -> Result<Neck> {
        let comp = &c.gfx.compositor;
        let face = comp.CreateShapeVisual()?;
        let [fills, lines, clip] =
            [comp.CreatePathGeometry()?, comp.CreatePathGeometry()?, comp.CreatePathGeometry()?];
        let shape = comp.CreateSpriteShapeWithGeometry(&fills)?;
        shape.SetFillBrush(fill)?;
        let line_shape = comp.CreateSpriteShapeWithGeometry(&lines)?;
        line_shape.SetStrokeBrush(line)?;
        face.Shapes()?.Append(&shape)?;
        face.Shapes()?.Append(&line_shape)?;
        face.SetIsVisible(false)?;
        let clipped = comp.CreateGeometricClipWithGeometry(&clip)?;
        Ok(Neck {
            gfx: c.gfx.clone(),
            path: Path { face, fill: fills, line: lines, line_shape, clip, clipped },
            ends: Default::default(),
            gaps: [Track::new(0.0), Track::new(0.0)],
            thick: [0.0; 2],
            upright: false,
            scale: 1.0,
            border: 0.0,
            on: false,
        })
    }

    pub fn face(&self) -> &ShapeVisual {
        &self.path.face
    }
    pub fn clip(&self) -> &CompositionGeometricClip {
        &self.path.clipped
    }

    /// Head for the ends of this scene. True: from the path to the box, or back.
    /// `glass`: how the ends of the box get straight or round.
    pub fn follow(
        &mut self,
        s: &Scene,
        nums: &mut Numbers,
        (way, glass): (Way, Way),
        c: &Ctx,
    ) -> Result<bool> {
        let before = self.on;
        (self.upright, self.scale, self.border) = (s.upright, c.scale, s.body.border_width * c.scale);
        for i in 0..2 {
            let (old, new) = (self.ends[i], s.ends[i]);
            match (old, new) {
                (_, Joint::Near { gap, thick }) => {
                    self.gaps[i] = Track::new(gap * c.scale);
                    self.thick[i] = thick * c.scale;
                }
                // The hand has let go: what is left of the gap closes as the two bars do.
                (Joint::Near { .. }, Joint::Joined) => {
                    self.gaps[i].go(way.now, 0.0, way.spring, way.delay);
                }
                _ => {}
            }
        }
        self.ends = s.ends;
        self.on = self.wanted(c.now);
        for (i, n) in [N::Before, N::After].into_iter().enumerate() {
            let straight = if s.ends[i] == Joint::Joined { 1.0 } else { 0.0 };
            // Under the path nobody sees the box, so it is ready when it comes back.
            nums.set(n, straight, if self.on || before { Way::jump(c.now) } else { glass.calm() })?;
        }
        if self.on {
            self.draw(nums, c.now)?;
        }
        Ok(before != self.on)
    }

    /// The ends between which and the next bar there still is a gap.
    pub fn closing(&self, now: Instant) -> [bool; 2] {
        [0, 1].map(|i| match self.ends[i] {
            Joint::Free => false,
            Joint::Near { .. } => true,
            Joint::Joined => self.gaps[i].done(now).is_some(),
        })
    }
    fn wanted(&self, now: Instant) -> bool {
        self.closing(now) != [false; 2]
    }

    /// The two have moved closer. True: they are together, and the box takes over.
    pub fn tick(&mut self, nums: &Numbers, now: Instant) -> Result<bool> {
        if !self.on {
            return Ok(false);
        }
        self.on = self.wanted(now);
        if self.on {
            self.draw(nums, now)?;
        }
        Ok(!self.on)
    }
    /// Something of it moves by itself.
    pub fn moving(&self, now: Instant) -> bool {
        self.on && self.gaps.iter().any(|g| g.done(now).is_some())
    }

    fn draw(&self, nums: &Numbers, now: Instant) -> Result<()> {
        let at = |n| nums.at(n, now).max(0.0);
        let turn = |(a, b): Point| if self.upright { (b, a) } else { (a, b) };
        let (long, high) = turn((at(N::W), at(N::H)));
        let arm = |i: usize| match self.ends[i] {
            Joint::Free => None,
            Joint::Near { .. } => Some(Arm { gap: self.gaps[i].at(now).0.max(0.0), thick: self.thick[i] }),
            // A bar that grows to the thickness of the other one is as thick as that already where they meet.
            Joint::Joined => {
                let gap = self.gaps[i].at(now).0.max(0.0);
                Some(Arm {
                    gap,
                    thick: if gap > 0.0 {
                        self.thick[i].max(high * soft(1.0 - gap / (TOUCH * self.scale)))
                    } else {
                        high
                    },
                })
            }
        };
        let arms = [arm(0), arm(1)];
        // Whole pixels, or the two halves would lie over each other where they meet.
        let reach = arms.map(|a| a.map_or(0.0, |a| (a.gap / 2.0).ceil()));
        let points = |inset: f32| {
            let arms = arms.map(|a| {
                a.map(|a| Arm { gap: a.gap + inset * 2.0, thick: (a.thick - inset * 2.0).max(0.0) })
            });
            let size = ((long - inset * 2.0).max(0.0), (high - inset * 2.0).max(0.0));
            let all = outline(size, nums.at(N::Radius, now) - inset, arms, self.scale);
            let place = |p: Point| turn((p.0 + inset + reach[0], p.1 + inset));
            all.into_iter().map(place).collect::<Vec<_>>()
        };
        let path = |inset: f32| figure::path(&self.gfx.factory, &points(inset), true);
        let whole = path(0.0)?;
        self.path.fill.SetPath(&whole)?;
        self.path.clip.SetPath(&whole)?;
        self.path.line.SetPath(&path(self.border / 2.0)?)?;
        self.path.line_shape.SetStrokeThickness(self.border)?;
        let (w, h) = turn((long + reach[0] + reach[1], high));
        self.path.face.SetSize(Vector2 { X: w, Y: h })?;
        let (x, y) = turn((reach[0], 0.0));
        nums.tie(&self.path.face, h!("Offset"), &format!("Vector3(p.x - {x}, p.y - {y}, 0)"))
    }

    /// Lay this over the path, such as what shines through from behind.
    pub fn cover(&self, v: &SpriteVisual) -> Result<()> {
        v.SetClip(self.clip())?;
        let x = self.gfx.compositor.CreateExpressionAnimationWithExpression(h!("f.Offset"))?;
        x.SetReferenceParameter(h!("f"), &self.path.face)?;
        v.StartAnimation(h!("Offset"), &x)?;
        let x = self.gfx.compositor.CreateExpressionAnimationWithExpression(h!("f.Size"))?;
        x.SetReferenceParameter(h!("f"), &self.path.face)?;
        v.StartAnimation(h!("Size"), &x)
    }
}

/// The formulas for the place and the size of a box whose round corners are pushed out over the ends where the panel
/// goes on. `inset`: how much smaller it is on every side. `corner`: how far they are pushed.
fn pushed(upright: bool, inset: f32, corner: &str) -> (String, String) {
    let less = inset * 2.0;
    let long = |side: &str| format!("Max(p.{side} - {less} + (p.{F0} + p.{F1}) * ({corner}), 0)");
    let high = |side: &str| format!("Max(p.{side} - {less}, 0)");
    let from = format!("{inset} - p.{F0} * ({corner})");
    if upright {
        (format!("Vector2({inset}, {from})"), format!("Vector2({}, {})", high("w"), long("h")))
    } else {
        (format!("Vector2({from}, {inset})"), format!("Vector2({}, {})", long("w"), high("h")))
    }
}
const F0: &str = "j0";
const F1: &str = "j1";

/// Let this box go on at the ends where the panel is joined. `border`: the thickness of its line, or 0 when it is filled.
/// `at`: a formula that its place starts from.
pub fn go_on(
    geo: &CompositionRoundedRectangleGeometry,
    at: &str,
    upright: bool,
    border: f32,
    nums: &Numbers,
) -> Result<()> {
    // The line at that end has to be outside of the panel as well.
    let (offset, size) = pushed(upright, border / 2.0, &format!("{CORNER} + {}", border + 1.0));
    nums.tie(geo, h!("Offset"), &format!("{at} + {offset}"))?;
    nums.tie(geo, h!("Size"), &size)
}

/// The shadow goes on as well, and is cut off where the next panel begins. `reach`: how far it goes around the panel,
/// `down`: how far it is moved down.
pub fn shade(
    shadow: &SpriteVisual,
    gfx: &Gfx,
    upright: bool,
    (reach, down): Point,
    nums: &Numbers,
) -> Result<()> {
    let (more, far) = (reach * 2.0, reach * 3.0);
    let (long, high) = (format!("(p.{F0} + p.{F1}) * {more} + {more}"), more.to_string());
    let (w, h) = if upright { (&high, &long) } else { (&long, &high) };
    nums.tie(shadow, h!("Size"), &format!("Vector2(Max(p.w, 0) + {w}, Max(p.h, 0) + {h})"))?;
    let (x, y) = (format!("p.x - {reach}"), format!("p.y - {reach} + {down}"));
    let from = format!(" - p.{F0} * {more}");
    let place =
        if upright { format!("Vector3({x}, {y}{from}, 0)") } else { format!("Vector3({x}{from}, {y}, 0)") };
    nums.tie(shadow, h!("Offset"), &place)?;
    let clip = gfx.compositor.CreateInsetClip()?;
    // The shadow lies a little lower, and is cut off where the panel ends.
    let (a, b) = if upright {
        (format!("({far} - {down})"), format!("({far} + {down})"))
    } else {
        (far.to_string(), far.to_string())
    };
    let sides =
        if upright { [h!("TopInset"), h!("BottomInset")] } else { [h!("LeftInset"), h!("RightInset")] };
    nums.tie(&clip, sides[0], &format!("p.{F0} * {a}"))?;
    nums.tie(&clip, sides[1], &format!("p.{F1} * {b}"))?;
    shadow.SetClip(&clip)
}

#[cfg(test)]
mod tests {
    use super::*;

    const SIZE: Point = (200.0, 44.0);
    fn arm(gap: f32) -> Option<Arm> {
        Some(Arm { gap, thick: 44.0 })
    }
    /// How thick the outline is at this place along it.
    fn thick(all: &[Point], along: f32) -> f32 {
        let mut cuts: Vec<f32> = vec![];
        for (a, b) in all.iter().zip(all.iter().cycle().skip(1)) {
            if (a.0 <= along) != (b.0 <= along) {
                cuts.push(a.1 + (b.1 - a.1) * (along - a.0) / (b.0 - a.0));
            }
        }
        cuts.iter().copied().fold(f32::MIN, f32::max) - cuts.iter().copied().fold(f32::MAX, f32::min)
    }

    #[test]
    fn out_of_reach_it_is_the_round_box() {
        for arms in [[None, None], [None, arm(REACH)]] {
            let all = outline(SIZE, 22.0, arms, 1.0);
            for p in &all {
                let middle = p.0.clamp(22.0, 178.0);
                let far = (p.0 - middle).hypot(p.1 - 22.0);
                assert!(far < 22.01 && far > 21.9 || (p.1 - 22.0).abs() < 22.01 && middle == p.0, "{p:?}");
            }
        }
    }

    #[test]
    fn the_neck_gets_thicker_as_the_gap_closes() {
        let at_middle =
            |gap: f32| thick(&outline(SIZE, 22.0, [None, arm(gap)], 1.0), 200.0 + gap / 2.0 - 0.01);
        let all = [20.0, 14.0, 8.0, 3.0, 1.0].map(at_middle);
        assert!(all.is_sorted() && all[0] < 3.0 && all[4] > 43.0, "{all:?}");
        // They reach out before they touch.
        let tip = |gap| outline(SIZE, 22.0, [None, arm(gap)], 1.0).iter().map(|p| p.0).fold(0.0, f32::max);
        assert!(tip(28.0) > 201.0 && tip(28.0) < 214.0);
    }

    #[test]
    fn both_halves_fit_together() {
        for gap in [2.0, 9.0, 17.0] {
            let one = outline(SIZE, 22.0, [None, arm(gap)], 1.0);
            // The other one is lower on the screen edge, longer, and less round.
            let two = outline((90.0, 44.0), 12.0, [arm(gap), None], 1.0);
            let (a, b) = (thick(&one, 200.0 + gap / 2.0), thick(&two, -gap / 2.0));
            assert!((a - b).abs() < 0.01, "{gap}: {a} {b}");
        }
    }

    #[test]
    fn joined_it_ends_straight() {
        let all = outline(SIZE, 22.0, [arm(0.0), None], 1.0);
        assert!((thick(&all, 0.01) - 44.0).abs() < 0.01);
        let (at, size) = pushed(false, 0.0, "9");
        assert_eq!(at, "Vector2(0 - p.j0 * (9), 0)");
        assert_eq!(size, "Vector2(Max(p.w - 0 + (p.j0 + p.j1) * (9), 0), Max(p.h - 0, 0))");
    }
}
