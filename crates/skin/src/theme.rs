//! A theme: one small file of colours that lies over all skins, and the name of a wallpaper if it brings one. It changes the colours that a skin has under the
//! same names, and adds none. The file of the skin stays as it is, and what is wrong in it is still reported.
//!
//! It is data only: no scripts, no permissions, and nothing that could make a skin invalid.
use crate::live::text;
use crate::read::{read_colors, table};
use crate::read_props::picture;
use crate::reader::{Problems, Reader, Section};
use smooth_shapes::color::Color;
use std::collections::BTreeMap;

pub type Colors = BTreeMap<String, Color>;

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Theme {
    /// Empty when it does not say.
    pub name: String,
    pub colors: Colors,
    /// A picture beside its file, for the desktop. The person decides whether it gets there.
    pub wallpaper: Option<String>,
}

impl Theme {
    /// From the bytes of its file, or the reason why there are none.
    pub fn read(file: &crate::Read) -> Result<Theme, Problems> {
        Theme::parse(&text(file)?)
    }

    pub fn parse(src: &str) -> Result<Theme, Problems> {
        let mut rd = Reader::new(src);
        rd.what = "a theme";
        let doc = table(&rd, src)?;
        let doc = doc.get_ref();
        rd.colors = read_colors(&rd, doc, &Colors::new());
        let top = Section::new(&rd, "", 0, Some(doc));
        let name = top.text("name").map_or("", |t| t.0).to_string();
        let wallpaper = picture(&top, "wallpaper", "theme");
        let colors = top.sub("colors");
        if rd.problems().is_none() && colors.entries().next().is_none() {
            rd.report(colors.at, "a theme needs colours, such as [colors] with ink = \"#20242c\"");
        }
        top.finish();
        match rd.problems() {
            Some(p) => Err(p),
            None => Ok(Theme { name, colors: rd.colors.clone(), wallpaper }),
        }
    }
}
