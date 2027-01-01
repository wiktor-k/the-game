//! Tests of Forage: what's found by the map's list, by either side.

use super::*;
use crate::{fixtures::leak, items::Gain};
use defs::Kind;

/// The skill.
fn forage() -> usize {
    (assets::SKILLS.iter())
        .position(|s| s.kind == Kind::Forage)
        .expect("no Forage")
}

/// A fight with the Forager where there's hardly anything but bombs, and
/// now and then an apple; the hero with lots of HP.
fn foraging() -> Game {
    foraging_for(leak([
        (Gain::Item(item_index("smoke-bomb")), 200),
        (Gain::Item(item_index("apple")), 1),
    ]))
}

/// The same where there's what's `found`.
fn foraging_for(found: &'static [(Gain, u8)]) -> Game {
    let arena = leak(assets::MapData {
        forage: found,
        ..*arena(monster("Forager"))
    });
    let mut game = Game::with_map(Map::new(arena), Point::new(46, 46));
    (game.party[0].hp, game.party[0].max_hp) = (900, 900);
    game.update(PRESS_NONE);
    gather(&mut game);
    game
}

/// Nobody hurt, it has what it finds on it, and looks for nothing more: left
/// behind once it's beaten, as what it stole.
#[test]
fn what_it_found_is_left_behind() {
    let mut game = foraging();
    let held = |game: &Game| game.battle.as_ref().is_some_and(|b| !b.on_it(0).is_empty());
    fight_until(&mut game, &DEFEND, held);
    let on_it = game.battle.as_ref().unwrap().on_it(0).to_vec();
    assert_eq!(on_it.len(), 1);
    let item = usize::from(on_it[0]);
    let (had, hp) = (game.inventory[item], game.party[0].hp);
    fight_until(&mut game, &DEFEND, |game| game.party[0].hp < hp);
    assert_eq!(game.battle.as_ref().unwrap().on_it(0), on_it);
    game.battle.as_mut().unwrap().set_enemy_hp(0, 1);
    fight_until(&mut game, &[A, A], |game| game.battle.is_none());
    assert_eq!(game.inventory[item], had + 1);
}

/// Hurt, it looks for something to eat, however little there is, and eats
/// it there and then.
#[test]
fn hurt_it_eats() {
    let mut game = foraging();
    game.battle.as_mut().unwrap().set_enemy_hp(0, 100);
    fight_until(&mut game, &DEFEND, |game| {
        game.battle.as_ref().unwrap().enemy_hp(0) > 100
    });
    assert!(game.battle.as_ref().unwrap().on_it(0).is_empty());
}

/// The hero, knowing it, forages, and it's done.
fn forages(game: &mut Game) {
    game.party[0].learnt[forage()] = 1;
    let battle = game.battle.as_mut().unwrap();
    battle.try_cast(&mut game.party, 0, forage(), battle::Fighter::Party(0));
    fight_until(game, &DEFEND, |game| {
        game.battle.as_ref().unwrap().commanding()
    });
}

/// What the party needs all of, whoever's worst off has at once; what they
/// don't is for the bag, and so is bait, good for hardly any HP.
#[test]
fn what_is_needed_is_had_at_once() {
    use crate::items::ItemDef;
    use assets::ITEMS;
    let index =
        |fits: &dyn Fn(&ItemDef) -> bool| ITEMS.iter().position(fits).expect("an item like that");
    let heals = item_index("apple");
    let revives = index(&|i| matches!(i.effect, Effect::Revive(_)));
    let all = index(&|i| i.effect == Effect::HealFull);
    let bait = index(&|i| i.effect == Effect::Heal(1));
    // What's found, the two's HP of 900, and whether it's had at once.
    for (item, hp, had) in [
        (heals, [500, 700], true),
        (heals, [900, 899], false),
        (all, [300, 900], true),
        (all, [500, 900], false),
        (revives, [500, 0], true),
        (revives, [500, 900], false),
        (bait, [500, 500], false),
    ] {
        let mut game = foraging_for(leak([(Gain::Item(item), 1)]));
        let _ = game.party.push(Stats::new(1));
        for (stats, hp) in game.party.iter_mut().zip(hp) {
            (stats.hp, stats.max_hp, stats.defense) = (hp, 900, 900);
        }
        let bag = game.inventory[item];
        forages(&mut game);
        let name = ITEMS[item].name;
        assert_eq!(game.inventory[item], bag + u8::from(!had), "{name} {hp:?}");
        let worst = usize::from(hp[1] < hp[0]);
        assert_eq!(game.party[worst].hp > hp[worst], had, "{name} {hp:?}");
    }
}

/// One of the party's brings it to the bag, once a battle; where nothing's
/// to be found, it can't be done.
#[test]
fn the_party_forages_once() {
    let mut game = foraging();
    let battle = game.battle.as_mut().unwrap();
    assert!(battle.allows(forage(), &game.party));
    game.party[0].learnt[forage()] = 1;
    (game.party[0].mp, game.party[0].max_mp) = (50, 50);
    let had: u32 = game.inventory.iter().map(|&n| u32::from(n)).sum();
    battle.try_cast(&mut game.party, 0, forage(), battle::Fighter::Party(0));
    fight_until(&mut game, &DEFEND, |game| {
        game.inventory.iter().map(|&n| u32::from(n)).sum::<u32>() == had + 1
    });
    let battle = game.battle.as_ref().unwrap();
    assert!(!battle.allows(forage(), &game.party));
    let bare = fight(monster("Forager"));
    let battle = bare.battle.as_ref().unwrap();
    assert!(!battle.allows(forage(), &bare.party));
}
