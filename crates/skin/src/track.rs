//! One number on its way: at rest, on a spring, or flying. It mirrors what the compositor runs, so a new
//! goal can start from the exact position and speed on screen.
use crate::flight::Flight;
use smooth_motion::Spring;
use std::time::{Duration, Instant};

#[derive(Clone, Debug)]
pub struct Track {
    to: f32,
    way: Way,
}

#[derive(Clone, Debug)]
enum Way {
    Rest,
    Spring { spring: Spring, from: f32, speed: f32, start: Instant },
    Flight { flight: Flight, start: Instant },
}

/// What the compositor has to be told about a new goal.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Start {
    /// Be there.
    Jump,
    Spring {
        from: f32,
        speed: f32,
    },
}

/// Closer than this share of the way counts as arrived.
const NEAR: f32 = 0.0005;

impl Track {
    pub fn new(at: f32) -> Track {
        Track { to: at, way: Way::Rest }
    }
    pub fn goal(&self) -> f32 {
        self.to
    }
    /// Place and speed.
    pub fn at(&self, now: Instant) -> (f32, f32) {
        let since = |start: &Instant| now.saturating_duration_since(*start).as_secs_f32();
        match &self.way {
            Way::Spring { start, .. } if now < *start => (self.held(), 0.0),
            Way::Spring { spring, from, speed, start } if since(start) < spring.settle(NEAR) => {
                spring.sample(*from, *speed, self.to, since(start))
            }
            Way::Flight { flight, start } if since(start) < flight.time() => flight.at(since(start)),
            _ => (self.to, 0.0),
        }
    }
    fn held(&self) -> f32 {
        match &self.way {
            Way::Spring { from, .. } => *from,
            _ => self.to,
        }
    }
    /// When it will have arrived. `None`: it is there.
    pub fn done(&self, now: Instant) -> Option<Instant> {
        let end = match &self.way {
            Way::Rest => return None,
            Way::Spring { spring, start, .. } => *start + Duration::from_secs_f32(spring.settle(NEAR)),
            Way::Flight { flight, start } => *start + Duration::from_secs_f32(flight.time()),
        };
        Some(end).filter(|e| *e > now)
    }

    /// Head for `to` after a while, from where it is. Without a spring it is there at once.
    pub fn go(&mut self, now: Instant, to: f32, spring: Option<Spring>, delay: Duration) -> Start {
        let (at, speed) = self.at(now);
        self.to = to;
        let Some(spring) =
            spring.filter(|_| at.is_finite() && ((at - to).abs() > 1e-4 || speed.abs() > 1e-3))
        else {
            self.way = Way::Rest;
            return Start::Jump;
        };
        // It stands still while it waits, so it starts from there without speed.
        let speed = if delay.is_zero() { speed } else { 0.0 };
        self.way = Way::Spring { spring, from: at, speed, start: now + delay };
        Start::Spring { from: at, speed }
    }
    pub fn fly(&mut self, now: Instant, flight: Flight) {
        self.to = flight.at(flight.time()).0;
        self.way = Way::Flight { flight, start: now };
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const S: Spring = Spring::new(15.0, 0.6);
    fn ms(n: u64) -> Duration {
        Duration::from_millis(n)
    }

    #[test]
    fn a_new_goal_does_not_jump() {
        let t = Instant::now();
        let mut a = Track::new(0.0);
        assert_eq!(a.go(t, 100.0, Some(S), ms(0)), Start::Spring { from: 0.0, speed: 0.0 });
        let (x, v) = a.at(t + ms(80));
        assert!(x > 10.0 && v > 0.0);
        assert_eq!(a.go(t + ms(80), 0.0, Some(S), ms(0)), Start::Spring { from: x, speed: v });
        assert_eq!(a.at(t + ms(80)), (x, v));
        assert_eq!(a.at(t + ms(9000)), (0.0, 0.0));
        assert!(a.done(t + ms(100)).is_some() && a.done(t + ms(9000)).is_none());
    }

    #[test]
    fn waiting_stands_still() {
        let t = Instant::now();
        let mut a = Track::new(5.0);
        a.go(t, 50.0, Some(S), ms(200));
        assert_eq!(a.at(t + ms(199)), (5.0, 0.0));
        assert!(a.at(t + ms(260)).0 > 5.0);
    }

    #[test]
    fn without_a_spring_or_a_way_it_is_there() {
        let t = Instant::now();
        let mut a = Track::new(f32::NAN);
        assert_eq!(a.go(t, 3.0, Some(S), ms(0)), Start::Jump);
        assert_eq!(a.go(t, 3.0, Some(S), ms(0)), Start::Jump);
        assert_eq!(a.go(t, 9.0, None, ms(0)), Start::Jump);
        assert_eq!(a.at(t), (9.0, 0.0));
    }
}
