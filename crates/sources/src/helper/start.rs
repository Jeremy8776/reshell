//! Starts one program of the person without a window, with its two ways to say something, inside a job of Windows.
//!
//! Invariants:
//! - It is in the job from its first moment, and so is everything that it starts. The only handle of the job is in
//!   [`Run`], and nobody inherits it: when that is dropped, or when Reshell ends in whatever way, Windows ends them all.
//! - It inherits three handles: a stdin that is empty, and the ends of the two pipes. Nothing else of Reshell.
//! - It never runs as administrator: not when Reshell does, and not when the program wants to.
use super::quote;
use std::fs::File;
use std::os::windows::ffi::OsStrExt;
use std::os::windows::io::{AsRawHandle, FromRawHandle, OwnedHandle};
use std::path::{Path, PathBuf};
use windows::Win32::Foundation::*;
use windows::Win32::Security::{
    GetTokenInformation, SECURITY_ATTRIBUTES, TOKEN_ELEVATION, TOKEN_QUERY, TokenElevation,
};
use windows::Win32::Storage::FileSystem::{
    CreateFileW, FILE_FLAGS_AND_ATTRIBUTES, FILE_GENERIC_READ, FILE_SHARE_READ, FILE_SHARE_WRITE,
    OPEN_EXISTING,
};
use windows::Win32::System::JobObjects::*;
use windows::Win32::System::Pipes::CreatePipe;
use windows::Win32::System::Threading::*;
use windows::core::{PCWSTR, PWSTR, Result, w};

/// What is started. The arguments go to it just as they are here.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct HelperProgram {
    /// As [`super::program`] found it.
    pub file: PathBuf,
    pub args: Vec<String>,
    /// Its current folder.
    pub folder: PathBuf,
}

/// Bytes that wait in a pipe before the program has to wait.
const ROOM: u32 = 64 * 1024;

/// It runs until this is dropped.
pub struct Run {
    job: OwnedHandle,
}

/// What is listened to while it runs.
pub struct Ends {
    pub process: OwnedHandle,
    pub says: File,
    pub errors: File,
}

impl Run {
    /// Everything in the job, now.
    pub fn end(&self) {
        // SAFETY: the job is ours.
        let _ = unsafe { TerminateJobObject(handle(&self.job), 1) };
    }
}

impl Drop for Run {
    fn drop(&mut self) {
        self.end();
    }
}

fn handle(of: &impl AsRawHandle) -> HANDLE {
    HANDLE(of.as_raw_handle())
}

/// # Safety
/// It must be a handle that nobody else closes.
unsafe fn own(h: HANDLE) -> OwnedHandle {
    unsafe { OwnedHandle::from_raw_handle(h.0) }
}

fn job() -> Result<OwnedHandle> {
    unsafe {
        let job = own(CreateJobObjectW(None, PCWSTR::null())?);
        let mut limits = JOBOBJECT_EXTENDED_LIMIT_INFORMATION::default();
        // The second: one that breaks ends without a window about it.
        limits.BasicLimitInformation.LimitFlags =
            JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE | JOB_OBJECT_LIMIT_DIE_ON_UNHANDLED_EXCEPTION;
        SetInformationJobObject(
            handle(&job),
            JobObjectExtendedLimitInformation,
            &limits as *const _ as _,
            size_of_val(&limits) as u32,
        )?;
        Ok(job)
    }
}

/// Our end, and the one of the program, which can be inherited.
fn pipe() -> Result<(OwnedHandle, OwnedHandle)> {
    let (mut ours, mut its) = (HANDLE::default(), HANDLE::default());
    unsafe {
        CreatePipe(&mut ours, &mut its, None, ROOM)?;
        let (ours, its) = (own(ours), own(its));
        SetHandleInformation(handle(&its), HANDLE_FLAG_INHERIT.0, HANDLE_FLAG_INHERIT)?;
        Ok((ours, its))
    }
}

/// A stdin with nothing in it.
fn nothing() -> Result<OwnedHandle> {
    let how = SECURITY_ATTRIBUTES {
        nLength: size_of::<SECURITY_ATTRIBUTES>() as u32,
        bInheritHandle: true.into(),
        ..Default::default()
    };
    unsafe {
        let h = CreateFileW(
            w!("NUL"),
            FILE_GENERIC_READ.0,
            FILE_SHARE_READ | FILE_SHARE_WRITE,
            Some(&how),
            OPEN_EXISTING,
            FILE_FLAGS_AND_ATTRIBUTES(0),
            None,
        )?;
        Ok(own(h))
    }
}

/// The list of what a new process is given beyond the usual.
struct Gifts(Vec<usize>);
impl Gifts {
    fn new(many: u32) -> Result<Gifts> {
        let mut size = 0;
        unsafe {
            // The first time it only says how large it is.
            let _ = InitializeProcThreadAttributeList(None, many, None, &mut size);
            let mut g = Gifts(vec![0; size.div_ceil(size_of::<usize>())]);
            InitializeProcThreadAttributeList(Some(g.list()), many, None, &mut size)?;
            Ok(g)
        }
    }
    fn list(&mut self) -> LPPROC_THREAD_ATTRIBUTE_LIST {
        LPPROC_THREAD_ATTRIBUTE_LIST(self.0.as_mut_ptr() as _)
    }
    /// # Safety
    /// Windows only keeps where `what` is, so it must stay there until the process has started.
    unsafe fn add(&mut self, which: u32, what: &[HANDLE]) -> Result<()> {
        let list = self.list();
        unsafe {
            UpdateProcThreadAttribute(
                list,
                0,
                which as usize,
                Some(what.as_ptr() as _),
                size_of_val(what),
                None,
                None,
            )
        }
    }
}
impl Drop for Gifts {
    fn drop(&mut self) {
        let list = self.list();
        // SAFETY: `new` gives none away that was not made.
        unsafe { DeleteProcThreadAttributeList(list) };
    }
}

/// Whether Reshell runs as administrator, so that what it starts would as well.
fn is_administrator() -> bool {
    let mut token = HANDLE::default();
    let mut is = TOKEN_ELEVATION::default();
    let mut size = size_of_val(&is) as u32;
    unsafe {
        if OpenProcessToken(GetCurrentProcess(), TOKEN_QUERY, &mut token).is_err() {
            // Nobody knows, so better not.
            return true;
        }
        let token = own(token);
        let asked = GetTokenInformation(
            handle(&token),
            TokenElevation,
            Some(&mut is as *mut _ as _),
            size,
            &mut size,
        );
        asked.is_err() || is.TokenIsElevated != 0
    }
}

fn wide(p: &Path) -> Vec<u16> {
    p.as_os_str().encode_wide().chain([0]).collect()
}

/// Or why it did not start, as a sentence that begins with "it".
pub fn start(p: &HelperProgram) -> std::result::Result<(Run, Ends), String> {
    if is_administrator() {
        return Err("it did not start, because Reshell runs as administrator and a helper never does".into());
    }
    let mut line = quote::line(&p.file, &p.args).map_err(|e| format!("it did not start: {e}"))?;
    begin(p, &mut line).map_err(|e| {
        if e.code() == ERROR_ELEVATION_REQUIRED.to_hresult() {
            return "it wants to run as administrator, and a helper never does".into();
        }
        format!("it did not start: {}", e.message().trim_end_matches('.'))
    })
}

fn begin(p: &HelperProgram, line: &mut [u16]) -> Result<(Run, Ends)> {
    let run = Run { job: job()? };
    let ((says, its_says), (errors, its_errors)) = (pipe()?, pipe()?);
    let empty = nothing()?;
    let (file, folder) = (wide(&p.file), wide(&p.folder));
    let (jobs, handles) = ([handle(&run.job)], [handle(&empty), handle(&its_says), handle(&its_errors)]);
    let mut gifts = Gifts::new(2)?;
    let mut made = PROCESS_INFORMATION::default();
    // SAFETY: everything that Windows is shown lives until the end of this function, and `line` ends with a zero.
    unsafe {
        gifts.add(PROC_THREAD_ATTRIBUTE_JOB_LIST, &jobs)?;
        gifts.add(PROC_THREAD_ATTRIBUTE_HANDLE_LIST, &handles)?;
        let mut how = STARTUPINFOEXW { lpAttributeList: gifts.list(), ..Default::default() };
        how.StartupInfo.cb = size_of_val(&how) as u32;
        how.StartupInfo.dwFlags = STARTF_USESTDHANDLES;
        (how.StartupInfo.hStdInput, how.StartupInfo.hStdOutput, how.StartupInfo.hStdError) =
            (handles[0], handles[1], handles[2]);
        CreateProcessW(
            PCWSTR(file.as_ptr()),
            Some(PWSTR(line.as_mut_ptr())),
            None,
            None,
            true,
            CREATE_NO_WINDOW | EXTENDED_STARTUPINFO_PRESENT,
            None,
            PCWSTR(folder.as_ptr()),
            // The whole of it, because the list stands after the part that this type has.
            &raw const how as *const STARTUPINFOW,
            &mut made,
        )?;
        drop(own(made.hThread));
        let process = own(made.hProcess);
        Ok((run, Ends { process, says: says.into(), errors: errors.into() }))
    }
}

/// Waits until it has ended by itself or was ended, and says with which number.
pub fn wait(process: &OwnedHandle) -> u32 {
    let mut code = 1;
    unsafe {
        WaitForSingleObject(handle(process), INFINITE);
        let _ = GetExitCodeProcess(handle(process), &mut code);
    }
    code
}
