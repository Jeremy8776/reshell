//! The skin format: reading, validation, data bindings and layout.
//!
//! This crate knows nothing about Windows. Text sizes come in through [`Measure`] and everything the
//! system reports comes in through [`World`], so all of it can be tested without a window.
//!
//! Flow: file bytes -> [`LiveSkin::offer`] -> [`Skin`] -> [`layout::build`] -> [`Scene`].

pub mod layout;
mod layout_apps;
mod live;
mod model;
mod parse;
mod reader;
mod scene;
mod template;
mod time;

pub use live::{Change, LiveSkin, MAX_BYTES};
pub use model::*;
pub use parse::{known_settings, parse};
pub use reader::{Problem, Problems};
pub use scene::{Action, App, Data, Element, Key, Measure, Memory, Part, Scene, World};
pub use template::{Needs, Template};
pub use time::{ClockStep, LocalTime, until_next};

pub use smooth_motion::Spring;
pub use smooth_shapes::{Rect, color::Color, rect};
