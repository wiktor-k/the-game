//! Items (defined in `items.lisp`) and the player's stats.

use core::fmt::Write;

use crate::assets::{
    BOOST_FOCUS, BOOST_GUARD, BOOST_HASTE, BOOST_POWER, BOOST_REGEN, CHARACTERS, ITEMS, Sheet,
};

pub struct ItemDef {
    pub name: &'static str,
    pub icon: &'static Sheet,
    pub effect: Effect,
    pub description: &'static str,
    /// A weapon as held when striking: four square frames, pointing down,
    /// up, left and right, with the handle in the middle.
    pub in_hand: Option<&'static Sheet>,
    /// What shops ask for it; they buy it back for half.
    pub price: Option<u16>,
    /// Hidden, for weapons: added chance in a hundred of a critical hit.
    pub critical: u8,
    /// Hidden, for gear: chance in a hundred of striking back when hit.
    pub counter: u8,
    /// For gear: another stat it changes, up or down.
    pub also: Option<(Stat, i16)>,
    /// For a dish: what it does in battle besides healing.
    pub boost: Option<Boost>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Effect {
    Heal(u16),
    /// All of one's HP.
    HealFull,
    /// So much HP to everyone in the party, see [`use_on`].
    HealAll(u16),
    /// A fallen one back on their feet with so much HP; other healing
    /// doesn't reach the fallen.
    Revive(u16),
    /// Kept for a script to take, like a key.
    Key,
    /// Gets the party away from a battle, not a boss's.
    Flee,
    /// Worn in a slot, raising a stat.
    Equip(Slot, Stat, u16),
    /// In battle, a spell at one monster.
    Spell(Spell, u16),
    /// Planted in a garden, grows so many of an item overnight.
    Seed(u16, u8),
    /// Used from the menu, turns into one of these, by how often, out of
    /// their sum (a card only with the Cards).
    Random(&'static [(Gain, u8)]),
    /// Eaten, raises max HP or a stat by so much, for good: like gear, but
    /// it stays, in battle too.
    Grow(Growth, u16),
}

/// What a dish raises for good.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Growth {
    MaxHp,
    Stat(Stat),
}

impl Growth {
    pub fn label(self) -> &'static str {
        match self {
            Growth::MaxHp => "Max HP",
            Growth::Stat(stat) => stat.label(),
        }
    }
}

/// What a cooked dish does in battle besides healing, for a few of the
/// eater's turns.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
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
    /// Its icon, after a dish's effect in the menu, and in battle.
    pub fn icon(self) -> &'static Sheet {
        match self {
            Boost::Haste => &BOOST_HASTE,
            Boost::Guard => &BOOST_GUARD,
            Boost::Power => &BOOST_POWER,
            Boost::Regen => &BOOST_REGEN,
            Boost::Focus => &BOOST_FOCUS,
        }
    }

    pub fn name(self) -> &'static str {
        match self {
            Boost::Haste => "Haste",
            Boost::Guard => "Guard",
            Boost::Power => "Power",
            Boost::Regen => "Regen",
            Boost::Focus => "Focus",
        }
    }
}

/// So much damage to one foe, whatever its defense, each with its own look
/// and sound.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Spell {
    Fire,
    Ice,
    Thunder,
    Rock,
}

impl Spell {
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
}

/// Where gear is worn, one piece each.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Slot {
    Weapon,
    Armor,
    Accessory,
}

pub const SLOTS: [Slot; 3] = [Slot::Weapon, Slot::Armor, Slot::Accessory];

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
pub enum Stat {
    Attack,
    Defense,
    Speed,
}

pub const STATS: [Stat; 3] = [Stat::Attack, Stat::Defense, Stat::Speed];

impl Stat {
    pub fn label(self) -> &'static str {
        match self {
            Stat::Attack => "ATK",
            Stat::Defense => "DEF",
            Stat::Speed => "SPD",
        }
    }
}

impl ItemDef {
    /// Whether it's for the whole party at once, not one of them: then
    /// everyone standing is pointed at before it's used.
    pub fn for_all(&self) -> bool {
        matches!(self.effect, Effect::HealAll(_) | Effect::Flee)
    }

    /// Whether it can be used from the menu: used up or worn.
    pub fn usable(&self) -> bool {
        !matches!(
            self.effect,
            Effect::Key | Effect::Flee | Effect::Spell(..) | Effect::Seed(..) | Effect::Random(_)
        )
    }

    /// What a shop pays for one.
    pub fn sell_price(&self) -> Option<u16> {
        self.price.map(|price| (price / 2).max(1))
    }

    /// What it does, e.g. "Restores 10 HP" or "Weapon ATK +4"; hidden
    /// effects stay hidden.
    pub fn write_effect(&self, w: &mut impl Write) {
        let _ = match self.effect {
            Effect::Heal(hp) => write!(w, "Restores {hp} HP"),
            Effect::HealFull => w.write_str("Restores all HP"),
            Effect::HealAll(hp) => write!(w, "Everyone +{hp} HP"),
            Effect::Revive(hp) => write!(w, "Revives, {hp} HP"),
            Effect::Key => w.write_str("Key item"),
            Effect::Flee => w.write_str("Escape battle or mine"),
            Effect::Spell(spell, n) => write!(w, "{n} {} damage", spell.name()),
            Effect::Seed(..) => w.write_str("Plant it in soil"),
            Effect::Random(_) => w.write_str("Open it and see"),
            // With another stat, no room for the slot.
            Effect::Equip(_, stat, n) if let Some((other, m)) = self.also => {
                write!(w, "{} +{n}, {} {m:+}", stat.label(), other.label())
            }
            Effect::Equip(slot, stat, n) => write!(w, "{} {} +{n}", slot.name(), stat.label()),
            Effect::Grow(growth, n) => write!(w, "{} +{n} for good", growth.label()),
        };
    }
}

/// Most of one item the player can carry.
pub const MAX_COUNT: u8 = 99;

/// Short text shown after using an item.
pub type Message = heapless::String<24>;

/// Most characters in the party, like in Chrono Trigger.
pub const MAX_PARTY: usize = 3;
pub type Party = heapless::Vec<Stats, MAX_PARTY>;

/// A character who can be in the party, from `party.lisp`.
pub struct CharacterDef {
    pub name: &'static str,
    pub sprite: &'static Sheet,
    pub poses: Poses,
    pub hp: u16,
    pub max_hp: u16,
    pub mp: u16,
    pub max_mp: u16,
    pub attack: u16,
    pub defense: u16,
    pub speed: u16,
    /// What they start with on: an item per slot.
    pub gear: [Option<u16>; SLOTS.len()],
    /// A food that heals them half as much again.
    pub favorite: Option<u16>,
}

/// A character's battle poses, 16×16 sprites.
pub struct Poses {
    /// Striking, four directions like the walking sheet.
    pub attack: &'static Sheet,
    /// Knocked out.
    pub down: &'static Sheet,
    /// Arms up after winning.
    pub cheer: &'static Sheet,
}

/// A character's stats.
#[derive(Clone, Copy)]
pub struct Stats {
    /// Index into [`CHARACTERS`].
    pub character: u16,
    pub name: &'static str,
    pub level: u8,
    pub hp: u16,
    pub max_hp: u16,
    pub mp: u16,
    pub max_mp: u16,
    pub exp: u32,
    /// EXP needed for the next level.
    pub next: u32,
    /// Without gear; see [`Stats::get`].
    pub attack: u16,
    pub defense: u16,
    pub speed: u16,
    /// What they have on: an item per slot, in the order of [`SLOTS`].
    pub gear: [Option<u16>; SLOTS.len()],
}

/// What each new level adds; defense comes every other level, speed never.
const LEVEL_HP: u16 = 6;
const LEVEL_MP: u16 = 2;
const LEVEL_ATTACK: u16 = 1;

/// EXP from `level` to the next, steeper and steeper: 20 at level 1, 260
/// at 5, 1010 at 10.
pub fn exp_for(level: u8) -> u32 {
    10 * u32::from(level).pow(2) + 10
}

impl Stats {
    /// A character as they join the party.
    pub fn new(character: u16) -> Self {
        let def = &CHARACTERS[usize::from(character)];
        Self {
            character,
            name: def.name,
            level: 1,
            hp: def.hp,
            max_hp: def.max_hp,
            mp: def.mp,
            max_mp: def.max_mp,
            exp: 0,
            next: exp_for(1),
            attack: def.attack,
            defense: def.defense,
            speed: def.speed,
            gear: def.gear,
        }
    }

    /// A stat with what the gear adds.
    pub fn get(&self, stat: Stat) -> u16 {
        let base = match stat {
            Stat::Attack => self.attack,
            Stat::Defense => self.defense,
            Stat::Speed => self.speed,
        };
        let worn = self.gear.iter().flatten();
        let gear = worn
            .map(|&item| {
                let def = &ITEMS[usize::from(item)];
                let raised = match def.effect {
                    Effect::Equip(_, raised, n) if raised == stat => n as i32,
                    _ => 0,
                };
                let also = def.also.filter(|&(s, _)| s == stat).map_or(0, |(_, n)| n);
                raised + i32::from(also)
            })
            .sum::<i32>();
        (i32::from(base) + gear).max(0) as u16
    }

    /// The item worn in `slot`.
    pub fn worn(&self, slot: Slot) -> Option<usize> {
        self.gear[slot as usize].map(usize::from)
    }

    /// Chance in a hundred that their gear strikes back when they're hit.
    pub fn counter(&self) -> u8 {
        let chances = self
            .gear
            .iter()
            .flatten()
            .map(|&i| ITEMS[usize::from(i)].counter);
        chances.fold(0, u8::saturating_add).min(100)
    }

    /// Takes off what's in `slot`, back into `inventory`. Whether there was
    /// anything.
    pub fn unequip(&mut self, inventory: &mut [u8], slot: Slot) -> bool {
        let Some(item) = self.gear[slot as usize].take() else {
            return false;
        };
        let count = &mut inventory[usize::from(item)];
        *count = count.saturating_add(1).min(MAX_COUNT);
        true
    }

    /// Adds EXP; returns how many levels were gained. Each level adds HP,
    /// MP, attack and defence, and speed every other level.
    pub fn gain_exp(&mut self, exp: u32) -> u8 {
        self.exp += exp;
        let mut levels = 0;
        while self.exp >= self.next && self.level < 99 {
            self.exp -= self.next;
            self.level += 1;
            self.next = exp_for(self.level);
            // A new level heals completely, and adds a little: gear and
            // food should matter more than levels.
            self.max_hp += LEVEL_HP;
            self.hp = self.max_hp;
            self.max_mp += LEVEL_MP;
            self.mp = self.max_mp;
            self.attack += LEVEL_ATTACK;
            // Defense every other level; speed never, as in Chrono Trigger:
            // only gear and golden tamago.
            self.defense += u16::from(!self.level.is_multiple_of(2));
            levels += 1;
        }
        levels
    }

    /// Raises max HP (and HP with it) or a stat by `n`, for good.
    fn grow(&mut self, growth: Growth, n: u16) {
        let stat = match growth {
            Growth::MaxHp => {
                self.hp = self.hp.saturating_add(n);
                &mut self.max_hp
            }
            Growth::Stat(Stat::Attack) => &mut self.attack,
            Growth::Stat(Stat::Defense) => &mut self.defense,
            Growth::Stat(Stat::Speed) => &mut self.speed,
        };
        *stat = stat.saturating_add(n);
    }

    /// Whether `item` is their favorite food.
    pub fn loves(&self, item: usize) -> bool {
        CHARACTERS[usize::from(self.character)].favorite == Some(item as u16)
    }

    /// How much HP item `item` gives them, before their max cuts it: half
    /// as much again if it's their favorite. `None` if it gives none.
    pub fn heal_of(&self, item: usize) -> Option<u16> {
        let heal = match ITEMS[item].effect {
            Effect::Heal(hp) | Effect::HealAll(hp) | Effect::Revive(hp) => hp,
            Effect::HealFull => self.max_hp,
            _ => return None,
        };
        Some(match self.loves(item) {
            true => heal.saturating_add(heal / 2),
            false => heal,
        })
    }

    /// What item `item` would do: the stat it changes, its value now and
    /// after. `None` for what's only for battles, and keys.
    pub fn effect_of(&self, item: usize) -> Option<(&'static str, u16, u16)> {
        let heal = match ITEMS[item].effect {
            Effect::Heal(_) | Effect::HealAll(_) | Effect::HealFull => self.heal_of(item)?,
            Effect::Revive(_) => {
                let after = match self.hp {
                    0 => self.heal_of(item)?.min(self.max_hp),
                    hp => hp,
                };
                return Some(("HP", self.hp, after));
            }
            Effect::Equip(slot, stat, _) => {
                let mut geared = *self;
                geared.gear[slot as usize] = Some(item as u16);
                return Some((stat.label(), self.get(stat), geared.get(stat)));
            }
            // Max HP up raises HP as much, which fits the window better.
            Effect::Grow(growth, n) => {
                let mut grown = *self;
                grown.grow(growth, n);
                let of = |s: &Stats| match growth {
                    Growth::MaxHp => s.hp,
                    Growth::Stat(stat) => s.get(stat),
                };
                let label = match growth {
                    Growth::MaxHp => "HP",
                    Growth::Stat(stat) => stat.label(),
                };
                return Some((label, of(self), of(&grown)));
            }
            Effect::Key
            | Effect::Flee
            | Effect::Spell(..)
            | Effect::Seed(..)
            | Effect::Random(_) => return None,
        };
        // The fallen need reviving first.
        let after = match self.hp {
            0 => 0,
            hp => hp.saturating_add(heal).min(self.max_hp),
        };
        Some(("HP", self.hp, after))
    }

    /// What else putting `item` in `slot` changes (`None`: taking off
    /// what's there), besides the stat the piece put on or taken off
    /// raises: each other stat now and after, with the piece it comes
    /// from, the new one for its own other stat, or else the old one.
    pub fn side_effects(
        &self,
        slot: Slot,
        item: Option<usize>,
    ) -> heapless::Vec<(usize, &'static str, u16, u16), 2> {
        let old = self.worn(slot);
        let raised = |item: usize| match ITEMS[item].effect {
            Effect::Equip(_, stat, _) => Some(stat),
            _ => None,
        };
        let main = item.or(old).and_then(raised);
        let mut changed = *self;
        changed.gear[slot as usize] = item.map(|item| item as u16);
        STATS
            .into_iter()
            .filter(|&stat| Some(stat) != main)
            .filter_map(|stat| {
                let (now, after) = (self.get(stat), changed.get(stat));
                let own = item.filter(|&i| ITEMS[i].also.is_some_and(|(s, _)| s == stat));
                (now != after).then_some((own.or(old)?, stat.label(), now, after))
            })
            .collect()
    }

    /// Uses one of item `item` from `inventory`, if it would do anything;
    /// one that heals all, only on this one: see [`use_on`].
    pub fn use_item(&mut self, inventory: &mut [u8], item: usize) -> Message {
        let mut message = Message::new();
        if inventory[item] == 0 {
            return message;
        }
        let Some((_, now, after)) = self.effect_of(item) else {
            let _ = message.push_str("Keep it for later.");
            return message;
        };
        if let Effect::Grow(growth, n) = ITEMS[item].effect {
            self.grow(growth, n);
            inventory[item] -= 1;
            let _ = write!(message, "{} +{n} for good!", growth.label());
        } else if let Effect::Equip(slot, ..) = ITEMS[item].effect {
            // What was on goes back in the bag.
            self.unequip(inventory, slot);
            self.gear[slot as usize] = Some(item as u16);
            inventory[item] -= 1;
            let _ = message.push_str("Equipped.");
        } else if after == now {
            let _ = message.push_str(match ITEMS[item].effect {
                Effect::Revive(_) => "Still standing.",
                _ if now == 0 => "Needs reviving first.",
                _ => "HP is full.",
            });
        } else {
            self.hp = after;
            inventory[item] -= 1;
            // Bait is edible, just about.
            let yuck = if item == crate::assets::BAIT {
                "Yuck! "
            } else {
                ""
            };
            let loves = if self.loves(item) { "Loves it! " } else { "" };
            let _ = write!(message, "{yuck}{loves}+{} HP", after - now);
        }
        message
    }
}

/// Uses one of item `item` from `inventory` on party member `who`, or on
/// everyone if it heals all, if it would do anything: what to say after.
pub fn use_on(party: &mut [Stats], who: usize, inventory: &mut [u8], item: usize) -> Message {
    let Effect::HealAll(_) = ITEMS[item].effect else {
        return party[who].use_item(inventory, item);
    };
    let mut message = Message::new();
    if inventory[item] == 0 {
        return message;
    }
    let mut healed = false;
    for stats in party.iter_mut() {
        if let Some((_, now, after)) = stats.effect_of(item) {
            stats.hp = after;
            healed |= after > now;
        }
    }
    if healed {
        inventory[item] -= 1;
        let _ = message.push_str("Everyone feels better.");
    } else {
        let _ = message.push_str("HP is full.");
    }
    message
}

/// Something gained, for a note: "Got Potion", "Got Slime card".
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Gain {
    /// Index into `ITEMS`.
    Item(usize),
    /// Index into `CARDS`.
    Card(usize),
    /// Cards of more than one kind at once.
    Cards,
}
