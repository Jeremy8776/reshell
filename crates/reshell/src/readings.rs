//! What is read from the computer all the time: the clock, and how busy it is. It is read once for all skins, only
//! what somebody shows, and nothing while no panel can be seen.
use crate::app::{App, CLOCK, LOAD};
use crate::load;
use crate::region;
use reshell_skin::{ClockStep, Needs, until_next};

/// The first processor load needs two readings.
const SECOND_LOOK_MS: u32 = 400;

/// What is being read now.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Reads {
    clock: Option<ClockStep>,
    cpu: bool,
    memory: bool,
    pub language: bool,
    pub screens: bool,
    identity: bool,
    /// These two go on with the clock.
    uptime: bool,
    left: bool,
    /// Milliseconds between two looks at the processor and the memory.
    every: u32,
}

impl Reads {
    /// For the skins that can be seen: what each needs, and how often it wants the load.
    fn of(all: impl Iterator<Item = (Needs, f32)>) -> Reads {
        let mut n = Needs::default();
        let mut every = f32::INFINITY;
        for (its, seconds) in all {
            n.add(its);
            if its.load() {
                // Whoever wants it most often counts. The others get it more often than they asked for.
                every = every.min(seconds);
            }
        }
        let every = if n.load() { (every * 1000.0) as u32 } else { 0 };
        Reads {
            clock: n.clock,
            cpu: n.cpu,
            memory: n.memory,
            language: n.language,
            screens: n.screens,
            identity: n.identity,
            uptime: n.uptime,
            left: n.left,
            every,
        }
    }
}

impl App {
    /// After each new picture: begin and stop reading. True: there is something new to show.
    pub fn follow_readings(&mut self) -> bool {
        let seen = || self.desks().filter(|d| d.visible());
        let mut now = Reads::of(seen().map(|d| (d.needs, d.live.skin().load_every)));
        // What is today is something else after midnight.
        let days = seen().any(|d| d.feeding.iter().any(|f| f.span.is_some()));
        now.clock = now.clock.or(days.then_some(ClockStep::Minute));
        let mut watched = Needs::default();
        seen().for_each(|d| watched.add(d.watched));
        self.hub.watch(watched);
        self.follow_sources();
        let old = std::mem::replace(&mut self.reads, now);
        if (now.clock, now.uptime, now.left) != (old.clock, old.uptime, old.left) {
            self.start_clock();
        }
        if now.language != old.language {
            self.follow_language(now.language);
        }
        if now.identity {
            self.learn_identity();
        }
        if now.screens && !old.screens {
            self.learn_screens();
        }
        if (now.cpu, now.memory, now.every) != (old.cpu, old.memory, old.every) {
            if now.every > 0 {
                self.read_load();
                self.timer(LOAD, SECOND_LOOK_MS);
            } else {
                self.stop(LOAD);
            }
        }
        now != old
    }

    pub fn start_clock(&mut self) {
        match self.reads.clock {
            Some(step) => {
                let before = std::mem::replace(&mut self.data.time, load::time());
                if self.reads.uptime {
                    self.data.uptime = Some(region::uptime());
                }
                // A clock with seconds has no reason to ask each time.
                if self.reads.left && before.minute != self.data.time.minute {
                    crate::controls::read_battery();
                }
                self.hear(None);
                self.follow_day();
                self.look_again(|n| n.clock.is_some());
                self.timer(CLOCK, until_next(&self.data.time, step) + 2);
            }
            None => self.stop(CLOCK),
        }
    }

    /// The timer went off.
    pub fn load_again(&mut self) {
        self.read_load();
        match self.reads.every {
            0 => self.stop(LOAD),
            ms => self.timer(LOAD, ms),
        }
    }

    fn read_load(&mut self) {
        let mut d = self.data.clone();
        if self.reads.cpu {
            d.cpu = self.cpu.read().or(d.cpu);
        }
        if self.reads.memory {
            d.memory = load::memory();
        }
        if d != self.data {
            self.data = d;
            self.look_again(Needs::load);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn skins_share_what_is_read() {
        let need = |clock, cpu, memory| Needs { clock, cpu, memory, ..Default::default() };
        let nothing = Reads::of([(need(None, false, false), 0.5)].into_iter());
        assert_eq!(nothing, Reads::default());
        let all = [
            (need(Some(ClockStep::Minute), true, false), 2.0),
            (need(Some(ClockStep::Second), false, false), 0.5),
            (need(None, false, true), 5.0),
        ];
        let got = Reads::of(all.into_iter());
        // The one with 0.5 shows no load, so it does not count for that.
        assert_eq!(
            got,
            Reads {
                clock: Some(ClockStep::Second),
                cpu: true,
                memory: true,
                every: 2000,
                ..Default::default()
            }
        );
    }
}
