//! The page with the layouts in the control panel: save how everything is under a name, and go to another one. What a
//! layout is, and what happens then, is in `layouts.rs`.
use super::facts::text;
use super::shelves::Page;
use super::{MAIN, also_page};
use crate::app::App;
use crate::layouts::{Layout, Layouts};
use crate::theme;
use crate::words::{self, say};
use reshell_skin::{Record, Val, Who};

pub const ORDERS: [&str; 8] = [
    "layouts",
    "layout_save",
    "layout_use",
    "layout_over",
    "layout_delete",
    "layout_sure",
    "layout_keep",
    "layout_back",
];

/// What the page remembers for as long as the control panel is open.
#[derive(Debug, Default)]
pub struct Shown {
    /// The layout whose button to delete it was clicked once.
    sure: Option<String>,
    /// What the last click has led to, when there is something to say.
    note: String,
    /// The layout whose own page is open, with what it also does.
    pub also: Option<String>,
}

impl Shown {
    /// At the page of this layout.
    #[cfg(test)]
    pub fn at(layout: &str) -> Shown {
        Shown { also: Some(layout.into()), ..Shown::default() }
    }
    /// Something came out later than the click.
    pub fn add(&mut self, notes: &[String]) {
        let all = [std::mem::take(&mut self.note)].into_iter().chain(notes.iter().cloned());
        self.note = all.filter(|n| !n.is_empty()).collect::<Vec<_>>().join("\n");
    }
}

/// What is in it, in one line.
fn about(l: &Layout) -> String {
    let skins = match l.skins.len() {
        0 => say!("No skins"),
        1 => say!("1 skin"),
        n => say!("{n} skins", n = n),
    };
    let what = match l.theme.as_deref() {
        Some(t) => say!("{skins}, with the theme {theme}", skins = skins, theme = theme::folder_of(t)),
        None => skins,
    };
    [what, also_page::about(&l.also)].into_iter().filter(|t| !t.is_empty()).collect::<Vec<_>>().join(". ")
}

/// Everything the page shows, except the name that is being typed.
pub fn values(all: &Layouts, is: &Layout, shown: &Shown) -> Record {
    let row = |l: &Layout| {
        let chosen = all.now.as_deref() == Some(&l.name);
        let alike = l.same(is);
        // Nobody knows whether the sound and the rest are as it says, so it can be chosen again.
        let same = alike && l.also.is_empty();
        let state = match (chosen, alike) {
            (_, true) if same => say!("This is how it is now.") + " ",
            (true, false) => say!("You have changed something since.") + " ",
            _ => String::new(),
        };
        Record::from([
            ("id".into(), text(&l.name)),
            ("name".into(), text(&l.name)),
            ("about".into(), text(format!("{state}{}", about(l)))),
            ("active".into(), Val::Flag(chosen || same)),
            ("same".into(), Val::Flag(same)),
            ("sure".into(), Val::Flag(shown.sure.as_ref() == Some(&l.name))),
        ])
    };
    Record::from([
        ("layouts".into(), Val::List(all.all.iter().map(row).collect())),
        ("has_layouts".into(), Val::Flag(!all.all.is_empty())),
        ("layout_note".into(), text(words::lines(&shown.note))),
        ("layout_before".into(), text(all.before.as_ref().map(about).unwrap_or_default())),
    ])
}

impl App {
    pub(super) fn layout_values(&self) -> Record {
        let mut out = values(&self.layouts, &self.layout_now(), &self.layout_page);
        let page = &self.layout_page;
        let running = if page.also.is_some() { self.programs_with_windows() } else { vec![] };
        out.extend(also_page::values(&self.layouts, &running, page));
        let typed = self.panel.as_ref().and_then(|p| p.session.my.get("layout_name").cloned());
        out.insert("layout_name".into(), typed.unwrap_or(text("")));
        out
    }

    /// Open the page.
    pub fn open_layouts(&mut self) -> windows::core::Result<()> {
        self.layout_page = Shown::default();
        self.turn_to(Page::Fixed("layouts"));
        self.open_panel()
    }

    /// True when it was one of these.
    pub(super) fn obey_layout(&mut self, order: &str, who: &Who) -> bool {
        if !ORDERS.contains(&order) && !also_page::ORDERS.contains(&order) {
            return false;
        }
        debug_assert_eq!(who.panel, MAIN);
        let id = self.entry_id(who).unwrap_or_default();
        let told = std::mem::take(&mut self.layout_page);
        let done = match order {
            "layouts" => {
                self.turn_to(Page::Fixed("layouts"));
                Ok(vec![])
            }
            "layout_save" => self.save_typed_layout().map(|_| vec![]),
            "layout_use" => self.choose_layout(Some(&id)),
            "layout_back" => self.choose_layout(None),
            "layout_over" => self.save_layout_over(&id).map(|_| vec![]),
            // The first click only asks.
            "layout_delete" => {
                self.layout_page.sure = Some(id);
                Ok(vec![])
            }
            o if also_page::ORDERS.contains(&o) => self.obey_also(o, who, told).map(|_| vec![]),
            "layout_sure" if told.sure.as_ref() == Some(&id) => self.delete_layout(&id).map(|_| vec![]),
            _ => Ok(vec![]),
        };
        self.layout_page.note = done.map_or_else(|e| e, |notes| notes.join("\n"));
        self.news_for_panel = true;
        true
    }

    fn save_typed_layout(&mut self) -> Result<(), String> {
        let typed = self.panel.as_ref().and_then(|p| p.session.my.get("layout_name")).map(Val::show);
        self.save_layout(&typed.unwrap_or_default())?;
        // The field is empty again, and nobody is in it.
        if let Some(p) = &mut self.panel {
            p.session.my.insert("layout_name".into(), text(""));
            p.session.focus = None;
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_layout_says_how_it_is() {
        let one = |name: &str, skins: &[&str]| Layout {
            name: name.into(),
            skins: skins.iter().map(Into::into).collect(),
            ..Layout::default()
        };
        let mut all =
            Layouts { all: vec![one("Work", &["a"]), one("Home", &["a", "b"])], ..Layouts::default() };
        all.all[1].theme = Some("themes/amber/theme.toml".into());
        all.now = Some("Home".into());
        let says = |all: &Layouts, is: &Layout| {
            let v = values(all, is, &Shown { sure: Some("Work".into()), ..Shown::default() });
            let Val::List(rows) = &v["layouts"] else { panic!() };
            assert!(rows[0]["sure"].holds() && !rows[1]["sure"].holds());
            rows.iter().map(|r| r["about"].show()).collect::<Vec<_>>()
        };
        assert_eq!(
            says(&all, &one("", &["a"])),
            [
                "This is how it is now. 1 skin",
                "You have changed something since. 2 skins, with the theme amber"
            ]
        );
        assert_eq!(says(&all, &all.all[1].clone())[0], "1 skin");
    }
}
