//! Limit breaks: one for each of the party, done by an input of its own once
//! their gauge is full.

/// How one's done.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[cfg_attr(feature = "bake", derive(databake::Bake), databake(path = defs))]
pub enum Input {
    /// A, as often as it's pressed: a blow each.
    Mash,
    /// A row of arrows copied in time: a cut for each right one, and one more
    /// at every foe if they all were.
    Steps,
    /// A as each bell rings: HP and MP for everyone each time; if they all
    /// were, the fallen get up, and everyone has Regen.
    Bells,
}

/// What fills its gauge.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[cfg_attr(feature = "bake", derive(databake::Bake), databake(path = defs))]
pub enum FilledBy {
    /// Being hurt.
    Hurt,
    /// The others being hurt.
    Others,
    /// The MP they spend.
    Magic,
}

/// A full gauge.
pub const LIMIT_FULL: u8 = 100;
