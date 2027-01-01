//! The pin on a widget that stays where it is. It is there while the mouse is on the widget, so one that can be dragged and one
//! that can not look different just when that matters. Whoever pulls at the widget all the same sees the pin swell.
//! It is Reshell's own and looks the same on every skin, and it is no button.
use super::Ctx;
use super::drive::{N, Numbers};
use super::piece::CORNER;
use reshell_skin::Spring;
use windows::UI::Color;
use windows::UI::Composition::*;
use windows::core::*;
use windows_numerics::Vector2;

/// It swings a little, so that it is seen when it swells.
pub const SPRING: Spring = Spring::new(24.0, 0.5);
/// Half of its width, in pixels of the skin.
const HALF: f32 = 10.0;
/// So far inside the corner its middle is at least. Otherwise it is in the middle of the round corner.
const INSIDE: f32 = 5.0;
/// Dark with a light line and a light pin, so it can be seen on light and dark panels. The blue line means chosen.
const GROUND: Color = Color { A: 255, R: 38, G: 42, B: 51 };
const LIGHT: Color = Color { A: 255, R: 255, G: 255, B: 255 };
const LINE: Color = Color { A: 110, R: 255, G: 255, B: 255 };

/// Put one on the panel in this visual. `N::Pin` says how large it is.
pub fn badge(root: &ContainerVisual, nums: &Numbers, c: &Ctx) -> Result<ShapeVisual> {
    nums.also(&[N::Pin])?;
    let (comp, k) = (&c.gfx.compositor, c.scale);
    let v = comp.CreateShapeVisual()?;
    let half = (HALF * k).round();
    let at = |x: f32, y: f32| Vector2 { X: half + x * k, Y: half + y * k };
    let inside = format!("Max({CORNER} * 0.293, {})", INSIDE * k);
    v.SetSize(Vector2 { X: 2.0 * half, Y: 2.0 * half })?;
    nums.tie(
        &v,
        h!("Offset"),
        &format!("Vector3(p.x + p.w - {inside} - {half}, p.y + {inside} - {half}, 0)"),
    )?;
    nums.tie(&v, h!("CenterPoint"), &format!("Vector3({half}, {half}, 0)"))?;
    nums.tie(&v, h!("Scale"), "Vector3(Max(p.pn, 0), Max(p.pn, 0), 1)")?;
    nums.tie(&v, h!("Opacity"), "Clamp(p.pn * 2, 0, 1)")?;
    let geo = comp.CreateEllipseGeometry()?;
    geo.SetCenter(at(0.0, 0.0))?;
    geo.SetRadius(Vector2 { X: (HALF - 1.0) * k, Y: (HALF - 1.0) * k })?;
    let ground = comp.CreateSpriteShapeWithGeometry(&geo)?;
    ground.SetFillBrush(&comp.CreateColorBrushWithColor(GROUND)?)?;
    ground.SetStrokeBrush(&comp.CreateColorBrushWithColor(LINE)?)?;
    ground.SetStrokeThickness(k)?;
    v.Shapes()?.Append(&ground)?;
    // A drawing pin that leans: its cap, its body, its collar and the needle. From where, to where, and how wide.
    let pin = comp.CreateContainerShape()?;
    pin.SetOffset(at(0.0, 0.0))?;
    pin.SetRotationAngleInDegrees(40.0)?;
    let parts = [
        ((-2.3, -4.9), (2.3, -4.9), 1.5),
        ((0.0, -4.5), (0.0, 0.0), 3.0),
        ((-3.3, 0.2), (3.3, 0.2), 1.5),
        ((0.0, 0.8), (0.0, 5.2), 1.1),
    ];
    for (from, to, wide) in parts {
        let line = comp.CreateLineGeometry()?;
        line.SetStart(Vector2 { X: from.0 * k, Y: from.1 * k })?;
        line.SetEnd(Vector2 { X: to.0 * k, Y: to.1 * k })?;
        let s = comp.CreateSpriteShapeWithGeometry(&line)?;
        s.SetStrokeBrush(&comp.CreateColorBrushWithColor(LIGHT)?)?;
        s.SetStrokeThickness(wide * k)?;
        if wide < 3.0 {
            s.SetStrokeStartCap(CompositionStrokeCap::Round)?;
            s.SetStrokeEndCap(CompositionStrokeCap::Round)?;
        }
        pin.Shapes()?.Append(&s)?;
    }
    v.Shapes()?.Append(&pin)?;
    root.Children()?.InsertAtTop(&v)?;
    Ok(v)
}
