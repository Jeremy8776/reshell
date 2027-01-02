//! The grid that panels snap to when the person drags them. It begins a little way in from both ends of the screen, so
//! what stands at the left end and what stands at the right end keep the same distance. The ends and the middle pull
//! harder than the lines between them.

/// From one line of the grid to the next, in pixels of the skin.
pub const STEP: f32 = 16.0;
/// From the end of the screen to the first line. The same as the gap between two bars.
const INSET: f32 = 8.0;
/// So near to an end counts as being there.
pub const END: f32 = 24.0;

/// Where something that begins at `from` and is `long` begins on the grid, on a way of `all`. `middle`: so near to the
/// middle of it counts as being there.
pub fn snap(from: f32, long: f32, all: f32, middle: f32) -> f32 {
    let last = all - INSET - long;
    if last <= INSET {
        // There is no room to choose from.
        return from;
    }
    let centre = (all - long) / 2.0;
    if (from - centre).abs() <= middle {
        return centre;
    }
    let step = |way: f32| if way <= END { 0.0 } else { (way / STEP).round() * STEP };
    let at = if from < centre { INSET + step(from - INSET) } else { last - step(last - from) };
    // The last line before the middle can be one that the middle pulls at.
    if (at - centre).abs() <= middle { centre } else { at.clamp(INSET, last) }
}

/// A line of the grid, to show it to the person.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Line {
    pub at: f32,
    pub weight: Weight,
    /// What snaps to it lies before it, so the line ends here. In the first half that begins here.
    pub ends: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Weight {
    Fine,
    /// Every fourth, and the first one at each end.
    Strong,
    Middle,
}

/// All lines on a way of `all`: one after the other from both ends, and the middle.
pub fn lines(all: f32) -> Vec<Line> {
    let half = all / 2.0;
    let from = |i: usize| INSET + i as f32 * STEP;
    let weight = |i: usize| if i.is_multiple_of(4) { Weight::Strong } else { Weight::Fine };
    // One that is almost at the middle could not be told from it.
    let one = (0..).take_while(|i| from(*i) < half - STEP / 4.0);
    let mut out: Vec<Line> = one.map(|i| Line { at: from(i), weight: weight(i), ends: false }).collect();
    let other: Vec<Line> = out.iter().rev().map(|l| Line { at: all - l.at, ends: true, ..*l }).collect();
    out.push(Line { at: half, weight: Weight::Middle, ends: false });
    out.extend(other);
    out
}

/// So near to a line counts as touching it. Places can be on whole pixels of the screen, and lines need not be.
const TOUCHES: f32 = 0.6;

/// The line that holds something which begins at `from` and is `long`: the middle, or the one at its nearer end.
pub fn touched(from: f32, long: f32, all: f32) -> Option<Line> {
    let (centre, half) = (from + long / 2.0, all / 2.0);
    let far = |l: &Line| match l.weight {
        Weight::Middle => (l.at - centre).abs(),
        // The lines of the other half hold what stands there, by its end.
        _ if l.ends == (centre < half) => f32::MAX,
        _ if l.ends => (l.at - from - long).abs(),
        _ => (l.at - from).abs(),
    };
    let near = lines(all).into_iter().filter(|l| far(l) <= TOUCHES);
    near.min_by_key(|l| l.weight != Weight::Middle)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_snapped_touches_a_line() {
        let all = 1003.0;
        let lines = lines(all);
        assert!(lines.is_sorted_by(|a, b| a.at < b.at));
        for from in 0..900 {
            let at = snap(from as f32, 103.0, all, 16.0);
            let near = |x: f32| lines.iter().any(|l| (l.at - x).abs() < 0.01);
            assert!(near(at) || near(at + 103.0) || near(at + 51.5), "{from}: {at}");
        }
        let count = |w| lines.iter().filter(|l| l.weight == w).count();
        assert_eq!((count(Weight::Middle), count(Weight::Strong)), (1, 16));
        assert_eq!((lines[0].at, lines[lines.len() - 1].at), (8.0, 995.0));
    }

    #[test]
    fn what_snapped_knows_its_line() {
        let all = 1003.0;
        for from in 0..900 {
            let at = snap(from as f32, 103.0, all, 16.0);
            let l = touched(at, 103.0, all).unwrap_or_else(|| panic!("{from}: {at}"));
            let end = match l.weight {
                Weight::Middle => at + 51.5,
                _ if l.ends => at + 103.0,
                _ => at,
            };
            assert!((l.at - end).abs() < 0.01, "{from}: {at} {l:?}");
        }
        assert_eq!(touched(15.0, 103.0, all), None);
    }

    #[test]
    fn a_way_without_room_has_only_a_middle() {
        assert_eq!(lines(10.0).len(), 1);
    }

    #[test]
    fn ends_and_the_middle_pull_harder() {
        let at = |from| snap(from, 100.0, 1000.0, 40.0);
        // The first line, from both sides of it, and also from outside of the screen.
        assert_eq!([at(-50.0), at(0.0), at(30.0)], [8.0; 3]);
        assert_eq!([at(1000.0), at(890.0), at(870.0)], [892.0; 3]);
        assert_eq!([at(415.0), at(450.0), at(489.0)], [450.0; 3]);
        // Between them, line by line, the same way from both ends.
        assert_eq!([at(38.0), at(100.0), at(105.0)], [40.0, 104.0, 104.0]);
        assert_eq!([at(860.0), at(797.0)], [860.0, 796.0]);
    }

    #[test]
    fn what_snapped_stays_there() {
        for from in 0..900 {
            let once = snap(from as f32, 103.0, 1003.0, 16.0);
            assert_eq!(snap(once, 103.0, 1003.0, 16.0), once, "{from}");
        }
    }

    #[test]
    fn what_fills_the_way_stays_as_it_is() {
        assert_eq!(snap(3.0, 990.0, 1000.0, 40.0), 3.0);
        assert_eq!(snap(-20.0, 2000.0, 1000.0, 40.0), -20.0);
    }
}
