//! Frosted glass on the screen: what the compositor has to be told for `crate::frost`.
//!
//! Windows gives what is behind a window blurred already. All else follows the panel by formulas, so it costs nothing at rest.
use super::Ctx;
use super::drive::Numbers;
use super::neck;
use super::piece::border;
use crate::frost::{ACROSS, GRAIN, VIVID, grain, lines};
use reshell_skin::frost::Light;
use smooth_compose::effect::Effect;
use smooth_compose::glass::ui_color;
use smooth_compose::{Bitmap, Layer};
use smooth_shapes::color::Color;
use windows::Foundation::{IPropertyValue, PropertyValue};
use windows::Graphics::Effects::*;
use windows::UI::Composition::*;
use windows::Win32::Foundation::E_INVALIDARG;
use windows::Win32::Graphics::Direct2D::{
    CLSID_D2D1Border, CLSID_D2D1GammaTransfer, CLSID_D2D1LinearTransfer, D2D1_BORDER_EDGE_MODE_WRAP,
};
use windows::Win32::System::WinRT::Graphics::Direct2D::*;
use windows::core::*;
use windows_numerics::Vector2;

/// What is behind the window, with stronger colours, and its light evened for a tint of this colour.
pub fn behind(comp: &Compositor, tint: Color) -> Result<CompositionEffectBrush> {
    let from = CompositionEffectSourceParameter::Create(h!("behind"))?;
    // One step takes at most a factor of 2.
    let half = Effect::saturation(from.cast()?, VIVID.sqrt());
    let full = Effect::saturation(half.cast()?, VIVID.sqrt());
    let brush =
        comp.CreateEffectFactory(&evened(kept(full.cast()?).cast()?, Light::behind(tint)))?.CreateBrush()?;
    brush.SetSourceParameter(h!("behind"), &comp.CreateHostBackdropBrush()?)?;
    Ok(brush)
}

/// The grain, side by side all over what holds it. The layer has the picture and must live as long.
pub fn dust(c: &Ctx) -> Result<(SpriteVisual, Layer)> {
    let comp = &c.gfx.compositor;
    let layer = c.gfx.layer()?;
    let picture = Bitmap::new(GRAIN, GRAIN, grain());
    layer.paint(GRAIN as f32, GRAIN as f32, 1.0, |p| p.image(&picture, p.area(), 0.0, 1.0))?;
    let from = CompositionEffectSourceParameter::Create(h!("grain"))?;
    let brush = comp.CreateEffectFactory(&side_by_side(from.cast()?))?.CreateBrush()?;
    brush.SetSourceParameter(h!("grain"), layer.brush())?;
    let all = comp.CreateSpriteVisual()?;
    all.SetRelativeSizeAdjustment(Vector2 { X: 1.0, Y: 1.0 })?;
    all.SetBrush(&brush)?;
    Ok((all, layer))
}

/// The light in the edge of a panel, as shapes of this visual.
pub fn shine(on: &ShapeVisual, upright: bool, c: &Ctx, nums: &Numbers) -> Result<()> {
    let comp = &c.gfx.compositor;
    let shapes = on.Shapes()?;
    shapes.Clear()?;
    for (i, (wide, opaque)) in lines().enumerate() {
        let geo = comp.CreateRoundedRectangleGeometry()?;
        let line = comp.CreateSpriteShapeWithGeometry(&geo)?;
        let light = comp.CreateLinearGradientBrush()?;
        light.SetStartPoint(Vector2 { X: 0.0, Y: 0.0 })?;
        light.SetEndPoint(Vector2 { X: 1.0, Y: 1.0 })?;
        for (at, much) in [0.0, 0.5, 1.0].into_iter().zip(ACROSS) {
            let tone = ui_color(Color::WHITE.alpha(opaque * much));
            light.ColorStops()?.Append(&comp.CreateColorGradientStopWithOffsetAndColor(at, tone)?)?;
        }
        line.SetStrokeBrush(&light)?;
        shapes.Append(&line)?;
        let wide = wide * c.scale;
        border(on, i as u32, wide, nums)?;
        // The place is in the geometry, which can go on over an end where another bar is joined.
        line.SetOffset(Vector2::default())?;
        neck::go_on(&geo, "Vector2(0, 0)", upright, wide, nums)?;
    }
    Ok(())
}

/// Never below 0 or above 1. A strong colour goes beyond both, and the compositor does not cut it off from one effect to the next. The
/// evened light would then be brighter than `Light::ends` says.
fn kept(source: IGraphicsEffectSource) -> IGraphicsEffect {
    let same = [Value::Number(0.0), Value::Number(1.0), Value::Flag(false)];
    let mut values = [same; 4].concat();
    values.push(Value::Flag(true));
    Other { id: CLSID_D2D1LinearTransfer, values, source }.into()
}
fn evened(source: IGraphicsEffectSource, l: Light) -> IGraphicsEffect {
    let one = [Value::Number(l.much), Value::Number(l.power), Value::Number(l.add), Value::Flag(false)];
    let opaque = [Value::Number(1.0), Value::Number(1.0), Value::Number(0.0), Value::Flag(true)];
    let mut values = [one, one, one, opaque].concat();
    values.push(Value::Flag(true));
    Other { id: CLSID_D2D1GammaTransfer, values, source }.into()
}
fn side_by_side(source: IGraphicsEffectSource) -> IGraphicsEffect {
    let wrap = Value::Choice(D2D1_BORDER_EDGE_MODE_WRAP.0 as u32);
    Other { id: CLSID_D2D1Border, values: vec![wrap, wrap], source }.into()
}

#[derive(Clone, Copy)]
enum Value {
    Number(f32),
    Choice(u32),
    Flag(bool),
}

/// An effect of Direct2D that `smooth_compose` does not have. The values are in the order in which Direct2D counts them.
#[implement(IGraphicsEffect, IGraphicsEffectSource, IGraphicsEffectD2D1Interop)]
struct Other {
    id: GUID,
    values: Vec<Value>,
    source: IGraphicsEffectSource,
}

impl IGraphicsEffect_Impl for Other_Impl {
    fn Name(&self) -> Result<HSTRING> {
        Ok(HSTRING::new())
    }
    fn SetName(&self, _: &HSTRING) -> Result<()> {
        Ok(())
    }
}
impl IGraphicsEffectSource_Impl for Other_Impl {}
impl IGraphicsEffectD2D1Interop_Impl for Other_Impl {
    fn GetEffectId(&self) -> Result<GUID> {
        Ok(self.id)
    }
    fn GetNamedPropertyMapping(
        &self,
        _: &PCWSTR,
        _: *mut u32,
        _: *mut GRAPHICS_EFFECT_PROPERTY_MAPPING,
    ) -> Result<()> {
        Err(E_INVALIDARG.into())
    }
    fn GetPropertyCount(&self) -> Result<u32> {
        Ok(self.values.len() as u32)
    }
    fn GetProperty(&self, i: u32) -> Result<IPropertyValue> {
        match self.values.get(i as usize) {
            Some(Value::Number(v)) => PropertyValue::CreateSingle(*v)?.cast(),
            Some(Value::Choice(v)) => PropertyValue::CreateUInt32(*v)?.cast(),
            Some(Value::Flag(v)) => PropertyValue::CreateBoolean(*v)?.cast(),
            None => Err(E_INVALIDARG.into()),
        }
    }
    fn GetSource(&self, _: u32) -> Result<IGraphicsEffectSource> {
        Ok(self.source.clone())
    }
    fn GetSourceCount(&self) -> Result<u32> {
        Ok(1)
    }
}
