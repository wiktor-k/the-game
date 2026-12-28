//! What items do.

use core::fmt::Write;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
#[cfg_attr(feature = "bake", derive(databake::Bake), databake(path = defs))]
pub enum Effect {
    Heal(u16),
    /// All of one's HP.
    HealFull,
    /// So much HP to everyone in the party, see [`use_on`].
    HealAll(u16),
    /// A fallen one back on their feet with so much HP; other healing
    /// doesn't reach the fallen.
    Revive(u16),
    /// So much MP to one of the party, standing.
    Mp(u16),
    /// Kept for a script to take, like a key.
    #[default]
    Key,
    /// Only goes in a weapon's slot, to learn its skill from.
    Scroll,
    /// Gets the party away from a battle, not a boss's.
    Flee,
    /// Worn in a slot, raising a stat.
    Equip(Slot, Stat, u16),
    /// In battle, a spell at one monster.
    Spell(Spell, u16),
    /// In battle, so much damage to every monster, whatever its defense
    /// and element.
    Blast(u16),
    /// Planted in a garden, grows so many of an item overnight.
    Seed(u16, u8),
    /// Used from the menu, turns into one of these, by how often, out of
    /// their sum (a card only with the Cards).
    Random(&'static [(Gain, u8)]),
    /// Eaten, raises max HP or a stat by so much, for good: like gear, but
    /// it stays, in battle too.
    Grow(Growth, u16),
}

impl Effect {
    /// Whether it's eaten, unless the item says `(not-food)`: anything that
    /// heals or revives.
    pub fn edible(&self) -> bool {
        matches!(
            self,
            Effect::Heal(_)
                | Effect::HealFull
                | Effect::HealAll(_)
                | Effect::Revive(_)
                | Effect::Grow(..)
        )
    }
}

/// Something gained, for a note: "Got Potion", "Got Slime card".
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[cfg_attr(feature = "bake", derive(databake::Bake), databake(path = defs))]
pub enum Gain {
    /// Index into `ITEMS`.
    Item(usize),
    /// Index into `CARDS`.
    Card(usize),
    /// Cards of more than one kind at once.
    Cards,
}

/// What a dish raises for good.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[cfg_attr(feature = "bake", derive(databake::Bake), databake(path = defs))]
pub enum Growth {
    MaxHp,
    MaxMp,
    Stat(Stat),
}

impl Growth {
    pub fn label(self) -> &'static str {
        match self {
            Growth::MaxHp => "Max HP",
            Growth::MaxMp => "Max MP",
            Growth::Stat(stat) => stat.label(),
        }
    }

    /// Short, for lists: "HP", "ATK".
    pub fn short(self) -> &'static str {
        match self {
            Growth::MaxHp => "HP",
            Growth::MaxMp => "MP",
            Growth::Stat(stat) => stat.label(),
        }
    }
}

/// Where gear is worn, one piece each.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[cfg_attr(feature = "bake", derive(databake::Bake), databake(path = defs))]
pub enum Slot {
    Weapon,
    Armor,
    Accessory,
}

impl Slot {
    pub fn name(self) -> &'static str {
        match self {
            Slot::Weapon => "Weapon",
            Slot::Armor => "Armor",
            Slot::Accessory => "Accessory",
        }
    }
}

/// A stat gear can raise.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[cfg_attr(feature = "bake", derive(databake::Bake), databake(path = defs))]
pub enum Stat {
    Attack,
    Defense,
    Speed,
    /// How likely strikes land, against a foe's; from accessories.
    Luck,
}

impl Stat {
    pub fn label(self) -> &'static str {
        match self {
            Stat::Attack => "ATK",
            Stat::Defense => "DEF",
            Stat::Speed => "SPD",
            Stat::Luck => "LUK",
        }
    }
}

/// What a cooked dish does in battle besides healing, for a few of the
/// eater's turns.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[cfg_attr(feature = "bake", derive(databake::Bake), databake(path = defs))]
pub enum Boost {
    /// Turns come twice as often.
    Haste,
    /// Half as much defense again.
    Guard,
    /// Half as much attack again.
    Power,
    /// A tenth of their HP back at each turn.
    Regen,
    /// More critical hits.
    Focus,
}

impl Boost {
    pub fn name(self) -> &'static str {
        match self {
            Boost::Haste => "Haste",
            Boost::Guard => "Guard",
            Boost::Power => "Power",
            Boost::Regen => "Regen",
            Boost::Focus => "Focus",
        }
    }

    /// The boost named `name` in items.lisp, e.g. `haste`.
    pub fn named(name: &str) -> Option<Boost> {
        match name {
            "haste" => Some(Boost::Haste),
            "guard" => Some(Boost::Guard),
            "power" => Some(Boost::Power),
            "regen" => Some(Boost::Regen),
            "focus" => Some(Boost::Focus),
            _ => None,
        }
    }
}

/// What a dark scroll does to whoever wears it, burned into their weapon.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[cfg_attr(feature = "bake", derive(databake::Bake), databake(path = defs))]
pub enum Curse {
    /// Techniques cost this many times their MP, in HP, and no MP.
    Blood(u8),
    /// One in this many of the HP their blows take comes back at them.
    Recoil(u8),
}

/// What a bad scroll does to whoever wears it, burned into an accessory.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[cfg_attr(feature = "bake", derive(databake::Bake), databake(path = defs))]
pub enum Bad {
    /// One in this many of their turns in battle, 1 MP lost.
    Leak(u8),
    /// So much off a stat, folded into the piece's at build.
    Stat(Stat, i8),
}

/// What a scroll gives whoever wears it, burned into an accessory, where
/// in a weapon it teaches.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[cfg_attr(feature = "bake", derive(databake::Bake), databake(path = defs))]
pub enum Passive {
    /// At each of their turns in battle, so much in a hundred of their
    /// most HP or MP back.
    Hp(u8),
    Mp(u8),
    /// This element's damage halved.
    Resist(Spell),
    /// A monster's spell bounced back at it, so many times in a hundred.
    Mirror(u8),
    /// A dish's boost as a battle starts.
    Boost(Boost),
    /// The monsters' HP bars.
    Scan,
    /// Steal, a step further than they've learnt it: at all, or with a go
    /// more at each thing.
    Steal,
}

impl Passive {
    /// In a few words, for the menu.
    pub fn write(self, w: &mut impl Write) -> core::fmt::Result {
        match self {
            Passive::Hp(_) => w.write_str("HP comes back"),
            Passive::Mp(_) => w.write_str("MP comes back"),
            Passive::Resist(spell) => write!(w, "half {} damage", spell.name()),
            Passive::Mirror(_) => w.write_str("some spells bounce"),
            Passive::Boost(boost) => write!(w, "{} at the start", boost.name()),
            Passive::Scan => w.write_str("foes' HP bars"),
            Passive::Steal => w.write_str("lets you steal"),
        }
    }
}

/// Which fish go for a bait.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[cfg_attr(feature = "bake", derive(databake::Bake), databake(path = defs))]
pub enum Bait {
    /// Any fish.
    Any,
    /// Only big ones, from farther.
    Big,
}

/// So much damage to one foe, whatever its defense, each with its own look
/// and sound.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[cfg_attr(feature = "bake", derive(databake::Bake), databake(path = defs))]
pub enum Spell {
    Fire,
    Ice,
    Thunder,
    Rock,
}

impl Spell {
    pub const ALL: [Spell; 4] = [Spell::Fire, Spell::Ice, Spell::Thunder, Spell::Rock];

    pub fn name(self) -> &'static str {
        match self {
            Spell::Fire => "fire",
            Spell::Ice => "ice",
            Spell::Thunder => "thunder",
            Spell::Rock => "rock",
        }
    }

    /// The element it's strong against what's at home in: fire and ice,
    /// thunder and rock.
    pub fn opposite(self) -> Spell {
        match self {
            Spell::Fire => Spell::Ice,
            Spell::Ice => Spell::Fire,
            Spell::Thunder => Spell::Rock,
            Spell::Rock => Spell::Thunder,
        }
    }

    /// The spell named `name` in scripts, e.g. `fire`.
    pub fn named(name: &str) -> Option<Spell> {
        match name {
            "fire" => Some(Spell::Fire),
            "ice" => Some(Spell::Ice),
            "thunder" => Some(Spell::Thunder),
            "rock" => Some(Spell::Rock),
            _ => None,
        }
    }

    /// The animation of a spell of its element.
    pub fn anim(self) -> &'static str {
        match self {
            Spell::Fire => "fire",
            Spell::Ice => "ice",
            Spell::Thunder => "thunder",
            Spell::Rock => "rock",
        }
    }
}

/// What a spell or a bite leaves on whoever it hurts, for some of their
/// turns: they lose their turn, burn away at the start of them, they come
/// half as often, or their defense is halved. Or the Lullaby's: asleep,
/// the turn's lost. Or poisoned: a little HP each turn till healed.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Status {
    Stun,
    Burn,
    Slow,
    Shock,
    Sleep,
    Poison,
}

impl Status {
    const ALL: [Status; 6] = [
        Status::Stun,
        Status::Burn,
        Status::Slow,
        Status::Shock,
        Status::Sleep,
        Status::Poison,
    ];

    /// The status named `name` in scripts, e.g. `poison`.
    pub fn named(name: &str) -> Option<Status> {
        Self::ALL.into_iter().find(|status| status.name() == name)
    }

    pub fn name(self) -> &'static str {
        match self {
            Status::Stun => "stun",
            Status::Burn => "burn",
            Status::Slow => "slow",
            Status::Shock => "shock",
            Status::Sleep => "sleep",
            Status::Poison => "poison",
        }
    }
}

/// What a monster makes of an element: nothing, or HP. The opposite element
/// does twice the damage to one immune, three times to one that absorbs.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[cfg_attr(feature = "bake", derive(databake::Bake), databake(path = defs))]
pub enum Affinity {
    Immune,
    Absorb,
}
