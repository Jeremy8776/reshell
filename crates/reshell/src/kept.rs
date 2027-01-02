//! Where the person has put panels by hand, so that they are there again after a restart. Kept beside the settings
//! of the program: a skin file says where its author wants a panel, and dragging one does not change that.
use crate::bonds::Tie;
use crate::settings::quoted;
use crate::store;
use crate::watch::plain;
use reshell_skin::{Edge, Rect, rect};
use std::path::{Path, PathBuf};

const NAME: &str = "places.toml";
const EDGES: [(&str, Edge); 4] =
    [("top", Edge::Top), ("bottom", Edge::Bottom), ("left", Edge::Left), ("right", Edge::Right)];

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum At {
    /// A bar: its edge, and its middle as a share of that edge.
    Edge(Edge, f32),
    /// The upper left corner of a free panel, in device-independent pixels of its screen, whatever the zoom of its skin is. So it
    /// stays where it is when the person changes that.
    Free(f32, f32),
    /// The same of one that stands exactly there, because it lines up with others. The grid does not move it.
    Laid(f32, f32),
    /// The same of an ordinary window, and its size.
    Window(Rect),
    /// It fills its screen, and this is where it goes back to.
    Full(Rect),
    /// It takes a part of its screen, and this second one is where it goes back to.
    Part(Rect, Rect),
}

impl At {
    /// From pixels of a skin to those of the screen, or back.
    pub fn scaled(self, by: f32) -> At {
        match self {
            At::Edge(..) => self,
            At::Free(x, y) => At::Free(x * by, y * by),
            At::Laid(x, y) => At::Laid(x * by, y * by),
            At::Window(r) => At::Window(r.scale(by)),
            At::Full(r) => At::Full(r.scale(by)),
            At::Part(now, was) => At::Part(now.scale(by), was.scale(by)),
        }
    }
}

/// Four numbers in a row, as a place and a size.
fn four(text: &str) -> Option<Rect> {
    let all: Vec<f32> =
        text.split(' ').map(|n| n.parse().ok().filter(|n: &f32| n.is_finite())).collect::<Option<_>>()?;
    let [x, y, w, h] = all[..] else { return None };
    Some(rect(x, y, w.max(1.0), h.max(1.0)))
}

#[derive(Clone, Debug, PartialEq)]
pub struct Kept {
    /// The skin file.
    pub skin: String,
    pub panel: String,
    /// The lasting number of the screen.
    pub screen: u64,
    pub at: At,
    /// Whether it is pinned there, and which others it is joined to.
    pub tie: Tie,
}

/// All that is known. The later one of two was dragged later.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Places(pub(crate) Vec<Kept>);

impl Places {
    /// A panel that is not in the file, or not in a way that makes sense, is where its skin says.
    pub fn read(folder: &Path) -> Places {
        let text = store::read(folder, NAME);
        let (places, whole) = Places::parse(&text);
        if !whole {
            let file = folder.join(NAME);
            eprintln!("Not all of {} makes sense, so some panels are where their skins say", file.display());
        }
        places
    }

    /// The places, and whether everything made sense.
    fn parse(text: &str) -> (Places, bool) {
        let Ok(all) = toml::de::DeTable::parse(text) else { return (Places::default(), false) };
        Places::parse_in(all.get_ref())
    }

    /// The same of a part of a file. A layout has places too, see `layouts.rs`.
    pub fn parse_in(all: &toml::de::DeTable) -> (Places, bool) {
        let Some(list) = all.get("panel") else { return (Places::default(), true) };
        let one = |v: &toml::de::DeValue| {
            let t = v.as_table()?;
            let text = |n: &str| t.get(n)?.get_ref().as_str();
            let number = |n: &str| {
                let v: f32 = text(n)?.parse().ok()?;
                v.is_finite().then_some(v)
            };
            let at = match text("edge") {
                Some(e) => {
                    let edge = EDGES.iter().find(|k| k.0 == e)?.1;
                    At::Edge(edge, number("along")?.clamp(0.0, 1.0))
                }
                None => {
                    let (x, y) = (number("x")?, number("y")?);
                    match (t.get("w"), t.get("h")) {
                        (None, None) => match text("exact") {
                            None => At::Free(x, y),
                            Some("yes") => At::Laid(x, y),
                            Some(_) => return None,
                        },
                        _ => {
                            let r = rect(x, y, number("w")?.max(1.0), number("h")?.max(1.0));
                            match text("full") {
                                None => match text("was") {
                                    None => At::Window(r),
                                    Some(was) => At::Part(r, four(was)?),
                                },
                                Some("yes") => At::Full(r),
                                Some(_) => return None,
                            }
                        }
                    }
                }
            };
            let screen = u64::from_str_radix(text("screen")?, 16).ok()?;
            let tie = Tie::parse(&text)?;
            Some(Kept { skin: plain(Path::new(text("skin")?)), panel: text("name")?.into(), screen, at, tie })
        };
        let Some(list) = list.get_ref().as_array() else { return (Places::default(), false) };
        let good: Vec<Kept> = list.iter().filter_map(|v| one(v.get_ref())).collect();
        let whole = good.len() == list.len();
        (Places(good), whole)
    }

    pub fn write(&self, folder: &Path) -> Result<(), String> {
        let head = "# Where you have dragged panels to. Reshell writes this file.\n";
        store::write(folder, NAME, &(head.to_string() + &self.text("panel")), |old| Places::parse(old).1)
    }

    /// As a file has it, under this name.
    pub fn text(&self, name: &str) -> String {
        let (mut text, group) = (String::new(), name);
        for k in &self.0 {
            let (skin, name) = (quoted(&k.skin), quoted(&k.panel));
            text += &format!("\n[[{group}]]\nskin = {skin}\nname = {name}\nscreen = \"{:x}\"\n", k.screen);
            text += &match k.at {
                At::Edge(e, along) => {
                    let edge = EDGES.iter().find(|n| n.1 == e).map_or("", |n| n.0);
                    format!("edge = \"{edge}\"\nalong = \"{along}\"\n")
                }
                At::Free(x, y) => format!("x = \"{x}\"\ny = \"{y}\"\n"),
                At::Laid(x, y) => format!("x = \"{x}\"\ny = \"{y}\"\nexact = \"yes\"\n"),
                At::Window(Rect { x, y, w, h })
                | At::Full(Rect { x, y, w, h })
                | At::Part(Rect { x, y, w, h }, _) => {
                    let full = match k.at {
                        At::Full(_) => "full = \"yes\"\n".into(),
                        At::Part(_, b) => format!("was = \"{} {} {} {}\"\n", b.x, b.y, b.w, b.h),
                        _ => String::new(),
                    };
                    format!("x = \"{x}\"\ny = \"{y}\"\nw = \"{w}\"\nh = \"{h}\"\n{full}")
                }
            };
            text += &k.tie.lines();
        }
        text
    }

    /// The panels of this skin, each with a number that is higher the later it was dragged.
    pub fn of(&self, skin: &Path) -> impl Iterator<Item = (u32, &Kept)> {
        let skin = plain(skin);
        self.0.iter().enumerate().filter(move |(_, k)| k.skin == skin).map(|(i, k)| (i as u32 + 1, k))
    }
    /// The number of the next one.
    pub fn next(&self) -> u32 {
        self.0.len() as u32 + 1
    }

    /// Pinned or joined it stays so.
    pub fn keep(&mut self, skin: &Path, panel: &str, screen: u64, at: At) {
        let tie = self.tie(skin, panel);
        self.forget(skin, Some(panel));
        self.0.push(Kept { skin: plain(skin), panel: panel.into(), screen, at, tie });
    }
    /// One panel of this skin, or all of them. False: none was known.
    pub fn forget(&mut self, skin: &Path, panel: Option<&str>) -> bool {
        let (skin, before) = (plain(skin), self.0.len());
        self.0.retain(|k| k.skin != skin || panel.is_some_and(|p| p != k.panel));
        self.0.len() != before
    }
    /// Only those of these skins, in the same order.
    pub fn only(&self, skins: &[PathBuf]) -> Places {
        let skins: Vec<String> = skins.iter().map(|s| plain(s)).collect();
        Places(self.0.iter().filter(|k| skins.contains(&k.skin)).cloned().collect())
    }
    /// The panels of these skins stand as `other` says from now on, and where it says nothing, as their skins say.
    pub fn take(&mut self, skins: &[PathBuf], other: &Places) {
        skins.iter().for_each(|s| {
            self.forget(s, None);
        });
        self.keep_groups_apart(skins, other);
        self.0.extend(other.only(skins).0);
    }
    /// The same panels in the same places. When they were dragged makes no difference.
    pub fn same(&self, other: &Places) -> bool {
        self.0.len() == other.0.len() && self.0.iter().all(|k| other.0.contains(k))
    }
    /// A copy of a skin stands where the first one does. It is joined to nothing.
    pub fn copy(&mut self, from: &Path, to: &Path) {
        let its: Vec<Kept> = self.of(from).map(|k| k.1.clone()).collect();
        let its = its.into_iter().map(|k| Kept {
            skin: plain(to),
            tie: Tie { bond: None, middle: None, ..k.tie },
            ..k
        });
        let its: Vec<Kept> = its.collect();
        self.forget(to, None);
        self.0.extend(its);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn places_are_there_again() {
        let folder = std::env::temp_dir().join(format!("reshell-places-{}", std::process::id()));
        assert_eq!(Places::read(&folder), Places::default());
        let (a, b) = (Path::new(r"E:\it's\Skin.toml"), Path::new("b/skin.toml"));
        let mut p = Places::default();
        p.keep(a, "bar", u64::MAX, At::Edge(Edge::Top, 0.25));
        p.keep(b, "bar", 7, At::Free(-3.5, 1200.0));
        p.keep(a, "bar", 7, At::Edge(Edge::Left, 1.0));
        p.keep(b, "files", 7, At::Window(rect(10.0, 20.5, 900.0, 600.0)));
        p.keep(b, "wide", 7, At::Full(rect(1.0, 2.0, 900.0, 600.0)));
        p.keep(b, "note", 7, At::Laid(8.0, -0.25));
        p.keep(b, "half", 7, At::Part(rect(0.0, 0.0, 960.0, 1040.0), rect(-1.5, 2.0, 900.0, 600.0)));
        p.write(&folder).unwrap();
        assert_eq!(Places::read(&folder), p);
        std::fs::remove_dir_all(folder).unwrap();
        // Written in another way it is the same file, and the last one that was dragged has the highest number.
        let its: Vec<_> = p.of(Path::new("E:/it's/skin.toml")).map(|k| (k.0, k.1.at)).collect();
        assert_eq!(its, [(2, At::Edge(Edge::Left, 1.0))]);
        p.copy(a, Path::new("c"));
        assert_eq!((p.of(Path::new("c")).count(), p.next()), (1, 8));
        assert!(p.forget(a, None) && !p.forget(a, None) && !p.forget(b, Some("other")));
        assert_eq!(p.0.len(), 6);
    }

    #[test]
    fn a_broken_place_is_no_place() {
        for text in [
            "x",
            "panel = 1",
            "[[panel]]\nskin='a'",
            "[[panel]]\nskin='a'\nname='b'\nscreen='7'\nx='nan'\ny='1'",
            "[[panel]]\nskin='a'\nname='b'\nscreen='7'\nedge='up'\nalong='1'",
            "[[panel]]\nskin='a'\nname='b'\nscreen='7'\nx='1'\ny='1'\nexact='no'",
            "[[panel]]\nskin='a'\nname='b'\nscreen='no'\nx='1'\ny='1'",
            "[[panel]]\nskin='a'\nname='b'\nscreen='7'\nx='1'\ny='1'\nw='9'",
            "[[panel]]\nskin='a'\nname='b'\nscreen='7'\nx='1'\ny='1'\nw='9'\nh='9'\nwas='1 2 3'",
        ] {
            assert_eq!(Places::parse(text), (Places::default(), false), "{text}");
        }
        assert_eq!(Places::parse(""), (Places::default(), true));
        let good = "[[panel]]\nskin='a'\nname='b'\nscreen='7'\nx='1'\ny='1'\n";
        let (places, whole) = Places::parse(&format!("[[panel]]\nskin='c'\n{good}"));
        assert_eq!((places.0.len(), whole), (1, false));
    }
}
