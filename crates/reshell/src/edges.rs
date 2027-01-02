//! Keeps the bars of all skins in their places beside each other, and the room that windows leave them. Where each of
//! them stands is worked out in `blocks.rs`. The person can drag each of them, see `bars.rs`, and join them, see
//! `bonds.rs`.
//!
//! What counts is the size at rest, and only panels that are open from the start: a panel that comes up at an
//! edge for a moment pushes nobody away.
use crate::app::App;
use crate::blocks::{Laid, Row, lay, rooms};
use crate::paint::Fonts;
use crate::region;
use reshell_skin::{Area, Face, Fused, Stage, Stand, World};
use windows::core::Result;

impl App {
    /// The bars of the skins that are there, in the order in which these were switched on.
    pub fn rows(&self) -> Vec<&[Row]> {
        let shown = self.seats().into_iter().filter_map(|s| self.desk_at(s)).filter(|d| d.shown);
        shown.map(|d| &d.rows[..]).collect()
    }

    /// Measure the bars that may have another size now. A skin that is alone has every edge to itself, so without
    /// need nothing is measured. True: some panel has to be drawn again.
    pub fn follow_edges(&mut self) -> Result<bool> {
        self.meet = None;
        let crowd = self.skins().filter(|d| d.shown).count() > 1;
        let by_hand = |s: &reshell_skin::Session| !s.stands.is_empty() || !s.moved.is_empty();
        let left = !self.reserved.is_empty() || self.skins().any(|d| by_hand(&d.session));
        if !crowd && !left && !self.wants_room() {
            self.desks_mut().filter(|d| d.changed).for_each(|d| d.measured = false);
            return Ok(false);
        }
        self.measure_all()?;
        self.settle_middles();
        let Laid { spots, meet } = lay(&self.rows(), self.grid.snaps);
        self.meet = meet.and_then(|m| self.who_meets(m));
        let mut spots = spots.into_iter();
        let mut moved = false;
        for s in self.seats() {
            self.at(s, |a| {
                let its = if a.desk.shown { spots.next().unwrap_or_default() } else { vec![] };
                let its: Vec<_> = a.desk.rows.iter().zip(its).collect();
                let key = |r: &Row| (r.panel.clone(), r.screen);
                let old = &a.desk.session;
                // From pixels of the screen to those of the skin.
                let mine = 1.0 / a.desk.zoom;
                // `follow_merged` gives them a push of their own, and one sheet of glass.
                let joined = |(r, s): &(&Row, crate::blocks::Spot)| {
                    let Fused { push, glass, .. } = old.join(&r.panel, r.screen);
                    let join = s.join.scaled(mine);
                    (key(r), if s.join.thick.is_some() { Fused { push, glass, ..join } } else { join })
                };
                let joins = its.iter().map(joined).filter(|j| j.1 != Fused::default()).collect();
                let stands = its.iter().filter(|(_, s)| s.stand != Stand::default());
                let stands = stands.map(|(r, s)| (key(r), s.stand.scaled(mine))).collect();
                if old.stands != stands || old.joins != joins {
                    (a.desk.session.stands, a.desk.session.joins) = (stands, joins);
                    (a.desk.changed, moved) = (true, true);
                }
                Ok(())
            })?;
        }
        // Not while a bar is in the hand: windows would jump about, and the screens change under it.
        if !self.carries_bar() && rooms(&self.rows()) != self.reserved {
            self.look_at_screens()?;
            moved = true;
        }
        if moved {
            // Where it stands is on its page.
            self.news_for_panel = true;
        }
        Ok(moved)
    }

    /// Whether some bar asks windows to leave room for it.
    pub fn wants_room(&self) -> bool {
        self.skins().any(|d| d.shown && d.live.skin().panels.iter().any(|p| p.reserve))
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
        self.use_fonts();
        let skin = self.desk.live.skin();
        let session = self.desk.session.at_rest();
        let world = World {
            data: &self.data,
            names: region::of(self.desk.live.skin(), self.names),
            apps: &self.buttons,
            programs: &self.programs.list,
            tray: &self.tray_icons.list,
            active: None,
            pins: &self.bar.pins,
            notices: self.bar.notices(&self.desk),
        };
        let fonts = Fonts(&self.gfx, &self.desk.letters);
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
            let Some(real) = self.screens.iter().find(|s| s.id == id) else { continue };
            let zoom = self.desk.zoom;
            let area = real.zoomed(zoom).area();
            let scene = stage.build(p, Area { id, size: area }, &[]);
            // Bars of skins with another zoom stand beside it, so from here on it is about pixels of the screen.
            let area = (area.0 * zoom, area.1 * zoom);
            let r = scene.body.rect.offset(scene.rest.0, scene.rest.1).scale(zoom);
            let (thick, span, long) = if edge.vertical() {
                (r.w, (r.y, r.bottom()), area.1)
            } else {
                (r.h, (r.x, r.right()), area.0)
            };
            let moved = self.desk.session.moved_to(skin, p).map(|m| (m.along * long, m.turn));
            let tie = self.kept.tie(&self.desk.file, &def.name);
            let held = self.hauled.iter().any(|h| h.is(&self.desk.file, &def.name));
            out.push(Row {
                panel: def.name.clone(),
                screen: id,
                edge,
                thick,
                margin: def.base.margin.unwrap_or(8.0) * zoom,
                span,
                long,
                scale: real.scale,
                moved,
                reserve: def.reserve,
                pinned: moved.is_some() && tie.pinned,
                // Bars that slide away do so one by one.
                bond: tie.bond.filter(|_| moved.is_some() && !def.slide_away),
                // While it is in the hand, the hand says where they are.
                middle: tie.middle.filter(|_| !held).map(|m| m * long),
                held,
                alone: def.slide_away || !def.drag || (held && self.keeps_apart),
                face: Some(Face::of(&scene).scaled(zoom)),
            });
        }
        (self.desk.rows, self.desk.measured) = (out, true);
    }
}
