//! How loud each program, output and microphone is, and which output and microphone are in use. And changing that, when the
//! person does so in a skin.
//!
//! Windows says when something is different, so nothing is asked again and again. Its calls come on threads of its own and only
//! ring here, see `ear`. The one thread of this module does all the looking, see `held`.
//!
//! Invariants:
//! - Nothing is changed but what [`Mixer`] is told to change, and only by an order of the person.
//! - Of a program only its name, its file and its numbers are known. What it plays is never heard.
//! - Our own changes of a volume are not told back: they would pull a slider away from under the hand.
mod ear;
mod held;
mod names;
pub mod once;
mod policy;

use crate::{Answer, Tell, Worker};
use held::Held;
use std::sync::mpsc::{Receiver, Sender};
use std::time::Duration;
use windows::Win32::System::Com::{COINIT_MULTITHREADED, CoInitializeEx};

/// Windows often says several things at once. They are looked at together after this time.
const TOGETHER: Duration = Duration::from_millis(40);

/// A program, an output or a microphone.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Voice {
    /// The file of a program, or what Windows calls a device.
    pub id: String,
    pub name: String,
    /// From 0 to 1.
    pub level: f32,
    pub muted: bool,
    /// The program plays something, or the device is in use.
    pub on: bool,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Mixed {
    /// By their names.
    pub programs: Vec<Voice>,
    pub outputs: Vec<Voice>,
    pub microphones: Vec<Voice>,
}

#[derive(Clone, Debug, PartialEq)]
enum Todo {
    Watch(bool),
    /// Programs or devices came or went.
    Look,
    /// One of those that are known is different now.
    Levels,
    Level(String, f32),
    Mute(String),
    Use(String),
    MuteMicrophone,
    NextOutput,
}

pub struct Mixer(Worker<Todo, Answer<Mixed>>);

impl Mixer {
    pub fn new(tell: impl Fn(Answer<Mixed>) + Send + 'static) -> Mixer {
        Mixer(Worker::new("mixer", work, Box::new(tell)))
    }
    pub fn watch(&mut self, on: bool) {
        if on || self.0.started() {
            self.0.send(Todo::Watch(on));
        }
    }
    /// How loud this one is from now on, from 0 to 1. Nothing is told about it, unless it did not work.
    pub fn level(&mut self, id: String, to: f32) {
        self.0.send(Todo::Level(id, to.clamp(0.0, 1.0)));
    }
    /// Mute this one, or let it be heard again.
    pub fn mute(&mut self, id: String) {
        self.0.send(Todo::Mute(id));
    }
    /// Use this output or microphone from now on.
    pub fn choose(&mut self, id: String) {
        self.0.send(Todo::Use(id));
    }
    /// Mute the microphone in use, or let it be heard again.
    pub fn mute_microphone(&mut self) {
        self.0.send(Todo::MuteMicrophone);
    }
    pub fn next_output(&mut self) {
        self.0.send(Todo::NextOutput);
    }
}

/// Without what something later makes pointless: a slider sends many levels, and only the last one counts.
fn needed(all: Vec<Todo>) -> Vec<Todo> {
    let mut out: Vec<Todo> = vec![];
    for t in all {
        match (out.last_mut(), &t) {
            (Some(Todo::Level(a, was)), Todo::Level(b, to)) if a == b => *was = *to,
            _ => out.push(t),
        }
    }
    out
}

/// The one after the one in use, in a ring. `None`: there is no other.
fn after(all: &[Voice]) -> Option<&Voice> {
    let now = all.iter().position(|v| v.on);
    let next = all.get(now.map_or(0, |i| (i + 1) % all.len()))?;
    (!next.on).then_some(next)
}

fn work(line: Receiver<Todo>, own: Sender<Todo>, tell: Tell<Answer<Mixed>>) {
    let _ = unsafe { CoInitializeEx(None, COINIT_MULTITHREADED) };
    let mut watching = false;
    let mut held: Option<Held> = None;
    let mut last: Option<Answer<Mixed>> = None;
    while let Ok(first) = line.recv() {
        if matches!(first, Todo::Look | Todo::Levels) {
            std::thread::sleep(TOGETHER);
        }
        let all: Vec<Todo> = std::iter::once(first).chain(line.try_iter()).collect();
        // `quiet`: nothing but what the person just pulled is different.
        let (mut look, mut quiet) = (false, true);
        for t in needed(all) {
            let by_hand = !matches!(t, Todo::Watch(_) | Todo::Look | Todo::Levels);
            if by_hand && held.is_none() {
                // Someone can click just before the panel closes.
                held = Held::new(None).ok();
            }
            let done = match (t, &held) {
                (Todo::Watch(on), _) => {
                    (watching, last) = (on, None);
                    (look, quiet) = (on, false);
                    true
                }
                (Todo::Look, _) => {
                    (look, quiet) = (true, false);
                    true
                }
                (Todo::Levels, _) | (_, None) => {
                    quiet = false;
                    true
                }
                (Todo::Level(id, to), Some(h)) => h.level(&id, to),
                (Todo::Mute(id), Some(h)) => {
                    quiet = false;
                    h.mute(&id)
                }
                (Todo::MuteMicrophone, Some(h)) => {
                    quiet = false;
                    h.mixed().microphones.iter().find(|m| m.on).is_none_or(|m| h.mute(&m.id))
                }
                (Todo::Use(id), Some(h)) => {
                    (look, quiet) = (true, false);
                    h.choose(&id)
                }
                (Todo::NextOutput, Some(h)) => {
                    (look, quiet) = (true, false);
                    after(&h.mixed().outputs).is_none_or(|o| h.choose(&o.id))
                }
            };
            // The skin shows what it was told to do, so it has to hear that it is not so.
            if !done {
                (last, quiet) = (None, false);
            }
        }
        if !watching {
            held = None;
            continue;
        }
        if look || held.is_none() {
            // The old one first, or its ears would go on ringing.
            drop(held.take());
        }
        let now = match &held {
            Some(h) => Ok(h.mixed()),
            None => Held::new(Some(&own)).map(|h| held.insert(h).mixed()),
        };
        let now = now.map_err(|e| format!("Windows does not say what plays (error {:#x})", e.code().0));
        if !quiet && last.as_ref() != Some(&now) {
            tell(now.clone());
        }
        last = Some(now);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_the_last_place_of_a_slider_counts() {
        let level = |id: &str, to| Todo::Level(id.into(), to);
        let all =
            vec![level("a", 0.1), level("a", 0.2), level("b", 0.3), Todo::Mute("a".into()), level("a", 0.4)];
        let left = vec![level("a", 0.2), level("b", 0.3), Todo::Mute("a".into()), level("a", 0.4)];
        assert_eq!(needed(all), left, "one program does not stand for another");
    }

    #[test]
    fn the_next_output_goes_round() {
        let one = |id: &str, on| Voice { id: id.into(), on, ..Default::default() };
        let next = |all: &[Voice]| after(all).map(|v| v.id.clone());
        assert_eq!(next(&[one("a", true), one("b", false)]).as_deref(), Some("b"));
        assert_eq!(next(&[one("a", false), one("b", true)]).as_deref(), Some("a"));
        assert_eq!(next(&[one("a", false)]).as_deref(), Some("a"), "none is in use");
        assert_eq!((next(&[one("a", true)]), next(&[])), (None, None));
    }
}
