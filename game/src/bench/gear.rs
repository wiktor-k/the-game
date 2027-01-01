//! What the bots wear, and what they do for it: scrolls in slots, the forge,
//! gear refined and sold, bad scrolls purified, cards redeemed, and curses,
//! for as long as they last.

use super::*;
use crate::items::{Bad, Curse, Passive, cursed};

/// How a player judges gear: a weapon's free slots first, or not; and by the
/// number shown only, or by all it does.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(super) struct Taste {
    pub slots_first: bool,
    pub all: bool,
}

impl Gear {
    /// Their taste on the way, or for a `boss`.
    pub(super) fn taste(self, boss: bool) -> Taste {
        Taste {
            slots_first: match self {
                Gear::Power => false,
                Gear::Slots => true,
                Gear::SlotsThenPower => !boss,
            },
            all: self != Gear::Power,
        }
    }
}

/// What wearing `item` is worth to `stats`: a weapon's free slots, if they
/// come first; then so many points, a hundred for one attack.
pub(super) fn worth(stats: &Stats, item: Option<usize>, taste: Taste) -> (u8, i32) {
    let Some(item) = item else {
        return (0, 0);
    };
    let def = &ITEMS[item];
    let Effect::Equip(slot, _, n) = def.effect else {
        return (0, 0);
    };
    let free = match slot {
        Slot::Weapon if taste.slots_first => def.slots - def.burned.len() as u8,
        _ => 0,
    };
    if !taste.all {
        return (free, i32::from(n) * 100);
    }
    let (mut with, mut without) = (*stats, *stats);
    (with.gear[slot as usize], without.gear[slot as usize]) = (Some(item as u16), None);
    let more = |of: &dyn Fn(&Stats) -> u16| i32::from(of(&with)) - i32::from(of(&without));
    let mut points = more(&|s| s.get(Stat::Attack)) * 100
        + more(&|s| s.get(Stat::Speed)) * 100
        + more(&|s| s.get(Stat::Defense)) * 50
        + more(&|s| s.get(Stat::Luck)) * 20
        + (more(&Stats::most_hp) + more(&Stats::most_mp)) * 10;
    // What a blow does besides, in a hundred of its damage.
    let attack = i32::from(with.get(Stat::Attack));
    let status = def.inflicts.map_or(0, |(_, chance)| i32::from(chance) / 4);
    let blow = i32::from(def.critical) + i32::from(def.kill) + i32::from(def.drains) / 2 + status;
    points += attack * (blow + i32::from(def.counter) / 2);
    points += i32::from(def.parry) * 40;
    for &scroll in def.burned {
        let scroll = &ITEMS[usize::from(scroll)];
        points -= match scroll.curse {
            Some(Curse::Blood(_)) => 300,
            Some(Curse::Recoil(n)) => attack * 100 / i32::from(n),
            None => 0,
        };
        if let Some(Bad::Leak(_)) = scroll.bad {
            points -= 200;
        }
        if slot == Slot::Accessory {
            points += scroll.passive.map_or(0, |passive| match passive {
                Passive::Hp(n) => i32::from(n) * 60,
                Passive::Mp(n) => i32::from(n) * 40,
                Passive::Mirror(n) => i32::from(n) * 20,
                Passive::Boost(Boost::Haste) => 500,
                Passive::Boost(_) => 300,
                Passive::Resist(_) => 200,
                Passive::Scan | Passive::Steal => 50,
            });
        }
    }
    (free, points)
}

/// Whether accessory `item` has a slot that purifies bad scrolls.
fn purifier(item: usize) -> bool {
    let def = &ITEMS[item];
    matches!(def.effect, Effect::Equip(Slot::Accessory, ..))
        && usize::from(def.slots) > def.burned.len()
        && !def.catches
        && !def.rod
}

/// Puts on the best gear in the bag, cursed too, but for who won't, the Hero
/// first; if slots come first, whoever has the most MP for the scrolls'
/// spells picks first, a weapon someone after them wears too. Fills empty
/// weapon slots with scrolls, best first, a second Scan Scroll only for
/// whoever knows Scan, to master it; Steal, for who'd use it, before all,
/// till someone can. A bad scroll is purified, by whoever
/// can make sense of it.
pub(super) fn outfit(Kit { party, bag, .. }: &mut Kit, taste: Taste) {
    let scans = |i: usize| crate::skills::taught(i).filter(|&s| SKILLS[s].kind == Kind::Scan);
    let known = (0..ITEM_COUNT).filter_map(scans).next();
    let knows = known.and_then(|s| party.iter().position(|stats| stats.learnt[s] > 0));
    let mut thief = taste.all && !thief::steals(party);
    let mut order: Vec<usize> = (0..party.len()).collect();
    if taste.slots_first {
        order.sort_by_key(|&m| std::cmp::Reverse(party[m].most_mp()));
    }
    for (k, &m) in order.iter().enumerate() {
        let weapon = |o: usize| party[o].worn(Slot::Weapon);
        let of = |o: usize| worth(&party[m], weapon(o), taste);
        let better = (order[k + 1..].iter().copied())
            .filter(|&o| weapon(o).is_some_and(|i| ITEMS[i].fits(&party[m])))
            .filter(|&o| !weapon(m).is_some_and(cursed) && !weapon(o).is_some_and(cursed))
            .max_by_key(|&o| of(o))
            .filter(|&o| taste.slots_first && of(o) > of(m));
        if let Some(o) = better {
            party[o].unequip(bag, Slot::Weapon);
        }
        let stats = &mut party[m];
        let bad = (0..ITEM_COUNT).find(|&i| bag[i] > 0 && ITEMS[i].bad.is_some());
        let to_purify = taste.all && (bad.is_some() || stats.purifying().is_some());
        let worth = |stats: &Stats, item: Option<usize>| match item {
            Some(i) if to_purify && purifier(i) => (0, i32::MAX),
            _ => worth(stats, item, taste),
        };
        for i in 0..ITEM_COUNT {
            if let Effect::Equip(slot, ..) = ITEMS[i].effect
                && bag[i] > 0
                && worth(stats, Some(i)) > worth(stats, stats.worn(slot))
            {
                stats.use_item(bag, i);
            }
        }
        if let Some(bad) = bad
            && stats.worn(Slot::Accessory).is_some_and(purifier)
            && stats.charm.is_none()
        {
            stats.purify(bag, Some(bad));
        }
        for n in 0..stats.slots() {
            if stats.scrolls[n].is_some() {
                continue;
            }
            let steal =
                |i: usize| crate::skills::taught(i).is_some_and(|s| SKILLS[s].kind == Kind::Steal);
            let best = (0..ITEM_COUNT)
                .filter(|&i| bag[i] > 0 && crate::skills::taught(i).is_some() && stats.takes(i))
                .filter(|&i| scans(i).is_none() || knows.is_none_or(|k| k == m))
                .max_by_key(|&i| (thief && steal(i), rank(i)));
            if let Some(scroll) = best {
                thief &= !steal(scroll);
                stats.socket(bag, n, Some(scroll));
            }
        }
    }
}

/// How much better than what they have on `item` is to whoever it's best
/// for, in points; nothing if to no one.
pub(super) fn gain(party: &Party, item: usize, taste: Taste) -> i32 {
    let Effect::Equip(slot, ..) = ITEMS[item].effect else {
        return 0;
    };
    let wears = |s: &&Stats| ITEMS[item].fits(s) && !s.refuses(item);
    let more = |s: &Stats| worth(s, Some(item), taste).1 - worth(s, s.worn(slot), taste).1;
    let most = party.iter().filter(wears).map(more).max();
    most.unwrap_or(0).max(0)
}

/// Has weapons forged in round `now` as long as there's one better than what
/// anyone has, with a card to spare, the best there is of it, and the gold:
/// of the one in the bag, or off whoever wears it.
pub(super) fn forge(kit: &mut Kit, way: &Way, now: usize, taste: Taste) {
    loop {
        let best = (way.forges.iter())
            .filter(|&&(round, _)| round <= now)
            .filter_map(|&(_, item)| {
                let recipe = ITEMS[usize::from(item)].forged.as_ref()?;
                let there = kit.bag[recipe.weapon] > 0 || wearer(kit, recipe.weapon).is_some();
                let can = there && kit.cards.count(recipe.card) > 1;
                let card = kit.cards.best(recipe.card).filter(|_| can)?;
                let made = crate::items::makes(item.into(), card);
                (kit.gold >= u32::from(recipe.gold)).then_some((made, recipe))
            })
            .max_by_key(|&(made, _)| gain(&kit.party, made, taste));
        let Some((made, recipe)) = best.filter(|&(made, _)| gain(&kit.party, made, taste) > 0)
        else {
            return;
        };
        if kit.bag[recipe.weapon] == 0
            && let Some(m) = wearer(kit, recipe.weapon)
        {
            kit.party[m].unequip(&mut kit.bag, Slot::Weapon);
        }
        kit.bag[recipe.weapon] -= 1;
        kit.gold -= u32::from(recipe.gold);
        kit.spent += u32::from(recipe.gold);
        let card = kit.cards.of(recipe.card)[0];
        kit.cards.remove(card.into());
        crate::items::add(&mut kit.bag, made, 1);
        kit.note();
        outfit(kit, taste);
    }
}

/// Who has weapon `item` on.
fn wearer(kit: &Kit, item: usize) -> Option<usize> {
    (kit.party.iter()).position(|s| s.worn(Slot::Weapon) == Some(item))
}

/// Refines gear nobody wants into its scrolls in round `now`, and sells the
/// rest of it, but for one of what a forge makes another of.
pub(super) fn clear_out(kit: &mut Kit, way: &Way, now: usize, taste: Taste) {
    let other = Taste {
        slots_first: !taste.slots_first,
        ..taste
    };
    for i in (0..ITEM_COUNT).filter(|&i| matches!(ITEMS[i].effect, Effect::Equip(..))) {
        let wanted = |t: Taste| kit.party.iter().any(|s| better(s, i, t));
        if kit.bag[i] == 0 || wanted(taste) || wanted(other) {
            continue;
        }
        let refined = (way.swaps.iter())
            .find(|s| s.round <= now && s.takes == [i as u16] && !s.once && !s.overnight);
        let forged = |item: &crate::items::ItemDef| {
            (item.forged.as_ref()).is_some_and(|recipe| recipe.weapon == i)
        };
        let keeps = u8::from(ITEMS.iter().any(forged));
        while kit.bag[i] > keeps {
            match (refined, ITEMS[i].sell_price()) {
                (Some(swap), _) => {
                    for &scroll in &swap.gives {
                        crate::items::add(&mut kit.bag, scroll.into(), 1);
                    }
                }
                (None, Some(price)) => kit.gold += u32::from(price),
                (None, None) => break,
            }
            kit.bag[i] -= 1;
        }
    }
    kit.note();
}

/// Whether `item` is better for `stats` than what they have on.
pub(super) fn better(stats: &Stats, item: usize, taste: Taste) -> bool {
    let Effect::Equip(slot, ..) = ITEMS[item].effect else {
        return false;
    };
    let fits = ITEMS[item].fits(stats) && !stats.refuses(item);
    fits && worth(stats, Some(item), taste) > worth(stats, stats.worn(slot), taste)
}

/// With Card★, redeems cards for what they become, as long as it's gear
/// better than anyone's, or something nobody's ever had: spare ones, or for
/// gear the last.
pub(super) fn redeem(kit: &mut Kit, taste: Taste) {
    let star = (0..SKILLS.len()).find(|&s| matches!(SKILLS[s].kind, Kind::Redeem { .. }));
    if !star.is_some_and(|s| has(kit, s)) {
        return;
    }
    for (card, def) in CARDS.iter().enumerate() {
        let becomes = def.becomes.map(usize::from);
        let new = becomes.iter().any(|&i| !kit.had[i]);
        let gear = becomes.iter().any(|&i| gain(&kit.party, i, taste) > 0);
        let least = if gear { 1 } else { 2 };
        if (new || gear) && kit.cards.count(card) >= least {
            kit.cards.take_worst(card);
            for item in becomes {
                crate::items::add(&mut kit.bag, item, 1);
            }
            kit.note();
            outfit(kit, taste);
        }
    }
}

/// The weapon for scrolls goes to whoever has the most MP, from someone
/// who wears it too, and the scroll in it; picked for its attack, it stays.
#[test]
fn scrolls_go_to_whoever_has_the_mp() {
    let slotted = |&i: &usize| {
        let weapon = matches!(ITEMS[i].effect, Effect::Equip(Slot::Weapon, ..));
        let free = usize::from(ITEMS[i].slots) > ITEMS[i].burned.len();
        weapon && free && ITEMS[i].only.is_none() && !cursed(i)
    };
    let power = Gear::Power.taste(false);
    let hero = Stats::new(0);
    let sword = (0..ITEM_COUNT)
        .filter(slotted)
        .max_by_key(|&i| worth(&hero, Some(i), power))
        .unwrap();
    let scroll = (0..ITEM_COUNT).find(|&i| rank(i) == 3).unwrap();
    for (gear, wearer) in [(Gear::Power, 0), (Gear::Slots, 1)] {
        let mut kit = Kit::of([0, 0].map(Stats::new).into_iter().collect());
        kit.party[1].max_mp += 10;
        (kit.bag[sword], kit.bag[scroll]) = (1, 1);
        kit.party[0].use_item(&mut kit.bag, sword);
        outfit(&mut kit, gear.taste(false));
        assert_eq!(kit.party[wearer].worn(Slot::Weapon), Some(sword));
        let mut held = kit.party[wearer].scrolls.iter().flatten();
        assert!(held.any(|s| usize::from(s.scroll) == scroll));
    }
}

/// Every weapon a forge makes is had made, of one worn too, with a card to
/// spare and the gold, never with the last card; what nobody wants is sold.
#[test]
fn weapons_are_forged_and_the_rest_sold() {
    let taste = Gear::SlotsThenPower.taste(true);
    let finer =
        |i: usize| (ITEMS.iter()).any(|d| d.finer.is_some_and(|(f, _)| usize::from(f) == i));
    let recipes = (0..ITEM_COUNT).filter(|&i| !finer(i));
    let recipes = recipes.filter_map(|i| Some((i, ITEMS[i].forged.as_ref()?)));
    for (made, recipe) in recipes {
        let way = Way {
            forges: vec![(0, made as u16)],
            ..super::nowhere()
        };
        let with = |cards: usize, gold: u16| {
            let mut kit = Kit::of(std::iter::once(Stats::new(0)).collect());
            kit.party[0].gear[Slot::Weapon as usize] = Some(recipe.weapon as u16);
            kit.cards = card_bench::collected(&vec![recipe.card as u16; cards], &mut 1);
            kit.gold = gold.into();
            forge(&mut kit, &way, 0, taste);
            (kit.party[0].worn(Slot::Weapon), kit.gold)
        };
        assert_eq!(with(2, recipe.gold), (Some(made), 0));
        assert_eq!(with(1, recipe.gold).0, Some(recipe.weapon), "the last card");
        assert_eq!(with(2, recipe.gold - 1).0, Some(recipe.weapon), "too dear");
    }
    // Armor worse than what's on.
    let armor = |&i: &usize| {
        let armor = matches!(ITEMS[i].effect, Effect::Equip(Slot::Armor, ..));
        armor && ITEMS[i].only.is_none() && ITEMS[i].price.is_some()
    };
    let hero = Stats::new(0);
    let mut armors: Vec<usize> = (0..ITEM_COUNT).filter(armor).collect();
    armors.sort_by_key(|&i| worth(&hero, Some(i), taste));
    let (worst, best) = (armors[0], armors[armors.len() - 1]);
    let mut kit = Kit::of(std::iter::once(hero).collect());
    (kit.bag[worst], kit.bag[best]) = (1, 1);
    outfit(&mut kit, taste);
    clear_out(&mut kit, &super::nowhere(), 0, taste);
    assert_eq!(kit.party[0].worn(Slot::Armor), Some(best));
    assert_eq!(kit.gold, ITEMS[worst].sell_price().unwrap().into());
}

/// A cursed weapon goes on whoever will have it, and stays, till whoever
/// lifts curses is paid; the charm that comes of it purifies a bad scroll.
#[test]
fn a_curse_is_borne_and_lifted() {
    let of = |wanted: &dyn Fn(usize) -> bool| (0..ITEM_COUNT).find(|&i| wanted(i)).unwrap();
    let weapon = |i: usize| matches!(ITEMS[i].effect, Effect::Equip(Slot::Weapon, ..));
    let (dark, charm) = (of(&|i| weapon(i) && cursed(i)), of(&purifier));
    let bad = of(&|i| ITEMS[i].bad.is_some());
    let taste = Gear::SlotsThenPower.taste(true);
    let mut kit = Kit::of([Stats::new(0)].into_iter().collect());
    let price = of(&crate::world::food);
    let way = Way {
        swaps: vec![crate::world::Swap {
            round: 0,
            who: (0, 0),
            takes: vec![price as u16],
            gives: vec![charm as u16],
            odds: 100,
            once: true,
            overnight: false,
            lifts: true,
        }],
        ..super::nowhere()
    };
    (kit.bag[price], kit.bag[bad]) = (2, 1);
    kitchen::trade(&mut kit, &way, 0);
    assert_eq!(kit.bag[charm], 0, "no curse to lift");
    kit.bag[dark] = 1;
    outfit(&mut kit, taste);
    assert_eq!(kit.party[0].worn(Slot::Weapon), Some(dark));
    kitchen::trade(&mut kit, &way, 0);
    assert_eq!(kit.bag[dark], 1, "still on");
    outfit(&mut kit, taste);
    let purifying = kit.party[0].purifying().map(|(scroll, _)| scroll);
    assert_eq!(purifying, Some(bad));
}
