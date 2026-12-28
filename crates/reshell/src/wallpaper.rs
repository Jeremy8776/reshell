//! The wallpaper as Windows shows it, for panels of bent glass.
//!
//! Windows gives nobody the picture behind a window in a form that can be bent. A panel on the desktop has nothing
//! but the wallpaper behind it, so a copy of that is enough. It is made once for each screen, at half its size, and
//! only while a skin asks for it.
//!
//! What it cannot know: programs that draw a wallpaper of their own, such as moving ones, and icons on the desktop.
use crate::paint;
use crate::screens::Screen;
use smooth_compose::{Bitmap, Gfx, Layer};
use std::cell::RefCell;
use std::collections::HashMap;
use std::path::PathBuf;
use std::rc::Rc;
use std::time::SystemTime;
use windows::Win32::Foundation::{COLORREF, RECT};
use windows::Win32::System::Com::{CLSCTX_ALL, CoCreateInstance, CoTaskMemFree};
use windows::Win32::UI::Shell::*;
use windows::core::{PCWSTR, PWSTR};

/// Physical pixels of the screen for each pixel of the copy. The glass softens the picture anyway.
pub const COARSE: u32 = 2;
/// The longest side that is read of a picture.
const MOST: u32 = 8192;

pub struct Wall {
    pub layer: Layer,
}

/// What the copy was made of. Another one means another copy.
#[derive(Clone, Debug, PartialEq)]
struct Source {
    file: Option<PathBuf>,
    written: Option<SystemTime>,
    how: DESKTOP_WALLPAPER_POSITION,
    ground: [u8; 3],
}

/// What was asked for, also when it could not be had.
type Asked = (Option<Source>, Option<Rc<Wall>>);

/// By the number of the screen.
#[derive(Default)]
pub struct Walls(RefCell<HashMap<isize, Asked>>);

impl Walls {
    /// The one of this screen. `None` when it cannot be had; the panel is blurred then.
    // shortcut: read on the thread of the panels, once for each wallpaper, move it away if a big picture is felt.
    pub fn of(&self, gfx: &Rc<Gfx>, screen: &Screen, all: &[Screen]) -> Option<Rc<Wall>> {
        if let Some((_, wall)) = self.0.borrow().get(&screen.id) {
            return wall.clone();
        }
        let source = source(screen);
        let wall = source.as_ref().and_then(|s| copy(gfx, s, screen, all)).map(Rc::new);
        self.0.borrow_mut().insert(screen.id, (source, wall.clone()));
        wall
    }
    /// Whether Windows shows something else by now on a screen that was asked about.
    pub fn stale(&self, screens: &[Screen]) -> bool {
        let known = self.0.borrow();
        screens.iter().any(|s| known.get(&s.id).is_some_and(|(was, _)| *was != source(s)))
    }
    pub fn forget(&self) {
        self.0.borrow_mut().clear();
    }
}

fn source(screen: &Screen) -> Option<Source> {
    unsafe {
        let shell: IDesktopWallpaper = CoCreateInstance(&DesktopWallpaper, None, CLSCTX_ALL).ok()?;
        let told = |p: PWSTR| {
            let text = p.to_string().unwrap_or_default();
            CoTaskMemFree(Some(p.0 as _));
            text
        };
        let mut file = None;
        for i in 0..shell.GetMonitorDevicePathCount().ok()? {
            let Ok(id) = shell.GetMonitorDevicePathAt(i) else { continue };
            // One that is not plugged in has no place.
            if shell.GetMonitorRECT(PCWSTR(id.0)).is_ok_and(|r| r == screen.full) {
                file = shell.GetWallpaper(PCWSTR(id.0)).ok().map(told).filter(|f| !f.is_empty());
            }
            CoTaskMemFree(Some(id.0 as _));
        }
        let file = file.map(PathBuf::from);
        let COLORREF(c) = shell.GetBackgroundColor().ok()?;
        Some(Source {
            written: file.as_ref().and_then(|f| f.metadata().ok()?.modified().ok()),
            file,
            how: shell.GetPosition().ok()?,
            ground: [c as u8, (c >> 8) as u8, (c >> 16) as u8],
        })
    }
}

fn copy(gfx: &Rc<Gfx>, s: &Source, screen: &Screen, all: &[Screen]) -> Option<Wall> {
    let size = |r: RECT| ((r.right - r.left) as f32, (r.bottom - r.top) as f32);
    let picture = match &s.file {
        // A picture that is set but cannot be read is not the same as none: the colour would be wrong.
        Some(f) => Some(paint::picture_in(&std::fs::read(f).ok()?, MOST)?),
        None => None,
    };
    let picture = picture.map(|p| {
        let of = (p.w as f32, p.h as f32);
        let at = if s.how == DWPOS_SPAN {
            let left = all.iter().map(|s| s.full.left).min().unwrap_or(0);
            let top = all.iter().map(|s| s.full.top).min().unwrap_or(0);
            let right = all.iter().map(|s| s.full.right).max().unwrap_or(0);
            let bottom = all.iter().map(|s| s.full.bottom).max().unwrap_or(0);
            let at = place(DWPOS_FILL, of, size(RECT { left, top, right, bottom }));
            [at[0] - (screen.full.left - left) as f32, at[1] - (screen.full.top - top) as f32, at[2], at[3]]
        } else {
            place(s.how, of, size(screen.full))
        };
        (p, at)
    });
    let (w, h) = size(screen.full);
    let (w, h) = ((w as u32).div_ceil(COARSE), (h as u32).div_ceil(COARSE));
    let px = painted(
        (w, h),
        s.ground,
        picture.as_ref().map(|(p, at)| Laid {
            px: &p.bgra,
            size: (p.w, p.h),
            at: *at,
            again: s.how == DWPOS_TILE,
        }),
    );
    let bitmap = Bitmap::new(w, h, px);
    let layer = gfx.layer().ok()?;
    layer.paint(w as f32, h as f32, 1.0, |p| p.image(&bitmap, p.area(), 0.0, 1.0)).ok()?;
    Some(Wall { layer })
}

/// Where the whole picture lies on a screen of this size: left, top, width and height.
fn place(how: DESKTOP_WALLPAPER_POSITION, of: (f32, f32), on: (f32, f32)) -> [f32; 4] {
    let (x, y) = (on.0 / of.0, on.1 / of.1);
    let (kx, ky) = match how {
        DWPOS_STRETCH => (x, y),
        DWPOS_FIT => (x.min(y), x.min(y)),
        DWPOS_CENTER | DWPOS_TILE => (1.0, 1.0),
        _ => (x.max(y), x.max(y)),
    };
    let (w, h) = (of.0 * kx, of.1 * ky);
    let corner = if how == DWPOS_TILE { (0.0, 0.0) } else { ((on.0 - w) / 2.0, (on.1 - h) / 2.0) };
    [corner.0, corner.1, w, h]
}

struct Laid<'a> {
    px: &'a [u8],
    size: (u32, u32),
    at: [f32; 4],
    /// Side by side until the screen is full.
    again: bool,
}

/// The copy. Each pixel is the middle of nine places around it, which also makes it a little soft.
fn painted(size: (u32, u32), ground: [u8; 3], laid: Option<Laid>) -> Vec<u8> {
    let ground = [ground[2], ground[1], ground[0]];
    let mut out = Vec::with_capacity((size.0 * size.1 * 4) as usize);
    // Which column or row of the picture is at this place of the screen.
    let along = |at: f32, start: f32, long: f32, count: u32, again: bool| {
        let n = ((at - start) / long * count as f32).floor() as i64;
        if again {
            Some(n.rem_euclid(count as i64) as usize)
        } else {
            usize::try_from(n).ok().filter(|n| *n < count as usize)
        }
    };
    let spots = |n: u32, start: f32, long: f32, count: u32, again: bool| {
        [-0.5, 0.5, 1.5].map(|o| along((n as f32 + o) * COARSE as f32, start, long, count, again))
    };
    let columns: Vec<_> = match &laid {
        Some(l) => (0..size.0).map(|x| spots(x, l.at[0], l.at[2], l.size.0, l.again)).collect(),
        None => vec![],
    };
    for y in 0..size.1 {
        let Some(l) = &laid else {
            (0..size.0).for_each(|_| out.extend([ground[0], ground[1], ground[2], 255]));
            continue;
        };
        let rows = spots(y, l.at[1], l.at[3], l.size.1, l.again);
        for column in &columns {
            let mut sum = [0u32; 3];
            for (r, c) in rows.iter().flat_map(|r| column.iter().map(move |c| (r, c))) {
                let mut add = |px: &[u8], rest: u32| {
                    (0..3).for_each(|i| sum[i] += px[i] as u32 + ground[i] as u32 * rest / 255);
                };
                match (r, c) {
                    (Some(r), Some(c)) => {
                        let i = (r * l.size.0 as usize + c) * 4;
                        add(&l.px[i..i + 3], 255 - l.px[i + 3] as u32);
                    }
                    _ => add(&[0; 3], 255),
                }
            }
            out.extend([
                (sum[0] / 9).min(255) as u8,
                (sum[1] / 9).min(255) as u8,
                (sum[2] / 9).min(255) as u8,
                255,
            ]);
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_picture_lies_where_windows_lays_it() {
        let on = (200.0, 100.0);
        let at = |how| place(how, (100.0, 100.0), on);
        assert_eq!(at(DWPOS_FILL), [0.0, -50.0, 200.0, 200.0]);
        assert_eq!(at(DWPOS_FIT), [50.0, 0.0, 100.0, 100.0]);
        assert_eq!(at(DWPOS_STRETCH), [0.0, 0.0, 200.0, 100.0]);
        assert_eq!(at(DWPOS_CENTER), [50.0, 0.0, 100.0, 100.0]);
        assert_eq!(at(DWPOS_TILE), [0.0, 0.0, 100.0, 100.0]);
    }

    #[test]
    fn the_copy_has_the_colours_of_the_picture_and_the_ground() {
        // Red on the left, green on the right, in the middle of a blue screen.
        let px: Vec<u8> =
            (0..16 * 16).flat_map(|i| if i % 16 < 8 { [0, 0, 255, 255] } else { [0, 255, 0, 255] }).collect();
        let laid = |at, again| Some(Laid { px: &px, size: (16, 16), at, again });
        let look = |made: &[u8], x: usize, y: usize| made[(y * 40 + x) * 4..][..4].to_vec();
        let (red, green, blue) = (vec![0, 0, 255, 255], vec![0, 255, 0, 255], vec![255, 0, 0, 255]);
        let made = painted((40, 20), [0, 0, 255], laid([20.0, 0.0, 40.0, 40.0], false));
        assert_eq!(made.len(), 40 * 20 * 4);
        assert_eq!(
            [look(&made, 4, 10), look(&made, 14, 10), look(&made, 26, 10), look(&made, 36, 10)],
            [blue.clone(), red.clone(), green.clone(), blue.clone()]
        );
        let made = painted((40, 20), [0, 0, 255], laid([0.0, 0.0, 16.0, 16.0], true));
        assert_eq!([look(&made, 2, 2), look(&made, 6, 2), look(&made, 10, 10)], [red.clone(), green, red]);
        assert_eq!(look(&painted((40, 20), [0, 0, 255], None), 39, 19), blue);
    }
}
