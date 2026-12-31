//! What is different between two texts: the longest list of lines that both have in the same order, and what lies between them.
//!
//! It is the way of Eugene W. Myers ("An O(ND) Difference Algorithm and Its Variations", 1986), from both ends towards the
//! middle, so it needs little memory. Written from the paper.
//!
//! Invariants:
//! - What is said to be the same is the same, in the same order. Whoever uses it is right even when more could have been found.
//! - The steps are counted, because two large files with nothing in common would take minutes. Once they are used up, what is
//!   left counts as different.
use std::collections::HashMap;
use std::ops::Range;

/// These lines of the old text became those of the other side.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Edit {
    pub old: Range<usize>,
    pub side: Range<usize>,
}

/// Enough for two skins of 5000 lines that have nothing in common. About a tenth of a second.
const MOST_STEPS: usize = 60_000_000;

/// In order. Between two of them there is always a line that both have.
pub fn edits(old: &[(&str, &str)], side: &[(&str, &str)]) -> Vec<Edit> {
    // Numbers are quicker to compare than lines. The endings do not count.
    let mut numbers: HashMap<&str, usize> = HashMap::new();
    let mut a = vec![];
    let mut b = vec![];
    for (from, to) in [(old, &mut a), (side, &mut b)] {
        for line in from {
            let next = numbers.len();
            to.push(*numbers.entry(line.0).or_insert(next));
        }
    }
    let mut w = Walk { a: &a, b: &b, same: vec![], steps: MOST_STEPS };
    w.go(0..a.len(), 0..b.len());
    let (mut at, mut out) = ((0, 0), vec![]);
    for (x, y) in w.same.into_iter().chain([(a.len(), b.len())]) {
        if at != (x, y) {
            out.push(Edit { old: at.0..x, side: at.1..y });
        }
        at = (x + 1, y + 1);
    }
    out
}

struct Walk<'a> {
    a: &'a [usize],
    b: &'a [usize],
    /// Pairs of lines that are the same, in order.
    same: Vec<(usize, usize)>,
    steps: usize,
}

impl Walk<'_> {
    fn go(&mut self, mut a: Range<usize>, mut b: Range<usize>) {
        while !a.is_empty() && !b.is_empty() && self.a[a.start] == self.b[b.start] {
            self.same.push((a.start, b.start));
            (a.start, b.start) = (a.start + 1, b.start + 1);
        }
        let mut ends = 0;
        while !a.is_empty() && !b.is_empty() && self.a[a.end - 1] == self.b[b.end - 1] {
            (a.end, b.end) = (a.end - 1, b.end - 1);
            ends += 1;
        }
        if !a.is_empty()
            && !b.is_empty()
            && let Some((x, y)) = self.middle(&a, &b)
        {
            self.go(a.start..x, b.start..y);
            self.go(x..a.end, y..b.end);
        }
        self.same.extend((0..ends).map(|i| (a.end + i, b.end + i)));
    }

    /// A point on a shortest way through both. Nothing: the steps are used up.
    ///
    /// `forth[k]` is how far one gets in `a` from the beginning on the diagonal `k = x - y`, `back[k]` the same from the end.
    /// Where the two ways meet is the middle. Both pieces differ in their first and last line, so the point is never a corner,
    /// and each half is smaller than the whole.
    fn middle(&mut self, a: &Range<usize>, b: &Range<usize>) -> Option<(usize, usize)> {
        let (n, m) = (a.len() as isize, b.len() as isize);
        let (delta, most) = (n - m, (n + m + 1) / 2);
        // To make room takes time as well.
        self.steps = self.steps.checked_sub((n + m) as usize)?;
        // Room for the diagonals on both sides, and for a look beside the last one.
        let zero = most + 1;
        let mut forth = vec![0isize; 2 * zero as usize + 1];
        let mut back = forth.clone();
        let at = |k: isize| (zero + k) as usize;
        for d in 0..=most {
            for ahead in [true, false] {
                let (mine, other) = if ahead { (&mut forth, &back) } else { (&mut back, &forth) };
                // Diagonals that lie outside of the square lead nowhere.
                let (low, high) = (-(d - 2 * (d - m).max(0)), d - 2 * (d - n).max(0));
                let mut k = low;
                while k <= high {
                    let down = k == -d || k != d && mine[at(k - 1)] < mine[at(k + 1)];
                    let mut x = if down { mine[at(k + 1)] } else { mine[at(k - 1)] + 1 };
                    let mut y = x - k;
                    let from = x;
                    while x < n && y < m && self.equal(a, b, ahead, x, y) {
                        (x, y) = (x + 1, y + 1);
                    }
                    let steps = (x - from) as usize + 1;
                    if self.steps < steps {
                        self.steps = 0;
                        return None;
                    }
                    self.steps -= steps;
                    mine[at(k)] = x;
                    // The other way counts from the other end, so there this diagonal has another number.
                    let (mirror, reach) = (delta - k, if ahead { d - 1 } else { d });
                    let met = (delta % 2 != 0) == ahead
                        && mirror.abs() <= reach
                        && x + other[at(mirror)] >= n
                        && y >= 0
                        && x <= n
                        && y <= m;
                    if met {
                        let (x, y) = if ahead { (x, y) } else { (n - x, m - y) };
                        // Never the whole again, or it would go on for ever.
                        let corner = (x, y) == (0, 0) || (x, y) == (n, m);
                        return (!corner).then(|| (a.start + x as usize, b.start + y as usize));
                    }
                    k += 2;
                }
            }
        }
        None
    }

    fn equal(&self, a: &Range<usize>, b: &Range<usize>, ahead: bool, x: isize, y: isize) -> bool {
        let (x, y) = (x as usize, y as usize);
        match ahead {
            true => self.a[a.start + x] == self.b[b.start + y],
            false => self.a[a.end - 1 - x] == self.b[b.end - 1 - y],
        }
    }
}
