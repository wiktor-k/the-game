//! Items (defined in `items.lisp`) and the player's stats.

use core::fmt::Write;

use crate::assets::{CHARACTERS, ITEMS, Sheet};

pub struct ItemDef {
    pub name: &'static str,
    pub icon: &'static Sheet,
    pub effect: Effect,
    pub description: &'static str,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Effect {
    Heal(u16),
    HealAll,
    /// Kept for a script to take, like the dynamite.
    Key,
}

impl ItemDef {
    /// Whether it can be used from the menu or in battle.
    pub fn usable(&self) -> bool {
        self.effect != Effect::Key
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
    pub face: &'static Sheet,
    pub poses: Poses,
    pub hp: u16,
    pub max_hp: u16,
    pub mp: u16,
    pub max_mp: u16,
    pub attack: u16,
    pub defense: u16,
    pub speed: u16,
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
pub struct Stats {
    /// Index into [`CHARACTERS`].
    pub character: u16,
    pub name: &'static str,
    pub face: &'static Sheet,
    pub level: u8,
    pub hp: u16,
    pub max_hp: u16,
    pub mp: u16,
    pub max_mp: u16,
    pub exp: u32,
    /// EXP needed for the next level.
    pub next: u32,
    pub attack: u16,
    pub defense: u16,
    pub speed: u16,
}

impl Stats {
    /// A character as they join the party.
    pub fn new(character: u16) -> Self {
        let def = &CHARACTERS[usize::from(character)];
        Self {
            character,
            name: def.name,
            face: def.face,
            level: 1,
            hp: def.hp,
            max_hp: def.max_hp,
            mp: def.mp,
            max_mp: def.max_mp,
            exp: 0,
            next: 20,
            attack: def.attack,
            defense: def.defense,
            speed: def.speed,
        }
    }

    /// Adds EXP; returns how many levels were gained. Each level adds HP,
    /// MP, attack and defence, and speed every other level.
    pub fn gain_exp(&mut self, exp: u32) -> u8 {
        self.exp += exp;
        let mut levels = 0;
        while self.exp >= self.next && self.level < 99 {
            self.exp -= self.next;
            self.level += 1;
            self.next = u32::from(self.level) * 20;
            self.max_hp += 10;
            self.hp += 10;
            self.max_mp += 2;
            self.mp += 2;
            self.attack += 2;
            self.defense += 1;
            self.speed += u16::from(self.level.is_multiple_of(2));
            levels += 1;
        }
        levels
    }

    /// What item `item` would do: the stat it changes, its value now and
    /// after. `None` for items that aren't used up, like keys.
    pub fn effect_of(&self, item: usize) -> Option<(&'static str, u16, u16)> {
        let heal = match ITEMS[item].effect {
            Effect::Heal(hp) => hp,
            Effect::HealAll => self.max_hp,
            Effect::Key => return None,
        };
        Some(("HP", self.hp, self.hp.saturating_add(heal).min(self.max_hp)))
    }

    /// Uses one of item `item` from `inventory`, if it would do anything.
    pub fn use_item(&mut self, inventory: &mut [u8], item: usize) -> Message {
        let mut message = Message::new();
        if inventory[item] == 0 {
            return message;
        }
        let Some((_, now, after)) = self.effect_of(item) else {
            let _ = message.push_str("Keep it for later.");
            return message;
        };
        if after == now {
            let _ = message.push_str("HP is full.");
        } else {
            self.hp = after;
            inventory[item] -= 1;
            let _ = write!(message, "+{} HP", after - now);
        }
        message
    }
}
