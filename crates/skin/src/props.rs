//! The settings that a state can change. A panel or part has a base set, and one more for each `when`;
//! those that hold are laid over the base, the later one in the file on top.
use crate::Template;
use crate::lettering::{Case, Cast};
use crate::value::{Name, Scope, Val};
use smooth_motion::Spring;
use smooth_shapes::color::Color;
use std::rc::Rc;

/// A number, or a value that gives one. The limits belong to the setting it is used for.
#[derive(Clone, Debug, PartialEq)]
pub enum Num {
    Is(f32),
    Live(Name, f32, f32),
}

impl Num {
    /// A value that is not a number leaves the setting as if it were not there.
    pub fn get(&self, s: &Scope) -> Option<f32> {
        match self {
            Num::Is(n) => Some(*n),
            Num::Live(name, lo, hi) => name.get(s).number().map(|n| (n as f32).clamp(*lo, *hi)),
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub enum Paint {
    Is(Color),
    Live(Name),
}

impl Paint {
    pub fn get(&self, s: &Scope, named: &dyn Fn(&str) -> Option<Color>) -> Option<Color> {
        match self {
            Paint::Is(c) => Some(*c),
            Paint::Live(name) => match name.get(s) {
                Val::Text(t) => named(&t),
                _ => None,
            },
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub enum Size {
    /// As large as the content.
    Fit,
    /// All there is.
    Fill,
    Is(Num),
}

/// Where in its place something stands, from 0 (left, top) to 1 (right, bottom).
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Align {
    At(f32, f32),
    /// As large as the place.
    Fill,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Edge {
    Top,
    Bottom,
    Left,
    Right,
}

impl Edge {
    pub fn vertical(self) -> bool {
        matches!(self, Edge::Left | Edge::Right)
    }
}

/// `columns = "fit"`: as many as there is room for.
pub const AS_FIT: f32 = 0.0;

#[derive(Clone, Debug, PartialEq)]
pub enum Place {
    /// In the middle of an edge.
    Edge(Edge),
    /// A corner or the centre, as shares of the screen.
    Spot(f32, f32),
    Mouse,
    /// Where `x` and `y` say, or where it was dragged to.
    Free,
    /// Next to a panel, in line with one of its parts.
    Beside {
        panel: usize,
        part: Option<String>,
    },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Backdrop {
    /// What is behind the panel, blurred.
    Blur,
    /// The same as frosted glass: the colours behind it stay strong.
    Frost,
    /// The wallpaper, bent at the edge of the panel. Only on the desktop, where nothing else is behind it.
    Bent,
    None,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Near {
    /// How far the mouse is felt.
    pub reach: f32,
    /// Size right under the mouse.
    pub zoom: f32,
}

/// The way from one look to the next. `None` arrives at once.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Move(pub Option<Spring>);

macro_rules! props {
    ($($(#[$doc:meta])* $name:ident: $kind:ty,)*) => {
        #[derive(Clone, Debug, Default, PartialEq)]
        pub struct Props {
            $($(#[$doc])* pub $name: Option<$kind>,)*
        }
        impl Props {
            /// Settings of `o` take the place of ours.
            pub fn lay(&mut self, o: &Props) {
                $(if o.$name.is_some() {
                    self.$name = o.$name.clone();
                })*
            }
        }
    };
}

props! {
    // Size and place.
    width: Size,
    height: Size,
    /// Top, right, bottom, left.
    padding: [f32; 4],
    gap: f32,
    align: Align,
    x: Num,
    y: Num,
    // Look.
    scale: Num,
    rotate: Num,
    opacity: Num,
    radius: Num,
    /// Top and bottom; the same twice for a plain one.
    background: (Paint, Paint),
    /// Top and bottom. Without the second it is up to what has the border: see `Nodes::look`.
    border: (Paint, Option<Paint>),
    border_width: f32,
    // Movement.
    movement: Move,
    delay: f32,
    stagger: f32,
    near: Near,
    /// False lets the mouse through to what is behind.
    mouse: bool,
    // Content.
    content: Rc<[usize]>,
    /// Or [`AS_FIT`].
    columns: f32,
    /// What does not fit is reached with the mouse wheel. `bar` shows how far.
    scroll: bool,
    /// It gets no higher than this, padding included, and scrolls after that.
    most_height: f32,
    /// The person can pull its edge, down to this width.
    pull: bool,
    least_width: f32,
    bar: Paint,
    label: Template,
    // Text. Holders pass size, weight, colour and all about the letters on to what is in them.
    text: Template,
    text_size: f32,
    text_weight: u16,
    color: Paint,
    /// [`Align::Fill`]: to both sides.
    text_align: Align,
    wrap: bool,
    shrink: bool,
    placeholder: Template,
    font: Rc<str>,
    italic: bool,
    letter_spacing: f32,
    text_case: Case,
    text_shadow: Paint,
    text_cast: Cast,
    text_outline: Paint,
    text_outline_width: f32,
    // Icons, pictures, shapes, meters and sliders.
    symbol: char,
    file: String,
    fill: Paint,
    /// Of a graph, for each of its values.
    fills: Rc<[Paint]>,
    thickness: f32,
    knob: f32,
    line: f32,
    // Panels only.
    place: Place,
    margin: f32,
    shadow: Num,
    backdrop: Backdrop,
    clip: bool,
}

impl Props {
    /// Every value it depends on.
    pub fn names(&self) -> Vec<&Name> {
        let mut out: Vec<&Name> = vec![];
        for s in [&self.width, &self.height].into_iter().flatten() {
            if let Size::Is(Num::Live(n, ..)) = s {
                out.push(n);
            }
        }
        for n in [&self.x, &self.y, &self.scale, &self.rotate, &self.opacity, &self.radius, &self.shadow] {
            if let Some(Num::Live(n, ..)) = n {
                out.push(n);
            }
        }
        let (top, bottom) = self.background.as_ref().map_or((None, None), |b| (Some(&b.0), Some(&b.1)));
        let (over, under) = self.border.as_ref().map_or((None, None), |b| (Some(&b.0), b.1.as_ref()));
        let around = [self.text_shadow.as_ref(), self.text_outline.as_ref()];
        let own = [top, bottom, over, under, self.color.as_ref(), self.fill.as_ref(), self.bar.as_ref()];
        for p in own.into_iter().chain(around) {
            if let Some(Paint::Live(n)) = p {
                out.push(n);
            }
        }
        let fills = self.fills.iter().flat_map(|f| f.iter());
        out.extend(fills.filter_map(|p| if let Paint::Live(n) = p { Some(n) } else { None }));
        for t in [&self.text, &self.label, &self.placeholder].into_iter().flatten() {
            out.extend(t.names());
        }
        out
    }
}
