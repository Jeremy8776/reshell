//! Volume, brightness, network, Wi-Fi, Bluetooth and power: watching them while an open panel shows them, and changing
//! them when the person has allowed the skin to.
//!
//! Each has a thread of its own that starts with the first question, because a screen or a radio can take
//! long to answer. They send [`News`]. A change is shown at once, before the computer has carried it out.
mod address;
mod energy;
pub mod light;
mod net;
mod power;
mod sound;
mod tray;

use crate::app::App;
use crate::desk::Desk;
use crate::events::{Event, post};
use crate::menu;
use crate::permit::Wish;
pub use energy::read_again as read_battery;
use reshell_skin::{Address, Dial, Energy, Level, Needs, Network, Order, Toggle};
use std::sync::mpsc::{Receiver, Sender, channel};
pub use tray::{Seen, Todo as TrayOrder};

/// What the computer says.
#[derive(Clone, Debug, PartialEq)]
pub enum News {
    Sound {
        volume: Option<u8>,
        muted: Option<bool>,
    },
    /// The output for sound that is in use now.
    Output(Option<String>),
    /// The lasting names of the screens that answer, the main one first, and their levels.
    Light(light::Levels),
    /// How bright they were before the layout with this number.
    LitBefore(u32, light::Levels),
    Network(Network),
    Address(Address),
    Radios {
        wifi: Option<bool>,
        bluetooth: Option<bool>,
    },
    /// Without the mode, which comes by itself.
    Energy(Energy),
    Mode(&'static str),
}

/// Who shows any of it.
const CONCERNS: fn(&Needs) -> bool =
    |n| n.sound || n.brightness || n.network || n.address || n.radios || n.energy;

fn tell(n: News) {
    post(Event::Control(n));
}

/// A thread that starts with the first thing there is to do.
pub struct Worker<T: 'static> {
    name: &'static str,
    /// Gets a way to leave messages for itself, for the callbacks of Windows.
    work: fn(Receiver<T>, Sender<T>),
    line: Option<Sender<T>>,
}

impl<T: Send + 'static> Worker<T> {
    fn new(name: &'static str, work: fn(Receiver<T>, Sender<T>)) -> Worker<T> {
        Worker { name, work, line: None }
    }
    pub fn send(&mut self, what: T) {
        if self.line.is_none() {
            let ((tx, rx), work) = (channel(), self.work);
            let own = tx.clone();
            let made = std::thread::Builder::new().name(self.name.into()).spawn(move || work(rx, own));
            self.line = made.ok().map(|_| tx);
        }
        if let Some(l) = &self.line {
            let _ = l.send(what);
        }
    }
}

pub struct Hub {
    /// What is being watched.
    now: Needs,
    sound: Worker<sound::Todo>,
    pub light: Worker<light::Todo>,
    pub lights: light::Lights,
    net: Worker<net::Todo>,
    pub tray: Worker<tray::Todo>,
    energy: energy::Watch,
    pub sources: crate::sources::Sources,
}

impl Default for Hub {
    fn default() -> Hub {
        Hub {
            now: Needs::default(),
            sound: Worker::new("sound", sound::work),
            light: Worker::new("light", light::work),
            lights: Default::default(),
            net: Worker::new("net", net::work),
            tray: Worker::new("tray", tray::work),
            energy: Default::default(),
            sources: Default::default(),
        }
    }
}

impl Hub {
    /// Watch this for all skins together, and nothing else.
    pub fn watch(&mut self, n: Needs) {
        if n.sound != self.now.sound {
            self.sound.send(sound::Todo::Watch(n.sound));
        }
        let net = |n: &Needs| (n.network, n.address, n.radios);
        if net(&n) != net(&self.now) {
            let (network, address, radios) = net(&n);
            self.net.send(net::Todo::Watch { network, address, radios });
        }
        if n.tray != self.now.tray {
            self.tray.send(tray::Todo::Watch(n.tray));
        }
        if n.energy != self.now.energy {
            self.energy.set(n.energy);
        }
        self.now = n;
    }
    /// Screens do not say when someone uses their own buttons, so they are asked each time a panel opens.
    pub fn look_at_light(&mut self) {
        self.light.send(light::Todo::Read);
    }
}

impl Desk {
    /// What its open panels want to know. Scripts can look at any time.
    fn watches(&self) -> Needs {
        if !self.visible() {
            return Needs::default();
        }
        let skin = self.live.skin();
        let open = (0..skin.panels.len()).filter(|p| self.session.is_open(skin, *p));
        let mut n = skin.needs_of(open);
        self.live.scripts().values().for_each(|s| n.add(reshell_script::needs(s)));
        n
    }
}

impl App {
    /// What the open panels of the desk at hand show now. All desks together are watched, in `readings.rs`.
    pub fn follow_controls(&mut self) {
        // The control panel shows none of this.
        if self.desk.own {
            return;
        }
        let feeding = self.desk.shown_sources();
        if feeding != self.desk.feeding {
            self.desk.feeding = feeding;
            // It may show more now than it was told until now.
            self.hear(None);
        }
        let n = self.desk.watches();
        let was = std::mem::replace(&mut self.desk.watched, n);
        if n.programs && !was.programs {
            self.programs.read();
        }
        if n.brightness && !was.brightness {
            self.hub.look_at_light();
        }
        if n.programs {
            self.ask_icons();
        }
        if self.desk.feeding.iter().any(|f| !f.places.is_empty()) {
            self.ask_file_icons();
        }
        self.ask_thumbnails();
        if n.tray && !was.tray {
            self.learn_tray();
        }
    }

    pub fn control_news(&mut self, n: News) {
        let n = match n {
            News::Light(levels) => {
                self.hub.lights.learn(levels);
                self.show_light();
                return self.look_again(|n| n.brightness);
            }
            News::LitBefore(turn, was) => return self.lit_before(turn, was),
            n => n,
        };
        let mut c = self.data.controls.clone();
        match n {
            News::Sound { volume, muted } => (c.volume, c.muted) = (volume, muted),
            News::Output(o) => c.output = o,
            News::Light(_) | News::LitBefore(..) => {}
            News::Network(n) => c.network = Some(n),
            News::Address(a) => c.address = a,
            News::Radios { wifi, bluetooth } => (c.wifi, c.bluetooth) = (wifi, bluetooth),
            News::Energy(e) => c.energy = Energy { mode: c.energy.mode, ..e },
            News::Mode(m) => c.energy.mode = Some(m),
        }
        if c != self.data.controls {
            self.data.controls = c;
            self.look_again(CONCERNS);
        }
    }

    /// Whether the person allows what the skin asks for. The first time that is a question.
    pub fn allowed(&mut self) -> bool {
        self.allowed_by(false)
    }
    /// `by_itself`: the skin wants it without a click.
    pub fn allowed_by(&mut self, by_itself: bool) -> bool {
        let asks = self.desk.live.skin().asks.clone();
        // One that asks for nothing has nothing to be allowed.
        !asks.nothing() && self.may(Wish::Skin(asks), by_itself)
    }

    /// Whether they have allowed it already.
    pub fn has_leave(&self) -> bool {
        self.desk.permits.said(&Wish::Skin(self.desk.live.skin().asks.clone())) == Ok(Some(true))
    }

    /// Do it, if the person allows it.
    pub fn control(&mut self, o: Order) {
        // The file was checked for this. It costs nothing to be sure.
        if self.desk.live.skin().asks.cover(o) && self.allowed() {
            self.do_order(o);
        }
    }

    /// The same without asking. A slider that is being pulled has asked already.
    pub fn do_order(&mut self, o: Order) {
        let c = &mut self.data.controls;
        match o {
            Order::Turn(Dial::Volume, to) => {
                let Some(now) = c.volume.map(|v| to.from(v)) else { return };
                c.volume = Some(now);
                self.hub.sound.send(sound::Todo::Volume(now));
                // As the volume keys of Windows do it: whoever turns it up wants to hear something.
                if c.muted == Some(true) && now > 0 {
                    c.muted = Some(false);
                    self.hub.sound.send(sound::Todo::Mute(false));
                }
            }
            Order::Turn(Dial::Brightness, to) => {
                let Some(now) = c.brightness.map(|v| to.from(v)) else { return };
                let todo = self.hub.lights.turn(now);
                self.hub.light.send(todo);
                self.show_light();
            }
            Order::Flip(t, s) => {
                let is = match t {
                    Toggle::Muted => &mut c.muted,
                    Toggle::Wifi => &mut c.wifi,
                    Toggle::Bluetooth => &mut c.bluetooth,
                };
                // What is not there cannot be switched.
                let Some(was) = *is else { return };
                let on = s.apply(was);
                if on == was || !self.desk.permits.not_too_often() {
                    return;
                }
                *is = Some(on);
                match t {
                    Toggle::Muted => self.hub.sound.send(sound::Todo::Mute(on)),
                    Toggle::Wifi => self.hub.net.send(net::Todo::Switch { wifi: true, on }),
                    Toggle::Bluetooth => self.hub.net.send(net::Todo::Switch { wifi: false, on }),
                }
            }
            Order::Page(address) => self.open(address),
            Order::Media(m) => self.press_media(m),
            Order::Power(p) => {
                if let Err(e) = power::ask(self.control.0, p) {
                    menu::tell(self.control.0, &e);
                }
            }
        }
        self.look_again(CONCERNS);
    }

    /// A slider that turns something on the computer was moved. `to` is from 0 to 1.
    pub fn turn(&mut self, d: Dial, to: f64) -> bool {
        let to = (to.clamp(0.0, 1.0) * 100.0).round() as u8;
        let c = &self.data.controls;
        let now = match d {
            Dial::Volume => c.volume,
            Dial::Brightness => c.brightness,
        };
        if now.is_none_or(|n| n == to) {
            return false;
        }
        self.do_order(Order::Turn(d, Level::To(to)));
        true
    }
}

/// The last of these in a row that has been waiting. A slider sends many, and only the last one counts.
fn latest<T: Same>(first: T, line: &Receiver<T>) -> Vec<T> {
    let mut out = vec![first];
    for t in line.try_iter() {
        match out.last_mut() {
            Some(l) if l.same(&t) => *l = t,
            _ => out.push(t),
        }
    }
    out
}

/// Whether a later message makes an earlier one pointless.
trait Same {
    fn same(&self, later: &Self) -> bool;
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_the_last_place_of_a_slider_counts() {
        use light::Todo::{Read, Set};
        let (tx, rx) = channel();
        let one = Some(7);
        let all = [Set(None, 2), Set(None, 3), Read, Set(None, 4), Set(None, 5), Set(one, 6), Set(one, 7)];
        all.into_iter().for_each(|t| tx.send(t).unwrap());
        let left = [Set(None, 3), Read, Set(None, 5), Set(one, 7)];
        assert_eq!(latest(Set(None, 1), &rx), left, "one screen does not stand for another");
    }
}
