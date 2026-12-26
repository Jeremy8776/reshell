//! The bar on one screen: two windows, one piece of glass, and a painted layer for each element.
//!
//! Two windows, because one has to show things outside the bar (shadow, overshooting springs) without
//! catching clicks there. Elements are painted only when their content changes. All movement runs in
//! the Windows compositor.
use crate::paint::{Pictures, paint};
use crate::screens::{Effects, Screen};
use crate::uia::Tree;
use crate::window::{self, Window};
use reshell_oldbar::{Backdrop as Behind, Edge, Element, Key, Rect, Scene, Skin, Spring, rect};
use smooth_compose::glass::{self, drive, fade};
use smooth_compose::parts::Frame;
use smooth_compose::{Backdrop, Gfx, Glass, GlassStyle, Layer, Shape};
use smooth_motion::Animated;
use smooth_shapes::color::{Color, Palette};
use std::rc::Rc;
use std::time::{Duration, Instant};
use windows::UI::Composition::Desktop::DesktopWindowTarget;
use windows::UI::Composition::*;
use windows::Win32::Foundation::RECT;
use windows::Win32::Graphics::Gdi::{CreateRoundRectRgn, SetWindowRgn};
use windows::Win32::System::WinRT::Composition::ICompositorDesktopInterop;
use windows::core::*;
use windows_numerics::{Vector2, Vector3};

/// Room beside the bar for its shadow and for springs that overshoot.
const SPILL: f32 = 56.0;
const APPEAR: Duration = Duration::from_millis(160);

pub struct Bar {
    pub screen: Screen,
    pub scene: Scene,
    gfx: Rc<Gfx>,
    show: Window,
    input: Window,
    _target: DesktopWindowTarget,
    glass: Glass,
    active: Frame,
    hover: Frame,
    shown: Vec<Shown>,
    /// The part of the screen our windows lie in, in physical pixels.
    strip: RECT,
    hidden: bool,
    placed: bool,
    /// The skin changed in ways a scene does not show, such as the roundness of the bar.
    restyled: bool,
    tree: Tree,
}

struct Shown {
    element: Element,
    layer: Layer,
    props: CompositionPropertySet,
    at: [Animated; 2],
}

/// What all bars need to know to show a scene.
pub struct Look<'a> {
    pub skin: &'a Skin,
    pub effects: Effects,
    pub pictures: &'a Pictures,
}

impl Look<'_> {
    fn spring(&self, s: Spring) -> Option<Spring> {
        self.effects.animation.then_some(s)
    }
    fn time(&self, d: Duration) -> Duration {
        if self.effects.animation { d } else { Duration::ZERO }
    }
}

/// Connect a window to a visual, so the compositor shows it there.
pub fn attach(gfx: &Gfx, w: &Window, root: &Visual) -> Result<DesktopWindowTarget> {
    let t =
        unsafe { gfx.compositor.cast::<ICompositorDesktopInterop>()?.CreateDesktopWindowTarget(w.0, false)? };
    t.SetRoot(root)?;
    Ok(t)
}

impl Bar {
    pub fn new(gfx: &Rc<Gfx>, screen: Screen) -> Result<Bar> {
        let (show, input) = (window::glass_window()?, window::input_window()?);
        let glass = Glass::new(gfx, (1.0, 1.0))?;
        let target = attach(gfx, &show, &glass.root.cast()?)?;
        let none = Color::BLACK.alpha(0.0);
        let active = Frame::new(gfx, (1.0, 1.0), 0.0, none)?;
        let hover = Frame::new(gfx, (1.0, 1.0), 0.0, none)?;
        for f in [&active, &hover] {
            glass.content.Children()?.InsertAtTop(&f.visual)?;
        }
        let tree = Tree::new(input.0);
        Ok(Bar {
            screen,
            scene: Scene::default(),
            gfx: gfx.clone(),
            show,
            input,
            _target: target,
            glass,
            active,
            hover,
            shown: vec![],
            strip: RECT::default(),
            hidden: false,
            placed: false,
            restyled: true,
            tree,
        })
    }

    pub fn is_input(&self, window: isize) -> bool {
        self.input.0.0 as isize == window
    }
    pub fn hidden(&self) -> bool {
        self.hidden
    }
    pub fn hide(&mut self, hidden: bool) {
        if self.hidden != hidden {
            self.hidden = hidden;
            window::show(&self.show, !hidden);
            window::show(&self.input, !hidden);
        }
    }

    /// From a point in the input window to the coordinates of the scene.
    pub fn to_scene(&self, x: i32, y: i32) -> (f32, f32) {
        let p = self.scene.panel;
        (p.x + x as f32 / self.screen.scale, p.y + y as f32 / self.screen.scale)
    }

    /// The colours and materials of the skin.
    pub fn style(&mut self, look: &Look) -> Result<()> {
        self.restyled = true;
        let b = &look.skin.bar;
        let (top, bottom) = b.background;
        let mut p = Palette::new(top.luminance() < 0.4, top.alpha(1.0), 0.7);
        (p.tint, p.rim) = ((top, bottom), b.border);
        let backdrop = match (b.backdrop, look.effects.transparency) {
            (Behind::Blur, true) => Backdrop::Live,
            // Windows is set to show no transparency: the background colour, solid.
            (Behind::Blur, false) => {
                p.solid = top.alpha(1.0);
                Backdrop::Solid
            }
            (Behind::None, _) => {
                p.solid = Color::BLACK.alpha(0.0);
                Backdrop::Solid
            }
        };
        let s = GlassStyle::new(&self.gfx, backdrop, self.screen.scale, b.shadow)?;
        self.glass.style(&s, &p)?;
        if let Some(a) = look.skin.apps() {
            self.active.color(&self.gfx, a.active)?;
            self.hover.color(&self.gfx, a.hover)?;
        }
        Ok(())
    }

    /// Show a scene. Paints what has new content, moves what has a new place and leaves the rest.
    pub fn apply(&mut self, scene: Scene, look: &Look) -> Result<()> {
        if !std::mem::take(&mut self.restyled) && scene == self.scene {
            return Ok(());
        }
        let jumped = self.make_room(&scene, look.skin.bar.edge)?;
        let springs = &look.skin.springs;
        let first = !self.placed;
        let on = |s| look.spring(s).filter(|_| !first && !jumped);
        let k = self.screen.scale;

        let panel = self.px(scene.panel);
        let radius = (look.skin.bar.radius.min(scene.panel.w / 2.0).min(scene.panel.h / 2.0) * k).round();
        self.glass.move_to(Shape { rect: panel, radius }, on(springs.bar))?;
        self.catch_mouse(panel, radius)?;

        let mut before = std::mem::take(&mut self.shown);
        for e in &scene.elements {
            let old = before.iter().position(|s| s.element.key == e.key).map(|i| before.swap_remove(i));
            let to = self.px(e.rect);
            let fresh = old.is_none();
            let mut s = match old {
                Some(s) => s,
                None => self.add(e)?,
            };
            if fresh || s.layer.stale() || e.needs_paint(&s.element) {
                s.layer.paint(e.rect.w, e.rect.h, k, |p| paint(p, &e.parts, look.pictures))?;
                let size = s.layer.visual.Size()?;
                s.layer.visual.SetCenterPoint(Vector3 { X: size.X / 2.0, Y: size.Y / 2.0, Z: 0.0 })?;
            }
            let spring = on(springs.items).filter(|_| !fresh);
            let now = Instant::now();
            for (i, (name, v)) in [(h!("x"), to.x), (h!("y"), to.y)].into_iter().enumerate() {
                if s.at[i].target() != v || (spring.is_none() && !s.at[i].settled(now)) {
                    drive(&self.gfx.compositor, &s.props, name, &mut s.at[i], v, spring, now)?;
                }
            }
            if fresh && !first {
                fade(&s.layer.visual, Some(0.0), 1.0, look.time(APPEAR), Duration::ZERO)?;
            }
            s.element = e.clone();
            self.shown.push(s);
        }
        for gone in before {
            self.glass.content.Children()?.Remove(&gone.layer.visual)?;
        }

        if jumped {
            self.active.hide(Duration::ZERO)?;
            self.hover.hide(Duration::ZERO)?;
        }
        self.scene = scene;
        self.highlight(&self.active, self.scene.active.as_ref(), look)?;
        self.tree.update(&self.scene, |r| self.on_screen(r));
        if first {
            self.placed = true;
            self.glass.show()?;
            window::show(&self.show, !self.hidden);
            window::show(&self.input, !self.hidden);
        }
        Ok(())
    }

    /// Everything has to be painted again after the graphics device was replaced.
    pub fn forget(&mut self) {
        self.scene = Scene::default();
    }

    /// Let the highlight glide to the element under the pointer.
    pub fn hover(&self, key: Option<&Key>, look: &Look) -> Result<()> {
        self.highlight(&self.hover, key, look)
    }

    fn highlight(&self, f: &Frame, key: Option<&Key>, look: &Look) -> Result<()> {
        let to = key.and_then(|k| self.scene.find(k)).zip(look.skin.apps());
        match to {
            Some((e, a)) => {
                let spring = look.spring(look.skin.springs.highlight);
                f.go(self.px(e.rect), a.radius * self.screen.scale, spring, look.time(APPEAR))
            }
            None => f.hide(look.time(APPEAR)),
        }
    }

    /// Give way under the finger, and come back.
    pub fn press(&self, key: &Key, down: bool, look: &Look) -> Result<()> {
        let Some(s) = self.shown.iter().find(|s| s.element.key == *key) else { return Ok(()) };
        let spring = look.spring(look.skin.springs.press);
        glass::scale(&s.layer.visual, None, if down { 0.86 } else { 1.0 }, spring, Duration::ZERO)
    }

    fn add(&self, e: &Element) -> Result<Shown> {
        let layer = self.gfx.layer()?;
        let props = self.gfx.compositor.CreatePropertySet()?;
        props.InsertScalar(h!("x"), 0.0)?;
        props.InsertScalar(h!("y"), 0.0)?;
        let at = self.gfx.compositor.CreateExpressionAnimationWithExpression(h!("Vector3(p.x, p.y, 0)"))?;
        at.SetReferenceParameter(h!("p"), &props)?;
        layer.visual.StartAnimation(h!("Offset"), &at)?;
        self.glass.content.Children()?.InsertAtTop(&layer.visual)?;
        Ok(Shown { element: e.clone(), layer, props, at: [Animated::new(f32::NAN); 2] })
    }

    /// Lay the windows along the edge. Returns true when they moved, so everything has to jump.
    fn make_room(&mut self, scene: &Scene, edge: Edge) -> Result<bool> {
        let w = self.screen.work;
        let p = scene.panel;
        let px = |v: f32| (v * self.screen.scale).ceil() as i32;
        let mut r = w;
        match edge {
            Edge::Top => r.bottom = w.bottom.min(w.top + px(p.bottom() + SPILL)),
            Edge::Left => r.right = w.right.min(w.left + px(p.right() + SPILL)),
            Edge::Bottom => r.top = w.top.max(w.top + px(p.y - SPILL)),
            Edge::Right => r.left = w.left.max(w.left + px(p.x - SPILL)),
        }
        // A strip that is a little too large does no harm; one that follows every change does.
        let s = self.strip;
        let fits = s.left <= r.left && s.top <= r.top && s.right >= r.right && s.bottom >= r.bottom;
        let spare = (r.left - s.left) + (r.top - s.top) + (s.right - r.right) + (s.bottom - r.bottom);
        let same_edge = [
            (Edge::Top, s.top == w.top && s.bottom < w.bottom),
            (Edge::Left, s.left == w.left && s.right < w.right),
            (Edge::Bottom, s.bottom == w.bottom && s.top > w.top),
            (Edge::Right, s.right == w.right && s.left > w.left),
        ];
        if fits && spare <= px(120.0) && same_edge.contains(&(edge, true)) {
            return Ok(false);
        }
        self.strip = r;
        let (wide, high) = (r.right - r.left, r.bottom - r.top);
        window::place(&self.show, r.left, r.top, wide, high)?;
        let (w, h) = (wide as f32, high as f32);
        self.glass.resize_overlay(w, h)?;
        for f in [&self.active, &self.hover] {
            f.visual.SetSize(Vector2 { X: w, Y: h })?;
        }
        Ok(true)
    }

    /// Give the input window the place and the shape of the bar.
    fn catch_mouse(&self, panel: Rect, radius: f32) -> Result<()> {
        let (w, h) = (panel.w as i32, panel.h as i32);
        let (x, y) = (self.strip.left + panel.x as i32, self.strip.top + panel.y as i32);
        window::place(&self.input, x, y, w, h)?;
        let d = (radius * 2.0) as i32;
        // Windows owns the region from here on.
        unsafe { SetWindowRgn(self.input.0, Some(CreateRoundRectRgn(0, 0, w + 1, h + 1, d, d)), false) };
        Ok(())
    }

    /// From the coordinates of the scene to whole pixels of the strip.
    fn px(&self, r: Rect) -> Rect {
        let k = self.screen.scale;
        let (dx, dy) = (self.screen.work.left - self.strip.left, self.screen.work.top - self.strip.top);
        rect(
            (r.x * k).round() + dx as f32,
            (r.y * k).round() + dy as f32,
            (r.w * k).round(),
            (r.h * k).round(),
        )
    }
    fn on_screen(&self, r: Rect) -> Rect {
        self.px(r).offset(self.strip.left as f32, self.strip.top as f32)
    }
}
