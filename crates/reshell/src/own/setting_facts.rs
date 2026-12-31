//! The settings of Reshell as rows with a switch, and the next steps on the first page. A row is an entry of a list, so
//! all of them look and work the same: a name, a sentence, and a switch or a button.
//!
//! Its number (`id`) is the order that a click gives, see `ORDERS`. Nothing else can be ordered this way.
use super::facts::{Facts, text};
use super::folder_facts::folder_text;
use super::key_facts::{key_text, tab_text};
use super::theme_facts::wall_text;
use super::{shelf, shelves};
use crate::file_type;
use crate::startup::{self, State};
use crate::words::{self, say};
use reshell_skin::{Record, SkinKind, Val};

/// What a click on a row can order.
pub const ORDERS: [&str; 15] = [
    "taskbar",
    "startup",
    "icons",
    "folders",
    "file_type",
    "light_page",
    "windows_key",
    "alt_tab",
    "grid",
    "grid_lines",
    "wallpaper",
    "update_daily",
    "proxy",
    "quit",
    "themes",
];

/// So many letters of a path have room.
const PATH: usize = 56;

fn row(id: &str, name: String, says: impl Into<String>) -> Record {
    Record::from([
        ("id".into(), text(id)),
        ("name".into(), text(&name)),
        ("says".into(), text(says)),
        ("switch".into(), Val::Flag(false)),
        ("on".into(), Val::Flag(false)),
        ("button".into(), text("")),
        ("label".into(), text(name)),
    ])
}

fn switch(id: &str, name: String, on: bool, says: impl Into<String>) -> Record {
    let label = if on { say!("{name}, on", name = name) } else { say!("{name}, off", name = name) };
    let mut r = row(id, name, says);
    r.insert("switch".into(), Val::Flag(true));
    r.insert("on".into(), Val::Flag(on));
    r.insert("label".into(), text(label));
    r
}

fn button(id: &str, name: String, does: String, says: impl Into<String>) -> Record {
    let label = format!("{name}: {does}");
    let mut r = row(id, name, says);
    r.insert("button".into(), text(does));
    r.insert("label".into(), text(label));
    r
}

fn windows(f: &Facts) -> Vec<Record> {
    let taskbar = if f.hidden {
        say!("It is hidden for as long as Reshell runs. Ctrl and Esc show it for a moment.")
    } else {
        say!("On every screen, for as long as Reshell runs. You are asked before it goes.")
    };
    let icons = if f.icons_hidden {
        say!("They are hidden for as long as Reshell runs. Your files are still in the folder Desktop.")
    } else {
        say!("Your files stay where they are. Handy with the skin Desktop, which shows them itself.")
    };
    let start = say!("Start with Windows");
    let (says, does) = startup::words(f.startup, |p| shelf::short(p, PATH));
    let startup = match f.startup {
        State::Off | State::On => switch("startup", start, *f.startup == State::On, says),
        State::NotOurs => row("startup", start, says),
        State::OffInWindows | State::Other(_) => button("startup", start, does, says),
    };
    let double = say!("Open skins with a double-click");
    let (says, does) = file_type::words(f.file_type, |p| shelf::short(p, PATH));
    let file_type = match f.file_type {
        file_type::State::Off | file_type::State::On => {
            switch("file_type", double, *f.file_type == file_type::State::On, says)
        }
        file_type::State::NotOurs => row("file_type", double, says),
        _ => button("file_type", double, does, says),
    };
    vec![
        switch("taskbar", say!("Hide the Windows taskbar"), f.hidden, taskbar),
        startup,
        switch("icons", say!("Hide the icons on the desktop"), f.icons_hidden, icons),
        switch("folders", say!("Open folders in Reshell"), f.folders, folder_text(f)),
        file_type,
        button(
            "light_page",
            say!("Light or dark"),
            say!("Open Windows Settings"),
            say!(
                "Windows decides this for all programs. A theme does not change it, but skins can follow it."
            ),
        ),
    ]
}

fn drag(f: &Facts) -> Vec<Record> {
    vec![
        switch("grid", say!("Snap to a grid"), f.on_grid, say!("What you drag lines up by itself.")),
        switch(
            "grid_lines",
            say!("Show the grid"),
            f.grid_lines,
            say!("Lines on every screen, to line things up by."),
        ),
        row(
            "join",
            say!("Join and pin"),
            say!(
                "Drop a bar close to another one, and the two become one. Shift keeps it apart, or pulls it out again. \
                 Shift and right click on anything of Reshell to pin it."
            ),
        ),
    ]
}

/// What most people want to do after the first skin. What is done already is not there, so in the end nothing is left.
fn steps(f: &Facts) -> Vec<Record> {
    if !f.steps {
        return vec![];
    }
    let bar = f.skins.iter().any(|s| s.kind == Some(SkinKind::Bar) && f.on.contains(&s.file));
    let colours = (f.theme.is_none() && f.picked == 0 && !f.themes.is_empty())
        .then(|| (say!("Choose your colours"), say!("See the themes"), say!("One click changes everything.")))
        .map(|(name, does, says)| button("themes", name, does, says));
    let taskbar = (bar && !f.hidden).then(|| {
        let says = say!("You have a bar of your own now. Ctrl and Esc bring the old one back.");
        button("taskbar", say!("Hide the Windows taskbar"), say!("Hide it..."), says)
    });
    let startup = (*f.startup == State::Off).then(|| {
        let says = say!("Then all this is there when you sign in.");
        button("startup", say!("Start with Windows"), say!("Switch it on"), says)
    });
    [colours, taskbar, startup].into_iter().flatten().collect()
}

pub fn values(f: &Facts) -> Record {
    let keys = vec![
        switch("windows_key", say!("Windows key"), f.windows_key, key_text(f)),
        switch("alt_tab", words::keys("Alt + Tab"), f.alt_tab, tab_text(f)),
    ];
    let daily = say!("Asks GitHub once a day, and tells you. It never installs anything by itself.");
    let proxy = say!(
        "For what skins, calendars and updates get online. The proxy then sees which sites are asked. Reshell can no longer \
         see for itself that a name on the internet does not lead into your home network. It gives the proxy no name and no password."
    );
    let quit = if f.hidden || f.icons_hidden {
        say!(
            "Everything of Reshell goes away. What it hides of Windows comes back. The same skins are on when it starts \
             again."
        )
    } else {
        say!("Everything of Reshell goes away. The same skins are on when it starts again.")
    };
    let steps = steps(f);
    Record::from([
        ("set_windows".into(), Val::List(windows(f))),
        ("set_keys".into(), Val::List(keys)),
        ("set_drag".into(), Val::List(drag(f))),
        (
            "set_daily".into(),
            Val::List(vec![
                switch("update_daily", say!("Look for new versions"), f.daily, daily),
                switch("proxy", words::of(reshell_sources::PROXY_SETTING), f.proxy, proxy),
            ]),
        ),
        ("set_quit".into(), Val::List(vec![button("quit", say!("Quit"), say!("Quit Reshell"), quit)])),
        (
            "set_wall".into(),
            Val::List(vec![switch("wallpaper", say!("Themes change the wallpaper"), f.wall.0, wall_text(f))]),
        ),
        ("has_steps".into(), Val::Flag(!steps.is_empty())),
        ("steps".into(), Val::List(steps)),
    ])
}

/// The skins that are on, in the order in which they were switched on, for the first page.
pub fn now(f: &Facts) -> Vec<Record> {
    let its = f.on.iter().filter_map(|o| f.skins.iter().find(|s| s.file == *o));
    its.map(|s| shelves::row(s, f.skins, f.on, f.chosen)).collect()
}

#[cfg(test)]
mod tests {
    use super::super::facts::tests::{facts, list};
    use super::*;
    use std::path::PathBuf;

    fn ids(v: &Record, of: &str) -> Vec<String> {
        list(v, of).iter().map(|r| r["id"].show()).collect()
    }

    #[test]
    fn a_row_that_can_be_clicked_orders_something() {
        let v = values(&Facts { steps: true, ..facts(&[], None) });
        for (name, rows) in &v {
            let Val::List(rows) = rows else { continue };
            for r in rows.iter().filter(|r| r["switch"].holds() || !r["button"].show().is_empty()) {
                assert!(ORDERS.contains(&&r["id"].show()[..]), "{name}: {r:?}");
            }
        }
        let on = |f: &Facts| list(&values(f), "set_windows")[0]["label"].show();
        assert_eq!(on(&facts(&[], None)), "Hide the Windows taskbar, off");
        assert_eq!(on(&Facts { hidden: true, ..facts(&[], None) }), "Hide the Windows taskbar, on");
    }

    #[test]
    fn starting_with_windows_has_what_fits_its_state() {
        let of = |s: State| {
            let v = values(&Facts { startup: &s, ..facts(&[], None) });
            let r = &list(&v, "set_windows")[1];
            (r["switch"].holds(), r["on"].holds(), r["button"].show())
        };
        assert_eq!(of(State::Off), (true, false, "".into()));
        assert_eq!(of(State::On), (true, true, "".into()));
        assert_eq!(of(State::OffInWindows), (false, false, "Open Windows Settings".into()));
        assert_eq!(of(State::Other("a/reshell.exe".into())).2, "Start this one instead");
        // A copy beside a real setup has no say in it.
        assert_eq!(of(State::NotOurs), (false, false, "".into()));
    }

    #[test]
    fn opening_skins_has_what_fits_its_state() {
        use file_type::State::*;
        let of = |s: file_type::State| {
            let v = values(&Facts { file_type: &s, ..facts(&[], None) });
            let r = &list(&v, "set_windows")[4];
            assert_eq!(r["id"].show(), "file_type");
            (r["switch"].holds(), r["on"].holds(), r["button"].show())
        };
        assert_eq!((of(Off), of(On)), ((true, false, "".into()), (true, true, "".into())));
        assert_eq!(of(OtherInWindows), (false, false, "Open Windows Settings".into()));
        assert_eq!(of(Another("a/reshell.exe".into())).2, "Use this one instead");
        assert_eq!(of(NotOurs), (false, false, "".into()));
    }

    #[test]
    fn steps_that_are_done_go_away() {
        let bar = shelf::Found {
            group: super::super::packs::Group::Default,
            file: PathBuf::from("skins/mine/skin.toml"),
            folder: "mine".into(),
            name: "Mine".into(),
            about: String::new(),
            kind: Some(SkinKind::Bar),
            mistakes: 0,
            tile: None,
            picture: None,
            icon: None,
        };
        let theme = crate::theme::Found {
            file: "themes/moss/theme.toml".into(),
            name: "Moss".into(),
            mistakes: 0,
            colors: Default::default(),
        };
        let (skins, themes) = ([bar], [theme]);
        let f = Facts { steps: true, themes: &themes, ..facts(&skins, None) };
        assert_eq!(ids(&values(&f), "steps"), ["themes", "taskbar", "startup"]);
        assert_eq!(now(&f).len(), 1);
        let chosen = Facts { theme: Some(&themes[0].file), hidden: true, ..f.clone() };
        assert_eq!(ids(&values(&chosen), "steps"), ["startup"]);
        // Nobody hides the taskbar who has no bar.
        assert_eq!(ids(&values(&Facts { on: &[], ..f.clone() }), "steps"), ["themes", "startup"]);
        let all = values(&Facts { startup: &State::On, ..chosen });
        assert!(!all["has_steps"].holds());
        assert!(!values(&Facts { steps: false, ..f })["has_steps"].holds());
    }
}
