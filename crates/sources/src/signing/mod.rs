//! Accounts at services: the sign-in in the browser, the keys that come of it, and reading with them. Which service it is
//! stands in its description, see the crate `service`.
//!
//! Invariants:
//! - The person signs in at the service, in the browser. No password ever comes here.
//! - A key goes only to the hosts of its description, and no answer sends it anywhere else.
//! - No key, code or client can be printed, and no message has one.
//! - Accounts are only read.
mod account;
mod back;
mod keys;
mod random;
mod refused;

pub use account::Account;
pub(crate) use account::{given, read};
pub use back::{SigningIn, sign_in};
pub(crate) use keys::Keys;
pub use keys::{client_in, withdraw};
pub(crate) use random::mark;

#[cfg(test)]
mod tests;
