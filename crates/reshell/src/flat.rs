//! Paints panels flat into memory, for `--render`. On the screen the Windows compositor puts them together
//! (`draw`), and what it makes cannot be read back without a window. So this lays the same pieces in the same order
//! with Direct2D: the same text, symbols, boxes and lines, at rest and without motion.
//!
//! What is behind a panel is a plain wallpaper, so a blurred or bent backdrop is that wallpaper again.
use crate::draw::{Images, figure};
use crate::paint;
use reshell_skin::{Arrangement, Art, Backdrop, Node, Scene};
use smooth_compose::{Align, Gfx, Painter, TextStyle};
use smooth_shapes::color::{Color, rgb};
use smooth_shapes::{Rect, rect};
use std::mem::ManuallyDrop;
use std::rc::Rc;
use windows::Win32::Graphics::Direct2D::Common::*;
use windows::Win32::Graphics::Direct2D::*;
use windows::Win32::Graphics::Imaging::*;
use windows::Win32::System::Com::{CLSCTX_INPROC_SERVER, CoCreateInstance};
use windows::core::*;
use windows_numerics::{Matrix3x2, Vector2};

mod arranged;

const WALLPAPER: [Color; 2] = [rgb(0x4b6a88), rgb(0x1c2836)];

pub struct Flat<'a> {
    to: ID2D1RenderTarget,
    gfx: &'a Rc<Gfx>,
    images: &'a Images,
    /// The first letter on the picture for a window or a program. Its real icon is not looked up.
    letter: &'a dyn Fn(u64) -> char,
    wallpaper: ID2D1LinearGradientBrush,
    scale: f32,
}

fn color(c: Color) -> D2D1_COLOR_F {
    D2D1_COLOR_F { r: c.r, g: c.g, b: c.b, a: c.a }
}
fn edges(r: Rect) -> D2D_RECT_F {
    D2D_RECT_F { left: r.x, top: r.y, right: r.right(), bottom: r.bottom() }
}
/// A box with round corners that fit into it.
fn round(r: Rect, radius: f32) -> D2D1_ROUNDED_RECT {
    let q = radius.clamp(0.0, r.w.min(r.h).max(0.0) / 2.0);
    D2D1_ROUNDED_RECT { rect: edges(r), radiusX: q, radiusY: q }
}

/// Paint these from back to front on a screen of this size, in pixels of the skin.
pub fn paint(
    gfx: &Rc<Gfx>,
    scenes: &[Scene],
    places: Option<(&Arrangement, Vec<Rect>)>,
    size: (f32, f32),
    scale: f32,
    images: &Images,
    letter: &dyn Fn(u64) -> char,
) -> Result<IWICBitmap> {
    unsafe {
        let wic: IWICImagingFactory = CoCreateInstance(&CLSID_WICImagingFactory, None, CLSCTX_INPROC_SERVER)?;
        let (w, h) = ((size.0 * scale).round(), (size.1 * scale).round());
        let sheet =
            wic.CreateBitmap(w as u32, h as u32, &GUID_WICPixelFormat32bppPBGRA, WICBitmapCacheOnLoad)?;
        let props =
            D2D1_RENDER_TARGET_PROPERTIES { r#type: D2D1_RENDER_TARGET_TYPE_SOFTWARE, ..Default::default() };
        let to = gfx.factory.cast::<ID2D1Factory>()?.CreateWicBitmapRenderTarget(&sheet, &props)?;
        to.SetDpi(96.0, 96.0);
        let wallpaper = gradient(&to, WALLPAPER, 0.0, h)?;
        let flat = Flat { to, gfx, images, letter, wallpaper, scale };
        flat.to.BeginDraw();
        flat.to.FillRectangle(&edges(rect(0.0, 0.0, w, h)), &flat.wallpaper);
        places.iter().try_for_each(|(how, all)| flat.arranged(how, all, size))?;
        let done = scenes.iter().try_for_each(|s| flat.panel(s));
        flat.to.EndDraw(None, None)?;
        done?;
        Ok(sheet)
    }
}

/// This part of it, and so many pixels wide.
pub fn cut(picture: &IWICBitmap, part: Rect, wide: f32) -> Result<IWICBitmap> {
    unsafe {
        let wic: IWICImagingFactory = CoCreateInstance(&CLSID_WICImagingFactory, None, CLSCTX_INPROC_SERVER)?;
        let clip = wic.CreateBitmapClipper()?;
        let [x, y, w, h] = [part.x, part.y, part.w, part.h].map(|n| n as i32);
        clip.Initialize(picture, &WICRect { X: x, Y: y, Width: w, Height: h })?;
        let small = wic.CreateBitmapScaler()?;
        let high = (part.h * wide / part.w).round().max(1.0);
        small.Initialize(&clip, wide as u32, high as u32, WICBitmapInterpolationModeFant)?;
        wic.CreateBitmapFromSource(&small, WICBitmapCacheOnLoad)
    }
}

/// Write it as a .png file.
pub fn save(picture: &IWICBitmap, file: &std::path::Path) -> Result<()> {
    unsafe {
        let wic: IWICImagingFactory = CoCreateInstance(&CLSID_WICImagingFactory, None, CLSCTX_INPROC_SERVER)?;
        let stream = wic.CreateStream()?;
        stream.InitializeFromFilename(&HSTRING::from(file), 0x4000_0000)?;
        let to = wic.CreateEncoder(&GUID_ContainerFormatPng, std::ptr::null())?;
        to.Initialize(&stream, WICBitmapEncoderNoCache)?;
        let mut frame = None;
        to.CreateNewFrame(&mut frame, std::ptr::null_mut())?;
        let frame = frame.ok_or_else(Error::empty)?;
        frame.Initialize(None)?;
        frame.WriteSource(picture, std::ptr::null())?;
        frame.Commit()?;
        to.Commit()
    }
}

unsafe fn gradient(
    to: &ID2D1RenderTarget,
    tones: [Color; 2],
    top: f32,
    bottom: f32,
) -> Result<ID2D1LinearGradientBrush> {
    unsafe {
        let stops = [0.0, 1.0].map(|i| D2D1_GRADIENT_STOP { position: i, color: color(tones[i as usize]) });
        let stops = to.CreateGradientStopCollection(&stops, D2D1_GAMMA_2_2, D2D1_EXTEND_MODE_CLAMP)?;
        let ends = D2D1_LINEAR_GRADIENT_BRUSH_PROPERTIES {
            startPoint: Vector2 { X: 0.0, Y: top },
            endPoint: Vector2 { X: 0.0, Y: bottom },
        };
        to.CreateLinearGradientBrush(&ends, None, &stops)
    }
}

impl Flat<'_> {
    fn px(&self, v: f32) -> f32 {
        (v * self.scale).round()
    }

    fn panel(&self, s: &Scene) -> Result<()> {
        let (b, l) = (&s.body, &s.body.look);
        if l.opacity <= 0.0 {
            return Ok(());
        }
        let r = b.rect;
        let at = rect(self.px(r.x), self.px(r.y), self.px(r.w), self.px(r.h));
        let radius = l.radius * self.scale;
        // The parts of a panel have places on the screen, so only its own movement counts here.
        let here = around(l.scale, l.rotate, (at.cx(), at.cy()))
            * Matrix3x2::translation(self.px(l.x), self.px(l.y));
        unsafe {
            self.to.SetTransform(&here);
            let faded = self.fade(l.opacity);
            self.shadow(at, radius, s.shadow)?;
            if s.backdrop != Backdrop::None {
                let shape = self.gfx.factory.cast::<ID2D1Factory>()?;
                let shape = shape.CreateRoundedRectangleGeometry(&round(at, radius))?;
                let there =
                    self.gfx.factory.cast::<ID2D1Factory>()?.CreateTransformedGeometry(&shape, &here)?;
                self.to.SetTransform(&Matrix3x2::identity());
                self.to.FillGeometry(&there, &self.wallpaper, None);
                self.to.SetTransform(&here);
            }
            self.fill(at, radius, [l.top, l.bottom])?;
            if s.clip {
                let shape = self.gfx.factory.cast::<ID2D1Factory>()?;
                let shape = shape.CreateRoundedRectangleGeometry(&round(at, radius))?;
                self.layer(1.0, Some(shape.cast()?));
            }
            b.kids.iter().try_for_each(|k| self.piece(k, (0.0, 0.0), here))?;
            self.to.SetTransform(&here);
            if s.clip {
                self.to.PopLayer();
            }
            self.line(at, radius, b.border_width * self.scale, [l.border, l.under])?;
            if faded {
                self.to.PopLayer();
            }
        }
        Ok(())
    }

    /// `at` is where its holder begins on the screen, in pixels of the skin.
    fn piece(&self, n: &Node, at: (f32, f32), holder: Matrix3x2) -> Result<()> {
        let l = &n.look;
        if n.resting || l.opacity <= 0.0 {
            return Ok(());
        }
        let abs = (at.0 + n.rect.x, at.1 + n.rect.y);
        // Whole pixels on the screen, as in `draw`.
        let place = (self.px(abs.0) - self.px(at.0), self.px(abs.1) - self.px(at.1));
        let own = rect(0.0, 0.0, self.px(n.rect.w), self.px(n.rect.h));
        let k = self.scale;
        let here = around(l.scale * n.zoom, l.rotate, (own.cx(), own.cy()))
            * Matrix3x2::translation(place.0 + l.x * k, place.1 + l.y * k)
            * holder;
        unsafe {
            self.to.SetTransform(&here);
            let faded = self.fade(l.opacity);
            self.fill(own, l.radius * k, [l.top, l.bottom])?;
            self.line(own, l.radius * k, n.border_width * k, [l.border, l.under])?;
            self.art(n)?;
            if n.scroll.is_some() {
                self.to.PushAxisAlignedClip(&edges(own), D2D1_ANTIALIAS_MODE_PER_PRIMITIVE);
            }
            n.kids.iter().try_for_each(|kid| self.piece(kid, abs, here))?;
            self.to.SetTransform(&here);
            if n.scroll.is_some() {
                self.to.PopAxisAlignedClip();
            }
            if faded {
                self.to.PopLayer();
            }
        }
        Ok(())
    }

    fn art(&self, n: &Node) -> Result<()> {
        let ink = n.look.ink;
        match &n.art {
            Art::None => Ok(()),
            Art::Figure { points, line } => unsafe {
                let px: Vec<_> = points.iter().map(|p| (p.0 * self.scale, p.1 * self.scale)).collect();
                let shape = figure::lines(&self.gfx.factory, &px, *line <= 0.0)?;
                let brush = self.to.CreateSolidColorBrush(&color(ink), None)?;
                if *line > 0.0 {
                    self.to.DrawGeometry(&shape, &brush, line * self.scale, None);
                } else {
                    self.to.FillGeometry(&shape, &brush, None);
                }
                Ok(())
            },
            Art::Text(t) => self.painted(n, |p| paint::text(p, t, ink)),
            Art::Symbol { symbol, size } => self.painted(n, |p| p.icon(*symbol, p.area(), *size, ink)),
            Art::Window { app } => self.painted(n, |p| stand_in_window(p, *app, (self.letter)(*app))),
            Art::Icon { app, .. } => self.painted(n, |p| stand_in(p, *app, (self.letter)(*app))),
            Art::Preview { file, .. } => self.painted(n, |p| stand_in_page(p, *file)),
            Art::Photo(file) => self.painted(n, |p| {
                if let Some(b) = self.images.get(file) {
                    crate::paint::photo(p, &b, n.look.radius);
                }
            }),
            Art::Picture(name) => self.painted(n, |p| {
                if let Some(b) = self.images.get(name) {
                    p.image_fit(&b, p.area(), 1.0);
                }
            }),
            Art::Ring { width, value } => self.painted(n, |p| {
                let a = p.area();
                p.arc(a.cx(), a.cy(), (a.w.min(a.h) - width).max(0.0) / 2.0, *width, 0.0, *value, ink);
            }),
        }
    }

    /// Paint with the painter that the screen uses, and lay the result in the box.
    fn painted(&self, n: &Node, draw: impl FnOnce(&mut Painter)) -> Result<()> {
        self.painted_at(rect(0.0, 0.0, n.rect.w, n.rect.h), draw)
    }
    fn painted_at(&self, r: Rect, draw: impl FnOnce(&mut Painter)) -> Result<()> {
        let k = self.scale;
        let (w, h) = ((r.w * k).ceil().max(1.0), (r.h * k).ceil().max(1.0));
        let px = self.gfx.offscreen(w as u32, h as u32, k, draw)?;
        let format = D2D1_PIXEL_FORMAT {
            format: windows::Win32::Graphics::Dxgi::Common::DXGI_FORMAT_B8G8R8A8_UNORM,
            alphaMode: D2D1_ALPHA_MODE_PREMULTIPLIED,
        };
        unsafe {
            let b = self.to.CreateBitmap(
                D2D_SIZE_U { width: w as u32, height: h as u32 },
                Some(px.as_ptr() as _),
                w as u32 * 4,
                &D2D1_BITMAP_PROPERTIES { pixelFormat: format, dpiX: 96.0, dpiY: 96.0 },
            )?;
            let to = edges(rect(self.px(r.x), self.px(r.y), w, h));
            self.to.DrawBitmap(&b, Some(&to), 1.0, D2D1_BITMAP_INTERPOLATION_MODE_LINEAR, None);
        }
        Ok(())
    }

    unsafe fn fill(&self, r: Rect, radius: f32, tones: [Color; 2]) -> Result<()> {
        if tones.iter().any(|t| t.a > 0.0) {
            unsafe {
                self.to.FillRoundedRectangle(&round(r, radius), &gradient(&self.to, tones, r.y, r.bottom())?)
            };
        }
        Ok(())
    }

    unsafe fn line(&self, r: Rect, radius: f32, wide: f32, tones: [Color; 2]) -> Result<()> {
        if wide > 0.0 && tones[0].a > 0.0 {
            let radius = radius.min(r.w.min(r.h) / 2.0) - wide / 2.0;
            let shape = round(r.inset(wide / 2.0, wide / 2.0), radius);
            unsafe {
                self.to.DrawRoundedRectangle(&shape, &gradient(&self.to, tones, r.y, r.bottom())?, wide, None)
            };
        }
        Ok(())
    }

    /// Soft and black, a little lower than the panel. Boxes in one another, each adding what is missing.
    unsafe fn shadow(&self, r: Rect, radius: f32, strength: f32) -> Result<()> {
        let reach = (34.0 * self.scale).round();
        let dark = |d: f32| ((1.0 - d / reach).max(0.0).powi(3) * 0.5 * strength).clamp(0.0, 0.95);
        let low = r.offset(0.0, (reach * 0.18).round());
        for d in (0..reach as i32).rev().map(|d| d as f32).filter(|_| strength > 0.0) {
            let more = (dark(d) - dark(d + 1.0)) / (1.0 - dark(d + 1.0));
            let brush = unsafe { self.to.CreateSolidColorBrush(&color(Color::BLACK.alpha(more)), None)? };
            unsafe { self.to.FillRoundedRectangle(&round(low.inset(-d, -d), radius + d), &brush) };
        }
        Ok(())
    }

    /// What follows is seen through by this much, as one thing. Says whether that needs a layer.
    unsafe fn fade(&self, opacity: f32) -> bool {
        if opacity < 1.0 {
            unsafe { self.layer(opacity, None) };
        }
        opacity < 1.0
    }

    unsafe fn layer(&self, opacity: f32, shape: Option<ID2D1Geometry>) {
        let mut how = D2D1_LAYER_PARAMETERS {
            contentBounds: D2D_RECT_F { left: -1e6, top: -1e6, right: 1e6, bottom: 1e6 },
            geometricMask: ManuallyDrop::new(shape),
            maskAntialiasMode: D2D1_ANTIALIAS_MODE_PER_PRIMITIVE,
            maskTransform: Matrix3x2::identity(),
            opacity,
            ..Default::default()
        };
        unsafe {
            self.to.PushLayer(&how, None);
            ManuallyDrop::drop(&mut how.geometricMask);
        }
    }
}

/// Larger, smaller and turned around its middle.
fn around(scale: f32, turn: f32, middle: (f32, f32)) -> Matrix3x2 {
    let m = Vector2 { X: middle.0, Y: middle.1 };
    Matrix3x2::scale_around(scale.max(0.0), scale.max(0.0), m) * Matrix3x2::rotation_around(turn, m)
}

/// In the place of an icon: a tile in a colour of its own, with a letter.
fn stand_in(p: &mut Painter, app: u64, letter: char) {
    let a = p.area();
    let side = a.w.min(a.h);
    let tile = a.center(side, side).inset(side * 0.06, side * 0.06);
    p.fill(tile, side * 0.22, Color::from_hsl((app as f32 * 0.381).fract() * 360.0, 0.45, 0.48));
    let style =
        TextStyle { size: side * 0.5, weight: 600, align: Align::Center, color: Color::WHITE, wrap: false };
    p.text(&letter.to_string(), a, style);
}

/// In the place of what is in a file: a page with a heading and lines of text.
fn stand_in_page(p: &mut Painter, file: u64) {
    let a = p.area();
    p.fill(a, 0.0, rgb(0xffffff));
    let (x, wide, line) = (a.x + a.w * 0.1, a.w * 0.8, a.h * 0.022);
    p.fill(rect(x, a.y + a.h * 0.1, wide * 0.5, line * 2.0), 0.0, rgb(0x3a3f4b));
    for i in 0..12 {
        let long = 0.72 + 0.28 * ((file + i * 7) % 5) as f32 / 4.0;
        p.fill(rect(x, a.y + a.h * (0.22 + 0.058 * i as f32), wide * long, line), 0.0, rgb(0xc9cdd5));
    }
}

/// In the place of the live picture of a window: a bright sheet with a bar on top and the tile of its program.
fn stand_in_window(p: &mut Painter, app: u64, letter: char) {
    let a = p.area();
    let wide = a.w.min(a.h * 1.6);
    let sheet = a.center(wide, wide / 1.6);
    let hue = (app as f32 * 0.381).fract() * 360.0;
    p.fill(sheet, 0.0, rgb(0xf4f5f7));
    p.fill(rect(sheet.x, sheet.y, sheet.w, sheet.h * 0.1), 0.0, Color::from_hsl(hue, 0.3, 0.75));
    let side = sheet.h * 0.4;
    let tile = sheet.center(side, side);
    p.fill(tile, side * 0.22, Color::from_hsl(hue, 0.45, 0.48));
    let style =
        TextStyle { size: side * 0.5, weight: 600, align: Align::Center, color: Color::WHITE, wrap: false };
    p.text(&letter.to_string(), tile, style);
}
