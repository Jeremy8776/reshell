//! What bars that the person has joined are together, from one moment to the next.
//!
//! - One of them can be larger for a moment, such as while the mouse is on it. The others make way for that long.
//! - They lie on one sheet of glass. The longest of them paints it, and the others show nothing but their parts. If each had glass of its
//!   own, Windows would blur what is behind each of them alone. So one could
//!   see where they meet.
//!
//! Invariant: the window of the one that paints lies below those of the others, or it would cover their parts. Two that still grow
//! together have a sheet each, see `draw/neck.rs`, and so has one whose text could not be read on that of the others.
use crate::app::App;
use crate::blocks::Row;
use crate::bonds::Bar;
use crate::desk::Desk;
use crate::view::View;
use crate::window;
use reshell_skin::{Fused, Glass, Joint, Layer};
use std::collections::BTreeMap;
use windows::Win32::Foundation::HWND;

/// One of several joined bars.
#[derive(Clone, Debug, PartialEq)]
struct Part {
    /// How long it is at rest, and how far it goes over its place before it and after it.
    long: f32,
    over: [f32; 2],
    /// It looks like the others, so it can lie on their glass.
    alike: bool,
    layer: Layer,
    ends: [Joint; 2],
    /// Its glass still grows together with the next one.
    closing: [bool; 2],
    /// How many others lie on its glass right now, before it and after it.
    with: [usize; 2],
}

/// Who paints the glass. `all` are joined, in their order along the edge.
fn share(all: &[Part]) -> Vec<Glass> {
    // A gap that still closes is at the end of a sheet, which can be further on than the bar that paints it.
    let mut gaps = vec![false; all.len()];
    for (i, p) in all.iter().enumerate() {
        if p.closing[0] && i > p.with[0] {
            gaps[i - p.with[0] - 1] = true;
        }
        if p.closing[1] && i + p.with[1] < all.len() {
            gaps[i + p.with[1]] = true;
        }
    }
    let one = |i: usize| {
        let (a, b) = (&all[i - 1], &all[i]);
        let meet = (a.ends[1], b.ends[0]) == (Joint::Joined, Joint::Joined);
        meet && !gaps[i - 1] && a.alike && b.alike && a.layer == b.layer
    };
    let mut out = vec![Glass::Own; all.len()];
    let mut from = 0;
    for to in 1..=all.len() {
        if to < all.len() && one(to) {
            continue;
        }
        let its = &all[from..to];
        if its.len() > 1 {
            // Of two that are as long the first.
            let longest = its.iter().map(|p| p.long).fold(0.0, f32::max);
            let at = its.iter().position(|p| p.long == longest).unwrap_or(0);
            let long = |its: &[Part]| its.iter().map(|p| p.long + p.over[0] + p.over[1]).sum();
            out[from..to].fill(Glass::Elsewhere);
            out[from + at] = Glass::Whole {
                over: [long(&its[..at]), long(&its[at + 1..])],
                with: [at, its.len() - at - 1],
                ends: [its[0].ends[0], its[its.len() - 1].ends[1]],
            };
        }
        from = to;
    }
    out
}

/// Screen and group.
type Group = (isize, u32);

impl App {
    /// Joined bars make way for one of them that is larger now, and share their glass. True: some of them have to be drawn again.
    pub fn follow_merged(&mut self) -> bool {
        if self.skins().all(|d| d.session.joins.is_empty()) {
            return false;
        }
        let mut all: BTreeMap<Group, Vec<(u32, Bar, Part)>> = BTreeMap::new();
        for d in self.skins().filter(|d| d.shown) {
            for r in &d.rows {
                let Some((group, order)) = r.bond else { continue };
                let its = all.entry((r.screen, group)).or_default();
                its.push((order, Bar::new(&d.file, &r.panel), part(d, r)));
            }
        }
        let mut news = false;
        for ((screen, _), mut its) in all {
            its.sort_by_key(|i| i.0);
            let parts: Vec<Part> = its.iter().map(|i| i.2.clone()).collect();
            for (i, glass) in share(&parts).into_iter().enumerate() {
                let before: f32 = parts[..i].iter().map(|p| p.over[1]).sum();
                let after: f32 = parts[i + 1..].iter().map(|p| p.over[0]).sum();
                let push = before - after;
                for d in self.desks_mut().filter(|d| !d.own && its[i].1.is(&d.file, &its[i].1.panel)) {
                    let Some(j) = d.session.joins.get_mut(&(its[i].1.panel.clone(), screen)) else {
                        continue;
                    };
                    let (push, glass) = (push / d.zoom, glass.scaled(1.0 / d.zoom));
                    if (j.push, j.glass) != (push, glass) {
                        *j = Fused { push, glass, ..*j };
                        (d.changed, news) = (true, true);
                    }
                }
            }
        }
        news
    }

    /// The window with the glass goes below those of the bars that lie on it, if something has brought it above one.
    pub fn sort_merged(&self) {
        let mut all: BTreeMap<Group, (Option<HWND>, Vec<HWND>)> = BTreeMap::new();
        for d in self.skins().filter(|d| d.shown) {
            for r in &d.rows {
                let Some((group, _)) = r.bond else { continue };
                let Some(v) = view(d, r) else { continue };
                let its = all.entry((r.screen, group)).or_default();
                // What the skin wants now, not what is on the screen already: the order comes first.
                match d.session.join(&r.panel, r.screen).glass {
                    Glass::Whole { .. } if its.0.is_none() => its.0 = Some(v.picture().0),
                    Glass::Own => {}
                    _ => its.1.push(v.picture().0),
                }
            }
        }
        for (glass, others) in all.into_values() {
            if let Some(glass) = glass {
                window::below(glass, &others);
            }
        }
    }
}

fn view<'a>(d: &'a Desk, r: &Row) -> Option<&'a View> {
    let panels = &d.live.skin().panels;
    d.views.iter().find(|v| v.screen.id == r.screen && panels.get(v.panel).is_some_and(|p| p.name == r.panel))
}

fn part(d: &Desk, r: &Row) -> Part {
    let v = view(d, r);
    // The bars can belong to skins with another zoom, so all of it is in pixels of the screen, as the rows are.
    let join = d.session.join(&r.panel, r.screen).scaled(d.zoom);
    let whole = |v: f32| (v * r.scale).round() / r.scale;
    let now = v.and_then(|v| v.scene.as_ref()).map(|s| s.glass);
    Part {
        long: whole(r.span.1 - r.span.0),
        over: v.and_then(|v| swell(d, r, v)).unwrap_or_default(),
        // In the skin editor it can stand somewhere else.
        alike: join.face.is_some() && !d.session.aside.contains_key(&r.panel),
        layer: d.live.skin().panel(&r.panel).map_or(Layer::Top, |p| d.live.skin().panels[p].layer),
        ends: join.ends,
        closing: v.map(|v| v.closing).unwrap_or_default(),
        with: if let Some(Glass::Whole { with, .. }) = now { with } else { [0; 2] },
    }
}

/// How far a bar goes over its place at rest, before it and after it, on whole pixels of the screen.
fn swell(d: &Desk, r: &Row, v: &View) -> Option<[f32; 2]> {
    let s = v.scene.as_ref().filter(|s| s.open)?;
    let body = s.body.rect.offset(s.by.0, s.by.1).scale(d.zoom);
    let (from, to) = if s.upright { (body.y, body.bottom()) } else { (body.x, body.right()) };
    let by = d.session.stand(&r.panel, r.screen).shift + d.session.join(&r.panel, r.screen).push;
    let by = by * d.zoom;
    let whole = |v: f32| (v * r.scale).round() / r.scale;
    Some([whole(r.span.0 + by - from), whole(to - r.span.1 - by)])
}

#[cfg(test)]
mod tests {
    use super::*;

    const J: Joint = Joint::Joined;
    const F: Joint = Joint::Free;

    fn bar(long: f32, ends: [Joint; 2]) -> Part {
        let (over, closing, with) = ([0.0; 2], [false; 2], [0; 2]);
        Part { long, over, alike: true, layer: Layer::Top, ends, closing, with }
    }
    /// Search, start, dock, tray.
    fn four() -> Vec<Part> {
        vec![bar(52.0, [F, J]), bar(50.0, [J, J]), bar(400.0, [J, J]), bar(48.0, [J, F])]
    }

    #[test]
    fn the_longest_paints_for_all() {
        let whole = Glass::Whole { over: [102.0, 48.0], with: [2, 1], ends: [F, F] };
        assert_eq!(share(&four()), [Glass::Elsewhere, Glass::Elsewhere, whole, Glass::Elsewhere]);
        assert_eq!(share(&[bar(50.0, [F, F])]), [Glass::Own]);
        assert_eq!(share(&[]), []);
    }

    #[test]
    fn the_glass_grows_with_each_of_them() {
        let mut all = four();
        all[1].over = [3.0, 5.0];
        // Its own swelling is in its own size.
        all[2].over = [9.0, 9.0];
        let Glass::Whole { over, .. } = share(&all)[2] else { panic!() };
        assert_eq!(over, [110.0, 48.0]);
    }

    #[test]
    fn one_that_looks_different_cuts_the_glass() {
        let mut all = four();
        all[1].alike = false;
        let whole = Glass::Whole { over: [0.0, 48.0], with: [0, 1], ends: [J, F] };
        assert_eq!(share(&all), [Glass::Own, Glass::Own, whole, Glass::Elsewhere]);
        let mut all = four();
        all[3].layer = Layer::Desktop;
        assert_eq!(share(&all)[3], Glass::Own);
    }

    #[test]
    fn a_gap_that_closes_is_left_to_both() {
        // Two pairs that have just been let go: the first one's glass is painted by its first bar.
        let mut all = four();
        (all[0].with, all[0].closing) = ([0, 1], [false, true]);
        let its = share(&all);
        assert_eq!(its[0], Glass::Whole { over: [0.0, 50.0], with: [0, 1], ends: [F, J] });
        assert_eq!(its[2], Glass::Whole { over: [0.0, 48.0], with: [0, 1], ends: [J, F] });
        // The same said by the other side.
        let mut all = four();
        all[2].closing = [true, false];
        assert_eq!(share(&all), its);
        all[2].closing = [false; 2];
        assert!(matches!(share(&all)[2], Glass::Whole { with: [2, 1], .. }));
    }

    #[test]
    fn the_whole_glass_reaches_out_for_the_next_bar() {
        let near = Joint::Near { gap: 9.0, thick: 52.0 };
        let mut all = four();
        all[3].ends[1] = near;
        assert!(matches!(share(&all)[2], Glass::Whole { ends: [F, e], .. } if e == near));
    }
}
