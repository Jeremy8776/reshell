//! What a valid skin is. Every value here has passed validation, so the rest of the program never
//! has to ask whether a number makes sense. Sizes are device-independent pixels.
use crate::Template;
use smooth_motion::Spring;
use smooth_shapes::color::Color;

#[derive(Clone, Debug, PartialEq)]
pub struct Skin {
    pub name: String,
    pub bar: Bar,
    pub springs: Springs,
    /// Seconds between two readings of processor and memory load.
    pub load_every: f32,
    pub items: Vec<Item>,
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

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Screens {
    Primary,
    All,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Align {
    Start,
    Center,
    End,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Length {
    /// As long as the items need.
    Fit,
    /// The whole screen edge.
    Fill,
    Fixed(f32),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Backdrop {
    /// What is behind the bar, blurred.
    Blur,
    /// Nothing: only the background colour.
    None,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Bar {
    pub edge: Edge,
    pub screens: Screens,
    pub length: Length,
    pub align: Align,
    pub thickness: f32,
    pub margin: f32,
    pub padding: f32,
    pub gap: f32,
    pub radius: f32,
    /// Top and bottom of the background; the same twice for a plain one.
    pub background: (Color, Color),
    pub backdrop: Backdrop,
    pub border: Color,
    pub shadow: f32,
    /// Empty: the Windows typeface.
    pub font: String,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Springs {
    pub bar: Spring,
    pub items: Spring,
    pub highlight: Spring,
    pub press: Spring,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct TextLook {
    pub size: f32,
    pub weight: u16,
    pub color: Color,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Item {
    /// Stays the same when items change places, so they glide instead of being replaced.
    pub id: String,
    pub kind: ItemKind,
}

#[derive(Clone, Debug, PartialEq)]
pub enum ItemKind {
    Text(TextItem),
    Meter(MeterItem),
    Apps(AppsItem),
    Line(LineItem),
    /// `None`: takes all the room that is left.
    Space(Option<f32>),
}

#[derive(Clone, Debug, PartialEq)]
pub struct TextItem {
    pub text: Template,
    pub look: TextLook,
    pub align: Align,
    pub min_width: f32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MeterValue {
    Cpu,
    Memory,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MeterShape {
    Bar,
    Ring,
}

#[derive(Clone, Debug, PartialEq)]
pub struct MeterItem {
    pub value: MeterValue,
    pub shape: MeterShape,
    pub label: Option<Template>,
    pub label_width: f32,
    pub look: TextLook,
    /// Length of a bar, diameter of a ring.
    pub length: f32,
    pub thickness: f32,
    pub fill: Color,
    pub track: Color,
}

#[derive(Clone, Debug, PartialEq)]
pub struct AppsItem {
    pub icon_size: f32,
    pub padding: f32,
    pub gap: f32,
    pub radius: f32,
    pub labels: bool,
    pub label_width: f32,
    pub look: TextLook,
    pub hover: Color,
    pub active: Color,
    pub indicator: Color,
    pub minimised_opacity: f32,
}

#[derive(Clone, Debug, PartialEq)]
pub struct LineItem {
    pub length: f32,
    pub thickness: f32,
    pub color: Color,
}

impl Skin {
    pub fn apps(&self) -> Option<&AppsItem> {
        self.items.iter().find_map(|i| match &i.kind {
            ItemKind::Apps(a) => Some(a),
            _ => None,
        })
    }

    /// What has to be read from the system to show this skin. Anything else is not read at all.
    pub fn needs(&self) -> crate::Needs {
        let mut n = crate::Needs::default();
        for i in &self.items {
            match &i.kind {
                ItemKind::Text(t) => n.add(t.text.needs()),
                ItemKind::Meter(m) => {
                    if let Some(l) = &m.label {
                        n.add(l.needs());
                    }
                    n.cpu |= m.value == MeterValue::Cpu;
                    n.memory |= m.value == MeterValue::Memory;
                }
                _ => {}
            }
        }
        n
    }
}
