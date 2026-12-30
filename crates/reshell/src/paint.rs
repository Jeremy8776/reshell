//! Paints text, reads pictures, and measures text for the layout.
use crate::events::Image;
use reshell_skin::{Align, Measure, Text};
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
    let mut name = [0u16; LOCALE_NAME_MAX_LENGTH as usize];
    let n = unsafe { GetUserDefaultLocaleName(&mut name) };
    if n > 1 {
        gfx.shared.set_locale(&String::from_utf16_lossy(&name[..n as usize - 1]));
    }
    Ok(gfx)
}

/// The newest icon of each window, with its version.
pub type Pictures = HashMap<u64, (u32, Rc<Bitmap>)>;

/// Larger pictures are made smaller when they are read. No panel shows more.
pub const MOST_PIXELS: u32 = 1024;

pub struct Fonts<'a>(pub &'a Gfx);

impl Measure for Fonts<'_> {
    fn line(&self, text: &str, size: f32, weight: u16) -> (f32, f32) {
        self.0.shared.measure(text, size, weight, None)
    }
}

pub fn text(p: &mut Painter, t: &Text, ink: Color) {
    let align = match t.align {
        Align::At(x, _) if x < 0.25 => Side::Left,
        Align::At(x, _) if x > 0.75 => Side::Right,
        _ => Side::Center,
    };
    let style = TextStyle { size: t.size, weight: t.weight, align, color: ink, wrap: false };
    if let Some(r) = t.selected {
        p.fill(r, 2.0, ink.alpha(ink.a * 0.3));
    }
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
    if let Some(r) = t.caret {
        p.fill(r, 0.0, ink);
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

/// Of a picture that somebody else made.
const MOST_IN_ALL: u64 = 64 << 20;

/// The same for a picture that is not in a file, with at most so many pixels in a row.
pub fn picture_in(bytes: &[u8], most: u32) -> Option<Image> {
    unsafe {
        let wic: IWICImagingFactory =
            CoCreateInstance(&CLSID_WICImagingFactory, None, CLSCTX_INPROC_SERVER).ok()?;
        let stream = SHCreateMemStream(Some(bytes))?;
        let from =
            wic.CreateDecoderFromStream(&stream, std::ptr::null(), WICDecodeMetadataCacheOnDemand).ok()?;
        // A small file can stand for a picture that takes minutes.
        let (mut w, mut h) = (0, 0);
        from.GetFrame(0).ok()?.GetSize(&mut w, &mut h).ok()?;
        if w as u64 * h as u64 > MOST_IN_ALL {
            return None;
        }
        decoded(&wic, &from, most).map(|(w, h, bgra)| Image { w, h, bgra })
    }
}

fn decoded(wic: &IWICImagingFactory, from: &IWICBitmapDecoder, room: u32) -> Option<(u32, u32, Vec<u8>)> {
    unsafe {
        let frame = from.GetFrame(0).ok()?;
        let (mut w, mut h) = (0, 0);
        frame.GetSize(&mut w, &mut h).ok()?;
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
