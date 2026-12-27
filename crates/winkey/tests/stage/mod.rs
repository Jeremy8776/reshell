//! What the tests with real processes and real key presses share: the program with the hook, and Windows at the other end.
use std::io::{BufRead, BufReader, Write};
use std::os::windows::io::AsRawHandle;
use std::process::{Child, Command, Stdio};
use std::sync::atomic::{AtomicUsize, Ordering::SeqCst};
use std::sync::mpsc::{Receiver, channel};
use std::time::{Duration, Instant};
use windows::Win32::Foundation::*;
use windows::Win32::UI::Input::KeyboardAndMouse::*;

windows::core::link!("ntdll.dll" "system" fn NtSuspendProcess(process: HANDLE) -> i32);
windows::core::link!("ntdll.dll" "system" fn NtResumeProcess(process: HANDLE) -> i32);

pub fn say(word: &str) {
    println!("{word}");
    let _ = std::io::stdout().flush();
}

pub struct Program(Child, Receiver<String>);

impl Program {
    pub fn start(part: &str) -> Program {
        let me = std::env::current_exe().unwrap();
        let mut c = Command::new(me).arg(part).stdout(Stdio::piped()).spawn().unwrap();
        let (tx, rx) = channel();
        let out = BufReader::new(c.stdout.take().unwrap());
        std::thread::spawn(move || out.lines().map_while(Result::ok).try_for_each(|l| tx.send(l)));
        let p = Program(c, rx);
        assert!(p.says("ready"));
        p
    }
    pub fn says(&self, word: &str) -> bool {
        self.1.recv_timeout(Duration::from_secs(1)).is_ok_and(|w| w == word)
    }
    pub fn is_quiet(&self) -> bool {
        self.1.recv_timeout(Duration::from_millis(300)).is_err()
    }
    /// Runs `f` while all its threads stand still.
    pub fn frozen<R>(&self, f: impl FnOnce() -> R) -> R {
        let process = HANDLE(self.0.as_raw_handle());
        assert_eq!(unsafe { NtSuspendProcess(process) }, 0);
        let out = f();
        assert_eq!(unsafe { NtResumeProcess(process) }, 0);
        out
    }
    pub fn end(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}
impl Drop for Program {
    fn drop(&mut self) {
        self.end();
    }
}

pub fn send(key: u16, up: bool) {
    let flags = if up { KEYEVENTF_KEYUP } else { KEYBD_EVENT_FLAGS(0) };
    let ki = KEYBDINPUT { wVk: VIRTUAL_KEY(key), dwFlags: flags, ..Default::default() };
    let i = INPUT { r#type: INPUT_KEYBOARD, Anonymous: INPUT_0 { ki } };
    assert_eq!(unsafe { SendInput(&[i], size_of::<INPUT>() as i32) }, 1);
}

/// Press a hotkey, wait until Windows has it, and say how long that took.
pub fn arrives(counter: &AtomicUsize, key: u16) -> Duration {
    let before = counter.load(SeqCst);
    let start = Instant::now();
    send(key, false);
    while counter.load(SeqCst) == before {
        assert!(start.elapsed() < Duration::from_secs(5), "Windows never got the key");
        std::thread::sleep(Duration::from_millis(1));
    }
    start.elapsed()
}

/// Runs the cases one after the other, for there is only one keyboard, or plays the part of the program with the hook.
pub fn run(play: fn(&str), listen: fn(), cases: &[(&str, fn())]) {
    if let Some(part) = std::env::args().nth(1).filter(|a| !a.starts_with('-')) {
        return play(&part);
    }
    if std::env::var_os("RESHELL_KEY_TEST").is_none() {
        println!("\nLeft out, because it presses keys: set RESHELL_KEY_TEST=1 to run it\n");
        return;
    }
    listen();
    println!("\nThe program with the key ...");
    for (name, case) in cases {
        case();
        println!("  {} ... ok", name.replace('_', " "));
    }
    println!("{} cases passed\n", cases.len());
}

#[macro_export]
macro_rules! cases {
    ($($case:ident)*) => { &[$((stringify!($case), $case as fn())),*] };
}
