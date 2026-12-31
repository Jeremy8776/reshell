//! Hands a path made with Direct2D to the compositor.
use reshell_skin::{Run, Step};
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

/// What a graph is made of, each run on its own. `k`: physical pixels for each of the skin.
pub fn runs_path(factory: &ID2D1Factory1, all: &[Run], closed: bool, k: f32) -> Result<CompositionPath> {
    let source: IGeometrySource2D = Source(runs(factory, all, closed, k)?).into();
    CompositionPath::Create(&source)
}

/// The same for Direct2D itself.
pub fn runs(factory: &ID2D1Factory1, all: &[Run], closed: bool, k: f32) -> Result<ID2D1Geometry> {
    let at = |p: (f32, f32)| Vector2 { X: p.0 * k, Y: p.1 * k };
    unsafe {
        let g = factory.cast::<ID2D1Factory>()?.CreatePathGeometry()?;
        let s = g.Open()?;
        for run in all {
            s.BeginFigure(
                at(run.from),
                if closed { D2D1_FIGURE_BEGIN_FILLED } else { D2D1_FIGURE_BEGIN_HOLLOW },
            );
            for step in &run.steps {
                match *step {
                    Step::Line(p) => s.AddLine(at(p)),
                    Step::Curve(a, b, c) => {
                        s.AddBezier(&D2D1_BEZIER_SEGMENT { point1: at(a), point2: at(b), point3: at(c) })
                    }
                }
            }
            s.EndFigure(if closed { D2D1_FIGURE_END_CLOSED } else { D2D1_FIGURE_END_OPEN });
        }
        s.Close()?;
        g.cast()
    }
}

/// Lines from point to point for Direct2D itself.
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

#[cfg(test)]
mod tests {
    use super::*;
    use smooth_compose::Gfx;
    use std::time::Instant;

    /// Whether the point is on it.
    fn has(g: &ID2D1Geometry, x: f32, y: f32) -> bool {
        unsafe { g.FillContainsPoint(Vector2 { X: x, Y: y }, None, 0.25).unwrap().as_bool() }
    }

    #[test]
    fn each_run_of_a_graph_is_a_figure_of_its_own() {
        let _queue = crate::ready().unwrap();
        let gfx = Gfx::new().unwrap();
        let bar = |x: f32| Run {
            from: (x, 0.0),
            steps: vec![Step::Line((x + 1.0, 0.0)), Step::Line((x + 1.0, 4.0)), Step::Line((x, 4.0))],
        };
        let g = runs(&gfx.factory, &[bar(0.0), bar(3.0)], true, 2.0).unwrap();
        assert!(has(&g, 1.0, 7.0) && has(&g, 7.0, 7.0));
        assert!(!has(&g, 4.0, 4.0), "the hole between them");
        assert!(!has(&g, 1.0, 9.0));
        // Nothing to show is no mistake.
        runs_path(&gfx.factory, &[], false, 1.0).unwrap();
    }

    /// What one new sample costs besides laying out the panel. The numbers in DECISIONS.md are from here.
    #[test]
    fn a_new_sample_costs_little() {
        let _queue = crate::ready().unwrap();
        let gfx = Gfx::new().unwrap();
        for keep in [60usize, 600] {
            let curve = |i: usize| {
                let (x, y) = (i as f32, (i * 37 % 40) as f32);
                Step::Curve((x - 0.6, y), (x - 0.4, y), (x, y))
            };
            let run = [Run { from: (0.0, 0.0), steps: (1..keep).map(curve).collect() }];
            let shape = gfx.compositor.CreatePathGeometry().unwrap();
            let from = Instant::now();
            for _ in 0..200 {
                shape.SetPath(&runs_path(&gfx.factory, &run, false, 1.5).unwrap()).unwrap();
            }
            let each = from.elapsed() / 200;
            println!("{keep} samples: {each:?}");
            assert!(each.as_millis() < 20);
        }
    }
}
