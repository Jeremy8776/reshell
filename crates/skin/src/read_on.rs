//! Triggers and what they do: `on.click = "toggle calendar"`, `on.timer = { every = 5, do = "run tick" }`.
use crate::chord::Chord;
use crate::control::{Dial, Level, Media, Order, PAGES, Power, Toggle};
use crate::read::Seen;
use crate::read_props::{Names, Sort};
use crate::reader::{Section, did_you_mean};
use crate::size::Side;
use crate::skin::{Action, On, Press, Switch, Trigger};
use crate::value::Name;
use crate::walk::Pick;
use toml::Spanned;
use toml::de::DeValue;

const ANYWHERE: [(&str, Trigger); 9] = [
    ("click", Trigger::Click),
    ("right_click", Trigger::RightClick),
    ("middle_click", Trigger::MiddleClick),
    ("scroll_up", Trigger::ScrollUp),
    ("scroll_down", Trigger::ScrollDown),
    ("hover", Trigger::Hover),
    ("leave", Trigger::Leave),
    ("space", Trigger::Space),
    ("made", Trigger::Made),
];
const PANELS: [(&str, Trigger); 6] = [
    ("drag", Trigger::Drag),
    ("drop", Trigger::Drop),
    ("wall", Trigger::Wall),
    ("open", Trigger::Open),
    ("close", Trigger::Close),
    ("click_outside", Trigger::ClickOutside),
];
const ACTIONS: [&str; 63] = [
    "open",
    "close",
    "toggle",
    "minimise",
    "maximise",
    "snap",
    "set",
    "clear",
    "flip",
    "switch",
    "start",
    "show",
    "next",
    "mute",
    "use",
    "press",
    "run",
    "wait",
    "volume",
    "brightness",
    "settings",
    "empty",
    "pin",
    "pick",
    "enter",
    "unfold",
    "fold",
    "reveal",
    "visit",
    "copy",
    "copy_path",
    "properties",
    "windows_menu",
    "link",
    "compress",
    "extract",
    "choose",
    "type",
    "rename",
    "recycle",
    "restore",
    "explorer",
    "cut",
    "paste",
    "new_folder",
    "new_file",
    "undo",
    "up",
    "go",
    "tab",
    "another",
    "back",
    "forward",
    "windows",
    "power",
    "media",
    "dismiss",
    "answer",
    "add",
    "finish",
    "remove",
    "read",
    "take",
];
const MOST: usize = 50;

/// `sort` is `None` for a panel.
pub fn read(s: &Section, sort: Option<Sort>, names: &Names, seen: &Seen) -> On {
    let mut on = On::default();
    let mut read = |all: &[(&'static str, Trigger)]| {
        for (key, t) in all {
            if let Some(v) = s.get(key) {
                on.at.push((*t, actions(s, key, v, names, seen)));
            }
        }
    };
    read(&ANYWHERE);
    match sort {
        None => read(&PANELS),
        Some(Sort::Slider) => read(&[("slide", Trigger::Slide)]),
        Some(Sort::Field) => read(&[("enter", Trigger::Enter)]),
        _ => {}
    }
    if s.has("key") {
        let t = s.sub("key");
        for (name, span, v) in t.in_order() {
            match Chord::parse(name) {
                // Whoever presses a key means it as much as with a click.
                Ok(c) => on.at.push((Trigger::Key(c), actions(&t, "click", v, names, seen))),
                Err(e) => t.rd.report(span.start, e),
            }
        }
    } else {
        s.get("key");
    }
    let todo = |t: &Section| {
        let v = t.get("do");
        if v.is_none() {
            t.rd.report(t.at, "do = and an action is missing here");
        }
        v.map_or(vec![], |v| actions(t, "do", v, names, seen))
    };
    if s.has("timer") {
        let t = s.sub("timer");
        // Often enough for anything on a desktop, and not often enough to keep the processor busy.
        let every = t.number("every", 0.1..=86400.0);
        if every.is_none() && !t.has("every") {
            t.rd.report(t.at, "every = and a number of seconds is missing here");
        }
        on.timer = Some((every.unwrap_or(1.0), todo(&t)));
        t.finish();
    } else {
        s.get("timer");
    }
    if s.has("change") {
        let t = s.sub("change");
        let of = t
            .text("of")
            .and_then(|(n, at)| Name::parse(n).map_err(|e| t.rd.report(at, format!("of: {e}"))).ok());
        if !t.has("of") {
            t.rd.report(t.at, "of = and a value such as \"cpu\" is missing here");
        }
        let todo = todo(&t);
        on.change = of.map(|n| (n, todo));
        t.finish();
    } else {
        s.get("change");
    }
    s.finish_ref();
    on
}

/// A state of your own, and the panel or part it belongs to when it is written as `other.state`.
pub fn state_name(s: &str) -> Result<(Option<String>, String), String> {
    let (of, state) = s.split_once('.').map_or((None, s), |(a, b)| (Some(a), b));
    let plain = |n: &str| !n.is_empty() && n.chars().all(|c| c.is_alphanumeric() || c == '_');
    if !plain(state) || !of.is_none_or(plain) {
        return Err(format!("\"{s}\" cannot be a state. Use letters, digits and _"));
    }
    if crate::condition::BUILT_IN.contains(&state)
        || Name::parse(state).is_ok() && !crate::value::came_later(state)
    {
        return Err(format!("\"{state}\" has a meaning of its own. Use another name for your state"));
    }
    Ok((of.map(String::from), state.into()))
}

/// One action or a list of them.
fn actions(s: &Section, key: &str, v: &Spanned<DeValue>, names: &Names, seen: &Seen) -> Vec<Action> {
    let all: Vec<&Spanned<DeValue>> = match v.get_ref() {
        DeValue::Array(list) => list.iter().collect(),
        _ => vec![v],
    };
    if all.len() > MOST {
        s.rd.report(v.span().start, format!("{key} can do at most {MOST} things"));
    }
    let mut out = vec![];
    for e in all {
        let at = e.span().start;
        let Some(text) = e.get_ref().as_str() else {
            s.wrong(key, e, "an action such as \"open today\", or a list of them");
            continue;
        };
        match action(s, key, text, at, names) {
            Ok(Some(a)) => {
                if by_sight(&a) && out.iter().any(|a| matches!(a, Action::Wait(_))) {
                    // What the person sees at the click can be something else later.
                    s.rd.report(at, format!("\"{text}\" cannot come after a wait"));
                }
                seen.actions.borrow_mut().push((at, a.clone()));
                out.push(a);
            }
            Ok(None) => {}
            Err(m) => s.rd.report(at, m),
        }
    }
    out
}

/// The person decides about the very thing that is on the screen.
fn by_sight(a: &Action) -> bool {
    use Action::*;
    matches!(
        a,
        VisitItem
            | RenameItem
            | RecycleItem
            | RestoreItem
            | CutItem
            | LinkItem
            | CompressItem
            | ExtractItem
            | Paste(_)
            | NewFolder(_)
            | NewFile(..)
            | UndoChange
    ) || matches!(a, AddItem(..) | FinishItem | RemoveItem | UndoRemove)
}

/// Files are only changed by a click or a key. `enter`: also with Enter in a field.
fn by_the_person(key: &str, text: &str, enter: bool) -> Result<(), String> {
    match key {
        "click" | "right_click" | "middle_click" => Ok(()),
        "enter" if enter => Ok(()),
        _ if enter => Err(format!("\"{text}\" only works in on.click, on.right_click and on.enter")),
        _ => Err(format!("\"{text}\" only works in on.click and on.right_click")),
    }
}

fn action(s: &Section, key: &str, text: &str, at: usize, names: &Names) -> Result<Option<Action>, String> {
    let (what, with) = text.trim().split_once(' ').unwrap_or((text.trim(), ""));
    let with = with.trim();
    let need = |what: &str| if with.is_empty() { Err(format!("\"{text}\" needs {what}")) } else { Ok(()) };
    let switch = match what {
        "open" | "set" | "unfold" => Switch::On,
        "close" | "clear" | "fold" => Switch::Off,
        _ => Switch::Flip,
    };
    Ok(Some(match what {
        // Older skins may have a panel with this name.
        "open" | "enter" if with == "item" && !(what == "open" && names.panels.contains(&"item")) => {
            // As with programs, nothing opens by itself.
            if key != "click" {
                return Err(format!("\"{text}\" only works in on.click"));
            }
            if what == "open" { Action::OpenItem } else { Action::EnterItem }
        }
        "reveal" | "copy" if with == "item" => {
            if !matches!(key, "click" | "right_click") {
                return Err(format!("\"{text}\" only works in on.click and on.right_click"));
            }
            if what == "copy" { Action::CopyItem } else { Action::RevealItem }
        }
        "unfold" | "fold" | "toggle" if with == "item" && !names.panels.contains(&"item") => {
            by_the_person(key, text, false)?;
            Action::Unfold(switch)
        }
        "unfold" | "fold" => return Err(format!("{what} is written as \"{what} item\"")),
        "visit" if with == "item" => {
            if key != "click" {
                return Err("\"visit item\" only works in on.click".into());
            }
            Action::VisitItem
        }
        "visit" => return Err("visit is written as \"visit item\"".into()),
        "copy_path" | "properties" | "windows_menu" if with == "item" => {
            by_the_person(key, text, false)?;
            match what {
                "copy_path" => Action::CopyPath,
                "properties" => Action::Properties,
                _ => Action::WindowsMenu,
            }
        }
        "copy_path" | "properties" | "windows_menu" => {
            return Err(format!("{what} is written as \"{what} item\""));
        }
        "choose" => {
            by_the_person(key, text, false)?;
            Action::Choose(match with {
                "all" => Pick::All,
                "none" => Pick::None,
                "others" => Pick::Others,
                _ => return Err("write \"choose all\", \"choose none\" or \"choose others\"".into()),
            })
        }
        "type" => {
            need("the name of a text field")?;
            // The keyboard is never taken away from somebody who types elsewhere.
            by_the_person(key, text, with == "none")?;
            if with == "none" {
                return Ok(Some(Action::StopTyping));
            }
            match names.part(s, (with, at)) {
                Some(p) => Action::TypeIn(p),
                None => return Ok(None),
            }
        }
        "rename" | "recycle" | "restore" | "cut" | "link" | "compress" | "extract" if with == "item" => {
            by_the_person(key, text, what == "rename")?;
            match what {
                "rename" => Action::RenameItem,
                "recycle" => Action::RecycleItem,
                "restore" => Action::RestoreItem,
                "link" => Action::LinkItem,
                "compress" => Action::CompressItem,
                "extract" => Action::ExtractItem,
                _ => Action::CutItem,
            }
        }
        "rename" | "recycle" | "restore" | "cut" | "link" | "compress" | "extract" => {
            return Err(format!("{what} is written as \"{what} item\""));
        }
        "explorer" => {
            need("the name of a source with folder = \"Computer\"")?;
            by_the_person(key, text, false)?;
            Action::Explorer(with.into())
        }
        "paste" | "new_folder" => {
            need("the name of a source with from = \"folder\"")?;
            by_the_person(key, text, false)?;
            if what == "paste" { Action::Paste(with.into()) } else { Action::NewFolder(with.into()) }
        }
        "new_file" => {
            by_the_person(key, text, false)?;
            let how = "new_file is written as \"new_file files txt\" or \"new_file files item\"";
            let (feed, ending) = with.split_once(' ').map(|w| (w.0, w.1.trim())).ok_or(how)?;
            if ending.is_empty() || !ending.chars().all(char::is_alphanumeric) {
                return Err(how.into());
            }
            Action::NewFile(feed.into(), (ending != "item").then(|| ending.to_lowercase()))
        }
        "undo" if with == "change" => {
            by_the_person(key, text, false)?;
            Action::UndoChange
        }
        "undo" if with == "remove" => {
            by_the_person(key, text, false)?;
            Action::UndoRemove
        }
        "undo" => return Err("undo is written as \"undo change\" or \"undo remove\"".into()),
        "add" | "finish" | "remove" | "read" => {
            by_the_person(key, text, what == "add")?;
            crate::items::action(what, with)?
        }
        "reveal" | "copy" => return Err(format!("{what} is written as \"{what} item\"")),
        "enter" => return Err("enter is written as \"enter item\"".into()),
        "up" | "back" | "forward" => {
            need("the name of a source with from = \"folder\"")?;
            match what {
                "up" => Action::Up(with.into()),
                "back" => Action::Back(with.into()),
                _ => Action::Forward(with.into()),
            }
        }
        "go" => {
            by_the_person(key, text, true)?;
            crate::go::read(with)?
        }
        "tab" => {
            by_the_person(key, text, true)?;
            crate::tabs::read(with)?
        }
        "another" => {
            need("the name of a panel with window = true")?;
            by_the_person(key, text, true)?;
            let (window, to) = with.split_once(' ').unwrap_or((with, ""));
            match names.panel(s, (window, at)) {
                Some(p) => crate::tabs::read_another(p, to.trim())?,
                None => return Ok(None),
            }
        }
        "open" | "close" | "toggle" => {
            need("the name of a panel")?;
            match names.panel(s, (with, at)) {
                Some(p) => Action::Panel(switch, p),
                None => return Ok(None),
            }
        }
        "minimise" | "maximise" => {
            need("the name of a panel with window = true")?;
            match names.panel(s, (with, at)) {
                Some(p) if what == "minimise" => Action::Minimise(p),
                Some(p) => Action::Maximise(p),
                None => return Ok(None),
            }
        }
        "snap" => {
            let how = "snap is written as \"snap left files\" or \"snap right files\", with the name of your window";
            let (side, name) = with.split_once(' ').ok_or(how)?;
            let side = match side {
                "left" => Side::Left,
                "right" => Side::Right,
                _ => return Err(how.into()),
            };
            match names.panel(s, (name.trim(), at)) {
                Some(p) => Action::Snap(p, side),
                None => return Ok(None),
            }
        }
        "set" | "clear" | "flip" => {
            need("the name of a state")?;
            if let Some(t) = Toggle::of(with) {
                return Ok(Some(Action::Control(Order::Flip(t, switch))));
            }
            let (of, state) = state_name(with)?;
            Action::State(switch, of, state)
        }
        "switch" if with == "item" => Action::SwitchItem,
        "switch" => return Err("switch is written as \"switch item\"".into()),
        "start" if with == "item" => {
            // Nothing starts by itself: only a click on the entry does it, or Enter while it is picked.
            if key != "click" {
                return Err("\"start item\" only works in on.click".into());
            }
            Action::StartItem
        }
        "press" if with == "item" => Action::PressItem(match key {
            "click" => Press::Left,
            "right_click" => Press::Right,
            // Programs must not be clicked by a timer.
            _ => return Err("\"press item\" only works in on.click and on.right_click".into()),
        }),
        "press" => return Err("press is written as \"press item\"".into()),
        "pin" if with == "item" => {
            if !matches!(key, "click" | "right_click") {
                return Err("\"pin item\" only works in on.click and on.right_click".into());
            }
            Action::PinItem
        }
        "pin" => return Err("pin is written as \"pin item\"".into()),
        "pick" => match (with, key) {
            ("item", "click") => Action::PickItem,
            ("all", "click") => Action::PickAll,
            ("item" | "all", _) => return Err(format!("\"{text}\" only works in on.click")),
            _ => return Err("write \"pick item\" or \"pick all\"".into()),
        },
        "dismiss" => {
            need("\"item\", or the name of a source with from = \"notifications\" or \"clipboard\"")?;
            if !matches!(key, "click" | "right_click") {
                return Err(format!("\"{text}\" only works in on.click and on.right_click"));
            }
            if with == "item" { Action::DismissItem } else { Action::DismissAll(with.into()) }
        }
        "answer" => crate::questions::read(key, text, with)?,
        // Neither a timer nor anything else but the person does one of these two.
        "windows" => match (with, key) {
            ("start", "click") => Action::WindowsStart,
            ("start", _) => return Err("\"windows start\" only works in on.click".into()),
            _ => return Err("windows is written as \"windows start\"".into()),
        },
        "show" | "next" => match (what, with, key) {
            ("show", "desktop", "click") => Action::ShowDesktop,
            ("next", "language", "click") => Action::NextLanguage,
            ("next", "output", _) => crate::mixer::read(key, text, what, with)?,
            // As with starting, no window comes to the front by itself.
            ("show", "item", "click") => Action::ShowItem,
            (_, "desktop" | "language" | "item", k) if k != "click" => {
                return Err(format!("\"{text}\" only works in on.click"));
            }
            _ => {
                return Err(
                    "write \"show desktop\", \"show item\", \"next language\" or \"next output\"".into()
                );
            }
        },
        "mute" | "use" => crate::mixer::read(key, text, what, with)?,
        "take" => match (with, key) {
            ("folders", "click") => Action::TakeFolders,
            ("folders", _) => return Err("\"take folders\" only works in on.click".into()),
            _ => return Err("take is written as \"take folders\"".into()),
        },
        "power" => {
            let all = Power::ALL.map(|p| p.0);
            let Some(p) = Power::ALL.iter().find(|p| p.0 == with) else {
                let hint = did_you_mean(with, all.into_iter());
                return Err(format!("power needs one of {}{hint}", all.join(", ")));
            };
            if key != "click" {
                return Err(format!("\"{text}\" only works in on.click"));
            }
            Action::Control(Order::Power(p.1))
        }
        "media" => {
            let all = Media::ALL.map(|m| m.0);
            let Some(m) = Media::ALL.iter().find(|m| m.0 == with) else {
                let hint = did_you_mean(with, all.into_iter());
                return Err(format!("media needs one of {}{hint}", all.join(", ")));
            };
            Action::Control(Order::Media(m.1))
        }
        "empty" => match Name::parse(with) {
            Ok(Name::My(n)) => Action::Empty(n),
            _ => return Err("empty needs a text of your own, such as \"empty my.search\"".into()),
        },
        "start" => {
            need("the name of a program")?;
            Action::Start(with.into())
        }
        "run" => {
            need("the name of a function in the script")?;
            Action::Run(with.into())
        }
        "volume" | "brightness" => {
            let to = Level::parse(with).ok_or_else(|| {
                format!(
                    "{what} needs a number up to 100, such as \"{what} 50\", \"{what} +5\" or \"{what} -5\""
                )
            })?;
            Action::Control(Order::Turn(if what == "volume" { Dial::Volume } else { Dial::Brightness }, to))
        }
        "settings" => match PAGES.iter().find(|p| p.0 == with) {
            Some(p) => Action::Control(Order::Page(p.1)),
            None => {
                let all = PAGES.map(|p| p.0);
                let hint = did_you_mean(with, all.into_iter());
                return Err(format!("settings needs one of {}{hint}", all.join(", ")));
            }
        },
        "wait" => {
            let ms = with.parse::<f32>().ok().filter(|n| (0.0..=600_000.0).contains(n));
            Action::Wait(ms.ok_or("wait needs a number of milliseconds, such as \"wait 300\"")?)
        }
        _ => {
            let hint = did_you_mean(what, ACTIONS.into_iter());
            return Err(format!("\"{what}\" is not an action. Use {}{hint}", ACTIONS.join(", ")));
        }
    }))
}
