//! Items (defined in `items.lisp`) and the player's stats.

use core::fmt::Write;

use crate::assets::{FACE, ITEMS, Sheet};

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
}

/// Most of one item the player can carry.
pub const MAX_COUNT: u8 = 99;

/// Short text shown after using an item.
pub type Message = heapless::String<24>;

/// Most characters in the party, like in Chrono Trigger.
pub const MAX_PARTY: usize = 3;
pub type Party = heapless::Vec<Stats, MAX_PARTY>;

/// A character's stats. Only HP does something so far; the rest is waiting
/// for combat.
pub struct Stats {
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
    pub gold: u32,
}

impl Default for Stats {
    fn default() -> Self {
        Self {
            name: "Hiro",
            face: &FACE,
            level: 1,
            // Tired from the journey, so potions have something to do.
            hp: 64,
            max_hp: 100,
            mp: 10,
            max_mp: 10,
            exp: 0,
            next: 20,
            attack: 12,
            defense: 8,
            gold: 0,
        }
    }
}

impl Stats {
    /// Uses one of item `item` from `inventory`, if it would do anything.
    pub fn use_item(&mut self, inventory: &mut [u8], item: usize) -> Message {
        let mut message = Message::new();
        if inventory[item] == 0 {
            return message;
        }
        let heal = match ITEMS[item].effect {
            Effect::Heal(hp) => hp,
            Effect::HealAll => self.max_hp,
        };
        let healed = heal.min(self.max_hp - self.hp);
        if healed == 0 {
            let _ = message.push_str("HP is full.");
        } else {
            self.hp += healed;
            inventory[item] -= 1;
            let _ = write!(message, "+{healed} HP");
        }
        message
    }
}
