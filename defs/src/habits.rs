//! What gear does by itself while it's worn, where its runes say when:
//! `habits.lisp`.

use crate::{Growth, Passive, Spell, Status};

/// Something gear does by itself. So many in a hundred, or so much, is for runes
/// that say that and no more; the stronger they are, the more.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[cfg_attr(feature = "bake", derive(databake::Bake), databake(path = defs))]
pub enum Habit {
    /// As a weapon does, see `items.lisp`: its wearer's Attacks are of an
    /// element, leave a status, drain HP or are critical hits more often.
    Element(Spell),
    Inflicts(Status, u8),
    Drains(u8),
    Critical(u8),
    /// As any gear may: striking back, and MP back for a parry.
    Counter(u8),
    Parry(u8),
    /// As a scroll burned into an accessory does.
    Passive(Passive),
    /// More of a stat, HP or MP.
    Gain(Growth, u8),
    /// That element heals them instead of hurting, so many times in a hundred.
    Eats(Spell, u8),
    /// That status doesn't stick, so many times in a hundred.
    Proof(Status, u8),
    /// None does.
    Steady(u8),
    /// So many in a hundred more AP from battles.
    Ap(u8),
    /// The spell its runes say besides when, cast as it happens, so many times in
    /// a hundred: for its MP, if they have it, or `free`.
    Casts {
        often: u8,
        free: bool,
    },
    /// Their first turn comes at once.
    First,
    /// Fallen, they get up again, once a battle, with so many in a hundred of
    /// their HP.
    Rise(u8),
    /// It's light round them in the dark.
    Light,
}
