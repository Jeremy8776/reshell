//! How often Reshell has come to a sudden end lately. After two within five minutes the next start is a safe one, see `safe.rs`.
//!
//! - Only what is known to be a crash counts. `crash.rs` tells of a panic that ends the program, a fault, and an error of Windows that
//!   ends the main loop. The guard tells of what our process could not see itself, by the number that it ended with.
//! - So these never count: quitting, an update, signing out, a second Reshell, `--check` and other helpers, and Task Manager. It
//!   ends a program with the number 1, as any program can end itself, so 1 says nothing.
//! - One crash can be told twice. The number of the process tells that.
//! - The file may be broken, empty or gone. What cannot be read is not there, and then Reshell starts as ever.
use crate::{home, store, takeover};
use std::io::Read;
use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering::Relaxed};
use std::sync::mpsc::{Receiver, channel};
use std::time::{Duration, SystemTime, UNIX_EPOCH};
use windows::Win32::Foundation::{CloseHandle, WAIT_OBJECT_0};
use windows::Win32::System::Threading::*;

const FILE: &str = "crashes.txt";
const ABOUT: &str = "# When Reshell came to a sudden end: in seconds since 1970, and the number of its process.\n\
                     # After two within five minutes it starts without skins once.\n";
/// Two within this time are no accident.
const CLOSE: u64 = 300;
const KEPT: usize = 4;
/// Ours is never longer, and nobody has to read more of a broken one.
const LONGEST: u64 = 4096;
/// Tells the guard which process it looks after.
pub const VARIABLE: &str = "RESHELL_WATCHED";
/// Windows lets go of the pipe of the guard a moment before the process has ended.
const ENDING: Duration = Duration::from_secs(5);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Crash {
    when: u64,
    process: u32,
}

/// Whatever makes no sense is passed over.
fn parse(text: &str) -> Vec<Crash> {
    let one = |l: &str| {
        let (when, process) = l.trim().split_once(' ')?;
        Some(Crash { when: when.parse().ok()?, process: process.trim().parse().ok()? })
    };
    text.lines().filter_map(one).collect()
}

/// With this one as the last. `None`: it was told already.
fn with(mut all: Vec<Crash>, new: Crash) -> Option<Vec<Crash>> {
    // Windows gives a number again, but hardly within that time.
    if all.iter().any(|c| c.process == new.process && c.when.abs_diff(new.when) <= CLOSE) {
        return None;
    }
    all.push(new);
    all.drain(..all.len().saturating_sub(KEPT));
    Some(all)
}

/// Somebody may have set the clock back in between, so the order in the file counts and not the time.
fn too_often(all: &[Crash]) -> bool {
    matches!(all, [.., a, b] if a.when.abs_diff(b.when) <= CLOSE)
}

fn read(folder: &Path) -> Vec<Crash> {
    let mut bytes = vec![];
    let file = std::fs::File::open(folder.join(FILE));
    let _ = file.and_then(|f| f.take(LONGEST).read_to_end(&mut bytes));
    parse(&String::from_utf8_lossy(&bytes))
}

fn add(folder: &Path, new: Crash) -> Result<(), String> {
    let Some(all) = with(read(folder), new) else { return Ok(()) };
    let lines: String = all.iter().map(|c| format!("{} {}\n", c.when, c.process)).collect();
    store::write(folder, FILE, &format!("{ABOUT}{lines}"), |_| true)
}

/// Whether the next start has to be a safe one.
pub fn due() -> bool {
    too_often(&read(&home::folder()))
}

/// They have had their answer. From here on they are counted anew.
pub fn forget() {
    let _ = std::fs::remove_file(home::folder().join(FILE));
}

/// This process shows skins, and is no helper that ends in a moment.
static COUNTS: AtomicBool = AtomicBool::new(false);

pub fn begin() {
    COUNTS.store(true, Relaxed);
}

/// We are just crashing. Nobody is told when it cannot be written.
pub fn count() {
    // What goes wrong while Windows takes everything away says nothing about the skins.
    if COUNTS.load(Relaxed) && !takeover::session_is_over() {
        tell(std::process::id());
    }
}

fn tell(process: u32) {
    let when = SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_secs());
    let _ = add(&home::folder(), Crash { when, process });
}

/// The numbers with which only a crash ends a program: a panic of Rust, and those that Windows gives.
fn is_crash(code: u32) -> bool {
    const PANIC: u32 = 101;
    const FAULTS: [u32; 9] = [
        0xC000_0005, // memory that is not ours
        0xC000_001D, // no such instruction
        0xC000_0094, // division by zero
        0xC000_00FD, // no room for calls
        0xC000_0374, // memory was written over
        0xC000_0409, // the program or a library has ended itself at once
        0xC000_041D, // a fault while Windows called us
        0xC000_027B, // a fault in a part of Windows that we use
        0x8000_0003, // a check in a library
    ];
    code == PANIC || FAULTS.contains(&code)
}

/// In the guard: wait beside its work for the end of the process that it was started for, and count it if that was a crash.
/// Gives something as soon as that is done.
pub fn look_after() -> Receiver<()> {
    let process = std::env::var(VARIABLE).ok().and_then(|p| p.parse::<u32>().ok());
    let count = |process, code| {
        if is_crash(code) {
            tell(process);
        }
    };
    process.map_or_else(|| channel().1, |p| at_the_end(p, count))
}

/// Call `then` with the number that this process ends with.
fn at_the_end(process: u32, then: impl FnOnce(u32, u32) + Send + 'static) -> Receiver<()> {
    let (tx, rx) = channel();
    // Now, while that process waits for us, so the number is surely still its own.
    let how = PROCESS_QUERY_LIMITED_INFORMATION | PROCESS_SYNCHRONIZE;
    let Ok(handle) = (unsafe { OpenProcess(how, false, process) }) else { return rx };
    let handle = handle.0 as isize;
    std::thread::spawn(move || {
        let handle = windows::Win32::Foundation::HANDLE(handle as *mut _);
        let mut code = 0;
        let ended = unsafe { WaitForSingleObject(handle, INFINITE) } == WAIT_OBJECT_0;
        if ended && unsafe { GetExitCodeProcess(handle, &mut code) }.is_ok() {
            then(process, code);
        }
        let _ = unsafe { CloseHandle(handle) };
        let _ = tx.send(());
    });
    rx
}

/// The guard has done its work and is about to end.
pub fn looked_after(done: Receiver<()>) {
    let _ = done.recv_timeout(ENDING);
}

#[cfg(test)]
mod tests {
    use super::*;

    fn all(of: &[(u64, u32)]) -> Vec<Crash> {
        of.iter().map(|c| Crash { when: c.0, process: c.1 }).collect()
    }

    #[test]
    fn two_within_five_minutes_are_too_often() {
        assert!(!too_often(&[]) && !too_often(&all(&[(1000, 1)])));
        assert!(too_often(&all(&[(1000, 1), (1300, 2)])));
        assert!(!too_often(&all(&[(1000, 1), (1301, 2)])));
        // Only the last two count: what was long ago has had its answer.
        assert!(!too_often(&all(&[(1000, 1), (1010, 2), (9000, 3)])));
        assert!(too_often(&all(&[(1000, 1), (900, 2)])), "the clock was set back");
    }

    #[test]
    fn one_crash_that_is_told_twice_is_one() {
        let one = all(&[(1000, 7)]);
        assert_eq!(with(one.clone(), Crash { when: 1003, process: 7 }), None);
        assert_eq!(with(one, Crash { when: 1003, process: 8 }), Some(all(&[(1000, 7), (1003, 8)])));
        let many = all(&[(1, 1), (2, 2), (3, 3), (4, 4)]);
        assert_eq!(
            with(many, Crash { when: 5, process: 5 }).unwrap(),
            all(&[(2, 2), (3, 3), (4, 4), (5, 5)])
        );
    }

    #[test]
    fn a_broken_file_does_no_harm() {
        let folder = std::env::temp_dir().join(format!("reshell-crashes-{}", std::process::id()));
        assert_eq!(read(&folder), [], "there is none");
        std::fs::create_dir_all(&folder).unwrap();
        let put = |b: &[u8]| std::fs::write(folder.join(FILE), b).unwrap();
        for wrong in [&b""[..], b"\xff\xfe\0\0", b"1000", b"a b\n-1 2\n1000 99999999999\n", &[b'9'; 100_000]]
        {
            put(wrong);
            assert!(!too_often(&read(&folder)));
        }
        // What is still right in it counts, and the next one makes it whole again.
        put(b"half a line\n1000 1\n\xff\xff\n");
        add(&folder, Crash { when: 1100, process: 2 }).unwrap();
        assert_eq!(read(&folder), all(&[(1000, 1), (1100, 2)]));
        assert!(std::fs::read_to_string(folder.join(FILE)).unwrap().starts_with(ABOUT));
        std::fs::remove_dir_all(folder).unwrap();
    }

    #[test]
    fn only_crashes_are_crashes() {
        // Quitting, Task Manager, Ctrl+C, signing out, and a start that Windows has stopped.
        for fine in [0, 1, 0xC000_013A, 0x4001_0004, 0xC000_0142] {
            assert!(!is_crash(fine), "{fine:X}");
        }
        assert!(is_crash(101) && is_crash(0xC000_0005) && is_crash(0xC000_0409));
    }

    #[test]
    fn the_guard_sees_how_a_process_ended() {
        for (how, crashed) in [("-1073741819", true), ("0", false), ("1", false)] {
            let mut c = std::process::Command::new("cmd");
            // It waits for its input to end, so that we are there first.
            c.args(["/d", "/c", &format!("set /p x= & exit {how}")]).stdin(std::process::Stdio::piped());
            let mut child = c.stdout(std::process::Stdio::null()).spawn().unwrap();
            let (tx, rx) = channel();
            let done = at_the_end(child.id(), move |_, code| tx.send(is_crash(code)).unwrap());
            drop(child.stdin.take());
            looked_after(done);
            assert_eq!(rx.try_recv(), Ok(crashed), "{how}");
            child.wait().unwrap();
        }
    }

    #[test]
    fn a_helper_does_not_count() {
        // Nothing has called `begin` in this process, so there is no file, or none that has us in it.
        count();
        assert!(read(&home::folder()).iter().all(|c| c.process != std::process::id()));
    }
}
