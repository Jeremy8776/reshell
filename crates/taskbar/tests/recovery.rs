//! Every way in which Reshell can end, with real processes and a stand-in for the taskbar.
//!
//! The stand-in is a folder: a file `hidden` means that automatic hiding is on, `absent` that Explorer is
//! not running, and what is in `flashing` is Windows' number for that setting. This program plays all parts itself, so it has its own `main` instead of the usual one.
mod stand_in;

use reshell_taskbar::*;
use stand_in::StandIn;
use std::fs;
use std::io::{BufRead, BufReader};
use std::path::Path;
use std::process::{Child, Command, Stdio};
use std::sync::mpsc::channel;
use std::time::{Duration, Instant};
use windows::Win32::Foundation::RECT;

fn play(part: &str, folder: &Path) -> Command {
    let mut c = Command::new(std::env::current_exe().unwrap());
    c.arg(part).arg(folder);
    c
}

/// What Reshell does: start a guard, hide, and then end in some way.
fn reshell(bar: StandIn, end: &str) {
    let folder = bar.0.clone();
    let guard = Guard::start(|| play("guard", &folder), || {}).unwrap();
    assert_eq!(hide(&bar, &bar.note()), Ok(Hidden::ByUs));
    println!("{}", guard.id());
    match end {
        "quits" => {
            give_back(&bar, &bar.note()).unwrap();
        }
        "aborts" => std::process::abort(),
        "exits" => std::process::exit(3),
        _ => std::thread::sleep(Duration::from_secs(60)),
    }
}

/// Reshell with its keeper, which quits while Explorer hangs.
fn quits_hung(bar: StandIn) {
    let mut k = bar.keeper();
    k.begin(true);
    assert!(k.state().on);
    println!("0");
    bar.put("hung");
    drop(k);
}

/// Starts Reshell and returns when it has hidden the stand-in, with the process number of its guard.
fn start(bar: &StandIn, end: &str) -> (Child, String) {
    let mut c = play(end, &bar.0).stdout(Stdio::piped()).stderr(Stdio::null()).spawn().unwrap();
    let mut line = String::new();
    BufReader::new(c.stdout.take().unwrap()).read_line(&mut line).unwrap();
    (c, line.trim().into())
}

fn stop(process: &str) {
    let done = Command::new("taskkill").args(["/f", "/pid", process]).output().unwrap();
    assert!(done.status.success(), "{done:?}");
}

fn soon(what: &str, is: impl Fn() -> bool) {
    let start = Instant::now();
    while !is() {
        assert!(start.elapsed() < Duration::from_secs(8), "not in time: {what}");
        std::thread::sleep(Duration::from_millis(20));
    }
}

fn is_back(bar: &StandIn) {
    soon("the taskbar is back", || !bar.has("hidden") && !bar.note().exists());
    assert_eq!(bar.flashing(), None, "every case begins like this");
}

fn quits(bar: StandIn) {
    start(&bar, "quits").0.wait().unwrap();
    is_back(&bar);
}

fn crashes(bar: StandIn) {
    for end in ["aborts", "exits"] {
        start(&bar, end).0.wait().unwrap();
        is_back(&bar);
    }
}

fn is_ended_by_force(bar: StandIn) {
    let (mut c, _) = start(&bar, "waits");
    assert!(bar.has("hidden") && bar.note().exists() && bar.flashing() == OFF);
    c.kill().unwrap();
    is_back(&bar);
}

fn is_ended_together_with_its_guard(bar: StandIn) {
    let (mut c, guard) = start(&bar, "waits");
    stop(&guard);
    c.kill().unwrap();
    c.wait().unwrap();
    std::thread::sleep(Duration::from_millis(500));
    // Nobody is left. Windows' own automatic hiding is still on and the note says why.
    assert!(bar.has("hidden") && bar.note().exists());
    // The next start hides again and still knows that this was not the person's choice.
    assert_eq!(hide(&bar, &bar.note()), Ok(Hidden::ByUs));
    assert_eq!(give_back(&bar, &bar.note()), Ok(true));
    is_back(&bar);
}

fn is_ended_with_every_process_below_it(bar: StandIn) {
    let (mut c, guard) = start(&bar, "waits");
    let done = Command::new("taskkill").args(["/f", "/t", "/pid", &c.id().to_string()]).output().unwrap();
    let said = String::from_utf8_lossy(&done.stdout);
    assert!(done.status.success() && !said.contains(&guard), "{said}");
    c.wait().unwrap();
    is_back(&bar);
}

fn goes_on_while_explorer_hangs(bar: StandIn) {
    let mut k = bar.keeper();
    k.begin(true);
    assert!(k.state().on && bar.has("hidden") && bar.note().exists());
    bar.put("hung");
    let begin = Instant::now();
    (0..20).for_each(|_| k.check());
    // Only the first of them waits, and not for long.
    assert!(begin.elapsed() < Duration::from_secs(1), "{:?}", begin.elapsed());
    k.show();
    assert!(k.state().on, "nobody has said that it worked");
    bar.take("hung");
    soon("the order is done", || !k.state().on);
    assert_eq!(k.news(), Some(News { remember: Some(false), problem: None }));
    is_back(&bar);
}

fn quits_while_explorer_hangs(bar: StandIn) {
    let begin = Instant::now();
    let (mut c, _) = start(&bar, "quits hung");
    c.wait().unwrap();
    assert!(begin.elapsed() < Duration::from_secs(7), "{:?}", begin.elapsed());
    assert!(bar.has("hidden") && bar.note().exists());
    // The guard goes on trying.
    bar.take("hung");
    is_back(&bar);
}

fn starts_before_the_taskbar_is_there(bar: StandIn) {
    bar.put("absent");
    // After signing in nobody has done anything wrong, so there is no message and the setting stays.
    let mut k = bar.keeper();
    k.begin(true);
    k.check();
    assert_eq!((k.state().on, k.news()), (false, None));
    assert!(!bar.note().exists());
    bar.take("absent");
    k.check();
    soon("hidden", || k.state().on && bar.has("hidden") && bar.note().exists());
    assert_eq!(k.news().and_then(|n| n.problem), None);
    drop(k);
    is_back(&bar);
    // Nobody says that it has come.
    bar.put("absent");
    let mut k = bar.keeper();
    k.begin(true);
    bar.take("absent");
    soon("hidden without news", || k.state().on && bar.has("hidden"));
    drop(k);
    is_back(&bar);
    // The computer lost its power while the taskbar was hidden, and hiding has been switched off since.
    hide(&bar, &bar.note()).unwrap();
    bar.put("absent");
    let mut k = bar.keeper();
    k.begin(false);
    assert_eq!(k.news(), None);
    bar.take("absent");
    k.check();
    is_back(&bar);
    // The person changes their mind before it comes.
    bar.put("absent");
    k.begin(true);
    k.show();
    bar.take("absent");
    k.check();
    assert!(!k.state().on && !bar.has("hidden"));
}

fn sees_someone_else_switch_hiding_off(bar: StandIn) {
    let mut k = bar.keeper();
    k.hide();
    soon("hidden", || k.state().on);
    assert_eq!(k.news(), Some(News { remember: Some(true), problem: None }));
    k.check();
    assert_eq!((k.state().on, k.news()), (true, None));
    bar.take("hidden");
    k.check();
    assert_eq!((k.state().on, k.news()), (false, Some(News { remember: Some(false), problem: None })));
    assert!(!bar.note().exists());
}

fn keeps_a_guard_when_giving_back_fails(bar: StandIn) {
    let mut k = bar.keeper();
    k.begin(true);
    bar.put("absent");
    k.show();
    assert!(k.news().unwrap().problem.is_some() && bar.note().exists());
    drop(k);
    bar.take("absent");
    // This process goes on, so its guard still waits, and the next start repairs it.
    assert!(bar.has("hidden") && bar.note().exists());
    let mut k = bar.keeper();
    k.begin(false);
    is_back(&bar);
}

fn lets_a_new_start_through_while_explorer_is_away(bar: StandIn) {
    let (mut c, guard) = start(&bar, "waits");
    bar.put("absent");
    c.kill().unwrap();
    std::thread::sleep(Duration::from_secs(1));
    // The new one has the claim now. The guard sees that at its next try and leaves the rest to it.
    bar.put("claimed");
    let gone = || {
        let found = Command::new("tasklist").args(["/fi", &format!("pid eq {guard}")]).output().unwrap();
        !String::from_utf8_lossy(&found.stdout).contains(&guard)
    };
    soon("the guard ends", gone);
    bar.take("absent");
    assert!(bar.has("hidden") && bar.note().exists());
}

fn ends_while_explorer_is_away(bar: StandIn) {
    let (mut c, _) = start(&bar, "waits");
    bar.put("absent");
    c.kill().unwrap();
    std::thread::sleep(Duration::from_millis(1200));
    assert!(bar.note().exists(), "nothing was given back yet");
    bar.take("absent");
    is_back(&bar);
}

fn is_replaced_by_a_new_start(bar: StandIn) {
    let (mut c, _) = start(&bar, "waits");
    bar.put("claimed");
    c.kill().unwrap();
    std::thread::sleep(Duration::from_secs(3));
    assert!(bar.has("hidden") && bar.note().exists(), "the guard left it to the new one");
}

fn loses_its_guard(bar: StandIn) {
    let (tx, rx) = channel();
    let guard = Guard::start(|| play("guard", &bar.0), move || tx.send(()).unwrap()).unwrap();
    assert!(rx.recv_timeout(Duration::from_millis(300)).is_err(), "the guard should be waiting");
    stop(&guard.id().to_string());
    rx.recv_timeout(Duration::from_secs(5)).unwrap();
}

fn cannot_start_a_guard(bar: StandIn) {
    assert!(Guard::start(|| Command::new(bar.0.join("quarantined.exe")), || {}).is_err());
    // One that ends at once does not count as waiting.
    assert!(Guard::start(|| play("nothing", &bar.0), || {}).is_err());
}

fn finds_automatic_hiding_on(bar: StandIn) {
    bar.put("hidden");
    assert_eq!(hide(&bar, &bar.note()), Ok(Hidden::ByChoice));
    assert_eq!(give_back(&bar, &bar.note()), Ok(false));
    assert!(bar.has("hidden") && !bar.note().exists());
    // Asked for in so many words, it does come back.
    assert_eq!(show(&bar, &bar.note()), Ok(()));
    is_back(&bar);
}

fn is_refused_by_windows(bar: StandIn) {
    bar.put("stubborn");
    assert!(hide(&bar, &bar.note()).is_err());
    assert!(!bar.note().exists() && !bar.has("hidden"));
    // When giving back fails, the note stays for the next try.
    bar.take("stubborn");
    hide(&bar, &bar.note()).unwrap();
    bar.put("stubborn");
    assert!(give_back(&bar, &bar.note()).is_err() && bar.note().exists());
}

fn gives_the_flashing_back_as_it_was(bar: StandIn) {
    for before in [None, Some(1), OFF] {
        bar.set_flashing(before).unwrap_or_default();
        assert_eq!(hide(&bar, &bar.note()), Ok(Hidden::ByUs));
        assert_eq!(bar.flashing(), OFF);
        // A new Explorer that has forgotten the hiding. The note keeps what was there first.
        bar.take("hidden");
        assert_eq!(hide(&bar, &bar.note()), Ok(Hidden::ByUs));
        assert_eq!(give_back(&bar, &bar.note()), Ok(true));
        assert_eq!((bar.flashing(), bar.has("hidden")), (before, false));
    }
    // Somebody switches it on while we hide, and that is a decision.
    bar.set_flashing(None).unwrap();
    hide(&bar, &bar.note()).unwrap();
    bar.set_flashing(Some(1)).unwrap();
    hide(&bar, &bar.note()).unwrap();
    assert_eq!(bar.flashing(), Some(1));
    give_back(&bar, &bar.note()).unwrap();
    assert_eq!(bar.flashing(), Some(1));
    // The note of an older Reshell, which knew nothing of it.
    fs::write(bar.note().0, "Reshell switched on something.").unwrap();
    bar.put("hidden");
    assert_eq!(hide(&bar, &bar.note()), Ok(Hidden::ByUs));
    assert_eq!(bar.flashing(), OFF);
    give_back(&bar, &bar.note()).unwrap();
    assert_eq!(bar.flashing(), Some(1));
    // Whoever hides the taskbar for themselves keeps the flashing as well.
    bar.put("hidden");
    assert_eq!((hide(&bar, &bar.note()), bar.flashing()), (Ok(Hidden::ByChoice), Some(1)));
    bar.take("hidden");
    // What cannot be switched off is not half done, and what cannot be given back keeps its note.
    bar.put("locked");
    assert!(hide(&bar, &bar.note()).is_err() && !bar.has("hidden") && !bar.note().exists());
    bar.take("locked");
    hide(&bar, &bar.note()).unwrap();
    bar.put("locked");
    assert!(give_back(&bar, &bar.note()).is_err() && bar.note().exists());
    bar.take("locked");
    assert_eq!((give_back(&bar, &bar.note()), bar.flashing()), (Ok(true), Some(1)));
}

fn cannot_write_its_note(bar: StandIn) {
    bar.put("data");
    assert!(hide(&bar, &bar.note()).is_err() && !bar.has("hidden"));
}

fn shares_the_taskbar_with_no_other_copy(bar: StandIn) {
    let mut first = bar.keeper();
    first.begin(true);
    assert!(first.state().on && bar.has("hidden"));
    // Another copy, with a folder of its own.
    let note = || Note(bar.0.join("other").join("note.txt"));
    let mut second = bar.keeper_with(note());
    second.begin(true);
    let news = second.news().unwrap();
    assert!(news.problem.unwrap().contains("Another copy") && news.remember.is_none());
    assert!(!second.state().on && !note().exists());
    // Its end changes nothing for the first.
    second.show();
    drop(second);
    assert!(bar.has("hidden") && bar.note().exists());
    // Once the first shows the taskbar, the other may hide it.
    first.show();
    is_back(&bar);
    let mut second = bar.keeper_with(note());
    second.hide();
    // `hide` waits 0.3 seconds, and a guard needs longer to start on a busy computer.
    soon("the other hides it", || second.state().on && note().exists());
    first.hide();
    assert!(!first.state().on && first.news().unwrap().problem.is_some());
    drop(second);
    assert!(!bar.has("hidden") && !note().exists());
}

fn keeps_room_beside_the_taskbar_and_in_its_place(bar: StandIn) {
    let mut k = bar.keeper();
    k.begin(false);
    let full = RECT { left: 0, top: 0, right: 2000, bottom: 1000 };
    let want = Want { screen: 7, edge: Edge::Bottom, full, thick: 60, window: 5 };
    let is = || fs::read_to_string(bar.0.join("room 5")).unwrap_or_default();
    k.rooms(vec![want]);
    // Beside the taskbar, which stays as it is: no note, and nothing hidden.
    assert_eq!((is().as_str(), k.state().on, bar.has("hidden")), ("892 952", false, false));
    assert!(!bar.note().exists());
    // The part for the bar goes as far as the taskbar and no further.
    assert_eq!(k.state().rooms[0].with(RECT { bottom: 892, ..full }).bottom, 952);
    k.hide();
    soon("in its place", || is() == "940 1000");
    k.show();
    soon("beside it again", || is() == "892 952");
    // Someone else switches hiding off.
    k.hide();
    soon("hidden", || is() == "940 1000");
    bar.take("hidden");
    k.check();
    assert_eq!((is().as_str(), k.state().on), ("892 952", false));
    // On some screens the taskbar leaves only after hiding is done, and Windows then says that something moved.
    bar.put("late");
    k.hide();
    soon("above the late one", || is() == "892 952" && k.state().on);
    bar.take("late");
    k.check();
    assert_eq!((is().as_str(), k.state().rooms[0].with(full)), ("940 1000", full));
    k.show();
    // Windows does not always say so.
    bar.put("late");
    k.hide();
    soon("above the late one again", || is() == "892 952" && k.state().on);
    bar.take("late");
    soon("in its place without news", || is() == "940 1000");
    k.show();
    // A new Explorer has to be told again, also when nothing is hidden.
    bar.take("room 5");
    k.check();
    assert_eq!(is(), "", "nothing is new");
    bar.put("restarted");
    k.check();
    assert_eq!(is(), "892 952");
    // No bar, or no Reshell, and the room is free.
    k.rooms(vec![]);
    assert_eq!((is().as_str(), k.state().rooms.len()), ("", 0));
    k.rooms(vec![want]);
    assert_eq!(is(), "892 952");
    drop(k);
    assert_eq!(is(), "");
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    if let [part, folder] = &args[..] {
        let bar = StandIn(folder.into());
        match part.as_str() {
            "guard" => step_out(play("guard outside", &bar.0)).unwrap(),
            "guard outside" => {
                let claim = || (!bar.has("claimed")).then_some(());
                wait_and_give_back(|| give_back(&bar, &bar.note()), claim).unwrap();
            }
            "nothing" => {}
            "quits hung" => quits_hung(bar),
            end => reshell(bar, end),
        }
        return;
    }
    macro_rules! cases {
        ($($case:ident)*) => { [$((stringify!($case), $case as fn(StandIn))),*] };
    }
    let all = cases![
        quits crashes is_ended_by_force is_ended_together_with_its_guard ends_while_explorer_is_away
        is_replaced_by_a_new_start loses_its_guard cannot_start_a_guard finds_automatic_hiding_on
        is_refused_by_windows cannot_write_its_note gives_the_flashing_back_as_it_was
        is_ended_with_every_process_below_it goes_on_while_explorer_hangs quits_while_explorer_hangs
        sees_someone_else_switch_hiding_off keeps_a_guard_when_giving_back_fails
        lets_a_new_start_through_while_explorer_is_away shares_the_taskbar_with_no_other_copy
        keeps_room_beside_the_taskbar_and_in_its_place starts_before_the_taskbar_is_there
    ];
    let root = std::env::temp_dir().join(format!("reshell-recovery-{}", std::process::id()));
    // A run that failed leaves its folder, and Windows gives the same number to a process again.
    let _ = fs::remove_dir_all(&root);
    println!("\nReshell ...");
    // They mostly wait for other processes, and each has a folder of its own.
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
