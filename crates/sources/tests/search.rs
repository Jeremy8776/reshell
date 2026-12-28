//! Files by a part of their name, in folders made for this and deleted again.
mod cloud;
use cloud::Cloud;
use reshell_sources::*;
use std::fs::{create_dir_all, remove_dir_all, write};
use std::os::windows::process::CommandExt;
use std::path::{Path, PathBuf};
use std::sync::mpsc::{Receiver, channel};
use std::time::{Duration, Instant};

const LONGEST: Duration = Duration::from_secs(30);

/// Gone when the test is over, also when it failed.
struct Place(PathBuf);

impl Place {
    fn new(name: &str) -> Place {
        let p = std::env::temp_dir().join(format!("reshell search {} {name}", std::process::id()));
        create_dir_all(&p).unwrap();
        Place(p)
    }
    fn file(&self, way: &str) {
        let p = self.0.join(way);
        create_dir_all(p.parent().unwrap()).unwrap();
        write(p, b"12345").unwrap();
    }
    fn root(&self, way: &str) -> String {
        self.0.join(way.replace('/', "\\")).to_str().unwrap().trim_end_matches('\\').into()
    }
}
impl Drop for Place {
    fn drop(&mut self) {
        let _ = remove_dir_all(&self.0);
    }
}

struct Seeker(Searches, Receiver<(Quest, Answer<Hits>)>);

/// Those with the letters in them, in their order.
fn rank(names: &[&str], words: &str) -> Vec<usize> {
    (0..names.len()).filter(|i| names[*i].to_lowercase().contains(words)).collect()
}

impl Seeker {
    fn new() -> Seeker {
        let (tx, rx) = channel();
        let tell = move |n| {
            let _ = tx.send(n);
        };
        Seeker(Searches::new(rank, tell), rx)
    }
    /// The last answer to this.
    fn find(&mut self, roots: &[String], words: &str) -> Answer<Hits> {
        let q = Quest { roots: roots.into(), words: words.into() };
        self.0.watch(vec![q.clone()]);
        let end = Instant::now() + LONGEST;
        loop {
            let (of, got) = self.1.recv_timeout(end.saturating_duration_since(Instant::now())).expect("news");
            if of == q && got.as_ref().map_or(true, |h| !h.busy) {
                return got;
            }
        }
    }
}

/// Each with the way to it.
fn ways(h: &Hits) -> Vec<String> {
    let way =
        |h: &Hit| h.inside.iter().map(String::as_str).chain([h.item.name()]).collect::<Vec<_>>().join("/");
    h.hits.iter().map(way).collect()
}

fn junction(at: &Path, to: &Path) {
    let line = format!("/c mklink /J \"{}\" \"{}\"", at.display(), to.display());
    assert!(std::process::Command::new("cmd").raw_arg(line).output().unwrap().status.success());
}

#[test]
fn files_are_found_in_all_folders_inside() {
    let p = Place::new("inside");
    for f in
        ["home/a/b/c/boat 3.txt", "home/a/Boat 2.lnk", "home/boat 1.txt", "home/tree.txt", "home/Boats/x.txt"]
    {
        p.file(f);
    }
    // Neither those of programs, nor hidden ones, nor what only a link leads to.
    for f in
        ["home/.git/boat 4.txt", "home/node_modules/boat 5.txt", "home/hidden/boat 6.txt", "other/boat 7.txt"]
    {
        p.file(f);
    }
    let hide = std::process::Command::new("attrib").arg("+h").arg(p.0.join("home/hidden")).status();
    assert!(hide.unwrap().success());
    junction(&p.0.join("home/way"), &p.0.join("other"));
    junction(&p.0.join("home/a/round"), &p.0.join("home"));
    let mut s = Seeker::new();
    let home = [p.root("home")];
    let got = s.find(&home, "boat").unwrap();
    // Those near the top come first, and a folder is found as well.
    let mut all = ways(&got);
    all[..2].sort();
    assert_eq!(all, ["Boats", "boat 1.txt", "a/Boat 2", "a/b/c/boat 3.txt"]);
    assert!(got.whole && got.hits.iter().all(|h| h.root == home[0]));
    let deep = &got.hits[3];
    assert_eq!((deep.item.size, deep.item.kind, deep.item.online), (Some(5), Kind::File, false));
    assert!(path_of(&deep.root, &deep.inside, &deep.item.file).unwrap().is_file());
    assert_eq!(ways(&s.find(&home, "tree").unwrap()), ["tree.txt"]);
    assert_eq!(s.find(&home, "zebra"), Ok(Hits { whole: true, ..Default::default() }));
}

#[test]
fn a_folder_inside_another_one_is_looked_into_once() {
    let p = Place::new("twice");
    p.file("home/in/boat.txt");
    let (home, inner) = (p.root("home"), p.root("home/in"));
    for roots in
        [vec![home.clone(), inner.clone()], vec![inner.clone(), home.clone()], vec![home.clone(), home]]
    {
        assert_eq!(ways(&Seeker::new().find(&roots, "boat").unwrap()), ["in/boat.txt"]);
    }
    // One that is not there takes nothing away from the others.
    let gone = p.root("gone");
    assert_eq!(ways(&Seeker::new().find(&[gone.clone(), inner], "boat").unwrap()), ["boat.txt"]);
    let none = Seeker::new().find(&[gone], "boat").unwrap_err();
    assert!(!none.contains("gone"), "no names in a message");
}

/// Whoever opened one of these files, or a folder whose names are only online, would fail or hang.
#[test]
fn files_that_are_only_online_are_found_and_stay_there() {
    let p = Place::new("cloud");
    let Some(cloud) = Cloud::new(&p.0) else {
        println!("left out: this Windows has no files that are only online");
        return;
    };
    cloud.file("boat film.mp4", 5_000_000_000);
    cloud.folder("Boats far away");
    cloud.known_folder("Known");
    p.file(r"Known\boat here.txt");
    let begin = Instant::now();
    let look = || Seeker::new().find(&[p.root("")], "boat").unwrap();
    let mut got: Vec<_> =
        look().hits.into_iter().map(|h| (h.item.name().to_string(), h.item.online)).collect();
    got.sort();
    assert_eq!(
        got,
        [("Boats far away".into(), true), ("boat film.mp4".into(), true), ("boat here.txt".into(), false)]
    );
    // Windows would have taken the marks away.
    assert_eq!(look().hits.iter().filter(|h| h.item.online).count(), 2);
    assert!(begin.elapsed() < Duration::from_secs(8), "nobody waited for the service");
}

/// More than one answer holds, and a new word in the middle of a walk.
#[test]
fn many_files() {
    let p = Place::new("many");
    std::thread::scope(|s| {
        for part in 0..8 {
            let p = &p;
            s.spawn(move || {
                for d in (part..400).step_by(8) {
                    let at = p.0.join(format!("{}/{d}", d % 20));
                    create_dir_all(&at).unwrap();
                    (0..50).for_each(|f| write(at.join(format!("f{d}-{f}.txt")), b"").unwrap());
                }
            });
        }
    });
    let mut s = Seeker::new();
    let home = [p.root("")];
    s.0.watch(vec![Quest { roots: home.to_vec(), words: "f1".into() }]);
    let begin = Instant::now();
    let one = s.find(&home, "f399-49").unwrap();
    println!("20,000 files in {:?}", begin.elapsed());
    assert_eq!(ways(&one), ["19/399/f399-49.txt"]);
    let begin = Instant::now();
    let all = s.find(&home, "f").unwrap();
    println!("other letters in {:?}", begin.elapsed());
    assert_eq!((all.hits.len(), all.whole), (MOST_HITS, false));
    // When nobody searches any more, nothing is said.
    s.0.watch(vec![]);
    std::thread::sleep(Duration::from_millis(300));
    while s.1.try_recv().is_ok() {}
    p.file("f399-49 again.txt");
    assert!(s.1.recv_timeout(Duration::from_secs(1)).is_err());
}
