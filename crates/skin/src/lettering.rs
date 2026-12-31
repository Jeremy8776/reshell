//! How letters look beyond their size, weight and colour: the typeface, a slant, room between them, capitals, a soft
//! shadow and a line around them.
//!
//! Invariant: only a [`Typeface`] and a [`Case`] change how much room a text takes. A shadow and an outline lie around the
//! letters, may stick out of their part, and never move anything.
use crate::props::{Paint, Props};
use crate::read_props::{color, paint};
use crate::reader::Section;
use crate::skin::Skin;
use crate::value::Scope;
use smooth_shapes::color::{Color, rgb};
use std::borrow::Cow;
use std::rc::Rc;
use toml::de::DeValue;

/// What decides how wide and high letters are, apart from size and weight.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Typeface {
    /// `None`: the font of the whole skin.
    pub font: Option<Rc<str>>,
    pub italic: bool,
    /// More room after each letter but the last, or less.
    pub spacing: f32,
}

impl Typeface {
    /// Like all text of the skin that says nothing about this.
    pub fn plain(&self) -> bool {
        self.font.is_none() && !self.italic && self.spacing == 0.0
    }
}

/// Whether text is shown in capitals. The words themselves stay as they are, also for a screen reader.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Case {
    #[default]
    None,
    Upper,
    Lower,
}

impl Case {
    pub fn of(self, text: &str) -> Cow<'_, str> {
        match self {
            Case::None => text.into(),
            Case::Upper => text.to_uppercase().into(),
            Case::Lower => text.to_lowercase().into(),
        }
    }
}

/// Where the shadow of letters falls, and how soft it is.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Cast {
    pub x: f32,
    pub y: f32,
    pub blur: f32,
}

/// Close and soft, so that text can be read on any picture and still looks flat.
impl Default for Cast {
    fn default() -> Cast {
        Cast { x: 0.0, y: 1.0, blur: 4.0 }
    }
}

/// The shadow and the outline of a text, as holders pass them on. A colour that cannot be seen means that there is none.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Around {
    pub shade: Color,
    pub cast: Cast,
    pub rim: Color,
    pub width: f32,
}

const NOTHING: Color = Color::BLACK.alpha(0.0);

impl Around {
    pub const NONE: Around =
        Around { shade: NOTHING, cast: Cast { x: 0.0, y: 1.0, blur: 4.0 }, rim: NOTHING, width: 1.0 };

    pub fn shadow(&self) -> Option<Cast> {
        (self.shade.a > 0.0).then_some(self.cast)
    }
    pub fn outline(&self) -> Option<f32> {
        (self.rim.a > 0.0).then_some(self.width)
    }
}

/// What holders pass on to the text in them.
#[derive(Clone, Debug, PartialEq)]
pub struct Letters {
    pub size: f32,
    pub weight: u16,
    pub color: Color,
    pub face: Typeface,
    pub case: Case,
    pub around: Around,
}

pub const LETTERS: Letters = Letters {
    size: 13.0,
    weight: 400,
    color: rgb(0xf4f4f6),
    face: Typeface { font: None, italic: false, spacing: 0.0 },
    case: Case::None,
    around: Around::NONE,
};

/// What a part or panel with these settings passes on, when `l` is what it got.
pub(crate) fn letters(p: &Props, l: &Letters, s: &Scope, skin: &Skin) -> Letters {
    let paint = |p: &Option<Paint>, inherited: Color| {
        p.as_ref().and_then(|c| c.get(s, &|n| skin.color(n))).unwrap_or(inherited)
    };
    Letters {
        size: p.text_size.unwrap_or(l.size),
        weight: p.text_weight.unwrap_or(l.weight),
        color: paint(&p.color, l.color),
        face: Typeface {
            font: p.font.clone().or_else(|| l.face.font.clone()),
            italic: p.italic.unwrap_or(l.face.italic),
            spacing: p.letter_spacing.unwrap_or(l.face.spacing),
        },
        case: p.text_case.unwrap_or(l.case),
        around: Around {
            shade: paint(&p.text_shadow, l.around.shade),
            cast: p.text_cast.unwrap_or(l.around.cast),
            rim: paint(&p.text_outline, l.around.rim),
            width: p.text_outline_width.unwrap_or(l.around.width),
        },
    }
}

/// `typed`: for a text field, whose text belongs to the person, so it is neither spread out nor put into capitals.
pub(crate) fn read(s: &Section, p: &mut Props, typed: bool) {
    p.font = s.text("font").filter(|t| !t.0.is_empty()).map(|t| t.0.into());
    p.italic = s.flag("italic");
    p.letter_spacing = s.number("letter_spacing", -5.0..=50.0);
    if !typed {
        let cases = [("upper", Case::Upper), ("lower", Case::Lower), ("none", Case::None)];
        p.text_case = s.choice("text_case", &cases);
    }
    p.text_outline = paint(s, "text_outline");
    p.text_outline_width = s.number("text_outline_width", 0.5..=8.0);
    shadow(s, p);
}

/// Its colour alone leaves the rest as it is, so a state can change nothing but the colour.
fn shadow(s: &Section, p: &mut Props) {
    const KEY: &str = "text_shadow";
    match s.get(KEY).map(|v| v.get_ref()) {
        Some(DeValue::Table(_)) => {}
        Some(_) => return p.text_shadow = paint(s, KEY),
        None => return,
    }
    let sub = s.sub(KEY);
    match sub.text("color") {
        Some((text, at)) => p.text_shadow = color(&sub, "color", text, at),
        None if sub.has("color") => {}
        None => {
            s.rd.report(sub.at, "text_shadow needs a colour, such as { color = \"#000000a0\", blur = 6 }")
        }
    }
    let usual = Cast::default();
    p.text_cast = Some(Cast {
        x: sub.number("x", -20.0..=20.0).unwrap_or(usual.x),
        y: sub.number("y", -20.0..=20.0).unwrap_or(usual.y),
        blur: sub.number("blur", 0.0..=20.0).unwrap_or(usual.blur),
    });
    sub.finish();
}

/// How much wider each space of these lines gets, so that they all end at the right side. `lines` are what became of
/// `text`, each with its own width, and `room` is how wide they get. The last line of a paragraph keeps its spaces, and so does one that was cut.
pub fn spread<'a>(text: &str, lines: impl Iterator<Item = (&'a str, f32)>, room: f32) -> Vec<f32> {
    let mut rest = text;
    let one = |(line, wide): (&str, f32)| {
        // One that is not in the text any more is several lines in one.
        let after = rest.strip_prefix(line)?;
        rest = after.get(1..).unwrap_or_default();
        let spaces = line.matches(' ').count() as f32;
        let goes_on = after.starts_with(' ') && spaces > 0.0;
        goes_on.then(|| ((room - wide) / spaces).max(0.0))
    };
    lines.map(one).map(Option::unwrap_or_default).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lines_of_a_paragraph_end_at_both_sides_but_the_last_one_does_not() {
        let text = "one two three four\nfive";
        let lines = [("one two", 70.0), ("three four", 100.0), ("five", 40.0)];
        assert_eq!(spread(text, lines.into_iter(), 120.0), [50.0, 0.0, 0.0]);
        // A single word has no space to make wider, and a line that was put together from several is left alone.
        let odd = [("one", 30.0), ("two three four five", 90.0)];
        assert_eq!(spread(text, odd.into_iter(), 120.0), [0.0, 0.0]);
        // Never closer together than it was.
        assert_eq!(spread(text, lines.into_iter(), 60.0), [0.0, 0.0, 0.0]);
    }

    #[test]
    fn capitals_are_only_a_look() {
        assert_eq!(Case::Upper.of("Straße é"), "STRASSE É");
        assert_eq!((Case::Lower.of("CPU"), Case::None.of("Cpu")), ("cpu".into(), "Cpu".into()));
    }

    #[test]
    fn what_cannot_be_seen_is_not_there() {
        assert_eq!((Around::NONE.shadow(), Around::NONE.outline()), (None, None));
        assert_eq!(Around::NONE.cast, Cast::default());
        let some = Around { shade: Color::BLACK, rim: Color::WHITE, width: 2.0, ..Around::NONE };
        assert_eq!((some.shadow(), some.outline()), (Some(Cast::default()), Some(2.0)));
    }
}
