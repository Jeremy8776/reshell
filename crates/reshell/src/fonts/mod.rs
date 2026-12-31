//! The letters of one skin: the fonts that it brings, and text that needs more than the plain painter does.
//!
//! Invariants: plain text in a font of Windows goes to the plain painter and never gets here further than one question.
//! Nothing is read or made before a skin names a font or asks for such text. What sticks out of a part, such as a shadow,
//! changes no size.
//!
//! - `shape`: whether a file is a font at all.
//! - `own`: the fonts of a skin, in memory and for it alone.
//! - `setter`: measures and paints with DirectWrite.
//! - `soft`: shadows and outlines, from the pixels of the letters.
pub mod own;
mod setter;
pub mod shape;
mod soft;

use crate::paint;
use own::Own;
use reshell_skin::{Cast, Skin, Text, Typeface};
use setter::{Setter, Sheet, With};
use smooth_compose::{Bitmap, Gfx, Painter};
use smooth_shapes::color::Color;
use smooth_shapes::rect;
use std::cell::{Cell, OnceCell, RefCell};
use std::path::PathBuf;
use std::rc::Rc;

pub struct Lettering {
    /// The skin file.
    file: PathBuf,
    /// What the skin says about it has been looked at.
    known: Cell<bool>,
    base: RefCell<String>,
    /// The font for all of its text is one that it brings.
    brings: Cell<bool>,
    own: RefCell<Own>,
    /// The files that `own` was read from, each with its version. A skin changes far more often than its fonts.
    from: RefCell<Vec<(PathBuf, u64)>>,
    setter: OnceCell<Option<Setter>>,
}

/// What lies behind the letters of a text, from back to front, as masks without a colour. They begin `margin` pixels of
/// the skin left of and above the part, and the shadow is moved by `by` as well.
pub struct Under {
    pub margin: f32,
    pub by: (f32, f32),
    pub shadow: Option<Stencil>,
    pub outline: Option<Stencil>,
}

pub struct Stencil(soft::Mask);

impl Stencil {
    pub fn stained(&self, c: Color) -> Rc<Bitmap> {
        Bitmap::new(self.0.w as u32, self.0.h as u32, self.0.stained(c))
    }
}

/// Lay it from the corner on, pixel for pixel.
pub fn lay(p: &Painter, b: &Bitmap) {
    p.image_fit(b, rect(0.0, 0.0, b.w as f32 / p.scale, b.h as f32 / p.scale), 1.0);
}

impl Lettering {
    pub fn new(file: PathBuf) -> Lettering {
        Lettering {
            file,
            known: Cell::new(false),
            base: Default::default(),
            brings: Cell::new(false),
            own: Default::default(),
            from: Default::default(),
            setter: OnceCell::new(),
        }
    }

    fn setter(&self) -> Option<&Setter> {
        self.setter.get_or_init(|| Setter::new().ok()).as_ref()
    }

    /// The skin or one of its files is another one now.
    pub fn forget(&self) {
        self.known.set(false);
    }

    /// Before anything of this skin is measured or painted. Reads its fonts the first time, if it names any.
    pub fn follow(&self, skin: &Skin) {
        if self.known.replace(true) {
            return;
        }
        if let Some(Some(s)) = self.setter.get() {
            s.forget();
        }
        *self.base.borrow_mut() = skin.font.clone();
        let files = if skin.fonts().is_empty() { vec![] } else { own::versions(&self.file) };
        if *self.from.borrow() != files {
            let made = self.setter().filter(|_| !files.is_empty()).map(|s| Own::of(&self.file, &s.factory));
            *self.own.borrow_mut() = made.unwrap_or_default();
            *self.from.borrow_mut() = files;
        }
        self.brings.set(!skin.font.is_empty() && self.own.borrow().with(&skin.font).is_some());
    }

    /// The plain painter can do it.
    fn plain(&self, face: &Typeface) -> bool {
        face.plain() && !self.brings.get()
    }

    /// Width and height of a line.
    pub fn measure(&self, gfx: &Gfx, text: &str, size: f32, weight: u16, face: &Typeface) -> (f32, f32) {
        let Some(s) = (if self.plain(face) { None } else { self.setter() }) else {
            return gfx.shared.measure(text, size, weight, None);
        };
        let l =
            s.measure(text, size, weight, face, &With { own: &self.own.borrow(), base: &self.base.borrow() });
        (l.w, l.h)
    }

    pub fn text(&self, gfx: &Gfx, p: &mut Painter, t: &Text, ink: Color) {
        let plain = self.plain(&t.face) && t.spread.is_empty();
        let Some(s) = (if plain { None } else { self.setter() }) else {
            return paint::text(p, t, ink);
        };
        let on = Sheet { size: p.size, margin: 0.0, scale: p.scale };
        let made = s.letters(gfx, t, ink, on, &With { own: &self.own.borrow(), base: &self.base.borrow() });
        paint::typing(p, t, ink, |p| {
            if let Ok(Some((w, h, px))) = made {
                lay(p, &Bitmap::new(w, h, px));
            }
        });
    }

    /// The shadow and the outline of a text in a part of this size.
    pub fn under(&self, gfx: &Gfx, t: &Text, size: (f32, f32), scale: f32) -> Option<Under> {
        let Cast { x, y, blur } = t.shadow.unwrap_or(Cast { x: 0.0, y: 0.0, blur: 0.0 });
        let wide = t.outline.unwrap_or(0.0);
        if t.shadow.is_none() && t.outline.is_none() {
            return None;
        }
        // Whole pixels, so that it lies exactly behind the letters.
        let margin = ((1.5 * blur + wide + 2.0) * scale).ceil() / scale;
        let on = Sheet { size, margin, scale };
        let with = With { own: &self.own.borrow(), base: &self.base.borrow() };
        let letters = self.setter()?.mask(gfx, t, on, &with).ok()??;
        let outline = t.outline.map(|w| letters.grown(w * scale));
        let shadow = t.shadow.map(|c| outline.as_ref().unwrap_or(&letters).blurred(c.blur * scale));
        Some(Under { margin, by: (x, y), shadow: shadow.map(Stencil), outline: outline.map(Stencil) })
    }

    /// Every font that the skin names and that is nowhere to be found.
    pub fn missing(&self, skin: &Skin) -> Vec<String> {
        self.follow(skin);
        let (own, names) = (self.own.borrow(), skin.fonts());
        let there = |f: &&str| own.with(f).is_some() || self.setter().is_none_or(|s| s.installed(f));
        names.into_iter().filter(|f| !there(f)).map(String::from).collect()
    }

    /// What to say about one of them.
    pub fn lacks(font: &str) -> String {
        format!(
            "The font \"{font}\" is neither installed nor with the skin. The Windows font takes its place."
        )
    }

    /// The font files beside it that cannot be used, and why.
    pub fn bad(&self) -> Vec<String> {
        self.own.borrow().bad.clone()
    }

    /// Texts that were painted here since the last call and did not fit. The first call begins to collect them.
    pub fn cut(&self) -> Vec<String> {
        self.setter().map(Setter::cut).unwrap_or_default()
    }
}

/// The fonts that this skin names and that are not among these files. Whether Windows has them is another matter, and
/// can be different on every computer.
pub fn not_among(skin: &Skin, folders: &[Vec<(PathBuf, &[u8])>]) -> Vec<String> {
    let mut own = Own::default();
    if skin.fonts().is_empty()
        || !Setter::new().is_ok_and(|s| folders.iter().all(|f| own.add(&s.factory, f).is_ok()))
    {
        return vec![];
    }
    skin.fonts().into_iter().filter(|f| own.with(f).is_none()).map(String::from).collect()
}

#[cfg(test)]
mod tests;
