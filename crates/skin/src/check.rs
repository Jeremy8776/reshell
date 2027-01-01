//! Mistakes that only show when the whole file has been read: parts that hold themselves, states that
//! nobody switches, values that nobody sets.
use crate::branches::tree_name;
use crate::chosen::chosen_name;
use crate::condition::BUILT_IN;
use crate::control::{Control, Dial};
use crate::entry::{PROGRAM_FIELDS, SCREEN_FIELDS, TRAY_FIELDS};
use crate::feed::Origin;
use crate::go::To;
use crate::props::Place;
use crate::read::Seen;
use crate::read_feed;
use crate::read_tiles;
use crate::reader::{Reader, did_you_mean};
use crate::skin::*;
use crate::tabs::TabDo;
use crate::value::Name;
use std::collections::BTreeSet;

/// Parts of one panel in all its states together, not counting how often a list repeats them.
const MOST_AT_ONCE: usize = 2000;
/// The pages of the control panel are states of one panel, and only one of them is there at a time. It is not a file of somebody else.
const MOST_OF_OURS: usize = 4 * MOST_AT_ONCE;

fn most(rd: &Reader) -> usize {
    if rd.own { MOST_OF_OURS } else { MOST_AT_ONCE }
}
const DEEPEST: usize = 24;

pub fn check(rd: &Reader, src: &str, skin: &Skin, seen: &Seen) {
    names(rd, skin, seen);
    if nesting(rd, skin, seen) {
        places(rd, skin, seen);
    }
    read_feed::check(rd, src, skin, seen);
    crate::ask::check(rd, src, skin, &seen.ask);
    read_tiles::check(rd, skin, &seen.windows);
    crate::graph::check(rd, skin, seen);
    crate::drawings::check(rd, skin, seen);
    crate::check_apps::check(rd, src, skin, seen);
    states(rd, skin, seen);
    values(rd, src, skin, seen);
    actions(rd, skin, seen);
}

fn names(rd: &Reader, skin: &Skin, seen: &Seen) {
    for (p, at) in skin.parts.iter().zip(&seen.parts) {
        if skin.panel(&p.name).is_some() {
            rd.report(*at, format!("\"{}\" is a panel already. Give the part another name", p.name));
        }
    }
}

/// Everything a part can hold, in any of its states.
pub fn inside(skin: &Skin, part: usize) -> Vec<usize> {
    let p = &skin.parts[part];
    let props = std::iter::once(&p.base).chain(p.when.iter().map(|w| &w.1)).chain(&p.new).chain(&p.gone);
    let mut out: Vec<usize> = props.flat_map(|p| p.content.iter().flat_map(|c| c.iter().copied())).collect();
    if let Kind::List { each, more, none, heads, .. } = &p.kind {
        out.extend([Some(*each), *more, *none, *heads].into_iter().flatten());
    }
    out
}

pub fn panel_content(p: &Panel) -> impl Iterator<Item = usize> {
    let all = std::iter::once(&p.base).chain(p.when.iter().map(|w| &w.1));
    all.flat_map(|p| p.content.iter().flat_map(|c| c.iter().copied()))
}

/// The names of the parts that no panel and no part holds.
pub fn loose(skin: &Skin) -> Vec<&str> {
    let mut held = vec![false; skin.parts.len()];
    let parts = (0..skin.parts.len()).flat_map(|p| inside(skin, p));
    parts.chain(skin.panels.iter().flat_map(panel_content)).for_each(|p| held[p] = true);
    skin.parts.iter().zip(held).filter(|(_, h)| !h).map(|(p, _)| &p.name[..]).collect()
}

struct Walk<'a> {
    skin: &'a Skin,
    seen: &'a Seen,
    rd: &'a Reader<'a>,
    /// Size of what each part holds, itself included. `None` while it is being worked out.
    done: Vec<Option<usize>>,
    open: Vec<usize>,
}

impl Walk<'_> {
    fn size(&mut self, part: usize, in_list: bool) -> Option<usize> {
        let (p, at) = (&self.skin.parts[part], self.seen.parts[part]);
        let is_list = matches!(p.kind, Kind::List { .. });
        if self.open.contains(&part) {
            self.rd.report(at, format!("[part.{}] holds itself", p.name));
            return None;
        }
        if self.open.len() >= DEEPEST {
            self.rd.report(at, format!("parts can be at most {DEEPEST} deep inside each other"));
            return None;
        }
        if is_list && in_list {
            self.rd.report(at, "a list cannot be inside another list");
            return None;
        }
        if let Some(n) = self.done[part].filter(|_| !in_list) {
            return Some(n);
        }
        self.open.push(part);
        let mut sum = Some(1usize);
        for i in inside(self.skin, part) {
            let n = self.size(i, in_list || is_list);
            sum = sum.zip(n).map(|(a, b)| a.saturating_add(b));
            if sum.is_none_or(|s| s > most(self.rd)) {
                break;
            }
        }
        self.open.pop();
        self.done[part] = sum;
        sum
    }
}

fn nesting(rd: &Reader, skin: &Skin, seen: &Seen) -> bool {
    let mut w = Walk { skin, seen, rd, done: vec![None; skin.parts.len()], open: vec![] };
    let mut good = true;
    for i in 0..skin.parts.len() {
        good &= w.size(i, false).is_some();
        if !good {
            return false;
        }
    }
    for (p, at) in skin.panels.iter().zip(&seen.panels) {
        let n = panel_content(p).fold(0usize, |n, i| n.saturating_add(w.done[i].unwrap_or(0)));
        if n > most(rd) {
            rd.report(*at, format!("[panel.{}] holds more than {} parts", p.name, most(rd)));
            good = false;
        }
    }
    good
}

/// All parts that can be in a panel, in any state.
pub fn parts_of(skin: &Skin, panel: usize) -> BTreeSet<usize> {
    all_in(skin, panel_content(&skin.panels[panel]).collect())
}

/// These parts and everything in them.
pub(crate) fn all_in(skin: &Skin, mut todo: Vec<usize>) -> BTreeSet<usize> {
    let mut been = BTreeSet::new();
    while let Some(i) = todo.pop() {
        if been.insert(i) {
            todo.extend(inside(skin, i));
        }
    }
    been
}

fn holds(skin: &Skin, panel: usize, name: &str) -> bool {
    parts_of(skin, panel).into_iter().any(|i| skin.parts[i].name == name)
}

fn places(rd: &Reader, skin: &Skin, seen: &Seen) {
    for (p, at) in skin.panels.iter().zip(&seen.panels).filter(|p| p.0.shortcut).skip(1) {
        rd.report(*at, format!("only one panel can have the shortcut, so [panel.{}] cannot", p.name));
    }
    for (p, at) in skin.panels.iter().zip(&seen.panels).filter(|p| p.0.windows_key).skip(1) {
        rd.report(*at, format!("only one panel can have the Windows key, so [panel.{}] cannot", p.name));
    }
    opens_folders(rd, skin, seen);
    for (i, (p, at)) in skin.panels.iter().zip(&seen.panels).enumerate().filter(|p| p.1.0.alt_tab) {
        let lists = |i: usize| {
            matches!(&skin.parts[i].kind, Kind::List { of: Source::Apps { recent: true, .. }, .. })
        };
        if skin.panels[..i].iter().any(|p| p.alt_tab) {
            rd.report(*at, format!("only one panel can have Alt+Tab, so [panel.{}] cannot", p.name));
        } else if !parts_of(skin, i).into_iter().any(lists) {
            rd.report(*at, "alt_tab needs a list of the windows in the panel, with of = \"apps.recent\"");
        }
    }
    for (i, (p, at)) in skin.panels.iter().zip(&seen.panels).enumerate() {
        let free = p.base.place == Some(Place::Free);
        if p.drag && !p.window && !free && skin.edge(i).is_none() {
            rd.report(*at, "drag needs place = \"free\" or an edge, such as \"bottom\"");
        }
        if let Some(n) = &p.handle {
            if !p.drag {
                rd.report(*at, "handle needs drag = true");
            } else if !holds(skin, i, n) {
                rd.report(*at, format!("handle must be a part in the panel, and there is no \"{n}\" in it"));
            }
        }
        if p.window && !free {
            rd.report(*at, "window = true needs place = \"free\", or no place at all");
        }
        if p.window && p.layer == Layer::Desktop {
            rd.report(*at, "window = true needs layer = \"normal\" or \"top\"");
        }
        if p.window && p.screens.is_some() {
            rd.report(*at, "a panel with window = true is there once, so leave out screens");
        }
        if p.throw.is_some() && !free {
            rd.report(*at, "throw needs place = \"free\"");
        } else if p.throw.is_some() && !p.drag {
            rd.report(*at, "throw needs drag = true");
        }
        if p.reserve && skin.edge(i).is_none() {
            rd.report(*at, "reserve needs a place at an edge, such as \"bottom\"");
        }
        if !p.mouse {
            let needs = [("drag", p.drag), ("slide_away", p.slide_away), ("window", p.window)];
            for (n, _) in needs.into_iter().filter(|n| n.1) {
                rd.report(
                    *at,
                    format!(
                        "with mouse = false the mouse goes through the panel, so it cannot have {n} = true"
                    ),
                );
            }
        }
        if p.slide_away && skin.edge(i).is_none() {
            rd.report(*at, "slide_away needs a place at an edge, such as \"bottom\"");
        } else if p.slide_away && p.reserve {
            rd.report(*at, "a bar with slide_away = true keeps no room, so leave out reserve");
        }
        for props in std::iter::once(&p.base).chain(p.when.iter().map(|w| &w.1)) {
            let Some(Place::Beside { panel, part }) = &props.place else { continue };
            if let Some(n) = part.as_ref().filter(|n| !holds(skin, *panel, n)) {
                let other = &skin.panels[*panel].name;
                rd.report(*at, format!("there is no \"{n}\" in [panel.{other}]"));
            }
            if before(skin, *panel).contains(&i) || *panel == i {
                rd.report(*at, format!("[panel.{}] would stand beside itself", p.name));
            }
        }
    }
}

/// The one that opens in place of Explorer.
fn opens_folders(rd: &Reader, skin: &Skin, seen: &Seen) {
    let mut before = false;
    for (p, at) in skin.panels.iter().zip(&seen.panels) {
        let Some(feed) = &p.explorer else { continue };
        let whole =
            |f: &crate::Feed| matches!(&f.from, crate::Origin::Folder { folder, .. } if folder == "Computer");
        if before {
            rd.report(
                *at,
                format!("only one panel can open in place of Explorer, so [panel.{}] cannot", p.name),
            );
        } else if !p.window {
            rd.report(*at, "explorer needs window = true");
        } else if !skin.feed(feed).is_some_and(whole) {
            let what = "explorer must be the name of a source with folder = \"Computer\", such as \"files\"";
            rd.report(*at, format!("{what}, not \"{feed}\""));
        }
        before = true;
    }
}

/// The panels that need their place before this one can have one.
pub fn before(skin: &Skin, panel: usize) -> BTreeSet<usize> {
    let mut out = BTreeSet::new();
    let mut todo = vec![panel];
    while let Some(i) = todo.pop() {
        let p = &skin.panels[i];
        for props in std::iter::once(&p.base).chain(p.when.iter().map(|w| &w.1)) {
            if let Some(Place::Beside { panel, .. }) = &props.place
                && out.insert(*panel)
            {
                todo.push(*panel);
            }
        }
    }
    out
}

fn states(rd: &Reader, skin: &Skin, seen: &Seen) {
    let switched: BTreeSet<&str> = skin
        .ons()
        .flat_map(On::all)
        .filter_map(|a| match a {
            Action::State(_, _, s) => Some(s.as_str()),
            _ => None,
        })
        .collect();
    let scripts = skin.panels.iter().any(|p| p.script.is_some());
    let things =
        || skin.panels.iter().map(|p| p.name.as_str()).chain(skin.parts.iter().map(|p| p.name.as_str()));
    let known = |of: &str| things().any(|n| n == of);
    for (at, c) in seen.conditions.borrow().iter() {
        c.visit(&mut |s| {
            let Ok((of, state)) = s else { return };
            if let Some(of) = of.filter(|of| !known(of)) {
                let hint = did_you_mean(of, things());
                rd.report(*at, format!("there is no panel or part called \"{of}\"{hint}"));
            }
            // A script can switch any state, so only without one is it certain that nothing does.
            if !BUILT_IN.contains(&state) && !switched.contains(state) && !scripts {
                let hint = did_you_mean(state, BUILT_IN.into_iter().chain(switched.iter().copied()));
                let how = format!("Switch it with an action such as \"flip {state}\"");
                let more = if hint.is_empty() { how } else { hint[2..].to_string() };
                rd.report(*at, format!("nothing ever switches the state \"{state}\" on. {more}"));
            }
        });
    }
    for (at, a) in seen.actions.borrow().iter() {
        if let Action::State(_, Some(of), _) = a
            && !known(of)
        {
            let hint = did_you_mean(of, things());
            rd.report(*at, format!("there is no panel or part called \"{of}\"{hint}"));
        }
    }
}

fn values(rd: &Reader, src: &str, skin: &Skin, seen: &Seen) {
    let scripts = skin.panels.iter().any(|p| p.script.is_some());
    let of =
        |source: &Source| skin.parts.iter().any(|p| matches!(&p.kind, Kind::List { of, .. } if of == source));
    let mut fields: Vec<&str> = vec![];
    if programs(skin) {
        fields.extend(PROGRAM_FIELDS);
    }
    if of(&Source::Tray) {
        fields.extend(TRAY_FIELDS.iter().filter(|f| **f != "name" || !programs(skin)));
    }
    if of(&Source::Screens) {
        fields.extend(SCREEN_FIELDS.iter().filter(|f| !fields.contains(f)).collect::<Vec<_>>());
    }
    let feeds = skin.feeds.iter().filter(|f| {
        let names = [f.name.clone(), chosen_name(&f.name), tree_name(&f.name)];
        names.into_iter().any(|n| of(&Source::Data(n)))
    });
    let mut all: BTreeSet<&str> = feeds.flat_map(|f| f.from.fields()).collect();
    if skin.feeds.iter().any(|f| of(&Source::Data(crate::go::way_name(&f.name)))) {
        all.extend(crate::go::WAY_FIELDS);
    }
    if skin.feeds.iter().any(|f| of(&Source::Data(tree_name(&f.name)))) {
        all.extend(crate::branches::TREE_FIELDS);
    }
    if skin.feeds.iter().any(|f| of(&Source::Data(crate::tabs::tabs_name(&f.name)))) {
        all.extend(crate::tabs::TAB_FIELDS);
    }
    fields.extend(all.into_iter().filter(|f| !fields.contains(f)).collect::<Vec<_>>());
    if windows(skin) || fields.is_empty() {
        fields.extend(crate::entry::APP_FIELDS);
    }
    // How many files a menu is about. No entry of a list has it.
    if skin.panels.iter().any(|p| p.about) {
        fields.push("chosen");
        if !fields.contains(&"path") {
            fields.push("path");
        }
    }
    let own_lists = skin.parts.iter().any(|p| matches!(p.kind, Kind::List { of: Source::My(_), .. }));
    let by_hand = skin.parts.iter().filter_map(|p| match &p.kind {
        Kind::Slider(Name::My(n)) | Kind::Field(Name::My(n)) => Some(n.as_str()),
        _ => None,
    });
    let own: BTreeSet<&str> = skin.my.keys().map(String::as_str).chain(by_hand).collect();
    for (at, a) in seen.actions.borrow().iter() {
        let (n, word) = match a {
            Action::Empty(n) => (n, "to empty"),
            Action::Go(_, To::My(n))
            | Action::Tab(_, TabDo::New { to: To::My(n), .. })
            | Action::Another(_, Some((_, To::My(n)))) => (n, "to go to"),
            Action::AddItem(_, n, _) => (n, "to add"),
            _ => continue,
        };
        if !own.contains(n.as_str()) {
            let hint = did_you_mean(n, own.iter().copied());
            rd.report(*at, format!("there is no \"my.{n}\" {word}{hint}"));
        }
    }
    let lists = skin.parts.iter().filter_map(|p| match &p.kind {
        Kind::List { of: Source::My(n), .. } => Some(Name::My(n.clone())),
        _ => None,
    });
    let lists: Vec<Name> = lists.collect();
    let searches = skin.parts.iter().filter_map(|p| match &p.kind {
        Kind::List { find: Some(n), .. } => Some(Name::My(n.clone())),
        _ => None,
    });
    let sought = skin.feeds.iter().flat_map(|f| match &f.from {
        Origin::Search { find, .. } => vec![find.clone()],
        Origin::Folder { manner, .. } => manner.own().cloned().collect(),
        Origin::Items(i) => i.day.clone().into_iter().collect(),
        _ => vec![],
    });
    let sought = sought.map(Name::My);
    for n in skin.names().into_iter().cloned().chain(lists.iter().cloned()).chain(searches).chain(sought) {
        let (full, hint) = match &n {
            Name::My(n) if !scripts && !own.contains(n.as_str()) => {
                (format!("my.{n}"), did_you_mean(n, own.iter().copied()))
            }
            Name::Item(n) if !own_lists && !fields.contains(&n.as_str()) => {
                (format!("item.{n}"), did_you_mean(n, fields.iter().copied()))
            }
            _ => continue,
        };
        let help = match (&n, hint.is_empty()) {
            (_, false) => hint,
            (Name::My(n), _) => {
                let first = if lists.contains(&Name::My(n.clone())) { "[]" } else { "0" };
                format!(". Give it a first value: [my] and {n} = {first}")
            }
            _ => format!(". An entry of this list has {}", fields.join(", ")),
        };
        rd.report(src.find(&full).unwrap_or(0), format!("nothing gives \"{full}\" a value{help}"));
    }
}

/// Whether there is a list of the open windows.
pub(crate) fn windows(skin: &Skin) -> bool {
    skin.parts.iter().any(|p| matches!(p.kind, Kind::List { of: Source::Apps { .. }, .. }))
}

fn programs(skin: &Skin) -> bool {
    skin.parts.iter().any(|p| matches!(p.kind, Kind::List { of: Source::Programs(_), .. }))
}

pub(crate) fn controls(rd: &Reader, skin: &Skin, at: usize, c: Control) {
    if !skin.asks.controls.contains(&c) {
        let n = c.name();
        rd.report(at, format!("this needs permission: add control = [\"{n}\"] under [permissions]"));
    }
}

fn actions(rd: &Reader, skin: &Skin, seen: &Seen) {
    let scripts = skin.panels.iter().any(|p| p.script.is_some());
    let (windows, programs) = (windows(skin), programs(skin));
    let tray = skin.parts.iter().any(|p| matches!(p.kind, Kind::List { of: Source::Tray, .. }));
    let screens = skin.parts.iter().any(|p| matches!(p.kind, Kind::List { of: Source::Screens, .. }));
    for (at, a) in seen.actions.borrow().iter() {
        match a {
            Action::Run(f) if !scripts => {
                rd.report(
                    *at,
                    format!("\"run {f}\" needs a panel with script = and the name of a .luau file"),
                );
            }
            Action::Start(p) if !skin.asks.programs.contains(p) => {
                rd.report(
                    *at,
                    format!("\"{p}\" needs permission: add programs = [\"{p}\"] under [permissions]"),
                );
            }
            Action::Control(o) if !skin.asks.cover(*o) => controls(rd, skin, *at, o.control()),
            // Beside a list of programs it can also be meant for those.
            Action::PinItem
                if !programs && !windows && crate::read_feed::listed(skin, &|n| skin.has_clips(n)) =>
            {
                if !skin.clipboard.is_some_and(|c| c.pins) {
                    let how = "needs permission: add clipboard_pins = true under [permissions]";
                    rd.report(*at, format!("\"pin item\" {how}"));
                }
            }
            Action::StartItem | Action::PinItem => {
                let word = if *a == Action::PinItem { "pin" } else { "start" };
                if !programs && !(windows && *a == Action::PinItem) {
                    let or = if *a == Action::PinItem { ", \"apps\" or what was copied" } else { "" };
                    rd.report(*at, format!("\"{word} item\" only works in a list of \"programs\"{or}"));
                } else if !skin.asks.launch {
                    let how = "needs permission: add launch = true under [permissions]";
                    rd.report(*at, format!("\"{word} item\" {how}"));
                }
            }
            Action::Minimise(p) | Action::Maximise(p) | Action::Snap(p, _) | Action::Another(p, _)
                if !skin.panels[*p].window =>
            {
                let name = &skin.panels[*p].name;
                let word = match a {
                    Action::Minimise(_) => "minimise",
                    Action::Maximise(_) => "maximise",
                    Action::Snap(..) => "snap",
                    _ => "another",
                };
                rd.report(*at, format!("\"{word} {name}\" needs window = true in [panel.{name}]"));
            }
            Action::TypeIn(p) if !matches!(skin.parts[*p].kind, Kind::Field(_)) => {
                let name = &skin.parts[*p].name;
                rd.report(*at, format!("\"type {name}\" needs type = \"field\" in [part.{name}]"));
            }
            Action::PickItem if !screens => {
                rd.report(*at, "\"pick item\" only works in a list of \"screens\"");
            }
            Action::PressItem(_) if !tray => {
                rd.report(*at, "\"press item\" only works in a list of \"tray\"");
            }
            Action::PressItem(_) if !skin.asks.tray => {
                rd.report(*at, "\"press item\" needs permission: add tray = true under [permissions]");
            }
            Action::OpenItem
            | Action::EnterItem
            | Action::RevealItem
            | Action::CopyItem
            | Action::CopyPath
            | Action::Properties
            | Action::WindowsMenu
            | Action::Choose(_)
            | Action::VisitItem
            | Action::Up(_) => read_feed::entry_action(rd, skin, *at, a),
            Action::Go(..)
            | Action::Back(_)
            | Action::Forward(_)
            | Action::Tab(..)
            | Action::Explorer(_)
            | Action::Another(_, Some(_)) => crate::go::check(rd, skin, *at, a),
            Action::RenameItem
            | Action::RecycleItem
            | Action::RestoreItem
            | Action::CutItem
            | Action::LinkItem
            | Action::CompressItem
            | Action::ExtractItem
            | Action::Paste(_)
            | Action::NewFolder(_)
            | Action::NewFile(..)
            | Action::UndoChange => crate::change::check(rd, skin, *at, a),
            Action::AddItem(..)
            | Action::FinishItem
            | Action::RemoveItem
            | Action::UndoRemove
            | Action::ReadItems => crate::items::check_action(rd, skin, *at, a),
            Action::MuteItem | Action::UseItem | Action::MuteMicrophone | Action::NextOutput => {
                crate::mixer::check_action(rd, skin, *at, a)
            }
            Action::Unfold(_) => crate::branches::check(rd, skin, *at, a),
            Action::Answer(_) => crate::questions::check(rd, skin, *at, a),
            Action::TakeFolders if skin.panels.iter().all(|p| p.explorer.is_none()) => {
                rd.report(*at, "\"take folders\" needs a panel with explorer = and the name of a source");
            }
            Action::DismissItem | Action::DismissAll(_) => {
                read_feed::entry_action(rd, skin, *at, a);
                if read_feed::dismisses_notices(skin, a) {
                    controls(rd, skin, *at, Control::Notifications);
                }
                if *a == Action::DismissItem {
                    crate::questions::check(rd, skin, *at, a);
                }
            }
            Action::SwitchItem | Action::ShowItem if !windows => {
                let word = if *a == Action::ShowItem { "show" } else { "switch" };
                rd.report(*at, format!("\"{word} item\" only works in a list of \"apps\""));
            }
            _ => {}
        }
    }
    for (p, at) in skin.parts.iter().zip(&seen.parts) {
        if let Kind::Slider(n) = &p.kind
            && let Some(d) = Dial::of(n)
        {
            controls(rd, skin, *at, d.control());
        }
    }
    let own_lists = skin.parts.iter().any(|p| matches!(p.kind, Kind::List { of: Source::My(_), .. }));
    let about = skin.panels.iter().any(|p| p.about);
    let mut in_lists = BTreeSet::new();
    let levels = crate::mixer::sliders(rd, skin, &seen.parts);
    for each in skin.parts.iter().filter_map(|p| match &p.kind {
        Kind::List { of: Source::My(_), .. } => None,
        Kind::List { each, .. } => Some(*each),
        _ => None,
    }) {
        for i in all_in(skin, vec![each]) {
            if let Kind::Slider(Name::Item(_)) | Kind::Field(Name::Item(_)) = &skin.parts[i].kind
                && !levels.contains(&i)
            {
                let what =
                    "what is in this list cannot be changed. An \"item.\" value needs a list of your own";
                rd.report(seen.parts[i], what);
            }
            in_lists.insert(i);
        }
    }
    for (i, p) in skin.parts.iter().enumerate().filter(|p| !own_lists && !in_lists.contains(&p.0)) {
        let name = matches!(&p.kind, Kind::Field(Name::Item(n)) if n == "name" && about);
        if let Kind::Slider(Name::Item(n)) | Kind::Field(Name::Item(n)) = &p.kind
            && !name
        {
            let how = "Only a field with \"item.name\" does, in a panel with of = \"item\", for the new name of a file";
            rd.report(seen.parts[i], format!("\"item.{n}\" changes nothing here. {how}"));
        }
    }
    crate::preview::check(rd, skin, seen);
    for (i, (p, at)) in skin.panels.iter().zip(&seen.panels).enumerate() {
        if let Some(f) = skin.runs(i).first().filter(|_| scripts && p.script.is_none()) {
            let what = format!("\"run {f}\" is used in [panel.{}], which has no script = of its own", p.name);
            rd.report(*at, what);
        }
    }
}
