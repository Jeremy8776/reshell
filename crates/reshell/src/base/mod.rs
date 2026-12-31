//! A skin that was made from another one can follow it: when that one, its base, gets better, its maker sees what is new and takes
//! it over with one press or one command. `docs/BASES.md` tells makers about it.
//!
//! A copy has a folder `base` in it, with the base as it was then. With that, and the base of today, `reshell_skin::merge` tells what
//! the base has changed from what the maker has changed.
//!
//! `record.rs` is that folder, `find.rs` finds the base of today, `plan.rs` works out what an update would do and does it, `tell.rs` puts
//! it into words, `later.rs` remembers a "Not now", and `command.rs` is `reshell --base`.
//!
//! Invariants:
//! - A skin never changes because its base has. It looks as its folder says, and only its maker starts an update.
//! - Where both have changed the same, the maker's stays, and the place is told.
//! - What comes out is read and tried like any skin before a byte of it is written. Then all of it is written or nothing, and what was
//!   there is kept first.
//! - It gives no permission. What the new base wants for the first time is asked as ever.
//! - The folder `base` has no effect on how the skin looks and is no skin of its own. It stays out of packages.
mod command;
mod find;
pub mod later;
mod plan;
mod record;
mod tell;

pub use command::{What, run};
pub use find::{State, look};
pub use plan::{Change, Place, Plan, plan};
pub use record::{has_conflicts, is_record, take_along};
pub use tell::{at, brings, clean, shown, sides};

#[cfg(test)]
mod tests;
