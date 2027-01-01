//! Sliders and text fields: which value the part with a key sets, where a slider is, and pulling it. The edge of a side
//! that can be pulled (`pull = true`) counts as a slider for the keyboard and for screen readers.
use crate::act::event;
use crate::app::App;
use crate::hand::Hold;
use crate::region;
use reshell_skin::{Dial, Kind, Name, Scope, Trigger, Val, World, within};

impl App {
    fn kind(&self, key: &str) -> Option<&Kind> {
        let v = self.desk.views.iter().find(|v| within(key, &v.key))?;
        let part = v.scene.as_ref()?.body.find(key)?.part?;
        Some(&self.desk.live.skin().parts[part].kind)
    }
    /// The value that a slider sets.
    pub fn slider(&self, key: &str) -> Option<Name> {
        match self.kind(key)? {
            Kind::Slider(n) => Some(n.clone()),
            _ => None,
        }
    }
    /// Where a slider is, from 0 to 1.
    pub fn slider_at(&self, key: &str) -> Option<f64> {
        if let Some((s, width)) = self.seam(key) {
            return Some(s.share(width) as f64);
        }
        let name = self.slider(key)?;
        // Not from the share of the skin, which is rounded for drawing.
        if Dial::of(&name).is_none() {
            let v = self.desk.session.by_hand(self.desk.live.skin(), key, &name);
            return Some(v.and_then(Val::number).unwrap_or(0.0));
        }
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
        let session = &self.desk.session;
        let scope = Scope {
            world: &world,
            my: &session.my,
            ask: &session.ask,
            fed: &session.fed,
            item: None,
            more: 0,
        };
        Some(name.get(&scope).number().unwrap_or(0.0) / 100.0)
    }
    /// The value that a text field sets.
    pub fn field(&self, key: &str) -> Option<Name> {
        match self.kind(key)? {
            Kind::Field(n) => Some(n.clone()),
            _ => None,
        }
    }

    pub fn slide(&mut self, key: &str, to: f64) {
        if let Some((s, _)) = self.seam(key) {
            return self.widen(&s, s.width(to as f32));
        }
        let Some(name) = self.slider(key) else { return };
        if let Some(d) = Dial::of(&name) {
            let held = matches!(self.desk.hold, Hold::Slider(_));
            if (held || self.allowed()) && self.turn(d, to) {
                self.fire(key, Trigger::Slide, event(&[("value", to.clamp(0.0, 1.0))]));
            }
            return;
        }
        let to = (to.clamp(0.0, 1.0) * 1000.0).round() / 1000.0;
        if self.sets_voice(key, &name) {
            let held = matches!(self.desk.hold, Hold::Slider(_));
            if self.slide_voice(key, &name, to, held) {
                self.fire(key, Trigger::Slide, event(&[("value", to)]));
            }
            return;
        }
        if self.desk.session.set_by_hand(self.desk.live.skin(), key, &name, Val::Num(to)) {
            self.desk.changed = true;
            self.fire(key, Trigger::Slide, event(&[("value", to)]));
        }
    }
}
