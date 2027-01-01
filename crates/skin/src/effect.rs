//! What an action needs from the rest of the program. The session says it, and the program does it.
use crate::change::FileChange;
use crate::control::Order;
use crate::feed::ItemKind;
use crate::go::Whither;
use crate::session::Who;
use crate::size::Side;
use crate::skin::Press;
use crate::walk::Pick;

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
    /// Windows' own menu about it, with what other programs have added.
    Menu,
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
    /// It takes up half of the screen.
    Snap(usize, Side),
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
        /// Others that are chosen as well, each with its way. Not for `Open`.
        more: Vec<(Vec<String>, String)>,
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
        into: Whither,
    },
    /// The folder of this source at this place, in Windows' own Explorer.
    InExplorer(String, Vec<String>),
    /// This panel once more, in a window of its own, with this source at this place.
    Another {
        window: usize,
        at: Option<(String, Vec<String>)>,
    },
    /// The program that sent this notification.
    OpenSender(u64),
    /// Take these notifications out of Windows' notification centre, or these texts out of the clipboard history.
    Dismiss(Vec<u64>),
    /// Press this button of this question, counted from 1. Only a click of the person does this.
    Answer(u64, usize),
    /// Put this text of the clipboard history on the clipboard again.
    PutBack(u64),
    /// Keep this copied text from now on, or no longer.
    PinClip(u64),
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
    /// Read everything that is connected now, and not only when it is time.
    ReadItems,
    /// This page, in the browser.
    Visit(String),
    WindowsStart,
    ShowDesktop,
    NextLanguage,
    /// Change the sound of one program, or which output or microphone is in use.
    Mix(crate::mixer::Mix),
    /// The person wants to change where folders open. Reshell asks before it takes them from Explorer.
    TakeFolders,
    Control(Order),
    /// Call a function of the panel's script.
    Run(String, Who),
}
