//! Widgets that know of each other. A widget is a panel with `place = "free"` that is no ordinary window. While one is in the
//! hand, it lines up with the others, and they make way for it. Several can be chosen and carried together, and put together
//! for good as a group.
//!
//! All of this belongs to the person and to Reshell. A skin does not learn that there are others, and no skin file says
//! anything about it.
//!
//! - `space`: who makes way, where to, and where there is a free place.
//! - `line_up`: the places that the one in the hand snaps to.
//! - `spacing`: how far it is from the others, and where that is equal.
//! - `groups`: what is kept about groups.
//! - `carry`: from the first step of the hand until it lets go.
//! - `aside`: what they do for each other when no hand is at work.
//! - `pin`: how one that is pinned shows that.
//! - `choice`: which ones are chosen, and what the menu and the keyboard do with them.
//!
//! Everything here is in device-independent pixels of the real screen. Two skins can have different sizes, so the pixels of a
//! skin mean nothing to the others.
mod aside;
pub mod carry;
mod choice;
mod groups;
mod line_up;
mod pin;
mod space;
pub mod spacing;

use crate::app::App;
use crate::bonds::Bar;
use crate::desk::Desk;
use crate::view::View;
use reshell_skin::{Layer, Panel, Place, Rect, Scene, rect};
use std::time::Instant;

pub use carry::Carried;
pub use choice::Company;

#[derive(Default)]
pub struct Widgets {
    /// Those that are in the hand, and everything around them.
    pub carried: Option<Carried>,
    /// Chosen by the person. They are all on one screen.
    pub chosen: Vec<Bar>,
    /// The one that was clicked last with Shift, and when.
    last: Option<(Bar, Instant)>,
    /// Those that have stepped aside for one that has grown or come, and who is on the way now.
    aside: Vec<aside::Aside>,
    easing: Vec<Bar>,
    /// What all of them looked like when that was worked out.
    look: Option<u64>,
}

/// One that can be seen now.
#[derive(Clone, Debug)]
pub struct Widget {
    pub who: Bar,
    pub screen: isize,
    pub layer: Layer,
    /// Where it belongs, also while it is still on its way there.
    pub at: Rect,
    /// The person can drag it, and with others.
    pub moves: bool,
    /// It would, but the person has pinned it.
    pub pinned: bool,
}

/// The panel in this view of this desk and what it shows, if it is a widget.
fn seen<'d>(d: &'d Desk, v: &'d View) -> Option<(&'d Panel, &'d Scene)> {
    let p = d.live.skin().panels.get(v.panel)?;
    let s = v.scene.as_ref().filter(|s| s.open && v.shown())?;
    let free = p.base.place == Some(Place::Free) && !p.window && !d.session.aside.contains_key(&p.name);
    free.then_some((p, s))
}

fn widget(d: &Desk, v: &View) -> Option<Widget> {
    let (p, s) = seen(d, v)?;
    // On whole physical pixels, as it is drawn. So the gap beside it is even too.
    let (k, real) = (v.screen.scale, v.screen.scale / d.zoom);
    let px = |v: f32| (v * k).round() / real;
    Some(Widget {
        who: Bar::new(&d.file, &p.name),
        screen: v.screen.id,
        layer: v.layer(),
        at: rect(px(s.rest.0), px(s.rest.1), px(s.body.rect.w), px(s.body.rect.h)),
        // One on several screens has the same place on each of them, so it can not make way on one.
        moves: p.drag && p.screens.is_none() && !v.through,
        pinned: false,
    })
}

/// The desks that widgets can be on. A further window of a skin is not one of them.
fn has_widgets(d: &Desk) -> bool {
    !d.own && d.shown && d.twin.is_none()
}

impl App {
    /// All widgets on all screens. One that is pinned does not move.
    pub(super) fn widgets(&self) -> Vec<Widget> {
        let all =
            self.skins().filter(|d| has_widgets(d)).flat_map(|d| d.views.iter().filter_map(|v| widget(d, v)));
        let pinned = |w: &Widget| self.kept.joined_to(&w.who).iter().any(|b| self.kept.tie_of(b).pinned);
        let all = all.map(|w| (pinned(&w), w));
        all.map(|(p, w)| Widget { moves: w.moves && !p, pinned: w.moves && p, ..w }).collect()
    }

    /// The one in this view of the skin at hand.
    fn widget_at(&self, view: usize) -> Option<Widget> {
        let d = Some(&self.desk).filter(|d| has_widgets(d))?;
        widget(d, d.views.get(view)?)
    }

    /// The desk of this one, wherever it is at the moment.
    fn desk_of(&mut self, who: &Bar) -> Option<&mut Desk> {
        self.desks_mut().find(|d| has_widgets(d) && who.is(&d.file, &who.panel))
    }

    /// The line around those that are chosen, and around those that would be put together now.
    fn mark_widgets(&mut self) {
        let mut all = self.widgets.chosen.clone();
        all.extend(self.widgets.carried.iter().flat_map(|c| c.would_join()));
        for d in self.desks_mut().filter(|d| has_widgets(d)) {
            let its = all.iter().filter(|b| b.is(&d.file, &b.panel)).map(|b| b.panel.clone()).collect();
            if d.session.marked != its {
                (d.session.marked, d.changed) = (its, true);
            }
        }
    }
}
