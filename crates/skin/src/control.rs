//! What a skin can change on the computer itself: volume, brightness, Wi-Fi, Bluetooth, what is playing, notifications, questions and power, and which pages of
//! Windows Settings it can open. All of it needs the permission of the person, so a skin has to list what it
//! wants to control. Looking at these values needs none.
use crate::feed::{COMPUTER, FOLDERS, ItemKind, NETWORK, RECENT, RECYCLE_BIN};
use crate::skin::Switch;
use crate::value::Name;
use reshell_address::{Host, Target};

/// What the person is asked about.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Control {
    Volume,
    Brightness,
    Wifi,
    Bluetooth,
    Settings,
    Power,
    Media,
    /// Dismissing them.
    Notifications,
    /// Pressing the buttons of what waits for an answer.
    Answers,
    /// The sound of single programs, and which output and microphone are in use.
    Mixer,
}

impl Control {
    /// As written after `control =`.
    pub const ALL: [(&str, Control); 10] = [
        ("volume", Control::Volume),
        ("brightness", Control::Brightness),
        ("wifi", Control::Wifi),
        ("bluetooth", Control::Bluetooth),
        ("settings", Control::Settings),
        ("power", Control::Power),
        ("media", Control::Media),
        ("notifications", Control::Notifications),
        ("answers", Control::Answers),
        ("mixer", Control::Mixer),
    ];
    pub fn name(self) -> &'static str {
        Control::ALL.iter().find(|c| c.1 == self).map_or("", |c| c.0)
    }
    /// For the question to the person.
    pub fn explained(self) -> &'static str {
        match self {
            Control::Volume => "change the volume and mute the sound",
            Control::Brightness => "change the brightness of your screens",
            Control::Wifi => "switch Wi-Fi on and off",
            Control::Bluetooth => "switch Bluetooth on and off",
            Control::Settings => "open pages of Windows Settings",
            Control::Power => "lock, sleep, sign out, restart and shut down, each time after a question",
            Control::Media => "play, pause and skip what is playing",
            Control::Mixer => {
                "change how loud each program, output and microphone is, mute them, and choose which output and microphone are in use"
            }
            Control::Notifications => "dismiss your notifications",
            Control::Answers => {
                "pass your clicks on to the buttons of notifications and of programs that ask you something, such as \"Allow\""
            }
        }
    }
}

/// Everything a skin needs permission for.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Asks {
    /// Programs it wants to start.
    pub programs: Vec<String>,
    pub controls: Vec<Control>,
    /// The installed programs that are clicked in it.
    pub launch: bool,
    /// The icons beside the clock that are clicked in it.
    pub tray: bool,
    /// The folders whose names it shows, as the skin writes them.
    pub folders: Vec<String>,
    /// The hosts that it gets data from, each as [`reshell_address::Host`] writes it, and what it pings, as
    /// [`reshell_address::Target::permission`] does.
    pub web: Vec<String>,
    /// The programs of the person whose answers it shows, by the names of their folders. Each of them has a question of its own.
    pub helpers: Vec<String>,
    /// The notifications of Windows, with all they say, and what programs ask Reshell.
    pub notifications: bool,
    /// The windows of all programs, which it moves and gives another size.
    pub windows: bool,
    /// Which of events, tasks and notes it shows, wherever they come from.
    pub items: Vec<ItemKind>,
    /// Which of those that Reshell keeps it adds, ticks off and removes.
    pub keep: Vec<ItemKind>,
}

/// How a folder is called when the person is asked about it.
pub fn whose(folder: &str) -> String {
    match folder {
        COMPUTER => "all folders on this computer".into(),
        RECYCLE_BIN => "the Recycle Bin".into(),
        NETWORK => "the folders of other computers".into(),
        RECENT => "the files and folders that you opened lately".into(),
        f if FOLDERS.contains(&f) => format!("your folder {folder}"),
        // Nobody is asked about this one before it has been chosen.
        f if crate::ask::placeholder(f).is_some() => "the folder that you choose for it".into(),
        f => f.into(),
    }
}

/// The line about one host.
fn online(host: &str) -> String {
    if let Some(Ok(t)) = Target::permitted(host) {
        return match (t.this_computer(), t.home()) {
            (true, _) => "ping this computer itself".into(),
            (_, true) => {
                format!("ping the device {t} in your home network, to see whether it answers and how fast")
            }
            _ => {
                format!("ping {t}, to see whether it answers and how fast. It will see your internet address")
            }
        };
    }
    match Host::parse(host) {
        Ok(h) if h.this_computer() => {
            format!("get data from a program on this computer, at port {}", h.port())
        }
        Ok(h) if h.home() => {
            format!("get data from the device {} in your home network, at port {}", h.name(), h.port())
        }
        _ if host.starts_with("{ask.") => {
            "get data from the address that you fill in for it, which will see your internet address".into()
        }
        _ => format!("get data from {host}, which will see your internet address"),
    }
}

impl Asks {
    pub fn nothing(&self) -> bool {
        *self == Asks::default()
    }
    /// Whether this is on the list, or belongs to something that is.
    pub fn cover(&self, o: Order) -> bool {
        // Whoever may see notifications can lead to the page where Windows lets programs see them.
        self.controls.contains(&o.control()) || self.notifications && o == Order::Page(NOTICE_ACCESS)
    }
    /// One line for each thing, in plain words.
    pub fn lines(&self) -> Vec<String> {
        let launch = self.launch.then(|| "start the installed programs that you choose in it".to_string());
        let tray =
            self.tray.then(|| "pass your clicks on to the icons of programs beside the clock".to_string());
        let controls = self.controls.iter().map(|c| c.explained().to_string()).chain(launch).chain(tray);
        let folders = self.folders.iter().map(|f| {
            if f == COMPUTER {
                return "see the names of all files and folders on this computer and where they are, but nothing of what is \
                        in a file, and open those you click"
                    .to_string();
            }
            if f == NETWORK {
                return "show the disks that are folders of other computers, and after one more question for each, any other \
                        computer in your network"
                    .to_string();
            }
            if f == RECYCLE_BIN {
                return "see the names of what is in the Recycle Bin, and where it was".to_string();
            }
            let whose = whose(f);
            format!(
                "see the names of the files in {whose} and in all folders inside it, and open those you click"
            )
        });
        let notices = self.notifications.then(|| {
            "see your notifications and what programs ask you, with all they say, such as private messages and login codes, \
             and open the program of one you click"
                .to_string()
        });
        let windows =
            self.windows.then(|| "move the windows of your programs and change their size".to_string());
        notices
            .into_iter()
            .chain(windows)
            .chain(crate::items::lines(self))
            .chain(controls)
            .chain(folders)
            .chain(self.web.iter().map(|h| online(h)))
            .chain(self.helpers.iter().map(|h| format!("read what your helper \"{h}\" says")))
            .chain(self.programs.iter().map(|p| format!("start {p}")))
            .collect()
    }
}

/// Something with a level from 0 to 100.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Dial {
    Volume,
    Brightness,
}

impl Dial {
    /// The dial that a slider with this value turns.
    pub fn of(name: &Name) -> Option<Dial> {
        match name {
            Name::Volume => Some(Dial::Volume),
            Name::Brightness => Some(Dial::Brightness),
            _ => None,
        }
    }
    pub fn control(self) -> Control {
        match self {
            Dial::Volume => Control::Volume,
            Dial::Brightness => Control::Brightness,
        }
    }
}

/// Something that is on or off.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Toggle {
    Muted,
    Wifi,
    Bluetooth,
}

impl Toggle {
    pub fn of(name: &str) -> Option<Toggle> {
        match name {
            "muted" => Some(Toggle::Muted),
            "wifi" => Some(Toggle::Wifi),
            "bluetooth" => Some(Toggle::Bluetooth),
            _ => None,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Level {
    To(u8),
    By(i8),
}

impl Level {
    pub fn parse(s: &str) -> Option<Level> {
        let n = |s: &str| s.parse::<u8>().ok().filter(|n| *n <= 100);
        match (s.strip_prefix('+'), s.strip_prefix('-')) {
            (Some(up), _) => Some(Level::By(n(up)? as i8)),
            (_, Some(down)) => Some(Level::By(-(n(down)? as i8))),
            _ => Some(Level::To(n(s)?)),
        }
    }
    pub fn from(self, now: u8) -> u8 {
        match self {
            Level::To(n) => n,
            Level::By(n) => (now as i16 + n as i16).clamp(0, 100) as u8,
        }
    }
}

/// Where Windows says whether programs may see notifications.
const NOTICE_ACCESS: &str = "ms-settings:privacy-notifications";

/// Where Windows is made light or dark.
pub const COLORS: &str = "ms-settings:personalization-colors";

/// Pages of Windows Settings, by the name a skin uses. Nothing outside this list can be opened.
pub const PAGES: [(&str, &str); 12] = [
    ("home", "ms-settings:"),
    ("network", "ms-settings:network-status"),
    ("wifi", "ms-settings:network-wifi"),
    ("bluetooth", "ms-settings:bluetooth"),
    ("sound", "ms-settings:sound"),
    ("display", "ms-settings:display"),
    ("power", "ms-settings:powersleep"),
    ("notifications", "ms-settings:notifications"),
    ("notification_access", NOTICE_ACCESS),
    ("clipboard", "ms-settings:clipboard"),
    ("colors", COLORS),
    ("background", "ms-settings:personalization-background"),
];

/// Ways to leave the computer. Reshell asks before each of them, every time.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Power {
    Lock,
    Sleep,
    SignOut,
    Restart,
    ShutDown,
}

impl Power {
    /// As written after `power`.
    pub const ALL: [(&str, Power); 5] = [
        ("lock", Power::Lock),
        ("sleep", Power::Sleep),
        ("sign_out", Power::SignOut),
        ("restart", Power::Restart),
        ("shut_down", Power::ShutDown),
    ];
}

/// A button of the player that is in use.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Media {
    /// Or pause, when it plays.
    Play,
    Next,
    Previous,
}

impl Media {
    /// As written after `media`.
    pub const ALL: [(&str, Media); 3] =
        [("play", Media::Play), ("next", Media::Next), ("previous", Media::Previous)];
}

/// Something to change on the computer.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Order {
    Turn(Dial, Level),
    Flip(Toggle, Switch),
    /// The address of a page from [`PAGES`].
    Page(&'static str),
    Power(Power),
    Media(Media),
}

impl Order {
    pub fn control(self) -> Control {
        match self {
            Order::Turn(d, _) => d.control(),
            Order::Flip(Toggle::Muted, _) => Control::Volume,
            Order::Flip(Toggle::Wifi, _) => Control::Wifi,
            Order::Flip(Toggle::Bluetooth, _) => Control::Bluetooth,
            Order::Page(_) => Control::Settings,
            Order::Power(_) => Control::Power,
            Order::Media(_) => Control::Media,
        }
    }
}

/// What the computer says about all this. `None`: not known yet, or this computer has none.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Controls {
    /// In per cent.
    pub volume: Option<u8>,
    pub muted: Option<bool>,
    /// The output for sound that is in use.
    pub output: Option<String>,
    /// Of the screen that was picked, or else of the main one.
    pub brightness: Option<u8>,
    /// The name of the screen that the person has picked for the brightness. `None`: all of them together.
    pub lit: Option<String>,
    pub network: Option<Network>,
    pub address: Address,
    pub wifi: Option<bool>,
    pub bluetooth: Option<bool>,
    pub energy: Energy,
}

/// Where the power comes from, and what Windows does with it.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Energy {
    /// In per cent. `None`: there is no battery.
    pub battery: Option<u8>,
    pub charging: Option<bool>,
    /// Minutes that it still lasts. `None`: Windows does not say, for example while it charges.
    pub left: Option<u32>,
    pub plugged: Option<bool>,
    /// One of [`MODES`].
    pub mode: Option<&'static str>,
}

/// The power modes in the order in which Windows counts them, as people read them.
pub const MODES: [&str; 7] = [
    "battery saver",
    "best power efficiency",
    "balanced",
    "better performance",
    "best performance",
    "game mode",
    "mixed reality",
];

/// The numbers of this computer in the network that it is connected to.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Address {
    /// IPv4, such as "192.168.1.5".
    pub v4: Option<String>,
    pub v6: Option<String>,
}

/// The connection to the internet.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Network {
    /// Empty without a connection.
    pub name: String,
    /// "wifi", "cable", "mobile", "other" or "none".
    pub kind: &'static str,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn levels() {
        assert_eq!(Level::parse("50"), Some(Level::To(50)));
        assert_eq!(Level::parse("+5").map(|l| l.from(98)), Some(100));
        assert_eq!(Level::parse("-5").map(|l| l.from(3)), Some(0));
        for wrong in ["", "+", "101", "+-5", "5%", "loud", "-101"] {
            assert_eq!(Level::parse(wrong), None, "{wrong}");
        }
    }
}
