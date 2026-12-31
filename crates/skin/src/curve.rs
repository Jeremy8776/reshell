//! From the samples of a graph to lines, areas and bars. No drawing here: only places in a box, in the pixels of the skin.
//!
//! - A sample that is missing ends the line, and the next one begins another. Nothing is drawn through a hole.
//! - A smooth line between two samples never leaves the room between their heights, as other curves do. A load of 100 per cent
//!   does not look like 104. It turns only at a sample, and is level there.

/// The next piece of an outline: where it ends, and for a curve what pulls at it on the way.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Step {
    Line((f32, f32)),
    Curve((f32, f32), (f32, f32), (f32, f32)),
}

impl Step {
    pub fn end(&self) -> (f32, f32) {
        match self {
            Step::Line(p) | Step::Curve(_, _, p) => *p,
        }
    }
}

/// One outline without a hole.
#[derive(Clone, Debug, PartialEq)]
pub struct Run {
    pub from: (f32, f32),
    pub steps: Vec<Step>,
}

/// Where the samples of one graph lie.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Plot {
    /// Left, top, width and height.
    pub at: (f32, f32, f32, f32),
    /// As many samples as there is room for.
    pub keep: usize,
    pub least: f32,
    pub most: f32,
    /// New ones come in on the left.
    pub left: bool,
    pub smooth: bool,
}

impl Plot {
    /// How high a value is, from 0 to 1.
    fn share(&self, v: f32) -> f32 {
        let all = self.most - self.least;
        if all <= 0.0 { 0.0 } else { ((v - self.least) / all).clamp(0.0, 1.0) }
    }

    /// The samples without a hole between them, each with its place counted from the newest.
    fn runs(samples: &[Option<f32>]) -> Vec<Vec<(usize, f32)>> {
        let n = samples.len();
        let whole = samples.split(|s| s.is_none());
        let mut at = 0;
        let runs = whole.map(|run| {
            let first = at;
            at += run.len() + 1;
            run.iter().flatten().enumerate().map(|(i, v)| (n - 1 - first - i, *v)).collect::<Vec<_>>()
        });
        runs.filter(|r| !r.is_empty()).collect()
    }

    /// The places of a run, for a line that is this thick.
    fn places(&self, run: &[(usize, f32)], line: f32) -> Vec<(f32, f32)> {
        let (x, y, w, h) = self.at;
        // All of a thick line stays in the box, also at its ends and right at the top.
        let (end, edge) = ((line / 2.0).min(w / 2.0), (line / 2.0).min(h / 2.0));
        let between = (w - 2.0 * end) / (self.keep.max(2) - 1) as f32;
        let one = |(age, v): &(usize, f32)| {
            let far = end + *age as f32 * between;
            (
                if self.left { x + far } else { x + w - far },
                y + edge + (1.0 - self.share(*v)) * (h - 2.0 * edge),
            )
        };
        run.iter().map(one).collect()
    }

    fn along(&self, places: &[(f32, f32)]) -> Vec<Step> {
        if !self.smooth {
            return places.iter().skip(1).map(|p| Step::Line(*p)).collect();
        }
        // In a box without a width all of them stand in one place.
        let slope = |p: &[(f32, f32)]| Some((p[1].1 - p[0].1) / (p[1].0 - p[0].0)).filter(|s| s.is_finite());
        let slopes: Vec<f32> = places.windows(2).map(|p| slope(p).unwrap_or(0.0)).collect();
        // How steep it goes through a sample: less than twice the flatter one of both sides, which is what keeps it inside.
        let through = |i: usize| match (i.checked_sub(1).map(|i| slopes[i]), slopes.get(i).copied()) {
            (Some(a), Some(b)) if a * b > 0.0 => 2.0 * a * b / (a + b),
            (Some(_), Some(_)) => 0.0,
            (a, b) => a.or(b).unwrap_or(0.0),
        };
        let step = |(i, p): (usize, &[(f32, f32)])| {
            let (a, b) = (p[0], p[1]);
            let far = (b.0 - a.0) / 3.0;
            Step::Curve((a.0 + far, a.1 + far * through(i)), (b.0 - far, b.1 - far * through(i + 1)), b)
        };
        places.windows(2).enumerate().map(step).collect()
    }

    pub fn lines(&self, samples: &[Option<f32>], line: f32) -> Vec<Run> {
        let one = |run: Vec<(usize, f32)>| {
            let p = self.places(&run, line);
            // One sample alone is a dot.
            let steps = if p.len() == 1 { vec![Step::Line((p[0].0 - 0.01, p[0].1))] } else { self.along(&p) };
            Run { from: p[0], steps }
        };
        Self::runs(samples).into_iter().map(one).collect()
    }

    /// What is below the lines.
    pub fn areas(&self, samples: &[Option<f32>], line: f32) -> Vec<Run> {
        let floor = self.at.1 + self.at.3;
        let one = |run: Vec<(usize, f32)>| {
            let p = self.places(&run, line);
            let mut steps = vec![Step::Line(p[0])];
            steps.extend(self.along(&p));
            steps.push(Step::Line((p[p.len() - 1].0, floor)));
            Run { from: (p[0].0, floor), steps }
        };
        Self::runs(samples).into_iter().filter(|r| r.len() > 1).map(one).collect()
    }

    /// `which` of `many` values that stand beside each other.
    pub fn bars(&self, samples: &[Option<f32>], which: usize, many: usize) -> Vec<Run> {
        let (x, y, w, h) = self.at;
        let slot = w / self.keep.max(1) as f32;
        // A quarter stays free, as long as that can be seen.
        let room = if slot >= 3.0 { slot * 0.75 } else { slot };
        let wide = room / many.max(1) as f32;
        let one = |(age, v): (usize, f32)| {
            let far = age as f32 * slot;
            let left = if self.left { x + far } else { x + w - far - slot };
            let left = left + (slot - room) / 2.0 + which as f32 * wide;
            // Nothing at all would look like a sample that is missing.
            let top = y + h - (self.share(v) * h).max(1.0_f32.min(h));
            let steps = [(left, top), (left + wide, top), (left + wide, y + h)].map(Step::Line).to_vec();
            Run { from: (left, y + h), steps }
        };
        Self::runs(samples).into_iter().flatten().map(one).collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const PLOT: Plot =
        Plot { at: (0.0, 0.0, 40.0, 10.0), keep: 5, least: 0.0, most: 100.0, left: false, smooth: false };

    fn ends(r: &Run) -> Vec<(f32, f32)> {
        std::iter::once(r.from).chain(r.steps.iter().map(Step::end)).collect()
    }

    #[test]
    fn the_newest_sample_stands_where_new_ones_come_in() {
        let two = [Some(0.0), Some(100.0)];
        assert_eq!(ends(&PLOT.lines(&two, 0.0)[0]), [(30.0, 10.0), (40.0, 0.0)]);
        let left = Plot { left: true, ..PLOT };
        assert_eq!(ends(&left.lines(&two, 0.0)[0]), [(10.0, 10.0), (0.0, 0.0)]);
    }

    #[test]
    fn a_missing_sample_is_a_hole_and_not_a_zero() {
        let runs = PLOT.lines(&[Some(50.0), Some(50.0), None, Some(50.0)], 0.0);
        assert_eq!(runs.len(), 2);
        assert_eq!(ends(&runs[0]), [(10.0, 5.0), (20.0, 5.0)]);
        assert_eq!(runs[1].from, (40.0, 5.0), "one alone is a dot");
        assert!(runs.iter().flat_map(ends).all(|p| p.1 < 10.0));
        assert!(PLOT.lines(&[None, None], 1.0).is_empty() && PLOT.lines(&[], 1.0).is_empty());
        let bars = PLOT.bars(&[Some(0.0), None], 0, 1);
        assert_eq!(bars.len(), 1);
        assert_eq!(ends(&bars[0])[1].1, 9.0, "a zero can be seen");
    }

    #[test]
    fn a_line_stays_in_its_box_however_thick_and_high_it_is() {
        for smooth in [false, true] {
            let plot = Plot { smooth, ..PLOT };
            let runs = plot.lines(&[-50.0, 900.0, 80.0, 75.0, 20.0].map(Some), 4.0);
            assert!(ends(&runs[0]).iter().all(|p| (2.0..=8.0).contains(&p.1)), "{runs:?}");
            let mut from = runs[0].from;
            for s in &runs[0].steps {
                let was = std::mem::replace(&mut from, s.end());
                if let Step::Curve(a, b, c) = s {
                    let (low, high) = (was.1.min(c.1) - 1e-3, was.1.max(c.1) + 1e-3);
                    assert!(
                        [a.1, b.1].iter().all(|y| (low..=high).contains(y)),
                        "it never swings over: {s:?}"
                    );
                }
            }
        }
    }

    #[test]
    fn an_area_stands_on_the_floor() {
        let all = PLOT.areas(&[Some(50.0), Some(100.0), None, Some(1.0)], 0.0);
        assert_eq!(all.len(), 1, "one sample alone has no area");
        assert_eq!(ends(&all[0]), [(10.0, 10.0), (10.0, 5.0), (20.0, 0.0), (20.0, 10.0)]);
    }

    #[test]
    fn bars_of_several_values_stand_beside_each_other() {
        let at = |which| ends(&PLOT.bars(&[Some(100.0)], which, 2)[0]);
        let (a, b) = (at(0), at(1));
        assert_eq!((a[0].0, a[2].0, b[2].0), (33.0, b[0].0, 39.0));
    }

    #[test]
    fn a_scale_without_height_draws_everything_at_the_bottom() {
        let flat = Plot { most: 0.0, ..PLOT };
        assert_eq!(flat.lines(&[Some(0.0), Some(0.0)], 0.0)[0].from.1, 10.0);
    }
}
