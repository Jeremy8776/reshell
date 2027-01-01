//! One part on the screen, with everything in it. It is told what the part was and what it is now, paints
//! what has new content, and sends the rest on its way.
use super::art::{self, Shown};
use super::below::Below;
use super::drive::{C, N, Numbers, tone};
use super::pile::Pile;
use super::{Ctx, Lies, Way};
use reshell_skin::{Art, Look, Motion, Node, Spring};
use smooth_compose::glass::ui_color;
use smooth_shapes::color::Color;
use std::time::Instant;
use windows::UI::Composition::*;
use windows::core::*;
use windows_numerics::Vector2;

/// How things leave when the skin does not say.
const LEAVE: Spring = Spring::new(19.0, 1.0);

/// Point on the screen where a holder begins, in pixels of the skin.
type At = (f32, f32);

pub struct Piece {
    pub(super) key: String,
    root: ContainerVisual,
    /// The box and its border. Made when there is something to see of them.
    boxed: Option<ShapeVisual>,
    /// What is in it is cut off at its edge.
    pub(super) cut: bool,
    /// What Windows lays over it.
    pub(super) lies: Option<Lies>,
    /// Thickness of the border as it is drawn now.
    line: f32,
    art: Option<Shown>,
    /// The shadow and the outline of its text.
    below: Option<Below>,
    pub(super) nums: Numbers,
    pub kids: Kids,
}

/// What is in a holder, from back to front.
pub struct Kids {
    root: ContainerVisual,
    pile: Pile,
    pub(super) all: Vec<Piece>,
    /// No longer in the skin's picture, but still to be seen.
    pub(super) leaving: Vec<(Piece, Instant)>,
    /// Entries of a long list that were scrolled out of sight, with what they showed last, the newest at the end. They become
    /// those that come into sight. A step of the wheel is often less than a row, so one comes when none goes.
    spare: Vec<(Piece, Node)>,
}

impl Kids {
    pub fn new(root: ContainerVisual) -> Kids {
        Kids { root, pile: Pile::default(), all: vec![], leaving: vec![], spare: vec![] }
    }

    /// `old` is what was shown before, or nothing. `at` is where the holder begins, `wait` what it adds to
    /// every delay, `stagger` the time from one child to the next.
    pub fn update(
        &mut self,
        old: &[Node],
        new: &[Node],
        at: At,
        wait: f32,
        stagger: f32,
        c: &Ctx,
    ) -> Result<()> {
        let mut before = std::mem::take(&mut self.all);
        if c.repaint {
            // What they show is as it was before.
            self.spare.clear();
        }
        self.put_aside(&mut before, old, new);
        let mut turn = 0.0;
        for n in new {
            let was = old.iter().find(|o| o.key == n.key);
            let piece = before.iter().position(|p| p.key == n.key).map(|i| before.swap_remove(i));
            let was = was.filter(|_| piece.is_some());
            let mine = wait + turn * stagger;
            if n.part.is_some() && was != Some(n) {
                turn += 1.0;
            }
            let mut piece = match piece {
                Some(p) => p,
                None if n.steady => match self.spare.iter().rposition(|s| s.1.part == n.part) {
                    Some(i) => {
                        let (mut p, mut last) = self.spare.remove(i);
                        let from = last.key.clone();
                        p.take_over(&from, &n.key, c.now)?;
                        rename(&mut last, &from, &n.key);
                        // Somebody scrolls: it is there at once, as a new one would be.
                        p.update(Some(&last), n, at, mine, &Ctx { first: true, ..*c })?;
                        self.all.push(p);
                        continue;
                    }
                    None => Piece::new(n, c)?,
                },
                None => Piece::new(n, c)?,
            };
            if was != Some(n) || c.repaint {
                piece.update(was, n, at, mine, c)?;
            }
            self.all.push(piece);
        }
        // Their pictures take memory, so there are never many more than can be seen.
        let most = if c.repaint { 0 } else { new.iter().filter(|n| n.steady).count() / 2 };
        self.spare.drain(..self.spare.len().saturating_sub(most));
        for mut p in before {
            let last = old.iter().find(|o| o.key == p.key);
            if let Some(done) = p.leave(last, wait, c)?.filter(|_| self.leaving.len() < 200) {
                self.leaving.push((p, done));
            }
        }
        self.pile.lay(&self.root, self.leaving.iter().map(|l| &l.0).chain(&self.all).map(|p| &p.root))
    }

    /// Keep the entries that are scrolled out of sight. To make one anew costs many times as much as to give it other content.
    fn put_aside(&mut self, before: &mut Vec<Piece>, old: &[Node], new: &[Node]) {
        let last = |p: &Piece| old.iter().find(|o| o.key == p.key).filter(|o| o.steady);
        let goes = |p: &mut Piece| last(p).is_some() && !new.iter().any(|n| n.key == p.key);
        let gone = before.extract_if(.., goes);
        self.spare.extend(gone.filter_map(|p| last(&p).cloned().map(|o| (p, o))));
    }

    /// Take away what has left. Gives the time of the next one to go.
    pub fn sweep(&mut self, now: Instant) -> Result<Option<Instant>> {
        let mut next: Option<Instant> = None;
        for (gone, _) in self.leaving.extract_if(.., |l| l.1 <= now) {
            self.pile.remove(&self.root, &gone.root)?;
        }
        for (_, t) in &self.leaving {
            next = Some(next.map_or(*t, |n| n.min(*t)));
        }
        for p in &mut self.all {
            if let Some(t) = p.kids.sweep(now)? {
                next = Some(next.map_or(t, |n| n.min(t)));
            }
        }
        Ok(next)
    }

    /// When everything in here has arrived.
    pub fn done(&self, now: Instant) -> Option<Instant> {
        self.all.iter().flat_map(|p| [p.nums.done(now), p.kids.done(now)]).flatten().max()
    }
}

impl Piece {
    fn new(n: &Node, c: &Ctx) -> Result<Piece> {
        let comp = &c.gfx.compositor;
        let nums = Numbers::new(c.gfx)?;
        let (root, inside) = (comp.CreateContainerVisual()?, comp.CreateContainerVisual()?);
        root.Children()?.InsertAtTop(&inside)?;
        nums.tie(&root, h!("Offset"), "Vector3(p.x + p.dx, p.y + p.dy, 0)")?;
        nums.tie(&root, h!("CenterPoint"), "Vector3(p.w / 2, p.h / 2, 0)")?;
        nums.tie(&root, h!("Scale"), "Vector3(Max(p.s, 0), Max(p.s, 0), 1)")?;
        nums.tie(&root, h!("RotationAngleInDegrees"), "p.t")?;
        nums.tie(&root, h!("Opacity"), "Clamp(p.o, 0, 1)")?;
        Ok(Piece {
            key: n.key.clone(),
            root,
            boxed: None,
            cut: false,
            lies: None,
            line: -1.0,
            art: None,
            below: None,
            nums,
            kids: Kids::new(inside),
        })
    }

    /// It goes on under another name, with everything in it. What still moves or leaves there would go on doing so as part of
    /// something else, so it arrives now.
    fn take_over(&mut self, from: &str, to: &str, now: Instant) -> Result<()> {
        self.key = named(&self.key, from, to);
        self.nums.arrive(now)?;
        let kids = &mut self.kids;
        if !std::mem::take(&mut kids.leaving).is_empty() {
            kids.pile.lay(&kids.root, kids.all.iter().map(|p| &p.root))?;
        }
        kids.all.iter_mut().try_for_each(|p| p.take_over(from, to, now))
    }

    fn update(&mut self, old: Option<&Node>, n: &Node, at: At, wait: f32, c: &Ctx) -> Result<()> {
        // At the start only what the skin wants to come from somewhere does so.
        let still = (c.first || n.steady && old.is_none()) && !(old.is_none() && n.from.is_some());
        let motion = n.from.filter(|_| old.is_none()).map_or(n.motion, |f| f.1);
        let way = if still { Way::jump(c.now) } else { c.way(&motion, wait) };
        let jump = Way::jump(c.now);
        let k = c.scale;
        let abs = (at.0 + n.rect.x, at.1 + n.rect.y);
        // Whole pixels on the screen, not in the holder, or text would get blurred.
        let px = |v: f32| (v * k).round();
        let place = [px(abs.0) - px(at.0), px(abs.1) - px(at.1), px(n.rect.w), px(n.rect.h)];

        if old.is_none() {
            // Where it comes from. Without a word about it things fade in, but not all at the start.
            let from = n.from.map_or(n.look, |f| f.0);
            let unseen = n.resting || (n.from.is_none() && !c.first && !n.steady);
            self.look(&Look { opacity: if unseen { 0.0 } else { from.opacity }, ..from }, n, k, jump)?;
        }
        // A highlight that was away appears in place.
        let back = old.is_some_and(|o| o.resting) && !n.resting;
        let to = if old.is_none() || back { jump } else { way };
        if !n.resting {
            for (i, v) in [N::X, N::Y, N::W, N::H].into_iter().zip(place) {
                self.nums.set(i, v, to)?;
            }
            let look = if back { Look { opacity: self.nums.goal(N::Opacity), ..n.look } } else { n.look };
            self.look(&look, n, k, if back { jump } else { way })?;
        }
        self.nums.set(N::Opacity, n.look.opacity, way.calm())?;

        self.dress(n, k, c)?;
        if n.scroll.is_some() && !self.cut {
            self.nums.tie(&self.kids.root, h!("Size"), "Vector2(Max(p.w, 0), Max(p.h, 0))")?;
            self.kids.root.SetClip(&c.gfx.compositor.CreateInsetClip()?)?;
            self.cut = true;
        }
        self.lies = match n.art {
            Art::Window { app } => Some(Lies::Window(app)),
            Art::Preview { file, .. } => Some(Lies::File(file)),
            _ => None,
        };
        let place = art::show(&mut self.art, old, n, &mut self.nums, way, c)?;
        if place | Below::show(&mut self.below, old, n, &self.nums, way, c)? {
            let all = self.root.Children()?;
            all.RemoveAll()?;
            if let Some(b) = &self.boxed {
                all.InsertAtTop(b)?;
            }
            if let Some(b) = &self.below {
                all.InsertAtTop(&b.visual)?;
            }
            if let Some(a) = &self.art {
                all.InsertAtTop(&a.visual)?;
            }
            all.InsertAtTop(&self.kids.root)?;
        }
        let wait = wait + n.motion.delay;
        // What is in an entry that came by scrolling came the same way.
        let c = &Ctx { first: c.first || n.steady && old.is_none(), ..*c };
        self.kids.update(old.map_or(&[], |o| &o.kids), &n.kids, abs, wait, n.motion.stagger, c)
    }

    fn look(&mut self, l: &Look, n: &Node, k: f32, way: Way) -> Result<()> {
        let calm = way.calm();
        self.nums.set(N::Dx, l.x * k, way)?;
        self.nums.set(N::Dy, l.y * k, way)?;
        self.nums.set(N::Scale, l.scale * n.zoom, way)?;
        self.nums.set(N::Turn, l.rotate, way)?;
        self.nums.set(N::Opacity, l.opacity, calm)?;
        self.nums.set(N::Radius, l.radius * k, calm)?;
        self.below.iter_mut().try_for_each(|b| b.look(l, calm))?;
        let edge = [(C::Border, l.border), (C::Under, l.under)];
        edge.into_iter().try_for_each(|(c, to)| self.nums.color(c, to, calm))?;
        let colours = [(C::Top, l.top), (C::Bottom, l.bottom), (C::Ink, l.ink)];
        colours.into_iter().try_for_each(|(c, to)| self.nums.color(c, to, calm))
    }

    /// Make the box once it has a colour.
    fn dress(&mut self, n: &Node, k: f32, c: &Ctx) -> Result<()> {
        let looks = [Some(&n.look), n.from.as_ref().map(|f| &f.0)].into_iter().flatten();
        let seen = |l: &Look| l.top.a > 0.0 || l.bottom.a > 0.0 || l.border.a > 0.0 || l.under.a > 0.0;
        if self.boxed.is_none() && looks.into_iter().any(seen) {
            let v = rounded(&self.nums, c, false)?;
            self.root.Children()?.InsertAtBottom(&v)?;
            self.boxed = Some(v);
        }
        let wide = n.border_width * k;
        if let Some(v) = self.boxed.as_ref().filter(|_| self.line != wide) {
            border(v, 1, wide, &self.nums)?;
            self.line = wide;
        }
        Ok(())
    }

    /// Set out to where it goes when it leaves. Gives the time when it is gone, or nothing when it is now.
    fn leave(&mut self, last: Option<&Node>, wait: f32, c: &Ctx) -> Result<Option<Instant>> {
        let Some(n) = last.filter(|n| !n.resting && !n.steady && !c.first) else { return Ok(None) };
        let fade = Motion { spring: Some(LEAVE), ..Default::default() };
        let (look, motion) = n.to.unwrap_or((Look { opacity: 0.0, ..n.look }, fade));
        self.look(&look, n, c.scale, c.way(&motion, wait))?;
        Ok(self.nums.done(c.now))
    }
}

fn named(key: &str, from: &str, to: &str) -> String {
    key.strip_prefix(from).map_or_else(|| key.into(), |rest| format!("{to}{rest}"))
}

/// Give it another name, and everything in it.
fn rename(n: &mut Node, from: &str, to: &str) {
    n.key = named(&n.key, from, to);
    n.kids.iter_mut().for_each(|k| rename(k, from, to));
}

/// A box with round corners, two colours from top to bottom, and a line around it. With `sheet` it has its
/// own place, otherwise it starts at the corner of its visual.
pub fn rounded(nums: &Numbers, c: &Ctx, sheet: bool) -> Result<ShapeVisual> {
    let comp = &c.gfx.compositor;
    let v = comp.CreateShapeVisual()?;
    nums.tie(&v, h!("Size"), "Vector2(Max(p.w, 0), Max(p.h, 0))")?;
    if sheet {
        nums.tie(&v, h!("Offset"), "Vector3(p.x, p.y, 0)")?;
    }
    let fill = comp.CreateRoundedRectangleGeometry()?;
    nums.tie(&fill, h!("Size"), "Vector2(Max(p.w, 0), Max(p.h, 0))")?;
    nums.tie(&fill, h!("CornerRadius"), &format!("Vector2({CORNER}, {CORNER})"))?;
    let shape = comp.CreateSpriteShapeWithGeometry(&fill)?;
    shape.SetFillBrush(&gradient(nums, c, [&tone(C::Top), &tone(C::Bottom)])?)?;
    v.Shapes()?.Append(&shape)?;

    let line = comp.CreateSpriteShapeWithGeometry(&comp.CreateRoundedRectangleGeometry()?)?;
    line.SetStrokeBrush(&gradient(nums, c, [&tone(C::Border), &tone(C::Under)])?)?;
    v.Shapes()?.Append(&line)?;
    Ok(v)
}

/// The roundness that fits, however the size swings.
pub const CORNER: &str = "Clamp(p.r, 0, Max(Min(p.w, p.h), 0) / 2)";

/// Give the line around a box its thickness, in physical pixels. `which` is its place among the shapes.
pub fn border(v: &ShapeVisual, which: u32, wide: f32, nums: &Numbers) -> Result<()> {
    let shape: CompositionSpriteShape = v.Shapes()?.GetAt(which)?.cast()?;
    let half = wide / 2.0;
    shape.SetStrokeThickness(wide)?;
    shape.SetOffset(Vector2 { X: half, Y: half })?;
    let geo: CompositionRoundedRectangleGeometry = shape.Geometry()?.cast()?;
    nums.tie(&geo, h!("Size"), &format!("Vector2(Max(p.w - {wide}, 0), Max(p.h - {wide}, 0))"))?;
    let corner = format!("Max({CORNER} - {half}, 0)");
    nums.tie(&geo, h!("CornerRadius"), &format!("Vector2({corner}, {corner})"))
}

fn gradient(nums: &Numbers, c: &Ctx, tones: [&str; 2]) -> Result<CompositionLinearGradientBrush> {
    let comp = &c.gfx.compositor;
    let b = comp.CreateLinearGradientBrush()?;
    b.SetStartPoint(Vector2 { X: 0.0, Y: 0.0 })?;
    b.SetEndPoint(Vector2 { X: 0.0, Y: 1.0 })?;
    for (i, t) in tones.into_iter().enumerate() {
        let s =
            comp.CreateColorGradientStopWithOffsetAndColor(i as f32, ui_color(Color::BLACK.alpha(0.0)))?;
        nums.tie(&s, h!("Color"), t)?;
        b.ColorStops()?.Append(&s)?;
    }
    Ok(b)
}

#[cfg(test)]
mod tests {
    use super::super::trial;
    use super::*;

    /// Rows of a long list, one below the other. What they say is in a part of its own.
    fn rows(ids: std::ops::Range<usize>, scrolled: usize) -> Vec<Node> {
        let text = trial::text("", false);
        let row = |i: usize| {
            let key = format!("p@1/list/row:{i}");
            let mut says = Node { key: format!("{key}/t"), ..text.clone() };
            if let Art::Text(t) = &mut says.art {
                t.lines[0].0 = format!("row {i}");
            }
            let place = reshell_skin::rect(0.0, 20.0 * (i - scrolled) as f32, 100.0, 20.0);
            Node { key, rect: place, art: Art::None, steady: true, kids: vec![says], ..text.clone() }
        };
        ids.map(row).collect()
    }

    #[test]
    fn a_row_that_scrolls_out_of_sight_becomes_the_one_that_comes() {
        trial::with(|c| {
            let root = c.gfx.compositor.CreateContainerVisual().unwrap();
            let mut kids = Kids::new(root.clone());
            let mut show = |old: &[Node], new: &[Node], c: &Ctx| {
                kids.update(old, new, (0.0, 0.0), 0.0, 0.0, c).unwrap();
                let there: Vec<ContainerVisual> =
                    root.Children().unwrap().into_iter().map(|v| v.cast().unwrap()).collect();
                assert!(there.iter().eq(kids.all.iter().map(|p| &p.root)), "what is there is what is shown");
                assert!(kids.all.iter().map(|p| &p.key).eq(new.iter().map(|n| &n.key)));
                for (p, n) in kids.all.iter().zip(new) {
                    assert_eq!(p.kids.all[0].key, n.kids[0].key);
                    assert!(p.kids.done(c.now).is_none(), "what a row says is there at once");
                    assert_eq!(p.kids.all[0].nums.at(N::Opacity, c.now), 1.0);
                }
                let y = kids.all.last().unwrap().nums.at(N::Y, c.now);
                (there, y)
            };
            let (a, b, far) = (rows(0..5, 0), rows(2..7, 2), rows(50..56, 50));
            let (first, _) = show(&[], &a, c);
            let (second, y) = show(&a, &b, c);
            assert_eq!(second[..3], first[2..], "those still in sight are the same");
            assert!(second[3..].iter().all(|v| first[..2].contains(v)), "and the others were used again");
            assert_eq!(y, 80.0 * c.scale, "the new one does not travel from the other end");
            // All of them are others, and there is one more.
            let (third, _) = show(&b, &far, c);
            assert_eq!(third.iter().filter(|v| second.contains(v)).count(), 5);
            // Fewer: the rest is gone at once.
            assert_eq!(show(&far, &a[..2], c).0.len(), 2);
        });
    }

    #[test]
    fn a_row_is_used_again_when_it_left_some_steps_ago() {
        trial::with(|c| {
            let root = c.gfx.compositor.CreateContainerVisual().unwrap();
            let mut kids = Kids::new(root.clone());
            let mut shown: Vec<Node> = vec![];
            let mut made: Vec<ContainerVisual> = vec![];
            let mut step = |ids: std::ops::Range<usize>, c: &Ctx| {
                let new = rows(ids.clone(), ids.start);
                kids.update(&shown, &new, (0.0, 0.0), 0.0, 0.0, c).unwrap();
                shown = new;
                assert_eq!(
                    root.Children().unwrap().Count().unwrap() as usize,
                    ids.len(),
                    "the rest is not to be seen"
                );
                made.extend(
                    kids.all.iter().map(|p| p.root.clone()).filter(|v| !made.contains(v)).collect::<Vec<_>>(),
                );
                (made.len(), kids.spare.len())
            };
            assert_eq!(step(0..5, c), (5, 0));
            // By turns one comes and one goes, never both at once.
            for i in 0..4 {
                assert_eq!(step(i..i + 6, c).0, 6);
                assert_eq!(step(i + 1..i + 6, c), (6, 1));
            }
            assert_eq!(step(4..5, c), (6, 0), "a short list keeps none");
            step(4..10, c);
            assert_eq!(step(4..8, c).1, 2);
            assert_eq!(step(4..8, &Ctx { repaint: true, ..*c }).1, 0, "nor do old pictures come back");
        });
    }

    #[test]
    fn what_still_moves_or_leaves_in_a_row_does_not_go_on_in_the_next_one() {
        trial::with(|c| {
            let root = c.gfx.compositor.CreateContainerVisual().unwrap();
            let mut kids = Kids::new(root);
            let (a, mut lit, b) = (rows(0..2, 0), rows(0..2, 0), rows(2..4, 2));
            // One text fades to another strength, and the other goes away.
            lit[0].kids[0].look.opacity = 0.2;
            lit[1].kids.clear();
            let mut show = |old: &[Node], new: &[Node]| {
                kids.update(old, new, (0.0, 0.0), 0.0, 0.0, c).unwrap();
                let moves = kids.all.iter().filter(|p| p.kids.done(c.now).is_some()).count();
                let leaves = kids.all.iter().filter(|p| !p.kids.leaving.is_empty()).count();
                let there = |p: &Piece| p.kids.root.Children().unwrap().Count().unwrap();
                let roots: Vec<_> = kids.all.iter().map(|p| p.root.clone()).collect();
                (roots, [moves, leaves], kids.all.iter().map(there).collect::<Vec<_>>())
            };
            show(&[], &a);
            let (before, still, _) = show(&a, &lit);
            assert_eq!(still, [1, 1]);
            let (after, still, there) = show(&lit, &b);
            assert!(after.iter().all(|v| before.contains(v)), "both were used again");
            assert_eq!((still, there), ([0, 0], vec![1, 1]));
        });
    }
}
