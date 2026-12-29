//! Pulling the edge of a side in a panel (`pull = true`), such as the list of the control panel. What a side gets is worked
//! out by the skin engine for each picture; this is only what the person wants. For the keyboard and for screen readers the
//! edge counts as a slider: see `dials.rs`.
use crate::app::App;
use crate::hand::Hold;
use reshell_skin::{Num, Seam, Size, seam, within};
use std::time::Instant;

/// The edge that the mouse holds.
pub struct Widen {
    pub key: String,
    seam: Seam,
    /// The mouse when it went down, in physical pixels, and the width then, in those of the skin.
    from: i32,
    start: f32,
    /// So much wider for each pixel to the right.
    by: f32,
}

impl App {
    /// The edge of a side with this key, and how wide that side is on the screen now.
    pub fn seam(&self, key: &str) -> Option<(Seam, f32)> {
        let seam = seam(self.desk.live.skin(), key)?;
        let v = self.desk.views.iter().find(|v| within(key, &v.key))?;
        let mut width = None;
        v.scene.as_ref()?.body.walk(&mut |n| {
            if n.part == Some(seam.part) {
                width.get_or_insert(n.touch.w);
            }
        });
        Some((seam, width?))
    }

    /// Make this side so wide. The room in its row may leave it less.
    pub fn widen(&mut self, s: &Seam, width: f32) {
        let width = s.within(width).round();
        if self.desk.session.widths.insert(s.name.clone(), width) != Some(width) {
            self.desk.changed = true;
        }
    }

    /// The mouse goes down. False: not at such an edge. The second click of two brings back the width of the skin.
    pub fn take_side(&mut self, view: usize, key: &str, x: i32) -> bool {
        let Some((seam, start)) = self.seam(key) else { return false };
        if self.files.twice(key, Instant::now()) {
            if let Some(Size::Is(Num::Is(w))) = self.desk.live.skin().parts[seam.part].base.width {
                self.widen(&seam, w);
            }
            return true;
        }
        let v = &self.desk.views[view];
        // The side is at the left of its edge, or at the right of it.
        let mut left = true;
        if let Some(s) = &v.scene {
            let edge = s.body.find(key).map_or(0.0, |n| n.touch.cx());
            s.body.walk(&mut |n| {
                if n.part == Some(seam.part) {
                    left = n.touch.cx() < edge;
                }
            });
        }
        let by = if left { 1.0 } else { -1.0 } / v.screen.scale;
        self.desk.hold = Hold::Side(Box::new(Widen { key: key.into(), seam, from: x, start, by }));
        true
    }

    /// The mouse moves. False: it holds no such edge.
    pub fn pull_side(&mut self, x: i32) -> bool {
        let Hold::Side(w) = &self.desk.hold else { return false };
        let (seam, to) = (w.seam.clone(), w.start + (x - w.from) as f32 * w.by);
        self.widen(&seam, to);
        true
    }

    /// What there was no room for is not kept, or the next pull would seem to do nothing at first.
    pub fn leave_side(&mut self, w: &Widen) {
        if let Some((seam, width)) = self.seam(&w.key) {
            self.widen(&seam, width);
        }
    }
}
