//! Hands a path made with Direct2D to the compositor.
use windows::Graphics::{IGeometrySource2D, IGeometrySource2D_Impl};
use windows::UI::Composition::CompositionPath;
use windows::Win32::Foundation::E_NOTIMPL;
use windows::Win32::Graphics::Direct2D::Common::*;
use windows::Win32::Graphics::Direct2D::*;
use windows::Win32::System::WinRT::Graphics::Direct2D::*;
use windows::core::*;
use windows_numerics::Vector2;

#[implement(IGeometrySource2D, IGeometrySource2DInterop)]
struct Source(ID2D1Geometry);

impl IGeometrySource2D_Impl for Source_Impl {}
impl IGeometrySource2DInterop_Impl for Source_Impl {
    fn GetGeometry(&self) -> Result<ID2D1Geometry> {
        Ok(self.0.clone())
    }
    fn TryGetGeometryUsingFactory(&self, _: Ref<ID2D1Factory>) -> Result<ID2D1Geometry> {
        Err(E_NOTIMPL.into())
    }
}

/// Lines from point to point, in physical pixels. A closed one can be filled.
pub fn path(factory: &ID2D1Factory1, points: &[(f32, f32)], closed: bool) -> Result<CompositionPath> {
    let source: IGeometrySource2D = Source(lines(factory, points, closed)?).into();
    CompositionPath::Create(&source)
}

/// The same for Direct2D itself.
pub fn lines(factory: &ID2D1Factory1, points: &[(f32, f32)], closed: bool) -> Result<ID2D1Geometry> {
    let at = |p: &(f32, f32)| Vector2 { X: p.0, Y: p.1 };
    unsafe {
        let g = factory.cast::<ID2D1Factory>()?.CreatePathGeometry()?;
        let s = g.Open()?;
        if let Some((first, rest)) = points.split_first() {
            let begin = if closed { D2D1_FIGURE_BEGIN_FILLED } else { D2D1_FIGURE_BEGIN_HOLLOW };
            s.BeginFigure(at(first), begin);
            s.AddLines(&rest.iter().map(at).collect::<Vec<_>>());
            s.EndFigure(if closed { D2D1_FIGURE_END_CLOSED } else { D2D1_FIGURE_END_OPEN });
        }
        s.Close()?;
        g.cast()
    }
}
