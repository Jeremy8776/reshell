//! Windows' own small window that says how far something is, with a button to stop it. Only for what takes a while.
use std::time::{Duration, Instant};
use windows::Win32::System::Com::{CLSCTX_INPROC_SERVER, CoCreateInstance};
use windows::Win32::UI::Shell::{IProgressDialog, PROGDLG_AUTOTIME, PROGDLG_NOMINIMIZE};
use windows::core::{GUID, HSTRING};

/// `CLSID_ProgressDialog`, which the crate `windows` leaves out.
const DIALOG: GUID = GUID::from_u128(0xF8383852_FCD3_11D1_A6B9_006097DF5BD4);

/// What is over sooner needs none.
const SOON: Duration = Duration::from_millis(800);
/// How often it is brought up to date.
const OFTEN: Duration = Duration::from_millis(100);

pub(crate) struct Progress {
    wanted: bool,
    what: &'static str,
    begin: Instant,
    last: Instant,
    /// The file that it is about now.
    file: String,
    done: u64,
    all: u64,
    window: Option<IProgressDialog>,
}

impl Progress {
    /// `all`: so much there is to do.
    pub fn new(wanted: bool, what: &'static str, all: u64) -> Progress {
        let now = Instant::now();
        Progress { wanted, what, begin: now, last: now, file: String::new(), done: 0, all, window: None }
    }

    pub fn now(&mut self, file: &str) {
        self.file = file.into();
    }

    /// So much more is done. False: the person has stopped it.
    pub fn went(&mut self, more: u64) -> bool {
        self.done += more;
        if !self.wanted || self.begin.elapsed() < SOON || self.last.elapsed() < OFTEN {
            return true;
        }
        self.last = Instant::now();
        if self.window.is_none() {
            self.window = self.open().ok();
            // Without it the work goes on, and cannot be stopped.
            self.wanted = self.window.is_some();
        }
        let Some(w) = &self.window else { return true };
        unsafe {
            let _ = w.SetLine(2, &HSTRING::from(&self.file), true, None);
            let _ = w.SetProgress64(self.done.min(self.all), self.all);
            !w.HasUserCancelled().as_bool()
        }
    }

    fn open(&self) -> windows::core::Result<IProgressDialog> {
        unsafe {
            let w: IProgressDialog = CoCreateInstance(&DIALOG, None, CLSCTX_INPROC_SERVER)?;
            w.SetTitle(&HSTRING::from(self.what))?;
            w.SetLine(1, &HSTRING::from(self.what), false, None)?;
            w.StartProgressDialog(None, None, PROGDLG_AUTOTIME | PROGDLG_NOMINIMIZE, None)?;
            Ok(w)
        }
    }
}

impl Drop for Progress {
    fn drop(&mut self) {
        if let Some(w) = &self.window {
            let _ = unsafe { w.StopProgressDialog() };
        }
    }
}
