//! Tests of battles, played on a small map.

use super::*;
use crate::{
    actor::overlaps,
    assets::{Level, MapData},
    battle::{Fighter, MAX_ENEMIES},
    field::YDoes,
    fights::{BACK, SCATTER_AWAY, SPREAD, SPRITE},
    fixtures::BARE,
    flute::OnMap,
    items::{Slot, Stat},
    npc::NpcDef,
    tests::{item_index, said, tap},
    walking::JUMP_HEIGHT,
};

/// A plain strike, as `slash` and `claw` in `anims.lisp`: when it lands,
/// and how long it takes.
const STEP_IN: u16 = 8;
const STRIKE_TICKS: u16 = 26;

static OPEN: [u8; 64] = [0; 64];
static LEVELS: [Level; 1] = [Level {
    layers: &[],
    collision: &OPEN,
    ground: 0,
}];

/// An open 8×8 room with a monster (`MONSTERS[n]`) at tile (3, 2).
pub(crate) fn arena(monster: u16) -> &'static MapData {
    arena_under(monster, &[])
}

/// The same with up to four monsters, the first where that one is, the
/// others beside it: near enough to join the fight.
pub(crate) fn arena_of(monsters: &[u16]) -> &'static MapData {
    let first = arena(monsters[0]);
    let spots = [(56, 46), (72, 46), (56, 62), (72, 62)];
    let npcs: std::vec::Vec<NpcDef> = (monsters.iter().zip(spots))
        .map(|(&m, (x, y))| NpcDef {
            monster: Some(m),
            feet: Point::new(x, y),
            ..first.npcs[0]
        })
        .collect();
    Box::leak(Box::new(MapData {
        npcs: npcs.leak(),
        ..*first
    }))
}

/// The same, with `above` layers.
fn arena_under(monster: u16, above: &'static [&'static [u16]]) -> &'static MapData {
    arena_with(monster, above, (0, false))
}

/// The same, the monster with a reach (in tiles), maybe lying in
/// ambush; facing left.
fn arena_with(
    monster: u16,
    above: &'static [&'static [u16]],
    (reach, ambush): (u8, bool),
) -> &'static MapData {
    let npcs: &'static [NpcDef] = Box::leak(Box::new([NpcDef {
        name: "foe",
        sprite: Sprite::Character(NINJA),
        poses: None,
        chest: None,
        opened: None,
        plot: None,
        monster: Some(monster),
        feet: Point::new(56, 46),
        level: 0,
        dir: Dir::Left,
        ops: &[],
        start: None,
        talk: None,
        touch: None,
        when: None,
        unless: None,
        defeated: None,
        reach,
        ambush,
        random: false,
        push: false,
        secret: false,
        a: "TALK",
        y: "USE",
        events: &[],
        away: None,
    }]));
    Box::leak(Box::new(MapData {
        width: 8,
        height: 8,
        levels: &LEVELS,
        above,
        npcs,
        ..BARE
    }))
}

const A: Buttons = Buttons {
    a: true,
    up: false,
    down: false,
    left: false,
    right: false,
    center: false,
    b: false,
    x: false,
    y: false,
    repeat: false,
};

/// A game standing right next to the monster, the battle started.
fn fight(monster: u16) -> Game {
    let mut game = Game::with_map(Map::new(arena(monster)), Point::new(46, 46));
    game.update(Buttons::default());
    assert!(
        game.battle.is_some(),
        "touching a monster didn't start a battle"
    );
    gather(&mut game);
    game
}

/// Lets the monsters walk into view.
fn gather(game: &mut Game) {
    for _ in 0..=battle::GATHER_TICKS {
        game.update(Buttons::default());
    }
}

/// Kagemaru below 40% takes the Amulet for good, off whoever wears it
/// or from the bag, said so; beaten, he gets away in smoke without a
/// blink, the battle won: gold, AP and his Smoke Bomb, nothing stolen
/// back, and he stays gone.
#[test]
fn kagemaru_takes_the_amulet_and_gets_away() {
    let kagemaru = assets::MONSTERS.iter().position(|m| m.name == "Kagemaru");
    let mut game = fight(kagemaru.unwrap() as u16);
    let amulet = item_index("amulet");
    let hero = &mut game.party[0];
    hero.gear[Slot::Accessory as usize] = Some(amulet as u16);
    (hero.max_hp, hero.hp, hero.defense) = (9999, 9999, 999);
    let battle = game.battle.as_mut().unwrap();
    let most = battle.enemy_hp(0);
    battle.set_enemy_hp(0, most * 30 / 100);
    let said = std::cell::RefCell::new(std::string::String::new());
    let hear = |game: &Game| {
        let message = game.battle.as_ref().unwrap().message();
        if !said.borrow().ends_with(message) {
            said.borrow_mut().push_str(message);
        }
    };
    fight_until(&mut game, &DEFEND, |game| {
        hear(game);
        game.party[0].worn(Slot::Accessory).is_none()
    });
    assert_eq!(game.inventory[amulet], 0);
    fight_until(&mut game, &[], |game| {
        hear(game);
        said.borrow().contains("took the Amulet")
    });
    let mut said = said.into_inner();
    let (gold, bomb) = (game.gold, item_index("smoke-bomb"));
    game.battle.as_mut().unwrap().set_enemy_hp(0, 1);
    game.party[0].attack = 999;
    let mut smoke = false;
    for _ in 0..3000 {
        let Some(battle) = &game.battle else { break };
        if !said.ends_with(battle.message()) {
            said += battle.message();
        }
        smoke |= !battle.look(battle::Fighter::Enemy(0), &game.party).visible;
        game.update(A);
        game.update(Buttons::default());
    }
    assert!(said.contains("isn't over") && smoke, "{said}");
    assert_eq!(game.gold, gold + 500);
    assert_eq!((game.inventory[bomb], game.inventory[amulet]), (1, 0));
    assert!(game.npcs.iter().all(|n| n.monster.is_none() || n.hidden));
}

/// Kagemaru opens with a Mirror, three of his turns: a spell at him
/// comes back at whoever cast it, his ring showing it; then two turns
/// without. His zone techniques hit those beside the target too.
#[test]
fn kagemaru_mirrors_and_sweeps() {
    let kagemaru = assets::MONSTERS.iter().position(|m| m.name == "Kagemaru");
    let arena = arena(kagemaru.unwrap() as u16);
    let mut game = Game::with_map(Map::new(arena), Point::new(46, 46));
    let rin = assets::CHARACTER_IDS
        .iter()
        .position(|&c| c == "rin")
        .unwrap();
    let _ = game.party.push(Stats::new(rin as u16));
    game.update(Buttons::default());
    gather(&mut game);
    let fire = skill_index("fire");
    for stats in game.party.iter_mut() {
        (stats.max_hp, stats.hp, stats.defense, stats.mp) = (9999, 9999, 0, 99);
    }
    let seen = std::cell::Cell::new(false);
    fight_until(&mut game, &DEFEND, |game| {
        game.battle.as_ref().unwrap().message().contains("Mirror")
    });
    fight_until(&mut game, &[], |game| {
        let battle = game.battle.as_ref().unwrap();
        seen.set(seen.get() || battle.ring(0).is_some());
        battle.commanding()
    });
    for _ in 0..40 {
        seen.set(seen.get() || game.battle.as_ref().unwrap().ring(0).is_some());
        game.update(Buttons::default());
    }
    assert!(seen.get(), "no ring");
    let battle = game.battle.as_mut().unwrap();
    let (hp, theirs) = (game.party[0].hp, battle.enemy_hp(0));
    game.party[0].learnt[fire] = 1;
    battle.try_cast(&mut game.party, 0, fire, battle::Fighter::Enemy(0));
    game.party[0].learnt[fire] = 0;
    for _ in 0..120 {
        game.update(Buttons::default());
    }
    let battle = game.battle.as_ref().unwrap();
    assert_eq!(battle.enemy_hp(0), theirs, "through the Mirror");
    assert!(game.party[0].hp < hp, "not back at the caster");
    // A zone technique: two hit at once.
    let both = std::cell::Cell::new(false);
    fight_until(&mut game, &DEFEND, |game| {
        let battle = game.battle.as_ref().unwrap();
        let zone = ["Pinwheel", "Petals"]
            .iter()
            .any(|t| battle.message().contains(t));
        both.set(zone && game.party.iter().all(|s| s.hp < 9999));
        both.get()
    });
}

/// An octopus strikes with one arm after another, `(anim arms)`'s three
/// hits: the blow split between them, their numbers one over the other.
#[test]
fn an_octopus_strikes_arm_after_arm() {
    let octopus = assets::MONSTERS.iter().position(|m| m.name == "Octopus");
    let mut game = fight(octopus.unwrap() as u16);
    (game.party[0].max_hp, game.party[0].hp) = (9999, 9999);
    // Till a blow lands: its ink takes MP, not HP.
    fight_until(&mut game, &DEFEND, |game| game.party[0].hp < 9999);
    let mut left = std::vec![9999, game.party[0].hp];
    for _ in 0..24 {
        game.update(Buttons::default());
        if left.last() != Some(&game.party[0].hp) {
            left.push(game.party[0].hp);
        }
    }
    let blows: Vec<u16> = left.windows(2).map(|w| w[0] - w[1]).collect();
    assert_eq!(blows.len(), 3, "{blows:?}");
    assert!(blows[0] == blows[1] && blows[2] < blows[0] + 3, "{blows:?}");
    let battle = game.battle.as_ref().unwrap();
    let rises = battle.popup_rises();
    let line = crate::ui::CHAR.height as i32;
    assert!(rises.windows(2).all(|r| r[0] >= r[1] + line), "{rises:?}");
}

/// Now and then a slime is a gold one, worth a lot, which runs away
/// leaving nothing.
#[test]
fn a_gold_slime_now_and_then() {
    // Golden from the start, on the map, and in battle.
    let gold = assets::MONSTERS.iter().position(|m| m.name == "Gold Slime");
    let gold = gold.unwrap() as u16;
    let golden = (0..400u32)
            .filter(|seed| {
                let mut game = Game::with_map(Map::new(arena(0)), Point::new(46, 46));
                game.rng = seed.wrapping_mul(2_654_435_761) | 1;
                game.rare_monsters();
                let golden = game.npcs[0].monster == Some(gold);
                let looks = matches!(game.npcs[0].actor.sprite,
                    Sprite::Character(sheet) if core::ptr::eq(sheet, &assets::SPRITE_MONSTER_GOLDSLIME));
                assert_eq!(golden, looks, "golden, but not to look at");
                game.update(Buttons::default());
                let named = game.battle.as_ref().unwrap().enemy_name(0) == "Gold Slime";
                assert_eq!(golden, named, "golden on the map only");
                golden
            })
            .count();
    assert!((5..50).contains(&golden), "{golden} gold slimes in 400");
    // One that runs: nothing for it.
    let gold = &assets::MONSTERS[usize::from(gold)];
    let mut game = fight(0);
    let hero = &mut game.party[0];
    (hero.max_hp, hero.hp, hero.defense) = (999, 999, 999);
    let purse = game.gold;
    game.battle.as_mut().unwrap().set_def(0, gold);
    let ran = |game: &Game| {
        game.battle
            .as_ref()
            .is_some_and(|b| b.message().contains("ran away"))
    };
    fight_until(&mut game, &DEFEND, ran);
    // Nothing to tell: the battle's over without a word.
    for _ in 0..200 {
        if game.battle.is_none() {
            break;
        }
        game.update(Buttons::default());
    }
    assert!(game.battle.is_none(), "still fighting");
    assert_eq!(game.gold, purse);
}

/// A fallen monster leaves one thing at most, cards only with the
/// Cards; a boss's sure drops, its key and a scroll, come on top.
#[test]
fn one_drop_a_monster() {
    let mut game = fight(0);
    let battle = game.battle.as_mut().unwrap();
    let (mut items, mut cards) = (0, 0);
    for _ in 0..1000 {
        let (i, c) = battle.leaves(0);
        assert!(i + c <= 1, "{i} items and {c} cards");
        (items, cards) = (items + i, cards + c);
    }
    assert_eq!(cards, 0, "cards without the Cards");
    assert!((500..900).contains(&items), "{items} drops");
    battle.cards = true;
    let cards: u32 = (0..1000).map(|_| battle.leaves(0).1).sum();
    assert!((20..100).contains(&cards), "{cards} cards");
    let cyclops = assets::MONSTERS.iter().find(|m| m.name == "Cyclops");
    battle.set_def(0, cyclops.unwrap());
    for _ in 0..200 {
        assert!((2..=3).contains(&battle.leaves(0).0));
    }
}

/// Steal takes what a monster has, rarest first, each its chance (by
/// default what it may drop, never what it always does), off its list:
/// once that's empty there's nothing to steal.
#[test]
fn stealing_from_a_monster() {
    for def in assets::MONSTERS {
        assert!(def.steals.iter().all(|&(_, n)| n < 100), "{}", def.name);
        assert!(def.steals.is_sorted_by_key(|&(_, n)| n), "{}", def.name);
    }
    let mut game = fight(0);
    let battle = game.battle.as_mut().unwrap();
    let list = battle.steal_list(0).to_vec();
    assert!(!list.is_empty(), "the slime has drops");
    let (you, it) = (battle::Fighter::Party(0), battle::Fighter::Enemy(0));
    let before: u32 = game.inventory.iter().map(|&n| u32::from(n)).sum();
    for _ in 0..2000 {
        if battle.steal_list(0).is_empty() {
            break;
        }
        battle.try_steal(you, it, &mut game.party, &mut game.inventory);
    }
    let after: u32 = game.inventory.iter().map(|&n| u32::from(n)).sum();
    assert_eq!(after - before, list.len() as u32, "one of each");
    let sound = battle.try_steal(you, it, &mut game.party, &mut game.inventory);
    assert_eq!(
        (sound, battle.message()),
        (audio::Sfx::Denied, "Nothing to steal.")
    );
}

/// Steal from the Skill command: what's stolen counts towards
/// mastering it, more the rarer it is.
#[test]
fn steal_is_mastered_by_what_it_takes() {
    let mut game = fight(0);
    let (steal, scroll) = (skill_index("steal"), item_index("thief-scroll"));
    let hero = &mut game.party[0];
    hero.learnt[steal] = 1;
    (hero.mp, hero.max_mp) = (99, 99);
    hero.gear[crate::items::Slot::Weapon as usize] = Some(item_index("bo-staff") as u16);
    game.inventory[scroll] = 1;
    hero.socket(&mut game.inventory, 0, Some(scroll));
    let battle = game.battle.as_mut().unwrap();
    battle.set_enemy_hp(0, 999);
    let list = battle.steal_list(0).to_vec();
    // Skill, Steal, at the slime.
    let steal_it = [DEFEND[0], A, A, A];
    fight_until(&mut game, &steal_it, |game| {
        game.battle.as_ref().unwrap().steal_list(0).len() < list.len()
    });
    let left = game.battle.as_ref().unwrap().steal_list(0).to_vec();
    let (_, chance) = *list.iter().find(|item| !left.contains(item)).unwrap();
    let progress = game.party[0].mastering(0).map(|(_, p)| p.ap);
    assert_eq!(progress, Some(u32::from(battle::steal_practice(chance))));
    assert_eq!([5, 20, 95, 100].map(battle::steal_practice), [10, 8, 1, 1]);
}

/// A Mirror, from the Skill command, sends a monster's spells back at
/// it, for a few of its turns.
/// Scan at a foe shows it till A; mastered, the same: Scan★, beside
/// it then, is for the map.
#[test]
fn scan_sees_into_foes() {
    let scan = skill_index("scan");
    for learnt in [1, 2] {
        let mut game = Game::with_map(Map::new(arena_of(&[0, 0, 2])), Point::new(46, 46));
        game.update(Buttons::default());
        gather(&mut game);
        let hero = &mut game.party[0];
        hero.learnt[scan] = learnt;
        hero.mp = 99;
        // Scan★, mastered, is in battle too.
        let listed = battle::skill_list(&game.party, 0);
        let star = listed.iter().any(|&(s, ..)| s == skill_index("scan-star"));
        assert_eq!(star, learnt == 2);
        let battle = game.battle.as_mut().unwrap();
        battle.try_cast(&mut game.party, 0, scan, battle::Fighter::Enemy(0));
        let mut shown = std::vec::Vec::new();
        for _ in 0..10 {
            game.update(Buttons::default());
            match game.battle.as_ref().unwrap().scanning() {
                Some(e) => shown.push(e),
                None => break,
            }
            game.update(A);
            game.update(Buttons::default());
        }
        assert_eq!(shown, [0], "learnt {learnt}");
    }
}

/// The Empty Scroll in the Ink Charm: a monster's spell, or its
/// technique, hitting the wearer turns it into that one's scroll, in
/// the bag, the slot empty; the blow lands all the same.
#[test]
fn the_empty_scroll_catches_what_hits() {
    let (charm, empty) = (item_index("ink-charm"), item_index("empty-scroll"));
    let dash = assets::SKILL_IDS
        .iter()
        .position(|&s| s == "passing-cut")
        .unwrap();
    let cases = [
        (
            crate::npc::Op::Spell(crate::items::Spell::Rock, 30),
            item_index("rock-scroll"),
        ),
        (
            crate::npc::Op::Tech(dash as u16),
            (0..assets::ITEM_COUNT)
                .find(|&i| skills::taught(i) == Some(dash))
                .unwrap(),
        ),
    ];
    for (op, scroll) in cases {
        let mut game = fight(0);
        (game.inventory[charm], game.inventory[empty]) = (1, 1);
        let hero = &mut game.party[0];
        hero.use_item(&mut game.inventory, charm);
        hero.purify(&mut game.inventory, Some(empty));
        (hero.hp, hero.max_hp, hero.defense) = (999, 999, 50);
        assert!(hero.catching());
        let ops: &'static [crate::npc::Op] = Box::leak(Box::new([op, crate::npc::Op::End]));
        let caster = Box::leak(Box::new(crate::battle::MonsterDef {
            ops,
            turn: Some(0),
            dead: None,
            ..assets::MONSTERS[0]
        }));
        let fighting = game.battle.as_mut().unwrap();
        fighting.set_def(0, caster);
        fighting.set_enemy_hp(0, 999);
        let had = game.inventory[scroll];
        fight_until(&mut game, &DEFEND, |game| game.party[0].hp < 999);
        assert_eq!(game.inventory[scroll], had + 1, "{op:?}");
        assert_eq!(game.party[0].charm, None);
        assert_eq!(game.inventory[empty], 0, "used up");
    }
}

#[test]
fn a_mirror_sends_spells_back() {
    let mut game = fight(0);
    let hero = &mut game.party[0];
    hero.learnt[skill_index("mirror")] = 1;
    (hero.mp, hero.max_mp, hero.hp, hero.max_hp) = (99, 99, 999, 999);
    let caster = Box::leak(Box::new(crate::battle::MonsterDef {
        ops: &[
            crate::npc::Op::Spell(crate::items::Spell::Rock, 30),
            crate::npc::Op::End,
        ],
        turn: Some(0),
        dead: None,
        ..assets::MONSTERS[0]
    }));
    let fighting = game.battle.as_mut().unwrap();
    fighting.set_def(0, caster);
    fighting.set_enemy_hp(0, 999);
    let down = Buttons {
        down: true,
        ..PRESS_NONE
    };
    fn battle(game: &Game) -> &battle::Battle {
        game.battle.as_ref().unwrap()
    }
    fight_until(&mut game, &[down, A, A, A], |game| {
        battle(game).mirror(0) > 0
    });
    assert_eq!(battle(&game).mirror(0), 3);
    // Defending from now on.
    let defend = [down, down, A, A];
    fight_until(&mut game, &defend, |game| battle(game).enemy_hp(0) < 999);
    assert_eq!(game.party[0].hp, 999, "not reflected");
    assert_eq!(battle(&game).message(), "", "said");
    fight_until(&mut game, &defend, |game| battle(game).mirror(0) == 0);
    fight_until(&mut game, &defend, |game| game.party[0].hp < 999);
}

/// Healing cast at one of the party behind a Mirror heals the caster;
/// their own goes through.
/// A monster's Mirror turns the party's spell back: a shield rises on
/// it first, then the spell plays on the caster, who loses HP then.
#[test]
fn a_monsters_mirror_shows_the_spell_coming_back() {
    let mut game = fight(0);
    let fire = skill_index("fire");
    let hero = &mut game.party[0];
    hero.learnt[fire] = 1;
    (hero.mp, hero.hp, hero.max_hp) = (99, 999, 999);
    let battle = game.battle.as_mut().unwrap();
    battle.set_enemy_hp(0, 999);
    battle.set_enemy_mirror(0, 3);
    battle.try_cast(&mut game.party, 0, fire, battle::Fighter::Enemy(0));
    let (mut reflected, mut hit) = (None, None);
    for t in 0..300 {
        let battle = game.battle.as_ref().unwrap();
        if reflected.is_none() && battle.reflecting() {
            reflected = Some(t);
        }
        if game.party[0].hp < 999 {
            hit = Some(t);
            break;
        }
        game.update(Buttons::default());
    }
    let (Some(reflected), Some(hit)) = (reflected, hit) else {
        panic!("{reflected:?} {hit:?}");
    };
    assert!(hit - reflected >= 6 * battle::FX_FRAME, "no shield first");
    assert_eq!(game.battle.as_ref().unwrap().enemy_hp(0), 999);
}

/// A moment, for the HP healing gives to land.
fn lands(game: &mut Game) {
    for _ in 0..4 {
        game.update(Buttons::default());
    }
}

#[test]
fn a_mirror_sends_healing_back() {
    let mut game = Game::with_map(Map::new(arena(0)), Point::new(16, 46));
    let _ = game.party.push(Stats::new(1));
    let right = Buttons {
        right: true,
        ..Buttons::default()
    };
    while game.battle.is_none() {
        game.update(right);
    }
    let (mirror, care) = (skill_index("mirror"), skill_index("heal"));
    for stats in &mut game.party {
        (stats.learnt[mirror], stats.learnt[care]) = (1, 1);
        (stats.hp, stats.mp) = (1, 99);
    }
    let battle = game.battle.as_mut().unwrap();
    let party = &mut game.party;
    let them = battle::Fighter::Party(1);
    battle.try_cast(party, 0, mirror, them);
    battle.try_cast(party, 0, care, them);
    lands(&mut game);
    assert_eq!((game.party[0].hp > 1, game.party[1].hp), (true, 1));
    let battle = game.battle.as_mut().unwrap();
    battle.try_cast(&mut game.party, 1, care, them);
    lands(&mut game);
    assert!(game.party[1].hp > 1);
}

/// The party's Sap draws MP out of a monster for the caster, no more
/// than their max, the number white; Haste gives an ally the dish's
/// boost, or the caster, behind a Mirror.
#[test]
fn sap_and_haste() {
    let mut game = Game::with_map(Map::new(arena(0)), Point::new(16, 46));
    let _ = game.party.push(Stats::new(1));
    let right = Buttons {
        right: true,
        ..Buttons::default()
    };
    while game.battle.is_none() {
        game.update(right);
    }
    let (sap, haste, mirror) = (
        skill_index("sap"),
        skill_index("haste"),
        skill_index("mirror"),
    );
    for stats in &mut game.party {
        (stats.learnt[sap], stats.learnt[haste], stats.learnt[mirror]) = (1, 1, 1);
        (stats.hp, stats.max_hp, stats.defense) = (999, 999, 999);
        (stats.mp, stats.max_mp) = (50, 52);
    }
    let battle = game.battle.as_mut().unwrap();
    battle.set_enemy_hp(0, 999);
    let power = game.party[0].power(sap, None);
    assert!(power > 2, "{power}");
    battle.try_cast(&mut game.party, 0, sap, battle::Fighter::Enemy(0));
    assert_eq!(game.party[0].mp, 50, "free");
    for _ in 0..60 {
        if game.party[0].mp > 50 {
            break;
        }
        game.update(PRESS_NONE);
    }
    assert_eq!(game.party[0].mp, 52, "drawn, to the max");
    let battle = game.battle.as_mut().unwrap();
    assert!(battle.numbers()[2].contains(&power));
    assert_eq!(battle.enemy_hp(0), 999, "no damage");
    let party = &mut game.party;
    let them = battle::Fighter::Party(1);
    battle.try_cast(party, 0, haste, them);
    assert_eq!(battle.boost(1), Some(items::Boost::Haste));
    battle.try_cast(party, 1, mirror, battle::Fighter::Party(1));
    battle.try_cast(party, 0, haste, them);
    assert_eq!(battle.boost(0), Some(items::Boost::Haste), "bounced");
}

/// Scan★ with nothing ahead reveals what's hidden around: a secret
/// thing there while the leader stays near, gone once they step away;
/// a secret warp only while revealed. Its Y hint is lit only with
/// something secret around.
#[test]
fn scan_star_reveals() {
    let base = arena(0);
    let hidden: &'static [NpcDef] = Box::leak(Box::new([NpcDef {
        name: "hidden",
        sprite: Sprite::Tile(1),
        monster: None,
        feet: Point::new(72, 78),
        secret: true,
        ..base.npcs[0]
    }]));
    let data: &'static MapData = Box::leak(Box::new(MapData {
        npcs: hidden,
        ..*base
    }));
    let mut game = Game::with_map(Map::new(data), Point::new(40, 46));
    game.update(Buttons::default());
    assert!(!game.npcs[0].present(), "shown unrevealed");
    let y = Buttons {
        y: true,
        ..Buttons::default()
    };
    let scan = skill_index("scan");
    (game.party[0].learnt[scan], game.party[0].mp) = (1, 99);
    game.update(y);
    game.update(Buttons::default());
    assert!(game.menu.is_none(), "unmastered, nothing to reveal");
    game.party[0].learnt[scan] = 2;
    // Its Y hint only with something secret within reach.
    assert!(game.y_hint().is_some(), "the hint's out by a secret");
    game.npcs[0].hidden = true;
    assert!(!game.y_hint().is_some(), "the hint's lit with no secret");
    game.npcs[0].hidden = false;
    game.update(y);
    game.update(Buttons::default());
    assert!(game.menu.is_some(), "no picker");
    game.update(A);
    game.update(Buttons::default());
    for _ in 0..200 {
        if game.reveal.is_some() {
            break;
        }
        game.update(Buttons::default());
    }
    assert!(game.reveal.is_some(), "nothing revealed");
    game.update(Buttons::default());
    assert!(game.npcs[0].present(), "not revealed");
    // Its look comes in: the wave, then the grey.
    assert!((1..SCAN_RAMP).contains(&game.scan.1), "not coming in");
    for _ in 0..2 * SCAN_RAMP {
        game.update(Buttons::default());
    }
    assert_eq!(game.scan.1, 2 * SCAN_RAMP, "not all in");
    // Scan★ again, from Y, lets it go, for nothing.
    let mp = game.party[0].mp;
    game.update(y);
    game.update(Buttons::default());
    assert!(game.menu.is_some(), "no picker");
    game.update(A);
    for _ in 0..200 {
        if game.reveal.is_none() {
            break;
        }
        game.update(Buttons::default());
    }
    game.update(Buttons::default());
    assert!(
        game.reveal.is_none() && !game.npcs[0].present(),
        "still revealed"
    );
    assert_eq!(game.party[0].mp, mp, "paid for");
    assert!(
        (SCAN_RAMP..2 * SCAN_RAMP).contains(&game.scan.1),
        "not going out"
    );
    game.reveal = Some(game.player.feet());
    // Out of it, hidden again.
    let right = Buttons {
        right: true,
        ..Buttons::default()
    };
    game.reveal = Some(game.player.feet() - Point::new(REVEAL, 0));
    for _ in 0..4 {
        game.update(right);
    }
    assert!(game.reveal.is_none() && !game.npcs[0].present());
}

/// `(think …)`: said, in a thought bubble.
#[test]
fn thoughts_in_a_bubble() {
    let base = arena(0);
    let ops: &'static [crate::npc::Op] = Box::leak(Box::new([
        crate::npc::Op::Think("Hm."),
        crate::npc::Op::End,
    ]));
    let thinker: &'static [NpcDef] = Box::leak(Box::new([NpcDef {
        name: "thinker",
        monster: None,
        ops,
        talk: Some(0),
        ..base.npcs[0]
    }]));
    let data: &'static MapData = Box::leak(Box::new(MapData {
        npcs: thinker,
        ..*base
    }));
    let mut game = Game::with_map(Map::new(data), Point::new(40, 24));
    game.npcs[0].talk();
    game.update(Buttons::default());
    let dialogue = game.dialogue.as_ref().expect("nothing said");
    assert!(dialogue.thinking() && dialogue.text == "Hm.");
}

/// Leaning on a block a moment pushes it a tile, not into a wall; on a
/// plate, the plate's flag is set, and cleared once it's off.
#[test]
fn blocks_pushed_on_to_plates() {
    let base = arena(0);
    let flag = assets::HERE[0];
    let block: &'static [NpcDef] = Box::leak(Box::new([NpcDef {
        name: "block",
        sprite: Sprite::Tile(1),
        monster: None,
        feet: Point::new(40, 46),
        push: true,
        ..base.npcs[0]
    }]));
    let plate = Rectangle::new(Point::new(48, 32), Size::new(16, 16));
    let plates: &'static [(Rectangle, u16)] = Box::leak(Box::new([(plate, flag)]));
    let data: &'static MapData = Box::leak(Box::new(MapData {
        npcs: block,
        plates,
        ..*base
    }));
    let mut game = Game::with_map(Map::new(data), Point::new(20, 46));
    let at = |game: &Game| game.npcs[0].actor.feet();
    let start = at(&game);
    let press = |game: &mut Game, input: Buttons, ticks: u32| {
        for _ in 0..ticks {
            game.update(input);
        }
    };
    let right = Buttons {
        right: true,
        ..Buttons::default()
    };
    // A tap isn't a push.
    press(&mut game, right, 8);
    assert_eq!(at(&game), start, "moved on a tap");
    press(&mut game, right, 40);
    assert_eq!(at(&game), start + Point::new(16, 0));
    assert!(game.flags[usize::from(flag)], "plate not pressed");
    // On, to the wall at the far side, and no further.
    press(&mut game, right, 400);
    let end = at(&game);
    assert!(!game.flags[usize::from(flag)], "plate still pressed");
    assert!(
        !game.map.is_blocked(&game.npcs[0].actor.hitbox(), 0),
        "into the wall"
    );
    press(&mut game, right, 100);
    assert_eq!(at(&game), end);
}

/// Leaning over a gap a moment jumps it, up in the air on the way,
/// to the spot past it; a tap doesn't, nor does a wall that's no gap.
#[test]
fn gaps_jumped() {
    #[rustfmt::skip]
    static CHASM: [u8; 64] = [
        0, 0, 0, 1, 1, 0, 0, 0,
        0, 0, 0, 1, 1, 0, 0, 0,
        0, 0, 0, 1, 1, 0, 0, 0,
        0, 0, 0, 1, 1, 0, 0, 0,
        0, 0, 0, 1, 1, 0, 0, 0,
        0, 0, 0, 1, 1, 0, 0, 0,
        0, 0, 0, 1, 1, 0, 0, 0,
        0, 0, 0, 1, 1, 0, 0, 0,
    ];
    static LEVELS: [Level; 1] = [Level {
        layers: &[],
        collision: &CHASM,
        ground: 0,
    }];
    let gap = Rectangle::new(Point::new(48, 0), Size::new(32, 64));
    let gaps: &'static [Rectangle] = Box::leak(Box::new([gap]));
    let base = arena(0);
    let walled = Box::leak(Box::new(MapData {
        levels: &LEVELS,
        npcs: &[],
        ..*base
    }));
    let gapped = Box::leak(Box::new(MapData { gaps, ..*walled }));
    let right = Buttons {
        right: true,
        ..Buttons::default()
    };
    let feet = Point::new(20, 46);
    // Up to the edge, and a tap: still there.
    let mut game = Game::with_map(Map::new(gapped), feet);
    let mut edge = feet;
    while {
        game.update(right);
        game.player.feet() != core::mem::replace(&mut edge, game.player.feet())
    } {}
    assert!(edge.x < 48, "{edge:?}");
    game.update(Buttons::default());
    for _ in 0..8 {
        game.update(right);
    }
    assert_eq!(game.player.feet(), edge, "jumped on a tap");
    // Held: over, up in the air halfway.
    let mut highest = 0;
    for _ in 0..60 {
        game.update(right);
        highest = highest.max(game.airborne(&game.player).unwrap_or(0));
    }
    let landed = game.player.feet();
    assert!(landed.x > 80, "not over: {landed:?}");
    assert!(!game.map.is_blocked(&game.player.hitbox(), 0));
    assert!(highest >= JUMP_HEIGHT - 1, "{highest}");
    assert_eq!(game.airborne(&game.player), None);
    // The others jump after, landing where the leader did.
    let mut game = Game::with_map(Map::new(gapped), edge);
    let _ = game.party.push(Stats::new(1));
    game.update(Buttons::default());
    while game.jump.is_none() {
        game.update(right);
    }
    for _ in 0..60 {
        game.update(Buttons::default());
    }
    let rin = &game.followers[0];
    assert_eq!(game.airborne(rin), None, "Rin still in the air");
    assert_eq!(rin.pos, game.player.pos, "not where the leader landed");
    // No gap marked: a wall.
    let mut game = Game::with_map(Map::new(walled), feet);
    for _ in 0..100 {
        game.update(right);
    }
    assert_eq!(game.player.feet(), edge);
}

/// In a battle, shadows go where the fighters are drawn: the hero
/// steps into place over theirs, not towards it.
#[test]
fn shadows_follow_the_fighters() {
    let mut game = Game::with_map(Map::new(arena(0)), Point::new(16, 46));
    let _ = game.party.push(Stats::new(1));
    let right = Buttons {
        right: true,
        ..Buttons::default()
    };
    while game.battle.is_none() {
        game.update(right);
    }
    let mut stepped = false;
    for _ in 0..60 {
        let battle = game.battle.as_ref().unwrap();
        let actors =
            (game.followers.iter().enumerate()).map(|(m, actor)| (Fighter::Party(m + 1), actor));
        for (fighter, actor) in actors {
            let look = battle.look(fighter, &game.party);
            let (shadow, _) = game.shadow(actor, Some(fighter)).unwrap();
            let (standing, _) = game.shadow(actor, None).unwrap();
            assert_eq!(shadow, standing + look.offset);
            stepped |= look.offset != Point::zero();
        }
        game.update(Buttons::default());
    }
    assert!(stepped, "never stepped in");
}

/// The action buttons' hint: A lit facing someone to talk to, faded
/// in; facing away, faded out.
#[test]
fn hints_light_up() {
    let first = arena(0);
    let talker = NpcDef {
        monster: None,
        talk: Some(0),
        ops: &[npc::Op::End],
        ..first.npcs[0]
    };
    let npcs: &'static [NpcDef] = Box::leak(Box::new([talker]));
    let map = Box::leak(Box::new(MapData { npcs, ..*first }));
    let mut game = Game::with_map(Map::new(map), Point::new(40, 46));
    game.player.dir = Dir::Right;
    for _ in 0..HINT_FADE {
        game.update(Buttons::default());
    }
    let hints = game.hints;
    assert_eq!(
        (hints.a, hints.y, hints.fade),
        (Some("TALK"), None, HINT_FADE)
    );
    game.player.dir = Dir::Left;
    for _ in 0..HINT_FADE {
        game.update(Buttons::default());
    }
    assert_eq!((game.hints.a, game.hints.fade), (None, 0));
}

/// Y lights up only at what casting would do something at: an
/// `(on cast …)` asking for a spell only while a flag's set, as the
/// village's empty plot once something's planted in it.
#[test]
fn y_only_where_casting_does_something() {
    let first = arena(0);
    static OPS: [npc::Op; 3] = [
        npc::Op::JumpIf {
            flag: 0,
            value: false,
            target: 2,
        },
        npc::Op::AskCast {
            spells: &[],
            scrolls: &[],
            otherwise: Some(2),
        },
        npc::Op::End,
    ];
    let plot = NpcDef {
        monster: None,
        events: &[(npc::CAST_EVENT, 0)],
        ops: &OPS,
        ..first.npcs[0]
    };
    let npcs: &'static [NpcDef] = Box::leak(Box::new([plot]));
    let map = Box::leak(Box::new(MapData { npcs, ..*first }));
    let mut game = Game::with_map(Map::new(map), Point::new(40, 46));
    game.player.dir = Dir::Right;
    game.inventory[usize::from(assets::ICE_SCROLLS[0])] = 1;
    assert!(game.y_does().is_none(), "nothing growing");
    game.flags[0] = true;
    assert!(matches!(game.y_does(), Some(YDoes::Npc(0))));
    // The village's empty plot, then a seed planted in it.
    let mut game = Game::with_map(Map::new(&assets::VILLAGE), Point::new(200, 94));
    game.player.dir = Dir::Up;
    game.inventory[usize::from(assets::ICE_SCROLLS[0])] = 1;
    assert!(game.y_does().is_none(), "nothing planted");
    let planted = (assets::FLAG_NAMES.iter())
        .position(|n| {
            n.strip_prefix("plot:village:49:")
                .is_some_and(|s| s.contains("seed"))
        })
        .expect("no seed for the plot");
    game.flags[planted] = true;
    assert!(matches!(game.y_does(), Some(YDoes::Npc(_))));
}

/// A Leak Scroll worn: one turn in three or so, 1 MP drips away, the
/// number white with "MP"; never below none.
#[test]
fn leak_drips_mp() {
    let mut game = Game::with_map(Map::new(arena(0)), Point::new(16, 46));
    let band = item_index("brawl-band");
    game.inventory[band] = 1;
    game.party[0].use_item(&mut game.inventory, band);
    let hero = &mut game.party[0];
    (hero.max_hp, hero.hp, hero.defense) = (999, 999, 999);
    (hero.mp, hero.max_mp) = (30, 30);
    let right = Buttons {
        right: true,
        ..Buttons::default()
    };
    while game.battle.is_none() {
        game.update(right);
    }
    game.battle.as_mut().unwrap().set_enemy_hp(0, 999);
    let commanding = |game: &Game| game.battle.as_ref().unwrap().commanding();
    let turns = |game: &mut Game, n| {
        for _ in 0..n {
            fight_until(game, &[], commanding);
            fight_until(game, &DEFEND, |game| !commanding(game));
        }
    };
    turns(&mut game, 30);
    let lost = 30 - game.party[0].mp;
    assert!((4..=18).contains(&lost), "{lost} in 30 turns");
    game.party[0].mp = 0;
    turns(&mut game, 10);
    assert_eq!(game.party[0].mp, 0);
}

/// The Hero in battle with a monster that only casts fire at him, `gear`
/// on, HP enough for long.
fn burnt_wearing(gear: Option<&str>) -> Game {
    use crate::{items::Spell, npc::Op};
    let mut game = Game::with_map(Map::new(arena(0)), Point::new(46, 46));
    if let Some(gear) = gear {
        let worn = item_index(gear);
        game.inventory[worn] = 1;
        game.party[0].use_item(&mut game.inventory, worn);
    }
    (game.party[0].hp, game.party[0].max_hp) = (999, 999);
    game.update(Buttons::default());
    gather(&mut game);
    let fighting = game.battle.as_mut().unwrap();
    fighting.set_def(
        0,
        Box::leak(Box::new(crate::battle::MonsterDef {
            ops: &[Op::Spell(Spell::Fire, 40), Op::End],
            turn: Some(0),
            dead: None,
            ..assets::MONSTERS[0]
        })),
    );
    fighting.set_enemy_hp(0, 999);
    game
}

/// Scrolls that teach in a weapon help, burned into an accessory: Fire's
/// halves fire, no other element.
#[test]
fn a_worn_scroll_halves_its_element() {
    let lost = |gear| {
        let mut game = burnt_wearing(gear);
        fight_until(&mut game, &DEFEND, |game| game.party[0].hp < 999);
        999 - game.party[0].hp
    };
    assert_eq!(lost(None), 40);
    assert_eq!(lost(Some("ember-ring")), 20);
    assert_eq!(lost(Some("storm-ring")), 40, "that's for thunder");
}

/// The Glass Scroll worn: some of a monster's spells come back at it,
/// others don't.
#[test]
fn a_worn_glass_scroll_bounces_some_spells() {
    let mut game = burnt_wearing(Some("glass-charm"));
    let left = |game: &Game| (game.party[0].hp, game.battle.as_ref().unwrap().enemy_hp(0));
    fight_until(&mut game, &DEFEND, |game| {
        let (hero, monster) = left(game);
        hero < 999 && monster < 999
    });
    let (hero, monster) = left(&game);
    assert!(hero < monster, "one in four, but {hero} against {monster}");
}

/// The Haste Scroll worn: hasted as the battle starts, for as long as by a
/// dish.
#[test]
fn a_worn_haste_scroll_starts_hasted() {
    let boost = |game: &Game| game.battle.as_ref().unwrap().boost(0);
    assert_eq!(boost(&burnt_wearing(None)), None);
    let mut game = burnt_wearing(Some("gull-feather"));
    assert_eq!(boost(&game), Some(crate::items::Boost::Haste));
    fight_until(&mut game, &DEFEND, |game| boost(game).is_none());
}

/// The Sprout Band's Care Scroll and the Dew Ring's Sap Scroll: a tenth
/// of the most HP or MP back at each turn in battle; never more than the
/// most, nor on the map.
#[test]
fn worn_scrolls_give_back_in_battle() {
    for (gear, mp) in [("sprout-band", false), ("dew-ring", true)] {
        let mut game = Game::with_map(Map::new(arena(0)), Point::new(16, 46));
        let worn = item_index(gear);
        game.inventory[worn] = 1;
        game.party[0].use_item(&mut game.inventory, worn);
        let hero = &mut game.party[0];
        (hero.max_hp, hero.hp, hero.defense) = (500, 300, 999);
        (hero.max_mp, hero.mp) = (50, 10);
        let left = |game: &Game| match mp {
            false => game.party[0].hp,
            true => game.party[0].mp,
        };
        game.update(Buttons::default());
        assert_eq!(left(&game), if mp { 10 } else { 300 }, "{gear} on the map");
        let right = Buttons {
            right: true,
            ..Buttons::default()
        };
        while game.battle.is_none() {
            game.update(right);
        }
        game.battle.as_mut().unwrap().set_enemy_hp(0, 999);
        let commanding = |game: &Game| game.battle.as_ref().unwrap().commanding();
        fight_until(&mut game, &[], commanding);
        let before = left(&game);
        fight_until(&mut game, &DEFEND, |game| !commanding(game));
        fight_until(&mut game, &[], commanding);
        assert_eq!(left(&game) - before, if mp { 5 } else { 50 }, "{gear}");
        for _ in 0..10 {
            fight_until(&mut game, &DEFEND, |game| !commanding(game));
            fight_until(&mut game, &[], commanding);
        }
        assert_eq!(left(&game), if mp { 50 } else { 500 }, "{gear}");
    }
}

/// A golem: on its first turn it gathers its strength, its own flag
/// set, doing nothing; next, a rock spell; ice in between breaks it.
/// Struck, it says so; anything else falls to `(on attacked …)`.
fn golem() -> &'static crate::battle::MonsterDef {
    use crate::{
        items::Spell,
        npc::{Num, Op},
    };
    static OPS: [Op; 17] = [
        // (on turn
        Op::JumpIfSelf {
            flag: 0,
            value: false,
            target: 3,
        },
        Op::ClearSelf(0),
        Op::Spell(Spell::Rock, 50),
        Op::JumpIfCompare {
            left: Num::Turn,
            cmp: defs::Cmp::Eq,
            right: Num::Int(1),
            value: false,
            target: 7,
        },
        Op::SetSelf(0),
        Op::Say("Gathering..."),
        Op::Pass,
        Op::Attack,
        Op::End,
        // (on cast ice
        Op::JumpIfSelf {
            flag: 0,
            value: false,
            target: 12,
        },
        Op::ClearSelf(0),
        Op::Say("Broken!"),
        Op::End,
        // (on hit
        Op::Say("Ouch!"),
        Op::End,
        // (on attacked
        Op::Say("Attacked"),
        Op::End,
    ];
    Box::leak(Box::new(crate::battle::MonsterDef {
        ops: &OPS,
        turn: Some(0),
        casts: [None, Some(9), None, None],
        hit: Some(13),
        attacked: Some(15),
        dead: None,
        attack: 1,
        ..assets::MONSTERS[0]
    }))
}

/// A monster's own flag and turns: it charges, then the blow lands.
#[test]
fn a_monster_charges() {
    let mut game = fight(0);
    let hero = &mut game.party[0];
    (hero.hp, hero.max_hp, hero.defense) = (999, 999, 999);
    let fighting = game.battle.as_mut().unwrap();
    fighting.set_def(0, golem());
    fighting.set_enemy_hp(0, 999);
    fn battle(game: &Game) -> &battle::Battle {
        game.battle.as_ref().unwrap()
    }
    fight_until(&mut game, &DEFEND, |game| {
        battle(game).message() == "Gathering..."
    });
    assert_eq!(game.party[0].hp, 999, "it did something");
    fight_until(&mut game, &DEFEND, |game| game.party[0].hp < 999);
    assert_eq!(game.party[0].hp, 949);
}

/// Ice breaks the charge; a strike landing has its own answer, a spell
/// of an element without one the usual.
#[test]
fn a_monster_answers_what_hit_it() {
    let mut game = fight(0);
    let hero = &mut game.party[0];
    (hero.hp, hero.max_hp, hero.defense, hero.mp) = (999, 999, 999, 99);
    let (ice, fire) = (skill_index("ice"), skill_index("fire"));
    (hero.learnt[ice], hero.learnt[fire]) = (1, 1);
    let fighting = game.battle.as_mut().unwrap();
    fighting.set_def(0, golem());
    fighting.set_enemy_hp(0, 999);
    fn battle(game: &Game) -> &battle::Battle {
        game.battle.as_ref().unwrap()
    }
    let said = |game: &mut Game, inputs: &[Buttons], what: &str| {
        fight_until(game, inputs, |game| battle(game).message() == what);
    };
    let down = Buttons {
        down: true,
        ..PRESS_NONE
    };
    // Fire costs less, so it's first: Skill, Fire; Skill, down, Ice.
    let (fire_it, ice_it) = ([down, A, A, A], [down, A, down, A, A]);
    let defend = [down, down, A, A];
    said(&mut game, &defend, "Gathering...");
    said(&mut game, &ice_it, "Broken!");
    fight_until(&mut game, &defend, |game| battle(game).enemy_turns(0) >= 3);
    assert!(game.party[0].hp > 949, "the blow landed");
    said(&mut game, &[A, A], "Ouch!");
    said(&mut game, &fire_it, "Attacked");
}

/// A monster's actions aimed: at the last to attack it, and healing
/// whoever gave it something.
#[test]
fn a_monster_aims() {
    use crate::npc::{Aim, Op};
    let mut game = Game::with_map(Map::new(arena(0)), Point::new(16, 46));
    let _ = game.party.push(Stats::new(1));
    for stats in &mut game.party {
        (stats.hp, stats.max_hp, stats.defense) = (100, 999, 0);
    }
    let right = Buttons {
        right: true,
        ..Buttons::default()
    };
    while game.battle.is_none() {
        game.update(right);
    }
    static OPS: [Op; 6] = [
        Op::Aim(Aim::Last),
        Op::Attack,
        Op::End,
        Op::Aim(Aim::Giver),
        Op::HealAlly(20),
        Op::End,
    ];
    let cookie = item_index("cookie");
    let racoon = Box::leak(Box::new(crate::battle::MonsterDef {
        ops: &OPS,
        turn: Some(0),
        items: Box::leak(Box::new([(cookie as u16, 3)])),
        dead: None,
        ..assets::MONSTERS[0]
    }));
    let fighting = game.battle.as_mut().unwrap();
    fighting.set_def(0, racoon);
    fighting.set_enemy_hp(0, 999);
    // The second of the party attacks, the first defends.
    for _ in 0..3000 {
        let battle = game.battle.as_ref().unwrap();
        if battle.enemy_turns(0) >= 4 {
            break;
        }
        if battle.commanding() {
            let first = battle.turn_and_wait(0).0 == battle::Fighter::Party(0);
            for &input in if first { &DEFEND[..] } else { &[A, A][..] } {
                game.update(input);
                game.update(Buttons::default());
            }
        }
        game.update(Buttons::default());
    }
    assert_eq!(
        game.party[0].hp, 100,
        "the first, who never attacked, was hit"
    );
    assert!(game.party[1].hp < 100);
    // Given a cookie by the first, it heals them.
    let Game {
        battle,
        party,
        inventory,
        npcs,
        ..
    } = &mut game;
    inventory[cookie] = 1;
    battle
        .as_mut()
        .unwrap()
        .try_give((0, cookie, 0), party, inventory, npcs);
    for _ in 0..10 {
        game.update(Buttons::default());
    }
    assert_eq!(game.party[0].hp, 120);
}

/// A monster whose turn is only `ops`.
fn doing(ops: Vec<crate::npc::Op>) -> &'static crate::battle::MonsterDef {
    Box::leak(Box::new(crate::battle::MonsterDef {
        ops: ops.leak(),
        turn: Some(0),
        dead: None,
        ..assets::MONSTERS[0]
    }))
}

fn monster_index(name: &str) -> u16 {
    assets::MONSTERS
        .iter()
        .position(|m| m.name == name)
        .unwrap() as u16
}

/// Right next to a monster that's awake and standing still, not yet
/// fought: no sneaking up on it.
fn awake(monster: u16) -> Game {
    let base = arena(monster);
    let npcs = Box::leak(Box::new([NpcDef {
        ops: &[crate::npc::Op::Wait(60), crate::npc::Op::Jump(0)],
        start: Some(0),
        ..base.npcs[0]
    }]));
    let map = Box::leak(Box::new(MapData { npcs, ..*base }));
    Game::with_map(Map::new(map), Point::new(46, 46))
}

/// The Cyclops and its two Flams, placed as in its hall: the Cyclops
/// seeing two tiles ahead, down the room, the player some way below.
fn cyclops_hall() -> Game {
    let base = arena(monster_index("Cyclops"));
    // All gone once it's beaten, as there.
    let beaten = assets::FLAG_NAMES
        .iter()
        .position(|&f| f == "cyclops-beaten");
    let foe = |name: &str, (x, y): (i32, i32), reach: u8| NpcDef {
        monster: Some(monster_index(name)),
        feet: Point::new(x, y),
        reach,
        dir: Dir::Down,
        defeated: beaten.map(|f| f as u16),
        ..base.npcs[0]
    };
    // The Flams staying put beside it, where they'd come to in the
    // fight there.
    let still = |npc: NpcDef| NpcDef {
        ops: &[crate::npc::Op::Wait(60), crate::npc::Op::Jump(0)],
        start: Some(0),
        ..npc
    };
    let npcs = vec![
        foe("Cyclops", (184, 126), 2),
        still(foe("Flam", (184, 146), 0)),
        still(foe("Flam", (204, 146), 0)),
    ];
    // Room enough around them for the fight, the hall's size.
    let (width, height) = (23, 21);
    let open = vec![0; width * height].leak();
    let map = Box::leak(Box::new(MapData {
        npcs: npcs.leak(),
        width: width as u32,
        height: height as u32,
        levels: Box::leak(Box::new([Level {
            layers: &[],
            collision: open,
            ground: 0,
        }])),
        ..*base
    }));
    Game::with_map(Map::new(map), Point::new(184, 186))
}

/// A monster that changes into another kind keeps its share of HP.
#[test]
fn a_monster_becomes_another() {
    use crate::npc::Op;
    let mut game = fight(0);
    let bat = monster_index("Bat");
    let changer = doing(vec![
        Op::Become {
            monster: bat,
            full: false,
        },
        Op::End,
    ]);
    let fighting = game.battle.as_mut().unwrap();
    fighting.set_def(0, changer);
    fighting.set_enemy_hp(0, 15);
    fight_until(&mut game, &DEFEND, |game| {
        game.battle.as_ref().unwrap().enemy_name(0) == "Bat"
    });
    // Half a slime's 30, half a bat's 22.
    assert_eq!(game.battle.as_ref().unwrap().enemy_hp(0), 11);
}

/// A monster summons others beside it, NPCs while the battle lasts, as
/// many as there's room for.
#[test]
fn a_monster_summons() {
    use crate::npc::Op;
    let mut game = fight(0);
    let before = game.npcs.len();
    let summoner = doing(vec![Op::Summon(monster_index("Bat")), Op::End]);
    game.battle.as_mut().unwrap().set_def(0, summoner);
    let count = |game: &Game| game.battle.as_ref().unwrap().enemy_count();
    let start = count(&game);
    fight_until(&mut game, &DEFEND, |game| count(game) == start + 1);
    assert_eq!(game.npcs.len(), before + 1);
    assert_eq!(game.battle.as_ref().unwrap().enemy_name(start), "Bat");
    fight_until(&mut game, &DEFEND, |game| count(game) == MAX_ENEMIES);
    for _ in 0..600 {
        game.update(Buttons::default());
    }
    assert_eq!(count(&game), MAX_ENEMIES);
    // Won, they're gone from the map.
    for e in 0..MAX_ENEMIES {
        game.battle.as_mut().unwrap().set_enemy_hp(e, 1);
    }
    for _ in 0..5000 {
        if game.battle.is_none() {
            break;
        }
        game.update(A);
        game.update(Buttons::default());
    }
    assert!(game.battle.is_none());
    assert_eq!(game.npcs.len(), before);
}

/// A monster splits: another of its kind beside it, each with half its
/// HP.
#[test]
fn a_monster_splits() {
    use crate::npc::Op;
    let mut game = fight(0);
    let splitter = doing(vec![Op::Split { full: false }, Op::End]);
    let fighting = game.battle.as_mut().unwrap();
    fighting.set_def(0, splitter);
    fighting.set_enemy_hp(0, 15);
    let start = fighting.enemy_count();
    fight_until(&mut game, &DEFEND, |game| {
        game.battle.as_ref().unwrap().enemy_count() == start + 1
    });
    let battle = game.battle.as_ref().unwrap();
    assert_eq!((battle.enemy_hp(0), battle.enemy_hp(start)), (8, 7));
    assert_eq!(battle.enemy_name(start), battle.enemy_name(0));
}

/// A monster eats, as the party would: shown while it heals.
#[test]
fn a_monster_uses_food() {
    use crate::npc::Op;
    let mut game = fight(0);
    let cookie = item_index("cookie");
    let eater = doing(vec![Op::UseOwn(cookie as u16), Op::End]);
    let fighting = game.battle.as_mut().unwrap();
    fighting.set_def(0, eater);
    fighting.set_enemy_hp(0, 5);
    fight_until(&mut game, &DEFEND, |game| {
        game.battle.as_ref().unwrap().using() == Some(cookie)
    });
    lands(&mut game);
    assert_eq!(game.battle.as_ref().unwrap().enemy_hp(0), 25);
    // Once whole, it does what comes next: it attacks, as with nothing.
    let hp = game.party[0].hp;
    fight_until(&mut game, &DEFEND, |game| game.party[0].hp < hp);
}

/// A Bane Scroll worn: an eighth of a blow, rounded up, comes back,
/// never the last HP.
#[test]
fn recoil_bites_back() {
    let mut game = fight(0);
    let blade = item_index("thorn-blade");
    game.inventory[blade] = 1;
    game.party[0].use_item(&mut game.inventory, blade);
    game.party[0].hp = 999;
    // A bat: it doesn't split, nor answer.
    let bat = &assets::MONSTERS[usize::from(monster_index("Bat"))];
    game.battle.as_mut().unwrap().set_def(0, bat);
    game.battle.as_mut().unwrap().set_enemy_hp(0, 999);
    fight_until(&mut game, &[A, A], |game| {
        game.battle.as_ref().unwrap().enemy_hp(0) < 999
    });
    let dealt = 999 - game.battle.as_ref().unwrap().enemy_hp(0);
    assert_eq!(game.party[0].hp, 999 - dealt.div_ceil(8));
}

/// A Blood Scroll worn: a technique takes twice its MP in HP, shown,
/// and no MP.
#[test]
fn blood_for_techniques() {
    let mut game = fight(0);
    let fang = item_index("night-fang");
    game.inventory[fang] = 1;
    let hero = &mut game.party[0];
    hero.use_item(&mut game.inventory, fang);
    let cut = skill_index("quick-draw");
    hero.learnt[cut] = 1;
    (hero.hp, hero.max_hp, hero.mp) = (500, 500, 20);
    let Game { battle, party, .. } = &mut game;
    battle
        .as_mut()
        .unwrap()
        .try_cast(party, 0, cut, battle::Fighter::Enemy(0));
    let mp = assets::SKILLS[cut].mp;
    assert_eq!((game.party[0].hp, game.party[0].mp), (500 - 2 * mp, 20));
}

/// `(lift-curse)` takes off what's cursed, into the bag; `(cursed)`
/// says whether anything is.
#[test]
fn lifting_a_curse() {
    use npc::Op;
    static OPS: [Op; 3] = [
        Op::JumpIfCursed {
            value: false,
            target: 2,
        },
        Op::LiftCurse,
        Op::End,
    ];
    let mut game = crate::npc_tests::starting(&OPS);
    let fang = item_index("night-fang");
    game.inventory[fang] = 1;
    game.party[0].use_item(&mut game.inventory, fang);
    game.npcs[0].restart();
    game.update(Buttons::default());
    assert_eq!(
        (game.party[0].worn(Slot::Weapon), game.inventory[fang]),
        (None, 1)
    );
}

/// Presses `inputs` in turn, a tick apart.
fn press_all(game: &mut Game, inputs: &[Buttons]) {
    for &input in inputs {
        game.update(input);
        game.update(Buttons::default());
    }
}

const DOWN: Buttons = Buttons {
    down: true,
    ..PRESS_NONE
};
const B: Buttons = Buttons {
    b: true,
    ..PRESS_NONE
};

/// A battle with the slime where the hero knows Card, `learnt` so far,
/// and has the Cards, waiting for the hero's command.
fn card_fight(learnt: u8) -> Game {
    let mut game = fight(0);
    let hero = &mut game.party[0];
    (hero.learnt[skill_index("card")], hero.mp) = (learnt, 20);
    let battle = game.battle.as_mut().unwrap();
    battle.cards = true;
    fight_until(&mut game, &[], |game| {
        game.battle.as_ref().unwrap().commanding()
    });
    game
}

/// The next thing the battle says.
fn battle_says(game: &mut Game) -> String {
    for _ in 0..200 {
        let message = game.battle.as_ref().unwrap().message();
        if !message.is_empty() {
            return message.to_string();
        }
        game.update(Buttons::default());
    }
    panic!("nothing said");
}

fn slime_card() -> usize {
    assets::CARD_IDS
        .iter()
        .position(|&c| c == "slime-card")
        .unwrap()
}

/// Card turns a monster into its card: "Got Slime card!" there and
/// then, beaten and off the map but leaving no gold.
#[test]
fn card_takes_a_monster() {
    let mut game = card_fight(1);
    let gold = game.gold;
    game.cards.set(slime_card(), 0);
    game.battle.as_mut().unwrap().set_capture_chance(100);
    press_all(&mut game, &[DOWN, A, A, A]);
    assert_eq!(game.party[0].mp, 20 - 4);
    assert_eq!(battle_says(&mut game), "Got Slime card!");
    for _ in 0..3000 {
        if game.battle.is_none() {
            break;
        }
        press_all(&mut game, &[A]);
    }
    assert!(game.battle.is_none());
    assert_eq!(game.cards.count(slime_card()), 1);
    assert_eq!(game.gold, gold);
    assert!(game.npcs.iter().any(|npc| npc.beaten));
}

/// A miss: "It slips free!", and the turn's gone. Without the Cards,
/// Card can't be chosen; at a boss, "No card for it.", still aiming.
#[test]
fn card_misses_or_cant() {
    let mut game = card_fight(1);
    game.battle.as_mut().unwrap().set_capture_chance(0);
    press_all(&mut game, &[DOWN, A, A, A]);
    assert_eq!(battle_says(&mut game), "It slips free!");
    let battle = game.battle.as_ref().unwrap();
    assert!(!battle.commanding() && battle.enemy_hp(0) > 0);

    let mut game = card_fight(1);
    game.battle.as_mut().unwrap().cards = false;
    press_all(&mut game, &[DOWN, A, A]);
    assert!(game.battle.as_ref().unwrap().choosing_skill());
    assert_eq!(game.party[0].mp, 20);

    let mut game = card_fight(1);
    let cyclops = assets::MONSTERS.iter().find(|m| m.boss).unwrap();
    game.battle.as_mut().unwrap().set_def(0, cyclops);
    press_all(&mut game, &[DOWN, A, A, A]);
    let battle = game.battle.as_ref().unwrap();
    assert_eq!(battle.message(), "No card for it.");
    assert_eq!(battle.aimed_now(&game.party), 1);
    assert_eq!(game.party[0].mp, 20);
}

/// Card★ in battle: a card for its two items, for 1 MP, and the turn's
/// gone; B goes back to the skills.
#[test]
fn card_star_in_battle() {
    let mut game = card_fight(2);
    let star = skill_index("card-star");
    let row = battle::skill_list(&game.party, 0)
        .iter()
        .position(|&(s, ..)| s == star)
        .unwrap();
    let slime = slime_card();
    let (onigiri, apple) = (item_index("onigiri"), item_index("apple"));
    game.cards.set(slime, 1);
    game.inventory[onigiri] = 0;
    let apples = game.inventory[apple];
    let to_star: Vec<Buttons> = [DOWN, A].into_iter().chain([DOWN].repeat(row)).collect();
    press_all(&mut game, &to_star);
    press_all(&mut game, &[A, B]);
    assert!(game.battle.as_ref().unwrap().choosing_skill());
    // On the slime's card, next to the mouse's: asked, Yes.
    let right = Buttons {
        right: true,
        ..PRESS_NONE
    };
    press_all(&mut game, &[A, right, A, A]);
    assert_eq!(game.cards.count(slime), 0);
    assert_eq!(
        (game.inventory[onigiri], game.inventory[apple]),
        (1, apples + 1)
    );
    assert_eq!(game.party[0].mp, 19);
    let battle = game.battle.as_ref().unwrap();
    assert_eq!(battle.message(), "Got Onigiri and Apple.");
    assert!(!battle.commanding() && !battle.choosing_skill());
}

/// Card★ from the menu: the cards over it, a card for its items and
/// 1 MP each time; B back to the menu.
#[test]
fn card_star_from_the_menu() {
    let mut game = crate::fixtures::room();
    game.party[0].learnt[skill_index("card")] = 2;
    game.party[0].mp = 5;
    let star = skill_index("card-star");
    let slime = slime_card();
    game.cards.set(slime, 2);
    game.menu = Some(Menu::new(None));
    game.redeem = Some((0, star, case::Redeeming::default()));
    game.redeem.as_mut().unwrap().2.grid.cursor = slime;
    press_all(&mut game, &[A, A, A, A]);
    assert_eq!((game.cards.count(slime), game.party[0].mp), (0, 3));
    press_all(&mut game, &[B]);
    assert!(game.redeem.is_none() && game.menu.is_some());
}

/// A monster that steals takes something from the bag, never a key
/// item; beaten, it gives it back.
#[test]
fn a_monster_steals_and_gives_back() {
    let mut game = fight(0);
    game.inventory = [0; assets::ITEM_COUNT];
    let (apple, key) = (item_index("apple"), item_index("small-key"));
    (game.inventory[apple], game.inventory[key]) = (1, 1);
    let thief = Box::leak(Box::new(crate::battle::MonsterDef {
        ops: &[crate::npc::Op::Steal, crate::npc::Op::End],
        turn: Some(0),
        dead: None,
        ..assets::MONSTERS[0]
    }));
    game.battle.as_mut().unwrap().set_def(0, thief);
    fight_until(&mut game, &DEFEND, |game| game.inventory[apple] == 0);
    assert_eq!(game.inventory[key], 1);
    game.party[0].attack = 999;
    for _ in 0..3000 {
        if game.battle.is_none() {
            break;
        }
        game.update(A);
        game.update(Buttons::default());
    }
    assert_eq!(game.inventory[apple], 1, "not given back");
}

/// A weapon may kill outright: "Death" over the monster, not a number,
/// and no overkill; never a boss.
#[test]
fn weapons_may_kill_outright() {
    let mut game = fight(0);
    let battle = game.battle.as_mut().unwrap();
    battle.set_kill_chance(100);
    battle.set_enemy_hp(0, 999);
    let attack = [A, A];
    fight_until(&mut game, &attack, |game| {
        game.battle.as_ref().is_none_or(|b| b.enemy_hp(0) < 999)
    });
    let battle = game.battle.as_ref().unwrap();
    assert_eq!(battle.enemy_hp(0), 0);
    assert_eq!(battle.popup_texts(), ["Death"]);
    assert!(!battle.overkilled(0));
    // A boss takes a normal hit.
    let mut game = fight(0);
    let cyclops = assets::MONSTERS.iter().find(|m| m.boss).unwrap();
    let battle = game.battle.as_mut().unwrap();
    battle.set_def(0, cyclops);
    battle.set_kill_chance(100);
    battle.set_enemy_hp(0, 999);
    fight_until(&mut game, &attack, |game| {
        game.battle.as_ref().unwrap().enemy_hp(0) < 999
    });
    assert!(game.battle.as_ref().unwrap().enemy_hp(0) > 0);
}

/// A big enough blow that fells a monster is an overkill, as in Final
/// Fantasy X: its AP count more, and its drop has two goes, so as if
/// the rarer of two were left; a card it leaves comes a level up.
#[test]
fn overkills() {
    let mut game = fight(0);
    let hero = &mut game.party[0];
    hero.gear[Slot::Weapon as usize] = Some(item_index("bo-staff") as u16);
    let scroll = item_index("fury-scroll");
    let mut bag = [0; assets::ITEM_COUNT];
    bag[scroll] = 1;
    hero.socket(&mut bag, 0, Some(scroll));
    hero.attack = 999;
    let mut said = std::string::String::new();
    for _ in 0..2000 {
        let Some(battle) = &game.battle else {
            break;
        };
        said += &battle.result().unwrap_or_default();
        game.update(A);
        game.update(Buttons::default());
    }
    let ap = u32::from(assets::MONSTERS[0].ap) * battle::OVERKILL_BONUS / 100;
    assert!(said.contains(&format!("{ap} AP")), "{said}");
    // Most of the time something, rather than two times in three.
    let mut game = fight(0);
    let battle = game.battle.as_mut().unwrap();
    battle.set_overkilled(0);
    let items: u32 = (0..1000).map(|_| battle.leaves(0).0).sum();
    assert!((850..950).contains(&items), "{items} drops");
    // A card it leaves comes a level up.
    battle.cards = true;
    while battle.leaves(0).1 == 0 {}
    let (mut bag, mut cards) = ([0; assets::ITEM_COUNT], cards::Collection::default());
    battle.take_drops(&mut bag, &mut cards);
    assert_eq!(
        cards
            .0
            .iter()
            .map(|c| c.level())
            .collect::<std::vec::Vec<_>>(),
        [1]
    );
}

/// In a locked scene, what's said stays up however far the player is
/// taken from the one saying it.
#[test]
fn a_locked_scene_is_heard_from_afar() {
    let base = arena(0);
    let npcs: &'static [NpcDef] = Box::leak(Box::new([NpcDef {
        name: "crier",
        sprite: Sprite::Hidden(Size::new(8, 8)),
        poses: None,
        chest: None,
        opened: None,
        plot: None,
        monster: None,
        feet: Point::new(24, 24),
        level: 0,
        dir: Dir::Down,
        ops: &[npc::Op::Lock, npc::Op::Say("Stay a while."), npc::Op::End],
        start: None,
        talk: Some(0),
        touch: None,
        when: None,
        unless: None,
        defeated: None,
        reach: 0,
        ambush: false,
        random: false,
        push: false,
        secret: false,
        a: "TALK",
        y: "USE",
        events: &[],
        away: None,
    }]));
    let data: &'static MapData = Box::leak(Box::new(MapData { npcs, ..*base }));
    let mut game = Game::with_map(Map::new(data), Point::new(40, 24));
    game.npcs[0].talk();
    game.update(Buttons::default());
    let far = Point::new(120, 120);
    game.player = Actor::new(Sprite::Character(NINJA), &game.map, far, 0, Dir::Down);
    for _ in 0..30 {
        game.update(Buttons::default());
    }
    assert_eq!(
        game.dialogue.as_ref().map(|d| d.text),
        Some("Stay a while.")
    );
}

/// A map's `init` script sets the weather before the map is shown,
/// and again after a night's sleep; any script can change it.
#[test]
fn a_map_script_sets_the_weather() {
    let base = arena(0);
    let npcs: &'static [NpcDef] = Box::leak(Box::new([NpcDef {
        name: ":init",
        sprite: Sprite::Hidden(Size::zero()),
        poses: None,
        chest: None,
        opened: None,
        plot: None,
        monster: None,
        feet: Point::new(-64, -64),
        level: 0,
        dir: Dir::Down,
        ops: &[
            npc::Op::Clouds(3),
            npc::Op::Rain(true),
            npc::Op::Leaves(5),
            npc::Op::End,
        ],
        start: Some(0),
        talk: None,
        touch: None,
        when: None,
        unless: None,
        defeated: None,
        reach: 0,
        ambush: false,
        random: false,
        push: false,
        secret: false,
        a: "TALK",
        y: "USE",
        events: &[],
        away: None,
    }]));
    let data: &'static MapData = Box::leak(Box::new(MapData { npcs, ..*base }));
    // Set up as the map is entered.
    let mut game = Game::with_map(Map::new(data), Point::new(24, 24));
    assert_eq!(
        (game.weather.wanted(), game.leaves.wanted()),
        ((3, true), 5)
    );
    game.weather.set_rain(false);
    assert_eq!(game.weather.wanted(), (3, false));
}

/// A boss hit plays its frames of being hit, one after another, and
/// doesn't blink; a monster without them blinks.
#[test]
fn a_boss_hit_flinches() {
    let flinches = |name: &str| {
        let mut game = fight(0);
        let def = assets::MONSTERS.iter().find(|m| m.name == name).unwrap();
        let battle = game.battle.as_mut().unwrap();
        battle.set_def(0, def);
        battle.set_enemy_hp(0, 999);
        let (mut frames, mut blinked) = (Vec::new(), false);
        for _ in 0..300 {
            let Some(battle) = &game.battle else {
                break;
            };
            let look = battle.look(Fighter::Enemy(0), &game.party);
            if look.flinch.is_some() && frames.last() != Some(&look.flinch) {
                frames.push(look.flinch);
            }
            blinked |= !look.visible;
            game.update(A);
            game.update(Buttons::default());
        }
        (frames, blinked)
    };
    let (frames, blinked) = flinches("Cyclops");
    assert!(
        frames.starts_with(&[Some(0), Some(1), Some(2)]),
        "{frames:?}"
    );
    assert!(!blinked, "blinked");
    let (frames, blinked) = flinches("Slime");
    assert!(frames.is_empty() && blinked);
}

/// What a monster leaves behind is in the bag as soon as it's gone,
/// while the battle goes on; winning names it all in one line, with
/// the AP and the gold, and no note; X, lit then, opens the bag on
/// what it names first, as on a note of its own.
#[test]
fn drops_go_in_the_bag_as_monsters_fall() {
    let mut game = fight(0);
    let eye = item_index("cyclops-eye");
    let cyclops = assets::MONSTERS.iter().find(|m| m.name == "Cyclops");
    let battle = game.battle.as_mut().unwrap();
    battle.set_def(0, cyclops.unwrap());
    battle.set_enemy_hp(0, 1);
    let mut line = None;
    for _ in 0..500 {
        let Some(battle) = &game.battle else {
            break;
        };
        if line.is_none() {
            line = battle.result();
            if line.is_some() {
                assert_eq!(game.inventory[eye], 1, "not in the bag yet");
            }
        }
        game.update(A);
        game.update(Buttons::default());
    }
    // Its sure drops: a scroll and its eye, each with its icon, a
    // character of its own.
    let gold = cyclops.unwrap().gold;
    let line = line.unwrap();
    let icon = |c: &char| ('\u{E000}'..='\u{F8FF}').contains(c);
    let text: std::string::String = line.chars().filter(|c| !icon(c)).collect();
    assert_eq!(text, format!("Got Fury Scroll, Cyclops Eye and ${gold}"));
    assert_eq!(line.chars().filter(icon).count(), 2, "{line:?}");
    // Said in a note as they walk off, not a note for each.
    let noted: Vec<&str> = (game.notes.iter())
        .map(|n| match n {
            Note::Line(text, ..) => text.as_str(),
            Note::Got(..) => "a note of its own",
        })
        .collect();
    assert_eq!(noted, [line.as_str()]);
    tap(&mut game, Buttons::default());
    assert!(game.hints.x.is_some(), "X not lit");
    tap(
        &mut game,
        Buttons {
            x: true,
            ..Buttons::default()
        },
    );
    let menu = game.menu.as_ref().expect("no bag");
    let scroll = item_index("fury-scroll");
    let at = menu::owned(&game.inventory).position(|i| i == scroll);
    assert_eq!(Some(menu.cursor()), at);
    assert!(game.notes.is_empty(), "the note's still up");
}

/// A monster under a tree top walks out into plain view when the battle
/// starts, and nobody stands under a window.
#[test]
fn monsters_walk_into_view() {
    // Tree tops over the monster's tile, (3, 2), and the one below.
    static TOPS: [u16; 64] = {
        let mut tops = [0; 64];
        (tops[2 * 8 + 3], tops[3 * 8 + 3]) = (1, 1);
        tops
    };
    static ABOVE: [&[u16]; 1] = [&TOPS];
    let map = arena_under(0, &ABOVE);
    let mut game = Game::with_map(Map::new(map), Point::new(30, 46));
    let _ = game.party.push(Stats::new(1));
    game.reset_trail();
    let right = Buttons {
        right: true,
        ..Buttons::default()
    };
    let start = game.npcs[0].actor.px();
    for _ in 0..60 {
        if game.battle.is_some() {
            break;
        }
        game.update(right);
    }
    assert!(game.battle.is_some(), "no battle");
    game.update(Buttons::default());
    let walking = game
        .battle
        .as_ref()
        .unwrap()
        .look(Fighter::Enemy(0), &game.party);
    assert_ne!(walking.offset, Point::zero(), "jumped there");
    gather(&mut game);
    assert!(game.battle.as_ref().unwrap().commanding());
    let at = game.npcs[0].actor.px();
    assert_ne!(at, start);
    let sprite = |at: Point| Rectangle::new(at, SPRITE);
    assert!(
        !game.map.is_covered(&sprite(at), 0),
        "still under the trees"
    );
    let view = game.view();
    let camera = game.camera(view);
    let windows = battle::windows(view, game.battle.as_ref().unwrap().panel_top);
    let fighters = [game.player.px(), game.followers[0].px(), at];
    for at in fighters {
        let on_screen = sprite(at).translate(-camera);
        assert!(
            windows.iter().all(|w| !overlaps(w, &on_screen)),
            "{at:?} is under a window"
        );
    }
}

/// Y moves the menu and messages to the other edge of the screen.
#[test]
fn y_moves_the_battle_menu() {
    let mut game = fight(0);
    gather(&mut game);
    let top = game.battle.as_ref().unwrap().panel_top;
    game.update(Buttons {
        y: true,
        ..Buttons::default()
    });
    assert_eq!(game.battle.as_ref().unwrap().panel_top, !top);
}

#[test]
fn critical_hits_flash_and_hit_twice_as_hard() {
    let attack = Stats::new(0).get(Stat::Attack);
    let defense = assets::MONSTERS[0].defense;
    let most = attack + attack / 2 - defense / 2;
    let least_critical = 2 * (attack - defense / 2);
    assert!(least_critical > most, "can't tell them apart");
    fn battle(game: &Game) -> &Battle {
        game.battle.as_ref().expect("in battle")
    }
    let (mut critical, mut normal) = (0, 0);
    // A slime that doesn't split when struck.
    let plain = Box::leak(Box::new(crate::battle::MonsterDef {
        hit: None,
        ..assets::MONSTERS[0]
    }));
    for seed in 1..100 {
        let mut game = fight(0);
        game.battle.as_mut().unwrap().reseed(seed);
        game.battle.as_mut().unwrap().set_def(0, plain);
        for _ in 0..200 {
            if battle(&game).commanding() {
                break;
            }
            game.update(Buttons::default());
        }
        let hp = battle(&game).enemy_hp(0);
        // Attack, then the target.
        game.update(A);
        game.update(Buttons::default());
        game.update(A);
        let mut flashed = false;
        for _ in 0..STRIKE_TICKS {
            game.update(Buttons::default());
            flashed |= battle(&game).flashing();
        }
        let dealt = hp - battle(&game).enemy_hp(0);
        if flashed {
            critical += 1;
            assert!(dealt >= least_critical.min(hp), "critical {dealt}");
        } else {
            normal += 1;
            assert!(dealt <= most, "normal {dealt}");
        }
    }
    assert!(critical > 0 && normal > critical, "{critical} of 99");
}

#[test]
fn attacking_wins_and_the_monster_is_gone() {
    let mut game = fight(0);
    let audio = game.take_audio();
    assert!(audio.contains(&AudioEvent::Sfx(Sfx::Encounter)));
    assert!(audio.contains(&AudioEvent::Music(assets::BATTLE_MUSIC)));
    // Attack whenever it's our turn, read on through the results.
    for _ in 0..2000 {
        if game.battle.is_none() {
            break;
        }
        game.update(A);
        game.update(Buttons::default());
    }
    assert!(game.battle.is_none(), "battle didn't end");
    assert!(game.npcs[0].hidden, "beaten monster still there");
    assert_eq!(game.gold, u32::from(assets::MONSTERS[0].gold));
    // Doesn't start again: the monster is gone.
    game.update(Buttons::default());
    assert!(game.battle.is_none());
}

/// Once the Cyclops is beaten, Flams roam its room: each time it's
/// entered somewhere else, away from the door, and beaten ones stay
/// gone till the next time.
#[test]
fn flams_roam_the_cyclops_room() {
    let cave3 = assets::MAPS.iter().position(|m| m.id == "cave3").unwrap();
    let mut game = Game::new();
    let beaten = assets::FLAG_NAMES
        .iter()
        .position(|&f| f == "cyclops-beaten");
    game.flags[beaten.unwrap()] = true;
    let warp = |game: &mut Game| {
        let door = Point::new(184, 286);
        game.enter(&Warp {
            area: Rectangle::zero(),
            map: cave3 as u8,
            to: door,
            facing: None,
            secret: false,
        });
    };
    warp(&mut game);
    let roaming = |game: &Game| -> std::vec::Vec<usize> {
        (0..game.npcs.len())
            .filter(|&i| game.npcs[i].def.random)
            .collect()
    };
    let flams = roaming(&game);
    assert_eq!(flams.len(), 3);
    let spots = |game: &Game| -> std::vec::Vec<Point> {
        flams.iter().map(|&i| game.npcs[i].actor.feet()).collect()
    };
    let first = spots(&game);
    for (&i, &at) in flams.iter().zip(&first) {
        let npc = &game.npcs[i];
        assert!(!game.map.is_blocked(&npc.actor.hitbox(), 0), "{at:?}");
        let away = (at - game.player.feet()).abs();
        assert!(away.x.max(away.y) >= SCATTER_AWAY, "{at:?} by the door");
    }
    warp(&mut game);
    assert_ne!(spots(&game), first, "the same spots again");
    // Beaten: gone, though its flag says it's there.
    game.npcs[flams[0]].beaten = true;
    game.update(Buttons::default());
    assert!(game.npcs[flams[0]].hidden);
    warp(&mut game);
    assert!(!game.npcs[flams[0]].hidden, "back next time");
}

/// The Cyclops plays its own music and can't be fled from with a
/// smoke bomb. Beaten, it always leaves its eye.
#[test]
fn the_cyclops_cant_be_fled_and_leaves_its_eye() {
    let cyclops = 0;
    let mut game = cyclops_hall();
    let hero = &mut game.party[0];
    (hero.attack, hero.max_hp, hero.hp) = (200, 9999, 9999);
    let up = Buttons {
        up: true,
        ..Buttons::default()
    };
    for _ in 0..60 {
        if game.battle.is_some() {
            break;
        }
        game.update(up);
    }
    assert!(game.battle.is_some(), "no battle");
    let music = assets::MONSTERS[usize::from(game.npcs[cyclops].def.monster.unwrap())].music;
    let music = AudioEvent::Music(music.expect("boss music"));
    game.update(Buttons::default());
    assert!(game.take_audio().contains(&music));

    // Use, the smoke bomb, confirmed: never works, and isn't used up.
    let bomb = assets::ITEM_IDS
        .iter()
        .position(|&id| id == "smoke-bomb")
        .unwrap();
    game.inventory[bomb] = 1;
    let mut tries = 0;
    while tries < 5 {
        if game.battle.as_ref().is_some_and(|b| b.commanding()) {
            for input in [
                up,
                Buttons::default(),
                A,
                Buttons::default(),
                A,
                Buttons::default(),
                A,
            ] {
                game.update(input);
            }
            tries += 1;
        }
        game.update(Buttons::default());
        assert!(game.battle.is_some(), "fled from the boss");
    }
    assert_eq!(game.inventory[bomb], 1, "the smoke bomb was used up");
    let eye = item_index("cyclops-eye");
    let mut said = std::string::String::new();
    for _ in 0..2000 {
        let Some(battle) = &game.battle else {
            break;
        };
        said += &battle.result().unwrap_or_default();
        game.update(A);
        game.update(Buttons::default());
    }
    assert!(game.battle.is_none(), "battle didn't end");
    // It always leaves its eye behind, named in the end.
    assert_eq!(game.inventory[eye], 1);
    assert!(said.contains("Cyclops Eye"), "{said}");
}

/// While its Flams stand, every hit on the Cyclops brings a Fire back
/// at the attacker; hits on the Flams don't. On its fifth turn after
/// they fell, it revives them.
/// In battle, Item opens the item picker: food on top, picked with A;
/// then A on who gets it.
#[test]
fn food_in_battle() {
    let bat = monster_index("Bat");
    let mut game = awake(bat);
    let onigiri = assets::ITEM_IDS
        .iter()
        .position(|&i| i == "onigiri")
        .unwrap();
    let key = assets::ITEM_IDS
        .iter()
        .position(|&i| i == "small-key")
        .unwrap();
    (game.inventory[onigiri], game.inventory[key]) = (2, 1);
    let hero = &mut game.party[0];
    (hero.max_hp, hero.hp, hero.defense) = (999, 100, 999);
    game.update(Buttons::default());
    let down = Buttons {
        down: true,
        ..Buttons::default()
    };
    for _ in 0..2000 {
        if game.battle.as_ref().unwrap().commanding() {
            break;
        }
        game.update(Buttons::default());
    }
    let up = Buttons {
        up: true,
        ..Buttons::default()
    };
    // Use (up from Attack), then back; the same with an item picked.
    let b = Buttons {
        b: true,
        ..Buttons::default()
    };
    for input in [up, A, b, A, A, b, b] {
        game.update(input);
        game.update(Buttons::default());
    }
    assert!(game.battle.as_ref().unwrap().commanding(), "can't go back");
    // Use; the key, greyed out: nothing; the onigiri; the hero.
    for input in [A, down, A, up, A, A] {
        game.update(input);
        game.update(Buttons::default());
    }
    assert_eq!(game.inventory[onigiri], 1);
    assert_eq!(game.inventory[key], 1);
    assert!(game.party[0].hp > 100);
}

/// Now and then a bat's bite drains: the hero loses what the bat gets
/// back.
#[test]
fn bats_drain() {
    let bat = monster_index("Bat");
    let mut game = awake(bat);
    let hero = &mut game.party[0];
    (hero.attack, hero.max_hp, hero.hp) = (1, 9999, 9999);
    game.update(Buttons::default());
    fn battle(game: &Game) -> &crate::battle::Battle {
        game.battle.as_ref().expect("no battle")
    }
    // Hurt, so a drain shows, but outlasting the fight however the
    // rolls go: it's kept at 20 HP.
    for _ in 0..5000 {
        if battle(&game).message() == "Drain!" {
            break;
        }
        if battle(&game).commanding() {
            game.battle.as_mut().unwrap().set_enemy_hp(0, 20);
            // Attack the first monster, the bat.
            game.update(A);
            game.update(Buttons::default());
            game.update(A);
        }
        game.update(Buttons::default());
    }
    assert_eq!(battle(&game).message(), "Drain!");
    let (hp, bat_hp) = (game.party[0].hp, battle(&game).enemy_hp(0));
    for _ in 0..STRIKE_TICKS {
        game.update(Buttons::default());
    }
    let lost = hp - game.party[0].hp;
    assert!(lost > 0);
    let max = assets::MONSTERS[usize::from(bat)].hp;
    assert_eq!(battle(&game).enemy_hp(0), (bat_hp + lost).min(max));
}

/// The Star Qube hits every monster for 999: the Cyclops and both its
/// Flams fall at once, each in turn going up in smoke and leaving what
/// it leaves, and the battle's won.
#[test]
fn the_star_qube_fells_them_all() {
    let mut game = cyclops_hall();
    let qube = item_index("star-qube");
    game.inventory[qube] = 1;
    let (hero, up) = (
        &mut game.party[0],
        Buttons {
            up: true,
            ..Buttons::default()
        },
    );
    (hero.max_hp, hero.hp) = (9999, 9999);
    for _ in 0..200 {
        if game.battle.is_some() {
            break;
        }
        game.update(up);
    }
    let foes: Vec<usize> = (0..game.npcs.len())
        .filter(|&i| game.npcs[i].def.monster.is_some() && game.npcs[i].present())
        .collect();
    assert!(foes.len() >= 3, "{foes:?}");
    let down = Buttons {
        down: true,
        ..Buttons::default()
    };
    let mut said = std::string::String::new();
    let mut used = false;
    for _ in 0..3000 {
        let Some(battle) = &game.battle else {
            break;
        };
        said += &battle.result().unwrap_or_default();
        if battle.commanding() && !used {
            // Use, the Qube, at them all.
            for button in [down, down, A, A, A] {
                game.update(button);
                game.update(Buttons::default());
            }
            used = true;
        } else {
            game.update(A);
        }
        game.update(Buttons::default());
    }
    assert!(game.battle.is_none(), "the battle went on");
    assert_eq!(game.inventory[qube], 0, "not used up");
    // The flams go with the Cyclops a moment later, by its flag.
    game.update(Buttons::default());
    assert!(foes.iter().all(|&i| game.npcs[i].hidden), "one still there");
    assert!(said.contains("Cyclops Eye"), "{said}");
}

#[test]
fn the_cyclops_counters_and_revives_its_flams() {
    let mut game = cyclops_hall();
    let hero = &mut game.party[0];
    (hero.attack, hero.max_hp, hero.hp) = (30, 9999, 9999);
    for _ in 0..200 {
        if game.battle.is_some() {
            break;
        }
        game.update(Buttons {
            up: true,
            ..Buttons::default()
        });
    }
    assert!(game.battle.is_some(), "no battle");
    let down = Buttons {
        down: true,
        ..Buttons::default()
    };
    let none = Buttons::default();
    fn battle(game: &Game) -> &crate::battle::Battle {
        game.battle.as_ref().unwrap()
    }
    /// Plays the hero's turns with `inputs` until `done`; returns how
    /// many turns that took.
    fn play(game: &mut Game, inputs: &[Buttons], done: impl Fn(&Game) -> bool) -> usize {
        let mut turns = 0;
        for _ in 0..5000 {
            if done(game) {
                return turns;
            }
            if battle(game).commanding() {
                turns += 1;
                for &input in inputs {
                    game.update(input);
                    game.update(Buttons::default());
                }
            }
            game.update(Buttons::default());
        }
        panic!("never done");
    }
    // The Cyclops is the first monster, the Flams the next.
    fn flams_alive(game: &Game) -> usize {
        (1..3).filter(|&e| battle(game).enemy_hp(e) > 0).count()
    }
    let hp = game.party[0].hp;
    play(&mut game, &[A, A], |game| {
        battle(game).message() == "Counter: Fire!"
    });
    for _ in 0..STRIKE_TICKS * 2 {
        game.update(none);
    }
    assert!(game.party[0].hp < hp, "the Fire didn't burn");

    // Strong enough to fell a Flam at a blow: no Fire back.
    game.party[0].attack = 200;
    play(&mut game, &[A, down, A], |game| flams_alive(game) == 0);
    assert_ne!(battle(&game).message(), "Counter: Fire!");

    // Defend until they're back, wearing the Cyclops Eye: now and then
    // it strikes back.
    let eye = assets::ITEM_IDS
        .iter()
        .position(|&id| id == "cyclops-eye")
        .unwrap();
    game.party[0].gear[Slot::Accessory as usize] = Some(eye as u16);
    game.party[0].attack = 1;
    let countered = core::cell::Cell::new(false);
    let said = core::cell::RefCell::new(Vec::new());
    let turns = play(&mut game, &[down, A, A], |game| {
        let message = battle(game).message();
        countered.set(countered.get() || battle(game).countering());
        let mut said = said.borrow_mut();
        if !message.is_empty() && said.last().is_none_or(|last: &String| last != message) {
            said.push(message.into());
        }
        flams_alive(game) == 2
    });
    assert_eq!(battle(&game).message(), "Rise, my Flams!");
    // It counts down first, one a turn.
    let said = said.into_inner();
    let count: Vec<&str> = said
        .iter()
        .map(String::as_str)
        .filter(|m| m.ends_with("..."))
        .collect();
    assert_eq!(count, ["Four...", "Three...", "Two...", "One..."]);
    assert!(turns >= 2, "back after {turns} turns");
    // A chance in four each time: if not yet, then soon.
    if !countered.get() {
        play(&mut game, &[down, A, A], |game| battle(game).countering());
    }
    // Nobody vanished but what waits for the Cyclops to be beaten.
    assert!(game.npcs.iter().all(|n| !n.hidden || n.def.when.is_some()));
}

/// Sneaking up and pressing A, the leader strikes first, before any
/// turn, "SNEAK" over the damage, nothing else shown; from too far, or
/// at a boss, A does nothing.
#[test]
fn a_first_strike() {
    // It's at (56, 46), facing left: behind it, facing it, `gap`
    // pixels between them.
    let behind = |monster: u16, gap: i32| {
        let feet = Point::new(56 + 10 + gap, 46);
        let mut game = Game::with_map(Map::new(arena(monster)), feet);
        game.player.dir = Dir::Left;
        game.update(Buttons::default());
        assert!(game.battle.is_none(), "touched it");
        game.update(A);
        game.update(Buttons::default());
        game
    };
    let mut game = behind(0, 12);
    let battle = game.battle.as_mut().expect("no battle");
    battle.set_steady(true);
    let full = battle.enemy_hp(0);
    for _ in 0..300 {
        let battle = game.battle.as_ref().unwrap();
        if battle.commanding() || battle.enemy_hp(0) < full {
            break;
        }
        assert!(!battle.shows_turns(), "the turns before it struck");
        assert_eq!(battle.message(), "", "a message box");
        game.update(Buttons::default());
    }
    let battle = game.battle.as_ref().unwrap();
    assert!(battle.enemy_hp(0) < full, "no first strike");
    assert_eq!(battle.popup_words(), ["SNEAK"]);
    // The turns show once it's over, and the battle's music starts.
    let mut music = false;
    for _ in 0..300 {
        if game.battle.as_ref().unwrap().commanding() {
            break;
        }
        game.update(Buttons::default());
        music |= (game.take_audio()).contains(&AudioEvent::Music(assets::BATTLE_MUSIC));
    }
    assert!(game.battle.as_ref().unwrap().shows_turns() && music);
    // Felled by it, or by an overkill (which says so instead): the
    // turns never show, only what it left.
    for overkill in [false, true] {
        let mut game = behind(0, 12);
        if overkill {
            game.party[0].attack = 999;
        }
        let battle = game.battle.as_mut().unwrap();
        battle.set_steady(true);
        battle.set_enemy_hp(0, 1);
        let mut words = Vec::new();
        let battle_music = AudioEvent::Music(assets::BATTLE_MUSIC);
        while let Some(battle) = &game.battle {
            assert!(!battle.shows_turns() && !battle.commanding());
            words.extend(battle.popup_words());
            game.update(A);
            game.update(Buttons::default());
            assert!(
                !game.take_audio().contains(&battle_music),
                "the music changed"
            );
        }
        words.dedup();
        assert_eq!(words, [if overkill { "OVERKILL" } else { "SNEAK" }]);
    }
    assert!(behind(0, 20).battle.is_none(), "too far");
    let boss = assets::MONSTERS.iter().position(|m| m.boss).unwrap() as u16;
    assert!(behind(boss, 12).battle.is_none(), "a boss");
}

/// Sneaking up and pressing Y, a skill of anyone's strikes first,
/// chosen as casting is, time stopped meanwhile: Fire, paid for, before
/// any turn. Card is grey without the Cards, saying so; B gives up.
#[test]
fn a_skill_strikes_first() {
    let y = Buttons {
        y: true,
        ..PRESS_NONE
    };
    // It's at (56, 46), facing left: behind it, facing it.
    let sneak_up = |game: &mut Game| {
        game.player.dir = Dir::Left;
        game.update(Buttons::default());
        game.update(y);
        game.update(Buttons::default());
    };
    let new = || {
        let mut game = Game::with_map(Map::new(arena(0)), Point::new(78, 46));
        let hero = &mut game.party[0];
        (
            hero.learnt[skill_index("fire")],
            hero.learnt[skill_index("heal")],
        ) = (1, 1);
        hero.learnt[skill_index("card")] = 1;
        (hero.mp, hero.max_mp) = (30, 30);
        game
    };
    // Only what goes at a monster: Fire and Card, not Care.
    let mut game = new();
    let casts = crate::menu::casts(&game.party, true);
    let names: Vec<&str> = casts.iter().map(|&(_, s)| assets::SKILLS[s].name).collect();
    assert_eq!(names, ["Fire", "Card"]);
    // Card, without the Cards: grey, and why.
    game.inventory[assets::CARD_CASE] = 0;
    sneak_up(&mut game);
    assert!(game.menu.is_some() && game.sneaking.is_some(), "no skills");
    let down = Buttons {
        down: true,
        ..PRESS_NONE
    };
    for input in [down, A] {
        game.update(input);
        game.update(Buttons::default());
    }
    assert!(game.battle.is_none());
    assert_eq!(game.menu.as_ref().unwrap().message(), "Needs the Cards");
    // B: nothing after all, and time went on.
    game.update(Buttons {
        b: true,
        ..PRESS_NONE
    });
    game.update(Buttons::default());
    assert!(game.menu.is_none() && game.sneaking.is_none() && game.battle.is_none());
    // Fire: its MP, and it lands before any turn.
    let mut game = new();
    sneak_up(&mut game);
    game.update(A);
    game.update(Buttons::default());
    let battle = game.battle.as_mut().expect("no battle");
    battle.set_steady(true);
    battle.set_enemy_hp(0, 999);
    let full = battle.enemy_hp(0);
    assert_eq!(game.party[0].mp, 30, "paid before it's cast");
    for _ in 0..300 {
        let battle = game.battle.as_ref().unwrap();
        if battle.commanding() || battle.enemy_hp(0) < full {
            break;
        }
        assert!(!battle.shows_turns());
        game.update(Buttons::default());
    }
    let battle = game.battle.as_ref().unwrap();
    assert!(battle.enemy_hp(0) < full, "no first strike");
    assert_eq!(battle.popup_words(), ["SNEAK"]);
    let fire = skill_index("fire");
    assert_eq!(game.party[0].mp, 30 - game.party[0].cost(fire, None));
}

/// A monster sees ahead of it: within its reach, in the quarter of a
/// circle it faces, the battle starts; beside or behind it, only
/// touching it does.
#[test]
fn monsters_see_ahead() {
    let starts = |feet: Point| {
        let map = arena_with(0, &[], (2, false));
        let mut game = Game::with_map(Map::new(map), feet);
        game.update(Buttons::default());
        game.battle.is_some()
    };
    // It's at (56, 46), facing left.
    assert!(starts(Point::new(26, 46)), "ahead");
    assert!(starts(Point::new(30, 30)), "ahead, a little aside");
    assert!(!starts(Point::new(10, 46)), "out of reach");
    assert!(!starts(Point::new(86, 46)), "behind");
    assert!(!starts(Point::new(56, 16)), "beside");
    assert!(starts(Point::new(66, 46)), "touching it from behind");
}

/// A monster busy with something sees less: eating, half as far;
/// dozing, nothing, not even touched by someone sneaking (B held),
/// while anyone else within a tile wakes it, and it fights. `(doze …)`
/// is over after its ticks.
#[test]
fn busy_monsters_see_less() {
    let game_with = |feet: Point, idle: npc::Idle| {
        let mut game = Game::with_map(Map::new(arena_with(0, &[], (2, false))), feet);
        game.npcs[0].idle = Some(idle);
        game
    };
    // It's at (56, 46), facing left: 30 pixels ahead is in its sight.
    let mut game = game_with(Point::new(26, 46), npc::Idle::Eat);
    game.update(Buttons::default());
    assert!(game.battle.is_none(), "seen eating");
    game.npcs[0].idle = None;
    game.update(Buttons::default());
    assert!(game.battle.is_some(), "not seen");
    let sneak = Buttons {
        b: true,
        ..Buttons::default()
    };
    let mut game = game_with(Point::new(66, 46), npc::Idle::Doze);
    for _ in 0..10 {
        game.update(sneak);
    }
    assert!(game.battle.is_none(), "touched dozing");
    assert_eq!(
        game.npcs[0].idle,
        Some(npc::Idle::Doze),
        "woken by sneaking"
    );
    game.update(Buttons::default());
    assert!(game.battle.is_some(), "slept on");
    // A script's doze, for so long.
    let map = arena_with(0, &[], (2, false));
    let ops = [npc::Op::Idle(npc::Idle::Doze, 5), npc::Op::Wait(u16::MAX)];
    let def = NpcDef {
        ops: std::vec::Vec::from(ops).leak(),
        start: Some(0),
        ..map.npcs[0]
    };
    let npcs = std::vec![def].leak();
    let map = Box::leak(Box::new(MapData { npcs, ..*map }));
    let mut game = Game::with_map(Map::new(map), Point::new(10, 10));
    game.update(Buttons::default());
    assert_eq!(game.npcs[0].idle, Some(npc::Idle::Doze));
    for _ in 0..6 {
        game.update(Buttons::default());
    }
    assert_eq!(game.npcs[0].idle, None, "still dozing");
}

/// A song that sets monsters dancing: those within earshot dance,
/// seeing nothing, not even touched; in battle, it slows them.
#[test]
fn a_song_sets_monsters_dancing() {
    let dance = assets::SONGS
        .iter()
        .position(|s| s.map == Some(OnMap::Dance));
    let dance = dance.expect("no song sets monsters dancing");
    let mut game = Game::with_map(Map::new(arena_with(0, &[], (2, false))), Point::new(66, 46));
    game.sing(dance);
    for _ in 0..30 {
        game.update(Buttons::default());
    }
    assert!(game.battle.is_none(), "touched dancing");
    assert!(game.npcs[0].danced && game.npcs[0].idle == Some(npc::Idle::Dance));
    let mut game = fight(0);
    let battle = game.battle.as_mut().unwrap();
    battle.played(&flute::Step::Away(Some(dance)), &game.party);
    assert_eq!(battle.status_of(0), Some(battle::Status::Slow));
}

/// A monster in ambush is nowhere to be seen until the player comes
/// within its reach; then it jumps out.
#[test]
fn an_ambush_springs_when_passing_by() {
    let map = arena_with(0, &[], (1, true));
    let mut game = Game::with_map(Map::new(map), Point::new(14, 46));
    for _ in 0..30 {
        game.update(Buttons::default());
    }
    assert!(game.battle.is_none(), "sprang from afar");
    assert!(!game.npcs[0].present(), "seen before it sprang");
    for _ in 0..60 {
        if game.battle.is_some() {
            break;
        }
        game.update(Buttons {
            right: true,
            ..Buttons::default()
        });
    }
    assert!(game.battle.is_some(), "never sprang");
    assert!(game.player.feet().x < 40, "sprang only when touched");
    assert!(game.npcs[0].present());
}

/// Rin walks behind the player into the monster: when the battle starts
/// she steps out beside him, a little back, and turns to it.
/// A skull's script: now and then, falling, it bites one last time,
/// then goes up in smoke.
#[test]
fn a_falling_skull_may_bite_once_more() {
    let skull = assets::MONSTERS
        .iter()
        .position(|m| m.name == "Skull")
        .unwrap() as u16;
    let mut bitten = false;
    for seed in 0..40 {
        let mut game = fight(skull);
        game.battle.as_mut().unwrap().reseed(seed);
        let hero = &mut game.party[0];
        (hero.attack, hero.max_hp, hero.hp) = (999, 9999, 9999);
        for _ in 0..600 {
            let Some(battle) = &game.battle else { break };
            if battle.message() == "One last bite!" {
                let hp = game.party[0].hp;
                for _ in 0..STRIKE_TICKS {
                    game.update(Buttons::default());
                }
                assert!(game.party[0].hp < hp, "the last bite missed");
                bitten = true;
                break;
            }
            game.update(A);
            game.update(Buttons::default());
        }
        if bitten {
            // It's gone after all.
            for _ in 0..600 {
                if game.npcs[0].hidden {
                    break;
                }
                game.update(Buttons::default());
            }
            assert!(game.npcs[0].hidden, "still standing after its last bite");
            return;
        }
    }
    panic!("never bit as it fell");
}

#[test]
fn the_party_spreads_out_to_fight() {
    let mut game = Game::with_map(Map::new(arena(0)), Point::new(14, 46));
    let _ = game.party.push(Stats::new(1));
    let right = Buttons {
        right: true,
        ..Buttons::default()
    };
    for _ in 0..60 {
        game.update(right);
        if game.battle.is_some() {
            break;
        }
    }
    let battle = game.battle.as_ref().expect("no battle");
    let (rin, hiro) = (&game.followers[0], game.player.px());
    assert_eq!(battle.spot(1), rin.px());
    assert_eq!(rin.px() - hiro, Point::new(-BACK, SPREAD), "not beside him");
    assert_eq!(rin.dir, Dir::Right);
    // She walks there from a step behind him.
    let look = battle.look(Fighter::Party(1), &game.party);
    assert_eq!(
        rin.px() + look.offset,
        hiro - Point::new(FOLLOW_GAP as i32, 0)
    );

    // Back in line after the battle, walking.
    gather(&mut game);
    for _ in 0..2000 {
        if game.battle.is_none() {
            break;
        }
        game.update(A);
        game.update(Buttons::default());
    }
    let out = game.followers[0].px();
    game.update(Buttons::default());
    assert!(game.followers[0].px() != out && game.followers[0].walk > 0);
    for _ in 0..40 {
        game.update(Buttons::default());
    }
    let rin = game.followers[0].px();
    assert!((rin - game.player.px()).x.abs() <= FOLLOW_GAP as i32 && rin.y == game.player.px().y);
}

/// Hiro steps in, the hit lands, he steps back.
#[test]
fn a_strike_lands_when_it_connects() {
    let mut game = fight(0);
    let hp = game.battle.as_ref().unwrap().enemy_hp(0);
    game.update(A); // Attack
    game.update(Buttons::default());
    game.update(A); // that monster
    for _ in 1..STEP_IN {
        game.update(Buttons::default());
    }
    let battle = game.battle.as_ref().unwrap();
    assert_eq!(battle.enemy_hp(0), hp, "hit before connecting");
    let look = battle.look(Fighter::Party(0), &game.party);
    assert!(look.offset.x > 0, "not stepping in: {look:?}");
    assert_eq!(look.pose, Pose::Attack);
    game.update(Buttons::default());
    assert!(
        game.battle.as_ref().unwrap().enemy_hp(0) < hp,
        "didn't land"
    );
    for _ in STEP_IN..STRIKE_TICKS {
        game.update(Buttons::default());
    }
    let look = game
        .battle
        .as_ref()
        .unwrap()
        .look(Fighter::Party(0), &game.party);
    assert_eq!(look.offset, Point::zero(), "not back");
}

/// The beaten monster blinks before it's gone; a fallen member lies down.
#[test]
fn the_beaten_vanish_and_the_fallen_lie_down() {
    let mut game = fight(0);
    let _ = game.party.push(Stats::new(1));
    game.party[1].hp = 0;
    let look = game
        .battle
        .as_ref()
        .unwrap()
        .look(Fighter::Party(1), &game.party);
    assert_eq!(look.pose, Pose::Down);
    game.party[0].attack = 999;
    game.update(A);
    game.update(Buttons::default());
    game.update(A);
    for _ in 0..STRIKE_TICKS + 2 {
        game.update(Buttons::default());
    }
    assert!(!game.npcs[0].hidden, "gone without blinking");
    for _ in 0..battle::BLINK {
        game.update(Buttons::default());
    }
    assert!(game.npcs[0].hidden, "still there");
    // The fallen get up after the win, the rest cheer a moment.
    for _ in 0..200 {
        if game.battle.as_ref().is_some_and(|b| b.result().is_some()) {
            break;
        }
        game.update(Buttons::default());
    }
    let battle = game.battle.as_ref().expect("ended without a cheer");
    assert_eq!(
        battle.look(Fighter::Party(0), &game.party).pose,
        Pose::Cheer
    );
    assert_eq!(game.party[1].hp, 1);
}

/// Quick Draw, the master's technique: a strike at half again a plain
/// one's damage, its defense counting, for 3 MP, with rank 2; for
/// battles only, not cast on the field.
#[test]
fn quick_draw_strikes_harder_and_sooner() {
    let mut game = fight(0);
    let draw = skill_index("quick-draw");
    game.party[0].learnt[draw] = 1;
    game.party[0].mp = 10;
    assert!(
        crate::menu::casts(&game.party, false).is_empty(),
        "cast on the field"
    );
    game.battle.as_mut().unwrap().set_enemy_hp(0, 999);
    for _ in 0..200 {
        if game.battle.as_ref().unwrap().commanding() {
            break;
        }
        game.update(Buttons::default());
    }
    let press = |game: &mut Game, button: Buttons| {
        game.update(button);
        game.update(Buttons::default());
    };
    let down = Buttons {
        down: true,
        ..Buttons::default()
    };
    // Skill, Quick Draw, at the monster.
    for button in [down, A, A] {
        press(&mut game, button);
    }
    let battle = game.battle.as_ref().unwrap();
    let order = battle.turn_order(&game.party);
    let next = order.iter().skip(1).find(|&&(f, _)| f == Fighter::Party(0));
    let (attack, defense) = (
        game.party[0].get(crate::items::Stat::Attack),
        assets::MONSTERS[0].defense,
    );
    press(&mut game, A);
    for _ in 0..100 {
        game.update(Buttons::default());
    }
    let lost = 999 - game.battle.as_ref().unwrap().enemy_hp(0);
    let low = attack.saturating_sub(defense / 2).max(1) * 3 / 2;
    let high = (attack + attack / 2).saturating_sub(defense / 2) * 3 / 2;
    assert!((low..=high).contains(&lost), "{lost} not in {low}..={high}");
    assert_eq!(game.party[0].mp, 7);
    // Rank 2: two thirds of the usual wait, as the column showed.
    let plain = game.battle.as_ref().unwrap().delay_of(0, &game.party);
    assert_eq!(next.unwrap().1, plain * 2 / 3);
}

/// A technique done in a line or a zone hits every monster there, in
/// turn, and only them; aiming, the cursors show them all.
#[test]
fn area_techs_hit_all_they_reach() {
    let right = Buttons {
        right: true,
        ..Buttons::default()
    };
    let down = Buttons {
        down: true,
        ..Buttons::default()
    };
    let press = |game: &mut Game, button: Buttons| {
        game.update(button);
        game.update(Buttons::default());
    };
    for id in ["passing-cut", "stone-skip", "pinwheel", "falling-petals"] {
        let mut game = cyclops_hall();
        let hero = &mut game.party[0];
        (hero.max_hp, hero.hp, hero.mp) = (9999, 9999, 99);
        hero.learnt[skill_index(id)] = 1;
        for _ in 0..400 {
            if game.battle.as_ref().is_some_and(|b| b.commanding()) {
                break;
            }
            game.update(Buttons {
                up: game.battle.is_none(),
                ..Buttons::default()
            });
        }
        let foes = game.battle.as_ref().unwrap().enemy_count();
        for e in 0..foes {
            game.battle.as_mut().unwrap().set_enemy_hp(e, 999);
        }
        // Skill, the technique, then whichever monster it reaches most.
        for button in [down, A, A] {
            press(&mut game, button);
        }
        let aimed = |game: &Game| game.battle.as_ref().unwrap().aimed_now(&game.party);
        let most = (0..foes).map(|_| {
            let now = aimed(&game);
            press(&mut game, right);
            now
        });
        let most = most.max_by_key(|m| m.count_ones()).unwrap();
        assert!(most.count_ones() >= 2, "{id} reaches one at most");
        while aimed(&game) != most {
            press(&mut game, right);
        }
        press(&mut game, A);
        for _ in 0..150 {
            game.update(Buttons::default());
        }
        let battle = game.battle.as_ref().unwrap();
        for e in 0..foes {
            let hurt = battle.enemy_hp(e) < 999;
            assert_eq!(hurt, most & 1 << e != 0, "{id}: monster {e}");
        }
    }
}

/// A double technique: in the Skill list of either while one knows the
/// technique and the other the spell; both pay their MP, the other's
/// next turn waits too, and the element counts on each foe hit.
#[test]
fn double_techs_take_both() {
    let mut game = cyclops_hall();
    let _ = game.party.push(crate::items::Stats::new(1));
    let (skip, ice, frost) = (
        skill_index("stone-skip"),
        skill_index("ice"),
        skill_index("frost-skip"),
    );
    for stats in game.party.iter_mut() {
        (stats.max_hp, stats.hp, stats.max_mp, stats.mp) = (9999, 9999, 50, 50);
    }
    let list = |game: &Game, m: usize| -> Vec<usize> {
        battle::skill_list(&game.party, m)
            .iter()
            .map(|&(s, ..)| s)
            .collect()
    };
    game.party[0].learnt[skip] = 1;
    assert!(!list(&game, 0).contains(&frost), "without the spell");
    game.party[1].learnt[ice] = 1;
    assert!(list(&game, 0).contains(&frost) && list(&game, 1).contains(&frost));
    game.party[1].mp = 1;
    assert!(
        !battle::affordable(&game.party, 0, (frost, None, None)),
        "Rin short"
    );
    game.party[1].mp = 50;
    for _ in 0..400 {
        if game.battle.as_ref().is_some_and(|b| b.commanding()) {
            break;
        }
        let up = game.battle.is_none();
        game.update(Buttons {
            up,
            ..Buttons::default()
        });
    }
    game.battle.as_mut().unwrap().set_sure_statuses(true);
    let foes = game.battle.as_ref().unwrap().enemy_count();
    for e in 0..foes {
        game.battle.as_mut().unwrap().set_enemy_hp(e, 999);
    }
    let Fighter::Party(m) = game.battle.as_ref().unwrap().turn_and_wait(0).0 else {
        panic!("a monster's turn");
    };
    let other = 1 - m;
    let press = |game: &mut Game, button: Buttons| {
        game.update(button);
        game.update(Buttons::default());
    };
    let (down, right) = (
        Buttons {
            down: true,
            ..Buttons::default()
        },
        Buttons {
            right: true,
            ..Buttons::default()
        },
    );
    // Skill, Frost Skip, then whichever monster it reaches most.
    press(&mut game, down);
    press(&mut game, A);
    let at = list(&game, m).iter().position(|&s| s == frost).unwrap();
    for _ in 0..at {
        press(&mut game, down);
    }
    press(&mut game, A);
    let aimed = |game: &Game| game.battle.as_ref().unwrap().aimed_now(&game.party);
    let most = (0..foes)
        .map(|_| {
            let now = aimed(&game);
            press(&mut game, right);
            now
        })
        .max_by_key(|m| m.count_ones())
        .unwrap();
    assert!(most.count_ones() >= 2, "reaches one at most");
    while aimed(&game) != most {
        press(&mut game, right);
    }
    let waited = game.battle.as_ref().unwrap().turn_and_wait(other).1;
    press(&mut game, A);
    let battle = game.battle.as_ref().unwrap();
    let held = battle.delay_of(other, &game.party) * u32::from(assets::SKILLS[frost].rank) / 3;
    assert_eq!(
        battle.turn_and_wait(other).1,
        waited + held,
        "the other's turn"
    );
    let ice_mp = assets::SKILLS[ice].mp;
    let skip_mp = assets::SKILLS[skip].mp;
    assert_eq!(
        (game.party[0].mp, game.party[1].mp),
        (50 - skip_mp, 50 - ice_mp)
    );
    for _ in 0..150 {
        game.update(Buttons::default());
    }
    let battle = game.battle.as_ref().unwrap();
    for e in 0..foes {
        let reached = most & 1 << e != 0;
        assert_eq!(battle.enemy_hp(e) < 999, reached, "monster {e}");
        let slowed = battle.status_of(e) == Some(crate::battle::Status::Slow);
        assert_eq!(slowed, reached && !battle.is_boss(e), "monster {e} slowed");
    }
}

/// A healing double, Leaf Wheel: aimed at the party, both pay, and
/// after the shuriken's whirl round them everyone standing heals by
/// its share of the partner's Care.
#[test]
fn leaf_wheel_heals_everyone() {
    let mut game = fight(0);
    let _ = game.party.push(crate::items::Stats::new(1));
    let (pinwheel, care, wheel) = (
        skill_index("pinwheel"),
        skill_index("heal"),
        skill_index("leaf-wheel"),
    );
    game.party[0].learnt[pinwheel] = 1;
    game.party[1].learnt[care] = 1;
    for stats in game.party.iter_mut() {
        (stats.max_hp, stats.hp, stats.max_mp, stats.mp) = (999, 100, 50, 50);
    }
    for _ in 0..200 {
        if game.battle.as_ref().unwrap().commanding() {
            break;
        }
        game.update(Buttons::default());
    }
    let Fighter::Party(m) = game.battle.as_ref().unwrap().turn_and_wait(0).0 else {
        panic!("a monster's turn");
    };
    let hp = skills::mend_hp(&game.party, m, wheel, None).unwrap();
    assert!(hp > 30, "{hp}");
    let list = battle::skill_list(&game.party, m);
    let at = list.iter().position(|&(s, ..)| s == wheel).expect("listed");
    let press = |game: &mut Game, button: Buttons| {
        game.update(button);
        game.update(Buttons::default());
    };
    let down = Buttons {
        down: true,
        ..Buttons::default()
    };
    press(&mut game, down);
    press(&mut game, A);
    for _ in 0..at {
        press(&mut game, down);
    }
    // Into the party, all of them at once.
    press(&mut game, A);
    press(&mut game, A);
    let mp = |s: &str| assets::SKILLS[skill_index(s)].mp;
    assert_eq!(
        (game.party[0].mp, game.party[1].mp),
        (50 - mp("pinwheel"), 50 - mp("heal"))
    );
    for _ in 0..80 {
        game.update(Buttons::default());
    }
    for stats in &game.party {
        assert!(stats.hp >= 100 + hp - 30, "{}: {}", stats.name, stats.hp);
    }
}

/// Ranks, as in Final Fantasy X: defending brings the next turn sooner
/// than attacking; the turn column shows it while choosing, and it
/// holds once chosen.
#[test]
fn ranks_set_the_next_turn() {
    let mut game = fight(0);
    for _ in 0..200 {
        if game.battle.as_ref().unwrap().commanding() {
            break;
        }
        game.update(Buttons::default());
    }
    let next = |game: &Game| {
        let order = game.battle.as_ref().unwrap().turn_order(&game.party);
        let mut hiro = order
            .iter()
            .skip(1)
            .filter(|&&(f, _)| f == Fighter::Party(0));
        hiro.next().map(|&(_, at)| at).unwrap()
    };
    let press = |game: &mut Game, button: Buttons| {
        game.update(button);
        game.update(Buttons::default());
    };
    let attack = next(&game);
    // Without spells: Attack, Defend, Use.
    press(
        &mut game,
        Buttons {
            down: true,
            ..Buttons::default()
        },
    );
    let defend = next(&game);
    assert!(defend < attack, "defending {defend}, attacking {attack}");
    assert_eq!(defend * 3, attack * 2, "not two thirds");
    // Confirming it, the same; B goes back to the commands.
    press(&mut game, A);
    assert_eq!(next(&game), defend, "not shown while confirming");
    press(&mut game, B);
    assert!(
        game.battle.as_ref().unwrap().commanding(),
        "B didn't go back"
    );
    press(&mut game, A);
    assert!(!game.battle.as_ref().unwrap().commanding());
    press(&mut game, A);
    assert_eq!(game.battle.as_ref().unwrap().message(), "", "said");
    assert_eq!(next(&game), defend, "not as shown");
}

#[test]
fn faster_fighters_get_more_turns() {
    let mut game = Game::with_map(Map::new(arena(0)), Point::new(46, 46));
    let _ = game.party.push(Stats::new(1));
    game.update(Buttons::default());
    gather(&mut game);
    let order = game.battle.as_ref().unwrap().turn_order(&game.party);
    let count = |f: Fighter| order.iter().filter(|&&(o, _)| o == f).count();
    let (rin, hiro, slime) = (
        count(Fighter::Party(1)),
        count(Fighter::Party(0)),
        count(Fighter::Enemy(0)),
    );
    assert!(
        rin >= hiro && hiro > slime,
        "Rin {rin}, Hiro {hiro}, slime {slime}"
    );
    // Each with how long from now it comes, in order.
    assert_eq!(order[0].1, 0);
    assert!(order.windows(2).all(|pair| pair[0].1 <= pair[1].1));
}

/// Losing brings up the load screen; New Game starts over.
#[test]
fn losing_brings_up_the_load_screen() {
    let mut game = fight(3);
    game.party[0].hp = 1;
    for _ in 0..2000 {
        if game.battle.is_none() {
            break;
        }
        game.update(A);
        game.update(Buttons::default());
    }
    assert!(game.battle.is_none(), "battle didn't end");
    assert!(game.slots.is_some(), "no load screen");
    game.update(Buttons::default());
    game.update(A); // New Game
    assert!(game.slots.is_none());
    crate::tests::through_the_start(&mut game);
    assert_eq!(game.player.feet(), Game::new().player.feet());
    assert_eq!(game.party[0].hp, Stats::new(0).hp);
}

/// Plays turns with `inputs` on the party's, until `done`.
fn fight_until(game: &mut Game, inputs: &[Buttons], done: impl Fn(&Game) -> bool) {
    for _ in 0..5000 {
        if done(game) {
            return;
        }
        if game.battle.as_ref().unwrap().commanding() {
            for &input in inputs {
                game.update(input);
                game.update(Buttons::default());
            }
        }
        game.update(Buttons::default());
    }
    panic!("never done");
}

/// Into battle with the bear, honey in the bag, and `cards` cards.
fn bear_with_honey(cards: u8) -> Game {
    bear_with_honey_from(cards, Dir::Right)
}

/// The same, coming to it from its `side`.
fn bear_with_honey_from(cards: u8, side: Dir) -> Game {
    let (from, walk) = match side {
        // From the bottom right, as far off as it reaches.
        Dir::Down => (
            Point::new(104, 120),
            Buttons {
                up: true,
                left: true,
                ..Buttons::default()
            },
        ),
        _ => (
            Point::new(136, 76),
            Buttons {
                left: true,
                ..Buttons::default()
            },
        ),
    };
    let mut game = Game::with_map(Map::new(&assets::FOREST), from);
    let honey = item_index("honey");
    (game.inventory[honey], game.inventory[assets::CARD_CASE]) = (2, 1);
    game.cards.set(0, cards);
    game.party[0].hp = game.party[0].max_hp / 2;
    for _ in 0..100 {
        if game.battle.is_some() {
            break;
        }
        game.update(walk);
    }
    assert!(game.battle.is_some(), "the bear didn't come");
    game
}

/// Gives the bear the honey: down past the party to it.
fn give_the_bear_honey(game: &mut Game) {
    let down = Buttons {
        down: true,
        ..Buttons::default()
    };
    let honey = item_index("honey");
    let had = game.inventory[honey];
    fight_until(game, &[UP, A, A, down, A], |game| game.battle.is_none());
    assert_eq!(game.inventory[honey], had - 1);
}

/// Honey for the bear in battle: for the party at first, as ever, but
/// it can go to the bear: it takes it, the battle's over, and its
/// card-game event has it sit down to a game of cards, then go in a
/// puff of smoke; it doesn't attack meanwhile, nor as it goes.
#[test]
fn honey_for_the_bear() {
    let mut game = bear_with_honey(5);
    let honey = item_index("honey");
    // Use, the honey: the hero eats it.
    fight_until(&mut game, &[UP, A, A, A], |game| game.inventory[honey] == 1);
    assert!(game.battle.is_some());
    give_the_bear_honey(&mut game);
    // Long past the moment after a battle when nobody attacks, trying
    // to walk away: the player stays for it.
    let stood = game.player.feet();
    let away = Buttons {
        right: true,
        ..Buttons::default()
    };
    for _ in 0..4 * TICKS_PER_SECOND {
        game.update(away);
    }
    assert!(game.battle.is_none(), "it attacked");
    assert_eq!(game.player.feet(), stood, "walked away");
    assert!(said(&mut game, 30).contains("licks the honey"));
    assert!(game.duel.is_some(), "no game of cards");
    // The game over, the bear goes in a puff of smoke, without a fight.
    game.end_duel(duel::Outcome::Won(None));
    let mut puffed = false;
    for i in 0..4 * TICKS_PER_SECOND {
        if game.dialogue.is_some() && i % 20 == 0 {
            game.update(A);
        }
        game.update(Buttons::default());
        puffed |= !game.puffs.is_empty();
        assert!(game.battle.is_none(), "it attacked");
    }
    let bear = game.npcs.iter().find(|n| n.def.name == "bear").unwrap();
    assert!(bear.hidden && puffed, "didn't go");
}

/// Coming to the bear from below, a bit further off, it plays all the
/// same.
#[test]
fn honey_for_the_bear_from_below() {
    let mut game = bear_with_honey_from(5, Dir::Down);
    give_the_bear_honey(&mut game);
    for _ in 0..5 {
        game.update(Buttons::default());
    }
    assert!(said(&mut game, 30).contains("licks the honey"));
    assert!(game.duel.is_some(), "no game of cards");
}

/// Without enough cards to play, the bear eats the honey and goes.
#[test]
fn honey_for_the_bear_without_cards() {
    let mut game = bear_with_honey(4);
    give_the_bear_honey(&mut game);
    for _ in 0..5 {
        game.update(Buttons::default());
    }
    assert!(said(&mut game, 30).contains("happy"));
    assert!(game.duel.is_none());
    let bear = game.npcs.iter().find(|n| n.def.name == "bear").unwrap();
    assert!(bear.hidden, "still there");
}

/// A scroll casts its spell at the monster chosen: its damage, whatever
/// the defense. Backing out of choosing keeps it.
#[test]
fn scrolls_cast_spells() {
    let snake = assets::MONSTERS.iter().position(|m| m.name == "Snake");
    let mut game = Game::with_map(Map::new(arena(snake.unwrap() as u16)), Point::new(16, 46));
    let scroll = assets::ITEM_IDS
        .iter()
        .position(|&id| id == "fire-scroll")
        .unwrap();
    game.inventory[scroll] = 1;
    game.party[0].defense = 999;
    let right = Buttons {
        right: true,
        ..Buttons::default()
    };
    let up = Buttons {
        up: true,
        ..Buttons::default()
    };
    let b = Buttons {
        b: true,
        ..Buttons::default()
    };
    while game.battle.is_none() {
        game.update(right);
    }
    game.battle.as_mut().unwrap().set_enemy_hp(0, 200);
    let hp = game.battle.as_ref().unwrap().enemy_hp(0);
    // Use, the scroll, back out, the scroll again, at the snake.
    fight_until(&mut game, &[up, A, A, b, A, A], |game| {
        game.battle.as_ref().unwrap().enemy_hp(0) < hp
    });
    let crate::items::Effect::Spell(_, damage) = assets::ITEMS[scroll].effect else {
        panic!("not a spell");
    };
    assert_eq!(game.battle.as_ref().unwrap().enemy_hp(0), hp - damage);
    assert_eq!(game.inventory[scroll], 0, "the scroll wasn't used up");
}

/// In a battle in the arena with `monster`, the party hard to hurt,
/// holding `scroll`, the monster sturdy enough to take it.
fn scroll_fight(monster: &str, scroll: &str) -> (Game, usize) {
    let kind = assets::MONSTERS.iter().position(|m| m.name == monster);
    let mut game = Game::with_map(Map::new(arena(kind.unwrap() as u16)), Point::new(16, 46));
    let scroll = assets::ITEM_IDS.iter().position(|&i| i == scroll).unwrap();
    game.inventory[scroll] = 1;
    game.party[0].defense = 999;
    let right = Buttons {
        right: true,
        ..Buttons::default()
    };
    while game.battle.is_none() {
        game.update(right);
    }
    let battle = game.battle.as_mut().unwrap();
    battle.set_enemy_hp(0, 200);
    battle.set_sure_statuses(true);
    (game, scroll)
}

const UP: Buttons = Buttons {
    up: true,
    ..PRESS_NONE
};
pub(crate) const PRESS_NONE: Buttons = Buttons {
    up: false,
    down: false,
    left: false,
    right: false,
    center: false,
    a: false,
    b: false,
    x: false,
    y: false,
    repeat: false,
};
/// Down to Defend, then confirm it.
const DEFEND: [Buttons; 3] = [
    Buttons {
        down: true,
        ..PRESS_NONE
    },
    A,
    A,
];

fn skill_index(id: &str) -> usize {
    assets::SKILL_IDS.iter().position(|&s| s == id).unwrap()
}

/// The Pan Flute in battle, first of the items once a song's learnt.
/// A song played right boosts everyone standing, half as much as a
/// dish: a quarter more attack. B puts it away, back to the items. A
/// note that begins no song loses the turn. The Lullaby puts the
/// monster to sleep for its next turn.
#[test]
fn songs_in_battle() {
    let mut game = fight(monster_index("Slime"));
    let hero = &mut game.party[0];
    (hero.max_hp, hero.hp, hero.defense) = (9999, 9999, 999);
    game.inventory[assets::PAN_FLUTE] = 1;
    let song = |id: &str| (assets::SONGS.iter().position(|s| s.event.ends_with(id))).unwrap();
    let (joy, lullaby) = (song(":joy"), song(":lullaby"));
    game.flags[usize::from(assets::SONGS[joy].flag)] = true;
    let battle = game.battle.as_mut().unwrap();
    battle.flute = true;
    battle.set_enemy_hp(0, 9999);
    let up = Buttons {
        up: true,
        ..PRESS_NONE
    };
    // Use, the last command; the flute, first of the items.
    let flute = |game: &mut Game| {
        fight_until(game, &[], |game| game.battle.as_ref().unwrap().commanding());
        press_all(game, &[up]);
        press_all(game, &[A]);
        press_all(game, &[A]);
        assert!(game.flute.is_some(), "no flute");
    };
    let note = |n: u8| {
        let mut b = PRESS_NONE;
        *[
            &mut b.down,
            &mut b.left,
            &mut b.right,
            &mut b.up,
            &mut b.a,
            &mut b.x,
            &mut b.y,
        ][usize::from(n)] = true;
        b
    };
    let play = |game: &mut Game, notes: &[u8]| {
        for &n in notes {
            press_all(game, &[note(n)]);
        }
        for _ in 0..2000 {
            if game.flute.is_none() {
                return;
            }
            game.update(PRESS_NONE);
        }
        panic!("the flute's still up");
    };
    let attack = game.battle.as_ref().unwrap().attack_now(0, &game.party);
    flute(&mut game);
    play(&mut game, assets::SONGS[joy].notes);
    let battle = game.battle.as_ref().unwrap();
    assert_eq!(battle.boost(0), Some(items::Boost::Power));
    assert_eq!(battle.attack_now(0, &game.party), attack + attack / 4);
    // Put away unplayed: back to the items, the turn still theirs.
    flute(&mut game);
    press_all(&mut game, &[B]);
    assert!(game.flute.is_none() && game.battle.as_ref().unwrap().in_items());
    // A wrong note: the turn's gone.
    press_all(&mut game, &[A]);
    assert!(game.flute.is_some(), "no flute");
    play(&mut game, &[0]);
    let battle = game.battle.as_ref().unwrap();
    assert!(
        !battle.in_items() && !battle.commanding(),
        "the turn's still theirs"
    );
    // The Lullaby, first of the two songs: the slime asleep, its turn
    // lost.
    game.flags[usize::from(assets::SONGS[lullaby].flag)] = true;
    flute(&mut game);
    press_all(&mut game, &[A]);
    play(&mut game, assets::SONGS[lullaby].notes);
    let asleep = Some(battle::Status::Sleep);
    assert_eq!(game.battle.as_ref().unwrap().status_of(0), asleep);
    let hp = game.party[0].hp;
    fight_until(&mut game, &DEFEND, |game| {
        game.battle.as_ref().unwrap().status_of(0).is_none()
    });
    fight_until(&mut game, &[], |game| {
        game.battle.as_ref().unwrap().commanding()
    });
    assert_eq!(game.party[0].hp, hp, "struck in its sleep");
}

/// Once Scan★'s look is all in, for a second, it shows what a monster
/// would take: one of them, the same each time in the fight; none
/// for monsters that take nothing.
#[test]
fn scan_star_shows_what_a_monster_would_take() {
    let star = skill_index("scan-star");
    let hint = |monster: &str| {
        let mut game = fight(monster_index(monster));
        let hero = &mut game.party[0];
        (hero.learnt[skill_index("scan")], hero.mp, hero.max_mp) = (2, 50, 50);
        (hero.hp, hero.max_hp) = (9999, 9999);
        let at = battle::skill_list(&game.party, 0)
            .iter()
            .position(|&(s, ..)| s == star);
        let down = Buttons {
            down: true,
            ..PRESS_NONE
        };
        let mut choose: std::vec::Vec<Buttons> = vec![down, A];
        choose.extend(std::iter::repeat_n(down, at.unwrap()));
        choose.push(A);
        fight_until(&mut game, &choose, |game| game.scan_hint.is_some());
        let shown = game.battle.as_ref().and_then(|b| b.hint());
        for _ in 0..HINT_TICKS {
            game.update(PRESS_NONE);
        }
        assert!(game.scan_hint.is_none(), "shown for more than a second");
        shown
    };
    let racoon = &assets::MONSTERS[usize::from(monster_index("Racoon"))];
    let (npc, item) = hint("Racoon").expect("nothing shown");
    assert_eq!(npc, 0);
    assert!(racoon.items.iter().any(|&(i, _)| usize::from(i) == item));
    assert_eq!(hint("Slime"), None);
}

/// Kagemaru's weak point is there unseen till Scan★: held, it shows,
/// in colour, to be struck, a blow to it hurting him five times over;
/// it takes MP each of its holder's turns, and chosen again lets go.
#[test]
fn scan_star_shows_a_weak_point() {
    let mut game = fight(monster_index("Kagemaru"));
    let (scan, star, fire) = (
        skill_index("scan"),
        skill_index("scan-star"),
        skill_index("fire"),
    );
    let hero = &mut game.party[0];
    (hero.learnt[scan], hero.learnt[fire], hero.mp, hero.max_mp) = (2, 1, 50, 50);
    (hero.hp, hero.max_hp, hero.attack) = (9999, 9999, 30);
    fn battle(game: &Game) -> &battle::Battle {
        game.battle.as_ref().unwrap()
    }
    let seen = |game: &Game| battle(game).look(Fighter::Enemy(1), &game.party).visible;
    let held = |game: &Game| game.scan_centre().is_some();
    assert_eq!(game.npcs.len(), 2, "no weak point came");
    assert!(!seen(&game), "the weak point seen without Scan★");
    let down = Buttons {
        down: true,
        ..PRESS_NONE
    };
    let right = Buttons {
        right: true,
        ..PRESS_NONE
    };
    let at = battle::skill_list(&game.party, 0)
        .iter()
        .position(|&(s, ..)| s == star);
    let mut choose: std::vec::Vec<Buttons> = vec![down, A];
    choose.extend(std::iter::repeat_n(down, at.expect("no Scan★ in battle")));
    choose.push(A);
    fight_until(&mut game, &choose, |game| game.party[0].mp < 50);
    assert!(seen(&game), "not seen with Scan★");
    assert!(game.scan_centre().is_some(), "no Scan★ look");
    // Struck: Kagemaru hurt five times what it took.
    let boss = battle(&game).enemy_hp(0);
    fight_until(&mut game, &[A, right, A], |game| {
        game.battle.as_ref().is_some_and(|b| b.enemy_hp(0) < boss)
    });
    let hit = boss - battle(&game).enemy_hp(0);
    assert!(hit >= 5 && hit.is_multiple_of(5), "{hit}");
    assert_eq!(
        battle(&game).enemy_hp(1),
        assets::MONSTERS[usize::from(monster_index("Weak Point"))].hp - hit / 5
    );
    // A spell passes on too.
    let (boss, weak) = (battle(&game).enemy_hp(0), battle(&game).enemy_hp(1));
    let at = battle::skill_list(&game.party, 0)
        .iter()
        .position(|&(s, ..)| s == fire);
    let mut cast: std::vec::Vec<Buttons> = vec![down, A];
    cast.extend(std::iter::repeat_n(down, at.expect("no Fire")));
    cast.extend([A, right, A]);
    fight_until(&mut game, &cast, |game| battle(game).enemy_hp(1) < weak);
    let taken = weak - battle(&game).enemy_hp(1);
    assert!(
        battle(&game).enemy_hp(0) <= boss - 5 * taken,
        "the spell not passed on"
    );
    // Chosen again, let go.
    fight_until(&mut game, &choose, |game| !held(game));
    assert!(!seen(&game), "seen, let go");
    // MP each of the holder's turns: out of it, it fades, unless a
    // blow made them let go first.
    game.party[0].mp = 50;
    fight_until(&mut game, &choose, held);
    game.party[0].mp = 1;
    fight_until(&mut game, &[], |game| !held(game));
    let lost = battle(&game).message().contains("loses focus");
    assert!(game.party[0].mp == 0 || lost, "no MP for holding it");
    // Kagemaru gone, his weak point goes with him.
    game.battle.as_mut().unwrap().set_enemy_hp(0, 1);
    fight_until(&mut game, &[A, A], |game| {
        game.battle
            .as_ref()
            .is_none_or(|b| b.enemy_hp(0) == 0 && b.enemy_hp(1) == 0)
    });
    assert!(game.battle.is_some(), "over before his weak point went");
    assert!(game.npcs[1].hidden, "his weak point still there");
}

/// A learnt spell from the Skill command, second of four: its MP, its
/// damage, no scroll used up, the caster's arms up till it's done; it
/// leans them towards its element.
#[test]
fn casting_a_learnt_spell() {
    let mut game = fight(0);
    let fire = skill_index("fire");
    game.party[0].learnt[fire] = 1;
    let mp = game.party[0].mp;
    let down = Buttons {
        down: true,
        ..PRESS_NONE
    };
    let hp = |game: &Game| game.battle.as_ref().map_or(0, |b| b.enemy_hp(0));
    let before = hp(&game);
    fight_until(&mut game, &[down, A, A, A], |game| game.party[0].mp < mp);
    // Arms up till it's done.
    let pose = |game: &Game| {
        (game.battle.as_ref().unwrap())
            .look(Fighter::Party(0), &game.party)
            .pose
    };
    assert_eq!(pose(&game), Pose::Cheer);
    for _ in 0..60 {
        game.update(Buttons::default());
    }
    assert_eq!(pose(&game), Pose::Stand, "still casting");
    assert_eq!(game.party[0].mp, mp - assets::SKILLS[fire].mp);
    assert!(hp(&game) < before, "the spell didn't land");
    // A little more at home in fire, a little less in ice.
    assert_eq!(game.party[0].affinity[..2], [11, -11]);
}

/// Won, the party cheers a moment and walks off; what it brought comes
/// in notes at the top, learning in one that lingers, the scroll
/// crumbling said with it.
#[test]
fn winning_ends_in_notes() {
    let mut game = fight(0);
    let (fury, scroll) = (skill_index("fury"), item_index("fury-scroll"));
    let hero = &mut game.party[0];
    hero.gear[Slot::Weapon as usize] = Some(item_index("bo-staff") as u16);
    let mut bag = [0; assets::ITEM_COUNT];
    bag[scroll] = 1;
    hero.socket(&mut bag, 0, Some(scroll));
    hero.scrolls[0].as_mut().unwrap().ap = (hero.needed(fury) - 1) as u16;
    hero.attack = 999;
    game.battle.as_mut().unwrap().set_steady(true);
    fight_until(&mut game, &[A, A], |game| {
        game.battle.as_ref().is_none_or(|b| b.result().is_some())
    });
    // Nothing pressed: the cheer's over in a moment.
    for _ in 0..TICKS_PER_SECOND + 2 {
        game.update(Buttons::default());
    }
    assert!(game.battle.is_none(), "still in the battle");
    // Holding a way cuts it short, walking off right away.
    let mut walked = fight(0);
    walked.party[0].attack = 999;
    walked.battle.as_mut().unwrap().set_steady(true);
    fight_until(&mut walked, &[A, A], |game| {
        game.battle.as_ref().is_none_or(|b| b.result().is_some())
    });
    let up = Buttons {
        up: true,
        ..PRESS_NONE
    };
    walked.update(up);
    assert!(walked.battle.is_none(), "cheering on");
    let at = walked.player.pos;
    walked.update(up);
    assert_ne!(walked.player.pos, at, "not walking off");
    let lines: Vec<(&str, bool)> = (game.notes.iter())
        .map(|n| match n {
            Note::Line(text, long, _) => (text.as_str(), *long),
            Note::Got(..) => ("a note of its own", false),
        })
        .collect();
    assert_eq!(lines.len(), 2, "{lines:?}");
    assert!(lines[0].0.starts_with("Got ") && !lines[0].1);
    let learnt = "Hero learnt Fury! ATK +3 The scroll crumbles away.";
    assert_eq!(lines[1], (learnt, true));
    // The spoils go first, the learning lingers.
    let width = game.view().width;
    for _ in 0..game.notes.front().unwrap().ticks(width) {
        game.update(Buttons::default());
    }
    assert!(matches!(game.notes.front(), Some(Note::Line(_, true, _))));
    assert!(game.notes.front().unwrap().ticks(width) >= LONG_NOTE_TICKS);
}

/// Winning teaches the scrolls in the party's weapons the monsters'
/// AP; one that's had enough is learnt, and crumbles.
#[test]
fn battles_teach_scrolls() {
    let mut game = fight(0);
    let (fury, scroll) = (skill_index("fury"), item_index("fury-scroll"));
    let hero = &mut game.party[0];
    hero.gear[Slot::Weapon as usize] = Some(item_index("bo-staff") as u16);
    let mut bag = [0; assets::ITEM_COUNT];
    bag[scroll] = 1;
    hero.socket(&mut bag, 0, Some(scroll));
    let ap = assets::MONSTERS[0].ap;
    hero.scrolls[0].as_mut().unwrap().ap = (hero.needed(fury) - 1) as u16;
    let attack = hero.attack;
    let mut said = std::string::String::new();
    for _ in 0..2000 {
        let Some(battle) = &game.battle else {
            break;
        };
        said += battle.message();
        said += &battle.result().unwrap_or_default();
        game.update(A);
        game.update(Buttons::default());
    }
    assert!(ap > 0 && said.contains(&format!("{ap} AP")), "{said}");
    assert!(said.contains("Hero learnt Fury! ATK +3"), "{said}");
    assert!(said.contains("crumbles"), "{said}");
    let hero = &game.party[0];
    assert_eq!((hero.learnt[fury], hero.scrolls[0]), (1, None));
    assert!(hero.attack > attack);
}

/// A bad scroll in the Lotus Charm is purified by all of a battle's AP
/// (no share with the weapon's): once it's had enough, the clean
/// scroll's in the bag, said so, and the charm's empty, its penalty
/// gone.
#[test]
fn battles_purify_the_charm() {
    let mut game = fight(0);
    let (charm, sloth, haste) = (
        item_index("lotus-charm"),
        item_index("sloth-scroll"),
        item_index("haste-scroll"),
    );
    let scroll = item_index("fury-scroll");
    let hero = &mut game.party[0];
    hero.gear[Slot::Weapon as usize] = Some(item_index("bo-staff") as u16);
    hero.gear[Slot::Accessory as usize] = Some(charm as u16);
    let speed = hero.get(Stat::Speed);
    let mut bag = [0; assets::ITEM_COUNT];
    (bag[sloth], bag[scroll]) = (1, 1);
    hero.socket(&mut bag, 0, Some(scroll));
    hero.purify(&mut bag, Some(sloth));
    assert_eq!(hero.get(Stat::Speed), speed - 3, "its penalty meanwhile");
    let ap = u32::from(assets::MONSTERS[0].ap);
    let needed = skills::purify_needed(sloth);
    hero.charm.as_mut().unwrap().ap = (needed - ap) as u16;
    let fury_ap = hero.scrolls[0].unwrap().ap;
    let mut said = std::string::String::new();
    for _ in 0..2000 {
        let Some(battle) = &game.battle else {
            break;
        };
        said += &battle.result().unwrap_or_default();
        game.update(A);
        game.update(Buttons::default());
    }
    assert!(
        said.contains("Sloth Scroll purified into Haste Scroll!"),
        "{said}"
    );
    let hero = &game.party[0];
    assert_eq!((hero.charm, game.inventory[haste]), (None, 1));
    assert_eq!(hero.get(Stat::Speed), speed);
    // The weapon's scroll had its share as if alone.
    assert_eq!(u32::from(hero.scrolls[0].unwrap().ap - fury_ap), ap);
}

/// Casts the scroll at the monster, then waits for it to land.
fn cast(game: &mut Game, scroll: usize) {
    fight_until(game, &[UP, A, A, A], |game| game.inventory[scroll] == 0);
    fight_until(game, &DEFEND, |game| {
        game.battle.as_ref().unwrap().casting().is_none()
    });
    for _ in 0..30 {
        game.update(Buttons::default());
    }
}

/// A scroll of a spell known already, in the weapon, masters it: what
/// its casts take off foes counts, no more than they had (more for an
/// overkill); once it's enough, after the battle, it's mastered and the
/// scroll crumbles.
#[test]
fn casting_masters_a_spell() {
    let fire = skill_index("fire");
    let fight = |ap: u16, slots: usize| {
        let (mut game, scroll) = scroll_fight("Snake", "fire-scroll");
        game.inventory[scroll] = slots as u8;
        let hero = &mut game.party[0];
        hero.learnt[fire] = 1;
        (hero.mp, hero.max_mp) = (99, 99);
        hero.gear[crate::items::Slot::Weapon as usize] = Some(item_index("bo-staff") as u16);
        for n in 0..slots {
            hero.socket(&mut game.inventory, n, Some(scroll));
            hero.scrolls[n].as_mut().unwrap().ap = ap;
        }
        game.battle.as_mut().unwrap().set_enemy_hp(0, 10);
        let (mut said, mut overkill) = (std::string::String::new(), false);
        // Skill, Fire, at the snake.
        let fire_at_it = [DEFEND[0], A, A, A];
        for _ in 0..3000 {
            let Some(battle) = &game.battle else {
                break;
            };
            said += &battle.result().unwrap_or_default();
            overkill |= battle.overkilled(0);
            if battle.commanding() {
                for &input in &fire_at_it {
                    game.update(input);
                    game.update(Buttons::default());
                }
            } else {
                game.update(A);
            }
            game.update(Buttons::default());
        }
        (game, said, overkill)
    };
    let (game, said, overkill) = fight(0, 1);
    let hero = &game.party[0];
    // The snake's 10 HP left, more if Fire did enough of its max HP.
    let hp = if overkill {
        10 * battle::OVERKILL_BONUS / 100
    } else {
        10
    };
    assert_eq!(hero.mastering(0).map(|(_, p)| p.ap), Some(hp), "{said}");
    assert!(!said.contains("mastered"), "{said}");
    let needed = assets::SKILLS[fire].master.unwrap().points();
    let (game, said, _) = fight(needed - 5, 1);
    let hero = &game.party[0];
    assert!(said.contains("Hero mastered Fire!"), "{said}");
    assert!(said.contains("The scroll crumbles away."), "{said}");
    assert_eq!((hero.learnt[fire], hero.scrolls[0]), (2, None));
    // Two of them, together: both used up.
    let (game, said, _) = fight(needed / 2 - 3, 2);
    assert!(said.contains("Both scrolls crumble away."), "{said}");
    assert_eq!(game.party[0].scrolls, [None; crate::skills::MAX_SLOTS]);
}

/// Mastered beside its plain one: Fire round the foe aimed at, every
/// one there hit; Care healing everyone.
#[test]
fn mastered_spells_reach_more() {
    let mut game = cyclops_hall();
    let _ = game.party.push(Stats::new(1));
    let (fire, care) = (skill_index("fire"), skill_index("heal"));
    for stats in game.party.iter_mut() {
        (stats.max_hp, stats.hp, stats.max_mp, stats.mp) = (9999, 9999, 99, 99);
    }
    game.party[0].learnt[fire] = 2;
    game.party[1].learnt[care] = 2;
    for _ in 0..400 {
        if game.battle.as_ref().is_some_and(|b| b.commanding()) {
            break;
        }
        let up = game.battle.is_none();
        game.update(Buttons {
            up,
            ..Buttons::default()
        });
    }
    let foes = game.battle.as_ref().unwrap().enemy_count();
    for e in 0..foes {
        game.battle.as_mut().unwrap().set_enemy_hp(e, 999);
    }
    let press = |game: &mut Game, button: Buttons| {
        game.update(button);
        game.update(Buttons::default());
    };
    let down = Buttons {
        down: true,
        ..Buttons::default()
    };
    let right = Buttons {
        right: true,
        ..Buttons::default()
    };
    let mut done = [false; 2];
    for _ in 0..6 {
        if done == [true; 2] {
            break;
        }
        let battle = game.battle.as_ref().unwrap();
        let Fighter::Party(m) = battle.turn_and_wait(0).0 else {
            panic!("a monster's turn");
        };
        done[m] = true;
        let star = skill_index(if m == 0 { "fire*" } else { "heal*" });
        let list: Vec<usize> = battle::skill_list(&game.party, m)
            .iter()
            .map(|&(s, ..)| s)
            .collect();
        let at = list
            .iter()
            .position(|&s| s == star)
            .expect("no starred one");
        press(&mut game, down);
        press(&mut game, A);
        for _ in 0..at {
            press(&mut game, down);
        }
        if m == 1 {
            // Everyone, hurt.
            game.party[0].hp = 100;
            game.party[1].hp = 200;
            press(&mut game, A);
            press(&mut game, A);
            for _ in 0..60 {
                game.update(Buttons::default());
            }
            assert!(
                game.party[0].hp > 100 && game.party[1].hp > 200,
                "not everyone healed"
            );
        } else {
            press(&mut game, A);
            let aimed = |game: &Game| game.battle.as_ref().unwrap().aimed_now(&game.party);
            let most = (0..foes)
                .map(|_| {
                    let now = aimed(&game);
                    press(&mut game, right);
                    now
                })
                .max_by_key(|m| m.count_ones())
                .unwrap();
            assert!(most.count_ones() >= 2, "reaches one at most");
            while aimed(&game) != most {
                press(&mut game, right);
            }
            press(&mut game, A);
            for _ in 0..80 {
                game.update(Buttons::default());
            }
            // The Cyclops is immune to fire: no telling if it was hit.
            let battle = game.battle.as_ref().unwrap();
            for e in (0..foes).filter(|&e| battle.enemy_name(e) != "Cyclops") {
                assert_eq!(battle.enemy_hp(e) < 999, most & 1 << e != 0, "monster {e}");
            }
        }
        for _ in 0..400 {
            if game.battle.as_ref().unwrap().commanding() {
                break;
            }
            game.update(Buttons::default());
        }
    }
    assert_eq!(done, [true; 2], "both didn't get a turn");
}

/// A strike lands as often as the striker's luck in a hundred of the
/// target's, within MIN_HIT and MAX_HIT.
#[test]
fn luck_decides_what_lands() {
    let (mut game, _) = scroll_fight("Snake", "rock-scroll");
    let battle = game.battle.as_mut().unwrap();
    battle.set_steady(false);
    let (you, it) = (battle::Fighter::Party(0), battle::Fighter::Enemy(0));
    let lands = |battle: &mut battle::Battle, who, target| {
        (0..1000)
            .filter(|_| battle.lands(who, target, &game.party))
            .count()
    };
    let near = |n: usize, chance: u32| n.abs_diff(chance as usize * 10) < 50;
    // As lucky: as likely as can be.
    assert!(near(lands(battle, you, it), battle::MAX_HIT));
    let lucky = Box::leak(Box::new(crate::battle::MonsterDef {
        luck: 40,
        ..assets::MONSTERS[0]
    }));
    battle.set_def(0, lucky);
    // Four times luckier: hard to hit, and it hardly misses.
    assert!(near(lands(battle, you, it), battle::MIN_HIT));
    assert!(near(lands(battle, it, you), battle::MAX_HIT));
}

/// Monsters' HP at the start and spells' damage vary by SPREAD in a
/// hundred, either way.
#[test]
fn hp_and_damage_vary_a_little() {
    let (mut game, _) = scroll_fight("Snake", "rock-scroll");
    let battle = game.battle.as_mut().unwrap();
    battle.set_steady(false);
    let spread: Vec<u16> = (0..1000).map(|_| battle.spread(100)).collect();
    let (low, high) = (100 - battle::SPREAD as u16, 100 + battle::SPREAD as u16);
    assert!(spread.iter().all(|n| (low..=high).contains(n)));
    assert!(spread.contains(&low) && spread.contains(&high));
    assert_eq!(battle.spread(1), 1, "at least 1");
}

/// A spell's status sticks only now and then, more often when its
/// caster has mastered it.
#[test]
fn statuses_stick_now_and_then() {
    let (mut game, _) = scroll_fight("Snake", "rock-scroll");
    let battle = game.battle.as_mut().unwrap();
    // The sure statuses of a scroll fight aside.
    battle.set_sure_statuses(false);
    let mut sticks = |mastered| (0..1000).filter(|_| battle.status_sticks(mastered)).count();
    let (plain, mastered) = (sticks(false), sticks(true));
    let near = |n: usize, chance: u32| n.abs_diff(chance as usize * 10) < 60;
    assert!(near(plain, battle::STATUS_CHANCE), "{plain} in 1000");
    assert!(
        near(mastered, battle::STATUS_CHANCE_MASTERED),
        "{mastered} in 1000"
    );
}

/// A rock scroll stuns: the monster loses its next turn, then it's
/// over.
#[test]
fn a_rock_scroll_stuns() {
    let (mut game, scroll) = scroll_fight("Snake", "rock-scroll");
    cast(&mut game, scroll);
    let status = |game: &Game| game.battle.as_ref().unwrap().status_of(0);
    assert_eq!(status(&game), Some(battle::Status::Stun));
    let hp = game.party[0].hp;
    fight_until(&mut game, &DEFEND, |game| status(game).is_none());
    assert_eq!(game.party[0].hp, hp, "hit while stunned");
}

/// Elements: what a monster is immune to does nothing, what it absorbs
/// heals it, and no status sticks then, nor to a boss.
#[test]
fn elements_and_statuses() {
    // The Flam absorbs fire.
    let (mut game, scroll) = scroll_fight("Flam", "fire-scroll");
    game.battle.as_mut().unwrap().set_enemy_hp(0, 10);
    cast(&mut game, scroll);
    let battle = game.battle.as_ref().unwrap();
    assert!(battle.enemy_hp(0) > 10, "not healed");
    assert_eq!(battle.status_of(0), None);
    // The Skull is immune to ice, so fire does it twice the damage.
    let (mut game, scroll) = scroll_fight("Skull", "ice-scroll");
    let hp = game.battle.as_ref().unwrap().enemy_hp(0);
    cast(&mut game, scroll);
    assert_eq!(game.battle.as_ref().unwrap().enemy_hp(0), hp);
    let (mut game, scroll) = scroll_fight("Skull", "fire-scroll");
    game.battle.as_mut().unwrap().set_enemy_hp(0, 200);
    cast(&mut game, scroll);
    let battle = game.battle.as_ref().unwrap();
    assert_eq!(battle.enemy_hp(0), 200 - 100);
    assert_eq!(battle.status_of(0), Some(battle::Status::Burn));
    // Burning, a tenth of its HP at each of its turns.
    let hp = |game: &Game| game.battle.as_ref().unwrap().enemy_hp(0);
    fight_until(&mut game, &DEFEND, |game| hp(game) < 100);
    assert_eq!(hp(&game), 100 - 6);
    // Slime3 absorbs ice: fire, three times. A boss: no status.
    let (mut game, scroll) = scroll_fight("Slime3", "fire-scroll");
    let hp = game.battle.as_ref().unwrap().enemy_hp(0);
    cast(&mut game, scroll);
    let battle = game.battle.as_ref().unwrap();
    assert_eq!(battle.enemy_hp(0), hp - 150);
    assert_eq!(battle.status_of(0), None, "a status on a boss");
}

/// A monster can use a scroll on the party: its spell, and which it
/// is, shown.
#[test]
fn monsters_cast_scrolls() {
    let (mut game, _) = scroll_fight("Snake", "rock-scroll");
    let rock = assets::ITEM_IDS
        .iter()
        .position(|&i| i == "rock-scroll")
        .unwrap() as u16;
    let ops: &'static [crate::npc::Op] =
        Box::leak(Box::new([crate::npc::Op::Cast(rock), crate::npc::Op::End]));
    let caster = Box::leak(Box::new(crate::battle::MonsterDef {
        ops,
        turn: Some(0),
        ..assets::MONSTERS[0]
    }));
    game.battle.as_mut().unwrap().set_def(0, caster);
    let hp = game.party[0].hp;
    fight_until(&mut game, &DEFEND, |game| {
        game.battle.as_ref().unwrap().casting().is_some()
    });
    assert_eq!(
        game.battle.as_ref().unwrap().casting(),
        Some(usize::from(rock))
    );
    fight_until(&mut game, &DEFEND, |game| game.party[0].hp < hp);
    assert_eq!(game.party[0].hp, hp.saturating_sub(55));
}

/// Something that heals all, in battle: no one to choose, everyone
/// gets it.
#[test]
fn heal_all_in_battle() {
    let mut game = Game::with_map(Map::new(arena(0)), Point::new(16, 46));
    let _ = game.party.push(Stats::new(1));
    let medipack = assets::ITEMS
        .iter()
        .position(|item| matches!(item.effect, crate::items::Effect::HealAll(_)))
        .unwrap();
    game.inventory[medipack] = 1;
    for stats in &mut game.party {
        (stats.hp, stats.defense) = (1, 999);
    }
    let right = Buttons {
        right: true,
        ..Buttons::default()
    };
    let up = Buttons {
        up: true,
        ..Buttons::default()
    };
    while game.battle.is_none() {
        game.update(right);
    }
    // Use, the roast meat: everyone pointed at, nothing yet; back to
    // the picker; the roast meat again, confirmed.
    let b = Buttons {
        b: true,
        ..Buttons::default()
    };
    fight_until(&mut game, &[up, A, A], |game| {
        game.battle.as_ref().unwrap().choosing_item()
    });
    let hp = |game: &Game| game.party.iter().map(|s| s.hp).collect::<Vec<_>>();
    let before = hp(&game);
    for _ in 0..30 {
        game.update(Buttons::default());
    }
    assert_eq!(hp(&game), before, "healed unconfirmed");
    for input in [b, A, A] {
        game.update(input);
        game.update(Buttons::default());
    }
    fight_until(&mut game, &[up, A, A, A], |game| {
        game.party.iter().all(|s| s.hp > 1)
    });
    assert_eq!(game.inventory[medipack], 0);
}

/// MP back in battle rises over the head in blue, as in Chrono
/// Trigger: a number of its own, not healing's green.
#[test]
fn mp_back_in_battle_shows_blue() {
    let water = item_index("spring-water");
    let mut game = Game::with_map(Map::new(arena(0)), Point::new(16, 46));
    let hero = &mut game.party[0];
    (hero.max_hp, hero.hp, hero.defense) = (999, 999, 999);
    (hero.max_mp, hero.mp) = (50, 1);
    game.inventory[water] = 1;
    while game.battle.is_none() {
        game.update(Buttons {
            right: true,
            ..Buttons::default()
        });
    }
    fight_until(&mut game, &[UP, A, A, A], |game| game.inventory[water] == 0);
    let [hp, _, mp, _] = game.battle.as_ref().unwrap().numbers();
    assert_eq!((hp, mp), (vec![], vec![10]));
    assert_eq!(game.party[0].mp, 11);
}

/// Sap, an ice spell, takes MP from whoever in the party has most, no
/// more than they have, the number white with "MP".
#[test]
fn sap_takes_mp() {
    let (mut game, _) = scroll_fight("Snake", "rock-scroll");
    let _ = game.party.push(Stats::new(1));
    let ops: &'static [crate::npc::Op] =
        Box::leak(Box::new([crate::npc::Op::Sap(3), crate::npc::Op::End]));
    let sapper = Box::leak(Box::new(crate::battle::MonsterDef {
        ops,
        turn: Some(0),
        ..assets::MONSTERS[0]
    }));
    game.battle.as_mut().unwrap().set_def(0, sapper);
    for stats in game.party.iter_mut() {
        (stats.max_hp, stats.hp, stats.defense) = (999, 999, 999);
    }
    (game.party[0].mp, game.party[1].mp) = (2, 10);
    fight_until(&mut game, &DEFEND, |game| game.party[1].mp < 10);
    assert_eq!((game.party[0].mp, game.party[1].mp), (2, 7));
    (game.party[0].mp, game.party[1].mp) = (2, 1);
    fight_until(&mut game, &DEFEND, |game| game.party[0].mp < 2);
    assert_eq!((game.party[0].mp, game.party[1].mp), (0, 1));
    let [hp, _, _, lost] = game.battle.as_ref().unwrap().numbers();
    assert!(hp.is_empty() && lost.ends_with(&[2]), "{lost:?}");
}

/// A dish only heals outside battle; in battle it's eaten for its
/// boost even at full HP. Haste brings turns twice as often, Regen
/// heals at each turn, and a boost wears off after a few turns.
#[test]
fn dishes_boost_in_battle() {
    let item = |id: &str| assets::ITEM_IDS.iter().position(|&i| i == id).unwrap();
    let (sushi, stew) = (item("sushi"), item("veggie-stew"));
    let mut game = crate::npc_tests::open_ground();
    game.inventory[sushi] = 1;
    game.party[0].hp = game.party[0].max_hp;
    let said = game.party[0].use_item(&mut game.inventory, sushi);
    assert_eq!((said.as_str(), game.inventory[sushi]), ("HP is full.", 1));

    let mut game = Game::with_map(Map::new(arena(0)), Point::new(16, 46));
    let hero = &mut game.party[0];
    (hero.max_hp, hero.hp, hero.defense) = (999, 999, 999);
    game.inventory[sushi] = 1;
    let right = Buttons {
        right: true,
        ..Buttons::default()
    };
    let up = Buttons {
        up: true,
        ..Buttons::default()
    };
    while game.battle.is_none() {
        game.update(right);
    }
    let delay = game.battle.as_ref().unwrap().delay_of(0, &game.party);
    let boost = |game: &Game| game.battle.as_ref().unwrap().boost(0);
    fight_until(&mut game, &[up, A, A, A], |game| boost(game).is_some());
    assert_eq!(boost(&game), Some(items::Boost::Haste));
    assert_eq!(game.inventory[sushi], 0, "not eaten");
    // At full HP, the 80 it gives still shows.
    assert!(game.battle.as_ref().unwrap().numbers()[0].contains(&80));
    let battle = game.battle.as_ref().unwrap();
    assert_eq!(battle.delay_of(0, &game.party), delay / 2);
    assert!(battle.message().contains("Haste"), "{}", battle.message());
    fight_until(&mut game, &DEFEND, |game| boost(game).is_none());
    // Regen: a tenth back at the next turn.
    game.inventory[stew] = 1;
    game.party[0].hp = 500;
    fight_until(&mut game, &[up, A, A, A], |game| boost(game).is_some());
    let fed = game.party[0].hp;
    assert!(fed >= 590, "{fed}");
    fight_until(&mut game, &[], |game| {
        !game.battle.as_ref().unwrap().commanding()
    });
    fight_until(&mut game, &[], |game| {
        game.battle.as_ref().unwrap().commanding()
    });
    assert!(
        game.party[0].hp >= fed + 90,
        "{} after {fed}",
        game.party[0].hp
    );
}

/// A golden dish eaten in battle: the stat for good, and the turn.
#[test]
fn golden_dishes_in_battle() {
    let sushi = assets::ITEM_IDS
        .iter()
        .position(|&i| i == "gold-sushi")
        .unwrap();
    let mut game = Game::with_map(Map::new(arena(0)), Point::new(16, 46));
    let hero = &mut game.party[0];
    (hero.max_hp, hero.hp, hero.defense) = (999, 999, 999);
    let attack = hero.attack;
    game.inventory[sushi] = 1;
    let right = Buttons {
        right: true,
        ..Buttons::default()
    };
    let up = Buttons {
        up: true,
        ..Buttons::default()
    };
    while game.battle.is_none() {
        game.update(right);
    }
    fight_until(&mut game, &[up, A, A, A], |game| game.inventory[sushi] == 0);
    assert_eq!(game.party[0].attack, attack + 1);
    let battle = game.battle.as_ref().unwrap();
    assert!(battle.message().contains("ATK +1"), "{}", battle.message());
    assert!(!battle.commanding(), "the turn's still on");
}

/// A favorite food heals half as much again.
#[test]
fn favorite_food_heals_more() {
    let mut game = crate::npc_tests::open_ground();
    let okonomiyaki = assets::ITEM_IDS.iter().position(|&i| i == "okonomiyaki");
    let okonomiyaki = okonomiyaki.unwrap();
    let hero = &mut game.party[0];
    (hero.max_hp, hero.hp) = (200, 10);
    assert!(hero.loves(okonomiyaki));
    assert_eq!(hero.effect_of(okonomiyaki), Some(("HP", 10, 70)));
    game.inventory[okonomiyaki] = 1;
    let said = game.party[0].use_item(&mut game.inventory, okonomiyaki);
    assert_eq!(said.as_str(), "Loves it! +60 HP");
}

/// Defending, twice the defense until the next turn: a slime's bites
/// go from a few HP to one each.
#[test]
fn defending_halves_the_bites() {
    let mut game = Game::with_map(Map::new(arena(0)), Point::new(16, 46));
    let hero = &mut game.party[0];
    // A slime bites for 8 to 12, less half the defense: 2 to 6 HP, 1
    // when defending.
    (hero.max_hp, hero.hp, hero.defense) = (999, 999, 12);
    let right = Buttons {
        right: true,
        ..Buttons::default()
    };
    let down = Buttons {
        down: true,
        ..Buttons::default()
    };
    while game.battle.is_none() {
        game.update(right);
    }
    fight_until(&mut game, &[down, A, A], |game| game.party[0].hp <= 996);
    assert_eq!(game.party[0].hp, 996, "bitten hard while defending");
}

/// Cards monsters leave come in only with the Cards item.
#[test]
fn monsters_leave_cards_for_the_case() {
    static OPS: [crate::npc::Op; 2] = [
        crate::npc::Op::DropCard {
            card: 0,
            chance: 100,
        },
        crate::npc::Op::End,
    ];
    for case in [0, 1] {
        let mut game = Game::with_map(Map::new(arena(0)), Point::new(16, 46));
        game.inventory[assets::CARD_CASE] = case;
        (game.party[0].attack, game.party[0].defense) = (999, 999);
        let right = Buttons {
            right: true,
            ..Buttons::default()
        };
        while game.battle.is_none() {
            game.update(right);
        }
        let dropper = Box::leak(Box::new(crate::battle::MonsterDef {
            ops: &OPS,
            dead: Some(0),
            ..assets::MONSTERS[0]
        }));
        game.battle.as_mut().unwrap().set_def(0, dropper);
        for _ in 0..2000 {
            if game.battle.is_none() {
                break;
            }
            game.update(A);
            game.update(Buttons::default());
        }
        assert!(game.battle.is_none(), "still fighting");
        assert_eq!(game.cards.count(0), case, "with {case} cases");
    }
}

/// A monster can heal everyone hurt on its side at once.
#[test]
fn monsters_heal_all() {
    let mut game = cyclops_hall();
    game.party[0].defense = 999;
    let up = Buttons {
        up: true,
        ..Buttons::default()
    };
    let down = Buttons {
        down: true,
        ..Buttons::default()
    };
    for _ in 0..200 {
        if game.battle.is_some() {
            break;
        }
        game.update(up);
    }
    // The Cyclops heals all, its two Flams hurt.
    static OPS: [crate::npc::Op; 2] = [crate::npc::Op::HealAllies(10), crate::npc::Op::Attack];
    let cyclops = assets::MONSTERS.iter().position(|m| m.name == "Cyclops");
    let healer = Box::leak(Box::new(crate::battle::MonsterDef {
        ops: &OPS,
        turn: Some(0),
        attacked: None,
        ..assets::MONSTERS[cyclops.unwrap()]
    }));
    let battle = game.battle.as_mut().unwrap();
    battle.set_def(0, healer);
    battle.set_enemy_hp(1, 1);
    battle.set_enemy_hp(2, 1);
    let hp = |game: &Game, e| game.battle.as_ref().unwrap().enemy_hp(e);
    // Defend until it does.
    fight_until(&mut game, &[down, A, A], |game| hp(game, 1) > 1);
    assert_eq!((hp(&game, 1), hp(&game, 2)), (11, 11));
}

/// A monster heals a hurt one of its side, itself too.
#[test]
fn monsters_heal() {
    let mut game = Game::with_map(Map::new(arena(0)), Point::new(16, 46));
    game.party[0].defense = 999;
    game.party[0].attack = 1;
    let right = Buttons {
        right: true,
        ..Buttons::default()
    };
    while game.battle.is_none() {
        game.update(right);
    }
    static OPS: [crate::npc::Op; 2] = [crate::npc::Op::HealAlly(10), crate::npc::Op::Attack];
    let healer = Box::leak(Box::new(crate::battle::MonsterDef {
        ops: &OPS,
        turn: Some(0),
        ..assets::MONSTERS[0]
    }));
    game.battle.as_mut().unwrap().set_def(0, healer);
    let full = assets::MONSTERS[0].hp;
    let hp = |game: &Game| game.battle.as_ref().unwrap().enemy_hp(0);
    // Struck for 1, it heals itself back to full.
    fight_until(&mut game, &[A, A], |game| hp(game) < full);
    fight_until(&mut game, &[], |game| hp(game) == full);
}

#[test]
fn a_smoke_bomb_gives_a_moment_to_leave() {
    let up = Buttons {
        up: true,
        ..Buttons::default()
    };
    let right = Buttons {
        right: true,
        ..Buttons::default()
    };
    let none = Buttons::default();
    // Walk into the monster from the left.
    let mut game = Game::with_map(Map::new(arena(0)), Point::new(16, 46));
    let bomb = assets::ITEM_IDS
        .iter()
        .position(|&id| id == "smoke-bomb")
        .unwrap();
    game.inventory[bomb] = 1;
    for _ in 0..100 {
        if game.battle.is_some() {
            break;
        }
        game.update(right);
    }
    let start = game.player.feet();
    // Use, the smoke bomb, confirmed: always works.
    for _ in 0..200 {
        if game.battle.as_ref().unwrap().commanding() {
            for input in [up, none, A, none, A, none, A] {
                game.update(input);
            }
        }
        game.update(none);
        if game.battle.is_none() {
            break;
        }
    }
    assert!(game.battle.is_none(), "never got away");
    assert_eq!(game.inventory[bomb], 0, "the smoke bomb wasn't used up");
    // Ran back the way they came, and no new battle for now even when
    // walking right back.
    assert!(game.player.feet().x < start.x - 16);
    assert_eq!(game.player.dir, Dir::Left);
    for _ in 0..20 {
        game.update(right);
    }
    assert!(game.battle.is_none());
    assert!(!game.npcs[0].hidden);
}
