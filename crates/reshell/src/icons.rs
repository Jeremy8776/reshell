//! Reads the icons of windows, programs and files on a thread of its own, because a program that hangs answers late or never.
use crate::apps::hwnd;
use crate::events::{Event, Image, post};
use crate::explorer::entry::{self, FILES};
use crate::file_icons::{self, Whose};
use crate::owners;
use std::sync::mpsc::{Sender, channel};
use windows::Win32::Foundation::*;
use windows::Win32::Graphics::Gdi::*;
use windows::Win32::Storage::EnhancedStorage::PKEY_AppUserModel_ID;
use windows::Win32::System::Com::*;
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::System::Threading::*;
use windows::Win32::UI::Shell::PropertiesSystem::*;
use windows::Win32::UI::Shell::*;
use windows::Win32::UI::WindowsAndMessaging::*;
use windows::core::*;

/// Large enough for 24 at 200% scaling and 32 at 150%. Not one more: from 49 on, Windows loads each icon with 256 pixels
/// and never lets go of it, which is 61 MB instead of 9 for 274 programs (measured, see `docs/DECISIONS.md`).
pub const PIXELS: i32 = 48;
/// The number of the icon of a package of skins in reshell.exe. `build.rs` puts it there.
pub const PACKAGE: u16 = 3;

enum Of {
    Window(isize),
    /// Its number, and what Windows calls it.
    Program(u64, String),
    /// With the number of the picture.
    File(u64, Whose),
}

pub struct Icons(Sender<Of>);

impl Icons {
    pub fn start() -> std::io::Result<Icons> {
        let (tx, rx) = channel::<Of>();
        std::thread::Builder::new().name("icons".into()).spawn(move || {
            let _ = unsafe { CoInitializeEx(None, COINIT_APARTMENTTHREADED | COINIT_DISABLE_OLE1DDE) };
            let mut waiting = vec![];
            loop {
                // The latest first: that is what the person looks at now.
                waiting.extend(rx.try_iter());
                let Some(one) = waiting.pop().or_else(|| rx.recv().ok()) else { break };
                let (of, image) = match one {
                    Of::Window(w) => {
                        post(Event::Owner { window: w, owner: owners::read(w) });
                        (w as u64, read(hwnd(w)))
                    }
                    Of::Program(number, id) => (number, installed(&id)),
                    Of::File(number, whose) => (number, file_icons::read(&whose)),
                };
                post(Event::Picture { of, image });
            }
        })?;
        Ok(Icons(tx))
    }
    /// The answer comes as an event.
    pub fn ask(&self, window: isize) {
        let _ = self.0.send(Of::Window(window));
    }
    pub fn program(&self, number: u64, id: &str) {
        let _ = self.0.send(Of::Program(number, id.into()));
    }
    pub fn file(&self, number: u64, whose: Whose) {
        let _ = self.0.send(Of::File(number, whose));
    }
}

/// Store apps have their picture in the package. Others are asked for the icon of the window, which
/// can differ from the one of the program. The program's own icon comes last.
fn read(h: HWND) -> Option<Image> {
    packaged(h).or_else(|| of_window(h)).or_else(|| of_program(h))
}

fn packaged(h: HWND) -> Option<Image> {
    unsafe {
        let store: IPropertyStore = SHGetPropertyStoreForWindow(h).ok()?;
        let id = store.GetValue(&PKEY_AppUserModel_ID).ok()?.to_string();
        if id == FILES {
            return entry::image();
        }
        // Only names of packaged apps have this mark.
        if !id.contains('!') {
            return None;
        }
        installed(&id)
    }
}

/// The picture of something in the list of all programs, or of the file of one that is not.
pub fn installed(id: &str) -> Option<Image> {
    if id == FILES {
        return entry::image();
    }
    let name = HSTRING::from(id);
    let item = unsafe {
        match owners::is_file(id) {
            true => SHCreateItemFromParsingName(&name, None),
            false => SHCreateItemInKnownFolder(&FOLDERID_AppsFolder, KF_FLAG_DEFAULT, &name),
        }
    };
    picture(&item.ok()?)
}

pub fn picture(item: &IShellItemImageFactory) -> Option<Image> {
    ask(item, SIZE { cx: PIXELS, cy: PIXELS }, SIIGBF_ICONONLY)
}

pub fn ask(item: &IShellItemImageFactory, size: SIZE, how: SIIGBF) -> Option<Image> {
    unsafe {
        let b = item.GetImage(size, how).ok()?;
        let out = pixels(b).map(|(w, h, bgra)| Image { w, h, bgra });
        let _ = DeleteObject(b.into());
        out
    }
}

fn of_window(h: HWND) -> Option<Image> {
    unsafe {
        let ask = |kind: u32| {
            let mut out = 0usize;
            let flags = SMTO_ABORTIFHUNG | SMTO_BLOCK;
            SendMessageTimeoutW(h, WM_GETICON, WPARAM(kind as usize), LPARAM(0), flags, 200, Some(&mut out));
            out
        };
        // These handles belong to the other program and must not be destroyed.
        let found = [
            ask(ICON_BIG),
            GetClassLongPtrW(h, GCLP_HICON),
            ask(ICON_SMALL2),
            GetClassLongPtrW(h, GCLP_HICONSM),
        ];
        found.into_iter().filter(|i| *i != 0).find_map(|i| from_icon(HICON(i as _)))
    }
}

fn of_program(h: HWND) -> Option<Image> {
    unsafe {
        let mut process = 0;
        GetWindowThreadProcessId(h, Some(&mut process));
        let p = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, process).ok()?;
        let mut buf = [0u16; 1024];
        let mut n = buf.len() as u32;
        let named = QueryFullProcessImageNameW(p, PROCESS_NAME_WIN32, PWSTR(buf.as_mut_ptr()), &mut n);
        let _ = CloseHandle(p);
        named.ok()?;
        let path = HSTRING::from_wide(&buf[..n as usize]);
        picture(&SHCreateItemFromParsingName(&path, None).ok()?)
    }
}

/// An icon of our own as a picture.
pub fn ours(number: u16, side: i32) -> Option<Image> {
    let icon = load_ours(number, side).ok()?;
    let image = from_icon(icon);
    let _ = unsafe { DestroyIcon(icon) };
    image
}

/// An icon of our own in this size. Not a shared one: of those Windows gives whichever size was loaded first.
pub fn load_ours(number: u16, side: i32) -> Result<HICON> {
    unsafe {
        let us = GetModuleHandleW(None)?;
        let name = PCWSTR(number as usize as _);
        let icon = LoadImageW(Some(us.into()), name, IMAGE_ICON, side, side, LR_DEFAULTCOLOR)?;
        Ok(HICON(icon.0))
    }
}

pub fn from_icon(icon: HICON) -> Option<Image> {
    unsafe {
        let mut i = ICONINFO::default();
        GetIconInfo(icon, &mut i).ok()?;
        let color = pixels(i.hbmColor);
        let mask = pixels(i.hbmMask);
        let _ = DeleteObject(i.hbmColor.into());
        let _ = DeleteObject(i.hbmMask.into());
        let (w, h, mut px) = color?;
        clean(&mut px, mask.map(|m| m.2).as_deref());
        Some(Image { w, h, bgra: px })
    }
}

/// Icons store plain colours; premultiply them. Very old ones have no opacity, only a mask in which
/// white means see-through.
fn clean(px: &mut [u8], mask: Option<&[u8]>) {
    if px.as_chunks::<4>().0.iter().all(|p| p[3] == 0) {
        for (i, p) in px.as_chunks_mut::<4>().0.iter_mut().enumerate() {
            p[3] = if mask.and_then(|m| m.get(i * 4)).is_some_and(|m| *m != 0) { 0 } else { 255 };
        }
    }
    for p in px.as_chunks_mut::<4>().0 {
        let a = p[3] as u16;
        for c in &mut p[..3] {
            *c = ((*c as u16 * a + 127) / 255) as u8;
        }
    }
}

/// Width, height and rows from top to bottom, four bytes to a pixel.
fn pixels(b: HBITMAP) -> Option<(u32, u32, Vec<u8>)> {
    if b.is_invalid() {
        return None;
    }
    unsafe {
        let mut m = BITMAP::default();
        if GetObjectW(b.into(), size_of::<BITMAP>() as i32, Some(&raw mut m as _)) == 0 {
            return None;
        }
        let (w, h) = (m.bmWidth, m.bmHeight.abs());
        if !(1..=1024).contains(&w) || !(1..=1024).contains(&h) {
            return None;
        }
        let head = BITMAPINFOHEADER {
            biSize: size_of::<BITMAPINFOHEADER>() as u32,
            biWidth: w,
            biHeight: -h,
            biPlanes: 1,
            biBitCount: 32,
            ..Default::default()
        };
        let mut info = BITMAPINFO { bmiHeader: head, ..Default::default() };
        let mut out = vec![0u8; (w * h * 4) as usize];
        let dc = GetDC(None);
        let rows = GetDIBits(dc, b, 0, h as u32, Some(out.as_mut_ptr() as _), &mut info, DIB_RGB_COLORS);
        ReleaseDC(None, dc);
        (rows == h).then_some((w as u32, h as u32, out))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn colours_are_premultiplied() {
        let mut p = [200, 100, 50, 128, 9, 9, 9, 0];
        clean(&mut p, None);
        assert_eq!(p, [100, 50, 25, 128, 0, 0, 0, 0]);
    }

    #[test]
    fn old_icons_use_their_mask() {
        let mut p = [200, 100, 50, 0, 1, 2, 3, 0];
        clean(&mut p, Some(&[0, 0, 0, 0, 255, 255, 255, 0]));
        assert_eq!(p, [200, 100, 50, 255, 0, 0, 0, 0]);
    }
}
