//! Tells the person when there is a newer Reshell, and brings them to its page. It changes nothing itself: the person
//! downloads the new ZIP file and extracts it.
//!
//! - Nothing goes out before the person has said yes once, or has clicked "Check now".
//! - The start does not wait for it: the first question comes a while later, and the answer on a thread of its own.
//! - Offline, asked too often, or an odd answer: nobody hears of it, unless they have just clicked "Check now".
//! - A version is offered until the person says "Not now", which holds until Reshell starts again, or "Skip this version",
//!   which holds for good. A still newer one is offered again.
//!
//! `version.rs` compares, `answer.rs` knows GitHub, `prompt.rs` has the window. What is decided here is in [`Updates`],
//! which knows nothing of windows. The page in the control panel is `own/version.toml`.
mod answer;
mod prompt;
mod version;

pub use version::Version;

use crate::app::App;
use crate::desk::Desk;
use crate::events::{Event, post};
use crate::home;
use crate::menu;
use crate::settings::Settings;
use crate::words::{self, say};
use answer::{Heard, Place};
use reshell_skin::{Record, Val};
use reshell_sources::{Found, Trouble};
use std::time::Duration;

/// The timer until the next question.
pub const UPDATE: usize = 15;
/// After the start. By then the skins are there and there is a connection.
const FIRST: Duration = Duration::from_secs(20);

/// What the buttons in the control panel order.
#[cfg(test)]
pub const ORDERS: [&str; 4] = ["update_check", "update_daily", "update_page", "update_skip"];

/// An answer of GitHub, on its way to the main thread.
pub type Answer = Result<Found, Trouble>;

/// What the window in the corner is about.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Offer {
    /// Whether Reshell may look at all.
    May,
    Newer(Version),
}

/// The last thing that is known.
#[derive(Clone, Debug, Default, PartialEq)]
enum Known {
    #[default]
    Nothing,
    Newest,
    Newer(Version),
    /// Only after "Check now".
    Failed(String),
}

#[derive(Default)]
pub struct Updates {
    /// `None`: the person has not said yet.
    allowed: Option<bool>,
    skip: Option<Version>,
    /// "Not now" was said to this one.
    later: Option<Version>,
    known: Known,
    /// A question is on its way.
    asking: bool,
    /// Somebody waits for its answer.
    by_hand: bool,
    pub prompt: Option<Box<Desk>>,
}

impl Updates {
    fn of(s: &Settings) -> Updates {
        Updates { allowed: s.look_for_updates, skip: s.skip_version, ..Default::default() }
    }

    /// Knows of a newer version, for the tests of the control panel.
    #[cfg(test)]
    pub fn with_newer() -> Updates {
        Updates { allowed: Some(true), known: Known::Newer(Version::mine()), ..Default::default() }
    }

    fn newer(&self) -> Option<Version> {
        if let Known::Newer(v) = self.known { Some(v) } else { None }
    }

    /// An answer has come. When to ask again, and what to offer now.
    fn heard(&mut self, heard: Heard) -> (Option<Duration>, Option<Offer>) {
        let by_hand = std::mem::take(&mut self.by_hand);
        self.asking = false;
        let again = (self.allowed == Some(true)).then(|| heard.rest());
        self.known = match heard {
            Heard::Newer(v) => Known::Newer(v),
            Heard::Nothing => Known::Newest,
            Heard::Failed(why, _) if by_hand => Known::Failed(why),
            // What was known before still holds.
            Heard::Failed(..) => return (again, None),
        };
        // Whoever has clicked "Check now" reads it there.
        let quiet = by_hand || self.allowed != Some(true);
        let offer = self.newer().filter(|v| !quiet && ![self.skip, self.later].contains(&Some(*v)));
        (again, offer.map(Offer::Newer))
    }

    fn text(&self) -> String {
        let mine = env!("CARGO_PKG_VERSION");
        let known = match &self.known {
            _ if self.by_hand => say!("This is Reshell {version}. Asking GitHub...", version = mine),
            Known::Nothing => say!("This is Reshell {version}.", version = mine),
            Known::Newest => {
                say!("This is Reshell {version}, and there is no newer version.", version = mine)
            }
            Known::Failed(why) => {
                let why = words::of(why);
                say!(
                    "This is Reshell {version}. Nobody knows if there is a newer one: {why}.",
                    version = mine,
                    why = why
                )
            }
            Known::Newer(v) => {
                let out = say!("Reshell {new} is out, and this is {version}.", new = v, version = mine);
                let skipped = (self.skip == Some(*v)).then(|| say!("You have skipped it."));
                [Some(out), skipped, Some(words::of(prompt::REPLACES))]
                    .into_iter()
                    .flatten()
                    .collect::<Vec<_>>()
                    .join(" ")
            }
        };
        let daily = match self.allowed {
            Some(true) => say!("Reshell asks GitHub once a day."),
            _ => say!("Reshell asks GitHub only when you click \"Check now\"."),
        };
        let nothing = say!("The question says nothing about you or this computer.");
        format!("{known}\n\n{daily} {nothing}")
    }

    /// It asks once a day.
    pub fn daily(&self) -> bool {
        self.allowed == Some(true)
    }

    /// What the page in the control panel shows.
    pub fn values(&self) -> Record {
        let newer = self.newer();
        Record::from([
            ("update_text".into(), Val::Text(self.text())),
            ("update_newer".into(), Val::Flag(newer.is_some())),
            ("update_skipped".into(), Val::Flag(newer.is_some() && newer == self.skip)),
        ])
    }
}

fn place() -> Place {
    Place::new(home::trying_out(), std::env::var(answer::STAND_IN).ok())
}

impl App {
    /// Reshell has started with these settings.
    pub fn begin_updates(&mut self, s: &Settings) {
        self.updates = Updates::of(s);
        if self.updates.allowed != Some(false) {
            self.look_for_updates_in(FIRST);
        }
    }

    fn look_for_updates_in(&self, time: Duration) {
        self.timer(UPDATE, time.as_millis().min(0x7fff_ffff) as u32);
    }

    /// The time has come.
    pub fn update_due(&mut self) -> windows::core::Result<()> {
        self.stop(UPDATE);
        match self.updates.allowed {
            None => self.offer(Offer::May)?,
            Some(true) => self.ask_for_update(false),
            Some(false) => {}
        }
        Ok(())
    }

    fn ask_for_update(&mut self, by_hand: bool) {
        self.updates.by_hand |= by_hand;
        if std::mem::replace(&mut self.updates.asking, true) {
            return;
        }
        let tell = |a| post(Event::Update(Box::new(a)));
        let failed = |why: String| tell(Err(Trouble::from(why)));
        match place().question().map(|q| reshell_sources::ask_once(q, tell)) {
            Ok(true) => {}
            Ok(false) => failed("Windows has no room for the question".into()),
            Err(e) => failed(e),
        }
    }

    pub fn update_heard(&mut self, answer: Answer) -> windows::core::Result<()> {
        let (again, offer) = self.updates.heard(Heard::read(answer, Version::mine()));
        self.news_for_panel = true;
        if let Some(time) = again {
            self.look_for_updates_in(time);
        }
        offer.map_or(Ok(()), |o| self.offer(o))
    }

    /// Whether to ask once a day. False when that cannot be kept, and the person knows.
    fn allow_updates(&mut self, on: bool) -> bool {
        let kept = self.keep_for_updates(|s| s.look_for_updates = Some(on));
        if kept {
            self.updates.allowed = Some(on);
            self.stop(UPDATE);
        }
        kept
    }

    fn keep_for_updates(&mut self, set: impl FnOnce(&mut Settings)) -> bool {
        let done = self.takeover.settings().and_then(|mut s| {
            set(&mut s);
            self.takeover.write(&s)
        });
        done.map_err(|e| menu::tell(self.control.0, &e)).is_ok()
    }

    /// Do what was clicked, here or in the control panel. False: it was about something else.
    pub fn obey_update(&mut self, order: &str) -> bool {
        let newer = self.updates.newer();
        match order {
            "update_check" => self.ask_for_update(true),
            "update_daily" => {
                let on = self.updates.allowed != Some(true);
                if self.allow_updates(on) && on {
                    self.ask_for_update(true);
                }
                self.end_offer();
            }
            "update_yes" => {
                if self.allow_updates(true) {
                    self.ask_for_update(false);
                }
                self.end_offer();
            }
            "update_no" => {
                self.allow_updates(false);
                self.end_offer();
            }
            "update_page" => {
                newer.into_iter().for_each(|v| self.open_own(&place().page(v)));
                self.updates.later = newer;
                self.end_offer();
            }
            "update_later" => {
                self.updates.later = newer;
                self.end_offer();
            }
            "update_skip" => {
                if self.keep_for_updates(|s| s.skip_version = newer) {
                    self.updates.skip = newer;
                }
                self.end_offer();
            }
            _ => return false,
        }
        self.news_for_panel = true;
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn v(s: &str) -> Option<Version> {
        Version::parse(s)
    }
    fn newer(s: &str) -> Heard {
        Heard::Newer(v(s).unwrap())
    }
    fn failed() -> Heard {
        Heard::Failed("No connection".into(), Duration::from_secs(3600))
    }
    fn on() -> Updates {
        Updates { allowed: Some(true), asking: true, ..Default::default() }
    }

    #[test]
    fn a_version_is_offered_until_the_person_has_said_something() {
        let offer = |u: &mut Updates, s: &str| u.heard(newer(s)).1;
        let mut u = on();
        assert_eq!(offer(&mut u, "0.2.0"), v("0.2.0").map(Offer::Newer));
        assert!(!u.asking);
        assert_eq!(offer(&mut u, "0.2.0"), v("0.2.0").map(Offer::Newer));
        u.later = v("0.2.0");
        assert_eq!(offer(&mut u, "0.2.0"), None);
        assert_eq!(offer(&mut u, "0.3.0"), v("0.3.0").map(Offer::Newer));
        u.skip = v("0.3.0");
        assert_eq!(offer(&mut u, "0.3.0"), None);
        assert_eq!(offer(&mut u, "0.3.1"), v("0.3.1").map(Offer::Newer));
        assert_eq!(u.heard(Heard::Nothing), (Some(Duration::from_secs(24 * 3600)), None));
    }

    #[test]
    fn a_failure_is_told_only_to_somebody_who_waits() {
        let mut u = on();
        u.heard(newer("0.2.0"));
        let before = u.known.clone();
        assert_eq!(u.heard(failed()), (Some(Duration::from_secs(3600)), None));
        assert_eq!(u.known, before);
        u.by_hand = true;
        assert_eq!(u.heard(failed()).1, None);
        assert!(u.text().contains("No connection") && !u.by_hand);
    }

    #[test]
    fn without_a_yes_there_is_one_question_and_no_other() {
        for allowed in [None, Some(false)] {
            let mut u = Updates { allowed, by_hand: true, ..on() };
            assert_eq!(u.heard(newer("0.2.0")), (None, None));
            // The page has it all the same.
            assert!(u.values()["update_newer"].holds() && u.text().contains("0.2.0 is out"));
            // Switched off while the question was on its way.
            let mut u = Updates { allowed, ..on() };
            assert_eq!(u.heard(newer("0.2.0")), (None, None));
        }
    }

    #[test]
    fn the_page_says_that_skins_are_replaced_and_what_was_skipped() {
        let mut u = on();
        assert!(!u.text().contains("replaces") && u.text().contains(env!("CARGO_PKG_VERSION")));
        u.known = Known::Newer(v("0.2.0").unwrap());
        assert!(u.text().contains("replaces the skins") && !u.text().contains("skipped"));
        assert!(!u.values()["update_skipped"].holds());
        u.skip = v("0.2.0");
        assert!(u.text().contains("skipped") && u.values()["update_skipped"].holds());
    }
}
