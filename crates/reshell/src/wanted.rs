//! Which data sources the open panels of all skins want to have read: each thing once, whatever a skin calls it, and as often
//! as the one that wants it most often. `sources.rs` has it read.
use crate::words::{self, say};
use reshell_address::Target;
use reshell_items::Span;
use reshell_skin::{Copied, Feed, FileSort, FolderView, Heard, Origin, Reads, Skin};
use reshell_sources::{Counter, Cut, Join, Look, Page, Quest, Sort};
use std::collections::{BTreeMap, BTreeSet};
use std::time::Duration;

/// What a source is about, whatever a skin calls it.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum About {
    Counter(Counter),
    Media,
    /// With the way into it.
    Folder(Look),
    Notices,
    Questions,
    Clips(Copied),
    NewFiles,
    /// With what is looked for.
    Search(Quest),
    /// Events, tasks and notes on these days.
    Items(Span),
    /// With everything that is asked there.
    Web(Page),
    Ping(Target),
    /// With the number of bands.
    Sound(u8),
    /// Each program that plays something, or each output or microphone.
    Mixer(Heard),
    /// How full mice, headsets and so on are.
    Batteries,
    /// What this helper says, and what is taken out of it.
    Helper(String, Cut),
}

/// The pages of one skin, by the names of its sources, and how often it wants them.
pub type Pages = BTreeMap<String, (Page, Duration)>;

/// What all skins together want to have read.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Wanted {
    pub counters: Vec<(Counter, Duration)>,
    /// Whether somebody shows how far the song is.
    pub media: Option<bool>,
    /// Some of them with everything that is further down.
    pub folders: BTreeSet<Look>,
    /// Also for questions, which some of them are.
    pub notices: bool,
    pub questions: bool,
    /// What each of the skins gets beside the texts.
    pub clips: BTreeSet<Copied>,
    pub new_files: bool,
    pub quests: BTreeSet<Quest>,
    pub items: BTreeSet<Span>,
    pub pages: Vec<(Page, Duration)>,
    pub pings: Vec<(Target, Duration)>,
    /// In how many bands.
    pub sound: BTreeSet<u8>,
    pub mixer: BTreeSet<Heard>,
    pub batteries: bool,
    /// With all that is taken out of what each says.
    pub helpers: BTreeMap<String, Vec<Cut>>,
}

/// `inside`: the way from the folder that the skin names to the one that a panel shows. `now`: what is typed and chosen
/// for it. `None`: something has to be filled in or typed first.
pub fn about(f: &Feed, inside: &[String], now: &Shows, pages: &Pages) -> Option<About> {
    Some(match &f.from {
        Origin::Web(_) => About::Web(pages.get(&f.name)?.0.clone()),
        Origin::Helper(h) => About::Helper(h.helper.clone(), crate::helpers::cut(h, &[])),
        Origin::Media => About::Media,
        Origin::Ping { host, .. } => About::Ping(host.clone()),
        Origin::Sound { bands } => About::Sound(*bands),
        Origin::Mixer(h) => About::Mixer(*h),
        Origin::Batteries => About::Batteries,
        Origin::Notices => About::Notices,
        Origin::Questions => About::Questions,
        Origin::Clips(c) => About::Clips(*c),
        Origin::NewFiles => About::NewFiles,
        Origin::Search { folders, .. } => {
            About::Search(Quest { roots: folders.clone(), words: now.sought.clone()?, within: None })
        }
        Origin::Items(_) => About::Items(now.span.clone()?),
        Origin::Folder { folder, only, .. } => About::Folder(Look {
            root: folder.clone(),
            inside: inside.into(),
            sort: sort(now.view.sort.0),
            turned: now.view.sort.1,
            only: only.clone(),
            hidden: now.view.hidden,
            find: now.view.find.clone(),
            deep: now.view.deep,
            filter: now.view.filter.clone(),
            group: now.view.group.map(|g| (sort(g.0), g.1)),
            // The first one can be shown anywhere else as well.
            loose: now.view.tree && !inside.is_empty(),
            far: now.far,
        }),
        Origin::Counter { path, join, .. } => About::Counter(Counter {
            path: path.clone(),
            join: join.map(|j| match j {
                reshell_skin::Join::Sum => Join::Sum,
                reshell_skin::Join::Max => Join::Max,
                reshell_skin::Join::Average => Join::Average,
            }),
        }),
    })
}

fn sort(s: FileSort) -> Sort {
    match s {
        FileSort::Name => Sort::Name,
        FileSort::Changed => Sort::Changed,
        FileSort::Size => Sort::Size,
        FileSort::Kind => Sort::Kind,
    }
}

/// A line for `--check` and for the page with the live values: the source was found, and this is what it would read.
pub fn explained(f: &Feed) -> String {
    let what = match &f.from {
        Origin::Media => say!("what is playing, when it changes"),
        Origin::Ping { host, every } => {
            say!("whether {host} answers a ping, every {n} s", host = host, n = every)
        }
        Origin::Sound { bands } => {
            say!("how loud the sound of this computer is, in {n} bands, while something plays", n = bands)
        }
        Origin::Mixer(Heard::Programs) => say!("how loud each program is, when it changes"),
        Origin::Mixer(Heard::Outputs) => {
            say!("your speakers and headphones, when something about them changes")
        }
        Origin::Mixer(Heard::Microphones) => say!("your microphones, when something about them changes"),
        Origin::Batteries => {
            say!("how full the batteries of your mouse, headset and so on are, every 5 minutes")
        }
        Origin::Notices => say!("the notifications of Windows, looked for every 3 s"),
        Origin::Questions => {
            say!("notifications with buttons, looked for every 3 s, and what programs ask Reshell")
        }
        Origin::Clips(c) if c.pictures => {
            say!("the texts and pictures in the clipboard history of Windows, when it changes")
        }
        Origin::Clips(_) => say!("the texts in the clipboard history of Windows, when it changes"),
        Origin::NewFiles => say!("the kinds of new files that Windows and your programs offer, once"),
        Origin::Search { folders, find } => {
            say!(
                "files by their names in {folders} and all folders inside, while my.{name} has letters",
                folders = folders.join(", "),
                name = find
            )
        }
        Origin::Folder { folder, .. } => {
            say!("the names in the folder {folder}, when they change", folder = folder)
        }
        Origin::Items(i) => items(i),
        Origin::Counter { path, every, .. } if f.from.lists() => {
            say!("the counters {path}, as a list every {n} s", path = path, n = every)
        }
        Origin::Counter { path, every, .. } => {
            say!("the counter {path}, every {n} s", path = path, n = every)
        }
        Origin::Web(w) => {
            let whole = w.whole();
            let asks: Vec<&str> = w.asks().into_iter().filter(|n| Some(*n) != whole).collect();
            let asks = asks.join(", ");
            let host =
                whole.map_or(w.host.clone(), |n| say!("the address that is filled in for {name}", name = n));
            let what = match w.form {
                Reads::Feed => say!("the news from {host}, every {n} s", host = host, n = w.every),
                _ => say!("an answer from {host}, every {n} s", host = host, n = w.every),
            };
            match &asks[..] {
                "" => what,
                asks => say!("{what}, with what is filled in for {names}", what = what, names = asks),
            }
        }
        Origin::Helper(h) => {
            say!("what your helper {name} says, when it says something new", name = h.helper)
        }
    };
    format!("data.{}: {what}", f.name)
}

fn items(i: &reshell_skin::Items) -> String {
    let kinds = i.kinds.iter().map(|k| words::of(&format!("{}s", k.name()))).collect::<Vec<_>>().join(", ");
    let day = i.day.as_ref().map_or_else(|| say!("today"), |d| say!("the day in my.{name}", name = d));
    let days = match (i.back, i.ahead) {
        (0, 0) => day,
        (0, n) => say!("{day} and {n} days after it", day = day, n = n),
        (n, 0) => say!("{day} and {n} days before it", day = day, n = n),
        (n, m) => say!("{day}, {n} days before it and {m} after", day = day, n = n, m = m),
    };
    say!("{kinds} of {days}, when they change", kinds = kinds, days = days)
}

/// A source that open panels show.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Shows {
    /// Its place in the skin.
    pub feed: usize,
    /// Whether they show how far the song is.
    pub position: bool,
    /// Where they are in the folder, each place once. Notifications, copied texts and searches have the first place only. Empty for other sources.
    pub places: Vec<Vec<String>>,
    /// What a search looks for. `None`: too little is typed.
    pub sought: Option<String>,
    /// The days of events, tasks and notes. `None`: its text is no day.
    pub span: Option<Span>,
    /// How a folder is shown.
    pub view: FolderView,
    /// The skin may go to other computers.
    pub far: bool,
}

/// Where the panels that ask for one source are in it, each place once. `true`: it is on the screen there. `false`: only the
/// script of that panel knows its name. A menu often has the script of its window, and would have the first folder read with
/// all that is in it, so that one counts only when nobody shows the source.
pub fn places_of<'a>(asking: impl Iterator<Item = (bool, &'a [String])>) -> Vec<Vec<String>> {
    let (mut shown, mut said) = (vec![], vec![]);
    for (on_screen, place) in asking {
        let all: &mut Vec<Vec<String>> = if on_screen { &mut shown } else { &mut said };
        if !all.iter().any(|o| o == place) {
            all.push(place.to_vec());
        }
    }
    match (shown.is_empty(), said.is_empty()) {
        (false, _) => shown,
        (_, false) => said,
        _ => vec![vec![]],
    }
}

/// Everything that these skins show, each thing once and as often as the one that wants it most often.
pub fn wanted<'a>(all: impl Iterator<Item = (&'a Skin, &'a Pages, &'a [Shows])>) -> Wanted {
    let mut counters: BTreeMap<Counter, f32> = BTreeMap::new();
    let mut media: Option<bool> = None;
    let (mut folders, mut notices, mut clips) = (BTreeSet::new(), false, BTreeSet::new());
    let (mut questions, mut new_files, mut batteries) = (false, false, false);
    let (mut quests, mut items) = (BTreeSet::new(), BTreeSet::new());
    let mut asked: BTreeMap<Page, Duration> = BTreeMap::new();
    let (mut pings, mut sound) = (BTreeMap::<Target, f32>::new(), BTreeSet::new());
    let (mut mixer, mut helpers) = (BTreeSet::new(), BTreeMap::<String, BTreeSet<Cut>>::new());
    for (skin, pages, shows) in all {
        for (feed, s) in shows.iter().filter_map(|s| Some((skin.feeds.get(s.feed)?, s))) {
            let Some(what) = about(feed, &[], s, pages) else { continue };
            match (what, &feed.from) {
                (About::Counter(c), Origin::Counter { every, .. }) => {
                    let least = counters.entry(c).or_insert(*every);
                    *least = least.min(*every);
                }
                (About::Ping(t), Origin::Ping { every, .. }) => {
                    let least = pings.entry(t).or_insert(*every);
                    *least = least.min(*every);
                }
                (About::Sound(n), _) => _ = sound.insert(n),
                (About::Mixer(h), _) => _ = mixer.insert(h),
                (About::Folder(_), _) => {
                    let all = s.places.iter().filter_map(|p| about(feed, p, s, pages));
                    folders.extend(all.filter_map(|a| if let About::Folder(l) = a { Some(l) } else { None }));
                }
                (About::Notices, _) => notices = true,
                (About::Questions, _) => (notices, questions) = (true, true),
                (About::Clips(c), _) => _ = clips.insert(c),
                (About::NewFiles, _) => new_files = true,
                (About::Batteries, _) => batteries = true,
                (About::Search(q), _) => _ = quests.insert(q),
                (About::Items(s), _) => _ = items.insert(s),
                (About::Web(p), _) => {
                    let every = pages[&feed.name].1;
                    let least = asked.entry(p).or_insert(every);
                    *least = every.min(*least);
                }
                (About::Helper(name, cut), _) => _ = helpers.entry(name).or_default().insert(cut),
                _ => media = Some(s.position || media == Some(true)),
            }
        }
    }
    let every = |(c, s)| (c, Duration::from_secs_f32(s));
    let pings = pings.into_iter().map(|(t, s)| (t, Duration::from_secs_f32(s))).collect();
    let pages = asked.into_iter().collect();
    Wanted {
        counters: counters.into_iter().map(every).collect(),
        media,
        folders,
        notices,
        questions,
        clips,
        new_files,
        quests,
        items,
        pages,
        pings,
        sound,
        mixer,
        batteries,
        helpers: helpers.into_iter().map(|(n, c)| (n, c.into_iter().collect())).collect(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::desk::Desk;
    use reshell_skin::parse;
    use std::rc::Rc;

    fn skin(gpu: &str, every: u8) -> Skin {
        let counter = r"counter='\GPU Engine(*)\Usage'";
        let src = format!(
            "[data.{gpu}]\nfrom='counter'\n{counter}\njoin='sum'\nevery={every}\n[data.song]\nfrom='media'"
        );
        parse(&src).unwrap_or_else(|e| panic!("{e}"))
    }

    #[test]
    fn skins_share_one_reading() {
        let (a, b) = (skin("gpu", 5), skin("card", 2));
        let none = Pages::new();
        let of = |x: &[Shows], y: &[Shows]| wanted([(&a, &none, x), (&b, &none, y)].into_iter());
        let one = |feed, position| Shows { feed, position, places: vec![], ..Default::default() };
        assert_eq!(of(&[], &[]), Wanted::default());
        let both = of(&[one(0, false), one(1, false)], &[one(0, false), one(1, true)]);
        assert_eq!((both.counters.len(), both.counters[0].1.as_secs(), both.media), (1, 2, Some(true)));
        let alone = of(&[one(0, false), one(1, false)], &[]);
        assert_eq!((alone.counters[0].1.as_secs(), alone.media), (5, Some(false)));
    }

    #[test]
    fn skins_share_a_ping_and_the_sound() {
        let skin = |every: u8, bands: u8| {
            let src = format!(
                "[permissions]\nweb=['ping 192.168.1.1']\n[data.home]\nfrom='ping'\nhost='192.168.1.1'\nevery={every}\n\
                 [data.s]\nfrom='sound'\nbands={bands}"
            );
            parse(&src).unwrap_or_else(|e| panic!("{e}"))
        };
        let (a, b, none) = (skin(30, 8), skin(10, 16), Pages::new());
        let both = [0, 1].map(|feed| Shows { feed, places: vec![vec![]], ..Default::default() });
        let of = |x: &[Shows], y: &[Shows]| wanted([(&a, &none, x), (&b, &none, y)].into_iter());
        let all = of(&both, &both);
        assert_eq!((all.pings.len(), all.pings[0].1.as_secs()), (1, 10));
        assert_eq!(all.sound, BTreeSet::from([8, 16]));
        assert_eq!(of(&both[1..], &[]), Wanted { sound: BTreeSet::from([8]), ..Default::default() });
        assert_eq!(explained(&a.feeds[0]), "data.home: whether 192.168.1.1 answers a ping, every 30 s");
        assert_eq!(
            explained(&a.feeds[1]),
            "data.s: how loud the sound of this computer is, in 8 bands, while something plays"
        );
    }

    #[test]
    fn each_place_in_a_folder_is_read_once() {
        let src = "[permissions]\nfolders=['Desktop']\n[data.desk]\nfrom='folder'\nfolder='Desktop'";
        let skin = parse(src).unwrap_or_else(|e| panic!("{e}"));
        let inside = vec!["in".to_string()];
        let one = |places: &[Vec<String>]| [Shows { places: places.into(), ..Default::default() }];
        let (a, b) = (one(&[vec![], inside.clone()]), one(&[vec![]]));
        let none = Pages::new();
        let got = wanted([(&skin, &none, &a[..]), (&skin, &none, &b[..])].into_iter()).folders;
        let ways: Vec<_> = got.iter().map(|l| (&l.root[..], l.inside.clone())).collect();
        assert_eq!(ways, [("Desktop", vec![]), ("Desktop", inside)]);
        assert_eq!(explained(&skin.feeds[0]), "data.desk: the names in the folder Desktop, when they change");
    }

    #[test]
    fn a_menu_with_the_script_of_its_window_has_nothing_of_its_own_read() {
        let (top, inside): (&[String], &[String]) = (&[], &["in".to_string()]);
        let of = |all: &[(bool, &[String])]| places_of(all.iter().copied());
        assert_eq!(of(&[(false, top), (true, inside), (true, inside)]), [inside.to_vec()]);
        assert_eq!(of(&[(true, inside), (true, top)]), [inside.to_vec(), vec![]]);
        assert_eq!(of(&[(false, inside)]), [inside.to_vec()], "a script alone can still ask");
        assert_eq!(of(&[]), [vec![]; 1] as [Vec<String>; 1]);
    }

    #[test]
    fn the_words_of_a_filter_are_the_same_for_both() {
        assert_eq!(reshell_skin::FILTERS, reshell_sources::FILTERS);
    }

    #[test]
    fn notifications_are_looked_for_only_when_shown() {
        let src = "[permissions]\nnotifications=true\n[data.n]\nfrom='notifications'";
        let skin = parse(src).unwrap_or_else(|e| panic!("{e}"));
        let shows = [Shows { places: vec![vec![]], ..Default::default() }];
        let none = Pages::new();
        let of = |s: &[Shows]| wanted([(&skin, &none, s)].into_iter());
        assert_eq!(of(&[]), Wanted::default());
        assert_eq!(of(&shows), Wanted { notices: true, ..Default::default() });
        assert_eq!(explained(&skin.feeds[0]), "data.n: the notifications of Windows, looked for every 3 s");
    }

    #[test]
    fn one_helper_runs_for_all_that_show_it() {
        let src = |pick: &str| {
            let s = format!(
                "[permissions]\nhelpers=['gpu']\n[data.c]\nfrom='helper'\nhelper='gpu'\npick={{ {pick} }}"
            );
            parse(&s).unwrap_or_else(|e| panic!("{e}"))
        };
        let (a, b, c) = (src("heat='t'"), src("heat='t'"), src("fan='f'"));
        let shows = [Shows { places: vec![vec![]], ..Default::default() }];
        let none = Pages::new();
        let of = |all: &[&Skin]| wanted(all.iter().map(|s| (*s, &none, &shows[..]))).helpers;
        assert_eq!(of(&[&a, &b])["gpu"].len(), 1);
        assert_eq!((of(&[&a, &b, &c]).len(), of(&[&a, &b, &c])["gpu"].len()), (1, 2));
        assert_eq!(explained(&a.feeds[0]), "data.c: what your helper gpu says, when it says something new");
    }

    #[test]
    fn what_was_copied_is_read_only_with_a_yes_of_its_own() {
        let src = "[permissions]\nclipboard=true\nlaunch=true\n[data.c]\nfrom='clipboard'\n[panel.a]\nplace='top'\n\
                   content=['t']\n[part.t]\ntext='{data.c.count}'";
        let mut d = Desk::new(Default::default(), parse(src).unwrap_or_else(|e| panic!("{e}")), 1);
        assert_eq!(
            explained(&d.live.skin().feeds[0]),
            "data.c: the texts in the clipboard history of Windows, when it changes"
        );
        let told = Rc::new(reshell_skin::Answer { known: true, ..Default::default() });
        // The answer about everything else says nothing about this.
        for (leave, clips, may) in [
            (None, None, false),
            (Some(true), None, false),
            (Some(false), Some(true), true),
            (Some(true), Some(false), false),
        ] {
            d.answered(leave);
            d.answered_clips(clips);
            assert_eq!(
                (d.may_see(&Origin::Clips(Copied::default())), d.asks_for_clips()),
                (may, clips.is_none())
            );
        }
        d.answered_clips(Some(true));
        d.session.hear("c", &told);
        d.answered(Some(false));
        assert!(d.session.fed.contains_key("c"));
        d.answered_clips(Some(false));
        assert!(d.session.fed.is_empty(), "after a no it is forgotten");
        let shows = [Shows { places: vec![vec![]], ..Default::default() }];
        let none = Pages::new();
        let of = |s: &[Shows]| wanted([(d.live.skin(), &none, s)].into_iter());
        let clips = BTreeSet::from([Copied::default()]);
        assert_eq!((of(&[]).clips.len(), of(&shows)), (0, Wanted { clips, ..Default::default() }));
    }

    #[test]
    fn nothing_is_looked_for_before_something_is_typed() {
        let src = "[permissions]\nsearch=['Music','Desktop']\nlaunch=true\n[my]\nx=''\n[data.s]\nfrom='search'\n\
                   folders=['Music']\nfind='my.x'\n[panel.a]\nplace='top'\ncontent=['t']\n[part.t]\ntext='{data.s.count}'";
        let mut d = Desk::new(Default::default(), parse(src).unwrap_or_else(|e| panic!("{e}")), 1);
        assert_eq!(
            explained(&d.live.skin().feeds[0]),
            "data.s: files by their names in Music and all folders inside, while my.x has letters"
        );
        let from = d.live.skin().feeds[0].from.clone();
        let of = |d: &Desk| {
            let shows = [Shows {
                feed: 0,
                places: vec![vec![]],
                sought: d.session.sought(&from),
                ..Default::default()
            }];
            wanted([(d.live.skin(), &Pages::new(), &shows[..])].into_iter()).quests
        };
        for (typed, sought) in
            [("", None), (" r ", None), (" re ", Some("re")), ("Red boat", Some("Red boat"))]
        {
            d.session.my.insert("x".into(), reshell_skin::Val::Text(typed.into()));
            let quest = |w: &str| Quest { roots: vec!["Music".into()], words: w.into(), within: None };
            assert_eq!(of(&d), sought.map(quest).into_iter().collect(), "{typed}");
        }
        // An answer about anything else says nothing about this.
        d.answered(Some(true));
        d.answered_clips(Some(true));
        assert!(!d.may_see(&from) && d.asks_for_search());
        d.answered_search(Some(true));
        d.session.hear("s", &Rc::new(crate::searches::idle()));
        assert!(d.may_see(&from) && !d.asks_for_search() && d.session.fed.contains_key("s"));
        d.answered_search(Some(false));
        assert!(!d.may_see(&from) && d.session.fed.is_empty(), "after a no it is forgotten");
    }

    #[test]
    fn check_names_each_source() {
        let all: Vec<_> = skin("gpu", 5).feeds.iter().map(explained).collect();
        assert_eq!(all[0], r"data.gpu: the counter \GPU Engine(*)\Usage, every 5 s");
        assert_eq!(all[1], "data.song: what is playing, when it changes");
        let src = "[permissions]\nitems=['event','task']\n[my]\nd=''\n[data.a]\nfrom='items'\n\
                   [data.b]\nfrom='items'\nkinds='task'\nday='my.d'\nahead=6";
        let all: Vec<_> = parse(src).unwrap_or_else(|e| panic!("{e}")).feeds.iter().map(explained).collect();
        let what = "of today, when they change";
        assert_eq!(all[0], format!("data.a: events, tasks {what}"));
        let what = "of the day in my.d and 6 days after it, when they change";
        assert_eq!(all[1], format!("data.b: tasks {what}"));
    }
}
