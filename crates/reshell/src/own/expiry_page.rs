//! The choice in the settings of when a notification goes away by itself: never, or after a time. The crate `sources` does the rest.
//!
//! Invariant: it is off until the person chooses a time, because what is dismissed is gone from Windows' own notification centre too.
use super::facts::text;
use crate::app::App;
use crate::words::{self, say};
use reshell_skin::{Record, Val, Who};

pub const ORDERS: [&str; 1] = ["expiry"];
/// In minutes. Any other time can stand in the file of the settings, and is then a choice as well.
const TIMES: [u16; 5] = [10, 60, 4 * 60, 12 * 60, 24 * 60];

fn name(minutes: u16) -> String {
    match minutes {
        1 => say!("1 minute"),
        60 => say!("1 hour"),
        1440 => say!("1 day"),
        n if n % 1440 == 0 => say!("{n} days", n = n / 1440),
        n if n % 60 == 0 => say!("{n} hours", n = n / 60),
        n => say!("{n} minutes", n = n),
    }
}

/// Why none goes by itself although a time is chosen. Nobody else may say so, when no skin shows notifications.
pub fn refused(chosen: Option<u16>) -> Option<String> {
    chosen.and_then(|_| reshell_sources::notices_refused())
}

/// The buttons, and what is said above them. `refused`: see above.
pub fn values(chosen: Option<u16>, refused: Option<&str>) -> Record {
    let mut times = TIMES.to_vec();
    times.extend(chosen.filter(|c| !TIMES.contains(c)));
    times.sort();
    let one = |t: Option<u16>| {
        Record::from([
            ("id".into(), text(t.unwrap_or(0).to_string())),
            ("name".into(), text(t.map_or_else(|| say!("Never"), name))),
            ("active".into(), Val::Flag(t == chosen)),
        ])
    };
    let says = match chosen {
        Some(_) if refused.is_some() => {
            let why = words::of(refused.unwrap_or_default());
            say!("None goes by itself now. {why}.", why = why)
        }
        None => say!("They stay until you dismiss them, or until Windows does after some days."),
        Some(_) => say!(
            "An older one is dismissed by itself, also in Windows' own notification centre, and cannot be brought back."
        ),
    };
    let all = std::iter::once(None).chain(times.into_iter().map(Some)).map(one).collect();
    Record::from([("expiries".into(), Val::List(all)), ("expiry_text".into(), text(says))])
}

impl App {
    /// True when it was that.
    pub(super) fn obey_expiry(&mut self, order: &str, who: &Who) -> bool {
        if !ORDERS.contains(&order) {
            return false;
        }
        if let Some(minutes) = self.entry_id(who).and_then(|id| id.parse::<u16>().ok()) {
            let wanted = Some(minutes).filter(|m| *m > 0);
            let kept = self.takeover.settings().and_then(|mut s| {
                s.clear_notifications_after = wanted;
                self.takeover.write(&s)
            });
            match kept {
                Ok(()) => self.hub.sources.expire(wanted),
                Err(e) => crate::menu::tell(self.control.0, &e),
            }
        }
        self.news_for_panel = true;
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rows(chosen: Option<u16>) -> Vec<(String, String, bool)> {
        let v = values(chosen, None);
        let Val::List(all) = &v["expiries"] else { panic!() };
        all.iter().map(|r| (r["id"].show(), r["name"].show(), r["active"].holds())).collect()
    }

    #[test]
    fn one_choice_counts_and_never_comes_first() {
        let names: Vec<_> = rows(None).into_iter().map(|r| r.1).collect();
        assert_eq!(names, ["Never", "10 minutes", "1 hour", "4 hours", "12 hours", "1 day"]);
        for chosen in [None, Some(60), Some(1440)] {
            let active: Vec<_> = rows(chosen).into_iter().filter(|r| r.2).map(|r| r.0).collect();
            assert_eq!(active, [chosen.unwrap_or(0).to_string()]);
        }
    }

    #[test]
    fn it_says_when_windows_does_not_let_it() {
        let says = |chosen, refused| values(chosen, refused)["expiry_text"].show();
        assert!(says(Some(60), None).starts_with("An older one is dismissed"));
        assert_eq!(says(Some(60), Some("Not allowed")), "None goes by itself now. Not allowed.");
        assert!(says(None, Some("Not allowed")).starts_with("They stay"), "nobody wants it to");
        assert_eq!(refused(None), None, "and Windows is not asked");
    }

    #[test]
    fn a_time_from_the_file_is_a_choice_in_its_place() {
        let all = rows(Some(90));
        assert_eq!(all[3], ("90".into(), "90 minutes".into(), true));
        assert_eq!(all.len(), 7);
        assert_eq!((name(1), name(2880)), ("1 minute".into(), "2 days".into()));
    }
}
