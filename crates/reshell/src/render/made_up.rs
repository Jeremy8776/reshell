//! Answers for the sources of a skin in a picture. They are the same for every skin and every computer, so what a
//! person listens to, keeps, copies or is told never gets into one.
use reshell_items::Day;
use reshell_skin::{
    Answer, COMPUTER, Copied, FileMark, FileSort, Heard, Origin, RECYCLE_BIN, Record, SortBy, Val, crumbs,
};
use reshell_sources::{Battery, NewKind, Powered, Voice};

/// The pictures from the web. This and the number of the letter that stands for one.
pub const WEB: u64 = 1000;

/// The numbers of the covers. A picture shows the first letter of the song in their place.
pub const COVERS: u64 = 300;
/// Of which player, which song, by whom, and where it stands.
const SONGS: [(&str, &str, &str, &str); 2] = [
    ("Music", "Morning by the Lake", "The Paper Boats", "Small Maps"),
    ("Browser", "How to Fold a Map", "Travel Channel", ""),
];

/// The numbers of the files.
pub const FILES: u64 = 400;
/// The name, the kind, the size and when it was changed.
const NAMES: [(&str, &str, f64, &str); 10] = [
    ("Garden", "folder", 0.0, "2026-06-14T09:12:00"),
    ("Holiday", "folder", 0.0, "2026-06-02T18:40:00"),
    ("Browser", "link", 2_100.0, "2026-03-21T10:05:00"),
    ("Letter to Ada.docx", "file", 48_200.0, "2026-06-18T10:02:00"),
    ("Lake at dawn.jpg", "file", 4_310_000.0, "2026-06-17T05:31:00"),
    ("Map of the islands.pdf", "file", 1_870_000.0, "2026-06-16T14:20:00"),
    ("Recipes.txt", "file", 3_400.0, "2026-06-11T20:15:00"),
    ("Small maps.mp3", "file", 6_900_000.0, "2026-05-30T12:00:00"),
    ("Budget.xlsx", "file", 21_500.0, "2026-05-12T08:45:00"),
    ("Paper boat.png", "file", 812_000.0, "2026-04-26T16:33:00"),
];

/// The numbers of the notifications.
const NOTICES: u64 = 500;
/// Who sent it, what it says, and when.
const SAID: [(&str, &str, &str, &str); 4] = [
    ("Mail", "Ada", "The boat is ready. Shall we go on Sunday?", "2026-06-18T10:24:00"),
    ("Calendar", "Lunch by the lake", "Today at 12:30", "2026-06-18T10:15:00"),
    ("Mail", "The Paper Boats", "New dates for the summer", "2026-06-18T08:40:00"),
    ("Music", "Small Maps", "A new album is out", "2026-06-17T19:05:00"),
];

fn notices() -> (Vec<Record>, Vec<FileMark>) {
    let one = |(id, (app, title, text, time)): (u64, (&str, &str, &str, &str))| {
        let all = [("app", app), ("title", title), ("text", text), ("time", time), ("id", &id.to_string())];
        let r = all.into_iter().map(|(n, v)| (n.to_string(), Val::Text(v.into()))).collect();
        (
            r,
            FileMark {
                id,
                file: String::new(),
                folder: false,
                stamp: [0; 2],
                icon: Some((id, 0)),
                ..Default::default()
            },
        )
    };
    (NOTICES..).zip(SAID).map(one).unzip()
}

/// The numbers of the copied texts.
const CLIPS: u64 = 600;
/// What was copied, and when.
const COPIED: [(&str, &str); 4] = [
    ("12 Harbour Lane, Little Bay", "2026-06-18T10:31:00"),
    ("https://example.com/boats?colour=blue", "2026-06-18T10:12:00"),
    ("Bread\nApples\nOne lemon", "2026-06-18T09:47:00"),
    ("Dear Ada, the lake is lovely at this time of the year.", "2026-06-17T21:15:00"),
];

/// The first is pinned, for a skin that can do that, and the third is a picture, for one that shows them.
fn clips(more: Copied) -> (Vec<Record>, Vec<FileMark>) {
    let one = |(i, (id, (text, time))): (usize, (u64, (&str, &str)))| {
        let all = [("text", text), ("time", time), ("id", &id.to_string())];
        let mut r: Record = all.into_iter().map(|(n, v)| (n.to_string(), Val::Text(v.into()))).collect();
        r.insert("pinned".into(), Val::Flag(more.pins && i == 0));
        r.extend(["picture", "width", "height"].map(|n| (n.into(), Val::Nothing)));
        if more.pictures && i == 2 {
            r.insert("text".into(), Val::Nothing);
            r.insert("picture".into(), Val::Picture(id, 0));
            r.extend([("width", 1920.0), ("height", 1080.0)].map(|(n, v)| (n.into(), Val::Num(v))));
        }
        (
            r,
            FileMark {
                id,
                file: String::new(),
                folder: false,
                stamp: [0; 2],
                icon: Some((id, 0)),
                ..Default::default()
            },
        )
    };
    (CLIPS..).zip(COPIED).enumerate().map(one).unzip()
}

/// Two that are not like each other.
pub fn screens() -> Vec<Record> {
    let one = |(i, (name, w, h, scale, hertz)): (usize, (&str, f64, f64, f64, f64))| {
        let mut r = crate::screen_facts::record(i + 1, name.into(), (w, h), scale, hertz, i == 0);
        r.insert("brightness".into(), Val::Num(80.0));
        r
    };
    let all = [("Large screen", 2560.0, 1440.0, 100.0, 144.0), ("Small screen", 1920.0, 1080.0, 125.0, 60.0)];
    all.into_iter().enumerate().map(one).collect()
}

fn ending(name: &str) -> &str {
    name.rsplit_once('.').map_or("", |e| e.1)
}

/// In the order that Reshell would give them, or a picture would show something that never is.
fn files(sort: FileSort, only: &[String]) -> (Vec<Record>, Vec<FileMark>) {
    let mut all: Vec<_> = (FILES..).zip(NAMES).collect();
    all.retain(|(_, f)| f.1 == "folder" || only.is_empty() || only.iter().any(|o| o == ending(f.0)));
    all.sort_by(|(_, a), (_, b)| {
        let folders = (b.1 == "folder").cmp(&(a.1 == "folder"));
        let first = match sort {
            FileSort::Name => folders,
            FileSort::Changed => b.3.cmp(a.3),
            FileSort::Size => b.2.total_cmp(&a.2),
            FileSort::Kind => folders.then(ending(a.0).cmp(ending(b.0))),
        };
        first.then(a.0.cmp(b.0))
    });
    let one = |(id, (name, kind, size, changed)): (u64, (&str, &str, f64, &str))| {
        let folder = kind == "folder";
        let text = |t: &str| Val::Text(t.into());
        let r = Record::from([
            ("id".into(), Val::Text(id.to_string())),
            ("name".into(), text(name)),
            ("short".into(), text(if folder { name } else { name.rsplit_once('.').map_or(name, |n| n.0) })),
            ("kind".into(), text(kind)),
            ("ending".into(), text(ending(name))),
            ("hidden".into(), Val::Flag(false)),
            ("online".into(), Val::Flag(false)),
            ("size".into(), if folder { Val::Nothing } else { Val::Num(size) }),
            ("changed".into(), text(changed)),
        ]);
        (
            r,
            FileMark {
                id,
                file: name.into(),
                folder,
                stamp: [0; 2],
                icon: Some((id, 0)),
                ..Default::default()
            },
        )
    };
    all.into_iter().map(one).unzip()
}

/// The numbers of what waits for an answer.
const ASKS: u64 = 700;
/// Who asks, what, more about it, and what can be answered.
const ASKED: [(&str, &str, &str, &[&str]); 3] = [
    (
        "Helper",
        "Run a program?",
        "fold --boats 12 maps/islands.pdf\n\nMakes twelve paper boats of the map",
        &["Allow", "Deny"],
    ),
    ("Chat", "Ada", "Shall we meet at the lake?", &["Reply", "Mark as read"]),
    ("Backup", "Overwrite the old copy?", "", &["Yes", "No"]),
];

/// What waits for an answer.
fn questions() -> (Vec<Record>, Vec<FileMark>) {
    let one = |(id, (app, title, more, buttons)): (u64, (&str, &str, &str, &[&str]))| {
        let text = |t: &str| if t.is_empty() { Val::Nothing } else { Val::Text(t.into()) };
        let texts = [("app", app), ("title", title), ("text", more), ("time", "2026-06-18T10:09:00")];
        let mut r: Record = texts.map(|(n, t)| (n.to_string(), text(t))).into();
        r.insert("id".into(), Val::Text(id.to_string()));
        r.insert("buttons".into(), Val::Num(buttons.len() as f64));
        for i in 0..reshell_skin::MOST_BUTTONS {
            r.insert(format!("button_{}", i + 1), text(buttons.get(i).unwrap_or(&"")));
        }
        (
            r,
            FileMark {
                id,
                file: String::new(),
                folder: false,
                stamp: [0; 2],
                icon: Some((id, 0)),
                ..Default::default()
            },
        )
    };
    (ASKS..).zip(ASKED).map(one).unzip()
}

/// The same for the disks of a computer.
fn disks() -> (Vec<Record>, Vec<FileMark>) {
    let one = |(id, (letter, name, all, free)): (u64, (&str, &str, f64, f64))| {
        let text = |t: &str| Val::Text(t.into());
        let r = Record::from([
            ("id".into(), Val::Text(id.to_string())),
            ("name".into(), Val::Text(format!("{name} ({letter})"))),
            ("kind".into(), text("disk")),
            ("size".into(), Val::Num(all)),
            ("free".into(), Val::Num(free)),
            ("used".into(), Val::Num(1.0 - free / all)),
        ]);
        (
            r,
            FileMark {
                id,
                file: letter.into(),
                folder: true,
                stamp: [0; 2],
                icon: Some((id, 0)),
                ..Default::default()
            },
        )
    };
    let all = [("C:", "Windows", 1.0e12, 3.1e11), ("D:", "Photos", 2.0e12, 1.5e12)];
    (FILES..).zip(all).map(one).unzip()
}

/// The day of the clock in a picture.
const TODAY: &str = "2026-06-18";
/// The kind, the title, the day, the time, until when, where from, and whether it is done.
type Plan = (&'static str, &'static str, &'static str, &'static str, &'static str, &'static str, bool);
/// In the order of time, as the real ones are.
const PLANS: [Plan; 10] = [
    ("task", "Send the map to Ada", "2026-06-17", "", "", "Reshell", false),
    ("task", "Paint the boat", TODAY, "", "", "Reshell", false),
    ("task", "Water the garden", TODAY, "", "", "Reshell", true),
    ("event", "Lunch by the lake", TODAY, "12:30", "13:30", "Home", false),
    ("event", "The Paper Boats", TODAY, "20:00", "22:30", "Music", false),
    ("event", "Boat race", "2026-06-21", "", "", "Home", false),
    ("event", "Train to the sea", "2026-06-26", "08:15", "11:40", "Home", false),
    ("note", "The lamp needs a small bulb", "", "", "", "Reshell", false),
    ("note", "Ask Ada about the islands", "", "", "", "Reshell", false),
    ("note", "The red umbrella is hers", "", "", "", "Reshell", false),
];

/// All that fit the kinds and the days, as if the text of the skin had today in it. One around a whole month has more.
fn items(i: &reshell_skin::Items) -> (Record, Vec<Record>) {
    let today = Day::parse(TODAY).unwrap_or(Day(0));
    // A text that has the first day of a month in it is more than this can know, so everything that comes is there.
    let from = today.plus(-i32::from(i.back) - if i.ahead > 27 { 17 } else { 0 });
    let to = today.plus(i.ahead.into());
    let one = |(n, (kind, title, day, time, until, source, done)): (usize, &Plan)| {
        let text = |t: &str| if t.is_empty() { Val::Nothing } else { Val::Text(t.into()) };
        let is = Day::parse(day);
        let late = *kind == "task" && !done && is.is_some_and(|d| d < today);
        let fits = is.map_or(i.undated, |d| d >= from && d <= to || late);
        let wanted = i.kinds.iter().any(|k| k.name() == *kind);
        let texts =
            [("kind", *kind), ("title", *title), ("text", ""), ("place", ""), ("day", *day), ("last", *day)];
        let more = [("time", *time), ("until", *until), ("source", *source)];
        let mut r: Record = texts.iter().chain(&more).map(|(n, v)| (n.to_string(), text(v))).collect();
        r.insert("id".into(), Val::Text(n.to_string()));
        let flags = [("done", *done), ("late", late), ("own", *source == "Reshell")];
        r.extend(flags.map(|(n, on)| (n.to_string(), Val::Flag(on))));
        (fits && wanted).then_some(r)
    };
    let list: Vec<Record> = PLANS.iter().enumerate().filter_map(one).collect();
    let mut values = Record::from([("today".into(), Val::Text(TODAY.into()))]);
    values.extend(["removed", "reading"].map(|n| (n.to_string(), Val::Flag(false))));
    let numbers = [("count", list.len() as f64), ("more", 0.0), ("version", 1.0)];
    values.extend(numbers.map(|(n, v)| (n.to_string(), Val::Num(v))));
    (values, list)
}

/// What stands in place of a picture.
pub fn letter(id: u64) -> Option<char> {
    let name = match id {
        WEB.. => return char::from_u32((id - WEB) as u32),
        VOICES.. => PROGRAMS.get((id - VOICES) as usize).map(|p| p.0),
        ASKS.. => ASKED.get((id - ASKS) as usize).map(|a| a.0),
        CLIPS.. => COPIED.get((id - CLIPS) as usize).map(|c| c.0),
        NOTICES.. => SAID.get((id - NOTICES) as usize).map(|n| n.0),
        FILES.. => NAMES.get((id - FILES) as usize).map(|f| f.0),
        COVERS.. => SONGS.get((id - COVERS) as usize).map(|s| s.1),
        _ => None,
    };
    name.and_then(|n| n.chars().next())
}

fn song(i: usize) -> Record {
    let (app, title, artist, album) = SONGS[i];
    let text = |t: &str| if t.is_empty() { Val::Nothing } else { Val::Text(t.into()) };
    Record::from([
        ("id".into(), text(app)),
        ("app".into(), text(app)),
        ("title".into(), text(title)),
        ("artist".into(), text(artist)),
        ("album".into(), text(album)),
        ("playing".into(), Val::Flag(i == 0)),
        ("position".into(), Val::Num(84.0)),
        ("length".into(), Val::Num(215.0)),
        ("cover".into(), Val::Picture(COVERS + i as u64, 0)),
    ])
}

/// How loud each band is. Music has more of the low tones, and no two bands beside each other are alike.
fn levels(bands: u8) -> (Record, Vec<Record>) {
    let one = |i: u8| {
        let at = f32::from(i) / f32::from(bands);
        let wave = (at * 21.0).sin() * 0.2 + (at * 47.0).cos() * 0.14;
        (0.72 - at * 0.42 + wave).clamp(0.05, 1.0)
    };
    crate::levels::from_levels(0.62, &(0..bands).map(one).collect::<Vec<_>>())
}

/// The numbers of the programs that play something and of the devices.
const VOICES: u64 = 800;
/// What it is called, how loud it is, and whether it plays or is in use.
const PROGRAMS: [(&str, f32, bool); 4] =
    [("Browser", 0.7, false), ("Calls", 0.9, false), ("Game", 0.45, false), ("Music", 0.55, true)];
const OUTPUTS: [(&str, f32, bool); 2] = [("Speakers", 0.6, true), ("Headphones", 0.4, false)];
const MICROPHONES: [(&str, f32, bool); 1] = [("Desk microphone", 0.8, true)];

fn voices(h: Heard) -> (Record, Vec<Record>, Vec<FileMark>) {
    let (from, all) = match h {
        Heard::Programs => (VOICES, &PROGRAMS[..]),
        Heard::Outputs => (VOICES + 10, &OUTPUTS[..]),
        Heard::Microphones => (VOICES + 20, &MICROPHONES[..]),
    };
    let one = |(name, level, on): &(&str, f32, bool)| Voice {
        name: name.to_string(),
        level: *level,
        on: *on,
        muted: *name == "Game",
        ..Default::default()
    };
    let (values, mut list) = crate::mixer::from_voices(h, &all.iter().map(one).collect::<Vec<_>>());
    let ids = from..from + all.len() as u64;
    list.iter_mut().zip(ids.clone()).for_each(|(r, id)| _ = r.insert("id".into(), Val::Text(id.to_string())));
    let marks = ids.map(|id| FileMark { id, icon: Some((id, 0)), ..Default::default() }).collect();
    (values, list, marks)
}

fn batteries() -> Vec<Battery> {
    let one = |(name, kind, percent, charging): (&str, Powered, u8, bool)| Battery {
        id: name.into(),
        name: name.into(),
        kind,
        percent: Some(percent),
        charging,
        rough: kind == Powered::Controller,
        away: false,
    };
    let all = [
        ("Mouse", Powered::Mouse, 12, false),
        ("Controller", Powered::Controller, 60, false),
        ("Headphones", Powered::Headphones, 78, true),
        ("Keyboard", Powered::Keyboard, 91, false),
    ];
    all.map(one).into()
}

/// What a source says. One of the web or of a helper says nothing by itself, because only its skin knows what it is about.
pub fn answer(from: &Origin) -> Answer {
    let (mut values, mut list, mut marks, mut way) = (Record::new(), vec![], vec![], vec![]);
    match from {
        Origin::Web(_) | Origin::Helper(_) => return Answer::default(),
        Origin::Ping { .. } => _ = values.insert("ms".into(), Val::Num(12.0)),
        Origin::Sound { bands } => {
            let (values, list) = levels(*bands);
            return Answer { values, list, known: true, shares: true, ..Default::default() };
        }
        Origin::Mixer(h) => {
            let (values, list, files) = voices(*h);
            return Answer { values, list, files, known: true, shares: true, ..Default::default() };
        }
        Origin::Batteries => {
            let (values, list, _) = crate::batteries::from_batteries(&batteries());
            return Answer { values, list, known: true, shares: true, ..Default::default() };
        }
        Origin::Media => {
            values = song(0);
            values.remove("id");
            list = (0..SONGS.len()).map(song).collect();
        }
        Origin::Notices => {
            (list, marks) = notices();
            values.insert("count".into(), Val::Num(list.len() as f64));
            values.insert("fresh".into(), Val::Flag(true));
        }
        Origin::Questions => {
            (list, marks) = questions();
            values.insert("count".into(), Val::Num(list.len() as f64));
        }
        Origin::Clips(more) => {
            (list, marks) = clips(*more);
            values.insert("count".into(), Val::Num(list.len() as f64));
        }
        Origin::NewFiles => {
            let all =
                [("Bitmap image", "bmp"), ("Text Document", "txt"), ("Compressed (zipped) Folder", "zip")];
            let kind = |(name, ending): (&str, &str)| NewKind { ending: ending.into(), name: name.into() };
            (values, list, _) = crate::said::from_kinds(&all.map(kind));
        }
        Origin::Folder { folder, only, manner } => {
            let sort = &manner.sort;
            // A file window is in a folder. The disks beside it are not.
            let inside = folder == COMPUTER && !matches!(sort, SortBy::Is(_));
            let place = ["C:", "Users", "You", "Documents"].map(String::from);
            let place = if inside { &place[..] } else { &[] };
            let first = folder.trim_end_matches('\\').rsplit('\\').next().unwrap_or_default();
            let here = place.last().map_or(first, |p| p);
            values.insert("here".into(), Val::Text(here.into()));
            if folder == COMPUTER {
                values.insert("path".into(), Val::Text(place.join("\\")));
            }
            way = crumbs(first, place);
            values.insert("back".into(), Val::Flag(true));
            values.insert("forward".into(), Val::Flag(false));
            values.insert("going".into(), Val::Flag(false));
            values.insert("depth".into(), Val::Num(place.len() as f64));
            values.extend(["more", "chosen"].map(|n| (n.to_string(), Val::Num(0.0))));
            values.insert("chosen_size".into(), Val::Nothing);
            let flags = [("busy", false), ("whole", true), ("deep", false)];
            values.extend(flags.map(|(n, on)| (n.to_string(), Val::Flag(on))));
            let sort = if let SortBy::Is(s) = sort { *s } else { FileSort::Name };
            (list, marks) = if folder == COMPUTER && !inside { disks() } else { files(sort, only) };
            values.insert("count".into(), Val::Num(list.len() as f64));
            let group = [
                ("folder", Val::Nothing),
                ("group", Val::Nothing),
                ("group_count", Val::Num(list.len() as f64)),
            ];
            list.iter_mut().for_each(|r| r.extend(group.clone().map(|(n, v)| (n.to_string(), v))));
            if folder == RECYCLE_BIN {
                let from = Val::Text(r"C:\Users\You\Documents".into());
                list.iter_mut().for_each(|r| _ = r.insert("from".into(), from.clone()));
            }
        }
        Origin::Items(i) => (values, list) = items(i),
        Origin::Search { .. } => {
            (list, marks) = files(FileSort::Changed, &[]);
            list.iter_mut().for_each(|r| _ = r.insert("folder".into(), Val::Text("Documents".into())));
            values.insert("count".into(), Val::Num(list.len() as f64));
            let flags = [("busy", false), ("whole", true), ("idle", false)];
            values.extend(flags.map(|(n, on)| (n.to_string(), Val::Flag(on))));
        }
        Origin::Counter { path, .. } => {
            // Whether it is a share or an amount only shows in its name.
            let by = if path.to_lowercase().contains("bytes") { 100_000.0 } else { 1.0 };
            if from.lists() {
                let one = |(name, n): (&str, f64)| {
                    let name = Val::Text(name.into());
                    let value = Val::Num(n * by);
                    Record::from([
                        ("id".into(), name.clone()),
                        ("name".into(), name),
                        ("value".into(), value),
                    ])
                };
                list = [("First", 42.0), ("Second", 17.0), ("Third", 8.0), ("Fourth", 3.0)].map(one).into();
            } else {
                values.insert("value".into(), Val::Num(37.0 * by));
            }
        }
    }
    Answer { values, list, files: marks, way, known: true, ..Default::default() }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn they_have_all_that_the_format_promises() {
        let counter = r"counter='\Disk(*)\Bytes'";
        let src = format!(
            "[data.a]\nfrom='media'\n[data.b]\nfrom='counter'\n{counter}\n[data.c]\nfrom='counter'\n{counter}\njoin='sum'\n\
             [data.f]\nfrom='clipboard'\n[data.q]\nfrom='questions'\n[data.p]\nfrom='ping'\nhost='1.1.1.1'\n[data.s]\nfrom='sound'\n[data.m]\nfrom='mixer'\n[data.o]\nfrom='outputs'\n[data.l]\nfrom='microphones'\n[data.w]\nfrom='batteries'\n[data.h]\nfrom='items'\n[my]\nx=''\n[data.g]\nfrom='search'\nfolders=['Music']\nfind='my.x'\n[data.e]\nfrom='notifications'\n[permissions]\nweb=['ping 1.1.1.1']\nitems=['task','event']\nclipboard=true\nsearch=['Music']\nnotifications=true\nfolders=['Desktop','Recycle Bin']\n[data.r]\nfrom='folder'\nfolder='Recycle Bin'\n[data.d]\nfrom='folder'\nfolder='Desktop'\nsort='changed'\nonly=['png','jpg']"
        );
        let skin = reshell_skin::parse(&src).unwrap();
        let made: std::collections::BTreeMap<_, _> =
            skin.feeds.iter().map(|f| (f.name.clone(), answer(&f.from))).collect();
        for f in &skin.feeds {
            let a = &made[&f.name];
            assert!(f.from.values().iter().all(|v| a.values.contains_key(*v)), "{}", f.name);
            assert_eq!(f.from.lists(), !a.list.is_empty());
            assert!(a.list.iter().all(|e| f.from.fields().iter().all(|v| e.contains_key(*v))));
        }
        assert_eq!(made["c"].values["value"], Val::Num(3_700_000.0));
        let files: Vec<&str> = made["d"].files.iter().map(|f| &f.file[..]).collect();
        assert_eq!(files, ["Lake at dawn.jpg", "Garden", "Holiday", "Paper boat.png"]);
        assert_eq!(
            [letter(COVERS), letter(FILES + 1), letter(NOTICES + 1), letter(CLIPS), letter(5)],
            [Some('M'), Some('H'), Some('C'), Some('1'), None]
        );
    }
}
