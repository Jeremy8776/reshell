//! What a part shows inside its box. Text, symbols, icons and pictures are painted once and moved as they
//! are; rings, figures and graphs are lines that the compositor draws itself.
//!
//! Text is painted white and used as a stencil for its colour, so the colour can glide without painting.
//! Emoji have colours of their own, so text with any of them is painted as it is.
use super::drive::{C, N, Numbers, tone};
use super::{Ctx, Way, drawing, figure};
use crate::paint;
use reshell_skin::svg;
use reshell_skin::{Align, Art, Node};
use smooth_compose::glass::ui_color;
use smooth_compose::{Bitmap, Layer};
use smooth_shapes::color::Color;
use smooth_shapes::rect;
use std::cell::RefCell;
use std::collections::HashMap;
use std::io::Read;
use std::path::PathBuf;
use std::rc::Rc;
use windows::UI::Composition::*;
use windows::core::*;
use windows_numerics::Vector2;

/// Of a file without a picture, in its preview.
const ICON: (f32, f32) = (48.0, 48.0);

/// The pictures beside the skin file, read when they are first shown.
pub struct Images {
    folder: PathBuf,
    read: RefCell<HashMap<String, Option<Rc<Bitmap>>>>,
    /// Drawings, as `svg` has written them anew. They are painted for each size again.
    drawings: RefCell<HashMap<String, Option<Rc<str>>>>,
}

impl Images {
    pub fn new(folder: PathBuf) -> Images {
        Images { folder, read: RefCell::default(), drawings: RefCell::default() }
    }
    pub fn forget(&self) {
        self.read.borrow_mut().clear();
        self.drawings.borrow_mut().clear();
    }
    /// The drawing with this name, without anything in it that does not belong there. It is looked at here again: the file can
    /// be another one than it was when the skin was read.
    pub fn drawing(&self, name: &str) -> Option<Rc<str>> {
        let read = || {
            let mut bytes = vec![];
            let file = std::fs::File::open(self.folder.join(name)).ok()?;
            file.take(svg::MOST_DRAWING as u64 + 1).read_to_end(&mut bytes).ok()?;
            svg::drawing(&bytes).ok().map(Rc::from)
        };
        self.drawings.borrow_mut().entry(name.into()).or_insert_with(read).clone()
    }
    pub fn get(&self, name: &str) -> Option<Rc<Bitmap>> {
        let mut read = self.read.borrow_mut();
        read.entry(name.into()).or_insert_with(|| paint::picture(&self.folder.join(name))).clone()
    }
}

pub struct Shown {
    pub visual: Visual,
    kind: Kind,
}

enum Kind {
    Painted {
        layer: Layer,
        /// The colour laid over the stencil. `None` for what has colours of its own.
        mask: Option<CompositionMaskBrush>,
    },
    Line(CompositionSpriteShape),
}

/// Whether one can take over from the other without new visuals.
fn alike(a: &Art, b: &Art) -> bool {
    use Art::*;
    let painted = |x: &Art| {
        matches!(
            x,
            Text(_) | Symbol { .. } | Icon { .. } | Picture(_) | Drawing { .. } | Photo(_) | Preview { .. }
        )
    };
    if painted(a) && painted(b) {
        return stencil(a) == stencil(b);
    }
    match (a, b) {
        (Ring { from, sweep, .. }, Ring { from: f, sweep: s, .. }) => (from, sweep) == (f, s),
        // Another path in the same shape: that is all there is to do for a new sample.
        (Curve { line: l, .. }, Curve { line: m, .. }) => (*l > 0.0) == (*m > 0.0),
        (Figure { points: p, line: l }, Figure { points: q, line: m }) => (*l > 0.0) == (*m > 0.0) && p == q,
        _ => false,
    }
}

fn stencil(a: &Art) -> bool {
    match a {
        Art::Text(t) => !t.lines.iter().any(|l| l.0.chars().any(colourful)),
        Art::Symbol { .. } | Art::Drawing { tint: true, .. } => true,
        _ => false,
    }
}

/// Emoji, and the mark that turns an ordinary sign into one.
fn colourful(c: char) -> bool {
    matches!(c as u32, 0x1f000..=0x1faff | 0xfe0f | 0x2600..=0x27bf | 0x2b00..=0x2bff)
}

/// Bring what is shown up to date. Gives true when there is a new visual to put in place.
pub fn show(
    slot: &mut Option<Shown>,
    old: Option<&Node>,
    new: &Node,
    nums: &mut Numbers,
    way: Way,
    c: &Ctx,
) -> Result<bool> {
    // Windows lays the picture of a window over the panel, see `mirror`.
    if matches!(new.art, Art::None | Art::Window { .. }) {
        return Ok(slot.take().is_some());
    }
    let keep = slot.is_some() && old.is_some_and(|o| alike(&o.art, &new.art));
    let made = if keep { None } else { Some(make(new, nums, c)?) };
    let fresh = made.is_some();
    if let Some(m) = made {
        *slot = Some(m);
    }
    let Some(shown) = slot else { return Ok(false) };
    let old = old.filter(|_| !fresh);
    match &shown.kind {
        Kind::Painted { layer, mask } => {
            let own_colour = mask.is_none() && matches!(new.art, Art::Text(_));
            let same = old.is_some_and(|o| {
                (&o.art, o.rect.w, o.rect.h, o.sharp) == (&new.art, new.rect.w, new.rect.h, new.sharp)
                    && (!own_colour || o.look.ink == new.look.ink)
            });
            if !same || c.repaint || layer.stale() {
                let ink = if mask.is_some() { Color::WHITE } else { new.look.ink };
                let k = c.scale * new.sharp;
                let drawn = match &new.art {
                    Art::Drawing { file, tint } => c.images.drawing(file).and_then(|svg| {
                        let size = (new.rect.w * k, new.rect.h * k);
                        drawing::paint(c.gfx, &svg, size, tint.then_some(ink)).ok()
                    }),
                    _ => None,
                };
                layer.paint(new.rect.w, new.rect.h, k, |p| match &new.art {
                    Art::Text(t) => c.letters.text(c.gfx, p, t, ink),
                    Art::Symbol { symbol, size } => p.icon(*symbol, p.area(), *size, ink),
                    Art::Icon { app, .. } => {
                        if let Some((_, b)) = c.pictures.get(app) {
                            p.image_fit(b, p.area(), 1.0);
                        }
                    }
                    Art::Preview { file, ready, icon } => {
                        let of = if *ready { Some(*file) } else { icon.map(|i| i.0) };
                        let picture = of.and_then(|id| c.pictures.get(&id));
                        // Never larger than it is. The icon is as large as in a list.
                        let most = |b: &Bitmap| if *ready { (b.w as f32 / k, b.h as f32 / k) } else { ICON };
                        if let Some((_, b)) = picture {
                            let (a, (w, h)) = (p.area(), most(b));
                            p.image_fit(b, a.center(w.min(a.w), h.min(a.h)), 1.0);
                        }
                    }
                    Art::Photo(file) => {
                        if let Some(b) = c.images.get(file) {
                            paint::photo(p, &b, new.look.radius);
                        }
                    }
                    Art::Picture(name) => {
                        if let Some(b) = c.images.get(name) {
                            p.image_fit(&b, p.area(), 1.0);
                        }
                    }
                    Art::Drawing { .. } => {
                        if let Some(b) = &drawn {
                            // Pixel for pixel, unless it is so large that it was painted smaller.
                            let k = k.min(b.w as f32 / p.area().w.max(0.001));
                            p.image_fit(b, rect(0.0, 0.0, b.w as f32 / k, b.h as f32 / k), 1.0);
                        }
                    }
                    _ => {}
                })?;
                place(layer, mask, new, nums, c)?;
            }
            // New text of another size grows into place.
            let size = |n: &Node| match &n.art {
                Art::Text(t) => t.size,
                _ => 0.0,
            };
            let (was, is) = (old.map_or(0.0, size), size(new));
            if was > 0.0 && is > 0.0 && was != is && way.spring.is_some() {
                let from = nums.at(N::Grow, way.now) * was / is;
                nums.set(N::Grow, from, Way::jump(way.now))?;
                nums.set(N::Grow, 1.0, way)?;
            } else if fresh {
                nums.set(N::Grow, 1.0, Way::jump(way.now))?;
            }
        }
        Kind::Line(shape) => {
            if let Art::Ring { width, .. } = new.art {
                // The round ends would leave a dot when there is nothing to show.
                let t = format!("p.v < 0.004 ? 0.0 : {}", width * c.scale);
                nums.tie(shape, h!("StrokeThickness"), &t)?;
            }
            if let Art::Figure { line, .. } = new.art {
                shape.SetStrokeThickness(line * c.scale)?;
            }
            if let Art::Curve { runs, line } = &new.art
                && (c.repaint || old.is_none_or(|o| o.art != new.art))
            {
                let geo: CompositionPathGeometry = shape.Geometry()?.cast()?;
                geo.SetPath(&figure::runs_path(&c.gfx.factory, runs, *line <= 0.0, c.scale)?)?;
                shape.SetStrokeThickness(line * c.scale)?;
            }
        }
    }
    if let Art::Ring { value, .. } = new.art {
        nums.set(N::Value, value, if fresh { Way::jump(way.now) } else { way })?;
    }
    Ok(fresh)
}

fn make(new: &Node, nums: &Numbers, c: &Ctx) -> Result<Shown> {
    let comp = &c.gfx.compositor;
    let ink = || -> Result<CompositionColorBrush> {
        let b = comp.CreateColorBrushWithColor(ui_color(new.look.ink))?;
        nums.tie(&b, h!("Color"), &tone(C::Ink))?;
        Ok(b)
    };
    let k = c.scale;
    Ok(match &new.art {
        Art::Ring { .. } | Art::Figure { .. } | Art::Curve { .. } => {
            let v = comp.CreateShapeVisual()?;
            nums.tie(&v, h!("Size"), "Vector2(Max(p.w, 0), Max(p.h, 0))")?;
            let shape = if let Art::Figure { points, line } = &new.art {
                let px: Vec<_> = points.iter().map(|p| (p.0 * k, p.1 * k)).collect();
                let geo = comp.CreatePathGeometry()?;
                geo.SetPath(&figure::path(&c.gfx.factory, &px, *line <= 0.0)?)?;
                let shape = comp.CreateSpriteShapeWithGeometry(&geo)?;
                if *line > 0.0 {
                    shape.SetStrokeBrush(&ink()?)?
                } else {
                    shape.SetFillBrush(&ink()?)?
                }
                shape
            } else if let Art::Curve { line, .. } = &new.art {
                let shape = comp.CreateSpriteShapeWithGeometry(&comp.CreatePathGeometry()?)?;
                if *line > 0.0 {
                    shape.SetStrokeBrush(&ink()?)?;
                    shape.SetStrokeLineJoin(CompositionStrokeLineJoin::Round)?;
                    shape.SetStrokeStartCap(CompositionStrokeCap::Round)?;
                    shape.SetStrokeEndCap(CompositionStrokeCap::Round)?;
                } else {
                    shape.SetFillBrush(&ink()?)?;
                }
                shape
            } else {
                let Art::Ring { width, from, sweep, .. } = new.art else { unreachable!("one of the three") };
                let geo = comp.CreateEllipseGeometry()?;
                let r = format!("Max((Min(p.w, p.h) - {}) / 2, 0)", width * k);
                nums.tie(&geo, h!("Radius"), &format!("Vector2({r}, {r})"))?;
                nums.tie(&geo, h!("Center"), "Vector2(p.w / 2, p.h / 2)")?;
                // The part of the circle that is to be seen. An ellipse is drawn clockwise, so one that goes the other way
                // round grows from its end.
                let part = format!("Clamp(p.v, 0, 1) * {:?}", (sweep.abs() / 360.0).min(1.0));
                if sweep >= 0.0 {
                    nums.tie(&geo, h!("TrimEnd"), &part)?;
                } else {
                    nums.tie(&geo, h!("TrimStart"), &format!("1.0 - {part}"))?;
                }
                let shape = comp.CreateSpriteShapeWithGeometry(&geo)?;
                shape.SetStrokeBrush(&ink()?)?;
                shape.SetStrokeStartCap(CompositionStrokeCap::Round)?;
                shape.SetStrokeEndCap(CompositionStrokeCap::Round)?;
                // An ellipse begins on the right, a meter at the top.
                nums.tie(&shape, h!("CenterPoint"), "Vector2(p.w / 2, p.h / 2)")?;
                shape.SetRotationAngleInDegrees(from - 90.0)?;
                shape
            };
            v.Shapes()?.Append(&shape)?;
            Shown { visual: v.cast()?, kind: Kind::Line(shape) }
        }
        art => {
            let layer = c.gfx.layer()?;
            let mask = if stencil(art) {
                let m = comp.CreateMaskBrush()?;
                m.SetSource(&ink()?)?;
                Some(m)
            } else {
                None
            };
            Shown { visual: layer.visual.cast()?, kind: Kind::Painted { layer, mask } }
        }
    })
}

/// Put what was just painted in the box, which may still be on its way to the new size.
fn place(
    layer: &Layer,
    mask: &Option<CompositionMaskBrush>,
    n: &Node,
    nums: &Numbers,
    c: &Ctx,
) -> Result<()> {
    if let Some(m) = mask {
        m.SetMask(layer.brush())?;
        layer.visual.SetBrush(m)?;
    }
    let size = layer.visual.Size()?;
    let (w, h) = (size.X / n.sharp, size.Y / n.sharp);
    if n.sharp != 1.0 {
        layer.stretch()?;
        layer.visual.SetSize(Vector2 { X: w, Y: h })?;
    }
    hang(&layer.visual, n, (w, h), 0.0, nums, c.scale)
}

/// The same for what lies behind the letters and is this much larger on every side, in physical pixels.
pub(super) fn anchor(v: &ContainerVisual, n: &Node, margin: f32, nums: &Numbers, scale: f32) -> Result<()> {
    hang(v, n, ((n.rect.w * scale).ceil(), (n.rect.h * scale).ceil()), margin, nums, scale)
}

fn hang(
    v: &impl Interface,
    n: &Node,
    (w, h): (f32, f32),
    margin: f32,
    nums: &Numbers,
    scale: f32,
) -> Result<()> {
    // Text keeps to its side, everything else to the middle.
    let side = match &n.art {
        Art::Text(t) => match t.align {
            Align::At(x, _) => x,
            Align::Fill => 0.0,
        },
        _ => 0.5,
    };
    let (gw, gh) = ((n.rect.w * scale).round(), (n.rect.h * scale).round());
    let at = format!("Vector3((p.w - {gw}) * {side:?} - {margin:?}, (p.h - {gh}) * 0.5 - {margin:?}, 0)");
    nums.tie(v, h!("Offset"), &at)?;
    let middle = format!("Vector3({:?}, {:?}, 0)", w * side + margin, h / 2.0 + margin);
    nums.tie(v, h!("CenterPoint"), &middle)?;
    nums.tie(v, h!("Scale"), "Vector3(Max(p.g, 0), Max(p.g, 0), 1)")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn emoji_keep_their_colours() {
        assert!(colourful('🎈') && colourful('☀') && colourful('\u{fe0f}'));
        assert!(!"CPU 12% é – … £ € 中".chars().any(colourful));
    }
}
