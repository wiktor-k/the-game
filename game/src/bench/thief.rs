//! Whether the bots steal: what a try should bring in against what its turn
//! costs, both in gold. Nobody bothers unless it's clearly better.

use super::*;
use crate::{battle::spoils::steal_practice, stealing::GUILT};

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

/// Everyone there's something to steal from by round `now`, once each, by
/// whoever knows how: not try by try, but as many things as there are tries,
/// drawn by how likely each is to be had. What the tries cost is the same,
/// and what they learn by it.
pub(super) fn rob(kit: &mut Kit, way: &Way, now: usize) {
    let steal = SKILLS.iter().position(|s| s.kind == Kind::Steal);
    let knows = |steal: usize| kit.party.iter().position(|s| s.knows(steal));
    let Some((steal, thief)) = steal.and_then(|steal| Some((steal, knows(steal)?))) else {
        return;
    };
    for victim in way.victims.iter().filter(|victim| victim.round <= now) {
        let pockets = victim.pockets;
        if kit.robbed.contains(&pockets.who) || !can(kit, victim.takes) {
            continue;
        }
        kit.robbed.push(pockets.who);
        let mut things = pockets.things.to_vec();
        if kit.bag[assets::CARD_CASE] == 0 {
            things.retain(|(loot, _)| !matches!(loot, Loot::Card(_)));
        }
        for _ in 0..pockets.tries {
            let all: u32 = things.iter().map(|&(_, chance)| u32::from(chance)).sum();
            if all == 0 {
                break;
            }
            let mut at = crate::npc::roll(&mut kit.rng) % all;
            let drawn = things.iter().position(|&(_, chance)| {
                let here = at < u32::from(chance);
                at = at.saturating_sub(chance.into());
                here
            });
            let (loot, chance) = things.remove(drawn.expect("one of them"));
            match loot {
                Loot::Item(i) => _ = crate::items::add(&mut kit.bag, i.into(), 1),
                Loot::Card(c) => kit.cards.add(Card::new(c.into(), &mut kit.rng)),
                Loot::Gold(n) => kit.gold += u32::from(n),
            }
            kit.stolen.push((victim.name, loot));
            kit.party[thief].practise(steal, steal_practice(chance));
        }
        let guilt = GUILT * pockets.tries as i8;
        crate::skills::sway(&mut kit.party, thief, defs::LEAF, -guilt);
        kit.party[thief].master();
    }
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
            weapon && slots && kit.bag[i] > 0 && ITEMS[i].fits(stats)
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

/// Whoever knows Steal robs everyone met by then, once: as many things as
/// there are tries, those likelier to be had more often. The whole party
/// pays; nobody does with only the scroll, or before they've met.
#[test]
fn people_are_robbed_once() {
    let steal = SKILLS.iter().position(|s| s.kind == Kind::Steal).unwrap();
    let scroll = (0..ITEM_COUNT).find(|&i| crate::skills::taught(i) == Some(steal));
    let (likely, rare) = (assets::CARD_CASE as u16 + 1, assets::CARD_CASE as u16 + 2);
    let things = [likely, likely, likely, likely, rare].map(|i| {
        let chance = if i == rare { 1 } else { 90 };
        (Loot::Item(i), chance)
    });
    let pockets: &'static defs::Pockets = Box::leak(Box::new(defs::Pockets {
        who: 1,
        tries: 3,
        things: Box::leak(Box::new(things)),
    }));
    let way = Way {
        victims: vec![crate::world::Victim {
            round: 1,
            takes: Takes::default(),
            name: "Ben",
            pockets,
        }],
        ..nowhere()
    };
    let mut rares = 0;
    for seed in 1..100 {
        let mut kit = Kit::of([0, 1].map(Stats::new).into_iter().collect());
        kit.rng = seed;
        for stats in &mut kit.party {
            stats.affinity = [0; 5];
        }
        kit.bag[scroll.unwrap()] = 1;
        rob(&mut kit, &way, 1);
        kit.party[1].learnt[steal] = 1;
        rob(&mut kit, &way, 0);
        assert!(kit.stolen.is_empty(), "too early");
        rob(&mut kit, &way, 1);
        rob(&mut kit, &way, 1);
        assert_eq!((kit.stolen.len(), kit.robbed.len()), (3, 1));
        let has = |i: u16| kit.bag[usize::from(i)];
        assert_eq!(has(likely) + has(rare), 3);
        rares += u32::from(has(rare));
        let leaf = |m: usize| kit.party[m].affinity[defs::LEAF];
        assert_eq!((leaf(0), leaf(1)), (-3 * GUILT / 2, -3 * GUILT));
    }
    assert!(rares < 20, "the rare one {rares} times of 99");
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
