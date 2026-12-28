//! Hides the Windows taskbar and gives it back, and in the same way the icons on the desktop (`icons`). The design is in `docs/TASKBAR-RECOVERY.md`.
//!
//! Invariants:
//! - The only lasting changes are to two settings of Windows itself: "automatically hide the taskbar" and "show flashing
//!   on taskbar apps". The window of the taskbar is never hidden, moved or restyled, so it stays within reach when every
//!   process of ours is gone.
//! - A note is on disk before those settings are changed, and until they have been changed back.
//! - Nothing is hidden before a guard is waiting for our end.
//! - Only one program hides it at a time.
//! - Nobody but the thread in `keeper` and the guard waits for Explorer.
mod claim;
mod explorer;
mod flashing;
mod guard;
mod hold;
mod icons;
mod keeper;
mod orders;
mod room;
mod wait;

pub use claim::Claim;
pub use explorer::Explorer;
pub use flashing::OFF;
pub use guard::{Guard, step_out, wait_and_give_back};
pub use hold::{Hidden, Note, give_back, hide, show};
pub use icons::{Desktop, IconKeeper, Icons, give_icons_back, hide_icons};
pub use keeper::{Keeper, Kept, News, State, Want};
pub use room::{BAR_NEWS, Edge, Strip, thickness};
pub use wait::within;

/// The taskbar as far as we touch it. Tests use a stand-in.
pub trait Taskbar {
    /// False while Explorer is not running.
    fn present(&self) -> bool {
        self.window().is_some()
    }
    /// The window of the main taskbar. Another number means that Explorer was restarted.
    fn window(&self) -> Option<isize>;
    /// Windows' setting to hide the taskbar automatically.
    fn auto_hide(&self) -> bool;
    fn set_auto_hide(&self, on: bool);
    /// Windows' setting to show that a program asks for attention, as the number that Windows keeps. [`OFF`] is off, and
    /// everything else is on, also when there is none.
    fn flashing(&self) -> Option<u32>;
    fn set_flashing(&self, value: Option<u32>) -> Result<(), String>;
    /// Room at a screen edge, which belongs to this window.
    fn room(&self, window: isize) -> Option<Box<dyn Strip>>;
    /// The right to hide it. Nobody else may, for as long as it is held.
    fn claim(&self) -> Option<Claim>;
}
