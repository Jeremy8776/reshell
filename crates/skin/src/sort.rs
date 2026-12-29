//! What a skin is for. It only says in which folder of the control panel the skin is, and keeps those that show what the
//! format can do apart from those that somebody uses every day.

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum SkinKind {
    /// At an edge, with windows, a clock and so on.
    Bar,
    /// A button with a panel that opens, such as a launcher.
    Panel,
    /// On the desktop, and there all the time.
    Widget,
    /// Shows files, or arranges the windows of other programs.
    Window,
    /// To try things out with, or to learn from.
    Demo,
}

pub const KINDS: [(&str, SkinKind); 5] = [
    ("bar", SkinKind::Bar),
    ("panel", SkinKind::Panel),
    ("widget", SkinKind::Widget),
    ("window", SkinKind::Window),
    ("demo", SkinKind::Demo),
];
