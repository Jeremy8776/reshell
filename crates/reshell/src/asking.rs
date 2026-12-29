//! `reshell --ask`: a program, a script or an assistant asks the person something, and waits. The question comes in as JSON, and the word on
//! the button that was pressed goes out. What it needs to know is in `docs/ASK.md`.
//!
//! The question must not outlive whoever asks it, so this also ends when the program that has started it does.
use crate::questions::place;
use std::io::{IsTerminal, Read, Write};
use windows::Win32::Foundation::{CloseHandle, FILETIME, HANDLE};
use windows::Win32::System::Diagnostics::ToolHelp::*;
use windows::Win32::System::Threading::*;

/// Longer than any question may be.
const LONGEST: u64 = 60 * 1024;
const EXAMPLE: &str = r#"{"app": "Backup", "title": "Overwrite the old one?", "buttons": ["Yes", "No"]}"#;

pub fn ask() -> Result<(), String> {
    let mut input = std::io::stdin();
    if input.is_terminal() {
        return Err(format!("--ask reads a question from another program, such as:\n{EXAMPLE}"));
    }
    let mut json = vec![];
    // Nobody waits for a question that never comes.
    end_with_parent();
    input.by_ref().take(LONGEST + 1).read_to_end(&mut json).map_err(|e| e.to_string())?;
    if json.len() as u64 > LONGEST {
        return Err("The question is too long".into());
    }
    let word = reshell_sources::ask(&place(), &json)?;
    let mut out = std::io::stdout();
    out.write_all(word.as_bytes()).and_then(|_| out.flush()).map_err(|e| e.to_string())
}

fn end_with_parent() {
    let Some(p) = parent() else { return };
    let p = p.0 as usize;
    std::thread::spawn(move || {
        unsafe { WaitForSingleObject(HANDLE(p as _), INFINITE) };
        std::process::exit(1);
    });
}

fn parent() -> Option<HANDLE> {
    unsafe {
        let all = CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0).ok()?;
        let mut e = PROCESSENTRY32W { dwSize: size_of::<PROCESSENTRY32W>() as u32, ..Default::default() };
        let (us, mut found, mut more) = (GetCurrentProcessId(), None, Process32FirstW(all, &mut e).is_ok());
        while more && found.is_none() {
            found = (e.th32ProcessID == us).then_some(e.th32ParentProcessID);
            more = Process32NextW(all, &mut e).is_ok();
        }
        let _ = CloseHandle(all);
        let p = OpenProcess(PROCESS_SYNCHRONIZE | PROCESS_QUERY_LIMITED_INFORMATION, false, found?).ok()?;
        // When the parent has ended already, another program can have its number.
        (born(p)? <= born(GetCurrentProcess())?).then_some(p)
    }
}

fn born(p: HANDLE) -> Option<u64> {
    let [mut at, mut a, mut b, mut c] = [FILETIME::default(); 4];
    unsafe { GetProcessTimes(p, &mut at, &mut a, &mut b, &mut c) }.ok()?;
    Some((at.dwHighDateTime as u64) << 32 | at.dwLowDateTime as u64)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_parent_is_known_and_the_example_is_a_question() {
        assert!(parent().is_some());
        assert!(reshell_sources::Question::read(EXAMPLE.as_bytes()).is_ok());
    }
}
