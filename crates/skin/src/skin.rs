//! What a valid skin is. Every value here has passed validation, so the rest of the program never has to
//! ask whether a number makes sense or a name exists. Sizes are device-independent pixels.
use crate::ask::Ask;
use crate::condition::Cond;
use crate::control::{Asks, Order};
use crate::copied::Copied;
use crate::feed::{Feed, ItemKind};
use crate::props::{Place, Props};
use crate::reader;
use crate::size::Side;
use crate::sort::SkinKind;
use crate::tiles::Arrangement;
use crate::value::{Name, Needs, Record};
use smooth_shapes::color::Color;
use std::collections::{BTreeMap, BTreeSet};

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Skin {
    pub name: String,
    /// What it is and what to do with it, in a sentence. Empty when it does not say.
    pub about: String,
    /// What it is for, which decides the folder that it is in in the control panel.
    pub kind: Option<SkinKind>,
    /// For all text that has none of its own. Empty: the Windows typeface.
    pub font: String,
    /// The language of the days and months, such as "en". `None`: the one that the person has chosen in Windows.
    pub language: Option<String>,
    /// Seconds between two readings of processor and memory load.
    pub load_every: f32,
    /// Where else it gets values from.
    pub feeds: Vec<Feed>,
    /// What it wants the person to fill in.
    pub ask: Vec<Ask>,
    pub colors: BTreeMap<String, Color>,
    pub panels: Vec<Panel>,
    pub parts: Vec<Part>,
    /// How it arranges the windows of other programs, if it does.
    pub windows: Vec<Arrangement>,
    /// The values the skin starts with.
    pub my: Record,
    /// Those of them that are there again after a restart.
    pub remember: Vec<String>,
    /// What it needs the permission of the person for.
    pub asks: Asks,
    /// The folders among those in which it changes files when the person says so. Each needs a permission of its own.
    pub change: Vec<String>,
    /// What it shows of what the person has copied. That needs a permission of its own as well, so that a No takes nothing else away.
    pub clipboard: Option<Copied>,
    /// The folders in which it looks for files, with a permission of its own for the same reason.
    pub search: Vec<String>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Panel {
    pub name: String,
    pub base: Props,
    pub when: Vec<(Cond, Props)>,
    /// `None`: the main screen, or for a panel beside another one the screen of that one.
    pub screens: Option<Screens>,
    pub layer: Layer,
    /// Open from the start.
    pub open: bool,
    pub reserve: bool,
    /// A bar that is only there while somebody needs it.
    pub slide_away: bool,
    /// False: the mouse goes through it, to what is below. See `through.rs`.
    pub mouse: bool,
    pub drag: bool,
    /// The part that the mouse has to take to move it. `None`: any place that does nothing else.
    pub handle: Option<String>,
    /// An ordinary window: on the taskbar, in Alt+Tab, and with a size that the person changes. See `size.rs`.
    pub window: bool,
    /// It opens in place of Explorer, if the person wants that, and this source shows the folder.
    pub explorer: Option<String>,
    /// It is about the entry of a list that opened it. See `about.rs`.
    pub about: bool,
    /// It shows itself while the mouse rests on the button of a window. See `peek.rs`.
    pub peek: bool,
    /// Takes the keyboard when the person opens it.
    pub keys: bool,
    /// Opened and closed by the shortcut that the person has chosen, if any.
    pub shortcut: bool,
    /// Opened and closed by the Windows key alone, if the person has given that to Reshell.
    pub windows_key: bool,
    /// Opened by Alt+Tab, if the person has given that to Reshell.
    pub alt_tab: bool,
    pub throw: Option<Throw>,
    pub flow: Flow,
    pub glide: Vec<(Cond, Props)>,
    pub on: On,
    pub script: Option<String>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Part {
    pub name: String,
    pub kind: Kind,
    pub base: Props,
    pub when: Vec<(Cond, Props)>,
    /// Where it comes from when it appears, and where it goes when it leaves.
    pub new: Option<Props>,
    pub gone: Option<Props>,
    pub glide: Vec<(Cond, Props)>,
    pub on: On,
}

/// Whether files of a list can be chosen. See `choose.rs`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Choosing {
    No,
    /// Several, with Ctrl and Shift. A click alone does what the skin says.
    Keys,
    /// A click alone chooses as well, and a double click does what the skin says.
    Click,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Kind {
    Text,
    Holder(Flow),
    List {
        of: Source,
        each: usize,
        more: Option<usize>,
        /// Stands above the entries that belong together, when a source has put them in groups.
        heads: Option<usize>,
        /// Shown when there are no entries.
        none: Option<usize>,
        /// Only the entries that fit the text in this value of the skin, the best first. The arrows in the
        /// field with the same value go through them, and Enter clicks the one that is picked.
        find: Option<String>,
        /// How many of them.
        most: usize,
        choose: Choosing,
        /// Files can be carried out of it, and into it. See `carry.rs`. Icons and pinned programs change places. See `order.rs`.
        drag: bool,
        drop: bool,
        /// How much further in each level of a tree stands. See `branches.rs`.
        indent: f32,
        /// `None`: the direction of what it is in.
        flow: Option<Flow>,
    },
    /// The icon of the window of a list entry, or a symbol from Windows' icon font.
    Icon {
        window: bool,
        /// For a file, what is in it if there is a picture of that.
        thumbnail: bool,
    },
    /// A file beside the skin, or what this value has. The file stands in while the value has no picture.
    Image {
        of: Option<Name>,
        /// The value may also be the path of a file. Only in the control panel: no skin may show any file it likes.
        files: bool,
    },
    /// The live picture of the window of a list entry.
    Window,
    /// What is in the file that the panel is about. See `preview.rs`.
    Preview,
    Shape(Shape),
    Meter {
        value: Name,
        shape: Gauge,
    },
    /// How values went over time. See `graph.rs`.
    Graph(Box<crate::graph::Graph>),
    /// Sets this value: one of the skin's own or of its list entry, the volume or the brightness.
    Slider(Name),
    /// The same for text.
    Field(Name),
    Space,
}

/// What a meter looks like.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Gauge {
    Bar(Toward),
    /// A part of a circle, or all of it. In degrees, clockwise from the top. Below 0 it goes the other way round.
    Round {
        from: f32,
        sweep: f32,
    },
}

/// Where a bar gets longer to.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Toward {
    Up,
    Down,
    Left,
    Right,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Flow {
    Row,
    Column,
    Grid,
    Stack,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Source {
    /// `here`: only those on the screen of the panel. `recent`: the one that was used last comes first.
    Apps {
        here: bool,
        recent: bool,
        /// What the person has pinned first, open or not. See `pins.rs`.
        pinned: bool,
    },
    Programs(Which),
    /// The icons of programs beside the clock.
    Tray,
    Screens,
    My(String),
    /// What a source of the skin gives.
    Data(String),
}

/// Which of the installed programs, and in which order.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Which {
    /// All, those that were started last first.
    All,
    /// All by name.
    Names,
    /// Those that the person has pinned, in that order.
    Pinned,
    /// Those that were started last.
    Recent,
}

impl Source {
    /// As written after `of`, apart from the lists of the skin's own.
    pub const NAMED: [(&str, Source); 10] = [
        ("apps", Source::Apps { here: false, recent: false, pinned: false }),
        ("apps.here", Source::Apps { here: true, recent: false, pinned: false }),
        ("apps.recent", Source::Apps { here: false, recent: true, pinned: false }),
        ("apps.pinned", Source::Apps { here: false, recent: false, pinned: true }),
        ("programs", Source::Programs(Which::All)),
        ("programs.names", Source::Programs(Which::Names)),
        ("programs.pinned", Source::Programs(Which::Pinned)),
        ("programs.recent", Source::Programs(Which::Recent)),
        ("tray", Source::Tray),
        ("screens", Source::Screens),
    ];
}

#[derive(Clone, Debug, PartialEq)]
pub enum Shape {
    Box,
    Circle,
    Figure(Vec<(f32, f32)>),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Screens {
    Primary,
    All,
    Others,
    /// Counted from 1, from left to right.
    Numbers(Vec<usize>),
}

impl Screens {
    /// Whether this screen is one of them. `number` counts from 1.
    pub fn holds(&self, number: usize, primary: bool) -> bool {
        match self {
            Screens::All => true,
            Screens::Others => !primary,
            Screens::Primary => primary,
            Screens::Numbers(n) => n.contains(&number),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Layer {
    Desktop,
    Normal,
    Top,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Throw {
    /// Share of the speed that is lost each second, as an exponent.
    pub friction: f32,
    /// Speed after a wall as a share of the speed before it.
    pub bounce: f32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Trigger {
    Click,
    RightClick,
    MiddleClick,
    ScrollUp,
    ScrollDown,
    Hover,
    Leave,
    Drag,
    Drop,
    Wall,
    /// The Space key.
    Space,
    /// Keys that are pressed together, in a panel that has the keyboard.
    Key(crate::chord::Chord),
    Slide,
    Enter,
    Open,
    Close,
    ClickOutside,
    /// The person has just made this new folder here.
    Made,
}

/// What happens when.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct On {
    pub at: Vec<(Trigger, Vec<Action>)>,
    /// Seconds between two times.
    pub timer: Option<(f32, Vec<Action>)>,
    pub change: Option<(Name, Vec<Action>)>,
}

impl On {
    pub fn get(&self, t: Trigger) -> Option<&[Action]> {
        self.at.iter().find(|a| a.0 == t).map(|a| &a.1[..])
    }
    pub fn all(&self) -> impl Iterator<Item = &Action> {
        let timer = self.timer.iter().map(|t| &t.1);
        let change = self.change.iter().map(|c| &c.1);
        self.at.iter().map(|a| &a.1).chain(timer).chain(change).flatten()
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Switch {
    On,
    Off,
    Flip,
}

/// The mouse button of a click that is passed on.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Press {
    Left,
    Right,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Action {
    /// Open, close or toggle a panel.
    Panel(Switch, usize),
    /// Down to the taskbar, for a panel with `window = true`.
    Minimise(usize),
    /// The same: as large as the screen, or as before again.
    Maximise(usize),
    Snap(usize, Side),
    /// Set, clear or flip a state, of the thing itself or of something with a name.
    State(Switch, Option<String>, String),
    /// Bring the window of the list entry to the front, or minimise it when it is there.
    SwitchItem,
    /// Bring it to the front, and leave it there.
    ShowItem,
    /// Start the installed program of the list entry.
    StartItem,
    /// Click the icon of the list entry, as if it were the one beside the clock.
    PressItem(Press),
    /// Pin it, or take it off again. A window: its program, to the bar. A copied text: so that it stays.
    PinItem,
    /// The brightness is the one of the screen of the list entry, or of all screens again.
    PickItem,
    PickAll,
    /// Open the file or folder of the list entry, as Explorer would, or the program that sent the notification.
    OpenItem,
    /// Go into the folder of the list entry. Opens what is none.
    EnterItem,
    /// Show what is in this folder of a tree below it, or not any more. See `branches.rs`.
    Unfold(Switch),
    /// Show the file or folder of the list entry in Explorer, marked.
    RevealItem,
    /// Put it on the clipboard, as Explorer does. An entry of the clipboard history is put back there.
    CopyItem,
    /// Put its path on the clipboard, as text.
    CopyPath,
    /// Windows' own window about it.
    Properties,
    WindowsMenu,
    /// Choose files in the list of this panel.
    Choose(crate::walk::Pick),
    /// The keyboard goes to this text field.
    TypeIn(usize),
    /// Nobody types any more. The keys are for the panel again.
    StopTyping,
    /// Make a shortcut to it, beside it. See `change.rs`.
    LinkItem,
    CompressItem,
    ExtractItem,
    /// Open the page of the list entry in the browser.
    VisitItem,
    /// Give the file of this panel the name that was typed in it. See `change.rs` for this one and the next five.
    RenameItem,
    /// Put it into the Recycle Bin.
    RecycleItem,
    /// Out of the Recycle Bin.
    RestoreItem,
    /// The folder that this source shows, in Windows' own Explorer.
    Explorer(String),
    /// Put it on the clipboard, to be moved to where it is pasted.
    CutItem,
    /// Bring what is on the clipboard into the folder that this source shows.
    Paste(String),
    NewFolder(String),
    /// A new file in the folder that this source shows, by its ending. `None`: that of the list entry.
    NewFile(String, Option<String>),
    /// Take the last change back.
    UndoChange,
    /// Out of the folder that this source shows in the panel.
    Up(String),
    /// To another folder of this source. See `go.rs` for this one and the next two.
    Go(String, crate::go::To),
    /// Open, show or close a tab of this source. See `tabs.rs` for this one and the next.
    Tab(String, crate::tabs::TabDo),
    /// This panel once more, and where its source begins.
    Another(usize, Option<(String, crate::go::To)>),
    Back(String),
    Forward(String),
    /// Take the notification of the list entry out of Windows' notification centre, or a text out of the clipboard history.
    DismissItem,
    /// Press this button of the question that the list entry is, counted from 1.
    Answer(usize),
    /// And all that this source has.
    DismissAll(String),
    /// Keep a new task or note: its kind, the text in `my.` that it gets, and the one that has its day.
    AddItem(ItemKind, String, Option<String>),
    /// Tick the task of the list entry off, or on again.
    FinishItem,
    RemoveItem,
    /// Put the one back that was removed last.
    UndoRemove,
    /// Read the events, tasks and notes of everything that is connected again, now.
    ReadItems,
    /// Open Windows' own Start menu.
    WindowsStart,
    ShowDesktop,
    NextLanguage,
    /// The program, output or microphone of the list entry. See `mixer.rs` for this one and the next three.
    MuteItem,
    /// Use the output or microphone of the list entry from now on.
    UseItem,
    MuteMicrophone,
    NextOutput,
    /// Open folders in the window of this skin and not in Explorer, or no longer.
    TakeFolders,
    /// Take the text out of a value of the skin's own.
    Empty(String),
    Start(String),
    /// Change something on the computer.
    Control(Order),
    Run(String),
    Wait(f32),
}

impl Skin {
    pub fn panel(&self, name: &str) -> Option<usize> {
        self.panels.iter().position(|p| p.name == name)
    }

    /// The first panel that this part is in.
    pub fn panels_with(&self, part: &str) -> Vec<usize> {
        let Some(part) = self.parts.iter().position(|p| p.name == part) else { return vec![] };
        (0..self.panels.len()).filter(|p| crate::check::parts_of(self, *p).contains(&part)).collect()
    }

    /// A colour as written in a skin file.
    pub fn color(&self, s: &str) -> Option<Color> {
        reader::color(s, &self.colors).ok()
    }

    fn every(&self) -> impl Iterator<Item = (&Props, Option<&Cond>)> {
        self.panels.iter().flat_map(Panel::every).chain(self.parts.iter().flat_map(Part::every))
    }

    pub fn ons(&self) -> impl Iterator<Item = &On> {
        self.panels.iter().map(|p| &p.on).chain(self.parts.iter().map(|p| &p.on))
    }

    /// Every value the skin mentions, except in scripts.
    pub fn names(&self) -> Vec<&Name> {
        let mut out = vec![];
        self.panels.iter().for_each(|p| p.names(&mut out));
        self.parts.iter().for_each(|p| p.names(&mut out));
        out
    }

    /// Every condition, for checks.
    pub fn conditions(&self) -> impl Iterator<Item = &Cond> {
        self.every().filter_map(|e| e.1)
    }

    /// What has to be read from the system to show this skin. Anything else is not read at all.
    pub fn needs(&self) -> Needs {
        self.needs_of(0..self.panels.len())
    }

    /// The same for what is in these panels only.
    pub fn needs_of(&self, panels: impl Iterator<Item = usize>) -> Needs {
        let (mut names, mut n) = (vec![], Needs::default());
        for i in panels {
            self.panels[i].names(&mut names);
            for p in crate::check::parts_of(self, i) {
                self.parts[p].names(&mut names);
                if let Kind::List { of, .. } = &self.parts[p].kind {
                    n.programs |= matches!(of, Source::Programs(_));
                    n.tray |= matches!(of, Source::Tray);
                    n.screens |= matches!(of, Source::Screens);
                    n.apps |= matches!(of, Source::Apps { .. });
                    n.programs |= matches!(of, Source::Apps { pinned: true, .. });
                }
            }
        }
        // Screens are only asked for it when a list of them shows it.
        n.brightness |= n.screens && names.iter().any(|v| matches!(v, Name::Item(f) if f == "brightness"));
        // Whose they are is known from the list of programs.
        n.notices = n.apps && names.iter().any(|v| matches!(v, Name::Item(f) if f == "notices"));
        n.programs |= n.notices;
        names.into_iter().for_each(|v| n.add(v.needs()));
        n
    }

    /// Every value that is in these panels.
    pub(crate) fn names_of(&self, panels: impl Iterator<Item = usize>) -> Vec<&Name> {
        let mut out = vec![];
        for i in panels {
            self.panels[i].names(&mut out);
            crate::check::parts_of(self, i).into_iter().for_each(|p| self.parts[p].names(&mut out));
        }
        out
    }

    /// Every font that it names, for all of it or for a part.
    pub fn fonts(&self) -> BTreeSet<&str> {
        let panels = self.panels.iter().flat_map(Panel::every);
        let all = panels.chain(self.parts.iter().flat_map(Part::every));
        let own = all.filter_map(|(p, _)| p.font.as_deref());
        std::iter::once(&self.font[..]).chain(own).filter(|f| !f.is_empty()).collect()
    }

    /// The functions that a panel and everything in it calls.
    pub fn runs(&self, panel: usize) -> BTreeSet<&str> {
        let parts = crate::check::parts_of(self, panel).into_iter().map(|p| &self.parts[p].on);
        let all = std::iter::once(&self.panels[panel].on).chain(parts).flat_map(On::all);
        let names = all.filter_map(|a| match a {
            Action::Run(f) => Some(f.as_str()),
            _ => None,
        });
        names.collect()
    }

    /// The panel whose place decides the room beside it, for a panel at an edge.
    pub fn edge(&self, panel: usize) -> Option<crate::Edge> {
        match self.panels[panel].base.place {
            Some(Place::Edge(e)) => Some(e),
            _ => None,
        }
    }
}

fn names_in<'a>(
    sets: impl Iterator<Item = (&'a Props, Option<&'a Cond>)>,
    on: &'a On,
    out: &mut Vec<&'a Name>,
) {
    for (props, cond) in sets {
        out.extend(props.names());
        if let Some(c) = cond {
            c.visit(&mut |s| out.extend(s.err()));
        }
    }
    out.extend(on.change.as_ref().map(|c| &c.0));
}

impl Panel {
    /// Every set of settings with its condition.
    fn every(&self) -> impl Iterator<Item = (&Props, Option<&Cond>)> {
        let more = self.when.iter().chain(&self.glide).map(|w| (&w.1, Some(&w.0)));
        std::iter::once((&self.base, None)).chain(more)
    }
    fn names<'a>(&'a self, out: &mut Vec<&'a Name>) {
        names_in(self.every(), &self.on, out);
    }
}

impl Part {
    fn every(&self) -> impl Iterator<Item = (&Props, Option<&Cond>)> {
        let more = self.when.iter().chain(&self.glide).map(|w| (&w.1, Some(&w.0)));
        let ends = self.new.iter().chain(&self.gone).map(|p| (p, None));
        std::iter::once((&self.base, None)).chain(more).chain(ends)
    }
    fn names<'a>(&'a self, out: &mut Vec<&'a Name>) {
        names_in(self.every(), &self.on, out);
        if let Kind::Meter { value, .. } | Kind::Slider(value) | Kind::Field(value) = &self.kind {
            out.push(value);
        }
        if let Kind::Image { of: Some(n), .. } = &self.kind {
            out.push(n);
        }
        if let Kind::Graph(g) = &self.kind {
            out.extend(&g.values);
        }
    }
}
