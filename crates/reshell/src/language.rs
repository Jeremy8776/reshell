//! The language of the keyboard, in the program that is in use: each has its own. Read only while a skin shows it.
use crate::app::{App, LANGUAGE};
use crate::apps::hwnd;
use reshell_skin::Language;
use windows::Win32::Foundation::{HWND, LPARAM, WPARAM};
use windows::Win32::Globalization::*;
use windows::Win32::UI::Input::KeyboardAndMouse::*;
use windows::Win32::UI::WindowsAndMessaging::*;

// shortcut: looks twice a second instead of waiting for news, because only the program itself hears of every change.
// Upgrade when Windows has news for others.
const LOOK_MS: u32 = 500;

/// The window that gets the letters, and the layout it types with.
fn in_use() -> Option<(HWND, HKL)> {
    unsafe {
        let front = GetForegroundWindow();
        let mut process = 0;
        let thread = GetWindowThreadProcessId(front, Some(&mut process));
        // While someone types in a panel of ours, the program before it is still what counts.
        if thread == 0 || process == std::process::id() {
            return None;
        }
        let mut info = GUITHREADINFO { cbSize: size_of::<GUITHREADINFO>() as u32, ..Default::default() };
        let typed = GetGUIThreadInfo(thread, &mut info).is_ok() && !info.hwndFocus.is_invalid();
        let window = if typed { info.hwndFocus } else { front };
        // The part that is typed in can belong to another thread than the window.
        let layout = GetKeyboardLayout(GetWindowThreadProcessId(window, None));
        (!layout.is_invalid()).then_some((window, layout))
    }
}

/// The lower half of a layout is its language.
fn language(layout: HKL) -> Option<Language> {
    let id = layout.0 as usize as u32 & 0xffff;
    let text = |what| {
        let mut b = [0u16; 128];
        let n = unsafe { GetLocaleInfoW(id, what, Some(&mut b)) };
        // With the zero at the end.
        (n > 1).then(|| String::from_utf16_lossy(&b[..n as usize - 1]))
    };
    Some(Language {
        short: text(LOCALE_SISO639LANGNAME)?.to_uppercase(),
        name: text(LOCALE_SLOCALIZEDDISPLAYNAME)?,
    })
}

fn layouts() -> Vec<HKL> {
    unsafe {
        let mut all = vec![HKL::default(); GetKeyboardLayoutList(None).max(0) as usize];
        let n = GetKeyboardLayoutList(Some(&mut all)).max(0) as usize;
        all.truncate(n);
        all
    }
}

fn after(all: &[HKL], now: HKL) -> Option<HKL> {
    let i = all.iter().position(|l| *l == now)?;
    Some(all[(i + 1) % all.len()]).filter(|l| *l != now)
}

impl App {
    /// Begin or stop looking.
    pub fn follow_language(&mut self, wanted: bool) {
        if wanted {
            self.look_at_language();
            self.timer(LANGUAGE, LOOK_MS);
        } else {
            self.stop(LANGUAGE);
        }
    }

    pub fn look_at_language(&mut self) {
        let Some((_, layout)) = in_use() else { return };
        let now = language(layout);
        if now != self.data.language {
            self.data.language = now;
            self.look_again(|n| n.language);
        }
    }

    /// Ask the program in use to take the next one. It is the one that decides: a program that runs as administrator
    /// does not hear us.
    pub fn next_language(&mut self) {
        let before = self.desk.typing.before.map(hwnd);
        let used = in_use().or_else(|| {
            let thread = unsafe { GetWindowThreadProcessId(before?, None) };
            Some((before?, unsafe { GetKeyboardLayout(thread) }))
        });
        if let Some((window, now)) = used
            && let Some(next) = after(&layouts(), now)
        {
            let next = LPARAM(next.0 as isize);
            let _ = unsafe { PostMessageW(Some(window), WM_INPUTLANGCHANGEREQUEST, WPARAM(0), next) };
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_layout_has_a_language() {
        let of = |id: usize| language(HKL(id as _)).unwrap();
        assert_eq!((of(0x0809_0809).short, of(0x0407_0407).short), ("EN".into(), "DE".into()));
        // A Dvorak keyboard for English is English.
        assert_eq!(of(0xf002_0409).short, "EN");
        assert!(!of(0x0809_0809).name.is_empty());
    }

    #[test]
    fn the_next_one_goes_round() {
        let [a, b, c] = [1, 2, 3].map(|n: usize| HKL(n as _));
        assert_eq!((after(&[a, b, c], a), after(&[a, b, c], c)), (Some(b), Some(a)));
        assert_eq!((after(&[a], a), after(&[a, b], c)), (None, None));
    }
}
