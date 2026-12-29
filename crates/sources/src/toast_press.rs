//! Tells a program that a button of its notification was pressed, in the way Windows does it.
//!
//! A program that wants to hear about it has named an object of its own to Windows, in the registry or on its entry in the Start
//! menu. Windows starts the program when it is not running. Without such an object nobody outside can press.
use crate::toast_buttons::Way;
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::time::{Duration, Instant};
use windows::Foundation::Uri;
use windows::System::Launcher;
use windows::Win32::Foundation::{ERROR_SUCCESS, PROPERTYKEY};
use windows::Win32::System::Com::{
    CLSCTX_LOCAL_SERVER, CLSIDFromString, CoAllowSetForegroundWindow, CoCreateInstance, CoTaskMemFree,
};
use windows::Win32::System::Registry::{HKEY_CLASSES_ROOT, RRF_RT_REG_SZ, RegGetValueW};
use windows::Win32::UI::Notifications::{INotificationActivationCallback, NOTIFICATION_USER_INPUT_DATA};
use windows::Win32::UI::Shell::{IShellItem2, SHCreateItemFromParsingName};
use windows::core::{GUID, HSTRING, PCWSTR, Result, w};

/// `System.AppUserModel.ToastActivatorCLSID`.
const ACTIVATOR: PROPERTYKEY =
    PROPERTYKEY { fmtid: GUID::from_u128(0x9f4c2855_9f79_4b39_a8d0_e1d42de1d5f3), pid: 26 };
/// `System.AppUserModel.ID`.
const PROGRAM: PROPERTYKEY = PROPERTYKEY { pid: 5, ..ACTIVATOR };
/// Folders inside each other in the Start menu.
const DEEPEST: usize = 4;
const LOOK_AGAIN: Duration = Duration::from_secs(600);

/// The object of this program that hears about presses.
pub fn activator(program: &str) -> Option<GUID> {
    let named = registered(program).or_else(|| in_start_menu(program))?;
    (named != GUID::zeroed()).then_some(named)
}

fn registered(program: &str) -> Option<GUID> {
    // The name is not ours, and a key can be anywhere below.
    if program.contains(['\\', '\0']) {
        return None;
    }
    let key = HSTRING::from(format!(r"AppUserModelId\{program}"));
    let mut text = [0u16; 64];
    let mut size = size_of_val(&text) as u32;
    let at = text.as_mut_ptr() as _;
    let done = unsafe {
        RegGetValueW(
            HKEY_CLASSES_ROOT,
            &key,
            w!("CustomActivator"),
            RRF_RT_REG_SZ,
            None,
            Some(at),
            Some(&mut size),
        )
    };
    // With an end in any case, by the promise of this function.
    (done == ERROR_SUCCESS).then(|| unsafe { CLSIDFromString(PCWSTR(text.as_ptr())) }.ok()).flatten()
}

/// By what Windows calls each program, in small letters.
type Named = HashMap<String, GUID>;

/// The list of all programs does not tell it, so this looks at the entries of the Start menu themselves. That takes up to a second,
/// so it is not done again for a while.
fn in_start_menu(program: &str) -> Option<GUID> {
    static KNOWN: Mutex<Option<(Instant, Named)>> = Mutex::new(None);
    // One from a package has no such entry.
    if program.contains('!') {
        return None;
    }
    let mut known = KNOWN.lock().unwrap_or_else(|e| e.into_inner());
    let program = program.to_lowercase();
    let find = |k: &Option<(Instant, Named)>| k.as_ref().and_then(|k| k.1.get(&program).copied());
    if find(&known).is_none() && known.as_ref().is_none_or(|k| k.0.elapsed() > LOOK_AGAIN) {
        let mut all = Named::new();
        for menu in ["APPDATA", "ProgramData"].into_iter().filter_map(std::env::var_os) {
            look_in(&PathBuf::from(menu).join(r"Microsoft\Windows\Start Menu\Programs"), 0, &mut all);
        }
        *known = Some((Instant::now(), all));
    }
    find(&known)
}

fn look_in(folder: &Path, deep: usize, all: &mut Named) {
    for e in std::fs::read_dir(folder).into_iter().flatten().flatten() {
        let path = e.path();
        if e.file_type().is_ok_and(|t| t.is_dir()) {
            if deep < DEEPEST {
                look_in(&path, deep + 1, all);
            }
        } else if path.extension().is_some_and(|x| x.eq_ignore_ascii_case("lnk"))
            && let Some((program, who)) = named_by(&path)
        {
            all.entry(program).or_insert(who);
        }
    }
}

fn named_by(link: &Path) -> Option<(String, GUID)> {
    unsafe {
        let item: IShellItem2 = SHCreateItemFromParsingName(&HSTRING::from(link), None).ok()?;
        let who = item.GetCLSID(&ACTIVATOR).ok()?;
        let id = item.GetString(&PROGRAM).ok()?;
        let program = id.to_string().ok().map(|i| i.to_lowercase());
        CoTaskMemFree(Some(id.0 as _));
        Some((program?, who))
    }
}

/// Press. `program` is what Windows calls it, `fields` what stands in the fields of the notification.
pub fn press(program: &str, way: &Way, fields: &[(String, String)]) -> Result<()> {
    match way {
        Way::Open(address) => {
            let to = Uri::CreateUri(&HSTRING::from(address))?;
            crate::wait::wait(Launcher::LaunchUriAsync(&to))?
                .then_some(())
                .ok_or_else(windows::core::Error::empty)
        }
        Way::Tell(what) => {
            let Some(who) = activator(program) else { return Err(windows::core::Error::empty()) };
            let kept: Vec<_> = fields.iter().map(|(k, v)| (HSTRING::from(k), HSTRING::from(v))).collect();
            let data: Vec<_> = kept
                .iter()
                .map(|(k, v)| NOTIFICATION_USER_INPUT_DATA {
                    Key: PCWSTR(k.as_ptr()),
                    Value: PCWSTR(v.as_ptr()),
                })
                .collect();
            unsafe {
                let to: INotificationActivationCallback = CoCreateInstance(&who, None, CLSCTX_LOCAL_SERVER)?;
                // As after a press in Windows, its window may come to the front.
                let _ = CoAllowSetForegroundWindow(&to, None);
                to.Activate(&HSTRING::from(program), &HSTRING::from(what), &data)
            }
        }
    }
}
