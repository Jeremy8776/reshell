//! A process of its own for the windows and menus of Windows about files. Those load code of other programs, and a bad one
//! would take Reshell down with it. In here it only takes this process, which ends with what it was started for.
//!
//! Invariants:
//! - It gets its files from Reshell through its input, never from a skin, and the person has clicked just before.
//! - Pictures of files are made in one that stays for as long as there are more to make. Nobody has clicked for them, and it
//!   shows nothing itself.
//! - It changes nothing by itself. What happens is what the person does in Windows' own window.
mod menu;
pub mod pictures;
mod properties;

use std::io::{BufRead, Write};
use std::path::PathBuf;
use std::process::{Child, Command, Stdio};
use std::time::{Duration, Instant};
use windows::Win32::Foundation::{HWND, LPARAM, POINT};
use windows::Win32::System::LibraryLoader::{LOAD_LIBRARY_SEARCH_DEFAULT_DIRS, SetDefaultDllDirectories};
use windows::Win32::System::Ole::{OleInitialize, OleUninitialize};
use windows::Win32::System::Threading::{
    BELOW_NORMAL_PRIORITY_CLASS, GetCurrentProcess, GetCurrentProcessId, SetPriorityClass,
};
use windows::Win32::UI::WindowsAndMessaging::*;
use windows::core::BOOL;

/// How Reshell starts it. Never a person.
pub const OPTION: &str = "--for-files";

/// Before the files, in a line of its own: where a menu is to open. No path begins with it.
const AT: char = '*';

/// The longest that the window may take to come. A disk that sleeps is slow.
const PATIENCE: Duration = Duration::from_secs(30);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Job {
    Properties,
    /// Windows' own menu, with the entries of other programs.
    Menu,
    Pictures,
}

impl Job {
    const ALL: [(&'static str, Job); 3] =
        [("properties", Job::Properties), ("menu", Job::Menu), ("pictures", Job::Pictures)];
    fn name(self) -> &'static str {
        Job::ALL.iter().find(|j| j.1 == self).map_or("", |j| j.0)
    }
    pub fn parse(name: &str) -> Option<Job> {
        Job::ALL.iter().find(|j| j.0 == name).map(|j| j.1)
    }
}

/// Such a process, which reads what to do. `answers`: and somebody reads what it says.
pub fn spawn(job: Job, answers: bool) -> std::io::Result<Child> {
    let me = std::env::current_exe()?;
    let mut c = Command::new(me);
    let out = if answers { Stdio::piped() } else { Stdio::null() };
    c.args([OPTION, job.name()]).stdin(Stdio::piped()).stdout(out).stderr(Stdio::null());
    c.spawn()
}

/// From Reshell, on a thread that may wait. `at`: the place on the desktop where the person has clicked.
pub fn start(job: Job, files: &[PathBuf], at: (i32, i32)) -> std::io::Result<()> {
    let mut child = spawn(job, false)?;
    // Its window may come to the front, because the person has just clicked for it.
    let _ = unsafe { AllowSetForegroundWindow(child.id()) };
    let mut to = child.stdin.take().ok_or(std::io::ErrorKind::BrokenPipe)?;
    writeln!(to, "{AT}{} {}", at.0, at.1)?;
    // A name cannot have the end of a line in it.
    files.iter().filter_map(|f| f.to_str()).try_for_each(|f| writeln!(to, "{f}"))
}

/// The whole life of that process.
pub fn run(job: Job) -> Result<(), String> {
    if job == Job::Pictures {
        begin()?;
        // The person's own work goes first.
        let _ = unsafe { SetPriorityClass(GetCurrentProcess(), BELOW_NORMAL_PRIORITY_CLASS) };
        return pictures::work().map_err(|e| e.to_string());
    }
    let lines = std::io::stdin().lock().lines().map_while(Result::ok);
    let (at, files) = understand(lines);
    if files.is_empty() {
        return Err("It gets its files from Reshell, and is not for use by hand".into());
    }
    begin()?;
    let done = match job {
        Job::Properties => properties::show(&files).map(|_| true),
        Job::Menu => menu::show(&files, at),
        Job::Pictures => Ok(false),
    };
    let done = done.map_err(|e| e.message());
    if done == Ok(true) {
        stay_for_windows();
    }
    unsafe { OleUninitialize() };
    done.map(|_| ())
}

/// What Reshell has said: the place and the files.
fn understand(lines: impl Iterator<Item = String>) -> (POINT, Vec<PathBuf>) {
    let (mut at, mut files) = (POINT::default(), vec![]);
    for l in lines.filter(|l| !l.is_empty()) {
        match l.strip_prefix(AT) {
            Some(p) => {
                let mut n = p.split(' ').map_while(|n| n.parse().ok());
                at = POINT { x: n.next().unwrap_or(0), y: n.next().unwrap_or(0) };
            }
            None => files.push(PathBuf::from(l)),
        }
    }
    (at, files)
}

fn begin() -> Result<(), String> {
    unsafe {
        // Code of other programs may bring some more along, from its own folder.
        SetDefaultDllDirectories(LOAD_LIBRARY_SEARCH_DEFAULT_DIRS).map_err(|e| e.message())?;
        OleInitialize(None).map_err(|e| e.message())
    }
}

/// Until the window that has been asked for is there and gone again.
fn stay_for_windows() {
    let begin = Instant::now();
    let mut seen = false;
    loop {
        let there = any_window() || menu::at_work();
        seen |= there;
        if !there && (seen || begin.elapsed() > PATIENCE) {
            return;
        }
        unsafe {
            // They are on threads of their own, and some of them have work for this one.
            MsgWaitForMultipleObjects(None, false, 200, QS_ALLINPUT);
            let mut m = MSG::default();
            while PeekMessageW(&mut m, None, 0, 0, PM_REMOVE).as_bool() {
                let _ = TranslateMessage(&m);
                DispatchMessageW(&m);
            }
        }
    }
}

/// Whether anything of this process is on the screen.
fn any_window() -> bool {
    unsafe extern "system" fn one(h: HWND, found: LPARAM) -> BOOL {
        let mut its = 0;
        unsafe {
            GetWindowThreadProcessId(h, Some(&mut its));
            if its == GetCurrentProcessId() && IsWindowVisible(h).as_bool() {
                *(found.0 as *mut bool) = true;
                return false.into();
            }
        }
        true.into()
    }
    let mut found = false;
    let _ = unsafe { EnumWindows(Some(one), LPARAM(&raw mut found as isize)) };
    found
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_job_is_known_by_its_name() {
        for (name, job) in Job::ALL {
            assert_eq!((Job::parse(name), job.name()), (Some(job), name));
        }
        assert_eq!(Job::parse("delete"), None);
    }

    #[test]
    fn the_place_comes_before_the_files() {
        let said = ["*-20 300", r"C:\a.txt", "", r"C:\*.txt"].map(String::from);
        let (at, files) = understand(said.into_iter());
        assert_eq!((at.x, at.y), (-20, 300));
        assert_eq!(files, [r"C:\a.txt", r"C:\*.txt"].map(PathBuf::from));
    }
}
