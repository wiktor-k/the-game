//! What the bots do at home with food: dishes, the garden and the hen, all
//! swaps the world's scripts make ([`Swap`]); and eating what makes them
//! stronger for good.

use super::*;
use crate::world::{Swap, food};

/// What a player makes of what's to be cooked and grown.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug)]
pub(super) enum Kitchen {
    Never,
    /// Cooks and sows what's in the bag.
    AtHand,
    /// Every dish once: buys and grows what's missing, and tries whatever
    /// else there is to eat.
    Keen,
}

/// What's grown since they were last home comes in; what makes anyone
/// stronger for good, the leader eats.
pub(super) fn pick(kit: &mut Kit) {
    for (_, gives) in std::mem::take(&mut kit.growing) {
        gain(kit, &gives);
    }
    kit.note();
    for i in 0..ITEM_COUNT {
        while kit.bag[i] > 0 && matches!(ITEMS[i].effect, Effect::Grow(..)) {
            kit.party[0].use_item(&mut kit.bag, i);
        }
    }
}

/// The swaps there are only once, by round `now`: the rod for something to
/// eat, a seed for carrots, a charm for a curse lifted. Each for the cheapest
/// they'd do it for.
pub(super) fn trade(kit: &mut Kit, way: &Way, now: usize) {
    let mut once: Vec<&Swap> = (way.swaps.iter())
        .filter(|swap| swap.once && swap.round <= now)
        .collect();
    once.sort_by_key(|swap| cost(&swap.takes));
    for swap in once {
        let done = (swap.who, swap.gives.clone());
        let cursed = |s: &Stats| (s.gear.iter().flatten()).any(|&i| crate::items::cursed(i.into()));
        let can = !swap.lifts || kit.party.iter().any(cursed);
        if can && !kit.swapped.contains(&done) && missing(kit, &swap.takes).is_empty() {
            kit.swapped.push(done);
            pay(kit, &swap.takes);
            if swap.lifts {
                for stats in &mut kit.party {
                    stats.lift_curse(&mut kit.bag);
                }
            }
            gain(kit, &swap.gives);
        }
    }
}

/// Cooks in round `now` as long as there's something in the bag for it,
/// what they've never had first, then the best, or as they feel like; a keen
/// cook buys what's
/// missing of `wares` for the dishes never had, then tries the rest.
pub(super) fn cook(kit: &mut Kit, way: &Way, wares: &[(u16, u16)], now: usize, player: Player) {
    let dishes = || {
        let cooked = way.swaps.iter().filter(|s| !s.once && !s.overnight);
        cooked.filter(|s| s.round <= now && food(s.gives[0].into()))
    };
    let new = |kit: &Kit, item: u16| !kit.had[usize::from(item)];
    while let Some(dish) = dishes()
        .filter(|s| missing(kit, &s.takes).is_empty())
        .max_by_key(|s| {
            let mood = kit.rng.wrapping_mul(s.gives[0].into());
            (new(kit, s.gives[0]), cost(&s.gives), mood)
        })
    {
        pay(kit, &dish.takes);
        gain(kit, &dish.gives);
        pick(kit);
    }
    if player.kitchen < Kitchen::Keen {
        return;
    }
    let mut meals: Vec<(u32, &Swap)> = dishes()
        .filter_map(|s| Some((priced(wares, &missing(kit, &s.takes))?, s)))
        .collect();
    meals.sort_by_key(|meal| meal.0);
    for (_, dish) in meals {
        // What the ones before left.
        let lacks = missing(kit, &dish.takes);
        if new(kit, dish.gives[0]) && buy(kit, wares, &lacks) {
            pay(kit, &dish.takes);
            gain(kit, &dish.gives);
            pick(kit);
        }
    }
    let mut rest: Vec<(u16, u16)> = (wares.iter().copied())
        .filter(|&(i, _)| food(i.into()) && new(kit, i))
        .collect();
    rest.sort_by_key(|&(_, price)| price);
    for (item, _) in rest {
        buy(kit, wares, &[item]);
    }
    pick(kit);
}

/// Sows every free square of the garden in round `now` and feeds the hen:
/// what there's most use for, of what's in the bag; a keen cook buys the
/// seeds, too, if the crop's wanted.
pub(super) fn sow(kit: &mut Kit, way: &Way, wares: &[(u16, u16)], now: usize, player: Player) {
    let grows = || (way.swaps.iter()).filter(|s| s.overnight && s.round <= now);
    let places: BTreeSet<(usize, usize)> = grows().map(|s| s.who).collect();
    for place in places {
        if kit.growing.iter().any(|&(who, _)| who == place) {
            continue;
        }
        let here = grows().filter(|s| s.who == place);
        let best = here
            .filter_map(|s| {
                let (lacks, use_for) =
                    (missing(kit, &s.takes), wanted_of(kit, way, now, s.gives[0]));
                let bought = player.kitchen == Kitchen::Keen && use_for > 0;
                let can = lacks.is_empty() || bought && priced(wares, &lacks).is_some();
                can.then_some((use_for, s.odds, s, lacks))
            })
            .max_by_key(|&(use_for, odds, ..)| (use_for, odds));
        let Some((.., swap, lacks)) = best else {
            continue;
        };
        if !buy(kit, wares, &lacks) {
            continue;
        }
        pay(kit, &swap.takes);
        // What it comes to, by luck: the hen's egg, golden now and then.
        let mut luck = crate::npc::roll(&mut kit.rng) % 100;
        let same = grows().filter(|s| (s.who, &s.takes) == (place, &swap.takes));
        for outcome in same {
            if luck < outcome.odds {
                kit.growing.push((place, outcome.gives.clone()));
                break;
            }
            luck -= outcome.odds;
        }
    }
}

/// How many more of `item` there's use for by round `now`: in dishes never
/// had and swaps not made, but for what's in the bag or growing.
fn wanted_of(kit: &Kit, way: &Way, now: usize, item: u16) -> usize {
    let count = |items: &[u16]| items.iter().filter(|&&i| i == item).count();
    let open = way.swaps.iter().filter(|s| s.round <= now && !s.overnight);
    let open = open.filter(|s| match s.once {
        true => !kit.swapped.contains(&(s.who, s.gives.clone())),
        false => !kit.had[usize::from(s.gives[0])],
    });
    let uses: usize = open.map(|s| count(&s.takes)).sum();
    let growing: usize = kit.growing.iter().map(|(_, gives)| count(gives)).sum();
    uses.saturating_sub(usize::from(kit.bag[usize::from(item)]) + growing)
}

/// Those of `items` that aren't in the bag.
fn missing(kit: &Kit, items: &[u16]) -> Vec<u16> {
    let mut bag = kit.bag;
    let lacks = items.iter().copied().filter(|&i| {
        let left = &mut bag[usize::from(i)];
        let none = *left == 0;
        *left = left.saturating_sub(1);
        none
    });
    lacks.collect()
}

/// What `items` are worth.
fn cost(items: &[u16]) -> u32 {
    let price = |&i: &u16| u32::from(ITEMS[usize::from(i)].price.unwrap_or(0));
    items.iter().map(price).sum()
}

/// What `items` cost of `wares`, if they're all sold.
fn priced(wares: &[(u16, u16)], items: &[u16]) -> Option<u32> {
    let price = |i: &u16| wares.iter().find(|w| w.0 == *i).map(|w| u32::from(w.1));
    items.iter().map(price).sum()
}

/// Buys `items`, if they're all sold and there's the gold for it. Whether it
/// did.
fn buy(kit: &mut Kit, wares: &[(u16, u16)], items: &[u16]) -> bool {
    match priced(wares, items) {
        Some(price) if price <= kit.gold => {
            kit.gold -= price;
            kit.spent += price;
            gain(kit, items);
            true
        }
        _ => false,
    }
}

fn pay(kit: &mut Kit, items: &[u16]) {
    for &i in items {
        kit.bag[usize::from(i)] -= 1;
    }
}

fn gain(kit: &mut Kit, items: &[u16]) {
    for &i in items {
        crate::items::add(&mut kit.bag, i.into(), 1);
    }
    kit.note();
}

/// A dish of two things and a crop in a small garden: at hand, cooked only
/// of what's there and sown of the seeds in the bag; keen, what's missing is
/// bought and grown for it.
#[test]
fn cooks_cook_and_gardens_grow() {
    let of = |wanted: fn(usize) -> bool| (0..ITEM_COUNT).filter(move |&i| wanted(i));
    let seed = of(|i| matches!(ITEMS[i].effect, Effect::Seed(..)))
        .next()
        .unwrap() as u16;
    let mut foods = of(food).map(|i| i as u16);
    let [crop, rice, dish] = [0; 3].map(|_| foods.next().unwrap());
    let swap = |takes: &[u16], gives: u16, overnight| Swap {
        round: 0,
        who: (0, usize::from(overnight)),
        takes: takes.into(),
        gives: vec![gives],
        odds: 100,
        once: false,
        overnight,
        lifts: false,
    };
    let way = Way {
        swaps: vec![swap(&[crop, rice], dish, false), swap(&[seed], crop, true)],
        ..super::nowhere()
    };
    let wares = [(seed, 1), (rice, 1)];
    let days = |kitchen, bag: &[u16], days: usize| {
        let mut kit = Kit::of(std::iter::once(Stats::new(0)).collect());
        kit.gold = 10;
        gain(&mut kit, bag);
        let player = Player {
            kitchen,
            ..Player::CASUAL
        };
        for _ in 0..days {
            pick(&mut kit);
            cook(&mut kit, &way, &wares, 0, player);
            sow(&mut kit, &way, &wares, 0, player);
        }
        kit
    };
    let had = |kit: &Kit| [crop, rice, dish].map(|i| kit.had[usize::from(i)]);
    assert_eq!(had(&days(Kitchen::AtHand, &[crop, rice], 1)), [true; 3]);
    assert_eq!(
        had(&days(Kitchen::AtHand, &[seed], 2)),
        [true, false, false]
    );
    assert_eq!(had(&days(Kitchen::Keen, &[], 1)), [false, true, false]);
    let kit = days(Kitchen::Keen, &[], 2);
    assert_eq!((had(&kit), kit.gold), ([true; 3], 8));
}
