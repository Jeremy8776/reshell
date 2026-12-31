//! The way of a command from `reshell --do` to the Reshell that runs, and of its answer back. Both are a `WM_COPYDATA`, like a package
//! in `passed_on.rs`.
//!
//! - **Who can send.** Windows lets a program reach the windows of its own desktop only, and none of a program with more rights than its
//!   own. We never open that filter. The sender also names a window for the answer, and that has to belong to the same person with the
//!   same rights as ours. Whoever sends could name a window of somebody else: then the answer goes there, and not to them.
//! - **What it can do** is in `command.rs`, and that is little on purpose.
//! - The window procedure only checks and counts. The main loop does what was wanted, and another thread brings the answer, so nobody who
//!   does not take it can hold us up.
use crate::base::shown;
use crate::command::{self, Command, Rate};
use crate::events::{Event, post};
use crate::window;
use std::cell::RefCell;
use std::path::PathBuf;
use std::process::ExitCode;
use std::sync::Mutex;
use std::time::{Duration, Instant};
use windows::Win32::Foundation::*;
use windows::Win32::Security::*;
use windows::Win32::System::DataExchange::COPYDATASTRUCT;
use windows::Win32::System::Threading::*;
use windows::Win32::UI::WindowsAndMessaging::*;

/// Tell these from what other programs send in this way.
const COMMAND: usize = 0x5265_7364;
const WHAT_IS_ON: usize = 0x5265_736f;
const ANSWER: usize = 0x5265_7361;

/// What the window says at once. An older Reshell says 0.
const TAKEN: isize = 1;
const WRONG: isize = 2;
const TOO_MANY: isize = 3;
const STRANGER: isize = 4;

/// For Reshell to take it, and to answer. A layout can take a while.
const PATIENCE: Duration = Duration::from_secs(10);
/// For the other side to take the answer.
const TO_ANSWER_MS: u32 = 2000;
/// Of an answer, in letters. Twelve skins have twelve paths.
const MOST: usize = 400_000;

/// What the main loop gets.
#[derive(Clone, Debug, PartialEq)]
pub enum Wanted {
    Do(Command),
    /// The files of the skins that are on, for `reshell --list`.
    WhatIsOn,
}

/// Something for which `take` has the code.
pub fn is_ours(kind: usize) -> bool {
    kind == COMMAND || kind == WHAT_IS_ON
}

/// The window procedure of the running Reshell got this. `from` is the window that the answer goes to.
pub fn take(kind: usize, from: WPARAM, bytes: &[u8]) -> isize {
    static RATE: Mutex<Rate> = Mutex::new(Rate::new());
    // Before anything else, so that wrong ones cost no more than right ones.
    if !RATE.lock().is_ok_and(|mut r| r.take(Instant::now())) {
        return TOO_MANY;
    }
    let from = from.0 as isize;
    if !is_like_us(HWND(from as *mut _)) {
        return STRANGER;
    }
    let what = match kind {
        WHAT_IS_ON => Some(Wanted::WhatIsOn),
        _ => text(bytes, command::LONGEST * 2).and_then(|t| command::parse(&t).ok()).map(Wanted::Do),
    };
    let Some(what) = what else { return WRONG };
    post(Event::Command(what, from));
    TAKEN
}

/// `most`: in units of UTF-16.
fn text(bytes: &[u8], most: usize) -> Option<String> {
    let (pairs, []) = bytes.as_chunks::<2>() else { return None };
    if pairs.len() > most {
        return None;
    }
    let all: Vec<u16> = pairs.iter().map(|p| u16::from_le_bytes(*p)).collect();
    String::from_utf16(&all).ok()
}

/// Tell whoever sent it how it went.
pub fn answer(to: isize, done: Result<String, String>) {
    let said = match done {
        Ok(t) => format!("+{t}"),
        Err(e) => format!("-{e}"),
    };
    let bring = move || {
        let _ = send(HWND(to as *mut _), WPARAM(0), ANSWER, &said, TO_ANSWER_MS);
    };
    let _ = std::thread::Builder::new().name("answer".into()).spawn(bring);
}

fn send(
    to: HWND,
    from: WPARAM,
    kind: usize,
    text: &str,
    wait_ms: u32,
) -> std::result::Result<isize, WIN32_ERROR> {
    let text: Vec<u16> = text.encode_utf16().take(MOST).collect();
    let data = COPYDATASTRUCT {
        dwData: kind,
        cbData: size_of_val(&text[..]) as u32,
        lpData: text.as_ptr() as *mut _,
    };
    let mut said = 0;
    let done = unsafe {
        let data = LPARAM(&raw const data as isize);
        SendMessageTimeoutW(to, WM_COPYDATA, from, data, SMTO_ABORTIFHUNG, wait_ms, Some(&raw mut said))
    };
    if done.0 == 0 { Err(unsafe { GetLastError() }) } else { Ok(said as isize) }
}

struct Token(HANDLE);

impl Drop for Token {
    fn drop(&mut self) {
        let _ = unsafe { CloseHandle(self.0) };
    }
}

impl Token {
    fn of(process: HANDLE) -> windows::core::Result<Token> {
        let mut token = HANDLE::default();
        unsafe { OpenProcessToken(process, TOKEN_QUERY, &mut token)? };
        Ok(Token(token))
    }
    /// Who it is, and with which rights: both are a number of Windows' own kind.
    fn number(&self, what: TOKEN_INFORMATION_CLASS) -> windows::core::Result<Vec<u8>> {
        unsafe {
            let mut size = 0;
            let _ = GetTokenInformation(self.0, what, None, 0, &mut size);
            // Eight bytes each, because that is how it has to lie.
            let mut all = vec![0u64; (size as usize).div_ceil(8).max(2)];
            GetTokenInformation(self.0, what, Some(all.as_mut_ptr() as _), size, &mut size)?;
            // `TOKEN_USER` and `TOKEN_MANDATORY_LABEL` are the same: one number with its marks.
            let sid = (*(all.as_ptr() as *const TOKEN_USER)).User.Sid;
            Ok(std::slice::from_raw_parts(sid.0 as *const u8, GetLengthSid(sid) as usize).to_vec())
        }
    }
    fn who(&self) -> windows::core::Result<[Vec<u8>; 2]> {
        Ok([self.number(TokenUser)?, self.number(TokenIntegrityLevel)?])
    }
}

/// The program of this window runs for the same person, with neither more nor fewer rights.
fn is_like_us(window: HWND) -> bool {
    let mut process = 0;
    if unsafe { GetWindowThreadProcessId(window, Some(&mut process)) } == 0 {
        return false;
    }
    like_us(process).unwrap_or(false)
}

fn like_us(process: u32) -> windows::core::Result<bool> {
    let process = Token(unsafe { OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, process)? });
    let theirs = Token::of(process.0)?.who()?;
    Ok(theirs == Token::of(unsafe { GetCurrentProcess() })?.who()?)
}

/// Why nothing came of a command, for the number that the process ends with.
#[derive(Clone, Debug, PartialEq)]
pub enum Failed {
    /// Reshell could not do it.
    Refused(String),
    /// There is a mistake in the command.
    Wrong(String),
    /// Nobody is there to do it.
    Away(String),
}

impl Failed {
    fn code(&self) -> u8 {
        match self {
            Failed::Refused(_) => 1,
            Failed::Wrong(_) => 2,
            Failed::Away(_) => 3,
        }
    }
}

/// An answer can have the names of other people's skins in it, and a terminal obeys some letters.
fn plain(answer: &str) -> String {
    answer.chars().filter(|c| *c == '\n' || shown(*c)).collect()
}

/// `reshell --do`.
pub fn run(command: &str) -> ExitCode {
    let sent = match command::parse(command) {
        Ok(_) => ask(COMMAND, command),
        Err(e) => Err(Failed::Wrong(e)),
    };
    match sent {
        Ok(said) => {
            println!("{}", plain(&said));
            ExitCode::SUCCESS
        }
        Err(e) => {
            let (Failed::Refused(why) | Failed::Wrong(why) | Failed::Away(why)) = &e;
            eprintln!("{}", plain(why));
            ExitCode::from(e.code())
        }
    }
}

/// The skins that are on in the Reshell that runs. `None`: it does not say.
pub fn what_is_on() -> Option<Vec<PathBuf>> {
    Some(ask(WHAT_IS_ON, "").ok()?.lines().map(PathBuf::from).collect())
}

thread_local! {
    /// The window that has to answer, and what it said.
    static HEARD: RefCell<(isize, Option<String>)> = const { RefCell::new((0, None)) };
}

fn ask(kind: usize, what: &str) -> Result<String, Failed> {
    let away = |why: &str| Err(Failed::Away(why.into()));
    let Some(to) = window::wake() else {
        return away("Reshell is not running, so nobody can do that.");
    };
    HEARD.set((to.0 as isize, None));
    let ours = window::answer_window(hear).map_err(|e| Failed::Away(e.to_string()))?;
    let until = Instant::now() + PATIENCE;
    match send(to, WPARAM(ours.0.0 as usize), kind, what, PATIENCE.as_millis() as u32) {
        Ok(TAKEN) => {}
        Ok(WRONG) => {
            return Err(Failed::Wrong("The Reshell that is running does not know this command.".into()));
        }
        Ok(TOO_MANY) => {
            return Err(Failed::Refused("Too many commands at once. Wait a moment, and try again.".into()));
        }
        Ok(STRANGER) | Err(ERROR_ACCESS_DENIED) => {
            return Err(Failed::Refused(
                "Reshell takes commands only from programs of the same person with the same rights. Is one of the two \
                 running as administrator?"
                    .into(),
            ));
        }
        Ok(_) => return away("The Reshell that is running is an older one. It does not take commands."),
        Err(_) => return away("Reshell does not answer."),
    }
    loop {
        let mut m = MSG::default();
        // The answer comes while this looks for other messages. There are none.
        while unsafe { PeekMessageW(&mut m, None, 0, 0, PM_REMOVE) }.as_bool() {
            unsafe { DispatchMessageW(&m) };
        }
        if let Some(said) = HEARD.with_borrow_mut(|h| h.1.take()) {
            return match said.split_at_checked(1) {
                Some(("+", what)) => Ok(what.into()),
                Some((_, why)) => Err(Failed::Refused(why.into())),
                None => away("Reshell did not say how it went."),
            };
        }
        let left = until.saturating_duration_since(Instant::now());
        if left.is_zero() {
            return away("Reshell took the command, but did not say how it went.");
        }
        unsafe { MsgWaitForMultipleObjects(None, false, left.as_millis() as u32 + 1, QS_ALLINPUT) };
    }
}

/// Of the window that waits for the answer. It exists for a moment, and takes nothing but one text.
extern "system" fn hear(h: HWND, m: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    if m != WM_COPYDATA {
        return unsafe { DefWindowProcW(h, m, wp, lp) };
    }
    // Windows has copied it into this process, and says rightly how long it is.
    let Some(d) = (unsafe { (lp.0 as *const COPYDATASTRUCT).as_ref() }) else { return LRESULT(0) };
    if d.dwData != ANSWER || d.lpData.is_null() || d.cbData as usize > MOST * 2 {
        return LRESULT(0);
    }
    let bytes = unsafe { std::slice::from_raw_parts(d.lpData as *const u8, d.cbData as usize) };
    let Some(said) = text(bytes, MOST) else { return LRESULT(0) };
    HEARD.with_borrow_mut(|h| h.1 = Some(said));
    LRESULT(1)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_whole_text_of_the_right_length_is_read() {
        let of = |s: &str| s.encode_utf16().flat_map(u16::to_le_bytes).collect::<Vec<_>>();
        assert_eq!(text(&of("theme Néon"), 100).as_deref(), Some("theme Néon"));
        assert_eq!(text(&of("theme"), 4), None);
        assert_eq!(text(b"abc", 100), None);
        assert_eq!(text(&[0, 0xd8], 100), None, "half a character");
    }

    #[test]
    fn a_terminal_gets_no_signs_that_it_obeys() {
        assert_eq!(plain("dock\u{1b}[2J is off\r\nN\u{e9}on\u{202e}"), "dock[2J is off\nN\u{e9}on");
    }

    #[test]
    fn the_same_person_with_the_same_rights_is_like_us() {
        assert!(like_us(std::process::id()).unwrap());
        let mut child = std::process::Command::new("cmd")
            .args(["/d", "/c", "set /p x="])
            .stdin(std::process::Stdio::piped())
            .stdout(std::process::Stdio::null())
            .spawn()
            .unwrap();
        assert!(like_us(child.id()).unwrap());
        drop(child.stdin.take());
        child.wait().unwrap();
        // Windows itself, as another person.
        assert!(!like_us(4).unwrap_or(false));
        assert!(!is_like_us(HWND::default()), "nobody to answer to");
    }

    #[test]
    fn one_without_a_window_to_answer_is_refused() {
        let good: Vec<u8> = "theme none".encode_utf16().flat_map(u16::to_le_bytes).collect();
        assert_eq!(take(COMMAND, WPARAM(0), &good), STRANGER);
        assert!(is_ours(COMMAND) && is_ours(WHAT_IS_ON) && !is_ours(ANSWER) && !is_ours(0));
    }

    #[test]
    fn an_answer_finds_its_way() {
        let us = window::answer_window(hear).unwrap();
        let to = us.0.0 as isize;
        // From a thread of its own, as in the running Reshell, while this one waits for it.
        answer(to, Err("No.\nWhy: \u{e9}".into()));
        let until = Instant::now() + Duration::from_secs(5);
        let mut m = MSG::default();
        let said = loop {
            let _ = unsafe { PeekMessageW(&mut m, None, 0, 0, PM_REMOVE) };
            if let Some(s) = HEARD.with_borrow_mut(|h| h.1.take()) {
                break s;
            }
            assert!(Instant::now() < until);
            unsafe { MsgWaitForMultipleObjects(None, false, 100, QS_ALLINPUT) };
        };
        assert_eq!(said, "-No.\nWhy: \u{e9}");
    }

    /// All of the way, with the hidden window of a Reshell that does nothing else. In a process and a folder of its own, so that no
    /// other Reshell can be taken for it.
    #[test]
    fn a_command_gets_there_and_its_answer_comes_back() {
        const HERE: &str = "RESHELL_COMMAND_TEST";
        if std::env::var_os(HERE).is_none() {
            let folder = std::env::temp_dir().join(format!("reshell-command-{}", std::process::id()));
            let done = std::process::Command::new(std::env::current_exe().unwrap())
                .args(["--exact", "commanding::tests::a_command_gets_there_and_its_answer_comes_back"])
                .env(HERE, "1")
                .env("RESHELL_HOME", &folder)
                .output()
                .unwrap();
            let _ = std::fs::remove_dir_all(folder);
            return assert!(done.status.success(), "{}", String::from_utf8_lossy(&done.stdout));
        }
        assert!(matches!(ask(COMMAND, "theme none"), Err(Failed::Away(_))), "nobody is there");
        let events = crate::events::open();
        window::register().unwrap();
        let _there = window::control_window().unwrap();
        let asks = std::thread::spawn(|| {
            let first = [ask(COMMAND, "theme none"), ask(COMMAND, "layout x"), ask(COMMAND, "nonsense")];
            let on = what_is_on();
            let many = (0..20).map(|_| ask(COMMAND, "theme none"));
            let refused = many.filter(|a| matches!(a, Err(Failed::Refused(w)) if w.contains("Too many")));
            (first, on, refused.count())
        });
        let mut m = MSG::default();
        while !asks.is_finished() {
            unsafe { MsgWaitForMultipleObjects(None, false, 20, QS_ALLINPUT) };
            while unsafe { PeekMessageW(&mut m, None, 0, 0, PM_REMOVE) }.as_bool() {
                unsafe { DispatchMessageW(&m) };
            }
            for e in events.try_iter() {
                let Event::Command(what, to) = e else { continue };
                answer(
                    to,
                    match what {
                        Wanted::Do(Command::Theme(None)) => Ok("Done.".into()),
                        Wanted::Do(_) => Err("There is no such thing.".into()),
                        Wanted::WhatIsOn => Ok("C:/a/skin.toml\nC:/b/skin.toml".into()),
                    },
                );
            }
        }
        let (first, on, refused) = asks.join().unwrap();
        assert_eq!(first[0], Ok("Done.".into()));
        assert_eq!(first[1], Err(Failed::Refused("There is no such thing.".into())));
        assert!(matches!(&first[2], Err(Failed::Wrong(_))));
        assert_eq!(on, Some(vec!["C:/a/skin.toml".into(), "C:/b/skin.toml".into()]));
        assert!(refused > 5, "{refused}");
    }

    #[test]
    fn a_reason_has_a_number() {
        let all = [Failed::Refused, Failed::Wrong, Failed::Away].map(|f| f(String::new()).code());
        assert_eq!(all, [1, 2, 3]);
    }
}
