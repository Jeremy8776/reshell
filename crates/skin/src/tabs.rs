//! Tabs: several folders of one source in one panel, of which one is shown. A list with `of = "data.files.tabs"` shows them, and
//! `"tab files …"` opens, changes and closes them. `"another window …"` opens the same panel once more, in a window of its own.
//!
//! Invariants:
//! - There is always a tab. Closing the last one closes the panel.
//! - The place of the one that is shown is in [`Room`](crate::places::Room), as without tabs. What is kept of it here is from
//!   before it was shown.
//! - Nothing of a tab that is not shown is read. It goes on when it is shown again.
use crate::effect::Effect;
use crate::feed::Answer;
use crate::go::{Steps, To, Whither, read_to, way_name};
use crate::looks::{Awaited, Looks};
use crate::places::panel_of;
use crate::session::{Session, Who};
use crate::skin::{Action, Skin, Switch};
use crate::value::{Record, Val};
use std::rc::Rc;
use std::time::Instant;

/// In one panel, for one source.
const MOST_TABS: usize = 50;
/// Closed ones that can come back.
const MOST_CLOSED: usize = 20;

/// What each entry of the list of tabs knows.
pub(crate) const TAB_FIELDS: [&str; 2] = ["name", "shown"];

/// What `"tab name …"` does.
#[derive(Clone, Debug, PartialEq)]
pub enum TabDo {
    /// `behind`: the one that is shown stays.
    New {
        to: To,
        behind: bool,
    },
    Show(Which),
    Close(Which),
    /// All but this one.
    CloseOthers,
    /// The one that was closed last comes back.
    Again,
}

/// Which tab is meant.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Which {
    /// That of the entry that was clicked.
    Item,
    Shown,
    Next,
    Previous,
    Last,
    /// Counted from 1.
    Number(usize),
}

#[derive(Clone)]
struct Tab {
    /// Tells it from the others, also when they change places.
    id: u64,
    at: Vec<String>,
    steps: Steps,
    looks: Looks,
}

#[derive(Clone)]
pub(crate) struct Tabs {
    all: Vec<Tab>,
    shown: usize,
    /// The number of the newest one.
    last: u64,
    closed: Vec<Vec<String>>,
}

impl Default for Tabs {
    fn default() -> Tabs {
        let first = Tab { id: 0, at: vec![], steps: Steps::default(), looks: Looks::default() };
        Tabs { all: vec![first], shown: 0, last: 0, closed: vec![] }
    }
}

/// The name under which the tabs of a source are kept, beside its answer. No source can have it.
pub(crate) fn tabs_name(feed: &str) -> String {
    format!("{feed}/tabs")
}
/// The source that these are the tabs of.
pub(crate) fn tabs_of(name: &str) -> Option<&str> {
    name.strip_suffix("/tabs")
}

fn entry(id: u64, name: Val, shown: bool) -> Record {
    let id = ("id".to_string(), Val::Num(id as f64));
    Record::from([id, ("name".into(), name), ("shown".into(), Val::Flag(shown))])
}

/// The list for a panel that has never gone anywhere: one tab, with the folder that the source begins at.
pub(crate) fn only_one(way: &[Record]) -> Option<Answer> {
    let name = way.first()?.get("name")?.clone();
    Some(Answer { list: vec![entry(0, name, true)], known: true, ..Default::default() })
}

impl Tabs {
    fn find(&self, which: Which, id: Option<u64>) -> Option<usize> {
        let many = self.all.len();
        match which {
            Which::Item => self.all.iter().position(|t| Some(t.id) == id),
            Which::Shown => Some(self.shown),
            Which::Next => Some((self.shown + 1) % many),
            Which::Previous => Some((self.shown + many - 1) % many),
            Which::Last => Some(many - 1),
            Which::Number(n) => Some(n.checked_sub(1)?).filter(|i| *i < many),
        }
    }
}

impl Session {
    fn tabs(&mut self, panel: &str, feed: &str) -> &mut Tabs {
        self.room(panel).tabs.entry(feed.into()).or_default()
    }

    /// After each change of a place or of the tabs, for the list that shows them.
    pub(crate) fn tell_tabs(&mut self, panel: &str, feed: &str) {
        let Some(r) = self.rooms.get_mut(panel) else { return };
        let top = r.fed.get(&way_name(feed)).and_then(|w| w.list.first()?.get("name").cloned());
        let Some(top) = top else { return };
        let one = Tabs::default();
        let (tabs, now) = (r.tabs.get(feed).unwrap_or(&one), r.at.get(feed).map_or(&[][..], |p| p));
        let list = tabs.all.iter().enumerate().map(|(i, t)| {
            let at = if i == tabs.shown { now } else { &t.at[..] };
            entry(t.id, at.last().map_or_else(|| top.clone(), |n| Val::Text(n.clone())), i == tabs.shown)
        });
        let list: Vec<_> = list.collect();
        if r.fed.get(&tabs_name(feed)).is_none_or(|a| a.list != list) {
            r.fed.insert(tabs_name(feed), Rc::new(Answer { list, known: true, ..Default::default() }));
        }
    }

    /// What is shown now is kept in its tab.
    fn lay_down(&mut self, panel: &str, feed: &str) {
        let at = self.place(panel, feed).to_vec();
        let steps = self.room(panel).steps.remove(feed).unwrap_or_default();
        let looks = self.looks(panel, feed);
        let tabs = self.tabs(panel, feed);
        let tab = &mut tabs.all[tabs.shown];
        (tab.at, tab.steps, tab.looks) = (at, steps, looks);
    }

    /// The panel shows this one, whatever it showed before.
    fn pick_up(&mut self, panel: &str, feed: &str, i: usize) {
        let tabs = self.tabs(panel, feed);
        tabs.shown = i;
        let tab = &mut tabs.all[i];
        let (at, steps, looks) =
            (tab.at.clone(), std::mem::take(&mut tab.steps), std::mem::take(&mut tab.looks));
        self.room(panel).steps.insert(feed.into(), steps);
        self.go(panel, feed, at.clone());
        if self.fed_of(panel).get(feed).is_some_and(|a| a.place == at) {
            self.begin_at_top(panel, feed);
            self.put_back(looks);
        } else {
            self.room(panel).awaited = Some(Awaited { feed: feed.into(), at, looks });
        }
        self.tell_steps(panel, feed);
    }

    /// A new tab at this place, after all others.
    pub(crate) fn open_tab(&mut self, panel: &str, feed: &str, at: Vec<String>, behind: bool) {
        if self.tabs(panel, feed).all.len() >= MOST_TABS {
            return;
        }
        let tabs = self.tabs(panel, feed);
        tabs.last += 1;
        tabs.all.push(Tab { id: tabs.last, at, steps: Steps::default(), looks: Looks::default() });
        let i = tabs.all.len() - 1;
        if behind {
            self.tell_tabs(panel, feed);
        } else {
            self.lay_down(panel, feed);
            self.pick_up(panel, feed, i);
        }
    }

    fn close_tab(&mut self, panel: &str, feed: &str, i: usize) {
        self.lay_down(panel, feed);
        let tabs = self.tabs(panel, feed);
        let gone = tabs.all.remove(i);
        tabs.closed.push(gone.at);
        if tabs.closed.len() > MOST_CLOSED {
            tabs.closed.remove(0);
        }
        // The one after it takes its place, or at the end the one before.
        let next = if i < tabs.shown { tabs.shown - 1 } else { tabs.shown.min(tabs.all.len() - 1) };
        self.pick_up(panel, feed, next);
    }

    /// `"tab name …"`.
    pub(crate) fn tab(&mut self, skin: &Skin, who: &Who, feed: String, what: TabDo) {
        let panel = self.goes_in(&who.key);
        let id = match self.entry(skin, &who.key).and_then(|r| r.get("id")) {
            Some(Val::Num(n)) => Some(*n as u64),
            _ => None,
        };
        match what {
            TabDo::New { to, behind } => {
                let into = if behind { Whither::TabBehind } else { Whither::Tab };
                self.lead(skin, who, feed, to, into)
            }
            TabDo::Show(which) => {
                let tabs = self.tabs(&panel, &feed);
                if let Some(i) = tabs.find(which, id).filter(|i| *i != tabs.shown) {
                    self.lay_down(&panel, &feed);
                    self.pick_up(&panel, &feed, i);
                }
            }
            TabDo::Close(which) => {
                let tabs = self.tabs(&panel, &feed);
                let Some(i) = tabs.find(which, id) else { return };
                if tabs.all.len() > 1 {
                    return self.close_tab(&panel, &feed, i);
                }
                if let Some(p) = skin.panel(&panel) {
                    self.run(skin, &[Action::Panel(Switch::Off, p)], who, Instant::now());
                }
            }
            TabDo::CloseOthers => {
                let tabs = self.tabs(&panel, &feed);
                let keep = tabs.find(if id.is_some() { Which::Item } else { Which::Shown }, id);
                let Some(keep) = keep.map(|i| tabs.all[i].id) else { return };
                while let tabs = self.tabs(&panel, &feed)
                    && let Some(i) = tabs.all.iter().rposition(|t| t.id != keep)
                {
                    self.close_tab(&panel, &feed, i);
                }
            }
            TabDo::Again => {
                if let Some(at) = self.tabs(&panel, &feed).closed.pop() {
                    self.open_tab(&panel, &feed, at, false);
                }
            }
        }
    }

    /// The numbers of the tabs that this list shows, in their order.
    pub fn tab_order(&self, key: &str, list: &str) -> Vec<String> {
        let tabs = tabs_of(list).and_then(|feed| self.rooms.get(panel_of(key))?.tabs.get(feed));
        tabs.map_or(vec![], |t| t.all.iter().map(|t| t.id.to_string()).collect())
    }

    /// The person has put them in another order. The one that is shown stays the same.
    pub fn order_tabs(&mut self, key: &str, list: &str, all: &[String]) {
        let (panel, Some(feed)) = (panel_of(key).to_string(), tabs_of(list)) else { return };
        let tabs = self.tabs(&panel, feed);
        let shown = tabs.all[tabs.shown].id;
        let place = |t: &Tab| all.iter().position(|a| *a == t.id.to_string()).unwrap_or(usize::MAX);
        tabs.all.sort_by_key(place);
        tabs.shown = tabs.all.iter().position(|t| t.id == shown).unwrap_or(0);
        self.tell_tabs(&panel, feed);
    }

    /// Where a tab leads, by its number for ever or by the place that it has now.
    pub(crate) fn place_of_tab(
        &self,
        panel: &str,
        feed: &str,
        id: Option<u64>,
        i: usize,
    ) -> Option<Vec<String>> {
        let tabs = self.rooms.get(panel).and_then(|r| r.tabs.get(feed));
        let i = match (id, tabs) {
            (Some(id), Some(t)) => t.find(Which::Item, Some(id))?,
            _ => i,
        };
        let shown = tabs.map_or(0, |t| t.shown);
        if i == shown {
            return Some(self.place(panel, feed).to_vec());
        }
        Some(tabs?.all.get(i)?.at.clone())
    }

    /// `"another name …"`.
    pub(crate) fn another(&mut self, skin: &Skin, who: &Who, window: usize, at: Option<(String, To)>) {
        match at {
            Some((feed, to)) => self.lead(skin, who, feed, to, Whither::Window(window)),
            None => self.effects.push(Effect::Another { window, at: None }),
        }
    }
}

/// Reads what stands behind `tab`: the name of a source, and what to do.
pub(crate) fn read(with: &str) -> Result<Action, String> {
    let how = "tab is written as \"tab files new\", \"tab files new item\", \"tab files behind item\", \"tab files show item\", \
               \"tab files next\", \"tab files previous\", \"tab files last\", \"tab files 3\", \"tab files close\", \
               \"tab files close item\", \"tab files close others\" or \"tab files again\", with the name of your source";
    let (feed, what) = with.split_once(' ').ok_or(how)?;
    let what = what.trim();
    let (word, rest) = what.split_once(' ').map_or((what, ""), |(w, r)| (w, r.trim()));
    let what = match (word, rest) {
        ("new" | "behind", to) => {
            let to = if to.is_empty() { To::Top } else { read_to(to, how)? };
            TabDo::New { to, behind: word == "behind" }
        }
        ("show", "item") => TabDo::Show(Which::Item),
        ("next", "") => TabDo::Show(Which::Next),
        ("previous", "") => TabDo::Show(Which::Previous),
        ("last", "") => TabDo::Show(Which::Last),
        ("close", "") => TabDo::Close(Which::Shown),
        ("close", "item") => TabDo::Close(Which::Item),
        ("close", "others") => TabDo::CloseOthers,
        ("again", "") => TabDo::Again,
        (n, "") if n.parse().is_ok_and(|n: usize| (1..=MOST_TABS).contains(&n)) => {
            TabDo::Show(Which::Number(n.parse().unwrap_or(1)))
        }
        _ => return Err(format!("\"tab {with}\" is no way to use tabs. {how}")),
    };
    Ok(Action::Tab(feed.into(), what))
}

/// The same for `another`, after the name of the window.
pub(crate) fn read_another(window: usize, with: &str) -> Result<Action, String> {
    if with.is_empty() {
        return Ok(Action::Another(window, None));
    }
    let how = "another is written as \"another window\" or \"another window files item\", with the names of your window and your source";
    let (feed, to) = with.split_once(' ').ok_or(how)?;
    Ok(Action::Another(window, Some((feed.into(), read_to(to.trim(), how)?))))
}
