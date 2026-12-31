//! Paints drawings (`.svg`) with Direct2D, at the very size that they have on the screen.
//!
//! `reshell_skin::svg` has read the file and written it anew, so Windows sees only shapes that are known to be harmless. They are
//! painted by the processor into memory, and not on the graphics card: they are small and hardly ever painted, and so a drawing
//! that upsets a driver cannot take the panels with it.
use reshell_skin::Color;
use smooth_compose::{Bitmap, Gfx};
use std::rc::Rc;
use windows::Win32::Foundation::E_FAIL;
use windows::Win32::Graphics::Direct2D::Common::*;
use windows::Win32::Graphics::Direct2D::*;
use windows::Win32::Graphics::Imaging::*;
use windows::Win32::System::Com::{CLSCTX_INPROC_SERVER, CoCreateInstance};
use windows::Win32::UI::Shell::SHCreateMemStream;
use windows::core::*;

/// Pixels along one side. A larger one is painted at this size and stretched.
const MOST: f32 = 4096.0;

/// `svg` in the middle of a box of this many pixels, as large as it fits. With `ink` all of it has that colour, and what the
/// drawing says about colours counts only for how much shows through.
pub fn paint(gfx: &Gfx, svg: &str, (w, h): (f32, f32), ink: Option<Color>) -> Result<Rc<Bitmap>> {
    let less = (MOST / w.max(h)).min(1.0);
    let (w, h) = ((w * less).ceil().max(1.0), (h * less).ceil().max(1.0));
    let (wide, high) = (w as u32, h as u32);
    let mut px = vec![0u8; wide as usize * high as usize * 4];
    unsafe {
        let wic: IWICImagingFactory = CoCreateInstance(&CLSID_WICImagingFactory, None, CLSCTX_INPROC_SERVER)?;
        let sheet = wic.CreateBitmap(wide, high, &GUID_WICPixelFormat32bppPBGRA, WICBitmapCacheOnLoad)?;
        let props =
            D2D1_RENDER_TARGET_PROPERTIES { r#type: D2D1_RENDER_TARGET_TYPE_SOFTWARE, ..Default::default() };
        let to = gfx.factory.cast::<ID2D1Factory>()?.CreateWicBitmapRenderTarget(&sheet, &props)?;
        to.SetDpi(96.0, 96.0);
        // Since the Windows 10 of 2017.
        let to: ID2D1DeviceContext5 = to.cast()?;
        let stream = SHCreateMemStream(Some(svg.as_bytes())).ok_or(Error::from(E_FAIL))?;
        let drawing = to.CreateSvgDocument(&stream, D2D_SIZE_F { width: w, height: h })?;
        to.BeginDraw();
        to.Clear(None);
        to.DrawSvgDocument(&drawing);
        to.EndDraw(None, None)?;
        sheet.CopyPixels(std::ptr::null(), wide * 4, &mut px)?;
    }
    if let Some(ink) = ink {
        let tone = [ink.b, ink.g, ink.r, 1.0].map(|v| v * ink.a);
        for p in px.as_chunks_mut::<4>().0 {
            let a = f32::from(p[3]);
            *p = tone.map(|v| (v * a).round() as u8);
        }
    }
    Ok(Bitmap::new(wide, high, px))
}

#[cfg(test)]
mod tests {
    use super::*;
    use reshell_skin::svg;
    use std::time::Instant;

    fn at(b: &Bitmap, x: u32, y: u32) -> [u8; 4] {
        let i = ((y * b.w + x) * 4) as usize;
        [0, 1, 2, 3].map(|n| b.bgra[i + n])
    }

    #[test]
    fn a_drawing_is_sharp_at_every_size_and_can_take_a_colour() {
        let _queue = crate::ready().unwrap();
        let gfx = Gfx::new().unwrap();
        let src = "<svg width='2' height='1'><defs><linearGradient id='g'><stop offset='0' stop-color='#00f'/></linearGradient>\
                   <clipPath id='c'><rect width='1' height='1'/></clipPath></defs>\
                   <g clip-path='url(#c)'><rect width='2' height='1' style='fill:url(#g)'/></g>\
                   <circle cx='1.5' cy='.5' r='.5' fill='red' fill-opacity='.5'/></svg>";
        let clean = svg::drawing(src.as_bytes()).unwrap();
        for k in [16u32, 400] {
            // Wider than high, so it stands in the middle of a square.
            let b = paint(&gfx, &clean, (2.0 * k as f32, 2.0 * k as f32), None).unwrap();
            assert_eq!((b.w, b.h), (2 * k, 2 * k));
            assert_eq!(at(&b, k, 1)[3], 0, "above it there is nothing");
            assert_eq!(at(&b, 1, k), [255, 0, 0, 255], "blue, and only on the left");
            // The edge between the two is one pixel at any size.
            assert_eq!(at(&b, k - 1, k / 2 + 1), [255, 0, 0, 255]);
            assert_eq!(at(&b, k, k / 2 + 1)[3], 0);
            let [b_, g, r, a] = at(&b, k + k / 2, k);
            assert!((126..=129).contains(&r) && (126..=129).contains(&a) && (b_, g) == (0, 0));
        }
        let green = Color { r: 0.0, g: 1.0, b: 0.0, a: 1.0 };
        let b = paint(&gfx, &clean, (32.0, 16.0), Some(green)).unwrap();
        assert_eq!(at(&b, 2, 8), [0, 255, 0, 255]);
        assert!((126..=129).contains(&at(&b, 24, 8)[1]), "half of it shows through");
    }

    /// As Inkscape writes nearly every one of them.
    #[test]
    fn a_gradient_that_goes_on_from_another_one_has_its_colours() {
        let _queue = crate::ready().unwrap();
        let gfx = Gfx::new().unwrap();
        let src = "<svg width='1' height='1'><defs><linearGradient id='b'><stop offset='0' stop-color='#00f'/></linearGradient>\
                   <linearGradient id='a' xlink:href='#b'/></defs><rect width='1' height='1' fill='url(#a)'/></svg>";
        let b = paint(&gfx, &svg::drawing(src.as_bytes()).unwrap(), (8.0, 8.0), None).unwrap();
        assert_eq!(at(&b, 4, 4), [255, 0, 0, 255]);
    }

    /// What is slow about a drawing is bounded by what `svg` lets through.
    #[test]
    fn even_a_drawing_that_wants_to_be_slow_is_painted_soon() {
        let _queue = crate::ready().unwrap();
        let gfx = Gfx::new().unwrap();
        let star =
            "<path d='M0 0 L99 40 L0 40 L99 0 Z' stroke='red' stroke-width='90' fill='blue' opacity='.5'/>";
        let cuts = "<g clip-path='url(#c)'><path d='M0 0h99v40z'/></g>".repeat(50);
        let src = format!(
            "<svg viewBox='0 0 99 40'><clipPath id='c'>{}</clipPath>{cuts}{}</svg>",
            star.repeat(800),
            star.repeat(1000)
        );
        let clean = svg::drawing(src.as_bytes()).unwrap();
        let from = Instant::now();
        paint(&gfx, &clean, (256.0, 256.0), None).unwrap();
        println!("the slowest drawing: {:?}", from.elapsed());
        assert!(from.elapsed().as_secs() < 10);
    }
}
