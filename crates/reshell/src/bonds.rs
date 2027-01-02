//! Panels that the person has pinned, and bars that they have joined.
//!
//! Joining: carry a bar close to another one, and the two reach out for each other. Let go, and they are one. From
//! then on they are dragged together. With Shift a bar stays apart, and Shift pulls one out again. Where all of them
//! stand is worked out in `blocks.rs`, how it looks in `draw/neck.rs` and `merged.rs`. It is kept with the places, see `kept.rs`.
//!
//! Joined bars have one middle that all of them know. Each also has a place of its own, for when it is alone again, but
//! that says nothing about the others: a dock between them gets longer and shorter with every program.
use crate::app::App;
use crate::blocks::{self, Meet};
use crate::home;
use crate::kept::{At, Kept, Places};
use crate::watch::plain;
use reshell_skin::Edge;
use std::path::Path;
use windows::Win32::UI::Input::KeyboardAndMouse::{GetKeyState, VK_SHIFT};

/// What holds a panel where it is.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Tie {
    /// The mouse cannot drag it, and no other bar pushes it away.
    pub pinned: bool,
    /// The number that all bars have that are joined, and its place among them.
    pub bond: Option<(u32, u32)>,
    /// The middle of all bars that are joined, as a share of their edge. 0 and 1: they stand at that end. Without it
    /// the one that was dragged last says where they are, until `settle_middles` has worked it out.
    pub middle: Option<f32>,
    /// The person has laid this widget on others with Shift, so it stays there.
    pub over: bool,
}

impl Tie {
    /// `None`: it makes no sense. `text` gives what is written behind a name.
    pub fn parse<'a>(text: &impl Fn(&str) -> Option<&'a str>) -> Option<Tie> {
        let number = |n| text(n).map(|t| t.parse::<u32>().ok());
        let bond = match (number("joined"), number("order")) {
            (None, None) => None,
            (group, order) => Some((group??, order??)),
        };
        let middle = match text("middle") {
            None => None,
            Some(t) => Some(t.parse::<f32>().ok().filter(|m| m.is_finite())?.clamp(0.0, 1.0)),
        };
        let yes = |n| text(n).map_or(Some(false), |t| t.parse().ok());
        Some(Tie {
            pinned: yes("pinned")?,
            bond,
            middle: middle.filter(|_| bond.is_some()),
            over: yes("over")?,
        })
    }

    pub fn lines(&self) -> String {
        let pinned = if self.pinned { "pinned = \"true\"\n" } else { "" };
        let bond = |(group, order)| format!("joined = \"{group}\"\norder = \"{order}\"\n");
        let over = if self.over { "over = \"true\"\n" } else { "" };
        let middle = self.middle.filter(|_| self.bond.is_some());
        let middle = middle.map(|m| format!("middle = \"{m}\"\n")).unwrap_or_default();
        pinned.to_string() + over + &self.bond.map(bond).unwrap_or_default() + &middle
    }
}

/// A panel, by the file of its skin and its name.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Bar {
    skin: String,
    pub panel: String,
}

impl Bar {
    pub fn new(skin: &Path, panel: &str) -> Bar {
        Bar { skin: plain(skin), panel: panel.into() }
    }
    /// The file of its skin.
    pub fn file(&self) -> &Path {
        Path::new(&self.skin)
    }
    pub fn is(&self, skin: &Path, panel: &str) -> bool {
        self.panel == panel && self.skin == plain(skin)
    }
}

/// Two bars that touch, while one of them is in the hand.
#[derive(Clone, Debug, PartialEq)]
pub struct Met {
    held: Bar,
    other: Bar,
    after: bool,
}

impl Places {
    pub(crate) fn one(&mut self, b: &Bar) -> Option<&mut Kept> {
        self.0.iter_mut().find(|k| k.skin == b.skin && k.panel == b.panel)
    }
    pub fn tie(&self, skin: &Path, panel: &str) -> Tie {
        if self.0.iter().all(|k| k.tie == Tie::default()) {
            return Tie::default();
        }
        self.of(skin).find(|k| k.1.panel == panel).map(|k| k.1.tie).unwrap_or_default()
    }

    pub fn tie_of(&self, b: &Bar) -> Tie {
        let its = self.0.iter().find(|k| k.skin == b.skin && k.panel == b.panel);
        its.map(|k| k.tie).unwrap_or_default()
    }

    /// Whether the person has given it a place.
    pub fn knows(&self, b: &Bar) -> bool {
        self.0.iter().any(|k| k.skin == b.skin && k.panel == b.panel)
    }

    pub fn lies_over(&mut self, b: &Bar, over: bool) {
        self.one(b).into_iter().for_each(|k| k.tie.over = over);
    }

    /// This one and all that it is joined to, in their order along the edge.
    pub(crate) fn joined_to(&self, b: &Bar) -> Vec<Bar> {
        let tie = |k: &Kept| k.tie.bond.filter(|_| k.skin == b.skin && k.panel == b.panel);
        let Some((group, _)) = self.0.iter().find_map(tie) else { return vec![b.clone()] };
        let mut all: Vec<_> = self.0.iter().filter(|k| k.tie.bond.is_some_and(|t| t.0 == group)).collect();
        all.sort_by_key(|k| k.tie.bond);
        all.into_iter().map(|k| Bar { skin: k.skin.clone(), panel: k.panel.clone() }).collect()
    }

    /// `all` are one from now on, in this order. One alone is joined to nothing.
    pub(crate) fn bind(&mut self, all: &[Bar]) {
        let group = self.0.iter().filter_map(|k| k.tie.bond).map(|b| b.0).max().unwrap_or(0) + 1;
        for (order, b) in all.iter().enumerate() {
            if let Some(k) = self.one(b) {
                k.tie.bond = (all.len() > 1).then_some((group, order as u32));
                k.tie.middle = None;
            }
        }
    }

    /// This one and all that it is joined to stand somewhere else now, so their middle has to be worked out again.
    fn forget_middle(&mut self, b: &Bar) {
        for b in self.joined_to(b) {
            self.one(&b).into_iter().for_each(|k| k.tie.middle = None);
        }
    }

    /// The middle of all bars with this number.
    fn set_middle(&mut self, group: u32, middle: f32) {
        let its = self.0.iter_mut().filter(|k| k.tie.bond.is_some_and(|b| b.0 == group));
        its.for_each(|k| k.tie.middle = Some(middle));
    }

    /// Both are known. What each is joined to comes along.
    fn join(&mut self, m: &Met) {
        let (held, mut all) = (self.joined_to(&m.held), self.joined_to(&m.other));
        if all.contains(&m.held) {
            return;
        }
        let at = if m.after { all.len() } else { 0 };
        all.splice(at..at, held);
        self.bind(&all);
    }

    pub(crate) fn leave(&mut self, b: &Bar) {
        let mut all = self.joined_to(b);
        all.retain(|o| o != b);
        self.bind(&all);
        self.bind(std::slice::from_ref(b));
    }
}

/// Whether the person holds Shift, which keeps a bar apart.
pub fn keeps_apart() -> bool {
    if cfg!(feature = "fake-mouse") && crate::window::shift_told() {
        return true;
    }
    unsafe { GetKeyState(VK_SHIFT.0 as i32) < 0 }
}

impl App {
    /// By the numbers that `blocks.rs` gives them.
    pub fn who_meets(&self, m: Meet) -> Option<Met> {
        let shown: Vec<_> =
            self.seats().into_iter().filter_map(|s| self.desk_at(s)).filter(|d| d.shown).collect();
        let bar = |(d, r): (usize, usize)| {
            let d = shown.get(d)?;
            Some(Bar::new(&d.file, &d.rows.get(r)?.panel))
        };
        Some(Met { held: bar(m.held)?, other: bar(m.other)?, after: m.after })
    }

    /// The hand begins to pull this bar of the skin at hand, and with it all that it is joined to.
    pub fn haul(&mut self, panel: &str) {
        let b = Bar::new(&self.desk.file, panel);
        if keeps_apart() && self.kept.joined_to(&b).len() > 1 {
            self.separate(&b);
        }
        self.hauled = self.kept.joined_to(&b);
    }

    /// The bar in the hand is at this edge of this screen now. Those that it is joined to go there as well.
    pub fn haul_along(&mut self, panel: &str, screen: isize, edge: Edge) {
        self.keeps_apart = keeps_apart();
        let hand = Bar::new(&self.desk.file, panel);
        let others: Vec<Bar> = self.hauled.iter().filter(|b| **b != hand).cloned().collect();
        for d in self.desks_mut().filter(|d| !d.own && d.shown) {
            for b in others.iter().filter(|b| b.is(&d.file, &b.panel)) {
                d.changed = true;
                let Some(m) = d.session.moved.get_mut(&b.panel) else { continue };
                if (m.screen, m.edge) == (screen, edge) {
                    continue;
                }
                (m.screen, m.edge) = (screen, edge);
                // It does not glide across the screen but is simply there, like the one in the hand.
                let skin = d.live.skin();
                d.views.retain(|v| skin.panels.get(v.panel).is_none_or(|p| p.name != b.panel));
                d.starting = true;
            }
        }
    }

    /// Nothing is pulled any more, so everything glides again.
    pub fn end_haul(&mut self) {
        if self.hauled.is_empty() || self.carries_bar() {
            return;
        }
        let all = std::mem::take(&mut self.hauled);
        for d in self.desks_mut().filter(|d| all.iter().any(|b| b.is(&d.file, &b.panel))) {
            (d.changed, d.measured) = (true, false);
        }
    }

    /// Whether this panel of the skin at hand follows the hand because it is joined to the one that is in it.
    pub fn hauls(&self, panel: &str) -> bool {
        self.hauled.iter().any(|b| b.is(&self.desk.file, panel))
    }

    /// Remember the middle of joined bars that the person has just put somewhere. From then on it stays, however long
    /// each of them gets. The bars have been measured.
    pub fn settle_middles(&mut self) {
        if !self.unsettled || self.carries_bar() {
            return;
        }
        self.unsettled = false;
        let found = blocks::shared_middles(&self.rows(), self.grid.snaps);
        if found.is_empty() {
            return;
        }
        found.into_iter().for_each(|(group, middle)| self.kept.set_middle(group, middle));
        if let Err(e) = self.kept.write(&home::folder()) {
            eprintln!("{e}");
        }
        self.desks_mut().filter(|d| !d.own).for_each(|d| d.measured = false);
    }

    /// Where a bar stands now, whatever put it there.
    fn stands_at(&self, b: &Bar) -> Option<(u64, At)> {
        let d = self.skins().find(|d| d.shown && b.is(&d.file, &b.panel))?;
        let r = d.rows.iter().find(|r| r.panel == b.panel)?;
        let middle = (r.span.0 + r.span.1) / 2.0 + d.session.stand(&r.panel, r.screen).shift * d.zoom;
        let screen = self.screens.iter().find(|s| s.id == r.screen)?;
        Some((screen.name, At::Edge(r.edge, (middle / r.long.max(1.0)).clamp(0.0, 1.0))))
    }

    /// From now on it is where it stands now, and it was dragged last.
    fn keep_as_it_stands(&mut self, b: &Bar) {
        if let Some((screen, at)) = self.stands_at(b) {
            self.kept.keep(Path::new(&b.skin), &b.panel, screen, at);
        }
    }

    /// The bar in the hand was let go, and its place is kept. If it touches another one, they are one now. All that
    /// it was joined to before has gone along.
    pub fn join_what_meets(&mut self, panel: &str) {
        let held = Bar::new(&self.desk.file, panel);
        for b in self.kept.joined_to(&held).iter().filter(|b| **b != held) {
            let to = self.kept.one(&held).map(|k| (k.screen, k.at));
            if let (Some((screen, At::Edge(edge, _))), Some(k)) = (to, self.kept.one(b))
                && let At::Edge(_, along) = k.at
            {
                (k.screen, k.at) = (screen, At::Edge(edge, along));
            }
        }
        if let Some(m) = self.meet.take().filter(|m| m.held == held || self.hauled.contains(&m.held)) {
            // The other one stays where it is.
            self.keep_as_it_stands(&m.other);
            self.kept.join(&m);
        }
        self.kept.forget_middle(&held);
        self.unsettled = true;
    }

    /// It is a bar of its own again. All others stay together.
    pub fn separate(&mut self, b: &Bar) {
        let all = self.kept.joined_to(b);
        all.iter().filter(|o| *o != b).chain([b]).for_each(|o| self.keep_as_it_stands(o));
        self.kept.leave(b);
        self.unsettled = true;
        self.places_changed();
    }

    /// Whether this panel of the skin at hand is pinned, or joined to one that is.
    pub fn is_pinned(&self, panel: &str) -> bool {
        let all = self.kept.joined_to(&Bar::new(&self.desk.file, panel));
        all.iter().any(|b| self.kept.tie(Path::new(&b.skin), &b.panel).pinned)
    }
    pub fn is_joined(&self, panel: &str) -> bool {
        self.kept.tie(&self.desk.file, panel).bond.is_some()
    }

    /// Pin this panel of the skin at hand where it is, with all that it is joined to, or let it go again.
    pub fn pin(&mut self, panel: &str, on: bool) {
        let b = Bar::new(&self.desk.file, panel);
        let is_bar = self.stands_at(&b).is_some();
        for b in self.kept.joined_to(&b) {
            if on && is_bar {
                self.keep_as_it_stands(&b);
            } else if on {
                // A group can be of several skins.
                self.keep_widget(&b, false);
            }
            if let Some(k) = self.kept.one(&b) {
                k.tie.pinned = on;
            }
        }
        if on && is_bar {
            self.kept.forget_middle(&b);
            self.unsettled = true;
        }
        self.places_changed();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn bar(n: &str) -> Bar {
        Bar::new(Path::new(n), "bar")
    }
    fn places(names: &[&str]) -> Places {
        let mut p = Places::default();
        names.iter().for_each(|n| p.keep(Path::new(n), "bar", 7, At::Edge(Edge::Bottom, 0.5)));
        p
    }
    fn met(held: &str, other: &str, after: bool) -> Met {
        Met { held: bar(held), other: bar(other), after }
    }

    #[test]
    fn what_is_joined_stays_in_order_and_comes_along() {
        let mut p = places(&["a", "b", "c", "d"]);
        p.join(&met("a", "b", true));
        assert_eq!(p.joined_to(&bar("a")), [bar("b"), bar("a")]);
        p.join(&met("c", "d", false));
        // One of each two is in the hand, and both of them go to the end of the others.
        p.join(&met("d", "b", false));
        assert_eq!(p.joined_to(&bar("b")), ["c", "d", "b", "a"].map(bar));
        // Joined already.
        p.join(&met("a", "c", true));
        assert_eq!(p.joined_to(&bar("b")).len(), 4);
        // Dragged and kept again it is still one of them.
        p.keep(Path::new("d"), "bar", 7, At::Edge(Edge::Top, 0.1));
        assert_eq!(p.joined_to(&bar("c")), ["c", "d", "b", "a"].map(bar));
    }

    #[test]
    fn one_leaves_and_the_last_one_is_alone() {
        let mut p = places(&["a", "b", "c"]);
        p.join(&met("a", "b", true));
        p.join(&met("c", "a", true));
        p.leave(&bar("a"));
        assert_eq!(p.joined_to(&bar("c")), ["b", "c"].map(bar));
        assert_eq!(p.tie(Path::new("a"), "bar"), Tie::default());
        p.leave(&bar("b"));
        assert!(p.0.iter().all(|k| k.tie == Tie::default()));
    }

    #[test]
    fn a_middle_lasts_until_they_are_put_somewhere_else() {
        let mut p = places(&["a", "b", "c"]);
        let middles = |p: &Places| ["a", "b", "c"].map(|n| p.tie(Path::new(n), "bar").middle);
        p.join(&met("a", "b", true));
        p.set_middle(p.tie(Path::new("a"), "bar").bond.unwrap().0, 0.5);
        assert_eq!(middles(&p), [Some(0.5), Some(0.5), None]);
        p.forget_middle(&bar("b"));
        assert_eq!(middles(&p), [None; 3]);
        // With one more of them it is another middle.
        p.set_middle(p.tie(Path::new("a"), "bar").bond.unwrap().0, 0.5);
        p.join(&met("c", "a", true));
        assert_eq!(middles(&p), [None; 3]);
    }

    #[test]
    fn pins_and_joints_are_there_again() {
        let folder = std::env::temp_dir().join(format!("reshell-bonds-{}", std::process::id()));
        let mut p = places(&["a", "b"]);
        p.join(&met("a", "b", true));
        p.one(&bar("b")).unwrap().tie.pinned = true;
        p.set_middle(1, 0.25);
        p.write(&folder).unwrap();
        assert_eq!(Places::read(&folder), p);
        std::fs::remove_dir_all(folder).unwrap();
        // A copy is pinned like the first one, but joined to nothing.
        p.copy(Path::new("b"), Path::new("copy"));
        assert_eq!(p.tie(Path::new("copy"), "bar"), Tie { pinned: true, ..Tie::default() });
    }

    #[test]
    fn a_broken_tie_is_no_tie() {
        let of =
            |all: &[(&str, &'static str)]| Tie::parse(&|n: &str| all.iter().find(|a| a.0 == n).map(|a| a.1));
        assert_eq!(of(&[]), Some(Tie::default()));
        assert_eq!(of(&[("over", "true")]), Some(Tie { over: true, ..Tie::default() }));
        assert_eq!(
            of(&[("joined", "3"), ("order", "1")]),
            Some(Tie { bond: Some((3, 1)), ..Tie::default() })
        );
        // The middle is that of several.
        assert_eq!(of(&[("middle", "0.5")]), Some(Tie::default()));
        for wrong in [
            &[("joined", "3")][..],
            &[("joined", "x"), ("order", "1")],
            &[("pinned", "yes")],
            &[("over", "yes")],
            &[("joined", "3"), ("order", "1"), ("middle", "nan")],
        ] {
            assert_eq!(of(wrong), None, "{wrong:?}");
        }
    }
}
