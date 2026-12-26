//! Locking, sleeping, signing out, restarting and shutting down. Reshell asks before each of them, every time and
//! in its own words, whatever a skin shows on its button.
use crate::settings;
use reshell_skin::Power;
use windows::Win32::Foundation::*;
use windows::Win32::Security::*;
use windows::Win32::System::Power::SetSuspendState;
use windows::Win32::System::Shutdown::*;
use windows::Win32::System::Threading::{GetCurrentProcess, OpenProcessToken};
use windows::Win32::UI::WindowsAndMessaging::*;
use windows::core::{HSTRING, Result, w};

/// The question, and what else there is to know.
fn question(p: Power) -> (&'static str, &'static str) {
    match p {
        Power::Lock => ("Lock the computer?", "Your programs go on."),
        Power::Sleep => ("Put the computer to sleep?", "Your programs are there again when it wakes up."),
        Power::SignOut => ("Sign out?", "All your programs are closed. Save your work first."),
        Power::Restart => ("Restart the computer?", "All programs are closed. Save your work first."),
        Power::ShutDown => ("Shut the computer down?", "All programs are closed. Save your work first."),
    }
}

/// Ask, and do it. The answer is what went wrong.
pub fn ask(owner: HWND, p: Power) -> std::result::Result<(), String> {
    let (title, more) = question(p);
    // Beside a real setup, for trying things out, nobody wants to lose their work.
    let tried = settings::trying_out();
    let note = if tried { "\n\nThis Reshell is only being tried out, so nothing will happen." } else { "" };
    let kind = MB_YESNO | MB_ICONQUESTION | MB_DEFBUTTON2 | MB_SETFOREGROUND | MB_TOPMOST;
    let text = HSTRING::from(format!("{title}\n\n{more}{note}"));
    if unsafe { MessageBoxW(Some(owner), &text, w!("Reshell"), kind) } != IDYES || tried {
        return Ok(());
    }
    carry_out(p).map_err(|e| format!("Windows refused that: {}", e.message()))
}

fn carry_out(p: Power) -> Result<()> {
    // Programs with unsaved work can still say no.
    let why = SHTDN_REASON_MAJOR_OTHER | SHTDN_REASON_MINOR_OTHER | SHTDN_REASON_FLAG_PLANNED;
    unsafe {
        match p {
            Power::Lock => LockWorkStation(),
            Power::Sleep => {
                may_shut_down()?;
                if SetSuspendState(false, false, false) {
                    Ok(())
                } else {
                    Err(windows::core::Error::from_thread())
                }
            }
            Power::SignOut => ExitWindowsEx(EWX_LOGOFF, why),
            Power::Restart => may_shut_down().and_then(|_| ExitWindowsEx(EWX_REBOOT, why)),
            Power::ShutDown => {
                may_shut_down().and_then(|_| ExitWindowsEx(EWX_POWEROFF | EWX_HYBRID_SHUTDOWN, why))
            }
        }
    }
}

/// Everybody who sits at the computer may do this, but a program has to say that it means to.
unsafe fn may_shut_down() -> Result<()> {
    unsafe {
        let mut token = HANDLE::default();
        OpenProcessToken(GetCurrentProcess(), TOKEN_ADJUST_PRIVILEGES | TOKEN_QUERY, &mut token)?;
        let token = windows::core::Owned::new(token);
        let mut wanted = TOKEN_PRIVILEGES { PrivilegeCount: 1, ..Default::default() };
        wanted.Privileges[0].Attributes = SE_PRIVILEGE_ENABLED;
        LookupPrivilegeValueW(None, SE_SHUTDOWN_NAME, &mut wanted.Privileges[0].Luid)?;
        AdjustTokenPrivileges(*token, false, Some(&wanted), 0, None, None)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn whoever_can_lose_work_is_told() {
        for (name, p) in Power::ALL {
            let (title, more) = question(p);
            assert!(title.ends_with('?'), "{name}");
            let loses = matches!(p, Power::SignOut | Power::Restart | Power::ShutDown);
            assert_eq!(more.contains("Save your work"), loses, "{name}");
        }
    }
}
