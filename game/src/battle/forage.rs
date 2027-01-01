//! Forage: something that grows or lies about where the battle is, by the
//! map's list, see [`MapData::forage`](assets::MapData::forage). One called
//! by its card finds it for the party, once a battle: whoever needs all of
//! it has it there and then, or it's for the bag. A foe eats it, if one of
//! its side's hurt, or has it on it, as what it stole, till it's beaten.

use super::*;

/// Whether `gain` is something the hurt would eat: bait and spices hardly
/// heal, they're better kept.
fn food(gain: Gain) -> bool {
    let Gain::Item(item) = gain else { return false };
    matches!(
        ITEMS[item].effect,
        Effect::Heal(2..) | Effect::HealFull | Effect::HealAll(_)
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

    /// Who of the party has `item`, just found, there and then, so that
    /// nothing of it's wasted: the worst off of those short of as much as it
    /// gives, or of half their HP if that's all of them; or someone fallen it
    /// brings back.
    fn needs(&self, item: usize, party: &Party) -> Option<usize> {
        let effect = ITEMS[item].effect;
        let needs = |who: Fighter| {
            let Fighter::Party(m) = who else { return None };
            let stats = &party[m];
            let (hp, mp) = (stats.most_hp() - stats.hp, stats.most_mp() - stats.mp);
            let short = match effect {
                Effect::Revive(_) => stats.hp == 0,
                _ if stats.hp == 0 => false,
                Effect::Mp(n) => mp >= n,
                Effect::HealFull => hp > stats.hp,
                _ => food(Gain::Item(item)) && Some(hp) >= stats.heal_of(item),
            };
            let (left, most) = match effect {
                Effect::Mp(_) => (stats.mp, stats.most_mp()),
                _ => (stats.hp, stats.most_hp()),
            };
            short.then(|| (u32::from(left) * 1000 / u32::from(most.max(1)), m))
        };
        let (_, m) = (self.takers(item, party).into_iter())
            .filter_map(needs)
            .min()?;
        Some(m)
    }

    /// Whoever of the party needs `item`, just found, has it: the sound of
    /// it, if anyone does.
    pub(super) fn has_it(&mut self, item: usize, party: &mut Party) -> Option<Sfx> {
        let m = self.needs(item, party)?;
        // Never in the bag, nor out of it.
        let mut hand = [0; ITEM_COUNT];
        hand[item] = 1;
        Some(match ITEMS[item].for_all() {
            true => self.use_on_all(item, party, &mut hand),
            false => (self.use_on_one(item, m, party, &mut hand)).unwrap_or(Sfx::Heal),
        })
    }

    /// `who` holds up `item`, just found: in the bag, or on them, unless
    /// someone has it next.
    pub(super) fn found(
        &mut self,
        who: Fighter,
        item: usize,
        party: &Party,
        inventory: &mut [u8],
    ) -> Sfx {
        self.using = Some(item);
        match who {
            Fighter::Party(_) if self.needs(item, party).is_none() => {
                items::add(inventory, item, 1);
            }
            Fighter::Party(_) => {}
            Fighter::Enemy(e) if !self.eats(item) => {
                let _ = self.enemies[e].stolen.push(item as u16);
            }
            Fighter::Enemy(_) => {}
        }
        Sfx::Item
    }
}
