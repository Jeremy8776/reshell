//! What is going on: which panels are open, which states are on, where the mouse is, what waits. The skin
//! says how that looks. Actions change it here; what reaches further, such as starting a program, comes
//! out as an [`Effect`].
use crate::about::{About, AboutWindow};
use crate::carry::Landing;
use crate::change::FileChange;
use crate::control::Order;
use crate::feed::{Fed, ItemKind};
use crate::join::Fused;
use crate::place::{Moved, Stand};
use crate::places::{Room, belongs, panel_of};
use crate::props::Edge;
use crate::scene::within;
use crate::skin::{Action, Kind, Press, Skin, Source, Switch, Trigger};
use crate::value::{Name, Record, Val};
use crate::walk::Pick;
use std::collections::{BTreeMap, BTreeSet, VecDeque};
use std::time::{Duration, Instant};

/// Where an action was asked for.
#[derive(Clone, Debug, PartialEq)]
pub struct Who {
    pub panel: usize,
    pub screen: isize,
    /// Of the part, or of the panel itself.
    pub key: String,
    pub app: Option<u64>,
    /// What a script gets to know about it.
    pub event: Record,
}

/// What is to be done with a file that was clicked. Nothing here changes it: see `FileChange` for that.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum FileUse {
    Open,
    /// In Explorer, marked.
    Show,
    /// To the clipboard.
    Copy,
    /// Where it is, as text on the clipboard.
    Path,
    /// Windows' own window with its properties.
    Properties,
}

impl FileUse {
    /// No window comes of it, and doing it twice does no harm.
    pub fn quiet(self) -> bool {
        matches!(self, FileUse::Copy | FileUse::Path)
    }
}

/// What an action needs from the rest of the program.
#[derive(Clone, Debug, PartialEq)]
pub enum Effect {
    /// Choose files in the list of this panel.
    ChooseMany(String, Pick),
    /// The keyboard goes to this text field of this panel.
    TypeIn(String, usize),
    StopTyping,
    /// Bring a window to the front, or minimise it if it is there already.
    SwitchWindow(u64),
    /// Bring it to the front, and leave it there.
    ShowWindow(u64),
    Start(String),
    /// An installed program.
    Launch(u64),
    /// This panel is an ordinary window: down to the taskbar, or in front of the others.
    Minimise(usize),
    /// It fills the screen, or is as large as before again.
    Maximise(usize),
    Front(usize),
    /// Pass a click on to an icon beside the clock.
    Press(u64, Press),
    /// Pin this one, or take it off again.
    Pin(u64),
    /// The same on the bar, for the program of a window or a program that is pinned there.
    PinToBar(u64),
    /// The brightness is from now on the one of this screen, counted from 1, or of all together.
    PickScreen(Option<usize>),
    /// A file or folder, by what it is called on the disk: in the folder of this source, after this way down from there.
    Open {
        feed: String,
        place: Vec<String>,
        file: String,
        /// Others that are chosen as well, in the same place. Only for `Copy` and `Show`.
        more: Vec<String>,
        how: FileUse,
    },
    /// The same for one that a search has found, by its number.
    UseFound(u64, FileUse),
    /// Change files in the folder of this source, after this way down from there. Only a click or a key of the person
    /// does this.
    Change {
        feed: String,
        place: Vec<String>,
        what: FileChange,
    },
    /// Take the last change back.
    UndoChange,
    /// This panel wants to show the folder that the person has named or typed. What was found comes back through
    /// [`Session::arrive`].
    Go {
        panel: String,
        feed: String,
        to: String,
    },
    /// The program that sent this notification.
    OpenSender(u64),
    /// Take these notifications out of Windows' notification centre, or these texts out of the clipboard history.
    Dismiss(Vec<u64>),
    /// Press this button of this question, counted from 1. Only a click of the person does this.
    Answer(u64, usize),
    /// Put this text of the clipboard history on the clipboard again.
    PutBack(u64),
    /// Empty the clipboard history, but for what is pinned.
    ClearClips,
    /// Keep a new task or note, with this text, on this day.
    AddItem {
        kind: ItemKind,
        text: String,
        day: Option<String>,
    },
    /// Tick the one with this `id` off, or on again.
    FinishItem(String),
    RemoveItem(String),
    UndoRemove,
    /// This page, in the browser.
    Visit(String),
    WindowsStart,
    ShowDesktop,
    NextLanguage,
    Control(Order),
    /// Call a function of the panel's script.
    Run(String, Who),
}

struct Waiting {
    due: Instant,
    who: Who,
    todo: Vec<Action>,
}

/// Actions can set each other off in a circle. This many in a row is a mistake.
const MOST_IN_A_ROW: usize = 200;
const MOST_WAITING: usize = 500;

#[derive(Default)]
pub struct Session {
    pub(crate) open: BTreeMap<String, bool>,
    /// The screen on which a panel was opened, and the place of the mouse then.
    pub home: BTreeMap<String, (isize, (f32, f32))>,
    states: BTreeSet<(String, String)>,
    pub my: Record,
    /// What the person has filled in for the skin. No secrets. Nothing in here changes it.
    pub ask: Record,
    /// What the sources said last. A panel that has gone into a folder shows something else: see `fed_of`.
    pub fed: Fed,
    /// Those panels, by name.
    pub(crate) rooms: BTreeMap<String, Room>,
    /// What panels with `of = "item"` are about, by name.
    pub(crate) about: BTreeMap<String, About>,
    /// The same for those about a window.
    pub(crate) windows: BTreeMap<String, AboutWindow>,
    /// What panels with `peek = true` wait for. See `peek.rs`.
    pub(crate) peeks: BTreeMap<String, crate::peek::Peek>,
    /// The keys of the files that are chosen, and of the one that Shift counts from.
    pub(crate) chosen: BTreeSet<String>,
    pub(crate) last_chosen: Option<String>,
    /// The one that the arrows go on from. See `walk.rs`.
    pub(crate) cursor: Option<String>,
    /// Files are carried over this, and would go there.
    pub receiving: Option<Landing>,
    /// The files in a preview whose picture is there, by their numbers.
    pub sights: BTreeSet<u64>,
    /// The pictures of files that are there. The same for all skins.
    pub photos: std::rc::Rc<crate::Photos>,
    /// There is a change of files that can be taken back.
    pub undoable: bool,
    /// The key of what is under the mouse, under a pressed button, being dragged, and has the keyboard.
    pub hover: Option<String>,
    pub pressed: Option<String>,
    pub dragged: Option<String>,
    /// An entry of a list that the person puts somewhere else. See `order.rs`.
    pub in_hand: Option<crate::InHand>,
    pub focus: Option<Focus>,
    /// What the keyboard is at, when it is not a text field.
    pub at: Option<String>,
    /// The same in the panel below the one that has the keyboard now. It goes on from there.
    pub was_at: Option<String>,
    /// How far each part that scrolls has gone, by its key.
    pub scrolls: BTreeMap<String, f32>,
    /// Which entry is picked in each list that follows a search, by its key. The first, unless it says so.
    pub picks: BTreeMap<String, usize>,
    /// In the coordinates of the screen.
    pub mouse: (f32, f32),
    /// Where free panels were dragged to, by their key.
    pub spots: BTreeMap<String, (f32, f32)>,
    /// The size that the person gave to panels with `window = true`, by name.
    pub sizes: BTreeMap<String, (f32, f32)>,
    /// Those of them of which only the button on the taskbar is there.
    pub minimised: BTreeSet<String>,
    /// Those that fill their screen. What they had before stays in `spots` and `sizes`.
    pub full: BTreeSet<String>,
    /// Where bars were dragged to, by the name of the panel.
    pub moved: BTreeMap<String, Moved>,
    /// Where bars stand because of others, by panel and screen, for those that have to make way.
    pub stands: BTreeMap<(String, isize), Stand>,
    /// What is different about bars because of those they are joined to, by panel and screen.
    pub joins: BTreeMap<(String, isize), Fused>,
    /// Panels that the person has dragged stand on the grid.
    pub on_grid: bool,
    /// Which bars that hide themselves are there, by their key. See `hide.rs`.
    pub(crate) stays: BTreeMap<String, crate::hide::Stay>,
    waiting: Vec<Waiting>,
    pub(crate) effects: Vec<Effect>,
}

/// A text field with the keyboard.
#[derive(Clone, Debug, PartialEq)]
pub struct Focus {
    pub key: String,
    pub edit: crate::edit::Edit,
}

impl Session {
    pub fn is_open(&self, skin: &Skin, panel: usize) -> bool {
        let p = &skin.panels[panel];
        self.open.get(&p.name).copied().unwrap_or(p.open)
    }

    /// The key of what has the keyboard.
    pub fn focused(&self) -> Option<&str> {
        self.focus.as_ref().map(|f| &f.key).or(self.at.as_ref()).map(String::as_str)
    }

    /// The same with one panel closed, for a moment: what it looks like before it opens.
    pub fn while_closed<R>(&mut self, name: &str, f: impl FnOnce(&Session) -> R) -> R {
        let was = self.open.insert(name.into(), false);
        let out = f(self);
        match was {
            Some(w) => self.open.insert(name.into(), w),
            None => self.open.remove(name),
        };
        out
    }

    /// The same panels and values, but nobody is at the mouse and no state is on. The room that is kept
    /// for a panel comes from this, or windows would change size whenever it does.
    pub fn at_rest(&self) -> Session {
        let (open, my) = (self.open.clone(), self.my.clone());
        Session {
            open,
            my,
            ask: self.ask.clone(),
            fed: self.fed.clone(),
            rooms: self.rooms.clone(),
            about: self.about.clone(),
            windows: self.windows.clone(),
            undoable: self.undoable,
            ..Default::default()
        }
    }

    /// Where a bar was dragged to. A skin that has turned it on its side since makes that meaningless.
    pub fn moved_to(&self, skin: &Skin, panel: usize) -> Option<Moved> {
        let said = skin.edge(panel)?;
        self.moved.get(&skin.panels[panel].name).copied().filter(|m| m.edge.vertical() == said.vertical())
    }

    /// The edge a panel is at: the one it was dragged to, else the one the skin says.
    pub fn edge(&self, skin: &Skin, panel: usize) -> Option<Edge> {
        self.moved_to(skin, panel).map(|m| m.edge).or(skin.edge(panel))
    }

    /// Where a bar stands because of others.
    pub fn stand(&self, panel: &str, screen: isize) -> Stand {
        self.stands.get(&(panel.to_string(), screen)).copied().unwrap_or_default()
    }

    pub fn join(&self, panel: &str, screen: isize) -> Fused {
        self.joins.get(&(panel.to_string(), screen)).copied().unwrap_or_default()
    }

    /// Whether a state is on for the thing with this key, name and panel.
    pub fn is_on(&self, key: &str, name: &str, state: &str) -> bool {
        let of = |path: &Option<String>| path.as_ref().is_some_and(|p| within(p, key));
        match state {
            "hover" => of(&self.hover),
            "pressed" => of(&self.pressed),
            "dragged" => of(&self.dragged) || self.in_hand.as_ref().is_some_and(|h| h.key == key),
            "undoable" => self.undoable,
            "maximised" => self.full.contains(panel_of(key)),
            "chosen" => self.chosen.contains(key),
            "receiving" => self.receives(key),
            "focus" => self.focused().is_some_and(|f| within(f, key)),
            _ => {
                let on = |owner: &str| self.states.contains(&(owner.to_string(), state.to_string()));
                on(key) || on(name)
            }
        }
    }

    /// Another version of the skin, or another skin: what still means something stays.
    pub fn adopt(&mut self, skin: &Skin) {
        self.open.retain(|n, _| skin.panel(n).is_some());
        self.home.retain(|n, _| skin.panel(n).is_some());
        self.moved.retain(|n, _| skin.panel(n).is_some());
        for (n, v) in &skin.my {
            self.my.entry(n.clone()).or_insert_with(|| v.clone());
        }
        // A source with the same name can be another one now.
        self.fed.clear();
        self.rooms.clear();
        self.about.clear();
        self.windows.clear();
        self.peeks.clear();
        self.chosen.clear();
        self.receiving = None;
        self.waiting.clear();
        self.effects.clear();
    }

    /// No state of this panel or its parts is on any more.
    pub fn forget_states(&mut self, panel: &str) {
        self.states.retain(|(owner, _)| owner != panel && !belongs(owner, panel));
    }

    /// The entry of a list of the skin's own or of a source that the part with this key belongs to.
    pub fn entry(&self, skin: &Skin, key: &str) -> Option<&Record> {
        let Some((list, i)) = self.entry_at(skin, key) else {
            return self.about.get(panel_of(key)).map(|a| &a.entry);
        };
        self.records(panel_of(key), list).get(i)
    }
    pub(crate) fn entry_at<'a>(&self, skin: &'a Skin, key: &str) -> Option<(&'a Source, usize)> {
        let mut holder = "";
        for piece in key.split('/') {
            let list = skin.parts.iter().find(|p| p.name == part_of(holder)).map(|p| &p.kind);
            if let (Some(Kind::List { of: of @ (Source::My(_) | Source::Data(_)), .. }), Some((_, id))) =
                (list, piece.split_once(':'))
            {
                let place = |ids: &[String]| ids.iter().position(|i| i == id).map(|i| (of, i));
                return match of {
                    Source::Data(n) => place(self.fed_of(panel_of(key)).get(n)?.ids()),
                    _ => place(&entry_ids(self.records(panel_of(key), of))),
                };
            }
            holder = piece;
        }
        None
    }

    /// The value that the slider or field with this key sets by hand.
    pub fn by_hand(&self, skin: &Skin, key: &str, name: &Name) -> Option<&Val> {
        match name {
            Name::My(n) => self.my.get(n),
            Name::Item(n) => self.entry(skin, key)?.get(n),
            _ => None,
        }
    }
    /// Give it another value. False: it has that already, or there is nothing to set.
    pub fn set_by_hand(&mut self, skin: &Skin, key: &str, name: &Name, to: Val) -> bool {
        if self.by_hand(skin, key, name) == Some(&to) {
            return false;
        }
        match name {
            Name::My(n) => self.my.insert(n.clone(), to),
            Name::Item(n) => {
                let Some(at) = self.entry_at(skin, key) else {
                    // The new name of a file, in a panel about it.
                    let a = self.about.get_mut(panel_of(key)).filter(|a| a.file.is_some() && n == "name");
                    return a.is_some_and(|a| a.entry.insert(n.clone(), to).is_some());
                };
                let (Source::My(list), i) = at else { return false };
                let Some(Val::List(all)) = self.my.get_mut(list) else { return false };
                all[i].insert(n.clone(), to)
            }
            _ => return false,
        };
        true
    }

    /// Nothing is pressed, carried or typed in any more. The skin these belonged to has changed.
    pub fn start_over(&mut self) {
        self.in_hand = None;
        (self.pressed, self.dragged, self.focus, self.at, self.was_at) = (None, None, None, None, None);
    }

    /// Do these one after the other.
    pub fn run(&mut self, skin: &Skin, todo: &[Action], who: &Who, now: Instant) {
        let mut line: VecDeque<(Who, Action)> = todo.iter().map(|a| (who.clone(), a.clone())).collect();
        let mut left = MOST_IN_A_ROW;
        while let Some((who, a)) = line.pop_front() {
            if left == 0 {
                return;
            }
            left -= 1;
            match a {
                Action::Wait(ms) => {
                    // Only what belongs to the same list waits. Others in the line go on.
                    let (mine, others): (Vec<_>, Vec<_>) = line.drain(..).partition(|l| l.0 == who);
                    line = others.into();
                    let todo = mine.into_iter().map(|l| l.1).collect();
                    if self.waiting.len() < MOST_WAITING {
                        let due = now + Duration::from_secs_f64(ms as f64 / 1000.0);
                        self.waiting.push(Waiting { due, who, todo });
                    }
                }
                Action::Panel(s, p) => {
                    let panel = &skin.panels[p];
                    let was = self.is_open(skin, p);
                    let now_open = s.apply(was && !self.minimised.contains(&panel.name));
                    if was && now_open && panel.window {
                        self.effects.push(Effect::Front(p));
                    }
                    let other = now_open && self.tell_about(skin, p, &who);
                    if was == now_open {
                        if other {
                            self.home.insert(panel.name.clone(), (who.screen, self.mouse));
                        }
                        continue;
                    }
                    self.open.insert(panel.name.clone(), now_open);
                    if now_open {
                        self.home.insert(panel.name.clone(), (who.screen, self.mouse));
                        // It begins at the top again.
                        self.rooms.remove(&panel.name);
                    } else if self.focused().is_some_and(|f| belongs(f, &panel.name)) {
                        (self.focus, self.at) = (None, None);
                    }
                    let t = if now_open { Trigger::Open } else { Trigger::Close };
                    let key = format!("{}@{}", panel.name, who.screen);
                    let its = Who { panel: p, key, app: None, event: Record::new(), ..who.clone() };
                    line.extend(panel.on.get(t).unwrap_or(&[]).iter().map(|a| (its.clone(), a.clone())));
                }
                Action::Minimise(p) => self.effects.push(Effect::Minimise(p)),
                Action::Maximise(p) => self.effects.push(Effect::Maximise(p)),
                Action::State(s, of, state) => {
                    let owner = self.owner(skin, &who, of.as_deref());
                    let had = self.states.contains(&(owner.clone(), state.clone()));
                    if s.apply(had) {
                        self.states.insert((owner, state));
                    } else {
                        self.states.remove(&(owner, state));
                    }
                }
                Action::SwitchItem => self.effects.extend(who.app.map(Effect::SwitchWindow)),
                Action::ShowItem => self.effects.extend(who.app.map(Effect::ShowWindow)),
                Action::StartItem => self.effects.extend(who.app.map(Effect::Launch)),
                Action::PressItem(b) => self.effects.extend(who.app.map(|id| Effect::Press(id, b))),
                Action::PinItem => {
                    let bar = self.of_windows(skin, &who.key);
                    self.effects.extend(who.app.map(if bar { Effect::PinToBar } else { Effect::Pin }))
                }
                Action::PickItem => {
                    self.effects.extend(screen_of(skin, &who.key).map(|n| Effect::PickScreen(Some(n))))
                }
                Action::PickAll => self.effects.push(Effect::PickScreen(None)),
                Action::OpenItem => self.use_file(skin, &who, false),
                Action::EnterItem => self.use_file(skin, &who, true),
                Action::RevealItem => self.point_at_file(skin, &who, FileUse::Show),
                Action::CopyItem => self.point_at_file(skin, &who, FileUse::Copy),
                Action::CopyPath => self.point_at_file(skin, &who, FileUse::Path),
                Action::Properties => self.point_at_file(skin, &who, FileUse::Properties),
                Action::Choose(what) => self.effects.push(Effect::ChooseMany(self.goes_in(&who.key), what)),
                Action::TypeIn(p) => self.effects.push(Effect::TypeIn(panel_of(&who.key).into(), p)),
                Action::StopTyping => self.effects.push(Effect::StopTyping),
                Action::LinkItem => self.change_files(skin, &who, FileChange::Link),
                Action::VisitItem => self.visit(skin, &who.key),
                Action::RenameItem => self.rename(skin, &who),
                Action::RecycleItem => self.change_files(skin, &who, FileChange::Recycle),
                Action::CutItem => self.change_files(skin, &who, FileChange::Cut),
                Action::Paste(feed) => self.change_here(skin, &who, feed, FileChange::Paste),
                Action::NewFolder(feed) => self.change_here(skin, &who, feed, FileChange::NewFolder),
                Action::UndoChange => self.effects.push(Effect::UndoChange),
                Action::Up(feed) => self.go_up(&skin.panels[who.panel].name, &feed),
                Action::Go(feed, to) => self.go_to(skin, &who, feed, to),
                Action::Back(feed) => self.step_again(&skin.panels[who.panel].name, &feed, true),
                Action::Forward(feed) => self.step_again(&skin.panels[who.panel].name, &feed, false),
                Action::Answer(n) => self.answer(skin, &who, n),
                Action::DismissItem => self.dismiss(skin, &who, None),
                Action::DismissAll(feed) => self.dismiss(skin, &who, Some(&feed)),
                Action::AddItem(kind, text, day) => self.add_item(kind, &text, day.as_deref()),
                Action::FinishItem => {
                    self.effects.extend(self.kept_item(skin, &who.key).map(Effect::FinishItem))
                }
                Action::RemoveItem => {
                    self.effects.extend(self.kept_item(skin, &who.key).map(Effect::RemoveItem))
                }
                Action::UndoRemove => self.effects.push(Effect::UndoRemove),
                Action::WindowsStart => self.effects.push(Effect::WindowsStart),
                Action::ShowDesktop => self.effects.push(Effect::ShowDesktop),
                Action::NextLanguage => self.effects.push(Effect::NextLanguage),
                Action::Empty(name) => {
                    self.my.insert(name, Val::Text(String::new()));
                    self.picks.clear();
                }
                Action::Start(p) => self.effects.push(Effect::Start(p)),
                Action::Control(o) => self.effects.push(Effect::Control(o)),
                Action::Run(f) => self.effects.push(Effect::Run(f, who)),
            }
        }
    }

    /// States of panels are kept under the name, so all copies on other screens share them. States of a
    /// part are kept under its key, or under the name when it is none of those around `who`.
    fn owner(&self, skin: &Skin, who: &Who, of: Option<&str>) -> String {
        let panel = &skin.panels[who.panel].name;
        let Some(of) = of else {
            return if who.key.contains('/') { who.key.clone() } else { panel.clone() };
        };
        if skin.panel(of).is_some() {
            return of.into();
        }
        let mut at = who.key.as_str();
        while let Some((holder, last)) = at.rsplit_once('/') {
            if part_of(last) == of {
                return at.into();
            }
            at = holder;
        }
        of.into()
    }

    /// Go on with what has waited long enough.
    pub fn wake(&mut self, skin: &Skin, now: Instant) {
        let (due, later): (Vec<_>, Vec<_>) = self.waiting.drain(..).partition(|w| w.due <= now);
        self.waiting = later;
        for w in due {
            self.run(skin, &w.todo, &w.who, now);
        }
    }
    pub fn next(&self) -> Option<Instant> {
        self.waiting.iter().map(|w| w.due).chain(self.next_to_hide()).chain(self.next_peek()).min()
    }
    pub fn effects(&mut self) -> Vec<Effect> {
        std::mem::take(&mut self.effects)
    }

    /// The entries of a list that are records, as this panel shows them.
    pub fn records(&self, panel: &str, of: &Source) -> &[Record] {
        match of {
            Source::My(name) => self.list(name),
            Source::Data(name) => self.fed_of(panel).get(name).map_or(&[], |a| &a.list),
            _ => &[],
        }
    }

    /// The entries of a list of the skin's own.
    pub fn list(&self, name: &str) -> &[Record] {
        match self.my.get(name) {
            Some(Val::List(l)) => l,
            _ => &[],
        }
    }
}

impl Switch {
    pub fn apply(self, was: bool) -> bool {
        match self {
            Switch::On => true,
            Switch::Off => false,
            Switch::Flip => !was,
        }
    }
}

/// What tells the entries of a list apart. An `id` of its own lets an entry glide when the order changes.
pub fn entry_ids(all: &[Record]) -> Vec<String> {
    let mut used = BTreeSet::new();
    let ids = all.iter().enumerate().map(|(i, r)| {
        let id = match r.get("id") {
            Some(v @ (Val::Num(_) | Val::Text(_))) => v.show().replace(['/', ':', '#'], "_"),
            _ => format!("n{i}"),
        };
        if used.insert(id.clone()) { id } else { format!("{id}_{i}") }
    });
    ids.collect()
}

/// The number of the screen that the part with this key belongs to, in a list of screens.
fn screen_of(skin: &Skin, key: &str) -> Option<usize> {
    list_of(skin, key).filter(|l| *l.0 == Source::Screens)?.1.parse().ok()
}

/// The list that the part with this key is an entry of, or in one, and what tells that entry from the others.
pub(crate) fn list_of<'a>(skin: &'a Skin, key: &'a str) -> Option<(&'a Source, &'a str)> {
    let mut holder = "";
    for piece in key.split('/') {
        let list = skin.parts.iter().find(|p| p.name == part_of(holder)).map(|p| &p.kind);
        if let (Some(Kind::List { of, .. }), Some((_, id))) = (list, piece.split_once(':')) {
            return Some((of, id));
        }
        holder = piece;
    }
    None
}

/// The name of the part in one piece of a key: `app` in `app:17` and in `app#2`.
pub fn part_of(piece: &str) -> &str {
    piece.split([':', '#']).next().unwrap_or(piece)
}
