//! Dragging a bar along its edge, to the opposite edge and to other screens, and remembering where the person left
//! it and every other panel. A bar never leaves the edges: it goes where the mouse is along the edge, and to the
//! other edge once the mouse is in that half of the screen. The others make way at once, see `edges.rs`.
use crate::app::App;
use crate::desk::Desk;
use crate::hand::Hold;
use crate::home;
use crate::kept::{At, Places};
use crate::screens::Screen;
use reshell_skin::{Edge, Moved, Rect, rect};

/// The edge for a mouse at this share of the screen, for a bar that lies or stands like `said`.
fn edge_for(said: Edge, across: (f32, f32)) -> Edge {
    match (said.vertical(), across) {
        (false, (_, y)) if y < 0.5 => Edge::Top,
        (false, _) => Edge::Bottom,
        (true, (x, _)) if x < 0.5 => Edge::Left,
        (true, _) => Edge::Right,
    }
}

impl App {
    /// A bar is in the hand.
    pub fn carries_bar(&self) -> bool {
        self.skins().any(|d| {
            let skin = d.live.skin();
            d.views.iter().any(|v| d.hold.carries(&v.key) && skin.edge(v.panel).is_some())
        })
    }

    /// The mouse pulls the bar in this view. `grip`: how far the hand is from the middle of the bar, along the edge.
    pub fn pull_bar(&mut self, view: usize, grip: f32, x: i32, y: i32) {
        let v = &self.desk.views[view];
        let (panel, here) = (v.panel, v.screen);
        let skin = self.desk.live.skin();
        let Some(said) = skin.edge(panel) else { return };
        let name = skin.panels[panel].name.clone();
        let once = self.places().iter().filter(|p| p.0 == panel).count() == 1;
        let to = self.its_screen_at(x, y).filter(|_| once).unwrap_or(here);
        let share = |v: i32, from: i32, to: i32| (v - from) as f32 / (to - from).max(1) as f32;
        let f = to.full;
        let edge = edge_for(said, (share(x, f.left, f.right), share(y, f.top, f.bottom)));
        let (mouse, area) = (to.to_scene(x, y), to.area());
        let (at, long) = if edge.vertical() { (mouse.1, area.1) } else { (mouse.0, area.0) };
        let old = self.desk.session.edge(skin, panel);
        if to.id != here.id || old != Some(edge) {
            self.change_screen(view, to, x, y);
        }
        let along = ((at - grip) / long.max(1.0)).clamp(0.0, 1.0);
        // It counts as the last one that was dragged from its first step on.
        let turn = self.kept.next();
        self.desk.session.moved.insert(name.clone(), Moved { screen: to.id, edge, along, turn });
        self.haul_along(&name, to.id, edge);
    }

    /// The panel with this key was let go: remember where it is now.
    pub fn keep_place(&mut self, key: &str) {
        let Some(v) = self.desk.views.iter().find(|v| v.key == key) else { return };
        let name = self.desk.live.skin().panels[v.panel].name.clone();
        let s = &self.desk.session;
        let s_full = s.full.contains(&name);
        let at = match (s.moved.get(&name), s.spots.get(&name), s.sizes.get(&name)) {
            (Some(m), ..) => At::Edge(m.edge, m.along),
            (_, Some(s), Some(z)) if s_full => At::Full(rect(s.0, s.1, z.0, z.1)),
            (_, Some(s), Some(z)) => {
                let now = rect(s.0, s.1, z.0, z.1);
                match self.desk.snapped.get(&name) {
                    Some((p, b)) => At::Part(now, rect(p.0, p.1, b.0, b.1)),
                    None => At::Window(now),
                }
            }
            (_, Some(s), None) => At::Free(s.0, s.1),
            _ => return,
        };
        if self.desk.own && !self.desk.control_panel() || self.desk.twin.is_some() {
            return;
        }
        let is_bar = matches!(at, At::Edge(..));
        self.kept.keep(&self.desk.file, &name, v.screen.name, at.scaled(self.desk.zoom));
        if is_bar {
            self.join_what_meets(&name);
        }
        self.places_changed();
    }

    /// After a drag, and after something was put back. The numbers of all bars count from the list again.
    pub fn places_changed(&mut self) {
        self.kept.tidy_groups();
        if let Err(e) = self.kept.write(&home::folder()) {
            eprintln!("{e}");
        }
        for d in self.desks_mut().filter(|d| !d.own) {
            d.measured = false;
        }
        self.recall_all();
        self.news_for_panel = true;
    }

    /// Put the panels of the skin at hand where they were left.
    pub fn recall_places(&mut self) {
        recall(&mut self.desk, &self.kept, &self.screens);
    }

    /// The same for all skins, except one that is in the hand.
    pub fn recall_all(&mut self) {
        let App { desk, rest, kept, screens, .. } = self;
        let all = std::iter::once(desk).chain(rest).filter(|d| !d.own && d.shown && d.twin.is_none());
        all.filter(|d| !matches!(d.hold, Hold::Panel(_))).for_each(|d| recall(d, kept, screens));
        self.stay_aside();
    }

    /// Whether the person has dragged a panel of the chosen skin.
    pub fn was_moved(&self) -> bool {
        self.kept.of(&self.desk.file).next().is_some()
    }

    /// Everything of the chosen skin, or one panel of it, goes back to where its file says.
    pub fn put_back(&mut self, panel: Option<&str>) {
        let s = &mut self.desk.session;
        let its = |n: &String| panel.is_none_or(|p| p == n);
        s.spots.retain(|n, _| !its(n));
        s.moved.retain(|n, _| !its(n));
        s.laid.retain(|n| !its(n));
        s.sizes.retain(|n, _| !its(n));
        s.full.retain(|n| !its(n));
        if !self.kept.forget(&self.desk.file, panel) {
            return;
        }
        // It may be on another screen or at the opposite edge, so it does not glide but is simply there.
        let skin = self.desk.live.skin();
        self.desk.views.retain(|v| skin.panels.get(v.panel).is_none_or(|p| !its(&p.name)));
        (self.desk.starting, self.desk.changed) = (true, true);
        self.places_changed();
    }
}

/// As far as their screens are there. Without its screen a panel is where its skin says, until the screen is back.
pub fn recall(desk: &mut Desk, kept: &Places, screens: &[Screen]) {
    let s = &mut desk.session;
    s.moved.clear();
    s.full.clear();
    let pinned = kept.pinned_widgets(&desk.file);
    if s.pinned != pinned {
        (s.pinned, desk.changed) = (pinned, true);
    }
    for (turn, k) in kept.of(&desk.file) {
        let Some(screen) = screens.iter().find(|s| s.name == k.screen) else { continue };
        let at = k.at.scaled(1.0 / desk.zoom);
        match at {
            At::Edge(edge, along) => {
                s.moved.insert(k.panel.clone(), Moved { screen: screen.id, edge, along, turn });
            }
            // One that flies ends where it is remembered already.
            At::Free(x, y)
            | At::Laid(x, y)
            | At::Window(Rect { x, y, .. })
            | At::Full(Rect { x, y, .. })
            | At::Part(Rect { x, y, .. }, _) => {
                if let At::Window(r) | At::Full(r) | At::Part(r, _) = at {
                    s.sizes.insert(k.panel.clone(), (r.w, r.h));
                }
                match at {
                    At::Full(_) => _ = s.full.insert(k.panel.clone()),
                    At::Part(_, b) => _ = desk.snapped.insert(k.panel.clone(), ((b.x, b.y), (b.w, b.h))),
                    _ => _ = desk.snapped.remove(&k.panel),
                }
                if matches!(at, At::Laid(..)) {
                    s.laid.insert(k.panel.clone());
                } else {
                    s.laid.remove(&k.panel);
                }
                s.spots.insert(k.panel.clone(), (x, y));
                s.home.insert(k.panel.clone(), (screen.id, (x, y)));
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_bar_goes_to_the_half_of_the_screen_where_the_mouse_is() {
        assert_eq!(edge_for(Edge::Bottom, (0.1, 0.4)), Edge::Top);
        assert_eq!(edge_for(Edge::Top, (0.1, 0.9)), Edge::Bottom);
        // A bar that stands never lies down: its content would not fit.
        assert_eq!(edge_for(Edge::Left, (0.6, 0.0)), Edge::Right);
        assert_eq!(edge_for(Edge::Right, (0.2, 1.0)), Edge::Left);
    }
}
