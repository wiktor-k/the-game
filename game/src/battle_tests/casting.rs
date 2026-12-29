//! What the party's skills do: spells and what they leave, techniques and
//! doubles, Steal, Scan, Card, songs; and learning and mastering them.

use super::*;
use defs::{Duet, Kind, Spread};

/// Steal takes what a monster has, rarest first, each its chance (by
/// default what it may drop, never what it always does), off its list:
/// once that's empty there's nothing to steal.
#[test]
fn stealing_from_a_monster() {
    for def in assets::MONSTERS {
        assert!(def.steals.iter().all(|&(_, n)| n < 100), "{}", def.name);
        assert!(def.steals.is_sorted_by_key(|&(_, n)| n), "{}", def.name);
    }
    let mut game = fight(monster("Slime"));
    let battle = game.battle.as_mut().unwrap();
    let list = battle.steal_list(0).to_vec();
    assert!(!list.is_empty(), "the slime has something");
    let [steal, _] = battle.scan_loot(0);
    for &(item, _) in &list {
        assert!(steal.contains(ITEMS[usize::from(item)].name), "{steal}");
    }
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
    // Scan has nothing to steal any more, but what it drops.
    let [steal, drops] = battle.scan_loot(0);
    assert!(steal.is_empty() && drops.starts_with("Drops: "), "{drops}");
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
    let mut game = fight(monster("Slime"));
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
    let steal_it = [Y, A, A];
    fight_until(&mut game, &steal_it, |game| {
        game.battle.as_ref().unwrap().steal_list(0).len() < list.len()
    });
    let left = game.battle.as_ref().unwrap().steal_list(0).to_vec();
    let (_, chance) = *list.iter().find(|item| !left.contains(item)).unwrap();
    let progress = game.party[0].mastering(0).map(|(_, p)| p.ap);
    assert_eq!(progress, Some(u32::from(battle::steal_practice(chance))));
    assert_eq!([5, 20, 95, 100].map(battle::steal_practice), [10, 8, 1, 1]);
}

/// Scan at a foe shows it till A; mastered, the same: Scan★, beside
/// it then, is for the map.
#[test]
fn scan_sees_into_foes() {
    let scan = skill_index("scan");
    for learnt in [1, 2] {
        let mut game = Game::with_map(
            Map::new(arena_of(&["Slime", "Slime", "Bat"].map(monster))),
            Point::new(46, 46),
        );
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

/// A Mirror, from the Skill command, sends a monster's spells back at
/// it, for a few of its turns.
#[test]
fn a_mirror_sends_spells_back() {
    let mut game = fight(monster("Slime"));
    let hero = &mut game.party[0];
    hero.learnt[skill_index("mirror")] = 1;
    (hero.mp, hero.max_mp, hero.hp, hero.max_hp) = (99, 99, 999, 999);
    let caster = Box::leak(Box::new(crate::battle::MonsterDef {
        ops: vec![uses("rock"), crate::npc::Op::End].leak(),
        turn: Some(0),
        dead: None,
        ..*kind_of(monster("Slime"))
    }));
    let fighting = game.battle.as_mut().unwrap();
    fighting.set_def(0, caster);
    fighting.set_enemy_hp(0, 999);
    fn battle(game: &Game) -> &battle::Battle {
        game.battle.as_ref().unwrap()
    }
    fight_until(&mut game, &[Y, A, A], |game| battle(game).mirror(0) > 0);
    assert_eq!(battle(&game).mirror(0), 3);
    // Defending from now on.
    fight_until(&mut game, &DEFEND, |game| battle(game).enemy_hp(0) < 999);
    assert_eq!(game.party[0].hp, 999, "not reflected");
    assert_eq!(battle(&game).message(), "", "said");
    fight_until(&mut game, &DEFEND, |game| battle(game).mirror(0) == 0);
    fight_until(&mut game, &DEFEND, |game| game.party[0].hp < 999);
}

/// Healing cast at one of the party behind a Mirror heals the caster;
/// their own goes through.
/// A monster's Mirror turns the party's spell back: a shield rises on
/// it first, then the spell plays on the caster, who loses HP then.
#[test]
fn a_monsters_mirror_shows_the_spell_coming_back() {
    let mut game = fight(monster("Slime"));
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

#[test]
fn a_mirror_sends_healing_back() {
    let mut game = Game::with_map(Map::new(arena(monster("Slime"))), Point::new(16, 46));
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
    let mut game = Game::with_map(Map::new(arena(monster("Slime"))), Point::new(16, 46));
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
    let left = 50 - assets::SKILLS[sap].mp;
    assert_eq!(game.party[0].mp, left);
    for _ in 0..60 {
        if game.party[0].mp > left {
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
    assert_eq!(battle.boost(Fighter::Party(1)), Some(items::Boost::Haste));
    battle.try_cast(party, 1, mirror, battle::Fighter::Party(1));
    battle.try_cast(party, 0, haste, them);
    assert_eq!(
        battle.boost(Fighter::Party(0)),
        Some(items::Boost::Haste),
        "bounced"
    );
}

/// A battle with the slime where the hero knows Card, `learnt` so far,
/// and has the Cards, waiting for the hero's command.
fn card_fight(learnt: u8) -> Game {
    let mut game = fight(monster("Slime"));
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
    press_all(&mut game, &[Y, A, A]);
    let cost = assets::SKILLS[skill_index("card")].mp;
    assert_eq!(game.party[0].mp, 20 - cost);
    let got = format!("Got {} card!", assets::CARDS[slime_card()].name);
    assert_eq!(battle_says(&mut game), got);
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
    press_all(&mut game, &[Y, A, A]);
    assert_eq!(battle_says(&mut game), "It slips free!");
    let battle = game.battle.as_ref().unwrap();
    assert!(!battle.commanding() && battle.enemy_hp(0) > 0);

    let mut game = card_fight(1);
    game.battle.as_mut().unwrap().cards = false;
    press_all(&mut game, &[Y, A]);
    assert!(game.battle.as_ref().unwrap().choosing_skill());
    assert_eq!(game.party[0].mp, 20);

    let mut game = card_fight(1);
    let cyclops = kind_of(monster("Cyclops"));
    game.battle.as_mut().unwrap().set_def(0, cyclops);
    press_all(&mut game, &[Y, A, A]);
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
    let becomes = assets::CARDS[slime].becomes.map(usize::from);
    game.cards.set(slime, 1);
    let cost = assets::SKILLS[star].mp;
    for item in becomes {
        game.inventory[item] = 0;
    }
    let to_star: Vec<Buttons> = [Y].into_iter().chain([DOWN].repeat(row)).collect();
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
    assert!(becomes.iter().all(|&item| game.inventory[item] > 0));
    assert_eq!(game.party[0].mp, 20 - cost);
    let battle = game.battle.as_ref().unwrap();
    assert_eq!(battle.message(), format!("Got {}.", case::yields(slime)));
    assert!(!battle.commanding() && !battle.choosing_skill());
}

/// Card★ from the menu: the cards over it, a card for its items and
/// 1 MP each time; B back to the menu.
#[test]
fn card_star_from_the_menu() {
    let mut game = crate::fixtures::room();
    game.party[0].learnt[skill_index("card")] = 2;
    let star = skill_index("card-star");
    let cost = assets::SKILLS[star].mp;
    game.party[0].mp = 2 * cost + 3;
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

/// Quick Draw, the master's technique: a strike at half again a plain
/// one's damage, its defense counting, for 3 MP, with rank 2; for
/// battles only, not cast on the field.
#[test]
fn quick_draw_strikes_harder_and_sooner() {
    let mut game = fight(monster("Slime"));
    let draw = skill_index("quick-draw");
    game.party[0].learnt[draw] = 1;
    game.party[0].mp = assets::SKILLS[draw].mp + 7;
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
    // Skill, Quick Draw, at the monster.
    for button in [Y, A] {
        press(&mut game, button);
    }
    let battle = game.battle.as_ref().unwrap();
    let order = battle.turn_order(&game.party);
    let next = order.iter().skip(1).find(|&&(f, _)| f == Fighter::Party(0));
    let (attack, defense) = (
        game.party[0].get(crate::items::Stat::Attack),
        kind_of(monster("Slime")).defense,
    );
    press(&mut game, A);
    for _ in 0..100 {
        game.update(Buttons::default());
    }
    let lost = 999 - game.battle.as_ref().unwrap().enemy_hp(0);
    let power = game.party[0].power(draw, None);
    let low = attack.saturating_sub(defense / 2).max(1) * power / 100;
    let high = (attack + attack / 2).saturating_sub(defense / 2) * power / 100;
    assert!((low..=high).contains(&lost), "{lost} not in {low}..={high}");
    assert_eq!(game.party[0].mp, 7);
    // Its rank's share of the usual wait, as the column showed.
    let plain = game
        .battle
        .as_ref()
        .unwrap()
        .delay_of(Fighter::Party(0), &game.party);
    let rank = u32::from(game.party[0].rank(draw));
    assert!(rank < 3, "no quicker than a strike");
    assert_eq!(next.unwrap().1, plain * rank / 3);
}

/// A technique done in a line or a zone hits every monster there, in
/// turn, and only them; aiming, the cursors show them all.
#[test]
fn area_techs_hit_all_they_reach() {
    let right = Buttons {
        right: true,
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
        for button in [Y, A] {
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
    press(&mut game, Y);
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
    let held = battle.delay_of(Fighter::Party(other), &game.party)
        * u32::from(assets::SKILLS[frost].rank)
        / 3;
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

/// Tripped, a boss too, its next turn comes later by half its usual wait,
/// which the turn column shows while aiming; once, till it's had it.
#[test]
fn tripping_puts_a_turn_off() {
    let trip = (0..assets::SKILL_COUNT)
        .find(|&s| assets::SKILLS[s].later > 0)
        .unwrap();
    let boss = (assets::MONSTERS.iter()).position(|m| m.boss).unwrap() as u16;
    let mut game = fight(boss);
    let hero = &mut game.party[0];
    (hero.max_hp, hero.hp, hero.max_mp, hero.mp, hero.defense) = (9999, 9999, 99, 99, 999);
    hero.learnt[trip] = 1;
    let foe = Fighter::Enemy(0);
    fight_until(&mut game, &DEFEND, |game| {
        game.battle.as_ref().unwrap().commanding()
    });
    game.battle.as_mut().unwrap().set_enemy_most(0, 9999);
    let wait = |game: &Game| game.battle.as_ref().unwrap().wait_of(foe);
    let comes = |game: &Game| {
        let order = game.battle.as_ref().unwrap().turn_order(&game.party);
        order.iter().find(|(who, _)| *who == foe).unwrap().1
    };
    let usual = game.battle.as_ref().unwrap().delay_of(foe, &game.party);
    let later = usual * u32::from(assets::SKILLS[trip].later) / 100;
    let before = (wait(&game), comes(&game));
    // Aimed, not done yet.
    let battle = game.battle.as_mut().unwrap();
    battle.choose(battle::Choice::Skill(trip, foe));
    assert_eq!((wait(&game), comes(&game)), (before.0, before.1 + later));
    let act = |game: &mut Game| {
        let battle = game.battle.as_mut().unwrap();
        battle.try_cast(&mut game.party, 0, trip, foe);
        while game.battle.as_ref().unwrap().playing().is_some() {
            game.update(PRESS_NONE);
        }
    };
    act(&mut game);
    assert_eq!(wait(&game), before.0 + later);
    act(&mut game);
    assert_eq!(wait(&game), before.0 + later, "already down");
    let turns = game.battle.as_ref().unwrap().enemy_turns(0);
    fight_until(&mut game, &[A, A], |game| {
        game.battle.as_ref().unwrap().enemy_turns(0) > turns
    });
    assert!(!game.battle.as_ref().unwrap().tripped(0), "back up");
}

/// Every double of a technique and an element: both pay, and each foe
/// reached is hurt and has the element's status, no other.
#[test]
fn doubles_bring_their_elements() {
    use crate::battle::Status;

    for (double, def) in assets::SKILLS.iter().enumerate() {
        let Kind::Double { tech, spell, .. } = def.kind else {
            continue;
        };
        let (Kind::Tech(..), Kind::Spell(element, _)) =
            (assets::SKILLS[tech].kind, assets::SKILLS[spell].kind)
        else {
            continue;
        };
        let status = match element {
            defs::Spell::Fire => Status::Burn,
            defs::Spell::Ice => Status::Slow,
            defs::Spell::Thunder => Status::Shock,
            defs::Spell::Rock => Status::Stun,
        };
        let foes = [monster("Slime"); battle::MAX_ENEMIES];
        let mut game = Game::with_map(Map::new(arena_of(&foes)), Point::new(46, 46));
        let _ = game.party.push(crate::items::Stats::new(1));
        for (stats, skill) in game.party.iter_mut().zip([tech, spell]) {
            (stats.max_mp, stats.mp) = (50, 50);
            stats.learnt[skill] = 1;
        }
        game.update(PRESS_NONE);
        gather(&mut game);
        let battle = game.battle.as_mut().unwrap();
        battle.set_sure_statuses(true);
        for e in 0..foes.len() {
            battle.set_enemy_most(e, 9999);
        }
        let reached = |e: &usize| battle.would_reach(&game.party, 0, double, *e).count_ones();
        let at = (0..foes.len()).max_by_key(reached).unwrap();
        let reached = battle.would_reach(&game.party, 0, double, at);
        assert!(reached.count_ones() >= 2, "{}", def.name);
        battle.try_cast(&mut game.party, 0, double, Fighter::Enemy(at));
        while game.battle.as_ref().unwrap().playing().is_some() {
            game.update(PRESS_NONE);
        }
        let battle = game.battle.as_ref().unwrap();
        for e in 0..foes.len() {
            let hit = reached & 1 << e != 0;
            assert_eq!(battle.enemy_hp(e) < 9999, hit, "{}: {e}", def.name);
            assert_eq!(
                battle.status_of(e),
                hit.then_some(status),
                "{}: {e}",
                def.name
            );
        }
        let paid = [tech, spell].map(|s| 50 - assets::SKILLS[s].mp);
        assert_eq!([game.party[0].mp, game.party[1].mp], paid, "{}", def.name);
    }
}

/// A battle of two who can do the double doing `duet` against `foes`, with
/// plenty of HP and MP, the first choosing; and the double.
fn duet(wanted: impl Fn(Duet) -> bool, foes: &[u16]) -> (Game, usize) {
    let double = (0..assets::SKILL_COUNT)
        .find(|&s| skills::duet(s).is_some_and(&wanted))
        .unwrap();
    let Kind::Double { tech, spell, .. } = assets::SKILLS[double].kind else {
        unreachable!()
    };
    let mut game = Game::with_map(Map::new(arena_of(foes)), Point::new(46, 46));
    let _ = game.party.push(crate::items::Stats::new(1));
    for (stats, skill) in game.party.iter_mut().zip([tech, spell]) {
        (stats.max_hp, stats.hp, stats.max_mp, stats.mp) = (999, 999, 50, 50);
        stats.learnt[skill] = 1;
    }
    game.update(PRESS_NONE);
    gather(&mut game);
    let battle = game.battle.as_mut().unwrap();
    for e in 0..foes.len() {
        battle.set_enemy_most(e, 9999);
    }
    (game, double)
}

/// Party member 0 does `skill` at `target`, A pressed when it's on time if
/// `timed`; how often it was pressed.
fn act_out(game: &mut Game, skill: usize, target: Fighter, timed: bool) -> usize {
    let battle = game.battle.as_mut().unwrap();
    battle.try_cast(&mut game.party, 0, skill, target);
    let mut pressed = 0;
    while let Some(battle) = game.battle.as_ref().filter(|b| b.playing().is_some()) {
        let now = timed && battle.on_time() == Some(true);
        pressed += usize::from(now);
        game.update(if now { A } else { PRESS_NONE });
    }
    pressed
}

/// Steam, of two spells: both their damage, whatever the foe takes less or
/// more from, and it's shocked, but never a boss.
#[test]
fn steam_has_no_element() {
    let boss = assets::MONSTERS.iter().position(|m| m.boss).unwrap() as u16;
    for (foe, shocked) in [
        (monster("Flam"), true),
        (monster("Slime"), true),
        (boss, false),
    ] {
        let (mut game, steam) = duet(|d| matches!(d, Duet::Steam(_)), &[foe]);
        let power = skills::duet_power(&game.party, 0, steam, None).unwrap();
        game.battle.as_mut().unwrap().set_steady(true);
        act_out(&mut game, steam, Fighter::Enemy(0), false);
        let battle = game.battle.as_ref().unwrap();
        assert_eq!(battle.enemy_hp(0), 9999 - power, "{foe}");
        let status = battle.status_of(0);
        assert_eq!(
            status == Some(crate::battle::Status::Shock),
            shocked,
            "{foe}"
        );
    }
}

/// No element for its damage, but it's still of both: what minds either
/// does what it does then, and what minds another doesn't.
#[test]
fn steam_sets_off_both_its_elements() {
    for element in defs::Spell::ALL {
        let foe = monster("Slime");
        let (mut game, steam) = duet(|d| matches!(d, Duet::Steam(_)), &[foe]);
        let Some(Duet::Steam(both)) = skills::duet(steam) else {
            unreachable!()
        };
        let battle = game.battle.as_mut().unwrap();
        battle.set_def(0, Box::leak(Box::new(minding(element))));
        act_out(&mut game, steam, Fighter::Enemy(0), false);
        let changed = game.battle.as_ref().unwrap().enemy_name(0) == "Bat";
        assert_eq!(changed, both.contains(&element), "{element:?}");
    }
}

/// A spell at everyone sets off each it hits, one after another.
#[test]
fn a_spell_at_all_sets_each_off() {
    let foes = [monster("Slime"); 3];
    let mut game = Game::with_map(Map::new(arena_of(&foes)), Point::new(46, 46));
    game.update(PRESS_NONE);
    gather(&mut game);
    let all = (0..assets::SKILL_COUNT).find_map(|s| match assets::SKILLS[s].kind {
        Kind::Star {
            of,
            spread: Spread::All,
            ..
        } => match assets::SKILLS[of].kind {
            Kind::Spell(element, _) => Some((s, of, element)),
            _ => None,
        },
        _ => None,
    });
    let (star, of, element) = all.expect("a spell at every foe");
    (game.party[0].learnt[of], game.party[0].mp) = (2, 99);
    let battle = game.battle.as_mut().unwrap();
    for e in 0..3 {
        battle.set_def(e, Box::leak(Box::new(minding(element))));
        battle.set_enemy_most(e, 9999);
    }
    act_out(&mut game, star, Fighter::Enemy(1), false);
    let battle = game.battle.as_ref().unwrap();
    assert_eq!([0, 1, 2].map(|e| battle.enemy_name(e)), ["Bat"; 3]);
}

/// One Breath: a blow held back lands there and then, nothing held after.
#[test]
fn a_held_blow_hurried() {
    let (mut game, breath) = duet(|d| d == Duet::Hurry, &[monster("Slime")]);
    game.battle.as_mut().unwrap().set_steady(true);
    let attack = game.battle.as_ref().unwrap().attack_now(0, &game.party);
    act_out(&mut game, breath, Fighter::Enemy(0), false);
    let battle = game.battle.as_ref().unwrap();
    assert!(
        battle.enemy_hp(0) + attack * 3 < 9999,
        "{}",
        battle.enemy_hp(0)
    );
    assert_eq!(battle.holding(Fighter::Party(0)), None);
}

/// Second Wind: the next to fall gets back up, once; till then there's no
/// other.
#[test]
fn the_next_to_fall_gets_back_up() {
    let (mut game, wind) = duet(|d| d == Duet::Wind, &[monster("Slime")]);
    let hp = skills::duet_power(&game.party, 0, wind, None).unwrap();
    assert!(game.battle.as_ref().unwrap().allows(wind, &game.party));
    act_out(&mut game, wind, Fighter::Party(0), false);
    assert!(
        !game.battle.as_ref().unwrap().allows(wind, &game.party),
        "still blowing"
    );
    // Down to one HP each, defending, till someone falls.
    let falls = |game: &mut Game| {
        for stats in game.party.iter_mut() {
            (stats.hp, stats.defense) = (1, 0);
        }
        fight_until(game, &DEFEND, |game| game.party.iter().any(|s| s.hp == 0));
        game.party.iter().position(|s| s.hp == 0).unwrap()
    };
    let fell = falls(&mut game);
    for _ in 0..150 {
        game.update(PRESS_NONE);
    }
    assert_eq!(game.party[fell].hp, hp);
    assert!(
        game.battle.as_ref().unwrap().allows(wind, &game.party),
        "used up"
    );
    let fell = falls(&mut game);
    for _ in 0..150 {
        game.update(PRESS_NONE);
    }
    assert_eq!(game.party[fell].hp, 0, "only once");
}

/// Mirror Bolt: once, unless A is on time; then on to the next foe, and
/// round again, but not for ever.
#[test]
fn a_bolt_off_a_mirror_bounces_in_time() {
    let foes = [monster("Slime"); 3];
    let bounce = |d| matches!(d, Duet::Bounce(_));
    let hurt = |timed| {
        let (mut game, bolt) = duet(bounce, &foes);
        let times = act_out(&mut game, bolt, Fighter::Enemy(1), timed);
        let battle = game.battle.as_ref().unwrap();
        (times, [0, 1, 2].map(|e| 9999 - battle.enemy_hp(e)))
    };
    let (_, once) = hurt(false);
    assert!(once[1] > 0 && once[0] == 0 && once[2] == 0, "{once:?}");
    let (times, all) = hurt(true);
    assert_eq!(times, 5);
    assert!(
        all.iter().all(|&hurt| hurt > once[1]),
        "twice each: {all:?}"
    );
}

/// A healing double, Leaf Wheel: aimed at the party, both pay, and
/// after the shuriken's whirl round them everyone standing heals by
/// its share of the partner's Care.
#[test]
fn leaf_wheel_heals_everyone() {
    let mut game = fight(monster("Slime"));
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
    let hp = skills::duet_power(&game.party, m, wheel, None).unwrap();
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
    press(&mut game, Y);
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

/// The Pan Flute in battle, first of the items once a song's learnt.
/// A song played right boosts everyone standing, half as much as a
/// dish: a quarter more attack. B puts it away, back to the items. A
/// note that begins no song loses the turn. The Lullaby puts the
/// monster to sleep for its next turn.
#[test]
fn songs_in_battle() {
    let mut game = fight(monster("Slime"));
    let hero = &mut game.party[0];
    (hero.max_hp, hero.hp, hero.defense) = (9999, 9999, 999);
    game.inventory[assets::PAN_FLUTE] = 1;
    let song = |id: &str| (assets::SONGS.iter().position(|s| s.event.ends_with(id))).unwrap();
    let (joy, lullaby) = (song(":joy"), song(":lullaby"));
    game.flags[usize::from(assets::SONGS[joy].flag)] = true;
    let battle = game.battle.as_mut().unwrap();
    battle.flute = true;
    battle.set_enemy_hp(0, 9999);
    // The bag; the flute, first of the items.
    let flute = |game: &mut Game| {
        fight_until(game, &[], |game| game.battle.as_ref().unwrap().commanding());
        press_all(game, &[X]);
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
    assert_eq!(battle.boost(Fighter::Party(0)), Some(items::Boost::Power));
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
    // The Lullaby, first of the two songs, if it sticks: the slime asleep,
    // its turn lost.
    game.battle.as_mut().unwrap().set_sure_statuses(true);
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
    let hint = |foe: &str| {
        let mut game = fight(monster(foe));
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
        let mut choose: std::vec::Vec<Buttons> = vec![Y];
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
    let racoon = kind_of(monster("Racoon"));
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
    let mut game = fight(monster("Ninja"));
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
    let mut choose: std::vec::Vec<Buttons> = vec![Y];
    choose.extend(std::iter::repeat_n(down, at.expect("no Scan★ in battle")));
    choose.push(A);
    fight_until(&mut game, &choose, |game| game.party[0].mp < 50);
    assert!(seen(&game), "not seen with Scan★");
    assert!(game.scan_centre().is_some(), "no Scan★ look");
    // Struck: its owner hurt five times what it took.
    let boss = battle(&game).enemy_hp(0);
    fight_until(&mut game, &[A, right, A], |game| {
        game.battle.as_ref().is_some_and(|b| b.enemy_hp(0) < boss)
    });
    let hit = boss - battle(&game).enemy_hp(0);
    assert!(hit >= 5 && hit.is_multiple_of(5), "{hit}");
    assert_eq!(
        battle(&game).enemy_hp(1),
        kind_of(monster("Weak Point")).hp - hit / 5
    );
    // A spell passes on too.
    let (boss, weak) = (battle(&game).enemy_hp(0), battle(&game).enemy_hp(1));
    let at = battle::skill_list(&game.party, 0)
        .iter()
        .position(|&(s, ..)| s == fire);
    let mut cast: std::vec::Vec<Buttons> = vec![Y];
    cast.extend(std::iter::repeat_n(down, at.expect("no Fire")));
    cast.extend([A, right, A]);
    let burnt = |game: &Game| battle(game).enemy_hp(1) < weak;
    while !burnt(&game) {
        // A blow may have made them let go.
        fight_until(&mut game, &choose, held);
        fight_until(&mut game, &cast, |game| burnt(game) || !held(game));
    }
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
    let mut game = fight(monster("Slime"));
    let fire = skill_index("fire");
    game.party[0].learnt[fire] = 1;
    let mp = game.party[0].mp;
    let hp = |game: &Game| game.battle.as_ref().map_or(0, |b| b.enemy_hp(0));
    let before = hp(&game);
    fight_until(&mut game, &[Y, A, A], |game| game.party[0].mp < mp);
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

/// Winning teaches the scrolls in the party's weapons the monsters'
/// AP; one that's had enough is learnt, and crumbles.
#[test]
fn battles_teach_scrolls() {
    let mut game = fight(monster("Slime"));
    let (fury, scroll) = (skill_index("fury"), item_index("fury-scroll"));
    let hero = &mut game.party[0];
    hero.gear[Slot::Weapon as usize] = Some(item_index("bo-staff") as u16);
    let mut bag = [0; assets::ITEM_COUNT];
    bag[scroll] = 1;
    hero.socket(&mut bag, 0, Some(scroll));
    let ap = kind_of(monster("Slime")).ap;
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
    let hero = &game.party[0];
    let learnt = format!(
        "{} learnt {}! ATK +{}",
        hero.name,
        assets::SKILLS[fury].name,
        hero.attack - attack
    );
    assert!(said.contains(&learnt), "{said}");
    assert!(said.contains("crumbles"), "{said}");
    assert_eq!((hero.learnt[fury], hero.scrolls[0]), (1, None));
    assert!(hero.attack > attack);
}

/// Learnt by a scroll beside the same burned into the weapon, only that one
/// crumbles, and only that's said.
#[test]
fn a_burned_scroll_doesnt_crumble() {
    let taught = |weapon: usize| {
        let of = &assets::ITEMS[weapon];
        let scroll = *of.burned.first().filter(|_| of.slots > 1)?;
        let skill = crate::skills::taught(scroll.into())?;
        let spell = assets::SKILLS[skill].cast() && of.only.is_none();
        spell.then_some((weapon, usize::from(scroll)))
    };
    let (weapon, scroll) = (0..assets::ITEM_COUNT).find_map(taught).unwrap();
    let mut game = fight(monster("Slime"));
    let hero = &mut game.party[0];
    hero.learnt = [0; assets::SKILL_COUNT];
    let mut bag = [0; assets::ITEM_COUNT];
    (bag[weapon], bag[scroll]) = (1, 1);
    hero.use_item(&mut bag, weapon);
    hero.socket(&mut bag, 1, Some(scroll));
    hero.scrolls[1].as_mut().unwrap().ap = 9999;
    let mut said = std::string::String::new();
    for _ in 0..2000 {
        let Some(battle) = &game.battle else {
            break;
        };
        said += &battle.result().unwrap_or_default();
        game.update(A);
        game.update(Buttons::default());
    }
    assert!(said.contains("learnt"), "{said}");
    assert!(said.contains("The scroll crumbles away."), "{said}");
    let hero = &game.party[0];
    assert!(hero.burned(0) && hero.scrolls[1].is_none());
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
        let fire_at_it = [Y, A, A];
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
    let mastered = format!("{} mastered {}!", hero.name, assets::SKILLS[fire].name);
    assert!(said.contains(&mastered), "{said}");
    assert!(said.contains("The scroll crumbles away."), "{said}");
    assert_eq!((hero.learnt[fire], hero.scrolls[0]), (2, None));
    // Two of them, together: both used up.
    let (game, said, _) = fight(needed / 2 - 3, 2);
    assert!(said.contains("Both scrolls crumble away."), "{said}");
    assert_eq!(game.party[0].scrolls, [None; crate::skills::MAX_SLOTS]);
}

/// An element that does nothing says so over its 0, and one that does more
/// over what it does; any other, nothing.
#[test]
fn elements_say_what_they_do() {
    let said = |spell: &str| {
        let mut game = fight(monster("Skull"));
        let foe = battle::Fighter::Enemy(0);
        let element = kind_of(monster("Skull")).element;
        assert_eq!(element, Some((defs::Affinity::Immune, defs::Spell::Ice)));
        let skill = skill_index(spell);
        (game.party[0].learnt[skill], game.party[0].mp) = (1, 99);
        let battle = game.battle.as_mut().unwrap();
        battle.set_enemy_hp(0, 9999);
        battle.try_cast(&mut game.party, 0, skill, foe);
        for _ in 0..200 {
            game.update(PRESS_NONE);
            let battle = game.battle.as_ref().unwrap();
            if !battle.popup_texts().is_empty() {
                return battle.popup_words();
            }
        }
        panic!("nothing landed");
    };
    assert_eq!(said("ice"), ["IMMUNE"]);
    assert_eq!(said("fire"), ["WEAK"]);
    assert_eq!(said("bolt"), [""; 0]);
}

/// Felled by the same blow, they all go, one after another, each leaving
/// what it does.
#[test]
fn all_it_fells_are_gone() {
    let foes = [monster("Snake"), monster("Snake"), monster("Skull")];
    let mut game = Game::with_map(Map::new(arena_of(&foes)), Point::new(46, 46));
    game.update(PRESS_NONE);
    gather(&mut game);
    let star = (0..assets::SKILLS.len()).find(|&s| {
        let all = Spread::All;
        matches!(assets::SKILLS[s].kind, Kind::Star { spread, .. } if spread == all)
            && !crate::skills::heals(s)
    });
    let star = star.expect("a spell at every foe");
    let Kind::Star { of, .. } = assets::SKILLS[star].kind else {
        unreachable!()
    };
    (game.party[0].learnt[of], game.party[0].mp) = (2, 99);
    let battle = game.battle.as_mut().unwrap();
    battle.set_enemy_hp(2, 9999);
    for e in 0..2 {
        battle.set_enemy_hp(e, 1);
    }
    battle.try_cast(&mut game.party, 0, star, battle::Fighter::Enemy(2));
    fight_until(&mut game, &[], |game| {
        game.battle.as_ref().unwrap().commanding()
    });
    let hidden: Vec<bool> = game.npcs.iter().take(3).map(|n| n.hidden).collect();
    assert_eq!(hidden, [true, true, false]);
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
        press(&mut game, Y);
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
    let (mut game, scroll) = scroll_fight("Ice Boss", "fire-scroll");
    let hp = game.battle.as_ref().unwrap().enemy_hp(0);
    cast(&mut game, scroll);
    let battle = game.battle.as_ref().unwrap();
    assert_eq!(battle.enemy_hp(0), hp - 150);
    assert_eq!(battle.status_of(0), None, "a status on a boss");
}

/// A weapon's own skill, that nobody learns: there while it's held, not for
/// having mastered what it spreads. Healing, it's for everyone, less each.
#[test]
fn a_weapons_own_skill() {
    use crate::skills::Kind;
    let own = |scroll: &u16| {
        let skill = skills::taught(usize::from(*scroll))?;
        let healing = skills::heals_all(skill) && assets::SKILLS[skill].learn == 0;
        healing.then_some(skill)
    };
    let mut lending = ITEMS.iter().enumerate();
    let (weapon, tend) = lending
        .find_map(|(i, item)| Some((i, item.burned.iter().find_map(own)?)))
        .expect("a weapon that heals everyone");
    let Kind::Star { of: care, .. } = assets::SKILLS[tend].kind else {
        panic!("not spread");
    };
    let mut game = fight(monster("Slime"));
    game.party.clear();
    let _ = game.party.push(crate::items::Stats::new(0));
    let _ = game.party.push(crate::items::Stats::new(1));
    for stats in game.party.iter_mut() {
        (stats.max_hp, stats.hp, stats.max_mp, stats.mp) = (999, 100, 50, 50);
        stats.learnt[care] = 2;
        assert!(!stats.spells().iter().any(|&(s, _)| s == tend), "mastered");
        stats.gear[Slot::Weapon as usize] = Some(weapon as u16);
        stats.burn_in();
        assert!(stats.spells().contains(&(tend, None)), "not lent");
        assert!(!stats.starred(tend));
        assert!(stats.power(tend, None) < stats.power(care, None));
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
    let hp = game.party[m].power(tend, None);
    let list = battle::skill_list(&game.party, m);
    let at = list.iter().position(|&(s, ..)| s == tend).expect("listed");
    let down = Buttons {
        down: true,
        ..Buttons::default()
    };
    let presses = [Y].into_iter().chain(core::iter::repeat_n(down, at));
    for button in presses.chain([A, A]) {
        game.update(button);
        game.update(Buttons::default());
    }
    for _ in 0..200 {
        game.update(Buttons::default());
        if game.party.iter().all(|s| s.hp > 100) {
            break;
        }
    }
    assert!(game.party.iter().all(|s| s.hp == 100 + hp), "{hp}");
}

/// A song puts a monster to sleep more often than not, not always; sung to
/// it again and again, hardly ever.
#[test]
fn a_song_lulls_less_and_less() {
    let sleep = Some(crate::flute::SongEffect::Sleep);
    let lullaby = (assets::SONGS.iter()).position(|song| song.battle == sleep);
    let sung = crate::flute::Step::Away(lullaby);
    let mut game = fight(monster("Slime"));
    let party = game.party.clone();
    let battle = game.battle.as_mut().unwrap();
    battle.set_sure_statuses(false);
    let mut sing = |fresh: bool| {
        let sings = (0..200).filter(|_| {
            battle.wake(0, fresh);
            battle.played(&sung, &party);
            battle.status_of(0) == Some(battle::Status::Sleep)
        });
        sings.count()
    };
    let first = sing(true);
    assert!((90..150).contains(&first), "{first} of 200");
    let again = sing(false);
    assert!((1..8).contains(&again), "{again} of 200");
}
