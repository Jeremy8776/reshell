//! What stands in the menu, and what each row does. Pure, so that it can be tested without a window.
use super::Choice;
use crate::widgets::Company;
use crate::zoom;
use reshell_skin::{Record, Val};

/// What a click on a row does.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Act {
    Do(Choice),
    /// Show the layouts in place of the rest, and go back from there.
    Layouts,
    Back,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Row {
    pub text: String,
    /// `None`: it is nothing that can be on or off.
    pub on: Option<bool>,
    /// A group begins here.
    pub first: bool,
    pub act: Act,
}

/// How everything is now, as far as the menu shows it.
pub struct State<'a> {
    /// The taskbar is hidden.
    pub hiding: bool,
    /// Panels snap to the grid, and its lines are shown.
    pub grid: (bool, bool),
    /// The names of the layouts.
    pub layouts: Vec<&'a str>,
    pub layout: Option<&'a str>,
    /// There is a way back to how it was before.
    pub before: bool,
    pub clicked: Option<Its<'a>>,
}

/// The panel that was clicked.
pub struct Its<'a> {
    pub name: &'a str,
    pub pinned: Option<bool>,
    pub joined: bool,
    /// Of a widget, which is in a group when it is joined.
    pub company: Option<Company>,
    pub bar: bool,
    /// How large its skin is, in percent, and whether that is only for this one.
    pub zoom: u16,
    pub zoom_own: bool,
}

fn row(text: impl Into<String>, act: Act) -> Row {
    Row { text: text.into(), on: None, first: false, act }
}
fn tick(text: impl Into<String>, on: bool, act: Act) -> Row {
    Row { on: Some(on), ..row(text, act) }
}
fn group(r: Row) -> Row {
    Row { first: true, ..r }
}

/// What can be done with a widget and others.
fn together(w: Company) -> Vec<Row> {
    let all = [
        (w.chosen > 1, format!("Group these {} widgets", w.chosen), Choice::Group),
        // Of two that are taken apart nobody is left in the group.
        (w.members > 2, "Take it out of the group".into(), Choice::Separate),
        (w.members > 1, "Take the group apart".into(), Choice::Apart),
        (w.more, "Choose all widgets".into(), Choice::ChooseAll),
    ];
    all.into_iter().filter(|a| a.0).map(|(_, text, to)| row(text, Act::Do(to))).collect()
}

pub fn main(s: &State) -> Vec<Row> {
    let mut all = vec![];
    // Where people look for it: a right click on the taskbar.
    let bar = s.clicked.as_ref().is_some_and(|c| c.bar);
    if bar {
        all.push(row("Task Manager", Act::Do(Choice::TaskManager)));
    }
    all.push(Row { first: bar, ..row("Control panel", Act::Do(Choice::Panel)) });
    all.push(row("Layouts", Act::Layouts));
    let mut place = vec![];
    if let Some(c) = &s.clicked {
        all.push(row(format!("Edit the file of \"{}\"", c.name), Act::Do(Choice::Edit)));
        all.push(row(format!("Switch \"{}\" off", c.name), Act::Do(Choice::Off)));
        if let Some(on) = c.pinned {
            place.push(tick("Pin it here", on, Act::Do(Choice::Pin(!on))));
        }
        match c.company {
            Some(w) => place.extend(together(w)),
            None if c.joined => place.push(row("Separate it from the others", Act::Do(Choice::Separate))),
            None => {}
        }
    }
    place.push(tick("Snap to grid", s.grid.0, Act::Do(Choice::Grid(!s.grid.0))));
    place.push(tick("Show the grid on every screen", s.grid.1, Act::Do(Choice::Lines(!s.grid.1))));
    place[0].first = true;
    all.extend(place);
    if let Some(c) = &s.clicked {
        let to = |up, word| {
            let to = zoom::step(c.zoom, up)?;
            Some(row(format!("{word} ({to}%)"), Act::Do(Choice::Zoom(Some(to)))))
        };
        let usual = c.zoom_own.then(|| row("Size of all other skins", Act::Do(Choice::Zoom(None))));
        let mut its: Vec<Row> =
            [to(true, "Larger"), to(false, "Smaller"), usual].into_iter().flatten().collect();
        its[0].first = true;
        all.extend(its);
    }
    let taskbar = if s.hiding { "Show the Windows taskbar" } else { "Hide the Windows taskbar" };
    all.push(group(row(taskbar, Act::Do(Choice::HideTaskbar(!s.hiding)))));
    all.push(group(row("Quit Reshell", Act::Do(Choice::Quit))));
    all
}

pub fn layouts(s: &State) -> Vec<Row> {
    let mut all = vec![row("Layouts", Act::Back)];
    let one = |(i, name): (usize, &&str)| tick(*name, s.layout == Some(*name), Act::Do(Choice::Layout(i)));
    all.extend(s.layouts.iter().enumerate().map(one));
    let from = all.len();
    if s.before {
        all.push(row("Back to how it was", Act::Do(Choice::LayoutBefore)));
    }
    all.push(row("Save this one...", Act::Do(Choice::Layouts)));
    all[from].first = true;
    if from > 1 {
        all[1].first = true;
    }
    all
}

/// For the panel. The place in the list is the name of a row.
pub fn values(rows: &[Row]) -> Record {
    let one = |(i, r): (usize, &Row)| {
        let label = match (r.on, r.act) {
            (Some(on), _) => format!("{}, {}", r.text, if on { "on" } else { "off" }),
            (_, Act::Back) => format!("Back from {}", r.text),
            _ => r.text.clone(),
        };
        Record::from([
            ("id".into(), Val::Text(i.to_string())),
            ("text".into(), Val::Text(r.text.clone())),
            ("label".into(), Val::Text(label)),
            ("ticked".into(), Val::Flag(r.on == Some(true))),
            ("first".into(), Val::Flag(r.first)),
            ("more".into(), Val::Flag(r.act == Act::Layouts)),
            ("back".into(), Val::Flag(r.act == Act::Back)),
        ])
    };
    Record::from([("rows".into(), Val::List(rows.iter().enumerate().map(one).collect()))])
}

#[cfg(test)]
mod tests {
    use super::*;

    const STACK: Its<'static> = Its {
        name: "Stack",
        pinned: None,
        joined: false,
        company: None,
        bar: false,
        zoom: 100,
        zoom_own: false,
    };

    #[test]
    fn a_panel_can_be_larger_or_smaller() {
        let of = |zoom, zoom_own| {
            let rows = main(&state(Some(Its { zoom, zoom_own, ..STACK })));
            let its = rows.into_iter().filter(|r| matches!(r.act, Act::Do(Choice::Zoom(_))));
            its.map(|r| (r.text, r.act, r.first)).collect::<Vec<_>>()
        };
        let to = |p| Act::Do(Choice::Zoom(p));
        assert_eq!(
            of(100, false),
            [("Larger (110%)".into(), to(Some(110)), true), ("Smaller (90%)".into(), to(Some(90)), false)]
        );
        // At the end there is no further step, and one with a size of its own can go back to that of the others.
        assert_eq!(
            of(300, true),
            [
                ("Smaller (250%)".into(), to(Some(250)), true),
                ("Size of all other skins".into(), to(None), false)
            ]
        );
    }

    fn state(clicked: Option<Its<'static>>) -> State<'static> {
        State {
            hiding: true,
            grid: (true, false),
            layouts: vec!["Work", "Play & rest"],
            layout: Some("Work"),
            before: true,
            clicked,
        }
    }
    fn texts(rows: &[Row]) -> Vec<&str> {
        rows.iter().map(|r| &r.text[..]).collect()
    }

    #[test]
    fn beside_the_clock_it_is_about_no_panel() {
        let rows = main(&state(None));
        let all = [
            "Control panel",
            "Layouts",
            "Snap to grid",
            "Show the grid on every screen",
            "Show the Windows taskbar",
            "Quit Reshell",
        ];
        assert_eq!(texts(&rows), all);
        assert_eq!(rows.iter().map(|r| r.first).collect::<Vec<_>>(), [false, false, true, false, true, true]);
        // A click turns it round.
        assert_eq!((rows[2].on, rows[2].act), (Some(true), Act::Do(Choice::Grid(false))));
        assert_eq!(rows[4].act, Act::Do(Choice::HideTaskbar(false)));
    }

    #[test]
    fn on_a_panel_it_has_what_belongs_to_that() {
        let its = |pinned, joined| Some(Its { name: "Stack & Co", pinned, joined, ..STACK });
        let rows = main(&state(its(Some(true), true)));
        assert_eq!(texts(&rows)[2..4], ["Edit the file of \"Stack & Co\"", "Switch \"Stack & Co\" off"]);
        assert_eq!((rows[4].on, rows[4].first, rows[4].act), (Some(true), true, Act::Do(Choice::Pin(false))));
        assert_eq!((rows[5].act, rows[5].first), (Act::Do(Choice::Separate), false));
        // One that cannot be dragged cannot be pinned.
        assert!(!texts(&main(&state(its(None, false)))).contains(&"Pin it here"));
    }

    #[test]
    fn a_widget_has_what_can_be_done_with_others() {
        let of = |chosen, members, more| {
            let company = Some(Company { chosen, members, more });
            let rows = main(&state(Some(Its { pinned: Some(false), joined: members > 1, company, ..STACK })));
            let from = rows.iter().position(|r| r.text == "Pin it here").unwrap() + 1;
            let to = rows.iter().position(|r| r.text == "Snap to grid").unwrap();
            rows[from..to].iter().map(|r| r.text.clone()).collect::<Vec<_>>()
        };
        assert!(of(0, 1, false).is_empty(), "it is alone on the screen");
        assert_eq!(of(0, 1, true), ["Choose all widgets"]);
        assert_eq!(of(3, 1, true), ["Group these 3 widgets", "Choose all widgets"]);
        assert_eq!(of(0, 2, true), ["Take the group apart", "Choose all widgets"]);
        assert_eq!(of(0, 3, false), ["Take it out of the group", "Take the group apart"]);
    }

    #[test]
    fn a_bar_has_the_task_manager_first() {
        let its = |bar| Some(Its { bar, ..STACK });
        let rows = main(&state(its(true)));
        assert_eq!(texts(&rows)[..2], ["Task Manager", "Control panel"]);
        assert_eq!((rows[0].act, rows[1].first), (Act::Do(Choice::TaskManager), true));
        for other in [its(false), None] {
            assert!(!texts(&main(&state(other))).contains(&"Task Manager"));
        }
    }

    #[test]
    fn the_layouts_have_a_way_back() {
        let rows = layouts(&state(None));
        assert_eq!(
            texts(&rows),
            ["Layouts", "Work", "Play & rest", "Back to how it was", "Save this one..."]
        );
        assert_eq!((rows[0].act, rows[2].act), (Act::Back, Act::Do(Choice::Layout(1))));
        assert_eq!((rows[1].on, rows[2].on), (Some(true), Some(false)));
        let none = State { layouts: vec![], before: false, ..state(None) };
        assert_eq!(texts(&layouts(&none)), ["Layouts", "Save this one..."]);
        assert!(layouts(&none)[1].first);
    }

    #[test]
    fn a_screen_reader_hears_what_is_on() {
        let Some(Val::List(rows)) = values(&main(&state(None))).remove("rows") else { panic!() };
        let label = |i: usize| rows[i]["label"].show();
        assert_eq!([label(2), label(3)], ["Snap to grid, on", "Show the grid on every screen, off"]);
        assert_eq!((&rows[1]["more"], &rows[2]["more"]), (&Val::Flag(true), &Val::Flag(false)));
    }
}
