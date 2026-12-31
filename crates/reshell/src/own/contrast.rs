//! What the skin editor says about contrast: with a colour in the picker one line about that colour, and otherwise below the
//! colours a list of what is hard to read in the whole skin. `legible.rs` of the skin format finds it.
//!
//! The line in the picker is always one line high, so that no slider moves away while it is pulled.
use super::editor::{Editor, id_of};
use crate::words::{number, say};
use reshell_skin::topics::Topic;
use reshell_skin::words::{self, plain};
use reshell_skin::{Color, Faint, Record, Skin, Val, faint};

/// Lines in the list. The others are only counted.
const MOST_ROWS: usize = 3;

/// "2.9 to 1, needs 4.5". Rounded down, so that it never looks like enough.
fn says(f: &Faint) -> String {
    let contrast = number(format!("{:.1}", (f.contrast * 10.0).floor() / 10.0));
    let mut out = say!("{contrast} to 1, needs {least}", contrast = contrast, least = number(f.least));
    if let Some(state) = &f.state {
        out = say!("{contrast}, when {state}", contrast = out, state = plain(state));
    }
    match f.on_light {
        Some(true) => say!("{contrast}, on a light wallpaper", contrast = out),
        Some(false) => say!("{contrast}, on a dark wallpaper", contrast = out),
        None => out,
    }
}

/// Each part once, with its worst.
fn once<'a>(all: impl Iterator<Item = &'a Faint>) -> Vec<&'a Faint> {
    let mut out: Vec<&Faint> = vec![];
    for f in all {
        if !out.iter().any(|o| o.part == f.part) {
            out.push(f);
        }
    }
    out
}

impl Editor {
    /// `picking`: the picker is open, with this colour if there is one.
    pub fn contrast(&mut self, skin: &Skin, picking: Option<Option<Color>>) -> Record {
        // The page is made anew also when only something else has changed.
        if self.faint.as_ref().is_none_or(|f| f.0 != self.text) {
            self.faint = Some((self.text.clone(), faint(skin)));
        }
        let all = self.faint.iter().flat_map(|f| &f.1);
        let its = once(all.filter(|f| match picking {
            Some(Some(c)) => f.colors.contains(&c),
            Some(None) => false,
            None => true,
        }));
        let line = match its.split_first() {
            None => say!("No contrast problem found with this colour"),
            Some((f, more)) => {
                let line =
                    say!("Hard to read: {name}, {contrast}", name = plain(&f.part), contrast = says(f));
                if more.is_empty() { line } else { say!("{line} ({n} more)", line = line, n = more.len()) }
            }
        };
        let title = match its.len() {
            0 => say!("No contrast problem found"),
            1 => say!("1 part is hard to read"),
            n if n > MOST_ROWS => say!("{n} parts are hard to read. The worst:", n = n),
            n => say!("{n} parts are hard to read", n = n),
        };
        let row = |f: &&Faint| {
            Record::from([
                // The same as in the list on the left, so that a click goes there.
                ("id".into(), Val::Text(id_of(&["part".into(), f.part.clone()]))),
                ("name".into(), Val::Text(words::title(&f.part))),
                ("says".into(), Val::Text(says(f))),
            ])
        };
        let looks = picking.is_none() && self.topic == Topic::Colors && !skin.parts.is_empty();
        Record::from([
            ("contrast".into(), Val::Flag(looks)),
            ("contrast_bad".into(), Val::Flag(!its.is_empty())),
            ("contrast_line".into(), Val::Text(line)),
            ("contrast_title".into(), Val::Text(title)),
            ("contrast_rows".into(), Val::List(its.iter().take(MOST_ROWS).map(row).collect())),
        ])
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const FILE: &str = "[colors]\npaper = '#000'\nink = '#fff'\nquiet = '#333'\n[panel.a]\nbackground = 'paper'\ntext_color = 'ink'\n\
                        content = ['b', 'the_c', 'd']\n[part.b]\ntext = 'x'\n[part.the_c]\ntext = 'x'\ncolor = 'quiet'\n\
                        [part.d]\ntext = 'x'\ncolor = 'quiet'\nwhen.hover = { color = '#222' }\n";

    fn values(e: &mut Editor) -> Record {
        let skin = reshell_skin::parse(&e.text).unwrap();
        e.values(&skin)
    }
    fn path(p: &str) -> Vec<String> {
        p.split('/').map(String::from).collect()
    }

    #[test]
    fn the_colours_of_the_skin_have_a_list_that_leads_to_the_parts() {
        let mut e = Editor::new(FILE.into(), (1.0, 1.0)).unwrap();
        let v = values(&mut e);
        assert_eq!((v["contrast"].holds(), v["contrast_bad"].holds()), (true, true));
        assert_eq!(v["contrast_title"].show(), "2 parts are hard to read");
        let Val::List(rows) = &v["contrast_rows"] else { panic!() };
        assert_eq!(rows[0]["says"].show(), "1.3 to 1, needs 4.5, when hover");
        assert_eq!(
            (rows[1]["name"].show(), rows[1]["says"].show()),
            ("The c".into(), "1.6 to 1, needs 4.5".into())
        );
        assert!(rows.iter().all(|r| e.things.iter().any(|t| id_of(&t.path) == r["id"].show())));
        e.turn(Topic::Place);
        assert!(!values(&mut e)["contrast"].holds(), "it is about colours only");
    }

    #[test]
    fn the_picker_speaks_of_its_colour_and_follows_it() {
        let mut e = Editor::new(FILE.into(), (1.0, 1.0)).unwrap();
        e.choose(path("colors/ink"));
        let v = values(&mut e);
        assert_eq!((v["contrast"].holds(), v["contrast_bad"].holds()), (false, false));
        assert_eq!(v["contrast_line"].show(), "No contrast problem found with this colour");
        e.choose(path("colors/quiet"));
        assert_eq!(
            values(&mut e)["contrast_line"].show(),
            "Hard to read: the c, 1.6 to 1, needs 4.5 (1 more)"
        );
        // The ground is a part of it too.
        e.choose(path("colors/paper"));
        assert!(values(&mut e)["contrast_bad"].holds());
        e.choose(path("colors/quiet"));
        let new = e.with(&path("colors/quiet"), "'#999'").unwrap();
        e.accept(new, None);
        assert!(!values(&mut e)["contrast_bad"].holds());
        e.stepped(true);
        assert!(values(&mut e)["contrast_bad"].holds(), "a step back counts as well");
    }
}
