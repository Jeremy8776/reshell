//! Every way in which the program with the hook can end or hang, with real processes and real key presses. Each time
//! the key has to be Windows' own again.
//!
//! It uses keys that no keyboard has, in place of the Windows key and the neutral one. They still go to the program
//! in front, and all real keys pass through the hook meanwhile. So it only runs when it is asked to:
//!
//!     RESHELL_KEY_TEST=1 cargo test -p reshell-winkey
//!
//! This program plays all parts itself, so it has its own `main` instead of the usual one.
mod stage;

use reshell_winkey::{Keys, Taken};
use stage::{Program, arrives, say, send};
use std::sync::OnceLock;
use std::sync::atomic::{AtomicUsize, Ordering::SeqCst};
use std::sync::mpsc::{Sender, channel};
use std::time::{Duration, Instant};
use windows::Win32::Foundation::*;
use windows::Win32::UI::Input::KeyboardAndMouse::*;
use windows::Win32::UI::WindowsAndMessaging::*;

/// Unassigned, all of them.
const KEY: u16 = 0x97;
const OTHER: u16 = 0x98;
const NEUTRAL: u16 = 0x99;
/// Sent after a release. When it arrives, so has the release.
const MARK: u16 = 0x9a;
const KEYS: Keys = Keys { taken: &[KEY], neutral: NEUTRAL, with: HOT_KEY_MODIFIERS(0) };

// The program with the hook

static ASKED: OnceLock<Sender<u32>> = OnceLock::new();

fn play(part: &str) {
    let (tx, rx) = channel();
    ASKED.set(tx).unwrap();
    let ask = |n| ASKED.get().unwrap().send(n).unwrap();
    let taken = Taken::new(KEYS, ask, || say("pressed")).unwrap();
    say("ready");
    match part {
        "answers" => rx.iter().for_each(|n| taken.say(n, true)),
        "refuses" => rx.iter().for_each(|n| taken.say(n, false)),
        // It stays there without the key.
        "lets go" => {
            drop(taken);
            say("done");
            std::thread::sleep(Duration::from_secs(60));
        }
        // The thread that should answer does something else.
        "hangs" => std::thread::sleep(Duration::from_secs(60)),
        _ => unreachable!(),
    }
}

// The neutral key is heard by another hook, which was there first, so it hears the keys last. The key itself is
// a hotkey here, because that comes when Windows is done with all hooks: when one does not answer, Windows goes on
// without those that come after it, so without ours as well. `GetAsyncKeyState` changes before the hooks are asked.

static NEUTRALS: AtomicUsize = AtomicUsize::new(0);
static ARRIVED: [AtomicUsize; 2] = [const { AtomicUsize::new(0) }; 2];

extern "system" fn listen(code: i32, what: WPARAM, about: LPARAM) -> LRESULT {
    let k = unsafe { &*(about.0 as *const KBDLLHOOKSTRUCT) };
    if code == HC_ACTION as i32 && what.0 as u32 == WM_KEYUP && k.vkCode as u16 == NEUTRAL {
        NEUTRALS.fetch_add(1, SeqCst);
    }
    unsafe { CallNextHookEx(None, code, what, about) }
}

fn windows_listens() {
    let (tx, rx) = channel();
    std::thread::spawn(move || unsafe {
        SetWindowsHookExW(WH_KEYBOARD_LL, Some(listen), None, 0).unwrap();
        for (i, key) in [KEY, MARK].into_iter().enumerate() {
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

/// Press the key, with another one or alone. Returns whether the neutral key came, so whether it was taken, and
/// how long Windows waited for it, down or up.
fn press(other: bool) -> (bool, Duration) {
    let before = NEUTRALS.load(SeqCst);
    let down = arrives(&ARRIVED[0], KEY);
    std::thread::sleep(Duration::from_millis(40));
    if other {
        send(OTHER, false);
        send(OTHER, true);
    }
    // Sending waits for the hooks as well, so it counts.
    let start = Instant::now();
    send(KEY, true);
    arrives(&ARRIVED[1], MARK);
    let took = start.elapsed().max(down);
    send(MARK, true);
    std::thread::sleep(Duration::from_millis(50));
    (NEUTRALS.load(SeqCst) > before, took)
}

fn is_free() {
    let (taken, took) = press(false);
    assert!(!taken && took < Duration::from_millis(100), "{taken} {took:?}");
}

// The cases

fn gets_a_press_of_the_key_alone() {
    let p = Program::start("answers");
    for _ in 0..3 {
        assert!(press(false).0 && p.says("pressed"));
    }
}

fn leaves_combinations_alone() {
    let p = Program::start("answers");
    assert!(!press(true).0 && p.is_quiet());
    assert!(press(false).0 && p.says("pressed"), "and the next press alone counts again");
}

fn lets_go_of_the_key() {
    let p = Program::start("lets go");
    assert!(p.says("done"));
    is_free();
    assert!(p.is_quiet());
}

fn is_ended_by_force() {
    let mut p = Program::start("answers");
    assert!(press(false).0);
    p.end();
    is_free();
    // Nothing of it is in the way of the next one.
    let p = Program::start("answers");
    assert!(press(false).0 && p.says("pressed"));
}

fn has_nothing_to_show() {
    let p = Program::start("refuses");
    is_free();
    assert!(p.is_quiet());
}

fn hangs() {
    let p = Program::start("hangs");
    let (taken, took) = press(false);
    assert!(!taken && took < Duration::from_millis(250), "{taken} {took:?}");
    println!("    Windows went on after {} ms", took.as_millis());
    assert!(p.is_quiet());
}

fn is_frozen_with_all_its_threads() {
    let p = Program::start("answers");
    let (taken, took) = p.frozen(|| press(false));
    // Windows waits a second at most for each, whatever the registry says.
    assert!(!taken && took < Duration::from_millis(1500), "{taken} {took:?}");
    println!("    Windows went on after {} ms", took.as_millis());
}

fn main() {
    stage::run(
        play,
        windows_listens,
        cases![
            gets_a_press_of_the_key_alone leaves_combinations_alone lets_go_of_the_key is_ended_by_force
            has_nothing_to_show hangs is_frozen_with_all_its_threads
        ],
    );
}
