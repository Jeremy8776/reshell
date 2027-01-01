//! What tells a pinned widget from one that can be dragged: a pin in its corner while the mouse is on it, see
//! `draw/badge.rs`, and the pin swells when somebody pulls at the widget.
use crate::app::App;
use crate::bonds::Bar;
use crate::hand::{Hold, STEADY};
use crate::kept::{At, Places};
use std::collections::BTreeSet;
use std::path::Path;

impl Places {
    /// The widgets of this skin that are pinned, alone or with their group. Bars show it by staying.
    pub fn pinned_widgets(&self, skin: &Path) -> BTreeSet<String> {
        let widgets = self.of(skin).filter(|(_, k)| matches!(k.at, At::Free(..) | At::Laid(..)));
        let pinned =
            |name: &String| self.joined_to(&Bar::new(skin, name)).iter().any(|b| self.tie_of(b).pinned);
        widgets.map(|(_, k)| k.panel.clone()).filter(pinned).collect()
    }
}

impl App {
    /// The mouse goes on with the button down on a pinned widget of the skin at hand. False: the hand holds something else.
    pub fn tug(&mut self, x: i32, y: i32) -> bool {
        let Hold::Pinned(key, from) = &self.desk.hold else { return false };
        let Some(v) = self.desk.views.iter().find(|v| v.key == *key) else { return true };
        let far = ((x - from.0) as f32).hypot((y - from.1) as f32) >= STEADY * v.screen.scale;
        let name = self.desk.live.skin().panels[v.panel].name.clone();
        if far && self.desk.session.tugged.as_ref() != Some(&name) {
            (self.desk.session.tugged, self.desk.changed) = (Some(name), true);
        }
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use reshell_skin::Edge;

    #[test]
    fn a_group_is_pinned_as_one_and_bars_have_no_pin() {
        let mut p = Places::default();
        let skin = |n: &str| Path::new(n).to_path_buf();
        for n in ["a", "b", "c"] {
            p.keep(&skin(n), "box", 7, At::Free(1.0, 1.0));
        }
        p.keep(&skin("a"), "bar", 7, At::Edge(Edge::Top, 0.5));
        p.group(&[Bar::new(&skin("a"), "box"), Bar::new(&skin("b"), "box")]);
        for n in ["box", "bar"] {
            p.one(&Bar::new(&skin("a"), n)).unwrap().tie.pinned = true;
        }
        let its = |n: &str| p.pinned_widgets(&skin(n)).into_iter().collect::<Vec<_>>();
        assert_eq!((its("a"), its("b"), its("c")), (vec!["box".into()], vec!["box".into()], vec![]));
    }
}
