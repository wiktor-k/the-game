//! Whether the bots steal: what a try should bring in against what its turn
//! costs, both in gold. Nobody bothers unless it's clearly better.

use super::*;

/// How many times its cost a try must be worth.
const CLEARLY: u32 = 2;

/// What a scroll's worth of something they can't do yet, a stat for good or
/// a first taste of new gear is to them; and of things with no price.
const NEW_SKILL: u32 = 200;
const NEW_STAT: u32 = 150;
const NEW_GEAR: u32 = 100;
const PRICELESS: u32 = 50;

/// How many of the same to eat are enough: more are only to sell.
const ENOUGH: u8 = 3;

/// Whom something stolen is for: the party, their bag, and what's ever been
/// in it.
#[derive(Clone, Copy)]
pub(super) struct Thieves<'a> {
    pub party: &'a Party,
    pub bag: &'a [u8; ITEM_COUNT],
    pub had: &'a [bool],
}

impl Thieves<'_> {
    /// What one more of `item` is worth to them.
    fn prize(self, item: usize) -> u32 {
        let def = &ITEMS[item];
        let sold = def.sell_price().map_or(0, u32::from);
        if let Effect::Equip(..) = def.effect {
            let taste = Taste {
                slots_first: false,
                all: true,
            };
            // A point of attack, a hundred here, goes for some 50 in shops.
            let better = gear::gain(self.party, item, taste) as u32 / 2;
            let new = if self.had[item] { 0 } else { NEW_GEAR };
            return better.max(sold) + new;
        }
        if let Some(skill) = crate::skills::taught(item) {
            let lack = self.party.iter().filter(|s| s.learnt[skill] == 0).count();
            let wanted = lack > usize::from(self.bag[item]);
            match SKILLS[skill].kind {
                Kind::Gain(..) if wanted => return NEW_STAT,
                Kind::Gain(..) => return PRICELESS,
                _ if lack == self.party.len() && !self.had[item] => return NEW_SKILL,
                _ => {}
            }
        }
        match def.price {
            Some(price) if self.bag[item] < ENOUGH => price.into(),
            Some(_) => sold,
            None => PRICELESS,
        }
    }

    /// What a try at stealing from `list` brings in, on the whole: the first
    /// that comes up of it, each its chance in a hundred.
    pub fn haul(self, list: &[(u16, u8)]) -> u32 {
        let (mut missed, mut worth) = (1.0, 0.0);
        for &(item, chance) in list {
            let chance = f64::from(chance) / 100.0;
            worth += missed * chance * f64::from(self.prize(item.into()));
            missed *= 1.0 - chance;
        }
        worth as u32
    }

    /// What a turn costs with `foes` up, `mp` spent on it: as much as
    /// drinks give it back for, and what heals what the monsters do in the
    /// time, a gold a HP.
    fn turn<'d>(self, foes: impl Iterator<Item = &'d MonsterDef>, mp: u32) -> u32 {
        let drinks = ITEMS
            .iter()
            .filter_map(|def| match (def.effect, def.price) {
                (Effect::Mp(n), Some(price)) => Some(u32::from(price) / u32::from(n)),
                _ => None,
            });
        let standing = || self.party.iter().filter(|s| s.hp > 0);
        let all = |of: Stat| standing().map(|s| u32::from(s.get(of))).sum::<u32>();
        let guard = all(Stat::Defense) / (2 * standing().count().max(1) as u32);
        let blows: u32 = foes
            .map(|foe| u32::from(foe.attack).saturating_sub(guard).max(1) * u32::from(foe.speed))
            .sum();
        mp * drinks.min().unwrap_or(0) + blows / all(Stat::Speed).max(1)
    }

    /// Whether a try at `list` for `mp` is clearly worth it with `foes` up.
    pub fn tempted<'d>(
        self,
        list: &[(u16, u8)],
        foes: impl Iterator<Item = &'d MonsterDef>,
        mp: u32,
    ) -> bool {
        self.haul(list) > CLEARLY * self.turn(foes, mp)
    }
}

/// Whether anyone in `party` can steal.
pub(super) fn steals(party: &Party) -> bool {
    let steal = |s: &Stats| (s.spells().iter()).any(|&(s, _)| SKILLS[s].kind == Kind::Steal);
    party.iter().any(steal)
}

/// Before a boss with something clearly worth it, `foes` being all of them:
/// if nobody can steal, but there's a scroll of it, it goes to whoever hits
/// the least, in a weapon with room for it.
pub(super) fn get_ready(kit: &mut Kit, foes: &[u16]) {
    let steal =
        |&i: &usize| crate::skills::taught(i).is_some_and(|s| SKILLS[s].kind == Kind::Steal);
    let Some(scroll) = (0..ITEM_COUNT).filter(steal).find(|&i| kit.bag[i] > 0) else {
        return;
    };
    let defs = || foes.iter().map(|&m| &MONSTERS[usize::from(m)]);
    let mp = crate::skills::taught(scroll).map_or(0, |s| u32::from(SKILLS[s].mp));
    let thieves = Thieves {
        party: &kit.party,
        bag: &kit.bag,
        had: &kit.had,
    };
    if steals(&kit.party) || !defs().any(|def| thieves.tempted(def.steals, defs(), mp)) {
        return;
    }
    let least = (0..kit.party.len()).min_by_key(|&m| kit.party[m].get(Stat::Attack));
    let Some(m) = least else {
        return;
    };
    let stats = &mut kit.party[m];
    let room = |stats: &Stats| (0..stats.slots()).rev().find(|&n| !stats.burned(n));
    if room(stats).is_none() {
        let free = |&i: &usize| {
            let weapon = matches!(ITEMS[i].effect, Effect::Equip(Slot::Weapon, ..));
            let slots = usize::from(ITEMS[i].slots) > ITEMS[i].burned.len();
            weapon && slots && kit.bag[i] > 0 && ITEMS[i].fits(stats.character)
        };
        let weapon = (0..ITEM_COUNT)
            .filter(free)
            .filter(|&i| !stats.refuses(i) && !crate::items::cursed(i));
        if let Some(weapon) = weapon.max_by_key(|&i| ITEMS[i].slots) {
            stats.use_item(&mut kit.bag, weapon);
        }
    }
    if let Some(n) = room(stats) {
        stats.socket(&mut kit.bag, n, Some(scroll));
    }
}

/// A thing nobody has yet, or clearly better, tempts; the same again, or
/// for a turn that hurts, doesn't.
#[test]
fn only_what_is_clearly_worth_it_tempts() {
    let of = |wanted: &dyn Fn(usize) -> bool| (0..ITEM_COUNT).find(|&i| wanted(i)).unwrap() as u16;
    let taught = |i: usize| crate::skills::taught(i).map(|s| SKILLS[s].kind);
    let stat = of(&|i| matches!(taught(i), Some(Kind::Gain(..))));
    let dish = of(&|i| crate::world::food(i) && ITEMS[i].price.is_some_and(|p| p > 100));
    let snack = of(&|i| crate::world::food(i) && ITEMS[i].price.is_some_and(|p| p < 10));
    let mut kit = Kit::of(std::iter::once(Stats::new(0)).collect());
    let weak = &MonsterDef {
        attack: 1,
        speed: 1,
        ..MONSTERS[0]
    };
    let strong = &MonsterDef {
        attack: 999,
        speed: 20,
        ..MONSTERS[0]
    };
    let tempts = |kit: &Kit, item: u16, chance: u8, foe: &MonsterDef| {
        let thieves = Thieves {
            party: &kit.party,
            bag: &kit.bag,
            had: &kit.had,
        };
        thieves.tempted(&[(item, chance)], std::iter::once(foe), 1)
    };
    assert!(tempts(&kit, stat, 40, weak) && tempts(&kit, dish, 40, weak));
    assert!(!tempts(&kit, snack, 90, weak), "a snack for a turn");
    assert!(!tempts(&kit, stat, 40, strong), "at what price");
    let one = tempts(&kit, dish, 20, weak);
    kit.bag[usize::from(dish)] = ENOUGH;
    let thieves = Thieves {
        party: &kit.party,
        bag: &kit.bag,
        had: &kit.had,
    };
    let more = thieves.prize(dish.into());
    assert!(one && more < u32::from(ITEMS[usize::from(dish)].price.unwrap()));
}

/// The Thief Scroll goes in a weapon before a boss who has something, not
/// before one who hasn't, nor when someone knows how already.
#[test]
fn the_scroll_is_ready_for_a_rich_boss() {
    let steal = SKILLS.iter().position(|s| s.kind == Kind::Steal).unwrap();
    let scroll = (0..ITEM_COUNT)
        .find(|&i| crate::skills::taught(i) == Some(steal))
        .unwrap();
    let slotted = |i: &usize| {
        let weapon = matches!(ITEMS[*i].effect, Effect::Equip(Slot::Weapon, ..));
        weapon && ITEMS[*i].slots > 0 && ITEMS[*i].burned.is_empty() && ITEMS[*i].only.is_none()
    };
    let weapon = (0..ITEM_COUNT).find(slotted).unwrap();
    let boss = |rich: bool| {
        let is = |m: &&MonsterDef| m.boss && m.steals.iter().any(|s| s.1 > 20) == rich;
        MONSTERS.iter().position(|m| is(&m)).unwrap() as u16
    };
    for (rich, knows) in [(true, false), (false, false), (true, true)] {
        let mut kit = Kit::of(std::iter::once(Stats::new(0)).collect());
        (kit.bag[scroll], kit.bag[weapon]) = (1, 1);
        kit.party[0].learnt[steal] = knows.into();
        get_ready(&mut kit, &[boss(rich)]);
        assert_eq!(kit.bag[scroll] == 0, rich && !knows, "{rich} {knows}");
    }
}
