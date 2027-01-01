//! Reading what is connected again at once, because the person wants to see now what has changed there.
//!
//! Invariants:
//! - Only a click does it, never a timer or a script. Those who have the calendars do not like to be asked often.
//! - One that is being read again is not asked a second time until it has answered, however often somebody clicks.
//! - A skin does not learn which ones there are, only whether any of them has still to answer.
use super::Items;
use crate::app::App;
use crate::sources::Sources;

impl Items {
    /// Whether this one was asked again and has not answered yet.
    pub fn is_read_again(&self, number: u32) -> bool {
        self.again.contains(&number)
    }

    /// Those of these that have to be asked now.
    fn ask_again(&mut self, all: impl Iterator<Item = u32>) -> Vec<u32> {
        all.filter(|n| self.again.insert(*n)).collect()
    }
}

impl Sources {
    /// Read this connection now, or all of them. What is not read at all cannot answer, so it is left out.
    pub fn read_again(&mut self, only: Option<u32>) {
        let read = self.places.iter().map(|p| p.0).filter(|n| only.is_none_or(|o| o == *n));
        for n in self.items.ask_again(read) {
            self.books.again(n);
        }
    }
}

impl App {
    /// Everything that skins show as events, tasks and notes, for the skin at hand.
    pub fn read_items(&mut self) {
        // The skin was checked for this, but it costs nothing to be sure.
        if self.desk.live.skin().asks.items.is_empty() || !self.allowed() {
            return;
        }
        let s = &mut self.hub.sources;
        // Somebody may have written into the file of Reshell's own as well.
        if let Err(e) = s.items.kept.look() {
            eprintln!("{e}");
        }
        s.read_again(None);
        self.items_changed();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use reshell_items::{Day, Kind, Span, from_calendar};
    use reshell_skin::Val;
    use std::path::Path;

    #[test]
    fn each_is_asked_once_until_it_has_answered() {
        let folder = std::env::temp_dir().join(format!("reshell-again-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&folder);
        let mut all = Items::read(&folder);
        all.connected.add_file("Boats", Path::new("boats.ics")).unwrap();
        all.connected.add_file("Trains", Path::new("trains.ics")).unwrap();
        let day = Day::parse("2027-01-03").unwrap();
        let span = Span { kinds: vec![Kind::Event], from: day, to: day, today: day, undated: false };
        let reading = |all: &Items| all.told(&span).values["reading"] == Val::Flag(true);
        assert!(!reading(&all));

        assert_eq!(all.ask_again([1, 2].into_iter()), [1, 2]);
        assert_eq!(all.ask_again([1, 2].into_iter()), [0u32; 0], "a second click");
        all.hears(1, from_calendar("BEGIN:VCALENDAR\nEND:VCALENDAR"));
        assert!(reading(&all) && !all.is_read_again(1) && all.is_read_again(2));
        // One that fails has answered too.
        all.hears(2, Err("no net".into()));
        assert!(!reading(&all));

        // One that was taken away never answers.
        assert_eq!(all.ask_again([2].into_iter()), [2]);
        all.disconnect(2).unwrap();
        assert!(!reading(&all));
        std::fs::remove_dir_all(folder).unwrap();
    }
}
