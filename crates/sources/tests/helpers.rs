//! Helpers that are real programs: this test itself, started again with a word that says how to behave. They have no
//! window, change nothing but files in a temporary folder, and all of them have ended when it is over.
//! `cargo test -p reshell-sources --test helpers`, with a part of a name after it for some of them only.
use reshell_sources::*;
use std::io::{Read, Write};
use std::os::windows::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::mpsc::{Receiver, channel};
use std::time::{Duration, Instant};
use windows::Win32::Foundation::{CloseHandle, WAIT_TIMEOUT};
use windows::Win32::System::Threading::*;

/// Before every other argument when it is a helper.
const AS: &str = "--as-helper";
const LONG: Duration = Duration::from_secs(600);
const SOON: Duration = Duration::from_secs(8);

fn say(line: &str) {
    println!("{line}");
    std::io::stdout().flush().unwrap();
}

/// So that the test can find it, however it is ended.
fn sign(name: &str) {
    std::fs::write(name, std::process::id().to_string()).unwrap();
}

fn child(how: &str, out: Stdio) {
    // It goes on by itself. Whoever has started it ends without waiting.
    let me = std::env::current_exe().unwrap();
    drop(
        Command::new(me)
            .args([AS, how])
            .stdin(Stdio::null())
            .stdout(out)
            .stderr(Stdio::null())
            .spawn()
            .unwrap(),
    );
}

/// What a helper does. Its current folder is its own one.
fn helper(how: &str, args: &[String]) {
    match how {
        "speaks" => {
            sign("speaks");
            say("{\"n\": 1}");
            say("{\"n\": 2, \"deep\": {\"list\": [{\"t\": \"a\"}, {\"t\": \"b\"}]}}");
            std::thread::sleep(LONG);
        }
        "hangs" => {
            sign("hangs");
            std::thread::sleep(LONG);
        }
        "floods" => {
            let mut out = std::io::stdout().lock();
            for n in 0..=u64::MAX {
                writeln!(out, "{{\"n\": {n}}}").unwrap();
            }
        }
        "endless" => {
            let mut out = std::io::stdout().lock();
            while out.write_all(&[b'x'; 4096]).is_ok() {}
        }
        "ends" => {
            let mut all = std::fs::OpenOptions::new().create(true).append(true).open("starts").unwrap();
            all.write_all(b"x").unwrap();
            eprintln!("it cannot find its sensor");
            std::process::exit(3);
        }
        "once" => {
            child("holds", Stdio::inherit());
            while !Path::new("holds").exists() {
                std::thread::sleep(Duration::from_millis(5));
            }
            print!("{{\"n\": 7}}");
        }
        // Has the stdout of the one that has started it.
        "holds" => {
            sign("holds");
            std::thread::sleep(LONG);
        }
        "starts" => {
            sign("starts");
            child("hangs", Stdio::null());
            // One that wants to be on its own is not started at all.
            let me = std::env::current_exe().unwrap();
            let alone =
                Command::new(me).args([AS, "hangs"]).creation_flags(CREATE_BREAKAWAY_FROM_JOB.0).spawn();
            assert!(alone.is_err());
            say("{\"n\": 1}");
            std::thread::sleep(LONG);
        }
        "tells" => {
            let mut given = String::new();
            std::io::stdin().read_to_string(&mut given).unwrap();
            let quoted = |t: &str| format!("\"{}\"", t.replace('\\', "\\\\").replace('"', "\\\""));
            let all: Vec<String> = args.iter().map(|a| format!("{{\"t\": {}}}", quoted(a))).collect();
            let place = std::env::current_dir().unwrap();
            let (place, all) = (quoted(place.to_str().unwrap()), all.join(","));
            say(&format!("{{\"n\": {}, \"at\": {place}, \"deep\": {{\"list\": [{all}]}}}}", given.len()));
            std::thread::sleep(LONG);
        }
        "nonsense" => {
            say("hello");
            std::thread::sleep(LONG);
        }
        // Plays Reshell: runs a helper until somebody ends it by force.
        "reshell" => {
            let (mut h, news) = helpers();
            h.watch(vec![one(Path::new("."), "starts", None)]);
            wait_for(&news, |n| matches!(n, HelperNews::Said(_, _, Ok(_))));
            sign("reshell");
            std::thread::sleep(LONG);
        }
        _ => panic!("{how}"),
    }
}

fn helpers() -> (Helpers, Receiver<HelperNews>) {
    let (tx, rx) = channel();
    (Helpers::new(move |n| drop(tx.send(n))), rx)
}

fn cut() -> Cut {
    let way = |t: &str| (t.to_string(), vec![t.to_string()]);
    Cut { pick: vec![way("n"), way("at")], rows: Some((vec!["deep".into(), "list".into()], vec![way("t")])) }
}

fn one(folder: &Path, how: &str, every: Option<Duration>) -> Helper {
    let folder = std::path::absolute(folder).unwrap();
    let program =
        HelperProgram { file: std::env::current_exe().unwrap(), args: vec![AS.into(), how.into()], folder };
    Helper { name: how.into(), program, every, cuts: vec![cut()] }
}

fn wait_for(news: &Receiver<HelperNews>, is: impl Fn(&HelperNews) -> bool) -> HelperNews {
    let begin = Instant::now();
    loop {
        let n = news.recv_timeout(SOON.saturating_sub(begin.elapsed())).expect("the news in time");
        if is(&n) {
            return n;
        }
    }
}

fn number(n: &HelperNews) -> Option<f64> {
    let HelperNews::Said(_, _, Ok(f)) = n else { return None };
    match f.values[0].1 {
        Fact::Num(n) => Some(n),
        _ => None,
    }
}

fn trouble(n: &HelperNews) -> &str {
    match n {
        HelperNews::State(_, HelperState { trouble: Some(t), .. }) => t,
        _ => "",
    }
}

struct Place(PathBuf);
impl Place {
    fn new(name: &str) -> Place {
        let p = std::env::temp_dir().join(format!("reshell helpers {name} {}", std::process::id()));
        let _ = std::fs::remove_dir_all(&p);
        std::fs::create_dir_all(&p).unwrap();
        Place(p)
    }
    /// The number of the program that has signed there.
    fn who(&self, name: &str) -> u32 {
        let begin = Instant::now();
        loop {
            let read = std::fs::read_to_string(self.0.join(name)).ok().and_then(|t| t.parse().ok());
            if let Some(n) = read {
                return n;
            }
            assert!(begin.elapsed() < SOON, "{name} has not started");
            std::thread::sleep(Duration::from_millis(10));
        }
    }
}
impl Drop for Place {
    fn drop(&mut self) {
        // One that has just ended can hold its folder for a moment longer.
        for _ in 0..50 {
            if std::fs::remove_dir_all(&self.0).is_ok() {
                return;
            }
            std::thread::sleep(Duration::from_millis(20));
        }
    }
}

fn runs(id: u32) -> bool {
    unsafe {
        let Ok(p) = OpenProcess(PROCESS_SYNCHRONIZE, false, id) else { return false };
        let still = WaitForSingleObject(p, 0) == WAIT_TIMEOUT;
        CloseHandle(p).unwrap();
        still
    }
}

fn ends(id: u32) {
    let begin = Instant::now();
    while runs(id) {
        assert!(begin.elapsed() < SOON, "{id} still runs");
        std::thread::sleep(Duration::from_millis(10));
    }
}

fn it_says_what_was_asked_for_and_ends_when_it_is_not_allowed_any_more() {
    let p = Place::new("speaks");
    let (mut h, news) = helpers();
    h.watch(vec![one(&p.0, "speaks", None)]);
    let HelperNews::Said(name, of, Ok(f)) = wait_for(&news, |n| number(n) == Some(2.0)) else { panic!() };
    assert_eq!((&name[..], of), ("speaks", cut()));
    assert_eq!(
        f.list.iter().map(|r| r[0].1.clone()).collect::<Vec<_>>(),
        ["a", "b"].map(|t| Fact::Text(t.into()))
    );
    let id = p.who("speaks");
    assert!(runs(id));
    // The same program for somebody who wants something else of it: it goes on, and what it said last is there at once.
    let mut other = one(&p.0, "speaks", None);
    other.cuts.push(Cut { rows: None, ..cut() });
    h.watch(vec![other.clone()]);
    wait_for(&news, |n| matches!(n, HelperNews::Said(_, c, Ok(_)) if c.rows.is_none()));
    assert_eq!(p.who("speaks"), id);
    // Nobody shows it: it goes on for now. It is not allowed any more: it ends at once.
    other.cuts.clear();
    h.watch(vec![other]);
    std::thread::sleep(Duration::from_millis(300));
    assert!(runs(id));
    h.watch(vec![]);
    ends(id);
}

fn it_gets_its_arguments_as_they_are_its_own_folder_and_nothing_to_read() {
    let p = Place::new("tells");
    let (mut h, news) = helpers();
    let args = ["", "a b", "say \"hi\"", r"C:\x y\", "& calc.exe", "%PATH%", "ü"];
    let mut it = one(&p.0, "tells", None);
    it.program.args.extend(args.map(String::from));
    h.watch(vec![it]);
    let n = wait_for(&news, |n| number(n).is_some());
    assert_eq!(number(&n), Some(0.0), "its stdin is empty");
    let HelperNews::Said(_, _, Ok(f)) = n else { panic!() };
    assert_eq!(f.list.iter().map(|r| r[0].1.clone()).collect::<Vec<_>>(), args.map(|t| Fact::Text(t.into())));
    let Fact::Text(at) = &f.values[1].1 else { panic!() };
    assert_eq!(Path::new(at).canonicalize().unwrap(), p.0.canonicalize().unwrap());
}

fn a_flood_is_held_back() {
    let p = Place::new("floods");
    let (mut h, news) = helpers();
    h.watch(vec![one(&p.0, "floods", None)]);
    wait_for(&news, |n| number(n).is_some());
    std::thread::sleep(Duration::from_secs(1));
    let all: Vec<f64> = news.try_iter().filter_map(|n| number(&n)).collect();
    assert!((3..=12).contains(&all.len()), "{} in a second", all.len());
    assert!(all.windows(2).all(|w| w[0] < w[1]));
}

fn a_line_without_an_end_is_a_failure() {
    let p = Place::new("endless");
    let (mut h, news) = helpers();
    h.watch(vec![one(&p.0, "endless", None)]);
    let n = wait_for(&news, |n| trouble(n).contains("more than 256 KB"));
    assert!(matches!(n, HelperNews::State(_, HelperState { doing: Doing::Rests, .. })));
}

fn one_that_ends_at_once_is_left_alone_for_a_while() {
    let p = Place::new("ends");
    let (mut h, news) = helpers();
    let it = one(&p.0, "ends", None);
    h.watch(vec![it.clone()]);
    let n = wait_for(&news, |n| trouble(n).contains("error number 3 and had said nothing"));
    let HelperNews::State(_, s) = n else { panic!() };
    assert_eq!((s.doing, &s.errors[..]), (Doing::Rests, "it cannot find its sensor"));
    // The skins hear it as well.
    h.watch(vec![Helper { cuts: vec![], ..it.clone() }]);
    h.watch(vec![it]);
    std::thread::sleep(Duration::from_millis(1500));
    let starts = || std::fs::read(p.0.join("starts")).unwrap().len();
    assert_eq!(starts(), 1, "opening the panel anew does not start it earlier");
    h.again("ends");
    wait_for(&news, |n| trouble(n).contains("error number 3"));
    assert_eq!(starts(), 2);
}

fn one_that_says_one_thing_and_ends_takes_what_it_started_along() {
    let p = Place::new("once");
    let (mut h, news) = helpers();
    h.watch(vec![one(&p.0, "once", Some(LONG))]);
    // Its child has its pipe, and does not end by itself.
    wait_for(&news, |n| number(n) == Some(7.0));
    ends(p.who("holds"));
    let rests = |n: &HelperNews| {
        matches!(n, HelperNews::State(_, HelperState { doing: Doing::Rests, trouble: None, .. }))
    };
    wait_for(&news, rests);
}

fn nonsense_is_said_and_not_shown() {
    let p = Place::new("nonsense");
    let (mut h, news) = helpers();
    h.watch(vec![one(&p.0, "nonsense", None)]);
    let n = wait_for(&news, |n| matches!(n, HelperNews::Said(_, _, Err(_))));
    let HelperNews::Said(_, _, Err(e)) = n else { panic!() };
    assert_eq!(e, "the helper \"nonsense\": it wrote a line that cannot be used. The answer is not JSON");
}

fn a_program_that_is_not_there_says_so() {
    let p = Place::new("none");
    let (mut h, news) = helpers();
    let mut it = one(&p.0, "none", None);
    it.program.file = p.0.join("none.exe");
    h.watch(vec![it]);
    wait_for(&news, |n| trouble(n).contains("it did not start: "));
}

fn everything_ends_with_reshell_also_by_force() {
    let p = Place::new("force");
    let me = std::env::current_exe().unwrap();
    let mut reshell = Command::new(me).args([AS, "reshell"]).current_dir(&p.0).spawn().unwrap();
    p.who("reshell");
    let (one, its) = (p.who("starts"), p.who("hangs"));
    assert!(runs(one) && runs(its));
    reshell.kill().unwrap();
    reshell.wait().unwrap();
    ends(one);
    ends(its);
}

fn it_goes_on_for_ten_seconds_when_nobody_shows_it() {
    let p = Place::new("lingers");
    let (mut h, news) = helpers();
    let it = one(&p.0, "starts", None);
    h.watch(vec![it.clone()]);
    wait_for(&news, |n| number(n).is_some());
    let (id, its) = (p.who("starts"), p.who("hangs"));
    h.watch(vec![Helper { cuts: vec![], ..it }]);
    let begin = Instant::now();
    std::thread::sleep(Duration::from_secs(8));
    assert!(runs(id) && runs(its));
    ends(id);
    ends(its);
    assert!(begin.elapsed() >= Duration::from_millis(9900), "{:?}", begin.elapsed());
}

fn one_that_wants_to_be_administrator_does_not_start() {
    let p = Place::new("admin");
    let (mut h, news) = helpers();
    // With this Windows takes every program for one that wants it. It never asks the person here.
    unsafe { std::env::set_var("__COMPAT_LAYER", "RunAsAdmin") };
    h.watch(vec![one(&p.0, "hangs", None)]);
    wait_for(&news, |n| trouble(n).contains("it wants to run as administrator"));
    unsafe { std::env::remove_var("__COMPAT_LAYER") };
    assert!(!p.0.join("hangs").exists());
}

/// Then no helper runs at all, and there is nothing else to see. The machines of GitHub work like that.
fn runs_as_administrator() -> bool {
    let p = Place::new("who");
    let (mut h, news) = helpers();
    h.watch(vec![one(&p.0, "speaks", None)]);
    let n = wait_for(&news, |n| number(n).is_some() || !trouble(n).is_empty());
    trouble(&n).contains("because Reshell runs as administrator")
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    if let [first, how, rest @ ..] = &args[..]
        && first == AS
    {
        return helper(how, rest);
    }
    macro_rules! all {
        ($($name:ident),* $(,)?) => { [$((stringify!($name), $name as fn())),*] };
    }
    if runs_as_administrator() {
        return println!("ok: as administrator nothing is run. For the other tests use an ordinary terminal");
    }
    let all = all![
        it_says_what_was_asked_for_and_ends_when_it_is_not_allowed_any_more,
        it_gets_its_arguments_as_they_are_its_own_folder_and_nothing_to_read,
        a_flood_is_held_back,
        a_line_without_an_end_is_a_failure,
        one_that_ends_at_once_is_left_alone_for_a_while,
        one_that_says_one_thing_and_ends_takes_what_it_started_along,
        nonsense_is_said_and_not_shown,
        a_program_that_is_not_there_says_so,
        everything_ends_with_reshell_also_by_force,
        it_goes_on_for_ten_seconds_when_nobody_shows_it,
        one_that_wants_to_be_administrator_does_not_start,
    ];
    let wanted: Vec<&String> = args.iter().filter(|a| !a.starts_with('-')).collect();
    let mut many = 0;
    for (name, test) in
        all.iter().filter(|t| wanted.is_empty() || wanted.iter().any(|w| t.0.contains(&w[..])))
    {
        println!("{name}");
        test();
        many += 1;
    }
    println!("ok: {many} passed");
}
