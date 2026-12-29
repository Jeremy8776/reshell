//! Going from folder to folder as in a file manager: to a place by name, back, forward, and up by the names in an address bar.
//!
//! For the folder that a source shows there are two more things to show, kept beside its answer under names that no source
//! can have: the way to it as a list (`of = "data.files.way"`), and whether there is a way back or forward.
//!
//! Invariants:
//! - Only the person goes to a place by name: with a click, or with Enter in a field. See `read_on.rs`.
//! - A skin says a name or shows a field, and the program finds the folder. It comes back through [`Session::arrive`].
use crate::branches::{files_of, whole as is_computer};
use crate::effect::Effect;
use crate::feed::{Answer, COMPUTER, FOLDERS, Fed, Origin, RECYCLE_BIN, source_of};
use crate::places::{DEEPEST, panel_of};
use crate::reader::{Reader, did_you_mean};
use crate::session::{Session, Who};
use crate::skin::{Action, Kind, Part, Skin, Source};
use crate::tabs::{TabDo, Which};
use crate::tabs::{only_one, tabs_name, tabs_of};
use crate::value::{Name, Record, Val};
use std::collections::BTreeMap;
use std::rc::Rc;

/// Places that a panel remembers in each direction.
const MOST_STEPS: usize = 100;

/// Flags of a folder that depend on the panel. `going`: it waits for a folder that was named or typed.
pub(crate) const STEPS: [&str; 3] = ["back", "forward", "going"];
/// What each entry of a way knows.
pub(crate) const WAY_FIELDS: [&str; 2] = ["name", "last"];

/// Where `"go name …"` leads.
#[derive(Clone, Debug, PartialEq)]
pub enum To {
    /// The entry that was clicked: a folder in a list, or a part of the way.
    Item,
    /// What is typed in this text of the skin.
    My(String),
    /// "Computer", "Recycle Bin", or one of [`FOLDERS`].
    Known(String),
    /// The folder that is shown.
    Here,
    /// The one that the entry which was clicked is in.
    Around,
    /// The one that the source begins at.
    Top,
}

/// Where that is shown.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Whither {
    /// In place of the folder that is there. Where the person was is the first place on the way back.
    Here,
    /// The panel begins there, with nothing from before.
    Fresh,
    /// In a new tab.
    Tab,
    /// The same, while the one that is shown stays.
    TabBehind,
    /// In another window of this panel of the skin.
    Window(usize),
}

/// The places before and after the one that a panel shows. The last of each is the nearest.
#[derive(Clone, Default)]
pub(crate) struct Steps {
    back: Vec<Vec<String>>,
    forward: Vec<Vec<String>>,
    going: bool,
}

/// The name under which the way of a source is kept.
pub(crate) fn way_name(feed: &str) -> String {
    format!("{feed}/way")
}
/// The source that this is the way of.
pub(crate) fn way_of(name: &str) -> Option<&str> {
    name.strip_suffix("/way")
}
pub(crate) fn steps_name(feed: &str) -> String {
    format!("{feed}/steps")
}

/// Whether a panel can go back and forward in the folder of this source. `None`: it has never gone anywhere.
pub fn steps_of<'a>(fed: &'a Fed, feed: &str) -> Option<&'a Record> {
    fed.get(&steps_name(feed)).map(|a| &a.values)
}

/// The entries of an address bar: `top`, and each folder from there down to the one that is shown.
pub fn crumbs(top: &str, place: &[String]) -> Vec<Record> {
    let names = std::iter::once(top).chain(place.iter().map(String::as_str));
    let one = |(i, name): (usize, &str)| {
        let name = ("name".to_string(), Val::Text(name.into()));
        Record::from([name, ("last".into(), Val::Flag(i == place.len()))])
    };
    names.enumerate().map(one).collect()
}

/// Keep an answer, and the way that is in it.
pub fn keep(fed: &mut Fed, feed: &str, answer: &Rc<Answer>) {
    if !answer.way.is_empty() {
        let list = answer.way.clone();
        fed.insert(way_name(feed), Rc::new(Answer { list, known: true, ..Default::default() }));
        if let Some(one) = only_one(&answer.way).filter(|_| !fed.contains_key(&tabs_name(feed))) {
            fed.insert(tabs_name(feed), Rc::new(one));
        }
    }
    fed.insert(feed.into(), answer.clone());
}

impl Session {
    /// The panel in which something goes elsewhere. In a menu that is the one where the menu was asked for or opened from.
    pub(crate) fn goes_in(&self, key: &str) -> String {
        let panel = panel_of(key);
        let opener = self.openers.get(panel).filter(|_| !self.rooms.contains_key(panel));
        self.about.get(panel).map(|a| &a.panel).or(opener).map_or(panel, |p| p).into()
    }

    /// The person goes there. Where they were is the first place on the way back.
    pub(crate) fn step(&mut self, panel: &str, feed: &str, to: Vec<String>) {
        let from = self.place(panel, feed).to_vec();
        if from == to {
            return;
        }
        self.go(panel, feed, to);
        let steps = self.steps(panel, feed);
        steps.forward.clear();
        steps.back.push(from);
        if steps.back.len() > MOST_STEPS {
            steps.back.remove(0);
        }
        self.tell_steps(panel, feed);
    }

    fn steps(&mut self, panel: &str, feed: &str) -> &mut Steps {
        self.room(panel).steps.entry(feed.into()).or_default()
    }

    /// `"back name"` and `"forward name"`.
    pub(crate) fn step_again(&mut self, panel: &str, feed: &str, back: bool) {
        // Without a room it has never gone anywhere.
        if !self.rooms.contains_key(panel) {
            return;
        }
        let now = self.place(panel, feed).to_vec();
        let s = self.steps(panel, feed);
        let (from, to) = if back { (&mut s.back, &mut s.forward) } else { (&mut s.forward, &mut s.back) };
        // A folder that is gone was left for the one around it, which can be the next one on the way as well.
        while from.last() == Some(&now) {
            from.pop();
        }
        if let Some(next) = from.pop() {
            to.push(now);
            self.go(panel, feed, next);
        }
        self.tell_steps(panel, feed);
    }

    /// For buttons that show whether they lead anywhere.
    pub(crate) fn tell_steps(&mut self, panel: &str, feed: &str) {
        let now = self.place(panel, feed).to_vec();
        let Some(r) = self.rooms.get_mut(panel) else { return };
        let Some(s) = r.steps.get(feed) else { return };
        let any = |all: &[Vec<String>]| Val::Flag(all.iter().any(|p| *p != now));
        let values = Record::from([
            ("back".into(), any(&s.back)),
            ("forward".into(), any(&s.forward)),
            ("going".into(), Val::Flag(s.going)),
        ]);
        let known = r.fed.get(&steps_name(feed)).is_some_and(|a| a.values == values);
        if !known {
            r.fed.insert(steps_name(feed), Rc::new(Answer { values, known: true, ..Default::default() }));
        }
    }

    /// The program looks for the folder that this panel wants to show, or has stopped looking.
    pub fn going(&mut self, panel: &str, feed: &str, yes: bool) {
        // It may have closed meanwhile.
        if yes || self.rooms.contains_key(panel) {
            self.steps(panel, feed).going = yes;
            self.tell_steps(panel, feed);
        }
    }

    /// `"explorer name"`: the folder that is shown, in Windows' own Explorer.
    pub(crate) fn in_explorer(&mut self, who: &Who, feed: &str) {
        let place = self.place(&self.goes_in(&who.key), feed).to_vec();
        self.effects.push(Effect::InExplorer(feed.into(), place));
    }

    /// `"go name …"`.
    pub(crate) fn go_to(&mut self, skin: &Skin, who: &Who, feed: String, to: To) {
        self.lead(skin, who, feed, to, Whither::Here);
    }

    /// The same, here, in a tab or in another window.
    pub(crate) fn lead(&mut self, skin: &Skin, who: &Who, feed: String, to: To, into: Whither) {
        let panel = self.goes_in(&who.key);
        let place = match to {
            To::Known(name) => return self.effects.push(Effect::Go { panel, feed, to: name, into }),
            To::My(name) => {
                let to = self.my.get(&name).map(Val::show).unwrap_or_default();
                return self.effects.push(Effect::Go { panel, feed, to, into });
            }
            To::Item => match self.path_of_item(skin, &who.key) {
                Some(to) => return self.effects.push(Effect::Go { panel, feed, to, into }),
                None => self.place_of_item(skin, &who.key, &feed),
            },
            To::Here => Some(self.place(&panel, &feed).to_vec()),
            To::Around => {
                self.file(skin, &who.key).filter(|f| f.0 == feed).map(|(_, place, f)| f.place(place))
            }
            To::Top => Some(vec![]),
        };
        if let Some(place) = place {
            self.arrive(&panel, &feed, place, into);
        }
    }

    /// The `path` of an entry of a list of the skin's own, or of the panel about it.
    fn path_of_item(&self, skin: &Skin, key: &str) -> Option<String> {
        let own = match self.entry_at(skin, key) {
            Some((of, _)) => matches!(of, Source::My(_)),
            None => self.about.get(panel_of(key)).is_some_and(|a| a.feed.is_empty()),
        };
        let path = self.entry(skin, key).filter(|_| own)?.get("path")?.show();
        Some(path).filter(|p| !p.is_empty())
    }

    /// Where the entry with this key is, for a source that shows the whole computer.
    fn place_of_item(&self, skin: &Skin, key: &str, feed: &str) -> Option<Vec<String>> {
        if let Some((Source::Data(of), i)) = self.entry_at(skin, key)
            && let Some(of) = way_of(of)
        {
            let shown = self.fed_of(panel_of(key)).get(of).filter(|_| of == feed)?;
            return Some(shown.place.get(..i)?.to_vec());
        }
        let at = self.about.get(panel_of(key)).filter(|a| a.file.is_none());
        if let Some(a) = at.filter(|a| tabs_of(&a.feed) == Some(feed)) {
            let Val::Num(id) = a.entry.get("id")? else { return None };
            return self.place_of_tab(&a.panel, feed, Some(*id as u64), 0);
        }
        if let Some((Source::Data(of), i)) = self.entry_at(skin, key)
            && tabs_of(of) == Some(feed)
        {
            return self.place_of_tab(panel_of(key), feed, None, i);
        }
        let (of, place, file) = self.file(skin, key)?;
        let fits = file.folder && is_computer(skin, &of) && is_computer(skin, feed);
        // `arrive` sees to it that it is not too deep.
        fits.then(|| file.way(place))
    }

    /// It waits for a folder, whatever the skin says about being open from the start.
    pub fn stay_closed(&mut self, panel: &str) {
        self.open.insert(panel.into(), false);
    }

    /// The folder is known, or the program has found it.
    pub fn arrive(&mut self, panel: &str, feed: &str, place: Vec<String>, into: Whither) {
        if place.len() > DEEPEST {
            return;
        }
        match into {
            Whither::Here => self.step(panel, feed, place),
            Whither::Fresh => {
                self.rooms.remove(panel);
                self.go(panel, feed, place);
            }
            Whither::Tab => self.open_tab(panel, feed, place, false),
            Whither::TabBehind => self.open_tab(panel, feed, place, true),
            Whither::Window(window) => {
                self.effects.push(Effect::Another { window, at: Some((feed.into(), place)) })
            }
        }
    }
}

/// Reads what stands behind `go`: the name of a source, and where to go.
pub(crate) fn read(with: &str) -> Result<Action, String> {
    let how = "go is written as \"go files item\", \"go files Downloads\" or \"go files my.path\", with the name of \
               your source";
    let (feed, to) = with.split_once(' ').ok_or(how)?;
    Ok(Action::Go(feed.into(), read_to(to.trim(), how)?))
}

/// One place by its name.
pub(crate) fn read_to(to: &str, how: &str) -> Result<To, String> {
    Ok(match to {
        "item" => To::Item,
        "here" => To::Here,
        "around" => To::Around,
        t if [COMPUTER, RECYCLE_BIN].contains(&t) || FOLDERS.contains(&t) => To::Known(t.into()),
        t => match Name::parse(t) {
            Ok(Name::My(n)) => To::My(n),
            _ => {
                let hint = did_you_mean(
                    t,
                    FOLDERS.into_iter().chain([COMPUTER, RECYCLE_BIN, "item", "here", "around"]),
                );
                return Err(format!("there is no way to go to \"{t}\"{hint}. {how}"));
            }
        },
    })
}

/// Mistakes with these actions that only show when the whole file has been read.
pub(crate) fn check(rd: &Reader, skin: &Skin, at: usize, a: &Action) {
    let folder = |n: &str| skin.feed(n).is_some_and(|f| matches!(f.from, Origin::Folder { .. }));
    let (word, feed) = match a {
        Action::Back(n) => ("back", n),
        Action::Forward(n) => ("forward", n),
        Action::Go(n, _) => ("go", n),
        Action::Tab(n, _) => ("tab", n),
        Action::Another(_, Some((n, _))) => ("another", n),
        Action::Explorer(n) => ("explorer", n),
        _ => return,
    };
    if !folder(feed) {
        let hint = did_you_mean(feed, skin.feeds.iter().map(|f| f.name.as_str()).filter(|n| folder(n)));
        let what = format!("needs a source called \"{feed}\" with from = \"folder\"{hint}");
        return rd.report(at, format!("\"{word} {feed}\" {what}"));
    }
    if matches!(a, Action::Explorer(_)) {
        if !is_computer(skin, feed) {
            rd.report(at, format!("\"explorer {feed}\" needs a source with folder = \"Computer\""));
        }
        return;
    }
    let to = match a {
        Action::Go(_, to) | Action::Tab(_, TabDo::New { to, .. }) | Action::Another(_, Some((_, to)))
            if !matches!(to, To::Here | To::Top) =>
        {
            to
        }
        Action::Tab(_, TabDo::Show(Which::Item) | TabDo::Close(Which::Item)) => {
            let its = |p: &Part| matches!(&p.kind, Kind::List { of: Source::Data(n), .. } if tabs_of(n) == Some(feed));
            if !skin.parts.iter().any(its) {
                rd.report(
                    at,
                    format!("\"item\" is a tab here, which needs a list with of = \"data.{feed}.tabs\""),
                );
            }
            return;
        }
        _ => return,
    };
    let lists = |fits: &dyn Fn(&str) -> bool| {
        skin.parts.iter().any(|p| matches!(&p.kind, Kind::List { of: Source::Data(n), .. } if fits(n)))
    };
    // A part of its own way lies in what has been allowed, whatever that is. So does the folder of one of its files.
    let own_way = *to == To::Item && lists(&|n| [way_of(n), tabs_of(n)].contains(&Some(feed)))
        || *to == To::Around && lists(&|n| source_of(n) == feed);
    if *to == To::Around && !own_way {
        return rd.report(at, format!("\"go {feed} around\" only works in a list of this source"));
    }
    if !own_way && !is_computer(skin, feed) {
        let what = "only a source with folder = \"Computer\" can go to any folder";
        return rd.report(at, format!("\"go {feed}\": {what}. Use \"enter item\" and \"up {feed}\" here"));
    }
    if matches!(to, To::Known(n) if n == RECYCLE_BIN) && !skin.asks.folders.iter().any(|f| f == RECYCLE_BIN) {
        let what = "needs permission: add \"Recycle Bin\" to folders under [permissions]";
        return rd.report(at, format!("\"{word} {feed} {RECYCLE_BIN}\" {what}"));
    }
    let own_list = skin.parts.iter().any(|p| matches!(p.kind, Kind::List { of: Source::My(_), .. }));
    if *to == To::Item && !own_way && !own_list && !lists(&|n| is_computer(skin, files_of(n))) {
        let what = "only works in a list of this source or of its way";
        rd.report(at, format!("\"go {feed} item\" {what}, such as of = \"data.{feed}.way\""));
    }
}

/// So that `Room` can have one for each source.
pub(crate) type AllSteps = BTreeMap<String, Steps>;
