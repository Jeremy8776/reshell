//! Show the desktop: all windows go down, and come back the next time, as with the button at the end of Windows'
//! taskbar. It is Explorer that does it.
use windows::Win32::System::Com::*;
use windows::Win32::UI::Shell::{IShellDispatch4, Shell};
use windows::core::Result;

/// On a thread of its own, because Explorer may hang.
pub fn toggle() {
    let _ = std::thread::Builder::new().name("desktop".into()).spawn(|| unsafe {
        let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED | COINIT_DISABLE_OLE1DDE);
        let shell: Result<IShellDispatch4> = CoCreateInstance(&Shell, None, CLSCTX_INPROC_SERVER);
        // Without Explorer there is no desktop to show.
        let _ = shell.and_then(|s| s.ToggleDesktop());
    });
}
