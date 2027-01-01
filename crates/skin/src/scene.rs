//! The picture a skin makes of the current state: a tree of nodes with a place, a look, content, a name
//! and what can be done with it. Drawing, clicking and screen readers all use this one record, so they
//! cannot disagree. All of it says where things belong; getting there is up to [`Motion`].
use crate::curve::Run;
use crate::join::{Glass, Joint};
use crate::lettering::{Cast, Typeface};
use crate::props::{Align, Backdrop};
use crate::pull::is_seam;
use crate::skin::Trigger;
use smooth_motion::Spring;
use smooth_shapes::{Rect, color::Color};

pub trait Measure {
    /// Width and height of one line of text.
    fn line(&self, text: &str, size: f32, weight: u16) -> (f32, f32);

    /// The same in a face of its own.
    fn faced(&self, text: &str, size: f32, weight: u16, face: &Typeface) -> (f32, f32) {
        let (w, h) = self.line(text, size, weight);
        (w + face.spacing * text.chars().count().saturating_sub(1) as f32, h)
    }
}

/// What can glide, apart from the place in the holder.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Look {
    pub x: f32,
    pub y: f32,
    pub scale: f32,
    pub rotate: f32,
    pub opacity: f32,
    pub radius: f32,
    /// Background, above and below.
    pub top: Color,
    pub bottom: Color,
    pub border: Color,
    /// The border at the bottom. It goes over from one to the other.
    pub under: Color,
    /// Of text, symbols, rings and figures.
    pub ink: Color,
    /// Of the shadow and the outline of text.
    pub shade: Color,
    pub rim: Color,
}

/// How to get from the look before to this one.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Motion {
    /// `None` arrives at once.
    pub spring: Option<Spring>,
    /// Milliseconds.
    pub delay: f32,
    /// For what is in it: milliseconds between one child and the next.
    pub stagger: f32,
}

/// What has to be painted, or drawn as a line. Boxes are not here: they are part of the look.
#[derive(Clone, Debug, Default, PartialEq)]
pub enum Art {
    #[default]
    None,
    Text(Text),
    Symbol {
        symbol: char,
        size: f32,
    },
    /// The icon of a window.
    Icon {
        app: u64,
        version: u32,
    },
    Picture(String),
    /// A drawing beside the skin file, sharp at any size. `tint`: all of it in the colour of the ink.
    Drawing {
        file: String,
        tint: bool,
    },
    /// A picture file that the control panel names. It fills the box, corners and all.
    Photo(String),
    /// The live picture of this window. Windows itself lays it above everything else in the panel.
    Window {
        app: u64,
    },
    /// What is in this file. The program reads it and shows it there, and nothing of it comes to the skin.
    Preview {
        file: u64,
        /// The picture that Windows has of it is there.
        ready: bool,
        /// Shown until then, and for a file that has none.
        icon: Option<(u64, u32)>,
    },
    /// `value` is 0 to 1 and glides. In degrees: where it begins, clockwise from the top, and how far it goes when it is full,
    /// which is below 0 for the other way round.
    Ring {
        width: f32,
        value: f32,
        from: f32,
        sweep: f32,
    },
    /// What a graph is made of.
    Curve {
        runs: Vec<Run>,
        /// 0: it is closed and filled.
        line: f32,
    },
    Figure {
        points: Vec<(f32, f32)>,
        /// 0 for a filled one.
        line: f32,
    },
}

#[derive(Clone, Debug, PartialEq)]
pub struct Text {
    /// With their places in the node.
    pub lines: Vec<(String, Rect)>,
    pub size: f32,
    pub weight: u16,
    pub face: Typeface,
    pub align: Align,
    /// How much wider each space of these lines is, so that they end at both sides. Empty: none of them.
    pub spread: Vec<f32>,
    /// It has a shadow, in the colour `shade` of its look, or an outline as thick as this, in the colour `rim`.
    pub shadow: Option<Cast>,
    pub outline: Option<f32>,
    /// Left out where there is no room. A text field scrolls instead, by this much.
    pub scroll: f32,
    /// In a field that has the focus: the place of the caret, and of what is selected.
    pub caret: Option<Rect>,
    pub selected: Option<Rect>,
}

/// What a screen reader says.
#[derive(Clone, Debug, PartialEq)]
pub enum Role {
    Text,
    Button,
    /// 0 to 1.
    Slider(f32),
    Field(String),
}

#[derive(Clone, Debug, PartialEq)]
pub struct Node {
    /// Names it across scenes: the same key means the same thing on screen.
    pub key: String,
    /// In the skin. `None` for a panel, and for what belongs to a part, such as the knob of a slider.
    pub part: Option<usize>,
    /// The window or the program of the list entry it belongs to.
    pub app: Option<u64>,
    /// In its holder. For a child of a panel: on the screen.
    pub rect: Rect,
    pub look: Look,
    pub border_width: f32,
    /// Size through the mouse being near. Its place is made for it; the node itself stays as it is.
    pub zoom: f32,
    /// The largest it gets that way, so it can be painted sharp enough.
    pub sharp: f32,
    pub motion: Motion,
    pub art: Art,
    /// Where it comes from when it appears, and where it goes when it leaves.
    pub from: Option<(Look, Motion)>,
    pub to: Option<(Look, Motion)>,
    /// A highlight that is not needed now. When it comes back it appears in place instead of travelling.
    pub resting: bool,
    /// The mouse does not find it.
    pub through: bool,
    /// Where it can be touched, on the screen, before the panel's own `x` and `y`. Along this a slider goes
    /// from 0 to 1. Its knob has one of its own. Empty for the rest that belongs to a part.
    pub touch: Rect,
    pub says: Option<(Role, String)>,
    /// An entry of a list in which files can be chosen, and whether it is.
    pub chosen: Option<bool>,
    /// It scrolls: how far it has gone, and how far it can go. What is outside of it cannot be seen.
    pub scroll: Option<(f32, f32)>,
    /// A list with more entries than are in `kids`, and where each of them is, on the screen.
    pub rows: Option<crate::long::Rows>,
    /// It is there because somebody scrolls. So it neither arrives nor leaves, it just is there or not.
    pub steady: bool,
    /// It would like a picture of what is in its file, as large as it is itself.
    pub thumbnail: bool,
    pub kids: Vec<Node>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Scene {
    /// The panel and the screen.
    pub key: String,
    pub panel: usize,
    pub screen: isize,
    pub open: bool,
    /// Sizes and places in the usable part of the screen.
    pub body: Node,
    pub shadow: f32,
    pub backdrop: Backdrop,
    pub clip: bool,
    /// Where `x` and `y` of the panel are without any state.
    pub rest: (f32, f32),
    /// Of a bar that hides itself: what of the edge calls it back.
    pub strip: Option<Rect>,
    /// How far all of it stands from the place its skin gives it, because it was dragged or makes way.
    pub by: (f32, f32),
    /// The ends of a bar: left and right, or, when it is `upright`, above and below.
    pub ends: [Joint; 2],
    pub glass: Glass,
    pub upright: bool,
    /// The person has chosen it together with others.
    pub marked: bool,
    /// The person has pinned it, and how large the pin on it is: 0 without one, 1 while the mouse is on a pinned one, and more while somebody pulls at it.
    pub pin: f32,
    pub pinned: bool,
}

impl Node {
    /// The mouse goes to what is behind this and everything in it.
    pub fn let_through(&mut self) {
        self.through = true;
        self.kids.iter_mut().for_each(Node::let_through);
    }
    pub fn walk<'a>(&'a self, f: &mut dyn FnMut(&'a Node)) {
        f(self);
        self.kids.iter().for_each(|k| k.walk(f));
    }
    pub fn find(&self, key: &str) -> Option<&Node> {
        if self.key == key {
            return Some(self);
        }
        self.kids.iter().filter(|k| within(key, &k.key)).find_map(|k| k.find(key))
    }
    /// Whether it is a thing of its own for the mouse and the keyboard: a part, or the edge of a side that can be pulled.
    pub fn usable(&self) -> bool {
        self.part.is_some() || is_seam(&self.key)
    }
    /// The deepest node under a point, or none.
    fn under(&self, x: f32, y: f32) -> Option<&Node> {
        if self.look.opacity <= 0.0 || self.through {
            return None;
        }
        if self.scroll.is_some() && !self.touch.contains(x, y) {
            return None;
        }
        let kid = self.kids.iter().rev().find_map(|k| k.under(x, y));
        kid.or_else(|| Some(self).filter(|n| n.usable() && n.touched(x, y)))
    }
    /// On itself, or on the knob that belongs to it.
    fn touched(&self, x: f32, y: f32) -> bool {
        self.touch.contains(x, y) || self.kids.iter().any(|k| k.part.is_none() && k.touch.contains(x, y))
    }
}

impl Scene {
    /// Whether anything of it is meant to be seen.
    pub fn seen(&self) -> bool {
        self.open || self.body.look.opacity > 0.0
    }

    /// The parts of the screen that belong to the panel, with their roundness.
    pub fn shape(&self) -> Vec<(Rect, f32)> {
        let l = self.body.look;
        if let Some(strip) = self.strip.filter(|_| l.opacity <= 0.0) {
            return vec![(strip, 0.0)];
        }
        // A panel that moves away from under the mouse would otherwise lose it, come back, and so on.
        let both = joined(self.body.rect.offset(l.x, l.y), self.body.rect.offset(self.rest.0, self.rest.1));
        // The mouse comes from the edge, and must not lose the bar on its way to it.
        let mut out = vec![(self.strip.map_or(both, |s| joined(both, s)), l.radius)];
        if !self.clip {
            self.body.walk(&mut |n| {
                let r = n.touch.offset(l.x, l.y);
                let outside =
                    r.x < both.x || r.y < both.y || r.right() > both.right() || r.bottom() > both.bottom();
                let felt = n.part.is_some() || n.touch.w > 0.0;
                if felt && !n.through && n.look.opacity > 0.0 && outside {
                    out.push((r, 0.0));
                }
            });
        }
        out
    }

    /// The key of what is under a point of the screen: a part, or the panel itself.
    pub fn hit(&self, x: f32, y: f32) -> Option<&Node> {
        let l = self.body.look;
        let on_panel = self.shape().iter().any(|(r, _)| r.contains(x, y));
        let part = || self.body.kids.iter().rev().find_map(|k| k.under(x - l.x, y - l.y));
        on_panel.then(|| part().unwrap_or(&self.body))
    }
}

/// Whether `key` is `holder` or something in it.
pub fn within(key: &str, holder: &str) -> bool {
    key.strip_prefix(holder).is_some_and(|rest| rest.is_empty() || rest.starts_with('/'))
}

pub fn joined(a: Rect, b: Rect) -> Rect {
    let (x, y) = (a.x.min(b.x), a.y.min(b.y));
    crate::rect(x, y, a.right().max(b.right()) - x, a.bottom().max(b.bottom()) - y)
}

/// The nearest thing with an answer to `t`, from a part outwards to the panel.
pub fn answers<'s>(
    skin: &'s crate::Skin,
    scene: &Scene,
    key: &str,
    t: Trigger,
) -> Option<(String, &'s [crate::Action])> {
    let mut at = key;
    loop {
        let n = scene.body.find(at)?;
        let on = match n.part {
            Some(p) => &skin.parts[p].on,
            None if at == scene.key => &skin.panels[scene.panel].on,
            None => return None,
        };
        if let Some(a) = on.get(t) {
            return Some((at.into(), a));
        }
        if at == scene.key {
            return None;
        }
        at = at.rsplit_once('/')?.0;
    }
}
