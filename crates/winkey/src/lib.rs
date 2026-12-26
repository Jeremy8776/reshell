//! A press of the Windows key alone, for a panel of ours. The design is in `docs/TASKBAR-RECOVERY.md`.
//!
//! Windows has no ordinary way for this: a registered shortcut with only the Windows key goes off as the key goes
//! down, also for Win+E, and Start opens all the same. So this is a keyboard hook, the only one in the program.
//!
//! Invariants:
//! - No key is ever held back, changed or remembered. Windows gets all of them, at once. When the Windows key comes
//!   up again after it was pressed alone, a neutral key is sent just before. To Windows that is a combination,
//!   so Start stays shut.
//! - That key is only sent when the program has said, during this very press, that it will answer. A program that
//!   hangs, or waits for an answer itself, says nothing, and Start opens.
//! - Windows takes the hook away with the thread it belongs to, however that ends. When the thread itself hangs,
//!   Windows goes on without it after a moment. So there is nothing to give back.
mod alone;
mod hook;
mod line;

pub use hook::{Keys, Taken, open_start};
