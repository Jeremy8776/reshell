//! The numbers behind a visual. They live in a property set of the compositor, which moves them on its
//! own, and everything on screen is an expression of them. A copy of each movement is kept here, so the
//! next one starts from the exact place and speed.
use super::Way;
use reshell_skin::flight::Flight;
use reshell_skin::track::{Start, Track};
use smooth_compose::Gfx;
use smooth_compose::glass::{put, single, span};
use smooth_shapes::color::Color;
use std::time::{Duration, Instant};
use windows::UI::Composition::*;
use windows::core::*;

/// Which number. Sizes and places are physical pixels.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(usize)]
pub enum N {
    /// Place in the holder.
    X,
    Y,
    W,
    H,
    /// Moved away from there by a state.
    Dx,
    Dy,
    Scale,
    Turn,
    Opacity,
    Radius,
    /// Size of the text on its way to another size.
    Grow,
    /// Of a ring.
    Value,
    /// Of a panel: from 0 to 1, whether its left or upper end goes on in the next one, and the other end.
    Before = 32,
    After,
    /// Three that only a panel has. How far it is from the hand, because it has snapped to a place nearby.
    Sx,
    Sy,
    /// The line around a panel that is chosen, from 0 to 1.
    Ring,
    /// How large the pin on a pinned one is.
    Pin,
}

/// A colour takes four numbers.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(usize)]
pub enum C {
    Top = 12,
    Bottom = 16,
    Border = 20,
    Ink = 24,
    /// The border at the bottom.
    Under = 28,
}

const COUNT: usize = 38;
/// Those that every visual has. There are many of them, so the others are only put in where they are needed.
const COMMON: usize = 34;
const NAMES: [&HSTRING; COUNT] = [
    h!("x"),
    h!("y"),
    h!("w"),
    h!("h"),
    h!("dx"),
    h!("dy"),
    h!("s"),
    h!("t"),
    h!("o"),
    h!("r"),
    h!("g"),
    h!("v"),
    h!("ta"),
    h!("tr"),
    h!("tg"),
    h!("tb"),
    h!("ba"),
    h!("br"),
    h!("bg"),
    h!("bb"),
    h!("la"),
    h!("lr"),
    h!("lg"),
    h!("lb"),
    h!("ia"),
    h!("ir"),
    h!("ig"),
    h!("ib"),
    h!("ua"),
    h!("ur"),
    h!("ug"),
    h!("ub"),
    h!("j0"),
    h!("j1"),
    h!("sx"),
    h!("sy"),
    h!("rg"),
    h!("pn"),
];

/// Less than this is the same place.
const SAME: f32 = 1e-3;

pub struct Numbers {
    c: Compositor,
    set: CompositionPropertySet,
    pub(super) tracks: Vec<Track>,
    /// Those that an animation has touched. Only another animation surely sets them.
    moved: u64,
    flying: [bool; 2],
}

impl Numbers {
    pub fn new(gfx: &Gfx) -> Result<Numbers> {
        let c = gfx.compositor.clone();
        let set = c.CreatePropertySet()?;
        for n in &NAMES[..COMMON] {
            set.InsertScalar(n, 0.0)?;
        }
        Ok(Numbers { c, set, tracks: vec![Track::new(0.0); COUNT], moved: 0, flying: [false; 2] })
    }

    /// Formulas with one of those that only a panel has can be made from now on.
    pub fn also(&self, all: &[N]) -> Result<()> {
        all.iter().try_for_each(|n| self.set.InsertScalar(NAMES[*n as usize], self.goal(*n)))
    }

    pub fn at(&self, n: N, now: Instant) -> f32 {
        self.tracks[n as usize].at(now).0
    }
    pub fn goal(&self, n: N) -> f32 {
        self.tracks[n as usize].goal()
    }
    /// When the last of them arrives.
    pub fn done(&self, now: Instant) -> Option<Instant> {
        self.tracks.iter().filter_map(|t| t.done(now)).max()
    }

    pub fn set(&mut self, n: N, to: f32, way: Way) -> Result<()> {
        if let (N::Dx | N::Dy, Some(i)) = (n, [N::Dx, N::Dy].iter().position(|m| *m == n))
            && self.flying[i]
        {
            // The skin says where the flight ends, so this is no news. Anything else ends it.
            if (self.goal(n) - to).abs() < 1.0 {
                return Ok(());
            }
            self.flying[i] = false;
        }
        self.go(n as usize, to, way)
    }

    fn go(&mut self, i: usize, to: f32, way: Way) -> Result<()> {
        let t = &mut self.tracks[i];
        if (t.goal() - to).abs() < SAME && (way.spring.is_some() || t.done(way.now).is_none()) {
            return Ok(());
        }
        match t.go(way.now, to, way.spring, way.delay) {
            Start::Jump => {
                self.set.InsertScalar(NAMES[i], to)?;
                if self.moved & 1 << i != 0 {
                    put(&self.set, NAMES[i], to)?;
                }
            }
            Start::Spring { from, speed } => {
                let Some(s) = way.spring else { return Ok(()) };
                let a = self.c.CreateSpringScalarAnimation()?;
                a.SetDampingRatio(s.zeta)?;
                a.SetPeriod(span(s.period()))?;
                a.SetInitialValue(&single(from)?)?;
                a.SetInitialVelocity(speed)?;
                a.SetFinalValue(&single(to)?)?;
                if !way.delay.is_zero() {
                    a.SetDelayTime(span(way.delay))?;
                    a.SetDelayBehavior(AnimationDelayBehavior::SetInitialValueBeforeDelay)?;
                }
                self.set.StartAnimation(NAMES[i], &a)?;
                self.moved |= 1 << i;
            }
        }
        Ok(())
    }

    /// Everything that still moves is where it goes, now.
    pub fn arrive(&mut self, now: Instant) -> Result<()> {
        self.stop();
        for i in 0..COUNT {
            if self.tracks[i].done(now).is_some() {
                self.go(i, self.tracks[i].goal(), Way::jump(now))?;
            }
        }
        Ok(())
    }

    pub fn color(&mut self, c: C, to: Color, way: Way) -> Result<()> {
        // An unseen colour takes on the tone it fades to, or it would pass through black.
        let first = c as usize;
        let unseen = self.tracks[first].at(way.now).0 <= 0.0;
        let tone = if unseen { Way::jump(way.now) } else { way };
        if to.a > 0.0 {
            for (i, v) in [to.r, to.g, to.b].into_iter().enumerate() {
                self.go(first + 1 + i, v * 255.0, tone)?;
            }
        }
        self.go(first, to.a * 255.0, way)
    }

    /// Let go of it: from where it is, along a way that has been worked out.
    pub fn fly(&mut self, n: N, flight: Flight, now: Instant) -> Result<()> {
        let time = flight.time();
        let a = self.c.CreateScalarKeyFrameAnimation()?;
        let even = self.c.CreateLinearEasingFunction()?;
        for (t, x) in flight.frames() {
            let share = if time > 0.0 { (t / time).clamp(0.0, 1.0) } else { 1.0 };
            a.InsertKeyFrameWithEasingFunction(share, x, &even)?;
        }
        a.SetDuration(span(Duration::from_secs_f32(time.max(0.001))))?;
        let i = n as usize;
        self.set.StartAnimation(NAMES[i], &a)?;
        self.moved |= 1 << i;
        self.tracks[i].fly(now, flight);
        self.flying[(n == N::Dy) as usize] = true;
        Ok(())
    }
    /// A hand has caught it: where it is told to be counts again.
    pub fn stop(&mut self) {
        self.flying = [false; 2];
    }
    pub fn land(&mut self, now: Instant) -> Result<()> {
        for (i, n) in [N::Dx, N::Dy].into_iter().enumerate() {
            if self.flying[i] && self.tracks[n as usize].done(now).is_none() {
                self.flying[i] = false;
                self.go(n as usize, self.goal(n).round(), Way::jump(now))?;
            }
        }
        Ok(())
    }
    /// Whether it still flies.
    pub fn flying(&self, now: Instant) -> bool {
        [N::Dx, N::Dy].iter().zip(self.flying).any(|(n, f)| f && self.tracks[*n as usize].done(now).is_some())
    }

    /// Let a property of a visual, a shape or a brush follow a formula in which `p` holds the numbers.
    pub fn tie(&self, to: &impl Interface, property: &HSTRING, formula: &str) -> Result<()> {
        let x = self.c.CreateExpressionAnimationWithExpression(&HSTRING::from(formula))?;
        x.SetReferenceParameter(h!("p"), &self.set)?;
        to.cast::<CompositionObject>()?.StartAnimation(property, &x)
    }
}

/// The formula of a colour.
pub fn tone(c: C) -> String {
    let i = c as usize;
    let [a, r, g, b] = [0, 1, 2, 3].map(|n| format!("Clamp(p.{}, 0, 255)", NAMES[i + n]));
    format!("ColorRgb({a}, {r}, {g}, {b})")
}
