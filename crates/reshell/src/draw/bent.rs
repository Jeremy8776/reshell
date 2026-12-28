//! Bent glass: the wallpaper behind a panel, pulled inwards at its edge as a thick rounded pane would do.
//!
//! The compositor offers no effect that moves pixels. So the edge is made of rings, one on top of the other, and each
//! shows the wallpaper a little less enlarged than the one outside it. All of it are formulas about the numbers of the panel,
//! so the glass follows a panel that moves or grows without any work of ours.
use super::drive::Numbers;
use super::piece::CORNER;
use crate::wallpaper::{COARSE, Wall};
use smooth_compose::Gfx;
use windows::UI::Composition::*;
use windows::core::*;

/// Enough that the steps between them do not show.
const RINGS: u8 = 12;
/// How wide the bent edge is, in pixels of the skin.
const DEPTH: f32 = 26.0;
/// From how much further in the outermost line of it takes its picture.
const PULL: f32 = 60.0;

/// `off` is where the usable part of the screen begins on the screen, in physical pixels.
pub fn fill(
    into: &ContainerVisual,
    wall: &Wall,
    off: (f32, f32),
    nums: &Numbers,
    gfx: &Gfx,
    k: f32,
) -> Result<()> {
    let comp = &gfx.compositor;
    let kids = into.Children()?;
    let surface = wall.layer.brush().Surface()?;
    for i in 0..=RINGS {
        let t = inwards(i);
        let (d, pull) = (t * DEPTH * k, pull(t) * PULL * k);
        let ring = comp.CreateSpriteVisual()?;
        let size = format!("Vector2(Max(p.w - {0}, 0), Max(p.h - {0}, 0))", 2.0 * d);
        nums.tie(&ring, h!("Offset"), &format!("Vector3(p.x + {d}, p.y + {d}, 0)"))?;
        nums.tie(&ring, h!("Size"), &size)?;
        let shape = comp.CreateRoundedRectangleGeometry()?;
        nums.tie(&shape, h!("Size"), &size)?;
        let corner = format!("Max({CORNER} - {d}, 0)");
        nums.tie(&shape, h!("CornerRadius"), &format!("Vector2({corner}, {corner})"))?;
        ring.SetClip(&comp.CreateGeometricClipWithGeometry(&shape)?)?;

        let brush = comp.CreateSurfaceBrushWithSurface(&surface)?;
        brush.SetStretch(CompositionStretch::None)?;
        brush.SetHorizontalAlignmentRatio(0.0)?;
        brush.SetVerticalAlignmentRatio(0.0)?;
        // How much of the panel's own length this ring shows. A small panel must not turn its picture around.
        let part = |long: &str| format!("Max(1 - {} / Max(p.{long}, 1), 0.2)", 2.0 * pull);
        let (sx, sy) = (part("w"), part("h"));
        nums.tie(&brush, h!("Scale"), &format!("Vector2({COARSE} / {sx}, {COARSE} / {sy})"))?;
        // The middle of the panel stays where it is, whatever the ring enlarges.
        let from = |at: &str, by: &str, long: &str, off: f32, s: &str| {
            format!("p.{long} / 2 - {d} - ({off} + p.{by} + p.{at} + p.{long} / 2) / {s}")
        };
        let (x, y) = (from("x", "dx", "w", off.0, &sx), from("y", "dy", "h", off.1, &sy));
        nums.tie(&brush, h!("Offset"), &format!("Vector2({x}, {y})"))?;
        ring.SetBrush(&brush)?;
        kids.InsertAtTop(&ring)?;
    }
    Ok(())
}

/// How far in a ring begins, from 0 to 1. Close together outside, where the edge is steep, so each step is as small
/// as the next.
fn inwards(ring: u8) -> f32 {
    (f32::from(ring) / f32::from(RINGS)).powi(2)
}

/// The slope of a round edge: steep outside, flat where the pane begins. From 1 to 0.
fn pull(t: f32) -> f32 {
    1.0 - (1.0 - (1.0 - t).powi(2)).max(0.0).sqrt()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_edge_is_steep_and_the_pane_is_flat() {
        assert_eq!((pull(0.0), pull(1.0)), (1.0, 0.0));
        let steps: Vec<f32> = (0..=RINGS).map(|i| pull(inwards(i))).collect();
        assert!(steps.windows(2).all(|w| w[0] > w[1]));
        assert!(pull(0.0) - pull(0.1) > 4.0 * (pull(0.5) - pull(0.6)));
        // No step between two rings is big enough to be seen as one.
        assert!(steps.windows(2).all(|w| w[0] - w[1] < 0.13));
    }
}
