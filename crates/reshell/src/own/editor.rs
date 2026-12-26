//! The skin editor without its windows: the text that is being changed, what was changed before, and what is
//! chosen. It knows the file only as text. `edits.rs` shows each new text on the screen and saves it.
use reshell_skin::knobs::{self, Knob, Means, Thing, number};
use reshell_skin::{Color, Record, Skin, Val, write};
use std::collections::BTreeMap;

type Path = Vec<String>;

const MARK: &str = "\u{feff}";
/// Steps back that are kept.
const MOST_STEPS: usize = 100;

pub struct Editor {
    /// What is in the file on the disk, as far as we know.
    pub disk: Vec<u8>,
    pub text: String,
    /// Windows editors may put a mark in front of the text. It stays there.
    marked: bool,
    back: Vec<String>,
    forth: Vec<String>,
    /// One pull of a slider is one step back. This is what is being pulled, and the text before it.
    pull: Option<(Path, String)>,
    /// For a moment, what is shown is not the text but this: everything that uses a spring has moved.
    pub swung: Option<String>,
    /// The last thing that was changed, until it has been saved.
    pub moved: Option<Path>,
    pub things: Vec<Thing>,
    /// Path of the thing whose settings are shown.
    pub thing: Path,
    pub knobs: Vec<Knob>,
    /// The setting with an open choice of colours or words.
    pub chosen: Option<Path>,
    /// The line of a choice that was just opened, by its key. It has to stay in sight.
    pub reveal: Option<String>,
    /// Sliders reach as far as the largest value they have had, so that they do not jump back.
    reach: BTreeMap<Path, (f32, f32)>,
    /// Hue, strength, lightness and opacity from 0 to 1, and the colour that they make. A grey has no hue, so
    /// the hue has to be kept.
    mix: [f32; 4],
    mixed: String,
    pub note: Option<String>,
    /// The size of the screen, for the sliders of a free panel.
    pub area: (f32, f32),
}

/// What tells a setting apart in the list. The bar is in no name of a state or part.
pub fn id_of(path: &[String]) -> String {
    path.join("|")
}

/// As a skin file has it, with the opacity only when it is not solid.
pub fn color_text(c: Color) -> String {
    let a = (c.a.clamp(0.0, 1.0) * 255.0).round() as u8;
    if a == 255 { c.hex() } else { format!("{}{a:02x}", c.hex()) }
}

fn text(s: impl Into<String>) -> Val {
    Val::Text(s.into())
}

impl Editor {
    /// `None`: this is no text.
    pub fn new(disk: Vec<u8>, area: (f32, f32)) -> Option<Editor> {
        let all = String::from_utf8(disk.clone()).ok()?;
        let marked = all.starts_with(MARK);
        let text = if marked { all[MARK.len()..].to_string() } else { all };
        let things = knobs::things(&text);
        let mut e = Editor {
            disk,
            text,
            marked,
            back: vec![],
            forth: vec![],
            pull: None,
            swung: None,
            moved: None,
            thing: things.first().map(|t| t.path.clone()).unwrap_or_default(),
            things,
            knobs: vec![],
            chosen: None,
            reveal: None,
            reach: BTreeMap::new(),
            mix: [0.0; 4],
            mixed: String::new(),
            note: None,
            area,
        };
        e.look();
        Some(e)
    }

    /// As it goes to the disk.
    pub fn bytes(&self) -> Vec<u8> {
        self.marked_bytes(&self.text)
    }
    /// The same of another text.
    pub fn marked_bytes(&self, text: &str) -> Vec<u8> {
        format!("{}{text}", if self.marked { MARK } else { "" }).into_bytes()
    }
    pub fn dirty(&self) -> bool {
        self.bytes() != self.disk
    }

    /// After the text or the choice of a thing has changed.
    fn look(&mut self) {
        self.things = knobs::things(&self.text);
        self.knobs = knobs::knobs(&self.text, &self.thing);
        if self.chosen.as_ref().is_some_and(|c| !self.knobs.iter().any(|k| k.path == *c)) {
            self.chosen = None;
        }
        for i in 0..self.knobs.len() {
            let Some((lo, hi)) = self.usual(&self.knobs[i]) else { continue };
            let (mut lo, mut hi) = self.reach.get(&self.knobs[i].path).copied().unwrap_or((lo, hi));
            if let Ok(v) = self.knobs[i].shown.parse::<f32>() {
                hi = if v > hi { (v * 1.25).ceil() } else { hi };
                lo = if v < lo { if v < 0.0 { (v * 1.25).floor() } else { v } } else { lo };
            }
            self.reach.insert(self.knobs[i].path.clone(), (lo, hi));
        }
    }

    /// How far a slider goes to begin with.
    fn usual(&self, k: &Knob) -> Option<(f32, f32)> {
        let Means::Slider { lo, hi, .. } = k.means else { return None };
        let free = |k: &Knob| k.path.last().is_some_and(|n| n == "place") && k.shown == "free";
        let end = k.path.last().map(String::as_str);
        Some(match end {
            // Of a free panel these are its place on the screen.
            Some("x") if k.path[0] == "panel" && self.knobs.iter().any(free) => (0.0, self.area.0),
            Some("y") if k.path[0] == "panel" && self.knobs.iter().any(free) => (0.0, self.area.1),
            _ => (lo, hi),
        })
    }

    pub fn pick(&mut self, thing: Path) {
        (self.thing, self.chosen, self.pull, self.note) = (thing, None, None, None);
        self.reach.clear();
        self.look();
    }

    pub fn knob(&self, id: &str) -> Option<&Knob> {
        self.knobs.iter().find(|k| id_of(&k.path) == id)
    }

    /// Open or close the choice of a setting.
    pub fn choose(&mut self, path: Path) {
        self.chosen = Some(path).filter(|p| self.chosen.as_ref() != Some(p));
        (self.pull, self.mixed) = (None, String::new());
    }

    /// The text with this value in it. Nothing has changed yet.
    pub fn with(&self, path: &[String], literal: &str) -> Result<String, String> {
        // From before the pull, so that spaces in front of a comment are made up for only once.
        let from = self.pull.as_ref().filter(|p| p.0 == path).map_or(&self.text, |p| &p.1);
        write::set(from, path, literal)
    }

    /// This text is good and on the screen.
    pub fn accept(&mut self, new: String, pulled: Option<&[String]>) {
        let goes_on = pulled.is_some() && self.pull.as_ref().map(|p| &p.0[..]) == pulled;
        if !goes_on {
            self.rest();
            self.pull = pulled.map(|p| (p.to_vec(), self.text.clone()));
            self.back.push(self.text.clone());
            if self.back.len() > MOST_STEPS {
                self.back.remove(0);
            }
        }
        self.forth.clear();
        (self.text, self.note, self.swung) = (new, None, None);
        self.look();
    }

    /// The next change is a step of its own. A pull that ended where it began is none.
    pub fn rest(&mut self) {
        if self.pull.take().is_some() && self.back.last() == Some(&self.text) {
            self.back.pop();
        }
    }

    /// The text one step back, or forth again. [`Editor::stepped`] when it is on the screen.
    pub fn step(&self, back: bool) -> Option<String> {
        if back { self.back.last() } else { self.forth.last() }.cloned()
    }
    pub fn stepped(&mut self, back: bool) {
        let (from, to) =
            if back { (&mut self.back, &mut self.forth) } else { (&mut self.forth, &mut self.back) };
        let Some(new) = from.pop() else { return };
        to.push(std::mem::replace(&mut self.text, new));
        (self.pull, self.note, self.swung) = (None, None, None);
        self.look();
    }

    /// The value for a place of the slider, from 0 to 1, as TOML. `None`: it is there already. `nudged`: by a
    /// key or the wheel, so it moves by a whole step at least.
    pub fn slid(&self, k: &Knob, at: f32, nudged: bool) -> Option<String> {
        let Means::Slider { step, .. } = k.means else { return None };
        let (lo, hi) = self.reach.get(&k.path).copied()?;
        let snap = |v: f32| ((v / step).round() * step).clamp(lo, hi);
        let mut v = snap(lo + at.clamp(0.0, 1.0) * (hi - lo));
        let now = k.shown.parse::<f32>().ok();
        if nudged && let Some(now) = now.filter(|n| number(snap(*n)) == number(v)) {
            v = snap(now + if at > self.at(k) { step } else { -step });
        }
        (now.map(number) != Some(number(v)) || k.written.is_none()).then(|| number(v))
    }

    /// Where its slider is.
    fn at(&self, k: &Knob) -> f32 {
        let Some((lo, hi)) = self.reach.get(&k.path) else { return 0.0 };
        k.shown.parse::<f32>().map_or(0.0, |v| ((v - lo) / (hi - lo).max(0.001)).clamp(0.0, 1.0))
    }

    /// The colour of the four sliders of the picker.
    pub fn mix(&mut self, to: [f32; 4]) -> String {
        self.mix = to;
        let c = Color { a: to[3], ..Color::from_hsl(to[0] * 360.0, to[1], to[2]) };
        self.mixed = color_text(c);
        self.mixed.clone()
    }

    /// Bring the picker to the colour that is chosen, unless it has just made it.
    fn follow_color(&mut self, c: Color) {
        if color_text(c) != self.mixed {
            let (h, s, l) = c.hsl();
            self.mix = [if s > 0.0 { h / 360.0 } else { self.mix[0] }, s, l, c.a];
            self.mixed = color_text(c);
        }
    }

    /// Everything the page shows, for the values under `my`.
    pub fn values(&mut self, skin: &Skin) -> Record {
        let things = self.things.iter().map(|t| {
            Record::from([
                ("id".into(), text(id_of(&t.path))),
                ("name".into(), text(&t.name)),
                ("kind".into(), text(&t.kind)),
                // Not a part, which belongs to something above it.
                ("top".into(), Val::Flag(t.path[0] != "part")),
                ("active".into(), Val::Flag(t.path == self.thing)),
            ])
        });
        let things = things.collect();
        let thing = self.things.iter().find(|t| t.path == self.thing);
        let (name, kind) = thing.map_or(("", ""), |t| (&t.name[..], &t.kind[..]));
        let mut out = Record::from([
            ("things".into(), Val::List(things)),
            ("thing".into(), text(name)),
            ("kind".into(), text(kind)),
            ("knobs".into(), Val::List(self.rows(skin))),
            ("undo".into(), Val::Flag(!self.back.is_empty())),
            ("redo".into(), Val::Flag(!self.forth.is_empty())),
            ("note".into(), text(self.note.clone().unwrap_or_default())),
        ]);
        let chosen = self.chosen.as_ref().and_then(|c| self.knobs.iter().find(|k| k.path == *c)).cloned();
        let is = |m: Means| chosen.as_ref().is_some_and(|k| k.means == m);
        let mut color = None;
        if let Some(k) = chosen.as_ref().filter(|_| is(Means::Color)) {
            color = skin.color(&k.shown);
            self.follow_color(color.unwrap_or(Color::WHITE));
        }
        let [h, s, l, a] = self.mix;
        for (name, v) in [("hue", h), ("strength", s), ("light", l), ("solid", a)] {
            out.insert(name.into(), Val::Num((v as f64 * 1000.0).round() / 1000.0));
        }
        let words = chosen.as_ref().filter(|_| is(Means::Choice)).map(|k| {
            let word = |w: String| {
                Record::from([
                    ("id".into(), text(&w)),
                    ("active".into(), Val::Flag(k.written.is_some() && w == k.shown)),
                    ("name".into(), text(w)),
                ])
            };
            knobs::choices(&self.text, &k.path).into_iter().map(word).collect()
        });
        // The colours have names so that others can use them. Among each other they would depend on the order.
        let named = chosen.as_ref().filter(|k| is(Means::Color) && k.path[0] != "colors").map(|k| {
            let one = |(n, c): (&String, &Color)| {
                Record::from([
                    ("id".into(), text(n)),
                    ("name".into(), text(n)),
                    ("color".into(), text(color_text(*c))),
                    ("active".into(), Val::Flag(*n == k.shown)),
                ])
            };
            skin.colors.iter().map(one).collect::<Vec<_>>()
        });
        out.extend([
            ("picking".into(), Val::Flag(is(Means::Color))),
            ("choosing".into(), Val::Flag(is(Means::Choice))),
            ("chosen".into(), text(chosen.as_ref().map_or("", |k| &k.label))),
            ("pure".into(), text(Color::from_hsl(h * 360.0, 1.0, 0.5).hex())),
            ("now".into(), text(color.map_or("none".into(), color_text))),
            ("words".into(), Val::List(words.unwrap_or_default())),
            ("named".into(), Val::Flag(named.as_ref().is_some_and(|n| !n.is_empty()))),
            ("names".into(), Val::List(named.unwrap_or_default())),
        ]);
        out
    }

    fn rows(&self, skin: &Skin) -> Vec<Record> {
        let mut out = vec![];
        let mut group = "";
        for k in &self.knobs {
            if k.group != group {
                group = &k.group;
                let spring = k.path[0] == "springs";
                out.push(Record::from([
                    ("id".into(), text(format!("{}|~", id_of(&k.path[..k.path.len() - 1])))),
                    ("heading".into(), text(group)),
                    ("spring".into(), Val::Flag(spring)),
                ]));
            }
            let live = k.shown.starts_with('{');
            let (slider, color, word) = match k.means {
                Means::Slider { .. } => (!live, false, false),
                Means::Color => (false, true, false),
                Means::Choice => (false, false, true),
            };
            let swatch = if color { skin.color(&k.shown).map(color_text) } else { None };
            out.push(Record::from([
                ("id".into(), text(id_of(&k.path))),
                ("label".into(), text(&k.label)),
                ("shown".into(), text(&k.shown)),
                ("at".into(), Val::Num(self.at(k) as f64)),
                ("set".into(), Val::Flag(k.written.is_some())),
                ("optional".into(), Val::Flag(k.optional())),
                ("slider".into(), Val::Flag(slider)),
                ("word".into(), Val::Flag(word)),
                ("color".into(), Val::Flag(color)),
                ("swatch".into(), text(swatch.unwrap_or("none".into()))),
                ("open".into(), Val::Flag(self.chosen.as_ref() == Some(&k.path))),
            ]));
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const FILE: &str = "\u{feff}[colors]\nink = '#fff' # white\n[panel.a]\nplace = 'free'\nx = 100\nradius = 10     # round\n\
                        content = ['b']\n[part.b]\ntext = 'x'\ncolor = 'ink'\n";

    fn path(p: &str) -> Path {
        p.split('/').map(String::from).collect()
    }
    fn editor(thing: &str) -> Editor {
        let mut e = Editor::new(FILE.into(), (1000.0, 500.0)).unwrap();
        e.pick(path(thing));
        e
    }
    fn skin(e: &Editor) -> Skin {
        reshell_skin::parse(&e.text).unwrap()
    }
    /// What pulling a slider does.
    fn slide(e: &mut Editor, id: &str, at: f32, nudged: bool) {
        let k = e.knob(id).unwrap().clone();
        if let Some(v) = e.slid(&k, at, nudged) {
            let new = e.with(&k.path, &v).unwrap();
            e.accept(new, Some(&k.path));
        }
    }

    #[test]
    fn one_pull_is_one_step_back() {
        let mut e = editor("panel/a");
        assert!(!e.dirty() && e.bytes() == FILE.as_bytes());
        let first = e.text.clone();
        for at in [0.5, 1.0, 0.1] {
            slide(&mut e, "panel|a|radius", at, false);
        }
        // The comment is back in its column, although 100 needed more room on the way.
        assert_eq!(e.text, first.replace("radius = 10     #", "radius = 6      #"));
        assert!(e.dirty() && e.bytes().starts_with(MARK.as_bytes()));
        e.rest();
        slide(&mut e, "panel|a|radius", 0.2, false);
        for want in ["radius = 6 ", "radius = 10 "] {
            let back = e.step(true).unwrap();
            assert!(back.contains(want), "{back}");
            e.stepped(true);
        }
        assert_eq!((e.text == first, e.step(true)), (true, None));
        for at in [0.5, 0.1, 10.0 / 60.0] {
            slide(&mut e, "panel|a|radius", at, false);
        }
        e.rest();
        assert_eq!((e.text == first, e.step(true)), (true, None), "there and back again is no step");
        slide(&mut e, "panel|a|radius", 0.1, false);
        e.stepped(true);
        e.stepped(false);
        assert!(e.text.contains("radius = 6 "));
        // Something new forgets what was taken back.
        slide(&mut e, "panel|a|radius", 0.9, false);
        assert_eq!(e.step(false), None);
    }

    #[test]
    fn sliders_reach_and_step() {
        let mut e = editor("panel/a");
        // The place of a free panel goes over the whole screen.
        slide(&mut e, "panel|a|x", 0.75, false);
        assert_eq!(e.knob("panel|a|x").unwrap().shown, "750");
        // A key on a coarse slider moves it all the same, and the mouse does not run ahead of the hand.
        slide(&mut e, "panel|a|border_width", 0.11, true);
        assert_eq!(e.knob("panel|a|border_width").unwrap().shown, "1.5");
        let k = e.knob("panel|a|border_width").unwrap().clone();
        assert_eq!((e.slid(&k, 0.16, false), e.slid(&k, 0.14, true)), (None, Some("1".into())));
        // A large value that was typed makes the slider longer, and it stays that long.
        let new = e.with(&path("panel/a/margin"), "400").unwrap();
        e.accept(new, None);
        slide(&mut e, "panel|a|margin", 0.5, false);
        assert_eq!(e.knob("panel|a|margin").unwrap().shown, "250");
        slide(&mut e, "panel|a|margin", 1.0, false);
        assert_eq!(e.knob("panel|a|margin").unwrap().shown, "500");
    }

    #[test]
    fn the_picker_keeps_its_hue_through_grey() {
        let mut e = editor("part/b");
        e.choose(path("part/b/color"));
        let v = e.values(&skin(&e));
        assert_eq!(
            (v["picking"].holds(), v["named"].holds(), v["now"].show()),
            (true, true, "#ffffff".into())
        );
        let turn = |e: &mut Editor, to| {
            let made = e.mix(to);
            let new = e.with(&path("part/b/color"), &format!("'{made}'")).unwrap();
            e.accept(new, Some(&path("part/b/color")));
            let skin = skin(e);
            (made, e.values(&skin))
        };
        let (made, v) = turn(&mut e, [0.5, 1.0, 0.5, 0.5]);
        assert_eq!((&made[..], v["hue"].number()), ("#00ffff80", Some(0.5)));
        let (made, v) = turn(&mut e, [0.5, 0.0, 0.5, 1.0]);
        assert_eq!((&made[..], v["hue"].number()), ("#808080", Some(0.5)));
        // Chosen a second time it closes, and so it does with the thing it belongs to.
        e.choose(path("part/b/color"));
        assert!(e.chosen.is_none());
        e.choose(path("part/b/color"));
        e.pick(path("colors"));
        assert!(e.chosen.is_none());
        // One of the names themselves cannot be another name.
        e.choose(path("colors/ink"));
        let v = e.values(&skin(&e));
        assert!(v["picking"].holds() && !v["named"].holds());
    }

    #[test]
    fn something_that_is_no_text() {
        assert!(Editor::new(vec![0xff, 0xfe], (1.0, 1.0)).is_none());
        let mut e = Editor::new(vec![], (1.0, 1.0)).unwrap();
        assert!(e.things.is_empty() && e.values(&Skin::default())["knobs"] == Val::List(vec![]));
    }
}
