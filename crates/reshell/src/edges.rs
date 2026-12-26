//! Who stands where when several skins have a bar at the same edge of a screen, and how much room windows leave
//! them. The rule is the same for everything that skins can fight about: **the skin that was switched on first
//! keeps its place.** The bar of the next one stands in a row further in.
//!
//! What counts is the size at rest, and only panels that are open from the start: a panel that comes up at an
//! edge for a moment pushes nobody away.
use crate::app::App;
use crate::paint::Fonts;
use crate::takeover::Reserve;
use reshell_skin::{Area, Edge, Stage, World};
use windows::core::Result;

/// A bar at an edge, in pixels of the skin.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Row {
    pub screen: isize,
    pub edge: Edge,
    pub thick: f32,
    pub margin: f32,
    /// Windows are to leave room for it when the taskbar is hidden.
    pub reserve: bool,
}

/// How much of each edge is gone, for those where something is.
type Taken = Vec<(isize, Edge, f32)>;

fn at(t: &Taken, r: &Row) -> f32 {
    t.iter().find(|t| (t.0, t.1) == (r.screen, r.edge)).map_or(0.0, |t| t.2)
}

/// `skins` are the bars of each skin, in the order in which they were switched on. For each: what those before it
/// have taken. The bars of one skin are its own affair, so together they are one row.
pub fn taken(skins: &[&[Row]]) -> Vec<Taken> {
    let mut so_far = Taken::new();
    let mut out = vec![];
    for rows in skins {
        // Only the edges where it has a bar itself.
        let mut its = so_far.clone();
        its.retain(|t| rows.iter().any(|r| (r.screen, r.edge) == (t.0, t.1)));
        out.push(its);
        let before = so_far.clone();
        for r in *rows {
            let end = at(&before, r) + r.margin + r.thick;
            match so_far.iter_mut().find(|t| (t.0, t.1) == (r.screen, r.edge)) {
                Some(t) => t.2 = t.2.max(end),
                None => so_far.push((r.screen, r.edge, end)),
            }
        }
    }
    out
}

/// The room that windows leave: from the edge as far as the bars that ask for it reach.
pub fn rooms(skins: &[&[Row]]) -> Vec<Reserve> {
    let taken = taken(skins);
    let all = skins.iter().zip(&taken).flat_map(|(rows, t)| rows.iter().map(move |r| (r, at(t, r))));
    all.filter(|(r, _)| r.reserve)
        .map(|(r, t)| Reserve { screen: r.screen, edge: r.edge, thick: r.thick + t, margin: r.margin })
        .collect()
}

/// Which skins stand between the bar of this one and the edge, for the control panel. Of several bars the one with
/// most of them counts.
pub fn row_of(skins: &[&[Row]], which: usize) -> Option<(Edge, Vec<usize>)> {
    let mine = skins.get(which)?.iter().map(|r| {
        let there = |s: &[Row]| s.iter().any(|o| (o.screen, o.edge) == (r.screen, r.edge));
        (r.edge, (0..which).filter(|i| there(skins[*i])).collect::<Vec<_>>())
    });
    mine.max_by_key(|m| m.1.len()).filter(|m| !m.1.is_empty())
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
        let left = !self.reserved.is_empty() || self.skins().any(|d| !d.session.taken.is_empty());
        if !crowd && !left && !(hides && self.skins().any(reserve)) {
            self.desks_mut().filter(|d| d.changed).for_each(|d| d.measured = false);
            return Ok(false);
        }
        self.measure_all()?;
        let mut taken = taken(&self.rows()).into_iter();
        let mut moved = false;
        for s in self.seats() {
            self.at(s, |a| {
                let now = if a.desk.shown { taken.next().unwrap_or_default() } else { vec![] };
                if a.desk.session.taken != now {
                    a.desk.session.taken = now;
                    (a.desk.changed, moved) = (true, true);
                }
                Ok(())
            })?;
        }
        if hides && rooms(&self.rows()) != self.reserved {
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
        let world =
            World { data: &self.data, apps: &self.buttons, programs: &self.programs.list, active: None };
        let fonts = Fonts(&self.gfx);
        let stage = Stage { skin, session: &session, world: &world, m: &fonts };
        let mut out = vec![];
        for (p, id) in self.places() {
            let def = &skin.panels[p];
            let Some(edge) = skin.edge(p).filter(|_| (def.open || def.reserve) && session.is_open(skin, p))
            else {
                continue;
            };
            let Some(s) = self.screens.iter().find(|s| s.id == id) else { continue };
            let r = stage.build(p, Area { id, size: s.area() }, &[]).body.rect;
            let thick = if edge.vertical() { r.w } else { r.h };
            let margin = def.base.margin.unwrap_or(8.0);
            out.push(Row { screen: id, edge, thick, margin, reserve: def.reserve });
        }
        (self.desk.rows, self.desk.measured) = (out, true);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn row(screen: isize, edge: Edge, thick: f32, reserve: bool) -> Row {
        Row { screen, edge, thick, margin: 8.0, reserve }
    }

    #[test]
    fn the_first_stays_at_the_edge_and_others_stand_in_rows() {
        let one = [row(7, Edge::Bottom, 44.0, true)];
        // Two bars of one skin share its row, and the thicker one counts.
        let two = [
            row(7, Edge::Bottom, 40.0, false),
            row(7, Edge::Bottom, 30.0, false),
            row(7, Edge::Top, 30.0, false),
        ];
        let three = [row(7, Edge::Bottom, 30.0, true), row(8, Edge::Bottom, 30.0, true)];
        let got = taken(&[&one, &two, &[], &three]);
        assert_eq!(got, [vec![], vec![(7, Edge::Bottom, 52.0)], vec![], vec![(7, Edge::Bottom, 100.0)]]);
        // The first is switched off and on again: now it is the last.
        let got = taken(&[&two, &three, &one]);
        assert_eq!(got[0], []);
        assert_eq!(got[2], [(7, Edge::Bottom, 86.0)]);
        assert!(taken(&[]).is_empty());
    }

    #[test]
    fn windows_leave_room_as_far_as_the_last_bar_that_asks() {
        let quiet = [row(7, Edge::Bottom, 44.0, false)];
        let bar = [row(7, Edge::Bottom, 30.0, true)];
        assert_eq!(rooms(&[&quiet]), []);
        let of = |thick| Reserve { screen: 7, edge: Edge::Bottom, thick, margin: 8.0 };
        assert_eq!(rooms(&[&bar, &quiet]), [of(30.0)]);
        assert_eq!(rooms(&[&quiet, &bar]), [of(82.0)]);
    }

    #[test]
    fn the_control_panel_can_say_which_row_it_is() {
        let a = [row(7, Edge::Bottom, 44.0, false)];
        let b = [row(7, Edge::Top, 30.0, false), row(7, Edge::Bottom, 30.0, false)];
        assert_eq!(
            [row_of(&[&a, &b], 0), row_of(&[&a, &b], 1), row_of(&[&a, &b], 2)],
            [None, Some((Edge::Bottom, vec![0])), None]
        );
        assert_eq!(row_of(&[&[], &b], 1), None);
    }
}
