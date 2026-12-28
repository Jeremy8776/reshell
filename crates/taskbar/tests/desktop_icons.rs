//! Every way in which hiding the icons on the desktop can end, with real processes and a stand-in for the desktop.
//!
//! The stand-in is a folder: a file `hidden` means that the icons are hidden, `absent` that Explorer is not running, `hung`
//! that it does not answer, `stubborn` that it says yes and does nothing, and `restarted` that it is a new one. This program plays all parts itself, so it
//! has its own `main` instead of the usual one.
use reshell_taskbar::*;
use std::fs;
use std::io::{BufRead, BufReader};
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::time::{Duration, Instant};

#[derive(Clone)]
struct StandIn(PathBuf);

impl StandIn {
    fn has(&self, name: &str) -> bool {
        self.0.join(name).exists()
    }
    fn put(&self, name: &str) {
        fs::write(self.0.join(name), "").unwrap();
    }
    fn take(&self, name: &str) {
        fs::remove_file(self.0.join(name)).unwrap();
    }
    fn answers(&self) -> Result<(), String> {
        while self.has("hung") {
            std::thread::sleep(Duration::from_millis(10));
        }
        if self.has("absent") { Err("no desktop".into()) } else { Ok(()) }
    }
    fn note(&self) -> Note {
        Note(self.0.join("data").join("note.txt"))
    }
    fn keeper(&self) -> IconKeeper {
        let folder = self.0.clone();
        IconKeeper::start(self.clone(), self.note(), move || play("guard", &folder), || {}).unwrap()
    }
    fn is_hidden_by_us(&self) -> bool {
        self.has("hidden") && self.note().exists()
    }
    fn is_as_before(&self) -> bool {
        !self.has("hidden") && !self.note().exists()
    }
}

impl Icons for StandIn {
    fn view(&self) -> Option<isize> {
        self.answers().ok().map(|()| if self.has("restarted") { 2 } else { 1 })
    }
    fn hidden(&self) -> Result<bool, String> {
        self.answers().map(|()| self.has("hidden"))
    }
    fn set_hidden(&self, on: bool) -> Result<(), String> {
        self.answers()?;
        if !self.has("stubborn") {
            let file = self.0.join("hidden");
            let _ = if on { fs::write(file, "") } else { fs::remove_file(file) };
        }
        Ok(())
    }
    fn claim(&self) -> Option<Claim> {
        Claim::new(&format!("Reshell.{}", self.0.display()).replace('\\', "/"))
    }
}

fn play(part: &str, folder: &Path) -> Command {
    let mut c = Command::new(std::env::current_exe().unwrap());
    c.arg(part).arg(folder);
    c
}

/// Reshell in a process of its own, once it has hidden the icons.
fn start(d: &StandIn, end: &str) -> Child {
    let mut c = play(end, &d.0).stdout(Stdio::piped()).stderr(Stdio::null()).spawn().unwrap();
    let mut line = String::new();
    BufReader::new(c.stdout.take().unwrap()).read_line(&mut line).unwrap();
    assert!(d.is_hidden_by_us(), "{line}");
    c
}

fn reshell(d: &StandIn, end: &str) {
    let k = d.keeper();
    k.begin(true);
    soon("hidden", || k.on());
    println!("hidden");
    match end {
        "quits" => drop(k),
        "quits hung" => {
            d.put("hung");
            drop(k);
        }
        "aborts" => std::process::abort(),
        _ => std::thread::sleep(Duration::from_secs(60)),
    }
}

fn soon(what: &str, is: impl Fn() -> bool) {
    let start = Instant::now();
    while !is() {
        assert!(start.elapsed() < Duration::from_secs(8), "not in time: {what}");
        std::thread::sleep(Duration::from_millis(20));
    }
}

fn news(k: &IconKeeper) -> News {
    let mut got = None;
    let start = Instant::now();
    while got.is_none() && start.elapsed() < Duration::from_secs(8) {
        got = k.news();
        std::thread::sleep(Duration::from_millis(20));
    }
    got.expect("no news in time")
}

fn remembered(on: bool) -> News {
    News { remember: Some(on), problem: None }
}

fn quits_or_ends_in_any_other_way(d: StandIn) {
    for end in ["quits", "aborts", "waits"] {
        let mut c = start(&d, end);
        if end == "waits" {
            c.kill().unwrap();
        }
        c.wait().unwrap();
        soon(end, || d.is_as_before());
    }
}

fn quits_while_explorer_hangs(d: StandIn) {
    let begin = Instant::now();
    start(&d, "quits hung").wait().unwrap();
    assert!(begin.elapsed() < Duration::from_secs(7), "{:?}", begin.elapsed());
    assert!(d.is_hidden_by_us());
    // The guard goes on trying.
    d.take("hung");
    soon("back", || d.is_as_before());
}

fn hides_and_shows(d: StandIn) {
    let k = d.keeper();
    k.begin(false);
    k.check();
    k.hide();
    assert_eq!((news(&k), k.on(), d.is_hidden_by_us()), (remembered(true), true, true));
    k.check();
    k.show();
    assert_eq!((news(&k), k.on(), d.is_as_before()), (remembered(false), false, true));
}

fn nobody_waits_for_a_hung_explorer(d: StandIn) {
    let k = d.keeper();
    d.put("hung");
    let begin = Instant::now();
    k.hide();
    (0..20).for_each(|_| k.check());
    assert!(begin.elapsed() < Duration::from_millis(100) && !k.on());
    d.take("hung");
    soon("hidden", || k.on());
}

fn finds_them_hidden(d: StandIn) {
    d.put("hidden");
    let k = d.keeper();
    k.begin(true);
    soon("on", || k.on());
    drop(k);
    assert!(d.has("hidden") && !d.note().exists(), "that was the person's choice");
    let k = d.keeper();
    k.begin(true);
    soon("on", || k.on());
    k.show();
    soon("shown when asked for", || !d.has("hidden") && !k.on());
}

fn repairs_what_an_earlier_run_left(d: StandIn) {
    assert_eq!(hide_icons(&d, &d.note()), Ok(Hidden::ByUs));
    // A second time does not take our own work for the person's choice.
    assert_eq!(hide_icons(&d, &d.note()), Ok(Hidden::ByUs));
    let k = d.keeper();
    k.begin(false);
    soon("back", || d.is_as_before());
    assert_eq!(give_icons_back(&d, &d.note()), Ok(false));
}

fn sees_someone_else_show_them(d: StandIn) {
    let k = d.keeper();
    k.hide();
    assert_eq!(news(&k), remembered(true));
    d.take("hidden");
    k.check();
    assert_eq!((news(&k), k.on(), d.is_as_before()), (remembered(false), false, true));
}

fn takes_the_end_of_the_session_for_no_decision(d: StandIn) {
    let k = d.keeper();
    k.hide();
    assert_eq!(news(&k), remembered(true));
    assert_eq!(give_icons_back(&d, &d.note()), Ok(true));
    k.check();
    assert_eq!((news(&k), k.on()), (News::default(), false));
}

fn follows_a_new_explorer(d: StandIn) {
    let k = d.keeper();
    k.hide();
    assert_eq!(news(&k), remembered(true));
    d.put("absent");
    k.check();
    std::thread::sleep(Duration::from_millis(300));
    // It comes back with the icons, and shows them once more while it settles. Nobody tells us.
    for _ in 0..2 {
        d.take("hidden");
        d.put("restarted");
        let _ = fs::remove_file(d.0.join("absent"));
        soon("hidden again", || d.is_hidden_by_us());
    }
    assert_eq!((k.on(), k.news()), (true, None));
    k.show();
    assert_eq!((news(&k), d.is_as_before()), (remembered(false), true));
}

fn starts_before_explorer(d: StandIn) {
    d.put("absent");
    let k = d.keeper();
    // A click is answered, and the setting from before waits.
    k.hide();
    let n = news(&k);
    assert!(n.remember == Some(false) && n.problem.is_some());
    k.begin(true);
    std::thread::sleep(Duration::from_millis(300));
    assert!(!k.on() && k.news().is_none() && !d.note().exists());
    d.take("absent");
    soon("hidden", || k.on() && d.is_hidden_by_us());
}

fn repairs_before_explorer_is_there(d: StandIn) {
    // The computer lost its power while they were hidden, and hiding has been switched off since.
    hide_icons(&d, &d.note()).unwrap();
    d.put("absent");
    let k = d.keeper();
    k.begin(false);
    std::thread::sleep(Duration::from_millis(300));
    // Shortly after signing in that is nobody's mistake, so there is no message.
    assert!(k.news().is_none() && d.is_hidden_by_us());
    d.take("absent");
    soon("back", || d.is_as_before());
    assert_eq!((k.on(), k.news()), (false, None));
}

fn gives_them_back_once_explorer_is_there(d: StandIn) {
    let k = d.keeper();
    k.hide();
    assert_eq!(news(&k), remembered(true));
    d.put("absent");
    k.show();
    assert!(news(&k).problem.is_some() && d.note().exists());
    d.take("absent");
    soon("back", || d.is_as_before());
}

fn is_refused_by_windows(d: StandIn) {
    d.put("stubborn");
    let k = d.keeper();
    k.hide();
    let n = news(&k);
    assert_eq!((n.remember, k.on(), d.is_as_before()), (Some(false), false, true));
    assert!(n.problem.unwrap().contains("did not hide"));
    // When giving back fails, the note stays for the next try.
    d.take("stubborn");
    hide_icons(&d, &d.note()).unwrap();
    d.put("stubborn");
    assert!(give_icons_back(&d, &d.note()).is_err() && d.note().exists());
}

fn cannot_write_its_note(d: StandIn) {
    d.put("data");
    assert!(hide_icons(&d, &d.note()).is_err() && !d.has("hidden"));
}

fn cannot_start_a_guard(d: StandIn) {
    let folder = d.0.clone();
    let guard = move || Command::new(folder.join("quarantined.exe"));
    let k = IconKeeper::start(d.clone(), d.note(), guard, || {}).unwrap();
    k.hide();
    assert!(news(&k).problem.is_some() && !k.on() && d.is_as_before());
}

fn shares_the_desktop_with_no_other_copy(d: StandIn) {
    let k = d.keeper();
    k.hide();
    assert_eq!(news(&k), remembered(true));
    let folder = d.0.clone();
    let note = Note(d.0.join("other").join("note.txt"));
    let other = IconKeeper::start(d.clone(), note.clone(), move || play("guard", &folder), || {}).unwrap();
    other.begin(true);
    assert!(news(&other).problem.unwrap().contains("Another copy") && !other.on() && !note.exists());
    // Its end changes nothing for the first.
    drop(other);
    assert!(d.is_hidden_by_us());
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    if let [part, folder] = &args[..] {
        let d = StandIn(folder.into());
        match part.as_str() {
            "guard" => step_out(play("guard outside", &d.0)).unwrap(),
            "guard outside" => {
                wait_and_give_back(|| give_icons_back(&d, &d.note()), || Some(())).unwrap();
            }
            end => reshell(&d, end),
        }
        return;
    }
    macro_rules! cases {
        ($($case:ident)*) => { [$((stringify!($case), $case as fn(StandIn))),*] };
    }
    let all = cases![
        quits_or_ends_in_any_other_way quits_while_explorer_hangs hides_and_shows nobody_waits_for_a_hung_explorer
        finds_them_hidden repairs_what_an_earlier_run_left sees_someone_else_show_them takes_the_end_of_the_session_for_no_decision follows_a_new_explorer
        starts_before_explorer repairs_before_explorer_is_there gives_them_back_once_explorer_is_there is_refused_by_windows cannot_write_its_note
        cannot_start_a_guard shares_the_desktop_with_no_other_copy
    ];
    let root = std::env::temp_dir().join(format!("reshell-icons-{}", std::process::id()));
    // A run that failed leaves its folder, and Windows gives the same number to a process again.
    let _ = fs::remove_dir_all(&root);
    println!("\nReshell, with the icons on the desktop, ...");
    std::thread::scope(|s| {
        for (name, case) in all {
            let folder = root.join(name);
            fs::create_dir_all(&folder).unwrap();
            s.spawn(move || {
                case(StandIn(folder));
                println!("  {} ... ok", name.replace('_', " "));
            });
        }
    });
    let _ = fs::remove_dir_all(root);
    println!("{} cases passed\n", all.len());
}
