//! What a layout also does, on a page of its own below the page with the layouts: the sound, the brightness and programs. The
//! person sets things as they want them and takes them over from there, so nothing has to be typed or looked up.
use super::facts::text;
use super::layout_page::Shown;
use crate::also::{Also, Program, names};
use crate::app::App;
use crate::layouts::Layouts;
use crate::words::say;
use reshell_skin::{Record, Val, Who};
use reshell_sources::outputs;

pub const ORDERS: [&str; 8] = [
    "also",
    "also_done",
    "also_sound",
    "also_no_sound",
    "also_light",
    "also_no_light",
    "also_open",
    "also_close",
];

/// Every part of it in a few words. Empty when there is none.
pub fn about(a: &Also) -> String {
    let mut all = vec![];
    if let Some(s) = a.sound.first() {
        all.push(say!("sound on {name}", name = s.name));
    }
    if !a.light.is_empty() {
        all.push(say!("brightness"));
    }
    if !a.open.is_empty() {
        all.push(say!("opens {names}", names = names(&a.open)));
    }
    if !a.close.is_empty() {
        all.push(say!("closes {names}", names = names(&a.close)));
    }
    if all.is_empty() { String::new() } else { say!("Also: {what}", what = all.join(", ")) }
}

fn sound(a: &Also) -> String {
    match a.sound.first() {
        None => say!("Stays as it is."),
        Some(s) if s.muted => say!("{name}, muted.", name = s.name),
        Some(s) => say!("{name}, at {n} %.", name = s.name, n = s.volume),
    }
}

fn light(a: &Also) -> String {
    let all: Vec<String> = a.light.iter().map(|l| format!("{} %", l.1)).collect();
    match all.len() {
        0 => say!("Stays as it is."),
        1 => say!("The screen at {levels}.", levels = all[0]),
        _ => say!("The screens at {levels}.", levels = all.join(", ")),
    }
}

/// `running`: the programs that have a window now.
pub fn values(all: &Layouts, running: &[Program], shown: &Shown) -> Record {
    let layout = shown.also.as_ref().and_then(|n| all.find(n));
    let none = Also::default();
    let a = layout.map_or(&none, |l| &l.also);
    let mut programs: Vec<&Program> = a.open.iter().chain(&a.close).collect();
    programs.extend(running.iter().filter(|r| a.open.iter().chain(&a.close).all(|p| p.id != r.id)));
    programs.sort_by_cached_key(|p| p.name.to_lowercase());
    let row = |p: &&Program| {
        Record::from([
            ("id".into(), text(&p.id)),
            ("name".into(), text(&p.name)),
            ("opens".into(), Val::Flag(a.open.iter().any(|o| o.id == p.id))),
            ("closes".into(), Val::Flag(a.close.iter().any(|o| o.id == p.id))),
        ])
    };
    Record::from([
        ("also_name".into(), text(layout.map_or("", |l| &l.name))),
        ("also_sound".into(), text(sound(a))),
        ("also_has_sound".into(), Val::Flag(!a.sound.is_empty())),
        ("also_light".into(), text(light(a))),
        ("also_has_light".into(), Val::Flag(!a.light.is_empty())),
        ("also_programs".into(), Val::List(programs.iter().map(row).collect())),
    ])
}

impl App {
    /// An order of this page, or the one that opens it. `told` is what the page with the layouts remembered until now.
    pub(super) fn obey_also(&mut self, order: &str, who: &Who, told: Shown) -> Result<(), String> {
        let id = self.entry_id(who).unwrap_or_default();
        if order == "also" {
            self.layout_page.also = Some(id);
            // Both answer a moment later. By the time the person clicks they are known.
            self.hub.look_at_light();
            self.programs.read();
            return Ok(());
        }
        let Some(name) = told.also.filter(|_| order != "also_done") else { return Ok(()) };
        self.layout_page.also = Some(name.clone());
        let running = self.programs_with_windows();
        let lights = self.hub.lights.levels().clone();
        let Some(l) = self.layouts.all.iter_mut().find(|l| l.name == name) else { return Ok(()) };
        let a = &mut l.also;
        let program = a.open.iter().chain(&a.close).chain(&running).find(|p| p.id == id).cloned();
        match order {
            "also_sound" => {
                let now = outputs::now();
                a.sound = vec![now.ok_or("Windows does not say which sound output is in use.")?];
            }
            "also_no_sound" => a.sound.clear(),
            "also_light" if lights.is_empty() => {
                return Err("None of the screens says how bright it is.".into());
            }
            "also_light" => a.light = lights,
            "also_no_light" => a.light.clear(),
            "also_open" => program.map_or(Ok(()), |p| a.flip_open(p))?,
            "also_close" => program.map_or(Ok(()), |p| a.flip_close(p))?,
            _ => return Ok(()),
        }
        self.keep_layouts()
    }

    /// Windows came or went, and the list of programs on this page with them.
    pub fn windows_for_layout(&mut self) {
        self.news_for_panel |= self.layout_page.also.is_some();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::layouts::Layout;
    use reshell_sources::outputs::Output;

    fn p(name: &str) -> Program {
        Program { id: name.to_lowercase(), name: name.into() }
    }

    #[test]
    fn it_says_what_else_happens() {
        let sound = Output { id: "a".into(), name: "Speakers".into(), volume: 40, muted: false };
        let mut also = Also { sound: vec![sound], light: vec![(1, 60), (2, 30)], ..Also::default() };
        also.open = vec![p("Mail"), p("Notes")];
        also.close = vec![p("Game")];
        assert_eq!(about(&also), "Also: sound on Speakers, brightness, opens Mail, Notes, closes Game");
        assert_eq!(
            (about(&Also::default()), super::sound(&also)),
            (String::new(), "Speakers, at 40 %.".into())
        );
        let all = Layouts {
            all: vec![Layout { name: "Work".into(), also, ..Layout::default() }],
            ..Layouts::default()
        };
        let v = values(&all, &[p("Browser"), p("Mail")], &Shown::at("Work"));
        assert_eq!(v["also_light"].show(), "The screens at 60 %, 30 %.");
        let Val::List(rows) = &v["also_programs"] else { panic!() };
        let rows: Vec<_> =
            rows.iter().map(|r| (r["name"].show(), r["opens"].holds(), r["closes"].holds())).collect();
        let row = |n: &str, o, c| (n.to_string(), o, c);
        assert_eq!(
            rows,
            [
                row("Browser", false, false),
                row("Game", false, true),
                row("Mail", true, false),
                row("Notes", true, false)
            ]
        );
        assert_eq!(values(&all, &[], &Shown::default())["also_name"].show(), "");
    }
}
