//! Folders on a real disk, made for this and deleted again.
mod cloud;
use cloud::Cloud;
use reshell_sources::*;
use std::fs::{create_dir, create_dir_all, remove_dir, remove_dir_all, rename, write};
use std::os::windows::fs::OpenOptionsExt;
use std::os::windows::process::CommandExt;
use std::path::{Path, PathBuf};
use std::sync::mpsc::{Receiver, channel};
use std::time::{Duration, Instant};

const LONGEST: Duration = Duration::from_secs(30);

/// Gone when the test is over, also when it failed.
struct Place(PathBuf);

impl Place {
    fn new(name: &str) -> Place {
        let p = std::env::temp_dir().join(format!("reshell folders {} {name}", std::process::id()));
        create_dir_all(&p).unwrap();
        // In full letters. Windows may call the folder of the person by a short name.
        Place(PathBuf::from(p.canonicalize().unwrap().to_str().unwrap().trim_start_matches(r"\\?\")))
    }
    fn join(&self, name: &str) -> PathBuf {
        self.0.join(name)
    }
}
impl Drop for Place {
    fn drop(&mut self) {
        let _ = remove_dir_all(&self.0);
    }
}

fn look(root: &Path, inside: &[&str]) -> Look {
    let inside = inside.iter().map(|s| s.to_string()).collect();
    Look { root: root.to_str().unwrap().into(), inside, ..Default::default() }
}

/// Those with the letters in them, in their order.
fn rank(names: &[&str], words: &str) -> Vec<usize> {
    (0..names.len()).filter(|i| names[*i].to_lowercase().contains(words)).collect()
}

struct Watcher(Folders, Receiver<(Look, Answer<Listing>)>);

impl Watcher {
    fn new(all: &[&Look]) -> Watcher {
        let (tx, rx) = channel();
        let tell = move |n| {
            let _ = tx.send(n);
        };
        let mut w = Watcher(Folders::new(rank, tell), rx);
        w.watch(all);
        w
    }
    fn watch(&mut self, all: &[&Look]) {
        self.0.watch(all.iter().map(|&l| l.clone()).collect());
    }
    fn next(&self) -> Answer<Listing> {
        self.1.recv_timeout(LONGEST).expect("news").1
    }
    /// Waits for news like this. What comes before may be half of a change.
    fn until(&self, what: &str, good: impl Fn(&Answer<Listing>) -> bool) {
        let end = Instant::now() + LONGEST;
        while let Ok((_, n)) = self.1.recv_timeout(end.saturating_duration_since(Instant::now())) {
            if good(&n) {
                return;
            }
        }
        panic!("{what}: nothing came");
    }
    fn quiet(&self, time: Duration) {
        assert!(self.1.recv_timeout(time).is_err(), "nothing is new");
    }
}

fn once(l: &Look) -> Answer<Listing> {
    Watcher::new(&[l]).next()
}
fn names(l: &Listing) -> Vec<&str> {
    l.items.iter().map(Item::name).collect()
}
/// Another way to get to `to`, as anybody can make without being an administrator.
fn junction(at: &Path, to: &Path) {
    let line = format!("/c mklink /J \"{}\" \"{}\"", at.display(), to.display());
    let made = std::process::Command::new("cmd").raw_arg(line).output().unwrap();
    assert!(made.status.success());
}

#[test]
fn a_folder_says_what_is_in_it() {
    let p = Place::new("list");
    for f in ["b.txt", "a.PNG", "Game.lnk", "none"] {
        write(p.join(f), b"12345").unwrap();
    }
    create_dir(p.join("z")).unwrap();
    write(p.join("secret.txt"), b"").unwrap();
    let hide = std::process::Command::new("attrib").arg("+h").arg(p.join("secret.txt")).status();
    assert!(hide.unwrap().success());
    let all = once(&look(&p.0, &[])).unwrap();
    assert_eq!((names(&all), all.more), (vec!["z", "a.PNG", "b.txt", "Game", "none"], 0));
    let kinds: Vec<_> = all.items.iter().map(|i| (i.kind, i.ending.as_str(), i.size)).collect();
    let (file, five) = (Kind::File, Some(5));
    let game = (Kind::Link, "lnk", five);
    assert_eq!(
        kinds,
        [(Kind::Folder, "", None), (file, "png", five), (file, "txt", five), game, (file, "", five)]
    );
    assert!(all.items.iter().all(|i| i.changed.len() == 19 && !i.online && !i.dressed));
    let some = Look { only: vec!["png".into()], ..look(&p.0, &[]) };
    assert_eq!(names(&once(&some).unwrap()), ["z", "a.PNG"]);
}

#[test]
fn the_computer_has_its_disks_and_what_is_on_them() {
    let p = Place::new("computer");
    write(p.join("a.txt"), b"1").unwrap();
    let computer = |inside: Vec<String>| Look { root: COMPUTER.into(), inside, ..look(&p.0, &[]) };
    let way = way_of(p.0.to_str().unwrap()).unwrap();
    assert!(once(&computer(vec![])).unwrap().items.iter().any(|i| i.file == way[0]));
    assert_eq!(names(&once(&computer(way.clone())).unwrap()), ["a.txt"]);
    assert_eq!(path_of(COMPUTER, &[], &way[0]), Ok(format!(r"{}\", way[0]).into()));
    assert!(path_of(COMPUTER, &way, "a.txt").unwrap().is_file());
    // The list of disks is no folder: nothing can be put into it, and nothing in it can get another name.
    assert!(hold(COMPUTER, &[]).is_err() && hold(COMPUTER, &way).is_ok());
    for bad in [vec!["Users"], vec![r"C:\"], vec!["C:", ".."], vec![r"\\server\a"]] {
        assert!(once(&computer(bad.iter().map(|b| b.to_string()).collect())).is_err(), "{bad:?}");
    }
}

#[test]
fn there_is_no_way_out() {
    let p = Place::new("out");
    let (home, other) = (p.join("home"), p.join("other"));
    for d in [&home, &other, &home.join("in")] {
        create_dir(d).unwrap();
    }
    write(other.join("private.txt"), b"").unwrap();
    junction(&home.join("way"), &other);
    junction(&home.join("round"), &home);
    // One that only begins with the same letters.
    create_dir(p.join("home2")).unwrap();
    junction(&home.join("near"), &p.join("home2"));
    assert_eq!(once(&look(&home, &["in"])), Ok(Listing::default()));
    let (up, through) = (r"..\other", r"in\..\..\other");
    for way in [
        &[".."][..],
        &["..", "other"],
        &["way"],
        &["near"],
        &["round"],
        &[up],
        &[through],
        &[r"C:\"],
        &[""],
        &["in", "."],
    ] {
        let got = once(&look(&home, way));
        assert!(got.is_err(), "{way:?}");
        assert!(!got.unwrap_err().contains("other"), "no names in a message");
        let inside: Vec<String> = way.iter().map(|s| s.to_string()).collect();
        assert!(path_of(home.to_str().unwrap(), &inside, "private.txt").is_err(), "{way:?}");
    }
    // As an entry it is there, and says what it is.
    let all = once(&look(&home, &[])).unwrap();
    let way = all.items.iter().find(|i| i.file == "way").unwrap();
    assert_eq!((way.kind, way.size), (Kind::Link, None));
    for bad in ["..", r"..\other\private.txt", "", "a:b"] {
        assert!(path_of(home.to_str().unwrap(), &[], bad).is_err(), "{bad}");
    }
    let good = path_of(home.to_str().unwrap(), &["in".into()], "a.txt").unwrap();
    assert!(good.ends_with(r"home\in\a.txt") && !good.to_str().unwrap().starts_with(r"\\"));
}

/// A folder can become a link while a panel shows it.
#[test]
fn a_folder_that_turns_into_a_link_is_left() {
    let p = Place::new("turns");
    let (home, other) = (p.join("home"), p.join("other"));
    create_dir_all(home.join("in")).unwrap();
    create_dir(&other).unwrap();
    write(other.join("private.txt"), b"").unwrap();
    let w = Watcher::new(&[&look(&home, &["in"])]);
    assert_eq!(w.next(), Ok(Listing::default()));
    remove_dir(home.join("in")).unwrap();
    junction(&home.join("in"), &other);
    w.until("a refusal", Result::is_err);
}

#[test]
fn news_come_only_when_something_changes() {
    let p = Place::new("news");
    let l = look(&p.0, &[]);
    let mut w = Watcher::new(&[&l]);
    assert_eq!(w.next(), Ok(Listing::default()));
    w.quiet(Duration::from_millis(500));
    write(p.join("a.txt"), b"1").unwrap();
    w.until("a file", |n| n.as_ref().is_ok_and(|l| names(l) == ["a.txt"] && l.items[0].size == Some(1)));
    rename(p.join("a.txt"), p.join("b.txt")).unwrap();
    w.until("a new name", |n| n.as_ref().is_ok_and(|l| names(l) == ["b.txt"]));
    // Many changes are few news.
    for i in 0..300 {
        write(p.join(&format!("{i}")), b"").unwrap();
    }
    let mut count = 0;
    while w.1.recv_timeout(Duration::from_secs(2)).is_ok() {
        count += 1;
    }
    assert!((1..=4).contains(&count), "{count}");
    w.watch(&[]);
    std::thread::sleep(Duration::from_millis(300));
    write(p.join("later"), b"").unwrap();
    w.quiet(Duration::from_millis(1500));
}

#[test]
fn many_folders_can_be_watched_without_holding_them() {
    let p = Place::new("loose");
    create_dir_all(p.join("a\\b")).unwrap();
    let l = Look { loose: true, ..look(&p.0, &["a", "b"]) };
    let w = Watcher::new(&[&l]);
    assert_eq!(w.next().unwrap().items.len(), 0);
    write(p.join("a\\b\\new.txt"), "x").unwrap();
    w.until("a new file", |n| n.as_ref().is_ok_and(|l| names(l) == ["new.txt"]));
    w.quiet(Duration::from_secs(3));
    // The folder around it can get another name, and then this one is gone.
    rename(p.join("a"), p.join("c")).unwrap();
    w.until("the end", Result::is_err);
}

/// Windows' clock goes in steps, so a file that comes right after the reading can leave the time of the folder as it was.
#[test]
fn a_change_in_the_same_moment_is_seen() {
    let p = Place::new("moment");
    create_dir_all(p.join("a")).unwrap();
    let w = Watcher::new(&[&Look { loose: true, ..look(&p.0, &["a"]) }]);
    assert_eq!(w.next().unwrap().items.len(), 0);
    let time = p.join("a").metadata().unwrap().modified().unwrap();
    write(p.join("a\\new.txt"), "x").unwrap();
    let mut folder = std::fs::OpenOptions::new();
    // FILE_WRITE_ATTRIBUTES, and FILE_FLAG_BACKUP_SEMANTICS, without which no folder can be opened.
    folder.access_mode(0x100).custom_flags(0x0200_0000);
    folder.open(p.join("a")).unwrap().set_modified(time).unwrap();
    w.until("a new file", |n| n.as_ref().is_ok_and(|l| names(l) == ["new.txt"]));
}

#[test]
fn a_folder_goes_away_and_comes_back() {
    let p = Place::new("away");
    let home = p.join("home");
    create_dir_all(home.join("in")).unwrap();
    let (top, inner) = (look(&home, &[]), look(&home, &["in"]));
    let w = Watcher::new(&[&top]);
    assert_eq!(names(&w.next().unwrap()), ["in"]);
    // Being shown must not keep a folder from being deleted.
    remove_dir_all(&home).unwrap();
    w.until("the end", |n| n.as_ref().is_err_and(|e| !e.contains("home")));
    create_dir_all(home.join("in")).unwrap();
    w.until("the way back", |n| n.as_ref().is_ok_and(|l| names(l) == ["in"]));

    let w = Watcher::new(&[&inner]);
    assert_eq!(w.next(), Ok(Listing::default()));
    rename(home.join("in"), home.join("other")).unwrap();
    w.until("another name", Result::is_err);
}

/// The names lie in the folder itself, so this many take a while to make and hardly any time to read.
#[test]
fn a_hundred_thousand_entries() {
    const ALL: usize = 100_000;
    let p = Place::new("many");
    std::thread::scope(|s| {
        for part in 0..8 {
            let p = &p;
            s.spawn(move || {
                (part..ALL).step_by(8).for_each(|i| write(p.join(&format!("f{i}")), b"").unwrap())
            });
        }
    });
    let begin = Instant::now();
    let all = once(&look(&p.0, &[])).unwrap();
    let time = begin.elapsed();
    println!("{ALL} entries in {time:?}");
    assert_eq!((all.items.len(), all.more), (MOST_FILES, ALL - MOST_FILES));
    assert!(all.items.iter().enumerate().all(|(i, e)| e.file == format!("f{i}")), "the first by name");
    assert!(time < Duration::from_secs(10), "{time:?}");
}

/// Nobody is there to deliver these files, so whoever opened one to look inside would fail or hang.
#[test]
fn files_that_are_only_online_stay_there() {
    let p = Place::new("cloud");
    let Some(cloud) = Cloud::new(&p.0) else {
        println!("left out: this Windows has no files that are only online");
        return;
    };
    cloud.file("film.mp4", 5_000_000_000);
    write(p.join("here.txt"), b"123").unwrap();
    let all = once(&look(&p.0, &[])).unwrap();
    let got: Vec<_> = all.items.iter().map(|i| (i.name(), i.kind, i.size, i.online)).collect();
    let film = ("film.mp4", Kind::File, Some(5_000_000_000), true);
    assert_eq!(got, [film, ("here.txt", Kind::File, Some(3), false)]);
    // Still not here: Windows would have taken the mark away.
    assert!(once(&look(&p.0, &[])).unwrap().items[0].online);
}

#[test]
fn the_folders_of_windows() {
    // A computer may not have them all, but never may it be somewhere else.
    for f in ["Desktop", "Documents", "Downloads", "Pictures", "Music", "Videos", "Recent"] {
        let l = Look { root: f.into(), sort: Sort::Changed, ..Default::default() };
        let got = once(&l);
        assert!(got.is_ok_and(|l| l.items.len() <= MOST_FILES), "{f}");
    }
    assert!(once(&look(Path::new("Secrets"), &[])).is_err());
    assert!(once(&look(Path::new(r"\\localhost\C$"), &[])).is_err(), "only this computer");
}

#[test]
fn what_windows_hides_is_shown_when_somebody_wants_it() {
    let p = Place::new("hides");
    for f in ["a.txt", "hidden.txt", "both.txt", "system.txt"] {
        write(p.join(f), "x").unwrap();
    }
    create_dir(p.join("folder")).unwrap();
    let mark = |file: &str, marks: &[&str]| {
        let done = std::process::Command::new("attrib")
            .args(marks)
            .arg(p.join(file))
            .creation_flags(0x0800_0000)
            .status();
        assert!(done.unwrap().success());
    };
    mark("hidden.txt", &["+h"]);
    mark("both.txt", &["+h", "+s"]);
    mark("system.txt", &["+s"]);
    mark("folder", &["+h"]);
    let names = |hidden| {
        let l = Look { hidden, ..look(&p.0, &[]) };
        let all = Watcher::new(&[&l]).next().unwrap().items;
        all.into_iter().map(|i| (i.file, i.hidden)).collect::<Vec<_>>()
    };
    let of = |all: &[(&str, bool)]| all.iter().map(|a| (a.0.to_string(), a.1)).collect::<Vec<_>>();
    assert_eq!(names(false), of(&[("a.txt", false), ("system.txt", false)]));
    let all = [("folder", true), ("a.txt", false), ("hidden.txt", true), ("system.txt", false)];
    assert_eq!(names(true), of(&all), "those of Windows itself stay out");
    mark("both.txt", &["-h", "-s"]);
}

#[test]
fn a_folder_can_show_less_and_in_groups() {
    let p = Place::new("less");
    create_dir(p.join("Boats")).unwrap();
    for (f, n) in [("boat.png", 5), ("red boat.txt", 40_000), ("sail.png", 5), ("empty.txt", 0)] {
        write(p.join(f), vec![0; n]).unwrap();
    }
    let see = |l: Look| -> Vec<(String, &'static str)> {
        Watcher::new(&[&l]).next().unwrap().items.into_iter().map(|i| (i.file, i.group)).collect()
    };
    let names = |l: Look| see(l).into_iter().map(|e| e.0).collect::<Vec<_>>();
    let all = || look(&p.0, &[]);
    assert_eq!(names(Look { find: "boat".into(), ..all() }), ["Boats", "boat.png", "red boat.txt"]);
    let filter = |words: &[&str]| words.iter().map(|w| w.to_string()).collect::<Vec<_>>();
    assert_eq!(names(Look { filter: filter(&["pictures", "today"]), ..all() }), ["boat.png", "sail.png"]);
    assert!(names(Look { filter: filter(&["older"]), ..all() }).is_empty());
    let got =
        see(Look { group: Some((Sort::Size, false)), filter: filter(&["pictures", "documents"]), ..all() });
    let want =
        [("empty.txt", "Empty"), ("boat.png", "Tiny"), ("sail.png", "Tiny"), ("red boat.txt", "Small")];
    assert_eq!(got, want.map(|w| (w.0.to_string(), w.1)));
    assert!(see(all()).iter().all(|e| e.1.is_empty()));
}

/// Another computer, for which this one stands. Windows shares each disk by itself, unless somebody has switched that off.
#[test]
fn a_folder_of_another_computer() {
    let p = Place::new("far");
    create_dir(p.join("In")).unwrap();
    write(p.join("In").join("a.txt"), b"1").unwrap();
    let here = p.0.to_str().unwrap().to_string();
    let far = format!(r"\\LocalHost\{}${}", &here[..1], &here[2..]);
    if !Path::new(&far).is_dir() {
        return eprintln!("left out: this computer shares nothing");
    }
    let way = way_of(&format!(r"{far}\in")).unwrap();
    assert_eq!((way[0].as_str(), way.last().unwrap().as_str()), (r"\\localhost", "In"));
    assert_eq!(way_of(&format!(r"{far}\In\a.txt")).as_ref(), Ok(&way), "the folder of a file");
    assert!(is_far(&way) && written(&way).eq_ignore_ascii_case(&format!(r"{far}\In")));
    let look = |inside: &[String], far| Look {
        root: COMPUTER.into(),
        inside: inside.into(),
        far,
        ..Default::default()
    };
    let l = look(&way, true);
    assert_eq!(names(&once(&l).unwrap()), ["a.txt"]);
    assert!(once(&look(&way, false)).is_err(), "without the leave for it");
    // The folders that it shares. Those of Windows itself count as hidden.
    let all = once(&Look { hidden: true, ..look(&way[..1], true) }).unwrap();
    assert!(all.items.iter().any(|i| i.file.eq_ignore_ascii_case(&way[1]) && i.kind == Kind::Folder));
    // News come from there as well, and what is there can be held and opened.
    let w = Watcher::new(&[&l]);
    w.next().unwrap();
    write(p.join("In").join("b.txt"), b"2").unwrap();
    w.until("a new file", |n| n.as_ref().is_ok_and(|l| names(l) == ["a.txt", "b.txt"]));
    drop(w);
    assert!(hold(COMPUTER, &way).is_ok() && path_of(COMPUTER, &way, "a.txt").unwrap().is_file());
    assert!(way_of(&format!(r"{far}\none")).is_err() && way_of(r"\\localhost\no such share\a").is_err());
}

/// An address that nobody has: it takes Windows 20 seconds to give up.
#[test]
fn a_computer_that_is_silent_holds_up_no_other_folder() {
    let p = Place::new("silent");
    write(p.join("a.txt"), b"1").unwrap();
    let far = [r"\\192.0.2.1".to_string(), "a".into()];
    let silent = Look { root: COMPUTER.into(), inside: far.into(), far: true, ..Default::default() };
    let begin = Instant::now();
    let w = Watcher::new(&[&silent, &look(&p.0, &[])]);
    // Some networks refuse the address at once, and that news may come first. It holds up nobody.
    let first = loop {
        let left = Duration::from_secs(3).saturating_sub(begin.elapsed());
        let (l, news) = w.1.recv_timeout(left).expect("news of the other folder");
        if l != silent {
            break news;
        }
    };
    assert_eq!(names(&first.unwrap()), ["a.txt"]);
}

/// The names of what is really in the bin are never written anywhere.
#[test]
fn the_bin_can_be_read_like_a_folder() {
    let by = |root: &str, inside: &[&str]| look(Path::new(root), inside);
    let (own, through) = (once(&by(RECYCLE_BIN, &[])).unwrap(), once(&by(COMPUTER, &[RECYCLE_BIN])).unwrap());
    assert!(own == through, "both ways lead to the same");
    assert!(own.items.iter().all(|i| i.binned.is_some() && !i.name().starts_with("$R")));
    assert!(own.items.iter().all(|i| path_of(COMPUTER, &[RECYCLE_BIN.into()], &i.file).is_ok()));
    assert!(hold(COMPUTER, &[RECYCLE_BIN.into()]).is_err() && hold(RECYCLE_BIN, &[]).is_err());
    assert!(path_of(RECYCLE_BIN, &[], r"C:\Windows\win.ini").is_err());
}
