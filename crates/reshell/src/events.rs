//! One queue for everything that happens. Window procedures, system callbacks and worker threads only
//! put events in; the main loop takes them out. So no code of ours runs inside a callback of Windows.
use crate::carry::{Cargo, Step as CargoStep};
use crate::commanding::Wanted;
use crate::controls::{News, Seen};
use crate::owners::Owner;
use crate::programs::Installed;
use crate::theme_wall::Heard;
use reshell_files::Keys;
use reshell_skin::Files;
use reshell_winkey::Step;
use std::path::PathBuf;
use std::sync::mpsc::{Receiver, Sender, channel};
use std::sync::{Arc, OnceLock};
use windows::Win32::Foundation::{LPARAM, WPARAM};
use windows::Win32::System::Threading::GetCurrentThreadId;
use windows::Win32::UI::Input::KeyboardAndMouse::HOT_KEY_MODIFIERS;
use windows::Win32::UI::WindowsAndMessaging::{PostThreadMessageW, WM_APP};

/// Pixels as Direct2D wants them: premultiplied BGRA.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Image {
    pub w: u32,
    pub h: u32,
    pub bgra: Vec<u8>,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Mouse {
    Move,
    Leave,
    Down,
    Up,
    /// A drag that Windows took away.
    Cancel,
    Right {
        shift: bool,
    },
    Middle,
    /// A button at the side of the mouse.
    Side {
        back: bool,
    },
    Wheel {
        up: bool,
        /// Clicks of the wheel. Touch pads send small parts of one.
        by: f32,
    },
}

/// What a screen reader does with a part.
#[derive(Clone, Debug, PartialEq)]
pub enum Touch {
    Press,
    Slide(f32),
    Write(String),
    Focus,
    /// `true`: with what is chosen already, or no longer.
    Choose(bool),
}

/// What is down together with a key.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Held {
    pub shift: bool,
    pub ctrl: bool,
    pub alt: bool,
    /// The key itself is held down, and this is not the first time.
    pub again: bool,
}

/// Windows are given by their handle as a number, because events also come from other threads.
#[derive(Debug)]
pub enum Event {
    /// Windows opened, closed, were minimised or changed desktop.
    Apps,
    /// This window has a new title or icon.
    Renamed(isize),
    /// This window asks for attention: Windows would flash its button.
    Attention(isize),
    /// GitHub has said which version is the newest, or why not.
    Update(Box<crate::update::Answer>),
    /// An ordinary window of ours, such as the control panel, was used from the taskbar.
    Frame(isize, crate::own::frame::Frame),
    /// This window of another program came to the front.
    Focus(isize),
    /// The person takes hold of this window with the mouse or the keyboard, to move it or to change its size.
    Grabbed(isize),
    /// And lets it go.
    LetGo(isize),
    /// The window with the focus moved or changed size.
    Moved(isize),
    /// On one of our input windows. The place is in physical pixels of the desktop.
    Mouse {
        window: isize,
        what: Mouse,
        x: i32,
        y: i32,
    },
    /// At the very bottom of a screen, where our cover keeps the hidden taskbar from hearing the mouse. In physical
    /// pixels of the desktop.
    Brink {
        what: Mouse,
        x: i32,
        y: i32,
    },
    /// The keyboard, while one of our panels has it.
    Key {
        window: isize,
        key: u16,
        held: Held,
    },
    /// This text goes on the clipboard, because the person has asked for it.
    Copied(String),
    /// Alt, Shift and an arrow, in a panel that has the keyboard.
    Reorder {
        window: isize,
        back: bool,
    },
    /// Keys for the shortcut, while the control panel waits for some. Nobody else gets them.
    Pressed {
        mods: HOT_KEY_MODIFIERS,
        key: u16,
    },
    Typed {
        window: isize,
        /// Half of a character, when it comes in two.
        char: u16,
    },
    /// The keyboard went somewhere else.
    Blur(isize),
    /// A screen reader uses the part with this key.
    Touch {
        window: isize,
        key: String,
        what: Touch,
    },
    /// Files are carried over this panel with the mouse, or let go there. In physical pixels of the desktop.
    Cargo {
        window: isize,
        step: CargoStep,
        at: (i32, i32),
        keys: Keys,
        cargo: Arc<Cargo>,
    },
    /// They are not over this panel any more.
    CargoLeft(isize),
    /// A mouse button went down somewhere on the desktop. Only heard while a panel wants to know.
    ClickAnywhere,
    /// Reshell's own menu is wanted: Shift and right click on a panel, which has this input window, or a right
    /// click on our icon.
    Menu(Option<isize>),
    /// Our icon in the notification area was clicked.
    Icon,
    /// This package was opened, for example with a double-click.
    Package(PathBuf),
    /// Another program wants this. The answer goes to that window.
    Command(Wanted, isize),
    Timer(usize),
    /// Screens, scaling, the usable area or Windows' own look may have changed.
    Settings,
    /// The clock was set, or the computer woke up.
    ClockSet,
    /// What reading the folder of this skin file gave.
    File {
        file: PathBuf,
        read: Files,
    },
    /// For an icon that shows what is in a file, or the icon in large. By the number of the picture.
    Thumbnail {
        of: u64,
        image: Option<Image>,
    },
    /// Of a window or a program.
    Picture {
        of: u64,
        image: Option<Image>,
    },
    /// What a window says about the program that it belongs to.
    Owner {
        window: isize,
        owner: Owner,
    },
    /// Somebody looks into a file, and there is something to show. See `preview`.
    Looked {
        number: u64,
        got: crate::preview::Got,
    },
    /// Volume, brightness, network or a radio is different.
    Control(News),
    /// A data source has something new.
    Source(Box<crate::sources::News>),
    /// A change of files is over.
    Changed(Box<crate::changes::Went>),
    /// A folder that was named or typed has been looked for.
    Arrived(Box<crate::going::Arrived>),
    /// About windows of Explorer that ours takes the place of.
    Folder(crate::explorer::News),
    /// What is installed.
    Programs(Vec<Installed>),
    /// The icons beside the clock.
    Tray(Vec<Seen>),
    /// The keys that the person has chosen were pressed.
    Shortcut(i32),
    /// The Windows key is down, and may be pressed alone. Presses are numbered.
    WindowsKeyDown(u32),
    /// It was pressed alone, and we have said that we would answer.
    WindowsKey,
    /// Tab is down while Alt is, or Esc after that. Presses are numbered.
    AltTabDown(u32, Step),
    /// We have said that we would act on it.
    AltTab(Step),
    /// Alt came up after that.
    AltTabOver,
    Quit,
    /// There is a new Windows taskbar, because Explorer was restarted.
    Explorer,
    /// Something about hiding the taskbar is different, or did not work.
    Taskbar,
    /// The same about Windows' own icons on the desktop.
    DesktopIcons,
    /// And about the wallpaper of a theme.
    Wallpaper(Heard),
}

static QUEUE: OnceLock<(Sender<Event>, u32)> = OnceLock::new();

/// Call once, on the thread that runs the message loop.
pub fn open() -> Receiver<Event> {
    let (tx, rx) = channel();
    let _ = QUEUE.set((tx, unsafe { GetCurrentThreadId() }));
    rx
}

pub fn post(e: Event) {
    let Some((tx, thread)) = QUEUE.get() else { return };
    if tx.send(e).is_ok() {
        // Callbacks run inside GetMessage, which only returns for a posted message.
        let _ = unsafe { PostThreadMessageW(*thread, WM_APP, WPARAM(0), LPARAM(0)) };
    }
}
