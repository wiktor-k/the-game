//! What songs do.

use crate::Boost;

/// What a song does played on the map, see `Game::sing`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[cfg_attr(feature = "bake", derive(databake::Bake), databake(path = defs))]
pub enum OnMap {
    /// Monsters nearby fall asleep: no fight unless struck first.
    Sleep,
    /// Monsters nearby dance, seeing nothing, till the map's left.
    Dance,
    /// The day's rain clears.
    Clear,
    /// It rains for the day, on a map where it can (with `rain`).
    Rain,
    /// Someone of this map comes to the party, wherever they are, does their
    /// `(on event visit …)` and goes.
    Visit {
        map: &'static str,
        who: &'static str,
    },
}

/// What a song does played in battle, see [`crate::battle`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[cfg_attr(feature = "bake", derive(databake::Bake), databake(path = defs))]
pub enum SongEffect {
    /// A dish's boost on everyone standing, half as strong.
    Boost(Boost),
    /// The monsters lose their next turn, but not a boss.
    Sleep,
    /// The monsters slowed for three of their turns, but not a boss.
    Slow,
}
