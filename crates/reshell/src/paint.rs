//! Paints text, reads pictures, and measures text for the layout.
use crate::events::Image;
use crate::fonts::Lettering;
use reshell_skin::{Align, Measure, Text, Typeface};
use reshell_sources::Shrunk;
use smooth_compose::{Align as Side, Bitmap, Gfx, Painter, TextStyle};
use smooth_shapes::color::Color;
use smooth_shapes::{Rect, rect};
use std::collections::HashMap;
use std::path::Path;
use std::rc::Rc;
use windows::Win32::Foundation::GENERIC_READ;
use windows::Win32::Globalization::GetUserDefaultLocaleName;
use windows::Win32::Graphics::Imaging::*;
use windows::Win32::System::Com::{CLSCTX_INPROC_SERVER, CoCreateInstance};
use windows::Win32::System::SystemServices::LOCALE_NAME_MAX_LENGTH;
use windows::Win32::UI::Shell::SHCreateMemStream;
use windows::core::HSTRING;

/// What can paint, in the language of the person. That decides which typeface stands in for signs that the chosen one
/// does not have: the same sign looks different in Chinese, Japanese and Korean.
pub fn painter() -> windows::core::Result<Rc<Gfx>> {
    let gfx = Gfx::new()?;
    let tag = language();
    if !tag.is_empty() {
        gfx.shared.set_locale(&tag);
    }
    Ok(gfx)
}

/// A tag such as `ja-JP`, or nothing.
pub fn language() -> String {
    let mut name = [0u16; LOCALE_NAME_MAX_LENGTH as usize];
    let n = unsafe { GetUserDefaultLocaleName(&mut name) };
    String::from_utf16_lossy(&name[..(n.max(1) - 1) as usize])
}

/// The newest icon of each window, with its version.
pub type Pictures = HashMap<u64, (u32, Rc<Bitmap>)>;

/// Larger pictures are made smaller when they are read. No panel shows more.
pub const MOST_PIXELS: u32 = 1024;

/// Measures the text of one skin.
pub struct Fonts<'a>(pub &'a Gfx, pub &'a Lettering);

impl Measure for Fonts<'_> {
    fn line(&self, text: &str, size: f32, weight: u16) -> (f32, f32) {
        self.faced(text, size, weight, &Typeface::default())
    }
    fn faced(&self, text: &str, size: f32, weight: u16, face: &Typeface) -> (f32, f32) {
        self.1.measure(self.0, text, size, weight, face)
    }
}

/// The side that the lines of a text keep to.
pub fn side(a: Align) -> Side {
    match a {
        Align::At(x, _) if x < 0.25 => Side::Left,
        Align::At(x, _) if x > 0.75 => Side::Right,
        _ => Side::Center,
    }
}

/// What typing adds to a text: what is chosen behind the letters, and where the next one goes in front of them.
pub fn typing(p: &mut Painter, t: &Text, ink: Color, letters: impl FnOnce(&mut Painter)) {
    if let Some(r) = t.selected {
        p.fill(r, 2.0, ink.alpha(ink.a * 0.3));
    }
    letters(p);
    if let Some(r) = t.caret {
        p.fill(r, 0.0, ink);
    }
}

/// Plain text. Anything else about letters is in [`crate::fonts`].
pub fn text(p: &mut Painter, t: &Text, ink: Color) {
    let style = TextStyle { size: t.size, weight: t.weight, align: side(t.align), color: ink, wrap: false };
    typing(p, t, ink, |p| lines(p, t, style));
}

fn lines(p: &mut Painter, t: &Text, style: TextStyle) {
    for (line, r) in &t.lines {
        if t.caret.is_some() {
            // While typing the text may be longer than its field, and moves along inside it.
            let long = p.measure(line, t.size, t.weight).ceil() + 2.0;
            p.clip(Rect { h: p.area().h, y: 0.0, ..*r });
            p.text(line, rect(r.x - t.scroll, r.y, long.max(r.w), r.h), style);
            p.unclip();
        } else {
            p.text(line, *r, style);
        }
    }
}

/// The picture of a skin, whole and as large as it can be, with the corners on the picture and not on its box.
pub fn photo(p: &Painter, b: &Bitmap, radius: f32) {
    let a = p.area();
    let k = (a.w / b.w as f32).min(a.h / b.h as f32);
    p.image(b, a.center(b.w as f32 * k, b.h as f32 * k), radius, 1.0);
}

/// A .png or .jpg file. `None` when it cannot be read; the part stays empty then.
pub fn picture(file: &Path) -> Option<Rc<Bitmap>> {
    unsafe {
        let wic: IWICImagingFactory =
            CoCreateInstance(&CLSID_WICImagingFactory, None, CLSCTX_INPROC_SERVER).ok()?;
        let name = HSTRING::from(file);
        let from =
            wic.CreateDecoderFromFilename(&name, None, GENERIC_READ, WICDecodeMetadataCacheOnDemand).ok()?;
        let (w, h, px) = decoded(&wic, &from, MOST_PIXELS)?;
        Some(Bitmap::new(w, h, px))
    }
}

/// The same for a picture that is not in a file, with at most so many pixels in a row.
pub fn picture_in(bytes: &[u8], most: u32) -> Option<Image> {
    unsafe {
        let wic: IWICImagingFactory =
            CoCreateInstance(&CLSID_WICImagingFactory, None, CLSCTX_INPROC_SERVER).ok()?;
        let stream = SHCreateMemStream(Some(bytes))?;
        let from =
            wic.CreateDecoderFromStream(&stream, std::ptr::null(), WICDecodeMetadataCacheOnDemand).ok()?;
        decoded(&wic, &from, most).map(|(w, h, bgra)| Image { w, h, bgra })
    }
}

/// A copied picture, small enough for a list, with its real size.
pub fn copied(bytes: &[u8]) -> Option<Shrunk> {
    unsafe {
        let wic: IWICImagingFactory =
            CoCreateInstance(&CLSID_WICImagingFactory, None, CLSCTX_INPROC_SERVER).ok()?;
        let stream = SHCreateMemStream(Some(bytes))?;
        let from =
            wic.CreateDecoderFromStream(&stream, std::ptr::null(), WICDecodeMetadataCacheOnDemand).ok()?;
        let (mut wide, mut high) = (0, 0);
        from.GetFrame(0).ok()?.GetSize(&mut wide, &mut high).ok()?;
        let (w, h, bgra) = decoded(&wic, &from, COPIED_PIXELS)?;
        Some(Shrunk { wide, high, w, h, bgra })
    }
}

/// For a copied picture. 25 of them take about 12 MB.
const COPIED_PIXELS: u32 = 400;

/// Pixels of a picture before it is made smaller. A small file can stand for one that takes minutes.
const MOST_IN_ALL: u64 = 64 << 20;

fn decoded(wic: &IWICImagingFactory, from: &IWICBitmapDecoder, room: u32) -> Option<(u32, u32, Vec<u8>)> {
    unsafe {
        let frame = from.GetFrame(0).ok()?;
        let (mut w, mut h) = (0, 0);
        frame.GetSize(&mut w, &mut h).ok()?;
        if w as u64 * h as u64 > MOST_IN_ALL {
            return None;
        }
        let most = w.max(h).max(1);
        let small = |v: u32| (v as u64 * room as u64 / most as u64).max(1) as u32;
        let (w, h) = if most > room { (small(w), small(h)) } else { (w, h) };
        let scaler = wic.CreateBitmapScaler().ok()?;
        scaler.Initialize(&frame, w, h, WICBitmapInterpolationModeFant).ok()?;
        let made = wic.CreateFormatConverter().ok()?;
        let format = &GUID_WICPixelFormat32bppPBGRA;
        made.Initialize(&scaler, format, WICBitmapDitherTypeNone, None, 0.0, WICBitmapPaletteTypeCustom)
            .ok()?;
        let mut px = vec![0u8; w as usize * h as usize * 4];
        made.CopyPixels(std::ptr::null(), w * 4, &mut px).ok()?;
        Some((w, h, px))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use windows::Win32::System::Com::{COINIT_APARTMENTTHREADED, CoInitializeEx};

    #[test]
    fn a_copied_picture_gets_small_and_its_real_size_is_known() {
        let _ = unsafe { CoInitializeEx(None, COINIT_APARTMENTTHREADED) };
        // A bitmap of 1000 by 500 white points, as Windows copies one.
        let (w, h) = (1000u32, 500u32);
        let long = 54 + w * h * 4;
        let mut bmp = b"BM".to_vec();
        for n in [long, 0, 54, 40, w, h, 1 | 32 << 16, 0, w * h * 4, 0, 0, 0, 0] {
            bmp.extend(n.to_le_bytes());
        }
        bmp.resize(long as usize, 255);
        let s = copied(&bmp).unwrap();
        assert_eq!((s.wide, s.high, s.w, s.h), (1000, 500, 400, 200));
        assert_eq!(s.bgra.len(), 400 * 200 * 4);
        assert!(copied(b"no picture").is_none());
    }
}
