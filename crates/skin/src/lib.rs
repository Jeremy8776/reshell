//! The skin format and everything about it that needs no window: reading and validation, states, actions,
//! layout, and movement.
//!
//! This crate knows nothing about Windows. Text sizes come in through [`Measure`] and everything the
//! system reports comes in through [`World`], so all of it can be tested without a screen.
//!
//! Flow: files of a skin -> [`LiveSkin::offer`] -> [`Skin`]; with a [`Session`] and a [`World`] ->
//! [`Stage::build`] -> [`Scene`]. What the person does goes into the session, and a new scene follows.

mod about;
mod ask;
mod build;
mod carry;
mod change;
mod check;
mod check_apps;
mod choose;
mod chord;
mod condition;
mod control;
pub mod edit;
mod entry;
mod feed;
mod find;
pub mod flight;
mod go;
pub mod grid;
mod hide;
mod items;
mod join;
pub mod knobs;
mod layout;
mod live;
mod long;
mod memo;
mod near;
mod nodes;
mod order;
mod pack;
mod peek;
mod photos;
mod pins;
mod place;
mod places;
mod preview;
mod props;
mod questions;
mod read;
mod read_feed;
mod read_on;
mod read_part;
mod read_props;
mod read_tiles;
mod read_web;
mod reader;
mod remember;
mod scene;
mod screens;
mod session;
mod shown;
pub mod size;
mod skin;
mod sort;
mod swing;
mod template;
mod theme;
mod tiles;
mod time;
pub mod topics;
pub mod track;
mod tree;
mod value;
mod walk;
mod web;
pub mod write;

pub use ask::{Ask, AskKind};
pub use build::{Area, PAPER, Stage};
pub use carry::{Landing, Lift};
pub use change::FileChange;
pub use chord::{Chord, Key};
pub use condition::Cond;
pub use control::*;
pub use entry::*;
pub use feed::*;
pub use find::{fit, ranked};
pub use go::{To, crumbs, keep, steps_of};
pub use items::today;
pub use join::{Face, Fused, Joint, REACH, TOUCH};
pub use live::{Change, Files, LiveSkin, MAX_BYTES, Read};
pub use long::Rows;
pub use order::{InHand, can_move};
pub use pack::Pack;
pub use photos::{Photo, Photos};
pub use pins::{NO_NOTICES, Pin};
pub use place::{Moved, Stand};
pub use preview::{key_at, previews, space_at};
pub use props::*;
pub use read::{known_settings, parse, parse_own, parse_telling, parse_under};
pub use read_on::state_name;
pub use reader::{LeftOut, Problem, Problems, did_you_mean};
pub use scene::*;
pub use screens::{Seat, seats};
pub use session::{Effect, FileUse, Focus, Session, Who};
pub use skin::*;
pub use sort::SkinKind;
pub use swing::{movers, swing};
pub use template::Template;
pub use theme::{Colors, Theme};
pub use tiles::*;
pub use time::{ClockStep, LocalTime, until_next};
pub use value::*;
pub use walk::{Pick, Stride, stride};
pub use web::{Filling, Path, Request, Web};

pub use reshell_address::{Host, Url};
pub use smooth_motion::Spring;
pub use smooth_shapes::{Rect, color::Color, rect};
