//! Who stands where when there are several bars at the same edge of a screen, and how much room windows leave them.
//! Bars stand beside each other, as `line.rs` works out, and the person can drag each of them. Only when an edge is
//! full, a bar goes to a second line, further in. **The skin that was switched on first has the first right to the
//! line at the edge**, as with everything that skins can fight about.
//!
//! What counts is the size at rest, and only panels that are open from the start: a panel that comes up at an
//! edge for a moment pushes nobody away.
use crate::app::App;
use crate::line::{self, Piece};
use crate::paint::Fonts;
use crate::takeover::Reserve;
use reshell_skin::{Area, Edge, Stage, Stand, World};
use windows::core::Result;

/// A bar at an edge, in pixels of the skin.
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
    /// Where its middle was dragged to, and when, as a number that counts up.
    pub moved: Option<(f32, u32)>,
    /// Windows are to leave room for it when the taskbar is hidden.
    pub reserve: bool,
}

/// The place of a bar among the others.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Spot {
    pub stand: Stand,
    /// 0 for the one at the edge.
    pub line: usize,
}

/// Bars that keep their places among each other: all of one skin at one edge, except those that were dragged.
struct Block {
    /// Skin and bar.
    its: Vec<(usize, usize)>,
    span: (f32, f32),
    deep: f32,
    moved: Option<(f32, u32)>,
}

fn blocks(skins: &[&[Row]], screen: isize, edge: Edge) -> Vec<Block> {
    let mut out: Vec<Block> = vec![];
    for (s, rows) in skins.iter().enumerate() {
        for (i, r) in rows.iter().enumerate().filter(|(_, r)| (r.screen, r.edge) == (screen, edge)) {
            let deep = r.margin + r.thick;
            let own = |b: &&mut Block| r.moved.is_none() && b.moved.is_none() && b.its[0].0 == s;
            match out.iter_mut().find(own) {
                Some(b) => {
                    b.its.push((s, i));
                    b.span = (b.span.0.min(r.span.0), b.span.1.max(r.span.1));
                    b.deep = b.deep.max(deep);
                }
                None => out.push(Block { its: vec![(s, i)], span: r.span, deep, moved: r.moved }),
            }
        }
    }
    out
}

/// `skins` are the bars of each skin, in the order in which they were switched on. For each bar: its place.
pub fn spots(skins: &[&[Row]]) -> Vec<Vec<Spot>> {
    let mut out: Vec<Vec<Spot>> = skins.iter().map(|rows| vec![Spot::default(); rows.len()]).collect();
    let mut edges: Vec<(isize, Edge, f32)> = vec![];
    for r in skins.iter().flat_map(|s| s.iter()) {
        if !edges.iter().any(|e| (e.0, e.1) == (r.screen, r.edge)) {
            edges.push((r.screen, r.edge, r.long));
        }
    }
    for (screen, edge, long) in edges {
        let all = blocks(skins, screen, edge);
        if matches!(&all[..], [one] if one.moved.is_none()) {
            // It is alone, so everything is as the skin says.
            continue;
        }
        let lengths: Vec<f32> = all.iter().map(|b| b.span.1 - b.span.0).collect();
        let lines = line::lines(&lengths, long);
        let mut inward = 0.0;
        for n in 0..=lines.iter().copied().max().unwrap_or(0) {
            let its: Vec<usize> = (0..all.len()).filter(|i| lines[*i] == n).collect();
            let middle = |b: &Block| (b.span.0 + b.span.1) / 2.0;
            let piece = |i: &usize| Piece {
                long: lengths[*i],
                wants: all[*i].moved.map_or(middle(&all[*i]), |m| m.0),
                turn: all[*i].moved.map(|m| m.1),
            };
            let at = line::arrange(&its.iter().map(piece).collect::<Vec<_>>(), long);
            for (i, at) in its.iter().zip(at) {
                for (s, r) in &all[*i].its {
                    let stand = Stand { shift: at - middle(&all[*i]), inward };
                    out[*s][*r] = Spot { stand, line: n };
                }
            }
            inward += its.iter().map(|i| all[*i].deep).fold(0.0, f32::max);
        }
    }
    out
}

/// The room that windows leave: from the edge as far as the bars that ask for it reach.
pub fn rooms(skins: &[&[Row]]) -> Vec<Reserve> {
    let spots = spots(skins);
    let all = skins.iter().zip(&spots).flat_map(|(rows, s)| rows.iter().zip(s));
    all.filter(|(r, _)| r.reserve)
        .map(|(r, s)| Reserve {
            screen: r.screen,
            edge: r.edge,
            thick: r.thick + s.stand.inward,
            margin: r.margin,
        })
        .collect()
}

/// When a bar of this skin has found no room in the line at its edge: which edge, and the number of its line, for
/// the control panel.
pub fn row_of(skins: &[&[Row]], which: usize) -> Option<(Edge, usize)> {
    let spots = spots(skins);
    let all = skins.get(which)?.iter().zip(&spots[which]).map(|(r, s)| (r.edge, s.line));
    all.max_by_key(|m| m.1).filter(|m| m.1 > 0)
}

impl App {
    /// The bars of the skins that are there, in the order in which these were switched on.
    pub fn rows(&self) -> Vec<&[Row]> {
        let shown = self.seats().into_iter().filter_map(|s| self.desk_at(s)).filter(|d| d.shown);
        shown.map(|d| &d.rows[..]).collect()
    }

    /// Measure the bars that may have another size now. A skin that is alone has every edge to itself, so without
    /// need nothing is measured. True: some panel has to be drawn again.
    pub fn follow_edges(&mut self) -> Result<bool> {
        let hides = self.takeover.on();
        let reserve = |d: &crate::desk::Desk| d.shown && d.live.skin().panels.iter().any(|p| p.reserve);
        let crowd = self.skins().filter(|d| d.shown).count() > 1;
        let by_hand = |s: &reshell_skin::Session| !s.stands.is_empty() || !s.moved.is_empty();
        let left = !self.reserved.is_empty() || self.skins().any(|d| by_hand(&d.session));
        if !crowd && !left && !(hides && self.skins().any(reserve)) {
            self.desks_mut().filter(|d| d.changed).for_each(|d| d.measured = false);
            return Ok(false);
        }
        self.measure_all()?;
        let mut spots = spots(&self.rows()).into_iter();
        let mut moved = false;
        for s in self.seats() {
            self.at(s, |a| {
                let its = if a.desk.shown { spots.next().unwrap_or_default() } else { vec![] };
                let its = a.desk.rows.iter().zip(its).filter(|(_, s)| s.stand != Stand::default());
                let now = its.map(|(r, s)| ((r.panel.clone(), r.screen), s.stand)).collect();
                if a.desk.session.stands != now {
                    a.desk.session.stands = now;
                    (a.desk.changed, moved) = (true, true);
                }
                Ok(())
            })?;
        }
        // Not while a bar is in the hand: windows would jump about, and the screens change under it.
        if hides && !self.carries_bar() && rooms(&self.rows()) != self.reserved {
            self.look_at_screens()?;
            moved = true;
        }
        if moved {
            // Where it stands is on its page.
            self.news_for_panel = true;
        }
        Ok(moved)
    }

    pub fn measure_all(&mut self) -> Result<()> {
        self.at_skins(|a| {
            if a.desk.shown && (a.desk.changed || !a.desk.measured) {
                a.measure();
            }
            Ok(())
        })
    }

    /// The bars of the desk at hand, in the size they have at rest.
    fn measure(&mut self) {
        self.use_font(&self.desk.live.skin().font.clone());
        let skin = self.desk.live.skin();
        let session = self.desk.session.at_rest();
        let world = World {
            data: &self.data,
            apps: &self.buttons,
            programs: &self.programs.list,
            tray: &self.tray_icons.list,
            active: None,
        };
        let fonts = Fonts(&self.gfx);
        let stage = Stage { skin, session: &session, world: &world, m: &fonts };
        let mut out = vec![];
        for (p, id) in self.places() {
            let def = &skin.panels[p];
            let Some(edge) = self
                .desk
                .session
                .edge(skin, p)
                .filter(|_| (def.open || def.reserve) && session.is_open(skin, p))
            else {
                continue;
            };
            let Some(s) = self.screens.iter().find(|s| s.id == id) else { continue };
            let area = s.area();
            let scene = stage.build(p, Area { id, size: area }, &[]);
            let r = scene.body.rect.offset(scene.rest.0, scene.rest.1);
            let (thick, span, long) = if edge.vertical() {
                (r.w, (r.y, r.bottom()), area.1)
            } else {
                (r.h, (r.x, r.right()), area.0)
            };
            let moved = self.desk.session.moved_to(skin, p).map(|m| (m.along * long, m.turn));
            let margin = def.base.margin.unwrap_or(8.0);
            let panel = def.name.clone();
            out.push(Row { panel, screen: id, edge, thick, margin, span, long, moved, reserve: def.reserve });
        }
        (self.desk.rows, self.desk.measured) = (out, true);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// In the middle of an edge of 1000.
    fn row(screen: isize, edge: Edge, thick: f32, wide: f32) -> Row {
        let span = (500.0 - wide / 2.0, 500.0 + wide / 2.0);
        let panel = "bar".into();
        Row { panel, screen, edge, thick, margin: 8.0, span, long: 1000.0, moved: None, reserve: false }
    }
    fn got(skins: &[&[Row]]) -> Vec<Vec<(f32, f32)>> {
        let of = |s: &Spot| (s.stand.shift.round(), s.stand.inward);
        spots(skins).iter().map(|s| s.iter().map(of).collect()).collect()
    }

    #[test]
    fn bars_of_several_skins_stand_beside_each_other() {
        let one = [row(7, Edge::Bottom, 44.0, 300.0)];
        // The bars of one skin keep their places among each other, and the one at the top is alone.
        let two = [
            row(7, Edge::Bottom, 40.0, 200.0),
            row(7, Edge::Bottom, 30.0, 100.0),
            row(7, Edge::Top, 30.0, 100.0),
        ];
        let three = [row(8, Edge::Bottom, 30.0, 100.0)];
        assert_eq!(
            got(&[&one, &two, &[], &three]),
            [vec![(-104.0, 0.0)], vec![(154.0, 0.0), (154.0, 0.0), (0.0, 0.0)], vec![], vec![(0.0, 0.0)]]
        );
        // The first is switched off and on again: now it is on the right.
        assert_eq!(got(&[&two, &one])[1], [(104.0, 0.0)]);
        assert!(got(&[]).is_empty());
    }

    #[test]
    fn a_full_edge_begins_a_second_line() {
        let wide = [row(7, Edge::Bottom, 44.0, 984.0)];
        let small = [row(7, Edge::Bottom, 30.0, 100.0)];
        assert_eq!(got(&[&wide, &small, &small]), [[(0.0, 0.0)], [(-54.0, 52.0)], [(54.0, 52.0)]]);
        let skins: [&[Row]; 3] = [&wide, &small, &[]];
        assert_eq!([0, 1, 2, 3].map(|i| row_of(&skins, i)), [None, Some((Edge::Bottom, 1)), None, None]);
    }

    #[test]
    fn a_dragged_bar_stands_where_it_was_left() {
        let mut one = [row(7, Edge::Bottom, 44.0, 300.0)];
        one[0].moved = Some((200.0, 1));
        assert_eq!(got(&[&one]), [[(-300.0, 0.0)]]);
        let other = [row(7, Edge::Bottom, 44.0, 600.0)];
        assert_eq!(got(&[&other, &one]), [[(158.0, 0.0)], [(-300.0, 0.0)]]);
    }

    #[test]
    fn windows_leave_room_as_far_as_the_last_bar_that_asks() {
        let quiet = [row(7, Edge::Bottom, 44.0, 984.0)];
        let bar = [Row { reserve: true, ..row(7, Edge::Bottom, 30.0, 100.0) }];
        assert_eq!(rooms(&[&quiet]), []);
        let of = |thick| Reserve { screen: 7, edge: Edge::Bottom, thick, margin: 8.0 };
        assert_eq!(rooms(&[&bar, &bar]), [of(30.0), of(30.0)]);
        assert_eq!(rooms(&[&quiet, &bar]), [of(82.0)]);
    }
}
