//! How blows, spells and techniques play out: the steps of `anims.lisp`.

use crate::Reach;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[cfg_attr(feature = "bake", derive(databake::Bake), databake(path = defs))]
pub enum Pose {
    Stand,
    Attack,
    /// The weapon raised, about to strike.
    Raise,
    Down,
    /// Arms up: cheering, casting, or holding something up.
    Cheer,
}

/// A step of an animation, see `anims.lisp`. Effects are numbers into
/// [`EFFECTS`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[cfg_attr(feature = "bake", derive(databake::Bake), databake(path = defs))]
pub enum Beat {
    /// A sound effect, by number, as [`Op::Sound`](crate::Op::Sound).
    Sound(u16),
    Pose(Pose),
    /// How the other of a double holds themselves.
    Partner(Pose),
    /// A small step in toward the target, in so many ticks.
    Lunge(u8),
    /// A small step away from the target, about to strike, in so many
    /// ticks.
    StepBack(u8),
    /// Right up to the target, so many pixels a tick.
    Run(u8),
    /// Back to where they stand, in so many ticks.
    Back(u8),
    /// An effect over each of those it's at, or whoever does it (`own`).
    Effect {
        effect: usize,
        pace: u8,
        own: bool,
    },
    /// What it does lands.
    Hit,
    /// The screen shakes so many ticks.
    Shake(u8),
    Flash,
    /// The field turns to shades of a colour, red, green and blue, till
    /// it's over.
    Wash([u8; 3]),
    /// So many ticks, or till the effects playing are over.
    Wait(Option<u8>),
    /// A line or a zone of them cut one by one, `each` an effect on them,
    /// `trail` one left behind.
    Cut {
        reach: Reach,
        thrown: Option<usize>,
        each: Option<usize>,
        trail: Option<usize>,
    },
    /// Something falls onto each of those it's at, in so many ticks.
    Fall {
        thrown: usize,
        ticks: u8,
    },
    /// Something thrown once round all of those it's at, leaving a trail.
    Round {
        thrown: usize,
        trail: Option<usize>,
    },
}
