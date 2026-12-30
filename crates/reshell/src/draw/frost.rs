//! Frosted glass on the screen: what the compositor has to be told for `crate::frost`.
//!
//! Windows gives what is behind a window blurred already. All else follows the panel by formulas, so it costs nothing at rest.
use crate::frost::VIVID;
use reshell_skin::frost::Light;
use smooth_compose::effect::Effect;
use smooth_shapes::color::Color;
use windows::Foundation::{IPropertyValue, PropertyValue};
use windows::Graphics::Effects::*;
use windows::UI::Composition::*;
use windows::Win32::Foundation::E_INVALIDARG;
use windows::Win32::Graphics::Direct2D::{CLSID_D2D1GammaTransfer, CLSID_D2D1LinearTransfer};
use windows::Win32::System::WinRT::Graphics::Direct2D::*;
use windows::core::*;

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

#[derive(Clone, Copy)]
enum Value {
    Number(f32),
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
