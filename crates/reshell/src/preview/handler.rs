//! Windows' preview handlers, the ones that Explorer's preview pane uses: for PDF, text, Word and whatever else the
//! programs on this computer have brought one for.
//!
//! Invariants:
//! - A handler only ever runs in a process of its own. Nothing of it is loaded into Reshell.
//! - Its window never becomes the active one, so the keyboard stays with the panel.
//! - Nobody hears of the window before the handler has put something into it. `DoPreview` can be back long before that: the
//!   one of PowerToys for texts only starts a program with a web page in it, which takes about a second.
//!
//! The way to find a handler and to hand it a file is adapted from PixelPerch, `src/preview_handler.rs` at commit
//! `c466f14bbb954a341b4c0eb3b2faa852ccf5e8ed` (MIT, see `LICENSE-PixelPerch` beside this file).
use crate::home;
use std::path::Path;
use std::sync::Once;
use windows::Win32::Foundation::*;
use windows::Win32::Graphics::Gdi::{GetStockObject, HBRUSH, WHITE_BRUSH};
use windows::Win32::System::Com::*;
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::System::Registry::*;
use windows::Win32::UI::Shell::PropertiesSystem::{IInitializeWithFile, IInitializeWithStream};
use windows::Win32::UI::Shell::*;
use windows::Win32::UI::WindowsAndMessaging::*;
use windows::core::*;

/// What Windows lists the handler of a kind of file under.
const LISTED: PCWSTR = w!("{8895b1c6-b41f-4c1c-a562-0d564250836f}");
/// Our window has another size.
const SIZED: u32 = WM_APP + 1;
/// How often to look whether the handler has put something into our window, in milliseconds. Windows does not tell us when
/// a window that exists already is moved into it.
const LOOK: u32 = 30;

/// The handler for files like this one. `None`: there is none, or it cannot run apart from us.
pub fn of(p: &Path) -> Option<GUID> {
    let ending = p.extension()?.to_string_lossy().into_owned();
    let mut buf = [0u16; 64];
    let mut n = buf.len() as u32;
    unsafe {
        let ending = HSTRING::from(format!(".{ending}"));
        let out = Some(PWSTR(buf.as_mut_ptr()));
        AssocQueryStringW(ASSOCF_INIT_DEFAULTTOSTAR, ASSOCSTR_SHELLEXTENSION, &ending, LISTED, out, &mut n)
            .ok()
            .ok()?;
        CLSIDFromString(PCWSTR(buf.as_ptr())).ok().filter(runs_apart)
    }
}

fn runs_apart(id: &GUID) -> bool {
    let key = format!("CLSID\\{{{id:?}}}");
    let has = |key: &str, name: PCWSTR, view: REG_ROUTINE_FLAGS| {
        let how = RRF_RT_REG_SZ | RRF_RT_REG_EXPAND_SZ | RRF_NOEXPAND | view;
        unsafe { RegGetValueW(HKEY_CLASSES_ROOT, &HSTRING::from(key), name, how, None, None, None) }.is_ok()
    };
    let server = format!("{key}\\LocalServer32");
    [RRF_SUBKEY_WOW6464KEY, RRF_SUBKEY_WOW6432KEY]
        .into_iter()
        .any(|v| has(&key, w!("AppID"), v) || has(&server, PCWSTR::null(), v))
}

/// A handler with a file in it, and the window that it draws in. That is not shown here, see `Show::place`.
pub struct Running {
    pub host: HWND,
    handler: IPreviewHandler,
}

impl Drop for Running {
    fn drop(&mut self) {
        unsafe {
            let _ = self.handler.Unload();
            let _ = DestroyWindow(self.host);
        }
    }
}

impl Running {
    /// Let the handler draw the file. Can take long, and has to be called on a thread that lives on with `go_on`.
    pub fn start(id: &GUID, p: &Path, size: (i32, i32)) -> Result<Running> {
        register();
        let ex = WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE | WS_EX_TOPMOST;
        unsafe {
            let handler: IPreviewHandler = CoCreateInstance(id, None, CLSCTX_LOCAL_SERVER)?;
            hand_over(&handler, p)?;
            let us = Some(GetModuleHandleW(None)?.into());
            let style = WS_POPUP | WS_CLIPCHILDREN;
            let name = HSTRING::from(home::own("Preview"));
            let (w, h) = size;
            let host = CreateWindowExW(ex, &name, w!("Reshell"), style, 0, 0, w, h, None, None, us, None)?;
            // From here on it is cleared up.
            let r = Running { host, handler };
            r.handler.SetWindow(host, &RECT { left: 0, top: 0, right: w, bottom: h })?;
            r.handler.DoPreview()?;
            Ok(r)
        }
    }

    /// Whether the handler has put something into our window. That is hidden so far, and so nothing in it counts as visible.
    fn filled(&self) -> bool {
        let shown = |h| unsafe { GetWindowLongW(h, GWL_STYLE) } as u32 & WS_VISIBLE.0 != 0;
        unsafe { GetWindow(self.host, GW_CHILD) }.is_ok_and(shown)
    }

    /// Until the thread is told to quit. Calls `filled` once, when there is something to be seen in our window.
    pub fn go_on(&self, filled: impl FnOnce()) {
        let mut filled = Some(filled);
        unsafe { SetTimer(Some(self.host), 1, LOOK, None) };
        let mut m = MSG::default();
        while unsafe { GetMessageW(&mut m, None, 0, 0) }.0 > 0 {
            if m.message == WM_TIMER && m.hwnd == self.host {
                if self.filled() {
                    let _ = unsafe { KillTimer(Some(self.host), 1) };
                    if let Some(f) = filled.take() {
                        f();
                    }
                }
                continue;
            }
            if m.message == SIZED {
                let mut r = RECT::default();
                let _ = unsafe { GetClientRect(self.host, &mut r) };
                let _ = unsafe { self.handler.SetRect(&r) };
                continue;
            }
            unsafe {
                let _ = TranslateMessage(&m);
                DispatchMessageW(&m);
            }
        }
    }
}

/// A stream is what Explorer prefers: then the handler, which has hardly any rights, does not open the file itself.
fn hand_over(handler: &IPreviewHandler, p: &Path) -> Result<()> {
    let p = HSTRING::from(p);
    unsafe {
        if let Ok(i) = handler.cast::<IInitializeWithStream>() {
            let how = (STGM_READ | STGM_SHARE_DENY_NONE).0;
            return i.Initialize(&SHCreateStreamOnFileEx(&p, how, 0, false, None)?, STGM_READ.0);
        }
        if let Ok(i) = handler.cast::<IInitializeWithItem>() {
            let item: IShellItem = SHCreateItemFromParsingName(&p, None)?;
            return i.Initialize(&item, STGM_READ.0);
        }
        handler.cast::<IInitializeWithFile>()?.Initialize(&p, STGM_READ.0)
    }
}

fn register() {
    static ONCE: Once = Once::new();
    ONCE.call_once(|| unsafe {
        let name = HSTRING::from(home::own("Preview"));
        let class = WNDCLASSW {
            lpfnWndProc: Some(host),
            hInstance: GetModuleHandleW(None).unwrap_or_default().into(),
            lpszClassName: PCWSTR(name.as_ptr()),
            hCursor: LoadCursorW(None, IDC_ARROW).unwrap_or_default(),
            hbrBackground: HBRUSH(GetStockObject(WHITE_BRUSH).0),
            ..Default::default()
        };
        RegisterClassW(&class);
    });
}

extern "system" fn host(h: HWND, m: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    match m {
        WM_MOUSEACTIVATE => return LRESULT(MA_NOACTIVATE as isize),
        // The handler is not called from in here: another program could be waiting for this answer.
        WM_SIZE => {
            let _ = unsafe { PostMessageW(Some(h), SIZED, WPARAM(0), LPARAM(0)) };
        }
        _ => {}
    }
    unsafe { DefWindowProcW(h, m, wp, lp) }
}

#[cfg(test)]
mod tests {
    use super::*;
    use windows::Win32::System::Threading::GetCurrentThreadId;

    #[test]
    fn a_handler_that_windows_does_not_know_is_not_used() {
        assert!(!runs_apart(&GUID::from_u128(0x1234)));
        assert_eq!(of(Path::new(r"C:\a.no such ending")), None);
        assert_eq!(of(Path::new(r"C:\a")), None);
    }

    /// Needs the handlers of this computer. Nothing is to be seen.
    #[test]
    #[ignore]
    fn windows_draws_a_file_in_another_process() {
        let p = std::env::temp_dir().join(format!("reshell-handler-{}.txt", std::process::id()));
        std::fs::write(&p, "A made-up text").unwrap();
        let _ = unsafe { CoInitializeEx(None, COINIT_APARTMENTTHREADED) };
        let r = Running::start(&of(&p).expect("a handler for texts"), &p, (400, 300)).unwrap();
        // The handler may take its time, and needs our answers for it.
        let begin = std::time::Instant::now();
        let me = unsafe { GetCurrentThreadId() };
        // Once the test is over, the thread may be gone.
        let quit = move || {
            let _ = unsafe { PostThreadMessageW(me, WM_QUIT, WPARAM(0), LPARAM(0)) };
        };
        std::thread::spawn(move || {
            std::thread::sleep(std::time::Duration::from_secs(10));
            quit()
        });
        let mut after = None;
        r.go_on(|| {
            after = Some(begin.elapsed());
            quit()
        });
        println!("after {:?}", after.expect("nothing came into the window"));
        let drawn = unsafe { GetWindow(r.host, GW_CHILD) }.unwrap();
        let mut process = 0;
        unsafe { GetWindowThreadProcessId(drawn, Some(&mut process)) };
        assert!(process != 0 && process != std::process::id());
        assert!(!unsafe { IsWindowVisible(r.host) }.as_bool(), "nobody has shown it yet");
        drop(r);
        std::fs::remove_file(p).expect("nobody holds the file any more");
    }
}
