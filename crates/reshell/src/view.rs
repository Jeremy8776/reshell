//! A panel on one screen: a window that shows it and lets the mouse through, and a window without any
//! picture that has the shape of the panel and takes the mouse. So shadows and springs that go too far
//! never catch a click.
use crate::carry::pad::Pad;
use crate::draw::{Ctx, Lies, Sheet, Spot};
use crate::mirror::Mirrors;
use crate::preview::Sights;
use crate::room::{self, Shape, with_room};
use crate::screens::Screen;
use crate::strip;
use crate::uia::Tree;
use crate::window::{self, Window};
use reshell_skin::flight::Flight;
use reshell_skin::{Art, Edge, Layer, Node, Panel, Rect, Scene};
use smooth_compose::Gfx;
use std::time::{Duration, Instant};
use windows::UI::Composition::Desktop::DesktopWindowTarget;
use windows::UI::Composition::*;
use windows::Win32::Foundation::RECT;
use windows::Win32::System::WinRT::Composition::ICompositorDesktopInterop;
use windows::core::*;
use windows_numerics::Vector3;

/// A little more than needed, so that not every small change makes the strip grow.
const SPARE: f32 = 24.0;
/// How often the window that takes the mouse catches up with a panel that flies.
const FOLLOW: Duration = Duration::from_millis(16);
/// How often the pictures of windows do so. Windows rounds it up to a sixtieth of a second.
const FOLLOW_PICTURES: Duration = Duration::from_millis(10);

/// Who gets what the mouse does on a panel.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Taker {
    /// The panel itself.
    Panel,
    /// It has a button on the taskbar as well. `files`: and is the window for folders.
    Framed { files: bool },
    /// What is below. See `through.rs`.
    Nobody,
}

pub struct View {
    /// Panel and screen, as in the scene.
    pub key: String,
    pub panel: usize,
    pub screen: Screen,
    pub scene: Option<Scene>,
    layer: Layer,
    /// An ordinary window. A full-screen program lies above it, so it does not have to go.
    pub window: bool,
    /// The mouse goes through it. Its window for the mouse is there all the same, because screen readers find the panel in it.
    pub through: bool,
    /// What its button on the taskbar says.
    title: String,
    /// Before its window, so it goes first.
    pub pad: Pad,
    show: Window,
    input: Window,
    _target: DesktopWindowTarget,
    /// Keeps the usable part of the screen in place when the strip gets another size.
    origin: ContainerVisual,
    sheet: Sheet,
    /// The live pictures of windows in it.
    mirrors: Mirrors,
    /// The files that somebody looks into in it.
    pub sights: Sights,
    depth: f32,
    strip: Option<RECT>,
    /// What takes the mouse now, in physical pixels.
    shape: Shape,
    /// The mouse is on it, so that may be a little more than the panel. See `room.rs`.
    pub under_mouse: bool,
    /// It is.
    roomy: bool,
    /// The panel was carried away from the window that takes the mouse.
    behind: bool,
    /// Something of it is to be seen, unless a full-screen program covers the screen.
    shown: bool,
    /// Not on its way out.
    open: bool,
    covered: bool,
    /// It opened from an ordinary window, such as a menu of files. That may lie over a full-screen program, and so may this.
    pub from_window: bool,
    /// Only its button on the taskbar is there.
    minimised: bool,
    /// It has come up since the skin editor looked the last time. See `own/room.rs`.
    pub fresh: bool,
    /// Its place was not known yet when it came up, and nobody has seen it there. It opens once more, from its new place.
    pub anew: bool,
    /// When it came up the last time.
    pub since: Instant,
    /// It has just grown together with another bar. See `merged.rs`.
    pub grown: bool,
    /// The ends at which it still does.
    pub closing: [bool; 2],
    /// When the next part that leaves is gone.
    sweep: Option<Instant>,
    tree: Tree,
}

/// Connect a window to a visual, so the compositor shows it there.
pub fn attach(gfx: &Gfx, w: &Window, root: &Visual, top: bool) -> Result<DesktopWindowTarget> {
    let t =
        unsafe { gfx.compositor.cast::<ICompositorDesktopInterop>()?.CreateDesktopWindowTarget(w.0, top)? };
    t.SetRoot(root)?;
    Ok(t)
}

impl View {
    pub fn new(
        key: String,
        panel: usize,
        layer: Layer,
        taker: Taker,
        screen: Screen,
        c: &Ctx,
    ) -> Result<View> {
        let show = window::glass_window(layer)?;
        let input = match taker {
            Taker::Framed { files } => window::frame_window(layer, files)?,
            Taker::Panel => window::input_window(layer)?,
            Taker::Nobody => window::silent_window(layer)?,
        };
        let sheet = Sheet::new(c)?;
        let origin = c.gfx.compositor.CreateContainerVisual()?;
        origin.Children()?.InsertAtTop(&sheet.root)?;
        let target = attach(c.gfx, &show, &origin.cast()?, false)?;
        let (tree, mirrors) = (Tree::new(input.0), Mirrors::new(show.0));
        Ok(View {
            key,
            panel,
            screen,
            scene: None,
            layer,
            window: false,
            through: taker == Taker::Nobody,
            title: String::new(),
            pad: Pad::new(input.0),
            show,
            input,
            _target: target,
            origin,
            sheet,
            mirrors,
            sights: Sights::default(),
            depth: 0.0,
            strip: None,
            shape: vec![],
            under_mouse: false,
            roomy: false,
            behind: false,
            shown: false,
            open: false,
            covered: false,
            from_window: false,
            minimised: false,
            fresh: false,
            anew: false,
            since: c.now,
            grown: false,
            closing: [false; 2],
            sweep: None,
            tree,
        })
    }

    pub fn is_input(&self, window: isize) -> bool {
        self.input.0.0 as isize == window
    }
    pub fn input(&self) -> &Window {
        &self.input
    }
    pub fn layer(&self) -> Layer {
        self.layer
    }
    /// To be seen, or on its way out.
    pub fn shown(&self) -> bool {
        self.shown
    }
    pub fn covered(&self) -> bool {
        self.covered
    }
    pub fn cover(&mut self, covered: bool) {
        let covered = covered && !self.window && !self.from_window;
        if self.covered != covered {
            self.covered = covered;
            self.windows(self.shown && !covered);
            if !covered {
                self.follow_windows(Instant::now(), false);
            }
        }
    }
    fn windows(&mut self, on: bool) {
        if !on {
            self.sights.hide();
        }
        // Showing it would bring it back.
        if on && self.minimised {
            return;
        }
        for w in [&self.show, &self.input] {
            window::show(w, on);
            if on {
                window::lift(w, self.layer);
            }
        }
    }
    /// Windows has minimised the one that takes the mouse, or brought it back. The other one follows.
    /// True: it has to be put in place again.
    pub fn minimised(&mut self, on: bool) -> bool {
        if self.minimised == on {
            return false;
        }
        self.minimised = on;
        if on {
            window::show(&self.show, false);
            self.sights.hide();
        } else {
            // The panel may have changed its place or its shape meanwhile.
            (self.behind, self.shape) = (true, vec![]);
            self.windows(self.shown && !self.covered);
        }
        !on
    }
    /// Show it again if another program has hidden it. True: it was, and has to be put in place again. See `come_back.rs`.
    pub fn come_back(&mut self) -> bool {
        let ours = !self.shown || self.covered || self.minimised;
        if ours || ![&self.show, &self.input].into_iter().any(window::is_away) {
            return false;
        }
        // The previews of files have windows of their own. They are put up again with the panel.
        self.sights.hide();
        (self.behind, self.shape) = (true, vec![]);
        self.windows(true);
        true
    }
    pub fn is_minimised(&self) -> bool {
        self.minimised
    }
    /// The one that is on the taskbar, if this is an ordinary window.
    pub fn as_window(&self) -> Option<isize> {
        (self.layer == Layer::Normal).then_some(self.input.0.0 as isize)
    }
    pub fn restore(&self) {
        window::restore(&self.input);
    }
    /// Above whatever has come to its layer since.
    pub fn raise(&self) {
        if self.shown && !self.covered {
            window::lift(&self.show, self.layer);
            window::lift(&self.input, self.layer);
            self.sights.raise();
        }
    }

    /// Above the windows of all other programs, also while one of them is in front.
    pub fn over_all(&self) {
        if self.shown && !self.covered {
            window::lift_over_all(&self.show);
            window::lift_over_all(&self.input);
        }
    }

    /// Down to the taskbar. Windows tells us when that is done, see `minimised`.
    pub fn go_down(&self) {
        window::minimise(&self.input);
    }

    /// Below everything else again, after it had the keyboard.
    pub fn settle_down(&self) {
        if self.layer == Layer::Desktop {
            window::lift(&self.show, self.layer);
            window::lift(&self.input, self.layer);
        }
    }

    /// Above all windows but those that are always on top, while Windows shows the desktop.
    pub fn stand_up(&self) {
        if self.shown && !self.covered {
            window::lift_over_all(&self.show);
            window::lift_over_all(&self.input);
        }
    }

    /// From physical pixels of the desktop to pixels of the skin on this screen.
    pub fn to_scene(&self, x: i32, y: i32) -> (f32, f32) {
        self.screen.to_scene(x, y)
    }

    /// Show a scene. `panel` is what the skin says about it, `edge` where it is, if at one. Does nothing when
    /// nothing has changed.
    pub fn apply(&mut self, scene: Scene, panel: &Panel, edge: Option<Edge>, c: &Ctx) -> Result<()> {
        let exact = self.under_mouse || !self.roomy;
        if !c.repaint && self.shown && !self.behind && exact && self.scene.as_ref() == Some(&scene) {
            return Ok(());
        }
        let size = self.make_room(edge, panel, &scene)?;
        self.sheet.update(self.scene.as_ref(), &scene, size, c)?;
        self.sweep = self.sheet.sweep(c.now)?;
        // One that goes along with another one in the hand gets there when that is let go.
        self.behind = c.held || c.carried;
        if !self.behind {
            // The place of an ordinary window is known to others, who put theirs beside it.
            let room = self.under_mouse && self.layer != Layer::Normal;
            self.catch_mouse(&scene, (0.0, 0.0), room)?;
        }
        let k = self.screen.scale;
        let work = self.screen.work;
        self.tree.update(&scene, edge.is_some(), |r| {
            smooth_shapes::rect(work.left as f32 + r.x * k, work.top as f32 + r.y * k, r.w * k, r.h * k)
        });
        self.open = scene.open;
        if self.window
            && let Some((_, says)) = scene.body.says.as_ref().filter(|s| s.1 != self.title)
        {
            window::call(&self.input, says);
            self.title = says.clone();
        }
        self.scene = Some(scene);
        if !self.shown {
            (self.shown, self.since) = (true, c.now);
            self.windows(!self.covered);
        }
        self.follow_windows(c.now, true);
        Ok(())
    }

    /// Put the live pictures of windows and the previews of files where they are at this moment. True: look again soon.
    fn follow_windows(&mut self, now: Instant, measure: bool) -> bool {
        let (work, strip) = (self.screen.work, self.strip.unwrap_or(self.screen.work));
        let off = ((work.left - strip.left) as f32, (work.top - strip.top) as f32);
        let (files, windows): (Vec<Spot>, Vec<Spot>) =
            self.sheet.windows(now).into_iter().partition(|s| matches!(s.lies, Lies::File(_)));
        self.mirrors.follow(&windows, off, measure);
        if self.sights.none() {
            return false;
        }
        if !self.open {
            // The panel fades with the picture below it.
            self.sights.clear();
        } else if !self.covered && !self.minimised {
            return self.sights.follow(&files, (work.left as f32, work.top as f32), now);
        }
        false
    }

    /// The files in a preview that nobody has begun to look into: the part, the number, and the room in physical pixels.
    pub fn unseen(&self) -> Vec<(String, u64, (i32, i32))> {
        let mut out = vec![];
        let Some(s) = self.scene.as_ref().filter(|s| s.open) else { return out };
        let k = self.screen.scale;
        s.body.walk(&mut |n| {
            if let Art::Preview { file, .. } = n.art
                && !self.sights.has(&n.key, file)
            {
                let px = |v: f32| (v * k).round().max(1.0) as i32;
                out.push((n.key.clone(), file, (px(n.rect.w), px(n.rect.h))));
            }
        });
        out
    }

    /// The next scene starts from nothing: another skin, or the panel was away.
    pub fn forget_strip(&mut self) {
        self.depth = 0.0;
    }

    /// Give the window its strip. Returns its size.
    fn make_room(&mut self, edge: Option<Edge>, panel: &Panel, scene: &Scene) -> Result<(f32, f32)> {
        if let Some(e) = edge {
            let need = strip::depth(e, panel, scene, self.screen.area());
            if need > self.depth {
                self.depth = need + SPARE;
            }
        }
        let r = strip::strip(self.screen.work, edge, self.depth, self.screen.scale);
        let (w, h) = (r.right - r.left, r.bottom - r.top);
        if self.strip != Some(r) {
            self.strip = Some(r);
            window::place(&self.show, r.left, r.top, w, h)?;
            let work = self.screen.work;
            let at = Vector3 { X: (work.left - r.left) as f32, Y: (work.top - r.top) as f32, Z: 0.0 };
            self.origin.SetOffset(at)?;
        }
        let work = self.screen.work;
        Ok(((work.right - work.left) as f32, (work.bottom - work.top) as f32))
    }

    /// Give the input window the place and the shape of the panel, moved by `by` physical pixels. `room`: it may be a little larger.
    fn catch_mouse(&mut self, scene: &Scene, by: (f32, f32), room: bool) -> Result<()> {
        let k = self.screen.scale;
        let need: Shape = if scene.open || scene.body.look.opacity > 0.0 {
            let px = |r: Rect| r.scale(k).offset(by.0, by.1);
            scene.shape().into_iter().map(|(r, q)| (px(r), q * k)).collect()
        } else {
            vec![]
        };
        let shape = if room { with_room(&self.shape, need.clone(), k) } else { need.clone() };
        self.roomy = shape != need;
        if shape == self.shape && !shape.is_empty() {
            return Ok(());
        }
        let Some(all) = shape.iter().map(|s| s.0).reduce(reshell_skin::joined) else {
            // Closed: nothing to click any more, also while it is still fading.
            self.shape.clear();
            return window::place(&self.input, 0, 0, 0, 0);
        };
        let (left, top) = (all.x.floor(), all.y.floor());
        let (w, h) = ((all.right() - left).ceil() as i32, (all.bottom() - top).ceil() as i32);
        let work = self.screen.work;
        window::place(&self.input, work.left + left as i32, work.top + top as i32, w, h)?;
        room::cut(&self.input, &shape, (left, top));
        self.shape = shape;
        Ok(())
    }

    /// Keeps the mouse button that went down here, while the panel itself is shown on another screen.
    pub fn park(&mut self) {
        window::show(&self.show, false);
    }

    /// The window that shows it.
    pub fn picture(&self) -> &Window {
        &self.show
    }

    /// The part under a point of the desktop, or the panel itself. A panel that flies is where it is now.
    pub fn hit(&self, x: i32, y: i32, now: Instant) -> Option<&Node> {
        let s = self.scene.as_ref().filter(|s| !self.through && (s.open || s.seen()))?;
        let (mut x, mut y) = self.to_scene(x, y);
        if self.flying(now) {
            let at = self.moved(now);
            (x, y) = (x - at.0 + s.body.look.x, y - at.1 + s.body.look.y);
        }
        s.hit(x, y)
    }

    /// The text field that has the keyboard, for screen readers.
    pub fn focus(&self, key: Option<&str>) {
        self.tree.focus(key);
    }

    /// Where a free panel is right now, in pixels of the skin.
    pub fn moved(&self, now: Instant) -> (f32, f32) {
        let (x, y) = self.sheet.moved(now);
        (x / self.screen.scale, y / self.screen.scale)
    }
    pub fn flying(&self, now: Instant) -> bool {
        self.sheet.flying(now)
    }
    /// Both flights are in physical pixels.
    pub fn fly(&mut self, x: Flight, y: Flight, now: Instant) -> Result<()> {
        self.sheet.fly(x, y, now)
    }

    /// What has to happen by the clock: parts that have left, a flight to follow, a panel that has closed.
    /// Gives the time of the next look.
    pub fn tick(&mut self, now: Instant) -> Result<Option<Instant>> {
        let Some(scene) = self.scene.take().filter(|_| self.shown) else { return Ok(None) };
        let mut next = self.sweep;
        if next.is_some_and(|t| t <= now) {
            next = self.sheet.sweep(now)?;
            self.sweep = next;
        }
        let sooner = |a: Option<Instant>, b: Instant| Some(a.map_or(b, |a| a.min(b)));
        if self.sheet.flying(now) {
            let (x, y) = self.sheet.moved(now);
            let k = self.screen.scale;
            self.catch_mouse(&scene, (x - scene.body.look.x * k, y - scene.body.look.y * k), false)?;
            next = sooner(next, now + FOLLOW);
        } else {
            self.sheet.land(now)?;
        }
        let closing = self.sheet.closing(now);
        if self.sheet.grow_together(now)? {
            next = sooner(next, now + FOLLOW_PICTURES);
        }
        self.grown |= std::mem::replace(&mut self.closing, closing) != closing;
        if !self.mirrors.none() || !self.sights.none() {
            let again = self.follow_windows(now, false);
            // Those that leave are not among what still has to arrive.
            if again || self.sheet.done(now).is_some() || self.sweep.is_some() {
                next = sooner(next, now + FOLLOW_PICTURES);
            }
        }
        if !scene.seen() {
            match self.sheet.done(now) {
                Some(t) => next = sooner(next, t),
                None => {
                    self.shown = false;
                    self.mirrors.clear();
                    self.sights.clear();
                    self.windows(false);
                }
            }
        }
        self.scene = Some(scene);
        Ok(next)
    }
}
