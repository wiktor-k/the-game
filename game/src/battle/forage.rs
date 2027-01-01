//! Forage: something that grows or lies about where the battle is, by the
//! map's list, see [`MapData::forage`](assets::MapData::forage). One called
//! by its card brings it to the bag, once a battle. A foe eats it, if one of
//! its side's hurt, or has it on it, as what it stole, till it's beaten.

use super::*;

/// Whether `gain` is something a hurt monster would eat.
fn food(gain: Gain) -> bool {
    let Gain::Item(item) = gain else { return false };
    matches!(
        ITEMS[item].effect,
        Effect::Heal(_) | Effect::HealFull | Effect::HealAll(_)
    )
}

impl Battle {
    /// Whether monster `e` has anything to look for: something to eat, one
    /// of its side hurt, or else anything, with nothing on it yet.
    pub(super) fn forages(&self, e: usize) -> bool {
        let eats = self.hurt().next().is_some() && self.forage.iter().any(|&(g, _)| food(g));
        eats || self.enemies[e].stolen.is_empty() && !self.forage.is_empty()
    }

    /// Whether a monster that found `item` eats it: one of its side's hurt.
    pub(super) fn eats(&self, item: usize) -> bool {
        food(Gain::Item(item)) && self.hurt().next().is_some()
    }

    /// What `who` finds: a monster something to eat, if there's any and one
    /// of its side's hurt.
    pub(super) fn find(&mut self, who: Fighter) -> Option<usize> {
        let hungry = matches!(who, Fighter::Enemy(_)) && self.hurt().next().is_some();
        let meal = (hungry.then(|| items::pick(self.forage, food, &mut self.rng))).flatten();
        match meal.or_else(|| items::pick(self.forage, |_| true, &mut self.rng))? {
            Gain::Item(item) => Some(item),
            _ => None,
        }
    }

    /// `who` holds up `item`, just found: in the bag, or on them, unless it's
    /// eaten next.
    pub(super) fn found(&mut self, who: Fighter, item: usize, inventory: &mut [u8]) -> Sfx {
        self.using = Some(item);
        match who {
            Fighter::Party(_) => _ = items::add(inventory, item, 1),
            Fighter::Enemy(e) if !self.eats(item) => {
                let _ = self.enemies[e].stolen.push(item as u16);
            }
            Fighter::Enemy(_) => {}
        }
        Sfx::Item
    }
}
