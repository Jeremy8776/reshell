//! The line around a panel that the person has chosen together with others, or that would be put together with the one in the
//! hand. It is Reshell's own and looks the same around every skin. It grows out of the edge of the panel.
use super::Ctx;
use super::drive::{N, Numbers};
use super::piece::CORNER;
use reshell_skin::Spring;
use windows::UI::Color;
use windows::UI::Composition::*;
use windows::core::*;

pub const SPRING: Spring = Spring::new(26.0, 0.7);
/// Between the panel and the line, and how wide that is, in pixels of the skin.
const AWAY: f32 = 3.0;
const WIDE: f32 = 2.5;
/// The blue of the grid. It can be told from almost any wallpaper.
const BLUE: Color = Color { A: 255, R: 74, G: 158, B: 255 };

/// Put one around the panel in this visual. `N::Ring` says how much of it is there.
pub fn ring(root: &ContainerVisual, nums: &Numbers, c: &Ctx) -> Result<ShapeVisual> {
    nums.also(&[N::Ring])?;
    let comp = &c.gfx.compositor;
    let (v, geo) = (comp.CreateShapeVisual()?, comp.CreateRoundedRectangleGeometry()?);
    let wide = (WIDE * c.scale).round().max(1.0);
    // How far the middle of the line is from the edge of the panel, and how much room the visual has around that.
    let out = format!("{} * p.rg", (AWAY * c.scale).round() + wide / 2.0);
    let room = ((AWAY + WIDE) * 2.0 * c.scale).ceil();
    nums.tie(&v, h!("Offset"), &format!("Vector3(p.x - {room}, p.y - {room}, 0)"))?;
    nums.tie(&v, h!("Size"), &format!("Vector2(Max(p.w, 0) + {0}, Max(p.h, 0) + {0})", 2.0 * room))?;
    nums.tie(&v, h!("Opacity"), "Clamp(p.rg, 0, 1)")?;
    nums.tie(&geo, h!("Offset"), &format!("Vector2({room} - {out}, {room} - {out})"))?;
    nums.tie(&geo, h!("Size"), &format!("Vector2(Max(p.w, 0) + 2 * {out}, Max(p.h, 0) + 2 * {out})"))?;
    nums.tie(&geo, h!("CornerRadius"), &format!("Vector2({CORNER} + {out}, {CORNER} + {out})"))?;
    let line = comp.CreateSpriteShapeWithGeometry(&geo)?;
    line.SetStrokeBrush(&comp.CreateColorBrushWithColor(BLUE)?)?;
    line.SetStrokeThickness(wide)?;
    v.Shapes()?.Append(&line)?;
    root.Children()?.InsertAtTop(&v)?;
    Ok(v)
}
