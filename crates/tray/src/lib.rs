//! The tray icons of other programs. Windows has no official way to ask for them, so this is made of three parts,
//! each as harmless as it can be. The decision behind it is in `docs/DECISIONS.md`.
//!
//! - `find`: which icons there are, with a name and a picture. It only reads: the registry, and a documented
//!   question to Windows about each icon.
//! - `listen`: for about a second a window of ours stands in for the taskbar, so that programs tell us what they
//!   tell Explorer: above all which message they want for a click. Everything is passed on to Explorer.
//! - `known`: what has been heard, so that no program is asked twice.
//! - `press`: what a click sends to the program.
//!
//! Invariants:
//! - No code of ours runs in other programs, and nothing about them or Explorer is changed.
//! - The stand-in is only there while [`listen`] runs. It ends after its time, and at once when Explorer's own
//!   taskbar goes away. Windows removes it when our process ends in any way.
mod find;
mod known;
mod listen;
mod press;
mod wire;

pub use find::{Finder, Found, program_of, windows_of};
pub use known::{Known, Way};
pub use listen::{TITLE, listen};
pub use press::{Click, press};
pub use wire::{Icon, Kind, Told};

/// What tells icons apart, as Windows does it.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Key {
    /// A window of the program, and a number of its choice.
    Window(isize, u32),
    /// A name of its own that stays the same.
    Guid(u128),
}
