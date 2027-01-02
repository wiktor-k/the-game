//! What skills do, and how they're mastered.

use crate::{Boost, Growth, Spell};

/// What a skill does, with its numbers once learnt.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[cfg_attr(feature = "bake", derive(databake::Bake), databake(path = defs))]
pub enum Kind {
    /// So much damage to one foe.
    Spell(Spell, u16),
    /// So much damage to one foe, of no element: nothing's hurt more or less by
    /// it.
    Void(u16),
    /// Out of tiles that say two things at once: one and then the other, by turns,
    /// at whoever it likes, of the party too. Each is a skill's number.
    Wild(usize, usize),
    /// So much HP to one of the party.
    Heal(u16),
    /// So much more of a stat, for good, each time it's learnt.
    Gain(Growth, u16),
    /// So much MP drawn out of a foe for the caster, as monsters sap the
    /// party's. Ice magic.
    Sap(u16),
    /// A dish's boost for one of the party, for its turns.
    Boost(Boost),
    /// A technique: a strike, so many in a hundred of a plain attack's
    /// damage, each foe's defense counting; no element. At one foe, or more
    /// in a line or a zone, by how it's done.
    Tech(u16, Reach),
    /// A blow held back till their next turn, its rank away, then landing by
    /// itself: so many in a hundred of their attack, before the defense.
    /// Lost if they're hurt meanwhile by a spell of `element`, or a blow
    /// taking `blow` in a hundred of their HP or more.
    Charge {
        hit: u16,
        element: Option<Spell>,
        blow: Option<u8>,
    },
    /// Defending, and answering the first strike to land before their next
    /// turn with one of so many in a hundred of their attack.
    Stance(u16),
    /// A barrier on one of the party for so many of their turns: spells cast
    /// at them bounce back to the caster. Ice magic.
    Mirror(u8),
    /// Taking an item a foe has: Steal.
    Steal,
    /// A bite, so many in a hundred of a plain attack's damage, all of it
    /// back as HP: Drain. Nobody learns it: monsters know it.
    Drain(u16),
    /// Seeing into a foe: its HP, elements, what it has; on the map, into
    /// someone's mind. Scan.
    Scan,
    /// Turning a foe into its card, the weaker the likelier: Card.
    Card,
    /// A monster called by its card into the caster's place, for the rest of
    /// a battle: Call.
    Call,
    /// Call skill `of` mastered, beside it (Call★): whoever sleeps in a card
    /// there's only one of is called, the card not used up, but at rest till
    /// a night's sleep. Never learnt: there once `of` is mastered.
    Wake { of: usize },
    /// Those who came with whoever does it and fell are called again, in
    /// the element of spell `of`: Fire Call. Nobody learns it: monsters
    /// know it.
    Recall { of: usize },
    /// What was done last is done again, for nothing: by anyone else in the
    /// battle, or only by others of whoever does it's side. Nobody learns
    /// it.
    Mime { allies: bool },
    /// Defending till their next turn, and stepping in when one of the
    /// others is struck at, taking it for them: Cover. Nobody learns it.
    Cover,
    /// Something that grows or lies about on the map: Forage. Nobody learns
    /// it.
    Forage,
    /// Card skill `of` mastered, beside it: a card redeemed for its two
    /// items (Card★). Never learnt: there once `of` is mastered.
    Redeem { of: usize },
    /// Scan skill `of` mastered, beside it: on the map, what's hidden
    /// around revealed (Scan★). Never learnt: there once `of` is mastered.
    Reveal { of: usize },
    /// A double technique, as in Chrono Trigger: one does `tech` and
    /// another `spell`, together, `hit` in a hundred of what [`Duet`] says.
    /// Never learnt: there whenever both know theirs, see [`pair`].
    Double { hit: u16, tech: usize, spell: usize },
    /// Spell `of`, reaching more, `power` in a hundred as strong, for its
    /// own MP. Never learnt: there once `of` is mastered, beside it; or
    /// `own`, a skill of its own, lent by a weapon.
    Star {
        of: usize,
        spread: Spread,
        power: u16,
        own: bool,
    },
}

/// What a double technique does, by what its two halves are.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Duet {
    /// A technique at a line or a zone, a spell's element in it: so many in
    /// a hundred of a plain attack's damage to each.
    Element(Reach, Spell),
    /// The same with healing: the whole party, so many in a hundred of what
    /// that heals.
    Heal,
    /// Two spells at one foe: so many in a hundred of both, with no element
    /// for it to resist, and it's shocked, never a boss.
    Steam([Spell; 2]),
    /// A blow held back, hurried: it lands now, so many in a hundred of
    /// their attack.
    Hurry,
    /// Healing kept by a Mirror for the next of the party to fall: they get
    /// back up, with so many in a hundred of what it heals.
    Wind,
    /// A spell off a Mirror: so many in a hundred of it, and again at the
    /// next foe, for as long as A is on time.
    Bounce(Spell),
}

impl Duet {
    /// What `first` and `second` do together, if anything.
    pub fn of(first: Kind, second: Kind) -> Option<Self> {
        Some(match (first, second) {
            (Kind::Tech(_, Reach::One), _) => return None,
            (Kind::Tech(_, reach), Kind::Spell(spell, _)) => Self::Element(reach, spell),
            (Kind::Tech(..), Kind::Heal(_)) => Self::Heal,
            (Kind::Spell(one, _), Kind::Spell(other, _)) if one != other => {
                Self::Steam([one, other])
            }
            (Kind::Charge { .. }, Kind::Boost(Boost::Haste)) => Self::Hurry,
            (Kind::Heal(_), Kind::Mirror(_)) => Self::Wind,
            (Kind::Mirror(_), Kind::Spell(spell, _)) => Self::Bounce(spell),
            _ => return None,
        })
    }

    /// Whether it's for the party; the rest are at foes.
    pub fn helps(self) -> bool {
        matches!(self, Self::Heal | Self::Wind)
    }
}

/// How a technique is done, and so whom it reaches.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[cfg_attr(feature = "bake", derive(databake::Bake), databake(path = defs))]
pub enum Reach {
    /// One foe, stepped up to.
    One,
    /// A line from the user through the foe aimed at and on: dashed along,
    /// cutting each.
    Dash,
    /// The same line, a stone skipping from foe to foe.
    Stone,
    /// A zone round the foe aimed at: a shuriken spinning round it.
    Shuriken,
    /// The same zone: the user spins through it.
    Spin,
}

impl Reach {
    /// Whether it reaches a line of foes.
    pub fn line(self) -> bool {
        matches!(self, Reach::Dash | Reach::Stone)
    }

    /// Whether it reaches a zone of foes.
    pub fn zone(self) -> bool {
        matches!(self, Reach::Shuriken | Reach::Spin)
    }
}

/// Whom a mastered skill beside its plain one reaches.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[cfg_attr(feature = "bake", derive(databake::Bake), databake(path = defs))]
pub enum Spread {
    /// Every foe round the one aimed at.
    Zone,
    /// Every foe on the line from the caster through the one aimed at.
    Line,
    /// Every foe, or for healing, the whole party.
    All,
}

/// Mastering a skill, as in Tales of Phantasia: a scroll of a skill known
/// already, in a weapon's slot, counts the HP its uses take off foes or
/// heal in battle; at `points` it's mastered, a star after its name.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[cfg_attr(feature = "bake", derive(databake::Bake), databake(path = defs))]
pub enum Master {
    /// In its place, so many in a hundred as strong, and its rank.
    Better {
        points: u16,
        power: u16,
        rank: Option<u8>,
    },
    /// Beside it, reaching more for its own MP, `power` in a hundred as
    /// strong.
    Beside {
        points: u16,
        spread: Spread,
        mp: u16,
        power: u16,
    },
}

impl Master {
    /// What mastering it takes: HP its uses take off foes or heal.
    pub fn points(self) -> u16 {
        match self {
            Master::Better { points, .. } | Master::Beside { points, .. } => points,
        }
    }
}
