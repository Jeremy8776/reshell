//! What a skin does with the windows of other programs, as a picture: made-up windows in its places. Empty boxes alone say
//! nothing to somebody who has never seen it (Jeremy, 30/12/2026).
//!
//! - Zones: one window has its place, and another one is in the hand above a zone that is lit, with the key that has to be held.
//! - A layout: every place has a window, and a sign between the first two says that they can change places.
//!
//! All of it is large, because the control panel shows the whole screen a few hundred pixels wide.
use super::{Flat, color, edges};
use crate::draw::figure;
use crate::tiling::{EDGE, INSIDE};
use reshell_skin::{Arrangement, Hold};
use smooth_compose::{Align, TextStyle};
use smooth_shapes::color::{Color, rgb};
use smooth_shapes::{Rect, rect};
use windows::Win32::Graphics::Direct2D::D2D1_ANTIALIAS_MODE_PER_PRIMITIVE;
use windows::core::Result;

const PAPER: Color = rgb(0xf4f5f7);
const FAINT: Color = rgb(0xd3d7df);
const DARK: Color = rgb(0x1b1f29);
/// How high the title bar of a window is.
const BAR: f32 = 58.0;
/// A window in the hand is at most this large.
const HELD: (f32, f32) = (620.0, 430.0);
/// The arrow of the mouse, from its tip, in a box 12 wide and 19 high.
const ARROW: [(f32, f32); 7] =
    [(0.0, 0.0), (0.0, 16.2), (3.7, 12.7), (6.2, 18.6), (8.9, 17.4), (6.4, 11.7), (11.6, 11.4)];

/// The hue of a program, the same as that of its tile elsewhere.
fn hue(app: u64) -> f32 {
    (app as f32 * 0.381).fract() * 360.0
}

/// Which place is lit, and which one has a window already: the largest. With one place alone there is no such window.
fn zones(all: &[Rect]) -> (usize, Option<usize>) {
    let size = |i: &usize| all[*i].w * all[*i].h;
    let largest = (0..all.len()).max_by(|a, b| size(a).total_cmp(&size(b))).filter(|_| all.len() > 1);
    ((0..all.len()).find(|i| Some(*i) != largest).unwrap_or(0), largest)
}

/// The window in the hand: over its zone, but a little beside it, so that one sees the zone too. Always on the screen.
fn held(zone: Rect, screen: (f32, f32)) -> Rect {
    let (w, h) = (HELD.0.min(screen.0 * 0.6), HELD.1.min(screen.1 * 0.6));
    let x = (zone.x + zone.w * 0.3).min(screen.0 - w - 40.0).max(0.0);
    let y = (zone.cy() - h * 0.5).min(screen.1 - h - 40.0).max(0.0);
    rect(x, y, w, h)
}

impl Flat<'_> {
    pub(super) fn arranged(&self, how: &Arrangement, all: &[Rect], screen: (f32, f32)) -> Result<()> {
        if all.is_empty() {
            return Ok(());
        }
        if how.is_layout() {
            for (i, r) in all.iter().enumerate() {
                self.window(*r, i as u64 + 1, how.radius)?;
            }
            self.place(how, all[0], EDGE[1], 0.0)?;
            return match all.get(1) {
                Some(second) => self.swap(all[0], *second, how.color),
                None => Ok(()),
            };
        }
        let (lit, taken) = zones(all);
        for (i, r) in all.iter().enumerate() {
            if Some(i) == taken {
                self.window(*r, 1, how.radius)?;
            }
            let strong = usize::from(i == lit);
            self.place(how, *r, EDGE[strong], if Some(i) == taken { 0.0 } else { INSIDE[strong] })?;
        }
        let r = held(all[lit], screen);
        unsafe { self.shadow(self.on_sheet(r), how.radius * self.scale, 1.6)? };
        self.window(r, 2, how.radius)?;
        let hand = (r.x + r.w * 0.5, r.y + BAR * 0.45);
        self.mouse(hand)?;
        match how.hold {
            Hold::Shift => self.key("Shift", hand),
            Hold::Ctrl => self.key("Ctrl", hand),
            Hold::None => Ok(()),
        }
    }

    fn on_sheet(&self, r: Rect) -> Rect {
        rect(self.px(r.x), self.px(r.y), self.px(r.w), self.px(r.h))
    }
    fn plain(&self, r: Rect, radius: f32, c: Color) -> Result<()> {
        unsafe { self.fill(self.on_sheet(r), radius * self.scale, [c; 2]) }
    }

    /// A place as it lights up on the screen, with an edge that can still be seen when the picture is small.
    fn place(&self, how: &Arrangement, r: Rect, edge: f32, inside: f32) -> Result<()> {
        let tone = |a: f32| how.color.alpha(how.color.a * a);
        self.plain(r, how.radius, tone(inside))?;
        let wide = 5.0 * self.scale;
        unsafe { self.line(self.on_sheet(r), how.radius * self.scale, wide, [tone(edge); 2]) }
    }

    /// A window of a program: a title bar with its tile, and something of its own below.
    fn window(&self, r: Rect, app: u64, radius: f32) -> Result<()> {
        let (soft, full) = (Color::from_hsl(hue(app), 0.35, 0.8), Color::from_hsl(hue(app), 0.45, 0.48));
        self.plain(r, radius, soft)?;
        let below = rect(r.x, r.y + BAR, r.w, (r.h - BAR).max(0.0));
        // Square at the top, where the bar is, and round at the bottom.
        unsafe {
            self.to.PushAxisAlignedClip(&edges(self.on_sheet(below)), D2D1_ANTIALIAS_MODE_PER_PRIMITIVE)
        };
        let paper = self.plain(r, radius, PAPER);
        unsafe { self.to.PopAxisAlignedClip() };
        paper?;
        self.plain(rect(r.x + 16.0, r.y + 13.0, 32.0, 32.0), 8.0, full)?;
        self.plain(rect(r.x + 62.0, r.y + 22.0, (r.w * 0.3).min(220.0), 14.0), 7.0, full.alpha(0.55))?;
        for i in 0..3 {
            self.plain(
                rect(r.right() - 34.0 - 32.0 * i as f32, r.y + 21.0, 16.0, 16.0),
                8.0,
                full.alpha(0.55),
            )?;
        }
        let room = below.inset((r.w * 0.06).min(48.0), 36.0);
        match app {
            1 => self.letter_to(room, full),
            2 => self.pictures(room),
            3 => self.songs(room, full),
            _ => self.talk(room, full),
        }
    }

    /// A heading and lines of text, down to the end of the page.
    fn letter_to(&self, a: Rect, full: Color) -> Result<()> {
        self.plain(rect(a.x, a.y, a.w * 0.45, 36.0), 8.0, full)?;
        let lines = ((a.h - 80.0) / 52.0).max(0.0) as usize;
        (0..lines).try_for_each(|i| {
            // Every fifth one is empty, between two paragraphs.
            let long = [0.96, 1.0, 0.9, 0.58, 0.0][i % 5];
            self.plain(rect(a.x, a.y + 80.0 + 52.0 * i as f32, a.w * long, 20.0), 10.0, FAINT)
        })
    }

    fn pictures(&self, a: Rect) -> Result<()> {
        let (gap, across) = (20.0, if a.w > 380.0 { 3 } else { 2 });
        let wide = (a.w - gap * (across - 1) as f32) / across as f32;
        let down = ((a.h + gap) / (wide * 0.72 + gap)).round().max(1.0);
        let high = (a.h - gap * (down - 1.0)) / down;
        (0..across * down as usize).try_for_each(|i| {
            let at = ((i % across) as f32, (i / across) as f32);
            let r = rect(a.x + at.0 * (wide + gap), a.y + at.1 * (high + gap), wide, high);
            self.plain(r, 10.0, Color::from_hsl((i as f32 * 67.0 + 190.0) % 360.0, 0.42, 0.7))
        })
    }

    /// The picture of a record, and what is played.
    fn songs(&self, a: Rect, full: Color) -> Result<()> {
        let side = a.h.min(a.w * 0.4);
        self.plain(rect(a.x, a.y, side, side), 14.0, full)?;
        let hole = side * 0.36;
        self.plain(
            rect(a.x + (side - hole) / 2.0, a.y + (side - hole) / 2.0, hole, hole),
            hole / 2.0,
            PAPER,
        )?;
        let (x, w) = (a.x + side + 36.0, (a.w - side - 36.0).max(0.0));
        self.plain(rect(x, a.y + 6.0, w * 0.8, 26.0), 13.0, DARK.alpha(0.7))?;
        self.plain(rect(x, a.y + 54.0, w * 0.5, 18.0), 9.0, FAINT)?;
        let y = a.y + side - 22.0;
        self.plain(rect(x, y, w, 14.0), 7.0, FAINT)?;
        self.plain(rect(x, y, w * 0.45, 14.0), 7.0, full)
    }

    /// Two people write to each other.
    fn talk(&self, a: Rect, full: Color) -> Result<()> {
        let rows = ((a.h + 18.0) / 70.0).max(1.0) as usize;
        (0..rows).try_for_each(|i| {
            let long = a.w * [0.55, 0.42, 0.62][i % 3];
            let mine = i % 2 == 1;
            let x = if mine { a.right() - long } else { a.x };
            self.plain(rect(x, a.y + 70.0 * i as f32, long, 52.0), 24.0, if mine { full } else { FAINT })
        })
    }

    /// Two arrows on the line between these: they can change places.
    fn swap(&self, a: Rect, b: Rect, tone: Color) -> Result<()> {
        let beside = b.x >= a.right() || a.x >= b.right();
        // The middle of the part of the line that both touch.
        let middle = |lo: f32, hi: f32| (lo + hi) / 2.0;
        let across = middle(a.x.max(b.x), a.right().min(b.right()));
        let down = middle(a.y.max(b.y), a.bottom().min(b.bottom()));
        let at = if beside {
            (middle(a.right().min(b.right()), a.x.max(b.x)), down)
        } else {
            (across, middle(a.bottom().min(b.bottom()), a.y.max(b.y)))
        };
        let half = 74.0;
        let disc = rect(at.0 - half, at.1 - half, half * 2.0, half * 2.0);
        unsafe { self.shadow(self.on_sheet(disc), half * self.scale, 1.2)? };
        self.plain(disc, half, DARK)?;
        unsafe { self.line(self.on_sheet(disc), half * self.scale, 5.0 * self.scale, [tone; 2])? };
        // One to each side. On top of each other they point up and down.
        for (way, off) in [(1.0, -20.0), (-1.0, 20.0)] {
            let tip = [
                (-42.0, -5.0),
                (14.0, -5.0),
                (14.0, -20.0),
                (44.0, 0.0),
                (14.0, 20.0),
                (14.0, 5.0),
                (-42.0, 5.0),
            ];
            let turned = tip.map(|(x, y)| {
                let (x, y) = (x * way, y + off);
                if beside { (at.0 + x, at.1 + y) } else { (at.0 + y, at.1 + x) }
            });
            self.shape(&turned, tone)?;
        }
        Ok(())
    }

    fn shape(&self, points: &[(f32, f32)], c: Color) -> Result<()> {
        let px: Vec<_> = points.iter().map(|p| (p.0 * self.scale, p.1 * self.scale)).collect();
        unsafe {
            let shape = figure::lines(&self.gfx.factory, &px, true)?;
            self.to.FillGeometry(&shape, &self.to.CreateSolidColorBrush(&color(c), None)?, None);
        }
        Ok(())
    }

    fn mouse(&self, tip: (f32, f32)) -> Result<()> {
        let k = 8.0;
        let points = ARROW.map(|p| (tip.0 + p.0 * k, tip.1 + p.1 * k));
        self.shape(&points, Color::WHITE)?;
        let px = points.map(|p| (p.0 * self.scale, p.1 * self.scale));
        unsafe {
            let shape = figure::lines(&self.gfx.factory, &px, true)?;
            let brush = self.to.CreateSolidColorBrush(&color(DARK), None)?;
            self.to.DrawGeometry(&shape, &brush, 7.0 * self.scale, None);
        }
        Ok(())
    }

    /// The key that is held meanwhile, as it looks on a keyboard, to the right of the mouse.
    fn key(&self, name: &str, hand: (f32, f32)) -> Result<()> {
        let cap = rect(hand.0 + 120.0, hand.1 + 70.0, 230.0, 118.0);
        unsafe { self.shadow(self.on_sheet(cap), 22.0 * self.scale, 1.2)? };
        self.plain(cap, 22.0, rgb(0x0d1016))?;
        let top = rect(cap.x + 5.0, cap.y + 5.0, cap.w - 10.0, cap.h - 20.0);
        self.plain(top, 18.0, rgb(0x343b4a))?;
        let style =
            TextStyle { size: 62.0, weight: 600, align: Align::Center, color: Color::WHITE, wrap: false };
        self.painted_at(top, |p| p.text(name, p.area(), style))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_window_lies_in_the_largest_zone_and_another_one_is_in_the_hand() {
        let all =
            [rect(0.0, 0.0, 400.0, 1000.0), rect(410.0, 0.0, 900.0, 1000.0), rect(1320.0, 0.0, 400.0, 495.0)];
        assert_eq!(zones(&all), (0, Some(1)));
        assert_eq!(zones(&[all[1], all[0]]), (1, Some(0)));
        assert_eq!(zones(&all[..1]), (0, None));
        for zone in all {
            let r = held(zone, (1920.0, 1080.0));
            assert!(r.x >= 0.0 && r.right() <= 1920.0 && r.bottom() <= 1080.0, "{r:?}");
            assert!(r.x < zone.right() && zone.x < r.right(), "{r:?} is not over {zone:?}");
        }
    }
}
