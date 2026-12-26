//! A thrown panel: it slows down by friction and comes back from the walls. Left to right and up and down
//! are two flights of their own.
use crate::skin::Throw;

/// Slower than this, in pixels a second, counts as lying still.
const STILL: f32 = 8.0;
/// Bouncing between two walls that are close together has to end some time.
const MOST_WALLS: usize = 60;
/// Faster than any hand, so a slip of the clock cannot send a panel through the walls.
pub const FASTEST: f32 = 12000.0;

/// A stretch without walls.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Leg {
    start: f32,
    from: f32,
    speed: f32,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Flight {
    legs: Vec<Leg>,
    friction: f32,
    end: f32,
    /// Time and speed of each hit.
    pub walls: Vec<(f32, f32)>,
}

impl Flight {
    /// From a place with a speed, between two walls.
    pub fn new(from: f32, speed: f32, (lo, hi): (f32, f32), t: Throw) -> Flight {
        let hi = hi.max(lo);
        let mut leg = Leg { start: 0.0, from: from.clamp(lo, hi), speed: speed.clamp(-FASTEST, FASTEST) };
        let (mut legs, mut walls, mut end) = (vec![], vec![], 0.0);
        while leg.speed.abs() > STILL && walls.len() < MOST_WALLS {
            legs.push(leg);
            let rest = (leg.speed.abs() / STILL).ln() / t.friction;
            end = leg.start + rest;
            let wall = if leg.speed > 0.0 { hi } else { lo };
            // x(t) = from + speed / friction * (1 - e^(-friction t)), solved for the time at the wall.
            let share = (wall - leg.from) * t.friction / leg.speed;
            if share >= 1.0 {
                break;
            }
            let hit = -(1.0 - share).ln() / t.friction;
            if hit >= rest {
                break;
            }
            let speed = leg.speed * (-t.friction * hit).exp();
            walls.push((leg.start + hit, speed.abs()));
            end = leg.start + hit;
            leg = Leg { start: end, from: wall, speed: -speed * t.bounce };
        }
        if legs.is_empty() {
            legs.push(Leg { speed: 0.0, ..leg });
        } else if walls.last().is_some_and(|w| w.0 == end) {
            // It ends at a wall: stay exactly there.
            legs.push(Leg { speed: 0.0, ..leg });
        }
        Flight { legs, friction: t.friction, end, walls }
    }
    /// Seconds until it lies still.
    pub fn time(&self) -> f32 {
        self.end
    }
    /// Place and speed.
    pub fn at(&self, t: f32) -> (f32, f32) {
        let t = t.clamp(0.0, self.end);
        let l = self.legs.iter().rev().find(|l| l.start <= t).unwrap_or(&self.legs[0]);
        let e = (-self.friction * (t - l.start)).exp();
        (l.from + l.speed / self.friction * (1.0 - e), l.speed * e)
    }
    /// Places to go through on straight lines, close enough together to look like the real way.
    pub fn frames(&self) -> Vec<(f32, f32)> {
        let n = ((self.end * 120.0).ceil() as usize).clamp(1, 1500);
        let mut times: Vec<f32> = (0..=n).map(|i| self.end * i as f32 / n as f32).collect();
        times.extend(self.walls.iter().map(|w| w.0));
        times.sort_by(f32::total_cmp);
        times.dedup_by(|a, b| (*a - *b).abs() < 1e-5);
        times.into_iter().map(|t| (t, self.at(t).0)).collect()
    }
}

/// The speed of the hand when it lets go, from the last places with their times in seconds.
pub fn speed(places: &[(f32, f32, f32)]) -> (f32, f32) {
    /// What was longer ago says nothing about the end of the movement.
    const RECENT: f32 = 0.08;
    let Some(last) = places.last() else { return (0.0, 0.0) };
    let first = places.iter().find(|p| last.0 - p.0 <= RECENT).unwrap_or(last);
    let time = last.0 - first.0;
    if time < 0.004 {
        return (0.0, 0.0);
    }
    let one = |d: f32| (d / time).clamp(-FASTEST, FASTEST);
    (one(last.1 - first.1), one(last.2 - first.2))
}

#[cfg(test)]
mod tests {
    use super::*;

    const T: Throw = Throw { friction: 1.6, bounce: 0.7 };

    #[test]
    fn it_slows_down_and_stops() {
        let f = Flight::new(100.0, 800.0, (0.0, 10_000.0), T);
        assert_eq!(f.at(0.0), (100.0, 800.0));
        assert!(f.walls.is_empty());
        let (x, v) = f.at(f.time());
        assert!((x - (100.0 + (800.0 - STILL) / 1.6)).abs() < 0.5 && (v - STILL).abs() < 0.1);
        assert_eq!(f.at(99.0), (x, v));
    }

    #[test]
    fn walls_send_it_back() {
        let f = Flight::new(100.0, 3000.0, (0.0, 500.0), T);
        assert!(f.walls.len() >= 2, "{:?}", f.walls);
        let (t, speed) = f.walls[0];
        assert!((f.at(t).0 - 500.0).abs() < 0.01 && speed < 3000.0);
        assert!((f.at(t).1 + speed * 0.7).abs() < 1.0, "{:?}", f.at(t));
        for i in 0..2000 {
            let x = f.at(f.time() * i as f32 / 2000.0).0;
            assert!((-0.01..=500.01).contains(&x), "{x}");
        }
        let frames = f.frames();
        assert!(frames.windows(2).all(|w| w[0].0 < w[1].0) && frames.len() < 1600);
        assert!(f.walls.iter().all(|w| frames.iter().any(|x| (x.0 - w.0).abs() < 1e-4)));
    }

    #[test]
    fn odd_throws_end() {
        let hard = Throw { friction: 0.2, bounce: 1.0 };
        for (from, speed, walls, t) in [
            (0.0, 0.0, (0.0, 100.0), T),
            (50.0, 1e9, (0.0, 1.0), hard),
            (-50.0, -500.0, (0.0, 100.0), T),
            (5.0, 500.0, (10.0, 0.0), T),
            (100.0, 400.0, (0.0, 100.0), Throw { friction: 1.6, bounce: 0.0 }),
        ] {
            let f = Flight::new(from, speed, walls, t);
            let (x, v) = f.at(f.time());
            assert!(
                x.is_finite() && v.is_finite() && f.time() < 60.0,
                "{from} {speed}: {x} {v} {}",
                f.time()
            );
            assert!(x >= walls.0 - 0.01 && x <= walls.1.max(walls.0) + 0.01);
        }
    }

    #[test]
    fn the_hand_gives_the_speed() {
        assert_eq!(speed(&[]), (0.0, 0.0));
        assert_eq!(speed(&[(0.0, 5.0, 5.0)]), (0.0, 0.0));
        let (x, y) = speed(&[(0.0, 900.0, 0.0), (0.95, 0.0, 0.0), (1.0, 50.0, -10.0)]);
        assert!((x - 1000.0).abs() < 1.0 && (y + 200.0).abs() < 1.0);
    }
}
