//! Every way in which the program that holds Tab back can end or hang, with real processes and real key presses. Each time
//! Tab has to come through to Windows again.
//!
//! It uses keys that no keyboard has, in place of Tab, Esc, Alt and the neutral one. It only runs when it is asked to:
//!
//!     RESHELL_KEY_TEST=1 cargo test -p reshell-winkey
mod stage;

use reshell_winkey::{Step, SwitchKeys, Switcher};
use stage::{Program, arrives, say, send};
use std::sync::OnceLock;
use std::sync::atomic::{AtomicUsize, Ordering::SeqCst};
use std::sync::mpsc::{Sender, channel};
use std::time::{Duration, Instant};
use windows::Win32::UI::Input::KeyboardAndMouse::*;
use windows::Win32::UI::WindowsAndMessaging::*;

/// Unassigned, all of them.
const TAB: u16 = 0x97;
const ESCAPE: u16 = 0x98;
const NEUTRAL: u16 = 0x99;
const MARK: u16 = 0x9a;
const ALT: u16 = 0x9b;
const KEYS: SwitchKeys =
    SwitchKeys { tab: TAB, escape: ESCAPE, alt: &[ALT], neutral: NEUTRAL, with: HOT_KEY_MODIFIERS(0) };

// The program with the hook

static ASKED: OnceLock<Sender<(u32, Step)>> = OnceLock::new();

fn play(part: &str) {
    let (tx, rx) = channel();
    ASKED.set(tx).unwrap();
    let ask = |n, step| ASKED.get().unwrap().send((n, step)).unwrap();
    let step = |step| say(if step == Step::Next { "next" } else { "stop" });
    let taken = Switcher::new(KEYS, ask, step, || say("over")).unwrap();
    say("ready");
    match part {
        "answers" => rx.iter().for_each(|(n, _)| taken.say(n, true)),
        "refuses" => rx.iter().for_each(|(n, _)| taken.say(n, false)),
        // It stays there without the keys.
        "lets go" => {
            drop(taken);
            say("done");
            std::thread::sleep(Duration::from_secs(60));
        }
        // It answers once. Then the thread that should answer does something else.
        "hangs" => {
            taken.say(rx.recv().unwrap().0, true);
            std::thread::sleep(Duration::from_secs(60));
        }
        _ => unreachable!(),
    }
}

// Windows at the other end. A key that arrives there was not held back.

static ARRIVED: [AtomicUsize; 3] = [const { AtomicUsize::new(0) }; 3];

fn windows_listens() {
    let (tx, rx) = channel();
    std::thread::spawn(move || unsafe {
        for (i, key) in [TAB, ESCAPE, MARK].into_iter().enumerate() {
            RegisterHotKey(None, i as i32, HOT_KEY_MODIFIERS(0), key as u32).unwrap();
        }
        tx.send(()).unwrap();
        let mut m = MSG::default();
        while GetMessageW(&mut m, None, 0, 0).0 > 0 {
            if m.message == WM_HOTKEY {
                ARRIVED[m.wParam.0].fetch_add(1, SeqCst);
            }
        }
    });
    rx.recv().unwrap();
}

/// Press this one. Returns whether it came through, and how long Windows waited for the hook.
fn press(which: usize, key: u16) -> (bool, Duration) {
    let before = ARRIVED[which].load(SeqCst);
    let start = Instant::now();
    send(key, false);
    arrives(&ARRIVED[2], MARK);
    let took = start.elapsed();
    send(MARK, true);
    send(key, true);
    std::thread::sleep(Duration::from_millis(30));
    (ARRIVED[which].load(SeqCst) > before, took)
}

fn tab() -> (bool, Duration) {
    press(0, TAB)
}

/// Runs `f` while Alt is held.
fn with_alt<R>(f: impl FnOnce() -> R) -> R {
    send(ALT, false);
    let out = f();
    send(ALT, true);
    out
}

fn is_free() {
    let (through, took) = with_alt(tab);
    assert!(through && took < Duration::from_millis(100), "{through} {took:?}");
}

// The cases

fn gets_tab_while_alt_is_held() {
    let p = Program::start("answers");
    for _ in 0..3 {
        with_alt(|| {
            assert!(!tab().0 && p.says("next"));
            assert!(!tab().0 && p.says("next"));
        });
        assert!(p.says("over"));
    }
}

fn leaves_tab_alone_without_alt() {
    let p = Program::start("answers");
    assert!(tab().0 && p.is_quiet());
    with_alt(|| assert!(press(1, ESCAPE).0, "Alt and Esc is a shortcut of Windows"));
    assert!(p.is_quiet());
}

fn gets_escape_in_a_round() {
    let p = Program::start("answers");
    with_alt(|| {
        assert!(!tab().0 && p.says("next"));
        assert!(!press(1, ESCAPE).0 && p.says("stop"));
    });
    assert!(p.says("over"));
    assert!(press(1, ESCAPE).0);
}

fn has_nothing_to_show() {
    let p = Program::start("refuses");
    is_free();
    assert!(p.is_quiet());
}

fn lets_go_of_the_keys() {
    let p = Program::start("lets go");
    assert!(p.says("done"));
    is_free();
    assert!(p.is_quiet());
}

fn is_ended_by_force_in_a_round() {
    let mut p = Program::start("answers");
    with_alt(|| {
        assert!(!tab().0 && p.says("next"));
        p.end();
        assert!(tab().0);
    });
    is_free();
    // Nothing of it is in the way of the next one.
    let p = Program::start("answers");
    assert!(!with_alt(tab).0 && p.says("next"));
}

fn hangs_in_a_round() {
    let p = Program::start("hangs");
    with_alt(|| {
        assert!(!tab().0 && p.says("next"));
        let (through, took) = tab();
        assert!(through && took < Duration::from_millis(250), "{through} {took:?}");
        println!("    Windows had Tab after {} ms", took.as_millis());
    });
}

fn is_frozen_with_all_its_threads() {
    let p = Program::start("answers");
    let (through, took) = p.frozen(|| with_alt(tab));
    // Windows waits a second at most for each, whatever the registry says: Tab and the mark.
    assert!(through && took < Duration::from_millis(2500), "{through} {took:?}");
    println!("    Windows had Tab after {} ms", took.as_millis());
}

fn main() {
    stage::run(
        play,
        windows_listens,
        cases![
            gets_tab_while_alt_is_held leaves_tab_alone_without_alt gets_escape_in_a_round has_nothing_to_show
            lets_go_of_the_keys is_ended_by_force_in_a_round hangs_in_a_round is_frozen_with_all_its_threads
        ],
    );
}
