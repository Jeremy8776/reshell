//! Paints the parts of an element, and measures text for the layout.
use reshell_oldbar::{Align, Measure, Part};
use smooth_compose::{Align as Side, Bitmap, Gfx, Painter, TextStyle};
use std::collections::HashMap;
use std::rc::Rc;

/// The newest icon of each window, with its version.
pub type Pictures = HashMap<u64, (u32, Rc<Bitmap>)>;

pub struct Fonts<'a>(pub &'a Gfx);

impl Measure for Fonts<'_> {
    fn line(&self, text: &str, size: f32, weight: u16) -> (f32, f32) {
        self.0.shared.measure(text, size, weight, None)
    }
}

pub fn paint(p: &mut Painter, parts: &[Part], pictures: &Pictures) {
    for part in parts {
        match part {
            Part::Text { text, rect, size, weight, color, align } => {
                let align = match align {
                    Align::Start => Side::Left,
                    Align::Center => Side::Center,
                    Align::End => Side::Right,
                };
                let style = TextStyle { size: *size, weight: *weight, align, color: *color, wrap: false };
                p.text(text, *rect, style);
            }
            Part::Fill { rect, radius, color } => p.fill(*rect, *radius, *color),
            Part::Ring { rect, width, value, color, track } => {
                let r = (rect.w.min(rect.h) - width) / 2.0;
                p.ring(rect.cx(), rect.cy(), r, *width, *value, *color, *track);
            }
            Part::Icon { app, rect, opacity, .. } => {
                if let Some((_, b)) = pictures.get(app) {
                    p.image_fit(b, *rect, *opacity);
                }
            }
        }
    }
}
