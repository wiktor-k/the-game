//! Compiler for NPC scripts, run by `game/build.rs`.
//!
//! Scripts are S-expressions with a section per event:
//!
//! ```text
//! (on start
//!   (loop (walk left 2) (wait 60) (walk right 2)))
//! (on interact
//!   (face player)
//!   (if met-old-man
//!     (say "Still here?")
//!     (do (say "Hello!") (set met-old-man))))
//! ```
//!
//! They compile to a flat list of [`Op`]s with jumps, which the game runs
//! without allocating. Flag, item and character names become numbers; items
//! and characters must be defined in their lists (see [`items`] and
//! [`characters`]). See `README.md` here for the language.

mod anims;
mod cards;
mod cast;
mod compile;
mod fmt;
mod habits;
mod include;
mod items;
mod monsters;
mod names;
mod ops;
mod party;
mod read;
pub mod saved;
mod skills;
mod songs;
mod testing;
#[cfg(test)]
mod tests;
mod uses;

pub use defs::*;

pub use anims::*;
pub use cards::*;
pub use cast::*;
pub use compile::*;
pub use fmt::*;
pub use habits::*;
pub use include::*;
pub use items::*;
pub use monsters::*;
pub use names::*;
pub use ops::*;
pub use party::*;
pub use read::*;
pub use skills::*;
pub use songs::*;
pub use testing::*;
pub use uses::*;
