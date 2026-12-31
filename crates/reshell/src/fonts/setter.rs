//! Sets the text that the painter of the vendored crate cannot: in a font of the skin, slanted, spaced, or with both
//! sides even. Everything else about it is as there, so the two kinds of text stand well beside each other: the same
//! figures of equal width, the same middle, the same three dots where something does not fit.
//!
//! It paints into memory, because that painter keeps what it paints on to itself. The pixels are then laid one to one.
use super::own::{self, Own};
use super::soft::Mask;
use reshell_skin::{Align, Text, Typeface};
use smooth_compose::Align as Side;
use smooth_shapes::color::Color;
use smooth_shapes::{Rect, rect};
use std::cell::{OnceCell, RefCell};
use std::collections::{BTreeSet, HashMap};
use std::rc::Rc;
use windows::Win32::Graphics::Direct2D::Common::*;
use windows::Win32::Graphics::Direct2D::*;
use windows::Win32::Graphics::DirectWrite::*;
use windows::Win32::Graphics::Dxgi::Common::DXGI_FORMAT_B8G8R8A8_UNORM;
use windows::Win32::Graphics::Imaging::*;
use windows::Win32::System::Com::{CLSCTX_INPROC_SERVER, CoCreateInstance};
use windows::core::*;
use windows_numerics::{Matrix3x2, Vector2};

/// A letter in these is never cut off: no picture of a text gets larger than this many pixels.
const MOST_PIXELS: u64 = 32 << 20;

type Font = (Option<Rc<str>>, bool, u32, u16);

/// How large a line is. `left` and `right`: how far slanted letters stick out at its ends, which is in `w` too.
#[derive(Clone, Copy, Default)]
pub struct Line {
    pub w: f32,
    pub h: f32,
    left: f32,
    right: f32,
}

pub struct Setter {
    pub factory: IDWriteFactory5,
    installed: Option<IDWriteFontCollection>,
    /// Needs COM, which only a thread that paints has.
    wic: OnceCell<IWICImagingFactory>,
    /// Figures of equal width.
    tabular: IDWriteTypography,
    /// The language of the person, which decides about signs that the font does not have.
    locale: HSTRING,
    formats: RefCell<HashMap<(Font, Side), IDWriteTextFormat>>,
    lines: RefCell<HashMap<(String, Font, u32), Line>>,
    /// Texts that did not fit, once somebody asked for them.
    cut: RefCell<Option<BTreeSet<String>>>,
}

/// What a text is set with.
pub struct With<'a> {
    pub own: &'a Own,
    /// The font of text that names none. Empty: that of Windows.
    pub base: &'a str,
}

/// Where a text is painted, in pixels of the skin.
#[derive(Clone, Copy)]
pub struct Sheet {
    pub size: (f32, f32),
    /// Room on every side for what sticks out.
    pub margin: f32,
    /// Physical pixels for each of the skin.
    pub scale: f32,
}

impl Setter {
    pub fn new() -> Result<Setter> {
        unsafe {
            let factory: IDWriteFactory5 = DWriteCreateFactory(DWRITE_FACTORY_TYPE_SHARED)?;
            let mut installed = None;
            factory.cast::<IDWriteFactory>()?.GetSystemFontCollection(&mut installed, false)?;
            let tabular = factory.CreateTypography()?;
            let figures =
                DWRITE_FONT_FEATURE { nameTag: DWRITE_FONT_FEATURE_TAG_TABULAR_FIGURES, parameter: 1 };
            tabular.AddFontFeature(figures)?;
            Ok(Setter {
                installed,
                wic: OnceCell::new(),
                tabular,
                locale: crate::paint::language().into(),
                formats: Default::default(),
                lines: Default::default(),
                cut: Default::default(),
                factory,
            })
        }
    }

    /// The fonts are others now.
    pub fn forget(&self) {
        self.formats.borrow_mut().clear();
        self.lines.borrow_mut().clear();
    }

    pub fn installed(&self, family: &str) -> bool {
        self.installed.as_ref().is_some_and(|c| own::has(c, family))
    }

    /// Texts that had to be cut since the last call. Nothing is collected before the first one.
    pub fn cut(&self) -> Vec<String> {
        self.cut.replace(Some(Default::default())).into_iter().flatten().collect()
    }

    fn format(&self, font: &Font, side: Side, with: &With) -> Result<IDWriteTextFormat> {
        let key = (font.clone(), side);
        if let Some(f) = self.formats.borrow().get(&key) {
            return Ok(f.clone());
        }
        let (family, italic, size, weight) = font;
        let size = *size as f32 / 100.0;
        let name = family.as_deref().unwrap_or(with.base);
        let (from, name) = match with.own.with(name).filter(|_| !name.is_empty()) {
            Some(own) => (Some(own), name),
            None if !name.is_empty() && self.installed(name) => (None, name),
            _ if size >= 18.0 => (None, "Segoe UI Variable Display"),
            _ => (None, "Segoe UI Variable Text"),
        };
        let style = if *italic { DWRITE_FONT_STYLE_ITALIC } else { DWRITE_FONT_STYLE_NORMAL };
        unsafe {
            let f = self.factory.cast::<IDWriteFactory>()?.CreateTextFormat(
                &HSTRING::from(name),
                from,
                DWRITE_FONT_WEIGHT(i32::from(*weight)),
                style,
                DWRITE_FONT_STRETCH_NORMAL,
                size,
                &self.locale,
            )?;
            f.SetTextAlignment(match side {
                Side::Left => DWRITE_TEXT_ALIGNMENT_LEADING,
                Side::Center => DWRITE_TEXT_ALIGNMENT_CENTER,
                Side::Right => DWRITE_TEXT_ALIGNMENT_TRAILING,
            })?;
            f.SetParagraphAlignment(DWRITE_PARAGRAPH_ALIGNMENT_CENTER)?;
            f.SetWordWrapping(DWRITE_WORD_WRAPPING_NO_WRAP)?;
            let dots = self.factory.CreateEllipsisTrimmingSign(&f)?;
            let how =
                DWRITE_TRIMMING { granularity: DWRITE_TRIMMING_GRANULARITY_CHARACTER, ..Default::default() };
            f.SetTrimming(&how, &dots)?;
            self.formats.borrow_mut().insert(key, f.clone());
            Ok(f)
        }
    }

    /// `spread`: how much wider each space is.
    fn layout(
        &self,
        text: &str,
        format: &IDWriteTextFormat,
        spacing: f32,
        spread: f32,
        room: (f32, f32),
    ) -> Result<IDWriteTextLayout> {
        let utf: Vec<u16> = text.encode_utf16().collect();
        unsafe {
            let l = self.factory.CreateTextLayout(&utf, format, room.0, room.1)?;
            l.SetTypography(&self.tabular, DWRITE_TEXT_RANGE { startPosition: 0, length: u32::MAX })?;
            // After each letter but the last.
            let last = text.chars().next_back().map_or(0, char::len_utf16);
            let l1: IDWriteTextLayout1 = l.cast()?;
            if spacing != 0.0 && utf.len() > last {
                let all = DWRITE_TEXT_RANGE { startPosition: 0, length: (utf.len() - last) as u32 };
                l1.SetCharacterSpacing(0.0, spacing, 0.0, all)?;
            }
            if spread > 0.0 {
                for (i, _) in utf.iter().enumerate().filter(|c| *c.1 == u16::from(b' ')) {
                    let one = DWRITE_TEXT_RANGE { startPosition: i as u32, length: 1 };
                    l1.SetCharacterSpacing(0.0, spacing + spread, 0.0, one)?;
                }
            }
            Ok(l)
        }
    }

    pub fn measure(&self, text: &str, size: f32, weight: u16, face: &Typeface, with: &With) -> Line {
        let font: Font = (face.font.clone(), face.italic, (size * 100.0) as u32, weight);
        let key = (text.to_string(), font, face.spacing.to_bits());
        if let Some(l) = self.lines.borrow().get(&key) {
            return *l;
        }
        let made = || -> Result<Line> {
            let l =
                self.layout(text, &self.format(&key.1, Side::Left, with)?, face.spacing, 0.0, (1e5, 1e5))?;
            let mut m = DWRITE_TEXT_METRICS::default();
            unsafe {
                l.GetMetrics(&mut m)?;
                let w = m.widthIncludingTrailingWhitespace;
                let (mut left, mut right) = (0.0, 0.0);
                if face.italic && w > 0.0 {
                    l.SetMaxWidth(w)?;
                    let out = l.GetOverhangMetrics()?;
                    // Letters of another font could say anything here.
                    [left, right] = [out.left, out.right].map(|v| v.clamp(0.0, size).ceil());
                }
                Ok(Line { w: w + left + right, h: m.height, left, right })
            }
        };
        let Ok(line) = made() else { return Line::default() };
        let mut lines = self.lines.borrow_mut();
        if lines.len() > 2000 {
            lines.clear();
        }
        lines.insert(key, line);
        line
    }

    /// The letters of this text and nothing else, as premultiplied BGRA with its size in pixels. `None`: nothing to see.
    pub fn letters(
        &self,
        gfx: &smooth_compose::Gfx,
        t: &Text,
        ink: Color,
        on: Sheet,
        with: &With,
    ) -> Result<Option<(u32, u32, Vec<u8>)>> {
        let (k, m) = (on.scale, on.margin);
        let px = |v: f32| ((v + 2.0 * m) * k).ceil().max(1.0) as u32;
        let (w, h) = (px(on.size.0), px(on.size.1));
        if u64::from(w) * u64::from(h) > MOST_PIXELS || t.lines.is_empty() {
            return Ok(None);
        }
        let format = D2D1_PIXEL_FORMAT {
            format: DXGI_FORMAT_B8G8R8A8_UNORM,
            alphaMode: D2D1_ALPHA_MODE_PREMULTIPLIED,
        };
        let how = D2D1_RENDER_TARGET_PROPERTIES {
            r#type: D2D1_RENDER_TARGET_TYPE_SOFTWARE,
            pixelFormat: format,
            dpiX: 96.0,
            dpiY: 96.0,
            ..Default::default()
        };
        unsafe {
            let wic = match self.wic.get() {
                Some(w) => w.clone(),
                None => CoCreateInstance(&CLSID_WICImagingFactory, None, CLSCTX_INPROC_SERVER)?,
            };
            let wic = self.wic.get_or_init(|| wic);
            let sheet = wic.CreateBitmap(w, h, &GUID_WICPixelFormat32bppPBGRA, WICBitmapCacheOnLoad)?;
            let to = gfx.factory.cast::<ID2D1Factory>()?.CreateWicBitmapRenderTarget(&sheet, &how)?;
            to.SetTextAntialiasMode(D2D1_TEXT_ANTIALIAS_MODE_GRAYSCALE);
            to.BeginDraw();
            to.Clear(None);
            to.SetTransform(&Matrix3x2 { M11: k, M12: 0.0, M21: 0.0, M22: k, M31: m * k, M32: m * k });
            let brush =
                to.CreateSolidColorBrush(&D2D1_COLOR_F { r: ink.r, g: ink.g, b: ink.b, a: ink.a }, None)?;
            let done = self.lines(t, &to, &brush, on.size, with);
            to.EndDraw(None, None)?;
            done?;
            let mut out = vec![0; w as usize * h as usize * 4];
            sheet.CopyPixels(std::ptr::null(), w * 4, &mut out)?;
            Ok(Some((w, h, out)))
        }
    }

    unsafe fn lines(
        &self,
        t: &Text,
        to: &ID2D1RenderTarget,
        brush: &ID2D1SolidColorBrush,
        size: (f32, f32),
        with: &With,
    ) -> Result<()> {
        let side = match t.align {
            // Lines that end at both sides begin at the left, and so does the last one.
            Align::Fill => Side::Left,
            _ => crate::paint::side(t.align),
        };
        let font: Font = (t.face.font.clone(), t.face.italic, (t.size * 100.0) as u32, t.weight);
        let format = self.format(&font, side, with)?;
        for (i, (text, r)) in t.lines.iter().enumerate() {
            let line = self.measure(text, t.size, t.weight, &t.face, with);
            let mut r = *r;
            let typed = t.caret.is_some();
            if typed {
                let seen = Rect { h: size.1, y: 0.0, ..r };
                let seen =
                    D2D_RECT_F { left: seen.x, top: seen.y, right: seen.right(), bottom: seen.bottom() };
                unsafe { to.PushAxisAlignedClip(&seen, D2D1_ANTIALIAS_MODE_PER_PRIMITIVE) };
                // While typing the text may be longer than its field, and moves along inside it.
                r = rect(r.x - t.scroll, r.y, (line.w.ceil() + 2.0).max(r.w), r.h);
            }
            let spread = t.spread.get(i).copied().unwrap_or(0.0);
            if spread == 0.0
                && line.w > r.w + 0.5
                && r.w > 0.0
                && let Some(cut) = self.cut.borrow_mut().as_mut()
            {
                cut.insert(text.clone());
            }
            // One that has been spread fills its place to the last bit, which must not count as too much.
            let more = if spread > 0.0 { 2.0 } else { 0.0 };
            let room = ((r.w - line.left - line.right + more).max(0.0), r.h);
            let l = self.layout(text, &format, t.face.spacing, spread, room)?;
            unsafe {
                let at = Vector2 { X: r.x + line.left, Y: r.y };
                to.DrawTextLayout(at, &l, brush, D2D1_DRAW_TEXT_OPTIONS_ENABLE_COLOR_FONT);
                if typed {
                    to.PopAxisAlignedClip();
                }
            }
        }
        Ok(())
    }

    /// Where the letters are, whatever colours they have.
    pub fn mask(&self, gfx: &smooth_compose::Gfx, t: &Text, on: Sheet, with: &With) -> Result<Option<Mask>> {
        let cut = self.cut.take();
        let made = self.letters(gfx, t, Color::WHITE, on, with);
        // Said about the letters themselves, if at all.
        *self.cut.borrow_mut() = cut;
        Ok(made?.map(|(w, h, px)| Mask {
            w: w as usize,
            h: h as usize,
            px: px.as_chunks::<4>().0.iter().map(|p| p[3]).collect(),
        }))
    }
}
