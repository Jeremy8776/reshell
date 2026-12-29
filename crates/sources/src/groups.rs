//! What files have in common: what they are for, when they were changed, how large they are, and where their name stands in
//! the alphabet. Both the groups of a list and its filters are made of this, so they always mean the same.
//!
//! Only what the list of the folder says is used. What a file is for is told by its ending and nothing else.
use crate::entries::Raw;
use crate::listing::{Kind, Sort};
use reshell_items::Day;
use std::cmp::Ordering;
use windows::Win32::Foundation::{FILETIME, SYSTEMTIME};
use windows::Win32::System::SystemInformation::GetLocalTime;
use windows::Win32::System::Time::{SystemTimeToFileTime, TzSpecificLocalTimeToSystemTime};

/// The first ones of each. A folder is none of these, and neither is a shortcut.
const ENDINGS: [(&str, &str); 6] = [
    (
        "Documents",
        " txt md rtf doc docx docm odt pdf xls xlsx xlsm ods csv ppt pptx pptm odp epub tex pages numbers key ",
    ),
    (
        "Pictures",
        " png jpg jpeg jfif gif bmp webp tif tiff svg ico heic heif avif psd raw raf cr2 cr3 nef arw dng ",
    ),
    ("Films", " mp4 mkv mov avi wmv webm m4v mpg mpeg mts m2ts 3gp flv "),
    ("Music", " mp3 wav flac ogg oga opus m4a aac wma aiff aif mid midi "),
    ("Archives", " zip 7z rar tar gz tgz bz2 xz zst cab iso "),
    ("Programs", " exe msi msix appx bat cmd ps1 com scr "),
];
const FOLDERS: &str = "Folders";
const LINKS: &str = "Shortcuts";
const OTHERS: &str = "Other files";
/// In this order.
const CLASSES: [&str; 9] =
    [FOLDERS, "Documents", "Pictures", "Films", "Music", "Archives", "Programs", LINKS, OTHERS];

/// By the time that a file has at least.
const TIMES: [&str; 8] = [
    "Today",
    "Yesterday",
    "Earlier this week",
    "Last week",
    "Earlier this month",
    "Last month",
    "Earlier this year",
    "Long ago",
];

const KB: u64 = 1024;
const MB: u64 = 1024 * KB;
const GB: u64 = 1024 * MB;
/// Smaller than this. The same steps as in Explorer.
const SIZES: [(&str, u64); 7] = [
    ("Empty", 1),
    ("Tiny", 16 * KB),
    ("Small", MB),
    ("Medium", 128 * MB),
    ("Large", GB),
    ("Huge", 4 * GB),
    ("Gigantic", u64::MAX),
];

/// The words of a filter: what files are for, when they were changed and how large they are. Two of one kind mean one or the
/// other, two of different kinds mean both.
pub const FILTERS: [&str; 22] = [
    "folders",
    "documents",
    "pictures",
    "films",
    "music",
    "archives",
    "programs",
    "shortcuts",
    "others",
    "today",
    "yesterday",
    "week",
    "month",
    "year",
    "older",
    "empty",
    "tiny",
    "small",
    "medium",
    "large",
    "huge",
    "gigantic",
];
const FIRST_TIME: usize = 9;
const FIRST_SIZE: usize = 15;

/// When some days began, by the clock on the wall, as Windows writes the time of a file.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Days {
    /// Today, yesterday, this week, last week, this month, last month, this year.
    from: [i64; 7],
}

fn began(d: Day) -> i64 {
    let (year, month, day) = d.parts();
    let local =
        SYSTEMTIME { wYear: year as u16, wMonth: month as u16, wDay: day as u16, ..Default::default() };
    let (mut utc, mut t) = (SYSTEMTIME::default(), FILETIME::default());
    unsafe {
        let _ = TzSpecificLocalTimeToSystemTime(None, &local, &mut utc);
        let _ = SystemTimeToFileTime(&utc, &mut t);
    }
    (t.dwHighDateTime as i64) << 32 | t.dwLowDateTime as i64
}

impl Days {
    // shortcut: a list keeps the groups of the day on which it was read. Read it again at midnight once somebody minds.
    pub fn now() -> Days {
        let t = unsafe { GetLocalTime() };
        Days::of(Day::new(t.wYear.into(), t.wMonth.into(), t.wDay.into()).unwrap_or(Day(0)))
    }
    fn of(today: Day) -> Days {
        let (year, month, day) = today.parts();
        // A week begins on Monday.
        let monday = today.plus(-(today.weekday() as i32));
        let first = today.plus(1 - day as i32);
        let before = first.plus(-1).parts().2 as i32;
        let new_year = Day::new(year, 1, 1).unwrap_or(first);
        debug_assert!((1..=12).contains(&month));
        let all = [today, today.plus(-1), monday, monday.plus(-7), first, first.plus(-before), new_year];
        Days { from: all.map(began) }
    }
}

fn class(r: &Raw) -> usize {
    let is = |name: &str| CLASSES.iter().position(|c| *c == name).unwrap_or(0);
    match r.kind {
        Kind::Folder => is(FOLDERS),
        Kind::Link => is(LINKS),
        Kind::File => {
            let its = |e: &&(&str, &str)| e.1.split(' ').any(|n| !n.is_empty() && n == r.ending);
            ENDINGS.iter().find(its).map_or(is(OTHERS), |e| is(e.0))
        }
    }
}

fn size(bytes: u64) -> usize {
    SIZES.iter().position(|s| bytes < s.1).unwrap_or(SIZES.len() - 1)
}

/// Its group, when a list is grouped by this: the place among the others, and what it is called.
pub(crate) fn group(r: &Raw, by: Sort, days: &Days) -> (usize, &'static str) {
    let named = |i: usize, all: &[&'static str]| (i, all[i]);
    match by {
        Sort::Kind => named(class(r), &CLASSES),
        Sort::Changed => {
            named(days.from.iter().position(|t| r.time >= *t).unwrap_or(TIMES.len() - 1), &TIMES)
        }
        Sort::Size if r.kind == Kind::Folder => (0, FOLDERS),
        Sort::Size => {
            let i = size(r.size);
            (i + 1, SIZES[i].0)
        }
        Sort::Name => match r.key.chars().next().unwrap_or(' ') {
            '0'..='9' => (0, "0 to 9"),
            'a'..='h' => (1, "A to H"),
            'i'..='p' => (2, "I to P"),
            'q'..='z' => (3, "Q to Z"),
            _ => (4, "Others"),
        },
    }
}

/// How a list is grouped. With `true` the last group comes first.
#[derive(Clone, Copy)]
pub(crate) struct Groups {
    pub by: Sort,
    pub turned: bool,
    pub days: Days,
}

impl Groups {
    pub fn compare(&self, a: &Raw, b: &Raw) -> Ordering {
        let of = |r| group(r, self.by, &self.days).0;
        let o = of(a).cmp(&of(b));
        if self.turned { o.reverse() } else { o }
    }
    pub fn name(&self, r: &Raw) -> &'static str {
        group(r, self.by, &self.days).1
    }
}

/// What is left of a list with some words.
pub(crate) struct Filter {
    classes: Vec<usize>,
    /// From this time on, and before that one.
    times: Vec<(i64, i64)>,
    sizes: Vec<usize>,
}

impl Filter {
    /// Words that mean nothing are left out.
    pub fn new(words: &[String], days: &Days) -> Filter {
        let at = |w: &String| FILTERS.iter().position(|f| f == w);
        let mut out = Filter { classes: vec![], times: vec![], sizes: vec![] };
        let [today, yesterday, week, _, month, _, year] = days.from;
        let times = [(today, i64::MAX), (yesterday, today), (week, i64::MAX), (month, i64::MAX)];
        let times = times.into_iter().chain([(year, i64::MAX), (i64::MIN, year)]).collect::<Vec<_>>();
        for i in words.iter().filter_map(at) {
            match i {
                0..FIRST_TIME => out.classes.push(i),
                FIRST_TIME..FIRST_SIZE => out.times.push(times[i - FIRST_TIME]),
                _ => out.sizes.push(i - FIRST_SIZE),
            }
        }
        out
    }
    pub fn takes(&self, r: &Raw) -> bool {
        let folder = r.kind == Kind::Folder;
        (self.classes.is_empty() || self.classes.contains(&class(r)))
            && (self.times.is_empty() || self.times.iter().any(|t| r.time >= t.0 && r.time < t.1))
            // A folder has no size.
            && (self.sizes.is_empty() || !folder && self.sizes.contains(&size(r.size)))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn raw(name: &str, kind: Kind, size: u64, time: i64) -> Raw {
        let ending = if kind == Kind::Folder { "" } else { name.rsplit_once('.').map_or("", |e| e.1) };
        Raw::made(name, kind, ending, size, time)
    }
    fn file(name: &str) -> Raw {
        raw(name, Kind::File, 5, 0)
    }

    #[test]
    fn what_files_are_for() {
        let by = |r: &Raw| group(r, Sort::Kind, &Days::now()).1;
        for (name, want) in [
            ("a.pdf", "Documents"),
            ("a.png", "Pictures"),
            ("a.mkv", "Films"),
            ("a.flac", "Music"),
            ("a.7z", "Archives"),
            ("a.exe", "Programs"),
            ("a.xyz", OTHERS),
            ("a", OTHERS),
        ] {
            assert_eq!(by(&file(name)), want, "{name}");
        }
        assert_eq!(by(&raw("a.png", Kind::Folder, 0, 0)), FOLDERS);
        assert_eq!(by(&raw("a.lnk", Kind::Link, 0, 0)), LINKS);
        // The words of the filter stand in the same order as the names of the groups.
        assert_eq!(FILTERS[FIRST_TIME], "today");
        assert_eq!(FILTERS[FIRST_SIZE..], SIZES.map(|s| s.0.to_lowercase()));
        for (word, class) in FILTERS.iter().zip(&CLASSES[..8]) {
            assert_eq!(*word, class.to_lowercase());
        }
    }

    #[test]
    fn days_begin_at_midnight_by_the_clock_on_the_wall() {
        // A Tuesday early in March, so last month is short, and last week lies in both.
        let day = |y, m, d| Day::new(y, m, d).unwrap();
        let days = Days::of(day(2026, 3, 3));
        let at = |d: Day, minutes: i64| began(d) + minutes * 60 * 10_000_000;
        let of = |t: i64| group(&raw("a", Kind::File, 1, t), Sort::Changed, &days).1;
        for (d, want) in [
            (day(2026, 3, 9), "Today"),
            (day(2026, 3, 3), "Today"),
            (day(2026, 3, 2), "Yesterday"),
            (day(2026, 2, 28), "Last week"),
            (day(2026, 2, 23), "Last week"),
            (day(2026, 2, 22), "Last month"),
            (day(2026, 1, 31), "Earlier this year"),
            (day(2025, 12, 31), "Long ago"),
        ] {
            assert_eq!(of(at(d, 0)), want, "{d:?}");
            assert_eq!(of(at(d, 23 * 60 + 59)), want, "{d:?} late");
        }
        assert!(crate::listing::local(at(day(2026, 7, 1), 0)).unwrap().ends_with("T00:00:00"));
        let late = Days::of(day(2026, 3, 27));
        let of = |d| group(&raw("a", Kind::File, 1, at(d, 9)), Sort::Changed, &late).1;
        assert_eq!([of(day(2026, 3, 24)), of(day(2026, 3, 5))], ["Earlier this week", "Earlier this month"]);
    }

    #[test]
    fn sizes_and_letters() {
        let by = |r: &Raw, s| group(r, s, &Days::now()).1;
        let sized = |n| by(&raw("a", Kind::File, n, 0), Sort::Size);
        assert_eq!([sized(0), sized(1), sized(16 * KB), sized(MB)], ["Empty", "Tiny", "Small", "Medium"]);
        assert_eq!([sized(128 * MB), sized(GB), sized(9 * GB)], ["Large", "Huge", "Gigantic"]);
        assert_eq!(by(&raw("a", Kind::Folder, 0, 0), Sort::Size), FOLDERS);
        let lettered = ["7", "Boat", "island", "Zoo", "\u{e9}t\u{e9}"].map(|n| by(&file(n), Sort::Name));
        assert_eq!(lettered, ["0 to 9", "A to H", "I to P", "Q to Z", "Others"]);
    }

    #[test]
    fn words_of_one_kind_mean_either_and_others_both() {
        let days = Days::now();
        let now = days.from[0] + 1;
        let all = [
            raw("in", Kind::Folder, 0, now),
            raw("new.png", Kind::File, 2 * MB, now),
            raw("old.png", Kind::File, 5, 5),
            raw("old.mp3", Kind::File, 5, 5),
        ];
        let left = |words: &[&str]| -> Vec<&str> {
            let f = Filter::new(&words.iter().map(|w| w.to_string()).collect::<Vec<_>>(), &days);
            all.iter().filter(|r| f.takes(r)).map(|r| &r.file[..]).collect()
        };
        assert_eq!(left(&[]).len(), 4);
        assert_eq!(left(&["nonsense"]).len(), 4);
        assert_eq!(left(&["pictures"]), ["new.png", "old.png"]);
        assert_eq!(left(&["pictures", "music", "older"]), ["old.png", "old.mp3"]);
        assert_eq!(left(&["today"]), ["in", "new.png"]);
        assert_eq!(left(&["week", "medium"]), ["new.png"]);
        assert_eq!(left(&["folders", "older"]), [""; 0]);
    }
}
