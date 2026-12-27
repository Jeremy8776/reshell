//! Folders on a real disk, made for this and deleted again.
use reshell_sources::*;
use std::fs::{create_dir, create_dir_all, remove_dir, remove_dir_all, rename, write};
use std::os::windows::process::CommandExt;
use std::path::{Path, PathBuf};
use std::sync::mpsc::{Receiver, channel};
use std::time::{Duration, Instant};
use windows::Win32::Storage::CloudFilters::*;
use windows::Win32::Storage::FileSystem::{FILE_ATTRIBUTE_NORMAL, FILE_BASIC_INFO};
use windows::core::{GUID, HSTRING, PCWSTR};

const LONGEST: Duration = Duration::from_secs(30);

/// Gone when the test is over, also when it failed.
struct Place(PathBuf);

impl Place {
    fn new(name: &str) -> Place {
        let p = std::env::temp_dir().join(format!("reshell folders {} {name}", std::process::id()));
        create_dir_all(&p).unwrap();
        Place(p)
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
    Look { root: root.to_str().unwrap().into(), inside, sort: Sort::Name, only: vec![] }
}

struct Watcher(Folders, Receiver<(Look, Answer<Listing>)>);

impl Watcher {
    fn new(all: &[&Look]) -> Watcher {
        let (tx, rx) = channel();
        let tell = move |n| {
            let _ = tx.send(n);
        };
        let mut w = Watcher(Folders::new(tell), rx);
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

/// A folder that Windows takes for one of a service such as OneDrive.
struct Cloud(HSTRING);

impl Cloud {
    /// `None` where Windows does not have it.
    fn new(p: &Path) -> Option<Cloud> {
        let name = HSTRING::from("Reshell test");
        let r = CF_SYNC_REGISTRATION {
            StructSize: size_of::<CF_SYNC_REGISTRATION>() as u32,
            ProviderName: PCWSTR(name.as_ptr()),
            ProviderVersion: PCWSTR(name.as_ptr()),
            ProviderId: GUID::from_u128(0x5f2b_7f0e_4f0c_4c1e_9b57_2f6d_0a5c_7e11),
            ..Default::default()
        };
        let mut how =
            CF_SYNC_POLICIES { StructSize: size_of::<CF_SYNC_POLICIES>() as u32, ..Default::default() };
        how.Hydration.Primary = CF_HYDRATION_POLICY_FULL;
        how.Population.Primary = CF_POPULATION_POLICY_ALWAYS_FULL;
        let at = HSTRING::from(p);
        unsafe { CfRegisterSyncRoot(&at, &r, &how, CF_REGISTER_FLAG_NONE) }.ok()?;
        Some(Cloud(at))
    }
    fn file(&self, name: &str, size: i64) {
        let (name, id) = (HSTRING::from(name), [1u8]);
        // The first second of 2026.
        let time = 134_116_992_000_000_000;
        let one = CF_PLACEHOLDER_CREATE_INFO {
            RelativeFileName: PCWSTR(name.as_ptr()),
            FsMetadata: CF_FS_METADATA {
                BasicInfo: FILE_BASIC_INFO {
                    CreationTime: time,
                    LastAccessTime: time,
                    LastWriteTime: time,
                    ChangeTime: time,
                    FileAttributes: FILE_ATTRIBUTE_NORMAL.0,
                },
                FileSize: size,
            },
            FileIdentity: id.as_ptr() as _,
            FileIdentityLength: 1,
            Flags: CF_PLACEHOLDER_CREATE_FLAG_MARK_IN_SYNC,
            ..Default::default()
        };
        unsafe { CfCreatePlaceholders(&self.0, &mut [one], CF_CREATE_FLAG_NONE, None) }.unwrap();
    }
}
impl Drop for Cloud {
    fn drop(&mut self) {
        let _ = unsafe { CfUnregisterSyncRoot(&self.0) };
    }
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
    for f in ["Desktop", "Documents", "Downloads", "Pictures", "Music", "Videos"] {
        let l = Look { root: f.into(), inside: vec![], sort: Sort::Changed, only: vec![] };
        let got = once(&l);
        assert!(got.is_ok_and(|l| l.items.len() <= MOST_FILES), "{f}");
    }
    assert!(once(&look(Path::new("Secrets"), &[])).is_err());
    assert!(once(&look(Path::new(r"\\localhost\C$"), &[])).is_err(), "only this computer");
}
