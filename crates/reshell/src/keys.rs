//! Using a panel with the keyboard. A panel with `keys = true` takes the keyboard when the person opens or
//! clicks it, as any window does, and gives it back when it closes. No hook: keys only come here while one
//! of our own windows is in front, and Windows decides whether it may be.
//!
//! Tab and the arrows go from one thing to the next, Enter and Space use it, Escape closes the panel. A skin can give
//! Space another meaning, and in a panel with a preview the arrows go to the next file.
use crate::app::App;
use crate::desk::Desk;
use crate::events::Held;
use crate::view::View;
use reshell_skin::{
    Action, Branch, Kind, Layer, Name, Node, Record, Rect, Role, Scene, Switch, Trigger, Who, looks_on,
    space_at, within,
};
use windows::Win32::UI::Input::KeyboardAndMouse::*;
use windows::Win32::UI::WindowsAndMessaging::{GetForegroundWindow, SetForegroundWindow};

/// One press of an arrow on a slider.
const STEP: f64 = 0.01;
/// Room above or below what the keyboard went to.
const AIR: f32 = 8.0;

fn in_front(v: &View) -> bool {
    v.is_input(unsafe { GetForegroundWindow() }.0 as isize)
}

/// Everything that can be used, in the order of the skin.
pub fn stops(s: &Scene) -> Vec<&Node> {
    let mut out = vec![];
    s.body.walk(&mut |n| {
        let usable = n.says.as_ref().is_some_and(|s| s.0 != Role::Text);
        if n.part.is_some() && usable && n.look.opacity > 0.0 {
            out.push(n);
        }
    });
    out
}

/// The place after `at` in a round of `n`, or before it. Without a place it begins at the end it comes from.
fn step(n: usize, at: Option<usize>, back: bool) -> Option<usize> {
    let last = n.checked_sub(1)?;
    Some(match (at, back) {
        (None, false) => 0,
        (None, true) => last,
        (Some(i), false) => {
            if i >= last {
                0
            } else {
                i + 1
            }
        }
        (Some(i), true) => {
            if i == 0 {
                last
            } else {
                i - 1
            }
        }
    })
}

impl App {
    fn wants_keys(&self, v: &View) -> bool {
        self.desk.live.skin().panels[v.panel].keys && v.scene.as_ref().is_some_and(|s| s.open)
    }

    /// Give the keyboard to this panel, if it wants it and does not have it.
    pub fn take_keys(&mut self, view: usize) {
        let v = &self.desk.views[view];
        if !self.wants_keys(v) || in_front(v) {
            return;
        }
        // It goes back to a panel of ours that stays open below this one. One that closes now, such as a menu, has said already
        // what is below it.
        let front = self.desk.views.iter().find(|v| in_front(v));
        if front.is_none_or(|v| self.wants_keys(v)) {
            let below = front.map(|v| v.key.clone());
            let its = |k: &String| below.as_ref().is_some_and(|b| within(k, b));
            self.desk.session.was_at = self.desk.session.at.clone().filter(its);
            self.desk.typing.below = below;
        }
        self.keep_before();
        self.front(view);
    }

    /// The panel that had the keyboard is closed. Give it to the one of ours that had it before, if that is still open.
    /// False: there is none.
    pub fn back_below(&mut self) -> bool {
        let Some(key) = self.desk.typing.below.take() else { return false };
        let Some(i) = self.desk.views.iter().position(|v| v.key == key && self.wants_keys(v)) else {
            return false;
        };
        self.front(i);
        // Losing the keyboard has made it forget what that was at.
        let at = self.desk.session.was_at.take();
        let there = |k: &String| self.desk.views[i].scene.as_ref().is_some_and(|s| s.body.find(k).is_some());
        if let Some(k) = at.filter(there) {
            (self.desk.session.at, self.desk.changed) = (Some(k), true);
        }
        true
    }

    /// Remember which window has the keyboard, to give it back later. When it is one of another skin, that has
    /// remembered one itself, and this is the one that counts: the keyboard goes back to the person's program.
    pub fn keep_before(&mut self) {
        let front = unsafe { GetForegroundWindow() }.0 as isize;
        if self.desk.has(front) {
            return;
        }
        let other = self.desks_mut().find(|d| d.has(front));
        let before = match other {
            Some(d) => d.typing.before.take(),
            None => (front != 0).then_some(front),
        };
        self.desk.typing.before = before;
    }

    /// Give the keyboard to this panel.
    pub fn front(&mut self, view: usize) {
        let v = &self.desk.views[view];
        unsafe {
            let _ = SetForegroundWindow(v.input().0);
            let _ = SetFocus(Some(v.input().0));
        }
        v.settle_down();
        if v.layer() == Layer::Desktop {
            self.pile = true;
            // Explorer may take the desktop down for it, and there is no news about our own windows.
            self.follow_desktop();
        }
    }

    /// A panel of this skin is in use. When another skin was used last, this one comes above it, as far as the
    /// layers allow. Within a skin nothing changes places.
    pub fn come_up(&mut self, view: usize) {
        let newest = self.skins().all(|d| d.used <= self.desk.used);
        if self.desk.own || newest {
            return;
        }
        self.uses += 1;
        self.desk.used = self.uses;
        match self.desk.views[view].layer() {
            Layer::Desktop => self.pile = true,
            Layer::Normal => self.desk.views[view].raise(),
            Layer::Top => {
                let mut its: Vec<&View> =
                    self.desk.views.iter().filter(|v| v.layer() == Layer::Top).collect();
                its.sort_by_key(|v| v.since);
                its.iter().for_each(|v| v.raise());
            }
        }
        self.risen = true;
    }

    /// Put the panels on the desktop in order: the skin used last on top of the others. They are below all other windows,
    /// or above them while Windows shows the desktop.
    pub fn pile_up(&mut self) {
        if !self.pile {
            return;
        }
        // There may be a first panel on the desktop now, or none any more.
        self.look_at_desktop();
        self.pile = false;
        let mut all: Vec<(u64, &View)> =
            self.skins().flat_map(|d| d.views.iter().map(|v| (d.used, v))).collect();
        all.retain(|(_, v)| v.layer() == Layer::Desktop && v.shown());
        all.sort_by_key(|(used, v)| std::cmp::Reverse((*used, v.since)));
        // Each goes below or above everything that is there, so the last one ends at the bottom or at the top.
        if self.desktop.lifted() {
            all.iter().rev().for_each(|(_, v)| v.stand_up());
        } else {
            all.iter().for_each(|(_, v)| v.settle_down());
        }
    }

    /// A panel that takes the keyboard is in use, so nobody else gets it yet.
    pub fn keyed(&self) -> bool {
        self.desk.views.iter().any(|v| self.wants_keys(v) && in_front(v))
    }

    /// After each new picture: panels that were just opened, and things that are gone.
    pub fn follow_keys(&mut self) {
        let open: Vec<String> =
            self.desk.views.iter().filter(|v| self.wants_keys(v)).map(|v| v.key.clone()).collect();
        // What is open from the start does not take the keyboard away from anybody.
        let had = self.desk.typing.had.replace(open.clone());
        let new = open.into_iter().find(|k| had.as_ref().is_some_and(|h| !h.contains(k)));
        if let Some(i) = new.and_then(|k| self.desk.views.iter().position(|v| v.key == k)) {
            self.take_keys(i);
            let first = self.desk.views[i].scene.as_ref().and_then(|s| {
                stops(s)
                    .into_iter()
                    .find(|n| matches!(n.says, Some((Role::Field(_), _))))
                    .map(|n| n.key.clone())
            });
            if let Some(key) = first {
                self.type_in(&key);
                self.desk.typing.with_panel = true;
            }
        }
        if let Some(at) = &self.desk.session.at {
            let there = |v: &View| v.scene.as_ref().is_some_and(|s| s.open && s.body.find(at).is_some());
            if !self.desk.views.iter().any(there) {
                self.desk.session.at = None;
                self.desk.changed = true;
            }
        }
    }

    /// A key in a panel that takes the keyboard. False: it is for the text field.
    pub fn steer(&mut self, window: isize, key: u16, held: Held) -> bool {
        let Some(i) = self.desk.views.iter().position(|v| v.is_input(window)) else { return false };
        if !self.wants_keys(&self.desk.views[i]) {
            return false;
        }
        if self.keyed_in(i, key, held) {
            return true;
        }
        if held.alt {
            return false;
        }
        let (typing, shift) = (self.desk.session.focus.is_some(), held.shift);
        let at = self.desk.session.at.clone();
        let slider = at.as_ref().and_then(|k| Some((k.clone(), self.slider_at(k)?)));
        match (VIRTUAL_KEY(key), slider) {
            (VK_TAB, _) => self.go(i, shift),
            // A field that was gone to by hand is left first.
            (VK_ESCAPE, _) if typing && !self.desk.typing.with_panel => return false,
            (VK_ESCAPE, _) if self.desk.own && self.point(false) => {}
            // An ordinary window stays, and so does what is there from the start: nothing would bring it back.
            (VK_ESCAPE, _) if self.stays(i) => {
                (self.desk.session.at, self.desk.changed) = (None, true);
            }
            (VK_ESCAPE, _) => self.close_view(i),
            _ if typing => return false,
            (VK_LEFT | VK_DOWN | VK_RIGHT | VK_UP, Some((key_of, v))) => {
                let less = matches!(VIRTUAL_KEY(key), VK_LEFT | VK_DOWN);
                self.slide(&key_of, v + if less { -STEP } else { STEP });
            }
            (k @ (VK_LEFT | VK_DOWN | VK_RIGHT | VK_UP), None) if self.looks_into(i) => {
                self.look_on(i, matches!(k, VK_LEFT | VK_UP));
            }
            (VK_APPS, _) => self.menu_by_key(i),
            (VK_F10, _) if shift => self.menu_by_key(i),
            (k @ (VK_LEFT | VK_RIGHT), None) if self.branch(i, k == VK_RIGHT) => {}
            (_, None) if self.stride(i, key, held) => {}
            (VK_UP | VK_LEFT, None) => self.go(i, true),
            (VK_DOWN | VK_RIGHT, None) => self.go(i, false),
            (VK_SPACE, None) if self.types_a_name() || self.space(i) => {}
            (VK_RETURN | VK_SPACE, None) => {
                if let Some(k) = at.or_else(|| self.chosen_entry(i)) {
                    self.click(&k);
                }
            }
            _ => {}
        }
        true
    }

    fn stays(&self, view: usize) -> bool {
        let v = &self.desk.views[view];
        v.window || self.desk.live.skin().panels[v.panel].open
    }

    fn looks_into(&self, view: usize) -> bool {
        looks_on(self.desk.live.skin(), self.desk.views[view].panel)
    }

    /// Look into the next file of the list, or the one before, as far as the list shows them.
    fn look_on(&mut self, view: usize, back: bool) {
        let skin = self.desk.live.skin();
        let panel = &skin.panels[self.desk.views[view].panel].name;
        let from = self.desk.session.came_from(panel).and_then(|p| skin.panel(p));
        let mut shown = vec![];
        let list = self.desk.views.iter().find(|v| Some(v.panel) == from).and_then(|v| v.scene.as_ref());
        if let Some(s) = list {
            s.body.walk(&mut |n| shown.extend(n.app.filter(|id| shown.last() != Some(id))));
        }
        let key = self.desk.session.next_about(skin, panel, back, &shown);
        self.desk.changed = true;
        let list = key.and_then(|k| Some((self.desk.views.iter().position(|v| within(&k, &v.key))?, k)));
        if let Some((i, key)) = list {
            self.bring_into_sight(i, &key);
        }
    }

    /// What the skin wants from the Space key: at what the keyboard is at, or at the entry that was chosen last, or in
    /// the panel. False: nothing.
    fn space(&mut self, view: usize) -> bool {
        let (v, s) = (&self.desk.views[view], &self.desk.session);
        let (skin, Some(scene)) = (self.desk.live.skin(), &v.scene) else { return false };
        let at = s.at.as_deref().filter(|k| within(k, &v.key));
        let key =
            at.or_else(|| s.chosen_in(&skin.panels[v.panel].name).filter(|k| scene.body.find(k).is_some()));
        let Some(key) = space_at(skin, scene, key.unwrap_or(&v.key)) else { return false };
        self.fire(&key, Trigger::Space, Record::new())
    }

    /// To the next thing that can be used, or the one before.
    fn go(&mut self, view: usize, back: bool) {
        let Some(s) = &self.desk.views[view].scene else { return };
        let passed = self.passed(view);
        let all: Vec<&Node> = stops(s).into_iter().filter(|n| !passed(&n.key)).collect();
        let now = self.desk.session.focused().and_then(|k| all.iter().position(|n| n.key == k));
        let Some(n) = step(all.len(), now, back).map(|i| all[i]) else { return };
        let key = n.key.clone();
        self.bring_into_sight(view, &key);
        if self.field(&key).is_some() {
            self.type_in(&key);
        } else {
            self.desk.session.focus = None;
            self.desk.session.at = Some(key);
        }
        self.desk.typing.with_panel = false;
        self.desk.changed = true;
    }

    /// An arrow to the side in a tree. False: the keyboard is in none.
    fn branch(&mut self, view: usize, right: bool) -> bool {
        let Some(at) = self.desk.session.at.clone().filter(|k| within(k, &self.desk.views[view].key)) else {
            return false;
        };
        let Desk { session, live, .. } = &mut self.desk;
        match session.branch(live.skin(), &at, right) {
            None => return false,
            Some(Branch::To(key)) => {
                self.bring_into_sight(view, &key);
                self.desk.session.at = Some(key);
            }
            Some(Branch::Turned | Branch::Nothing) => {}
        }
        self.desk.changed = true;
        true
    }

    /// What scrolls around it moves until it can be seen.
    pub fn bring_into_sight(&mut self, view: usize, key: &str) {
        let Some(s) = &self.desk.views[view].scene else { return };
        let Some(touch) = s.body.find(key).map(|n| n.touch).or_else(|| self.unmade(s, key)) else { return };
        let around = crate::hand::around(Some(key.into()));
        let holder = around.iter().skip(1).find_map(|k| {
            let h = s.body.find(k)?;
            Some((k.clone(), h.touch, h.scroll.filter(|s| s.1 > 0.0)?))
        });
        if let Some((k, r, (gone, most))) = holder {
            let above = (r.y + AIR - touch.y).max(0.0);
            let below = (touch.bottom() + AIR - r.bottom()).max(0.0);
            self.desk.session.scrolls.insert(k, (gone - above + below).clamp(0.0, most));
        }
    }

    /// Where an entry of a long list is that is not among those on the screen.
    fn unmade(&self, s: &Scene, key: &str) -> Option<Rect> {
        let list = s.body.find(key.rsplit_once('/')?.0)?;
        let all = self.desk.session.shown_in(self.desk.live.skin(), &list.key);
        let rows = list.rows.as_ref()?;
        all.iter().take(rows.count).position(|e| e.0 == key).map(|i| rows.spot(i))
    }

    /// The entries of the list that follows what is typed in this field, by their keys, with the place of
    /// the one that is picked and the key of the list. `None`: there is no such list.
    fn followers(&self, field: &str) -> Option<(usize, String, Vec<String>, usize)> {
        let name = self.field(field)?;
        let view = self.desk.views.iter().position(|v| within(field, &v.key))?;
        let (mut lists, mut fields) = (vec![], 0);
        self.desk.views[view].scene.as_ref()?.body.walk(&mut |n| {
            let kind = n.part.map(|p| &self.desk.live.skin().parts[p].kind);
            match kind {
                Some(Kind::Field(_)) => fields += 1,
                Some(Kind::List { find: Some(f), each, .. }) => {
                    let its = n.kids.iter().filter(|k| k.part == Some(*each));
                    let all = match &n.rows {
                        Some(r) => {
                            let all = self.desk.session.shown_in(self.desk.live.skin(), &n.key);
                            all.into_iter().take(r.count).map(|e| e.0).collect()
                        }
                        None => its.map(|k| k.key.clone()).collect::<Vec<_>>(),
                    };
                    lists.push((f.as_str(), n.key.clone(), all));
                }
                _ => {}
            }
        });
        let finds: Vec<&str> = lists.iter().map(|l| l.0).collect();
        let (_, list, all) = lists.swap_remove(follower(&name, &finds, fields == 1)?);
        let at = self.desk.session.picks.get(&list).copied().unwrap_or(0).min(all.len().saturating_sub(1));
        Some((view, list, all, at))
    }

    /// An arrow in a search field goes to the next entry, or the one before.
    pub fn pick(&mut self, field: &str, back: bool) {
        let Some((view, list, all, at)) = self.followers(field) else { return };
        if let Some(to) = step(all.len(), Some(at), back) {
            self.desk.session.picks.insert(list, to);
            self.bring_into_sight(view, &all[to]);
            self.desk.changed = true;
        }
    }

    /// Enter in a search field clicks the entry that is picked. False: this is no search field.
    pub fn use_picked(&mut self, field: &str) -> bool {
        let Some((_, _, all, at)) = self.followers(field) else { return false };
        if let Some(key) = all.get(at) {
            self.click(key);
        }
        true
    }

    pub fn close_view(&mut self, view: usize) {
        let v = &self.desk.views[view];
        let (panel, screen, key) = (v.panel, v.screen.id, v.key.clone());
        let who = Who { panel, screen, key, app: None, event: Record::new() };
        self.run(&[Action::Panel(Switch::Off, panel)], &who);
    }
}

/// Which of these lists, by what they look for, a field moves in: the one that looks for its text. With only one field in the panel the first
/// list will do as well, because then a script gives it the letters, such as those after the ; of the launcher.
fn follower(field: &Name, finds: &[&str], alone: bool) -> Option<usize> {
    let Name::My(typed) = field else { return None };
    finds.iter().position(|f| f == typed).or((alone && !finds.is_empty()).then_some(0))
}

#[cfg(test)]
mod tests {
    use super::{follower, step};
    use reshell_skin::Name;

    #[test]
    fn a_field_moves_in_the_list_that_gets_its_letters() {
        let field = Name::My("search".into());
        assert_eq!(follower(&field, &["other", "search"], true), Some(1));
        // The launcher after a sign: a script takes the sign away and hands the rest on.
        assert_eq!(follower(&field, &["file"], true), Some(0));
        // It could belong to the other field.
        assert_eq!(follower(&field, &["file"], false), None);
        assert_eq!(follower(&field, &[], true), None);
        assert_eq!(follower(&Name::Item("name".into()), &["file"], true), None);
    }

    #[test]
    fn tab_goes_round() {
        assert_eq!(
            [step(3, None, false), step(3, Some(0), false), step(3, Some(2), false)],
            [Some(0), Some(1), Some(0)]
        );
        assert_eq!(
            [step(3, None, true), step(3, Some(0), true), step(3, Some(2), true)],
            [Some(2), Some(2), Some(1)]
        );
        assert_eq!([step(0, None, false), step(1, Some(0), true)], [None, Some(0)]);
    }
}
