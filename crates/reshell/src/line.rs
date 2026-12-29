//! Puts the bars at one edge of a screen beside each other. Numbers only, no windows.
//!
//! - Each bar has a place where it wants to be: the one it was dragged to, else the one its skin says, which for
//!   most is the middle. Those that want the same place share it, with that place in the middle of all of them.
//! - A pinned bar gets exactly its place, after that the bar that was dragged last, and the others make way.
//! - Whoever finds no room any more goes to the next line, further in. The skin that was switched on first
//!   chooses its line first.

/// Between two bars, and between a bar and the end of its edge.
pub const GAP: f32 = 8.0;

/// A bar, or all bars of one skin that nobody has dragged: they keep their places among each other.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Piece {
    pub long: f32,
    /// Where its middle wants to be, along the edge.
    pub wants: f32,
    /// Where its middle was before the grid moved it. The bars stand in the order of these: a wide and a narrow bar that
    /// snap to the same end would change sides by their middles.
    pub order: f32,
    /// It was dragged there. A higher number was dragged later.
    pub turn: Option<u32>,
    /// It stays there, whoever comes.
    pub pinned: bool,
}

/// Which line each piece is in, in the order of `long`. The first line is at the edge.
pub fn lines(long: &[f32], edge: f32) -> Vec<usize> {
    let room = edge - 2.0 * GAP;
    let mut used: Vec<f32> = vec![];
    let mut out = vec![];
    for l in long {
        // Half a pixel comes from rounding.
        let i = used.iter().position(|u| u + GAP + l <= room + 0.5).unwrap_or(used.len());
        match used.get_mut(i) {
            Some(u) => *u += GAP + l,
            None => used.push(*l),
        }
        out.push(i);
    }
    out
}

/// The middle of each piece of one line, so that none lies on another.
pub fn arrange(all: &[Piece], edge: f32) -> Vec<f32> {
    // First those that nobody has dragged, as if they were alone. So a bar can be dropped between two of them
    // that both want the middle.
    let calm: Vec<usize> = (0..all.len()).filter(|i| all[*i].turn.is_none()).collect();
    let weight = |p: &Piece| (p.long + GAP) as f64;
    let calm_at = settle(calm.iter().map(|i| (all[*i], weight(&all[*i]))).collect(), edge);
    let mut now: Vec<Piece> = all.to_vec();
    for (i, at) in calm.iter().zip(calm_at) {
        (now[*i].wants, now[*i].order) = (at, at);
    }
    if calm.len() == all.len() {
        return now.iter().map(|p| p.wants).collect();
    }
    let mut turns: Vec<u32> = all.iter().filter_map(|p| p.turn).collect();
    turns.sort_unstable();
    // Each one dragged later counts for so much more that the others do not move it.
    let strength = |p: &Piece| match p.turn.and_then(|t| turns.iter().position(|u| *u == t)) {
        Some(_) if p.pinned => weight(p) * 1e5f64.powi(turns.len() as i32 + 1),
        Some(rank) => weight(p) * 1e5f64.powi(rank as i32 + 1),
        None => weight(p),
    };
    settle(now.iter().map(|p| (*p, strength(p))).collect(), edge)
}

/// The places nearest to those that are wanted, by the weight of each, from left to right in their `order`.
fn settle(all: Vec<(Piece, f64)>, edge: f32) -> Vec<f32> {
    let mut order: Vec<usize> = (0..all.len()).collect();
    order.sort_by(|a, b| all[*a].0.order.total_cmp(&all[*b].0.order));
    // Take the lengths out: then no one may be left of the one before it, and that is all.
    let mut before = vec![0.0f64; order.len()];
    for i in 1..order.len() {
        let (a, b) = (all[order[i - 1]].0.long, all[order[i]].0.long);
        before[i] = before[i - 1] + ((a + b) / 2.0 + GAP) as f64;
    }
    // Groups that touch: the place they share, their weight, how many.
    let mut groups: Vec<(f64, f64, usize)> = vec![];
    for (i, o) in order.iter().enumerate() {
        let mut g = (all[*o].0.wants as f64 - before[i], all[*o].1, 1);
        while let Some(last) = groups.pop_if(|last| last.0 > g.0) {
            let w = last.1 + g.1;
            g = ((last.0 * last.1 + g.0 * g.1) / w, w, last.2 + g.2);
        }
        groups.push(g);
    }
    let ends = order.first().zip(order.last()).map(|(a, b)| {
        let low = (GAP + all[*a].0.long / 2.0) as f64;
        (low, (edge - GAP - all[*b].0.long / 2.0) as f64 - before[order.len() - 1])
    });
    let shared = groups.iter().flat_map(|g| std::iter::repeat_n(g.0, g.2));
    let mut out = vec![0.0; all.len()];
    for ((i, o), at) in order.iter().enumerate().zip(shared) {
        // One that is longer than the edge stays where its skin has it.
        let at = ends.filter(|e| e.0 <= e.1).map_or(at, |e| at.clamp(e.0, e.1));
        out[*o] = (at + before[i]) as f32;
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn piece(long: f32, wants: f32, turn: Option<u32>) -> Piece {
        Piece { long, wants, order: wants, turn, pinned: false }
    }
    fn at(all: &[Piece]) -> Vec<f32> {
        arrange(all, 1000.0).iter().map(|x| x.round()).collect()
    }

    #[test]
    fn bars_that_want_the_middle_share_it() {
        assert_eq!(at(&[piece(300.0, 500.0, None)]), [500.0]);
        // 300 + 8 + 100 + 8 + 200 = 616, so from 192 to 808.
        let all = [piece(300.0, 500.0, None), piece(100.0, 500.0, None), piece(200.0, 500.0, None)];
        assert_eq!(at(&all), [342.0, 550.0, 708.0]);
        // One at the left end minds nobody.
        assert_eq!(at(&[piece(100.0, 60.0, None), piece(300.0, 500.0, None)]), [60.0, 500.0]);
        assert!(at(&[]).is_empty());
    }

    #[test]
    fn the_one_that_was_dragged_stays_and_others_make_way() {
        let (a, b) = (piece(300.0, 500.0, None), piece(200.0, 500.0, None));
        // Alone the two are at 396 and 654. Between them, and away from them.
        let between = at(&[a, b, piece(100.0, 550.0, Some(1))]);
        assert_eq!(between, [342.0, 708.0, 550.0]);
        assert_eq!(at(&[a, b, piece(100.0, 100.0, Some(1))]), [396.0, 654.0, 100.0]);
        // Dragged past the first one, which then stands on the other side.
        assert_eq!(at(&[a, piece(100.0, 450.0, Some(1))]), [658.0, 450.0]);
        // Of two, the later one.
        assert_eq!(at(&[piece(100.0, 200.0, Some(1)), piece(100.0, 210.0, Some(2))]), [102.0, 210.0]);
        assert_eq!(at(&[piece(100.0, 200.0, Some(2)), piece(100.0, 210.0, Some(1))]), [200.0, 308.0]);
    }

    #[test]
    fn nobody_leaves_the_screen() {
        assert_eq!(at(&[piece(100.0, -50.0, Some(1)), piece(100.0, 0.0, None)]), [58.0, 166.0]);
        assert_eq!(at(&[piece(100.0, 2000.0, Some(1))]), [942.0]);
        assert_eq!(at(&[piece(2000.0, 500.0, None)]), [500.0]);
    }

    #[test]
    fn the_next_line_begins_when_one_is_full() {
        assert_eq!(lines(&[600.0, 300.0, 100.0, 60.0], 1000.0), [0, 0, 1, 0]);
        // One that takes the whole edge has a line of its own, and so has everybody after it.
        assert_eq!(lines(&[984.0, 100.0, 100.0], 1000.0), [0, 1, 1]);
        assert_eq!(lines(&[2000.0, 2000.0], 1000.0), [0, 1]);
        assert_eq!(lines(&[100.0, 984.0, 100.0], 1000.0), [0, 1, 0]);
    }
}
