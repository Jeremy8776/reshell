//! Who stands where when there are several bars at the same edge of a screen. Numbers only, no windows.
//!
//! - Bars stand beside each other, as `line.rs` works out. Only when an edge is full, a bar goes to a second line,
//!   further in. **The skin that was switched on first has the first right to the line at the edge**, as with
//!   everything that skins can fight about.
//! - All bars of one line have the same middle, however thick each of them is. One without a margin stays at the edge:
//!   it is made to touch it.
//! - Bars that the person has joined stand without a gap, and are one block among the others. Its middle stays where it
//!   is when one of them gets longer or shorter, and at an end of the edge that end stays.
//! - A bar in the hand that comes near another one reaches out for it, and so does the other. See [`Meet`].
use crate::line::{self, GAP, Piece};
use crate::takeover::Reserve;
use reshell_skin::{Edge, Face, Fused, Joint, REACH, Rect, Stand, TOUCH, grid, joined, rect};

/// So near to the middle of an edge a bar snaps to it. The place that people look for most.
const MIDDLE: f32 = 40.0;

/// A bar at an edge, in device-independent pixels of its screen: how large the person wants to see its skin is in its numbers.
#[derive(Clone, Debug, PartialEq)]
pub struct Row {
    pub panel: String,
    pub screen: isize,
    pub edge: Edge,
    pub thick: f32,
    pub margin: f32,
    /// Where it begins and ends along the edge, when nobody is in its way.
    pub span: (f32, f32),
    /// How long that edge is.
    pub long: f32,
    /// Physical pixels for each of these.
    pub scale: f32,
    /// Where its middle was dragged to, and when, as a number that counts up.
    pub moved: Option<(f32, u32)>,
    /// Windows are to leave room for it.
    pub reserve: bool,
    /// It stays where it is, whoever comes.
    pub pinned: bool,
    /// The bars it is joined to have the same first number. The second one is its place among them.
    pub bond: Option<(u32, u32)>,
    /// Where the middle of all of those is to be, if that is known. Beyond an end means at that end.
    pub middle: Option<f32>,
    /// The person carries it, or one that it is joined to.
    pub held: bool,
    /// It joins nobody.
    pub alone: bool,
    pub face: Option<Face>,
}

/// The place of a bar among the others.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Spot {
    pub stand: Stand,
    /// 0 for the one at the edge.
    pub line: usize,
    pub join: Fused,
}

/// The bar in the hand and the one it touches. They become one when the hand lets go. Both are given by the number of
/// their skin and their own.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Meet {
    pub held: (usize, usize),
    pub other: (usize, usize),
    /// The one in the hand comes after the other one.
    pub after: bool,
}

#[derive(Debug, Default, PartialEq)]
pub struct Laid {
    /// For each bar of each skin.
    pub spots: Vec<Vec<Spot>>,
    pub meet: Option<Meet>,
}

/// Bars that keep their places among each other: all of one skin at one edge, except those that were dragged, or those
/// that are joined.
struct Block {
    /// Skin and bar, and how far that one goes along the edge from the beginning of the block.
    its: Vec<((usize, usize), f32)>,
    long: f32,
    /// Where its middle wants to be, and when it was dragged there.
    wants: f32,
    turn: Option<u32>,
    pinned: bool,
    held: bool,
    /// Of bars that are joined: how thick they are together, and what they look like.
    joined: Option<(f32, Option<Face>)>,
}

type All<'a> = &'a [&'a [Row]];

fn px(v: f32, scale: f32) -> f32 {
    (v * scale).round()
}

/// The middle of something this long, so that all of it is on an edge of `edge`.
fn within(middle: f32, long: f32, edge: f32) -> f32 {
    let (low, high) = (GAP + long / 2.0, edge - GAP - long / 2.0);
    if low <= high { middle.clamp(low, high) } else { middle }
}

impl Block {
    fn new(skins: All, mut its: Vec<(usize, usize)>) -> Block {
        let row = |i: &(usize, usize)| &skins[i.0][i.1];
        let (pinned, held) = (its.iter().any(|i| row(i).pinned), its.iter().any(|i| row(i).held));
        if its.len() < 2 || row(&its[0]).bond.is_none() {
            let from = its.iter().map(|i| row(i).span.0).fold(f32::MAX, f32::min);
            let to = its.iter().map(|i| row(i).span.1).fold(f32::MIN, f32::max);
            let moved = row(&its[0]).moved;
            return Block {
                its: its.iter().map(|i| (*i, row(i).span.0 - from)).collect(),
                long: to - from,
                wants: moved.map_or((from + to) / 2.0, |m| m.0),
                turn: moved.map(|m| m.1),
                pinned,
                held,
                joined: None,
            };
        }
        its.sort_by_key(|i| (row(i).bond, *i));
        // On whole pixels of the screen, or a line would show where they meet.
        let k = row(&its[0]).scale;
        let mut long = 0.0;
        let mut at = vec![];
        for i in &its {
            at.push((*i, long / k));
            long += px(row(i).span.1 - row(i).span.0, k);
        }
        // The one that was dragged last says where they are, unless one is pinned.
        let last = at.iter().max_by_key(|(i, _)| (row(i).pinned, row(i).moved.map(|m| m.1)));
        let (wants, turn) = last.map_or((0.0, None), |(i, from)| {
            let r = row(i);
            let (own, turn) = r.moved.unwrap_or(((r.span.0 + r.span.1) / 2.0, 0));
            (own - (r.span.1 - r.span.0) / 2.0 - from + long / k / 2.0, Some(turn))
        });
        let long = long / k;
        let wants =
            its.iter().find_map(|i| row(i).middle).map_or(wants, |m| within(m, long, row(&its[0]).long));
        // The thickest gives its looks to those on which its colours can be read. Of two the first.
        let thick = its.iter().map(|i| row(i).thick).fold(0.0, f32::max);
        let face = its.iter().find(|i| row(i).thick == thick).and_then(|i| row(i).face);
        Block { its: at, long, wants, turn, pinned, held, joined: Some((thick, face)) }
    }

    fn thick(&self, r: &Row) -> f32 {
        self.joined.map_or(r.thick, |j| j.0)
    }
    /// How far the middle of this bar is from the edge.
    fn middle(&self, r: &Row) -> f32 {
        r.margin + self.thick(r) / 2.0
    }
    /// The bar at its beginning or at its end.
    fn at_end(&self, skins: All, after: bool) -> (usize, usize) {
        let to = |i: &((usize, usize), f32)| {
            let r = &skins[i.0.0][i.0.1];
            i.1 + r.span.1 - r.span.0
        };
        let first = self.its.iter().min_by(|a, b| a.1.total_cmp(&b.1));
        let last = self.its.iter().max_by(|a, b| to(a).total_cmp(&to(b)));
        if after { last } else { first }.map_or((0, 0), |i| i.0)
    }
}

fn blocks(skins: All, screen: isize, edge: Edge) -> Vec<Block> {
    let mut out: Vec<Vec<(usize, usize)>> = vec![];
    for (s, rows) in skins.iter().enumerate() {
        for (i, r) in rows.iter().enumerate().filter(|(_, r)| (r.screen, r.edge) == (screen, edge)) {
            let with = |its: &&mut Vec<(usize, usize)>| {
                let o = &skins[its[0].0][its[0].1];
                match (o.bond, r.bond) {
                    (Some(a), Some(b)) => a.0 == b.0,
                    (None, None) => r.moved.is_none() && o.moved.is_none() && its[0].0 == s,
                    _ => false,
                }
            };
            match out.iter_mut().find(with) {
                Some(its) => its.push((s, i)),
                None => out.push(vec![(s, i)]),
            }
        }
    }
    out.into_iter().map(|its| Block::new(skins, its)).collect()
}

/// The middle of joined bars for which it is not known yet, by their number and as a share of their edge. Those that
/// stand at an end get 0 or 1, so they stay there when they get shorter. None that are in the hand.
pub fn shared_middles(skins: All, on_grid: bool) -> Vec<(u32, f32)> {
    let mut out: Vec<(u32, f32)> = vec![];
    for r in skins.iter().flat_map(|s| s.iter()) {
        let Some((group, _)) = r.bond.filter(|b| !out.iter().any(|o| o.0 == b.0)) else { continue };
        let its = |b: &Block| b.its.iter().any(|(i, _)| skins[i.0][i.1].bond.is_some_and(|o| o.0 == group));
        let Some(b) = blocks(skins, r.screen, r.edge).into_iter().find(its) else { continue };
        let known = b.its.iter().any(|(i, _)| skins[i.0][i.1].middle.is_some());
        if b.joined.is_none() || b.held || known {
            continue;
        }
        // What the grid pulls to an end is at that end.
        let near = if on_grid { grid::END } else { 0.5 };
        let (before, after) = (b.wants - b.long / 2.0 - GAP, r.long - GAP - b.wants - b.long / 2.0);
        let central = (b.wants - r.long / 2.0).abs() <= if on_grid { MIDDLE } else { 0.5 };
        let share = match () {
            _ if central => b.wants / r.long.max(1.0),
            _ if before <= near => 0.0,
            _ if after <= near => 1.0,
            _ => b.wants / r.long.max(1.0),
        };
        out.push((group, share));
    }
    out
}

/// `skins` are the bars of each skin, in the order in which they were switched on. `on_grid`: those that were dragged
/// snap to the grid.
pub fn lay(skins: All, on_grid: bool) -> Laid {
    let mut out = Laid { spots: skins.iter().map(|r| vec![Spot::default(); r.len()]).collect(), meet: None };
    let mut edges: Vec<(isize, Edge, f32)> = vec![];
    for r in skins.iter().flat_map(|s| s.iter()) {
        if !edges.iter().any(|e| (e.0, e.1) == (r.screen, r.edge)) {
            edges.push((r.screen, r.edge, r.long));
        }
    }
    for (screen, edge, long) in edges {
        let all = blocks(skins, screen, edge);
        if matches!(&all[..], [one] if one.turn.is_none()) {
            // It is alone, so everything is as the skin says.
            continue;
        }
        let lengths: Vec<f32> = all.iter().map(|b| b.long).collect();
        let lines = line::lines(&lengths, long);
        let mut inward = 0.0;
        for n in 0..=lines.iter().copied().max().unwrap_or(0) {
            let its: Vec<&Block> = all.iter().zip(&lines).filter(|(_, l)| **l == n).map(|(b, _)| b).collect();
            inward += line_of(skins, &its, (long, on_grid), (n, inward), &mut out);
        }
    }
    out
}

/// Give the blocks of one line their places. Returns how much of the screen the line takes.
fn line_of(
    skins: All,
    its: &[&Block],
    (long, on_grid): (f32, bool),
    (n, inward): (usize, f32),
    out: &mut Laid,
) -> f32 {
    let arrange = |grid: &dyn Fn(&Block) -> bool| {
        let piece = |b: &&Block| {
            let from = b.wants - b.long / 2.0;
            let snapped = || grid::snap(from, b.long, long, MIDDLE) + b.long / 2.0;
            let wants = if b.turn.is_some() && grid(b) { snapped() } else { b.wants };
            Piece { long: b.long, wants, order: b.wants, turn: b.turn, pinned: b.pinned }
        };
        line::arrange(&its.iter().map(piece).collect::<Vec<_>>(), long)
    };
    // Close to another one the hand decides, not the grid: the two may be about to be joined.
    let mut at = arrange(&|b| on_grid && !b.held);
    let close = |at: &[f32]| near(skins, its, at).into_iter().flatten().next().is_some();
    if on_grid && its.iter().any(|b| b.held) && !close(&at) {
        at = arrange(&|_| true);
    }

    let row = |i: &(usize, usize)| &skins[i.0][i.1];
    let bars = || its.iter().flat_map(|b| b.its.iter().map(move |(i, _)| (*b, row(i))));
    let middle = bars().filter(|(_, r)| r.margin > 0.0).map(|(b, r)| b.middle(r)).fold(0.0, f32::max);
    let further = |b: &Block, r: &Row| if r.margin > 0.0 { middle - b.middle(r) } else { 0.0 };
    let deep = bars().map(|(b, r)| r.margin + b.thick(r) + further(b, r)).fold(0.0, f32::max);

    for (b, at) in its.iter().zip(&at) {
        let from = at - b.long / 2.0;
        for (e, (i, off)) in b.its.iter().enumerate() {
            let r = row(i);
            let shift = match b.joined {
                Some(_) => (px(from, r.scale) + px(*off, r.scale) - px(r.span.0, r.scale)) / r.scale,
                None => from + off - r.span.0,
            };
            let stand = Stand { shift, inward: inward + further(b, r) };
            let mut join = Fused::default();
            if let Some((thick, face)) = b.joined {
                let joint = |is: bool| if is { Joint::Joined } else { Joint::Free };
                join.ends = [joint(e > 0), joint(e + 1 < b.its.len())];
                join.thick = Some(thick);
                join.face = face.filter(|f| r.face.is_some_and(|own| own.suits(f)));
            }
            out.spots[i.0][i.1] = Spot { stand, line: n, join };
        }
    }

    // The nearer one of the two it stands between is the one it is joined to.
    let mut closest = TOUCH;
    for (side, found) in near(skins, its, &at).into_iter().enumerate() {
        let Some((gap, held, other)) = found else { continue };
        let thick = |i: (usize, usize)| out.spots[i.0][i.1].join.thick.unwrap_or(row(&i).thick);
        let joint = Joint::Near { gap, thick: thick(held).min(thick(other)) };
        out.spots[held.0][held.1].join.ends[side] = joint;
        out.spots[other.0][other.1].join.ends[1 - side] = joint;
        if gap <= closest {
            closest = gap;
            out.meet = Some(Meet { held, other, after: side == 0 });
        }
    }
    deep
}

/// A gap, the bar in the hand, and the one that it faces.
type Found = Option<(f32, (usize, usize), (usize, usize))>;

/// Who is in reach of the bar in the hand, before it and after it.
fn near(skins: All, its: &[&Block], at: &[f32]) -> [Found; 2] {
    let Some(h) = its.iter().position(|b| b.held) else { return [None; 2] };
    [false, true].map(|after| {
        let (own, half) = (at[h], its[h].long / 2.0);
        let others = its.iter().zip(at).filter(|(b, x)| !b.held && (**x > own) == after);
        let gap = |(b, x): &(&&Block, &f32)| (**x - own).abs() - half - b.long / 2.0;
        let next = others.min_by(|a, b| gap(a).total_cmp(&gap(b)))?;
        let (mine, other) = (its[h].at_end(skins, after), next.0.at_end(skins, !after));
        let row = |i: (usize, usize)| &skins[i.0][i.1];
        // A bar that touches the edge has another middle than one that floats.
        let fits =
            !row(mine).alone && !row(other).alone && (row(mine).margin > 0.0) == (row(other).margin > 0.0);
        Some((gap(&next).max(0.0), mine, other)).filter(|f| fits && f.0 < REACH)
    })
}

/// The bar in the hand with those that are joined to it, and all others at the same edge. Along the edge, and inward from it.
#[derive(Clone, Debug, PartialEq)]
pub struct InHand {
    pub screen: isize,
    pub edge: Edge,
    pub held: Rect,
    pub others: Vec<Rect>,
}

/// Nothing while it reaches out for another one, because then the hand decides and not the grid.
pub fn in_hand(skins: All, laid: &Laid) -> Option<InHand> {
    let all = || skins.iter().zip(&laid.spots).flat_map(|(rows, s)| rows.iter().zip(s));
    let first = all().find(|(r, _)| r.held)?.0;
    if all().any(|(r, s)| r.held && s.join.ends.iter().any(|e| matches!(e, Joint::Near { .. }))) {
        return None;
    }
    let at = |(r, s): (&Row, &Spot)| {
        let (long, thick) = (r.span.1 - r.span.0, s.join.thick.unwrap_or(r.thick));
        rect(r.span.0 + s.stand.shift, r.margin + s.stand.inward, long, thick)
    };
    let here = |r: &Row| (r.screen, r.edge) == (first.screen, first.edge);
    let held = all().filter(|(r, _)| r.held && here(r)).map(at).reduce(joined)?;
    let others = all().filter(|(r, _)| !r.held && here(r)).map(at).collect();
    Some(InHand { screen: first.screen, edge: first.edge, held, others })
}

/// The room that windows leave: from the edge as far as the bars that ask for it reach.
pub fn rooms(skins: All) -> Vec<Reserve> {
    let laid = lay(skins, false);
    let all = skins.iter().zip(&laid.spots).flat_map(|(rows, s)| rows.iter().zip(s));
    all.filter(|(r, _)| r.reserve)
        .map(|(r, s)| Reserve {
            screen: r.screen,
            edge: r.edge,
            thick: s.join.thick.unwrap_or(r.thick) + s.stand.inward,
            margin: r.margin,
        })
        .collect()
}

/// When a bar of this skin has found no room in the line at its edge: which edge, and the number of its line, for
/// the control panel.
pub fn row_of(skins: All, which: usize) -> Option<(Edge, usize)> {
    let laid = lay(skins, false);
    let all = skins.get(which)?.iter().zip(&laid.spots[which]).map(|(r, s)| (r.edge, s.line));
    all.max_by_key(|m| m.1).filter(|m| m.1 > 0)
}

#[cfg(test)]
#[path = "blocks_tests.rs"]
mod tests;
