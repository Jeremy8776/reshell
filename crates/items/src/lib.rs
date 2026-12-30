//! Events, tasks and notes in one general form, whatever program they come from. This crate reads calendar files, works
//! out on which days something is, and says what an entry in a JSON file may have. Skins, sources and Reshell itself use
//! the very same names.
//!
//! Invariants:
//! - Nothing here reads a file, a clock or the web. Whoever calls gives the text, the days and a way from UTC to the time
//!   of this computer.
//! - Whatever is in a file, reading it and asking it for some days ends soon. See `Steps` in `repeat.rs`.
//! - A line in a calendar that nobody understands is left out, and the rest still counts.
mod book;
mod day;
mod ical;
mod item;
mod parts;
mod plain;
mod repeat;
mod timed;
mod zone;

pub use book::{Book, Entry, Span};
pub use day::Day;
pub use item::{Item, Kind, LONGEST_TEXT, LONGEST_TITLE, cut, ended, mark, sentences};
pub use plain::{FIELDS, Given, item as one_of, read as from_fields};
pub use timed::{Time, moment, timed};

/// From seconds since 1970 in UTC to the day and the minute on the clock of this computer.
pub type ToLocal<'a> = &'a dyn Fn(i64) -> (Day, u16);

/// Entries that one source can have.
pub const MOST: usize = 20_000;

/// The entries of a calendar file.
pub fn from_calendar(text: &str) -> Result<Book, String> {
    ical::read(text)
}

/// Whether this is a calendar file.
pub fn is_calendar(text: &str) -> bool {
    let start = text.trim_start_matches('\u{feff}').trim_start();
    start.get(..15).is_some_and(|s| s.eq_ignore_ascii_case("BEGIN:VCALENDAR"))
}
