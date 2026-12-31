//! Lets a running Reshell end, before its files are replaced or taken away. It is asked in the ordinary way, as its own menu does, so it
//! writes down what is open and gives the taskbar, the icons, the wallpaper and the windows back.
//!
//! Invariant: nothing is ever stopped by force. Among the processes is the guard, and it may be just giving the taskbar back.
use crate::watch::plain;
use crate::window;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};
use windows::Win32::Foundation::{CloseHandle, HANDLE, HWND, LPARAM, WPARAM};
use windows::Win32::System::Diagnostics::ToolHelp::*;
use windows::Win32::System::Threading::*;
use windows::Win32::UI::WindowsAndMessaging::{GetWindowThreadProcessId, IsWindow, PostMessageW, WM_CLOSE};
use windows::core::PWSTR;

/// Giving everything back takes a second or two. Explorer can be slow, and a copy of files may have to finish.
const PATIENCE: Duration = Duration::from_secs(45);
const STEP: Duration = Duration::from_millis(100);

const STAYS: &str = "Reshell is still at work, so nothing was changed. Close its windows, quit it with its icon beside the clock, and \
                     try again.";

/// The Reshell that uses the same settings and runs now.
pub struct Running {
    window: HWND,
    /// None when Windows does not say, for example because it runs as administrator.
    pub program: Option<PathBuf>,
}

pub fn running() -> Option<Running> {
    window::wake().map(of)
}

fn of(window: HWND) -> Running {
    let mut process = 0;
    unsafe { GetWindowThreadProcessId(window, Some(&mut process)) };
    Running { window, program: program_of(process) }
}

impl Running {
    /// Ask it to, and wait until it is gone with all that it has started.
    pub fn end(self) -> Result<(), String> {
        self.end_within(PATIENCE)
    }

    fn end_within(self, patience: Duration) -> Result<(), String> {
        let asked = unsafe { PostMessageW(Some(self.window), WM_CLOSE, WPARAM(0), LPARAM(0)) };
        asked
            .map_err(|e| format!("Windows did not let us ask Reshell to end: {}\n\n{STAYS}", e.message()))?;
        let begin = Instant::now();
        while unsafe { IsWindow(Some(self.window)) }.as_bool() {
            if begin.elapsed() > patience {
                return Err(STAYS.into());
            }
            std::thread::sleep(STEP);
        }
        self.program.map_or(Ok(()), |p| gone_within(&p, patience.saturating_sub(begin.elapsed())))
    }
}

/// Wait until no process of this program is left, apart from this one.
pub fn all_gone(program: &Path) -> Result<(), String> {
    gone_within(program, PATIENCE)
}

fn gone_within(program: &Path, patience: Duration) -> Result<(), String> {
    let begin = Instant::now();
    while alive(program) {
        if begin.elapsed() > patience {
            return Err(STAYS.into());
        }
        std::thread::sleep(STEP);
    }
    Ok(())
}

/// Whether two paths lead to the same file, however they are written.
pub fn same(a: &Path, b: &Path) -> bool {
    let real = |p: &Path| plain(&std::fs::canonicalize(p).unwrap_or(p.into()));
    real(a) == real(b)
}

fn alive(program: &Path) -> bool {
    let Some(name) = program.file_name().map(|n| n.to_string_lossy().to_lowercase()) else { return false };
    let Ok(all) = (unsafe { CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0) }) else { return false };
    let mut e = PROCESSENTRY32W { dwSize: size_of::<PROCESSENTRY32W>() as u32, ..Default::default() };
    let us = std::process::id();
    let mut more = unsafe { Process32FirstW(all, &mut e) }.is_ok();
    let mut found = false;
    while more && !found {
        let end = e.szExeFile.iter().position(|c| *c == 0).unwrap_or(0);
        found = e.th32ProcessID != us
            && String::from_utf16_lossy(&e.szExeFile[..end]).to_lowercase() == name
            && program_of(e.th32ProcessID).is_some_and(|p| same(&p, program));
        more = unsafe { Process32NextW(all, &mut e) }.is_ok();
    }
    close(all);
    found
}

/// The file of a process that has not ended.
fn program_of(process: u32) -> Option<PathBuf> {
    let how = PROCESS_QUERY_LIMITED_INFORMATION;
    let p = unsafe { OpenProcess(how, false, process) }.ok()?;
    let mut b = vec![0u16; 32_768];
    let mut n = b.len() as u32;
    let done = unsafe { QueryFullProcessImageNameW(p, PROCESS_NAME_WIN32, PWSTR(b.as_mut_ptr()), &mut n) };
    close(p);
    done.ok().map(|_| PathBuf::from(String::from_utf16_lossy(&b[..n as usize])))
}

fn close(h: HANDLE) {
    let _ = unsafe { CloseHandle(h) };
}

#[cfg(test)]
mod tests {
    use super::super::tests::Place;
    use super::*;
    use std::process::{Command, Stdio};
    use windows::Win32::UI::WindowsAndMessaging::*;
    use windows::core::w;

    const SOON: Duration = Duration::from_millis(300);

    #[test]
    fn a_program_is_waited_for_until_its_last_process_is_gone() {
        let p = Place::new();
        // One of Windows' own that takes its time, under a name that nothing else has.
        let waits = p.0.join("reshell-stand-in.exe");
        let system = PathBuf::from(std::env::var_os("SystemRoot").unwrap()).join("System32");
        std::fs::copy(system.join("ping.exe"), &waits).unwrap();
        assert!(!alive(&waits));
        let mut c = Command::new(&waits);
        let mut child = c.args(["-n", "60", "127.0.0.1"]).stdout(Stdio::null()).spawn().unwrap();
        // However the path is written.
        let other = PathBuf::from(waits.display().to_string().to_uppercase().replace('\\', "/"));
        assert!(alive(&waits) && alive(&other));
        assert!(!alive(&p.0.join("elsewhere/reshell-stand-in.exe")), "the same name in another folder");
        assert!(gone_within(&waits, SOON).unwrap_err().contains("still at work"));
        child.kill().unwrap();
        child.wait().unwrap();
        all_gone(&waits).unwrap();
        all_gone(&std::env::current_exe().unwrap()).unwrap();
    }

    /// A window of the test in place of the one of a Reshell. The real one is never looked for.
    fn window() -> HWND {
        let (tx, rx) = std::sync::mpsc::channel();
        std::thread::spawn(move || unsafe {
            let none = WINDOW_EX_STYLE(0);
            let w = CreateWindowExW(none, w!("STATIC"), None, WS_POPUP, 0, 0, 0, 0, None, None, None, None)
                .unwrap();
            tx.send(w.0 as isize).unwrap();
            let mut m = MSG::default();
            // It closes itself when it is asked to, as every window does.
            while IsWindow(Some(w)).as_bool() && GetMessageW(&mut m, None, 0, 0).as_bool() {
                DispatchMessageW(&m);
            }
        });
        HWND(rx.recv().unwrap() as _)
    }

    #[test]
    fn it_ends_when_it_is_asked() {
        let r = of(window());
        assert!(same(r.program.as_deref().unwrap(), &std::env::current_exe().unwrap()));
        r.end().unwrap();
    }

    #[test]
    fn one_that_does_not_end_is_not_forced() {
        // Nobody answers messages for a window whose thread is busy elsewhere, and this thread is.
        let none = WINDOW_EX_STYLE(0);
        let w = unsafe {
            CreateWindowExW(none, w!("STATIC"), None, WS_POPUP, 0, 0, 0, 0, None, None, None, None)
        };
        let w = w.unwrap();
        assert!(of(w).end_within(SOON).unwrap_err().contains("nothing was changed"));
        unsafe { DestroyWindow(w).unwrap() };
    }
}
