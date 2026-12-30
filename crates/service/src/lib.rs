//! What a service with a sign-in is. A small description in TOML says where to sign in, what to read and what an entry
//! looks like. Nothing here knows a service by name, apart from the list of descriptions that come with Reshell.
//!
//! Invariants:
//! - A key to an account goes only to the hosts that stand in its description. [`Service::hosts`] names them all, and what
//!   is kept is tied to them, so a changed description does not get an old key.
//! - All of them have https. Only this computer may do without, to try things out.
//! - A host is never put together from an answer: `{list}` and the like can only stand after it.
//! - Nothing here goes online, reads a clock or prints a secret. Whoever calls does that.
mod read;
mod refused;
mod rows;
mod sign;

pub use read::{Lists, MOST_DAYS, Read, Service, SignIn, Take};
pub use refused::{Known, Means, Refused, plain};
pub use rows::{Row, entry};
pub use sign::{Client, Grant, Refusal, Returned, exchange, permission, renewal, returned, withdrawal};

/// Those that come with Reshell: the name of the file, and what is in it.
pub const OURS: [(&str, &str); 1] = [("google", include_str!("../services/google.toml"))];

/// The names from the outside in, as in "start.date".
pub type Path = Vec<String>;
