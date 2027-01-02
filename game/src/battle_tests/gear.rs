//! What's worn and what's in the bag, in battle: scrolls worn, curses,
//! charms, food and dishes, bombs.

use super::*;

/// An Empty Scroll in a weapon's slot: a monster's spell, or its technique,
/// turns it into that one's scroll right there, to cast at once, if it's small
/// enough for the slot's board; the blow lands all the same.
#[test]
fn the_empty_scroll_catches_what_hits() {
    let empty = item_index("empty-scroll");
    let rows = |i: usize| ITEMS[i].tiles.len();
    let of = |skill: &str| skills::scroll_of(skill_index(skill));
    // One in four rows, whatever it is.
    let long = (0..assets::SKILL_COUNT).find(|&s| {
        let tech = matches!(assets::SKILLS[s].kind, defs::Kind::Tech(..));
        let scroll = skills::scroll_of(s);
        tech && skills::taught(scroll) == Some(s) && rows(scroll) == 4
    });
    let long = assets::SKILL_IDS[long.unwrap()];
    // Weapons with a slot with so big a board, and no curse.
    let weapon = |high: usize| {
        let free = |i: &usize| {
            let def = &ITEMS[*i];
            let (slots, burned) = (usize::from(def.slots), def.burned.len());
            matches!(def.effect, Effect::Equip(Slot::Weapon, ..))
                && slots > burned
                && def.only.is_none()
                && !items::cursed(*i)
                && def.boards[burned].len() == high
        };
        (0..assets::ITEM_COUNT).find(free).unwrap()
    };
    for (skill, high) in [("rock", 3), ("passing-cut", 3), (long, 3), (long, 4)] {
        let mut game = fight(monster("Slime"));
        let weapon = weapon(high);
        let n = ITEMS[weapon].burned.len();
        (game.inventory[weapon], game.inventory[empty]) = (1, 1);
        let hero = &mut game.party[0];
        hero.use_item(&mut game.inventory, weapon);
        hero.socket(&mut game.inventory, n, Some(empty));
        (hero.hp, hero.max_hp, hero.defense) = (999, 999, 50);
        assert!(hero.catching() && hero.waiting(Slot::Weapon, n));
        let caster = doing(vec![uses(skill), crate::npc::Op::End]);
        let fighting = game.battle.as_mut().unwrap();
        fighting.set_def(0, caster);
        fighting.set_enemy_hp(0, 999);
        let bag = game.inventory;
        fight_until(&mut game, &DEFEND, |game| game.party[0].hp < 999);
        while game.battle.as_ref().unwrap().playing().is_some() {
            game.update(PRESS_NONE);
        }
        game.update(PRESS_NONE);
        let fits = rows(of(skill)) <= high;
        let hero = &game.party[0];
        let there = if fits { of(skill) } else { empty };
        assert_eq!(hero.scrolls[n].map(|s| s.scroll.into()), Some(there));
        assert_eq!((hero.catching(), game.inventory), (!fits, bag), "{skill}");
        let casts = hero.spells().iter().any(|&(s, _)| s == skill_index(skill));
        assert_eq!(casts, fits);
    }
}

/// Who has nothing that takes AP gets none, bait on a fishing rod or not.
#[test]
fn bait_takes_no_ap() {
    let mut game = fight(monster("Slime"));
    let (rod, bait) = (item_index("fishing-rod"), item_index("worms"));
    (game.inventory[rod], game.inventory[bait]) = (1, 1);
    let hero = &mut game.party[0];
    (hero.scrolls, hero.attack) = ([None; _], 999);
    hero.use_item(&mut game.inventory, rod);
    hero.purify(&mut game.inventory, Some(bait));
    assert!(hero.charm.is_some());
    game.battle.as_mut().unwrap().set_steady(true);
    fight_until(&mut game, &[A, A], |game| {
        game.battle.as_ref().is_none_or(|b| b.result().is_some())
    });
    let said = game.battle.as_ref().and_then(|b| b.result()).unwrap();
    assert!(!said.contains("AP"), "{said}");
}

/// A Leak Scroll worn: one turn in three or so, 1 MP drips away, the
/// number white with "MP"; never below none.
#[test]
fn leak_drips_mp() {
    let mut game = Game::with_map(Map::new(arena(monster("Slime"))), Point::new(16, 46));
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
    use crate::npc::Op;
    let mut game = Game::with_map(Map::new(arena(monster("Slime"))), Point::new(46, 46));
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
            ops: vec![uses("fire"), Op::End].leak(),
            turn: Some(0),
            dead: None,
            ..*kind_of(monster("Slime"))
        })),
    );
    fighting.set_enemy_hp(0, 999);
    game
}

/// Scrolls that teach in a weapon help, burned into an accessory: Fire's
/// halves fire, and says so, no other element.
#[test]
fn a_worn_scroll_halves_its_element() {
    let lost = |gear| {
        let mut game = burnt_wearing(gear);
        fight_until(&mut game, &DEFEND, |game| game.party[0].hp < 999);
        let words = game.battle.as_ref().unwrap().popup_words();
        (999 - game.party[0].hp, words)
    };
    let whole = strength("fire");
    assert_eq!(lost(None), (whole, vec![]));
    assert_eq!(lost(Some("ember-ring")), (whole / 2, vec!["RESIST"]));
    assert_eq!(
        lost(Some("storm-ring")),
        (whole, vec![]),
        "that's for thunder"
    );
}

/// The Glass Scroll worn: some of a monster's spells come back at it,
/// others don't.
#[test]
fn a_worn_glass_scroll_bounces_some_spells() {
    let mut game = burnt_wearing(Some("glass-charm"));
    let left = |game: &Game| (game.party[0].hp, game.battle.as_ref().unwrap().enemy_hp(0));
    fight_until(&mut game, &DEFEND, |game| {
        let (hero, monster) = left(game);
        hero < 999 && monster < 999 - 5 * 40
    });
    let (hero, monster) = left(&game);
    assert!(hero < monster, "one in four, but {hero} against {monster}");
}

/// The Haste Scroll worn: hasted as the battle starts, for as long as by a
/// dish.
#[test]
fn a_worn_haste_scroll_starts_hasted() {
    let boost = |game: &Game| game.battle.as_ref().unwrap().boost(Fighter::Party(0));
    assert_eq!(boost(&burnt_wearing(None)), None);
    let mut game = burnt_wearing(Some("gull-plume"));
    assert_eq!(boost(&game), Some(crate::items::Boost::Haste));
    fight_until(&mut game, &DEFEND, |game| boost(game).is_none());
}

/// The Sprout Band's Care Scroll and the Dew Ring's Sap Scroll: a tenth
/// of the most HP or MP back at each turn in battle; never more than the
/// most, nor on the map.
#[test]
fn worn_scrolls_give_back_in_battle() {
    for (gear, mp) in [("sprout-band", false), ("dew-ring", true)] {
        let mut game = Game::with_map(Map::new(arena(monster("Slime"))), Point::new(16, 46));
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

/// A Bane Scroll worn: an eighth of a blow, rounded up, comes back,
/// never the last HP.
#[test]
fn recoil_bites_back() {
    let mut game = fight(monster("Slime"));
    let blade = item_index("thorn-blade");
    game.inventory[blade] = 1;
    game.party[0].use_item(&mut game.inventory, blade);
    game.party[0].hp = 999;
    // A bat: it doesn't split, nor answer.
    let bat = kind_of(monster("Bat"));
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
    let mut game = fight(monster("Slime"));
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

/// A weapon may kill outright: "Death" over the monster, not a number,
/// and no overkill; never a boss.
#[test]
fn weapons_may_kill_outright() {
    let mut game = fight(monster("Slime"));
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
    let mut game = fight(monster("Slime"));
    let cyclops = kind_of(monster("Cyclops"));
    let battle = game.battle.as_mut().unwrap();
    battle.set_def(0, cyclops);
    battle.set_kill_chance(100);
    battle.set_enemy_hp(0, 999);
    fight_until(&mut game, &attack, |game| {
        game.battle.as_ref().unwrap().enemy_hp(0) < 999
    });
    assert!(game.battle.as_ref().unwrap().enemy_hp(0) > 0);
}

/// The hero, at 100 HP of 500, having hit `foe`, at 400, once with the first
/// weapon `that` holds for.
fn hit_with(that: impl Fn(&items::ItemDef) -> bool, foe: battle::MonsterDef) -> Game {
    let weapon = (0..assets::ITEM_COUNT).find(|&i| that(&assets::ITEMS[i]));
    let weapon = weapon.expect("a weapon like that");
    let mut game = fight(monster("Ice Boss"));
    game.inventory[weapon] = 1;
    let hero = &mut game.party[0];
    hero.use_item(&mut game.inventory, weapon);
    (hero.hp, hero.max_hp) = (100, 500);
    let battle = game.battle.as_mut().unwrap();
    battle.set_def(0, Box::leak(Box::new(foe)));
    battle.set_enemy_hp(0, 400);
    battle.set_sure_statuses(true);
    battle.set_steady(true);
    fight_until(&mut game, &[A, A], |game| {
        game.battle.as_ref().unwrap().enemy_hp(0) != 400
    });
    game
}

/// A monster that does nothing, of `element`.
fn idle(element: Option<(battle::Affinity, items::Spell)>) -> battle::MonsterDef {
    battle::MonsterDef {
        element,
        defense: 0,
        turn: None,
        attacked: None,
        hit: None,
        elements: [None; 4],
        hurt: None,
        dead: None,
        ..*kind_of(monster("Snake"))
    }
}

/// An Attack with a weapon in an element counts as its spells do: three
/// times at a monster that feeds on the opposite one, healing one that
/// feeds on it.
#[test]
fn a_weapon_in_an_element() {
    let absorbs = |spell| idle(Some((battle::Affinity::Absorb, spell)));
    let with = |foe| {
        let game = hit_with(|item| item.element.is_some(), foe);
        i32::from(game.battle.as_ref().unwrap().enemy_hp(0)) - 400
    };
    let weapon = assets::ITEMS.iter().find_map(|item| item.element);
    let element = weapon.unwrap();
    let plain = with(idle(None));
    assert!(plain < 0);
    assert_eq!(with(absorbs(element.opposite())), 3 * plain);
    assert_eq!(with(absorbs(element)), -plain);
    // And sets off what its spells do.
    for other in items::Spell::ALL {
        let mut game = hit_with(|item| item.element.is_some(), minding(other));
        for _ in 0..200 {
            game.update(Buttons::default());
        }
        let changed = game.battle.as_ref().unwrap().enemy_name(0) == "Bat";
        assert_eq!(changed, other == element, "{other:?}");
    }
}

/// What a weapon inflicts is left on what an Attack hits, if any status is;
/// one that drains gives some of the damage back.
#[test]
fn weapons_inflict_and_drain() {
    let inflicts = |item: &items::ItemDef| item.inflicts.is_some();
    let (status, _) = (assets::ITEMS.iter().find_map(|item| item.inflicts)).unwrap();
    for (no_status, left) in [(false, Some(status)), (true, None)] {
        let foe = battle::MonsterDef {
            no_status,
            ..idle(None)
        };
        let game = hit_with(inflicts, foe);
        assert_eq!(game.battle.as_ref().unwrap().status_of(0), left);
    }
    let drains = |item: &items::ItemDef| item.drains > 0;
    let n = u32::from(assets::ITEMS.iter().find(|i| drains(i)).unwrap().drains);
    let game = hit_with(drains, idle(None));
    let dealt = 400 - u32::from(game.battle.as_ref().unwrap().enemy_hp(0));
    assert_eq!(u32::from(game.party[0].hp), 100 + (dealt * n).div_ceil(100));
}

/// While its Flams stand, every hit on the Cyclops brings a Fire back
/// at the attacker; hits on the Flams don't. On its fifth turn after
/// they fell, it revives them.
/// In battle, Item opens the item picker: food on top, picked with A;
/// then A on who gets it.
#[test]
fn food_in_battle() {
    let bat = monster("Bat");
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
    // The bag, then back; the same with an item picked.
    let b = Buttons {
        b: true,
        ..Buttons::default()
    };
    for input in [X, b, X, A, b, b] {
        game.update(input);
        game.update(Buttons::default());
    }
    assert!(game.battle.as_ref().unwrap().commanding(), "can't go back");
    // The bag; the key, greyed out: nothing; the onigiri; the hero.
    for input in [X, down, A, up, A, A] {
        game.update(input);
        game.update(Buttons::default());
    }
    assert_eq!(game.inventory[onigiri], 1);
    assert_eq!(game.inventory[key], 1);
    assert!(game.party[0].hp > 100);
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
    let mut said = std::string::String::new();
    let mut used = false;
    for _ in 0..3000 {
        let Some(battle) = &game.battle else {
            break;
        };
        said += &battle.result().unwrap_or_default();
        if battle.commanding() && !used {
            // The bag, the Qube, at them all.
            for button in [X, A, A] {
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
    assert!(
        said.contains(ITEMS[item_index("cyclops-eye")].name),
        "{said}"
    );
}

/// A scroll casts its spell at the monster chosen: its damage, whatever
/// the defense. Backing out of choosing keeps it.
#[test]
fn scrolls_cast_spells() {
    let mut game = Game::with_map(Map::new(arena(monster("Snake"))), Point::new(16, 46));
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
    let b = Buttons {
        b: true,
        ..Buttons::default()
    };
    while game.battle.is_none() {
        game.update(right);
    }
    game.battle.as_mut().unwrap().set_enemy_hp(0, 200);
    let hp = game.battle.as_ref().unwrap().enemy_hp(0);
    // The bag, the scroll, back out, the scroll again, at the snake.
    fight_until(&mut game, &[X, A, b, A, A], |game| {
        game.battle.as_ref().unwrap().enemy_hp(0) < hp
    });
    let crate::items::Effect::Spell(_, damage) = assets::ITEMS[scroll].effect else {
        panic!("not a spell");
    };
    assert_eq!(game.battle.as_ref().unwrap().enemy_hp(0), hp - damage);
    assert_eq!(game.inventory[scroll], 0, "the scroll wasn't used up");
}

/// A bad scroll in the Lotus Charm is purified by all of a battle's AP
/// (no share with the weapon's): once it's had enough, the clean
/// scroll's in the bag, said so, and the charm's empty, its penalty
/// gone. One stuck in the weapon comes loose, as it was.
#[test]
fn battles_purify_the_charm() {
    let mut game = fight(monster("Slime"));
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
    let ap = u32::from(kind_of(monster("Slime")).ap);
    let needed = skills::purify_needed(sloth);
    hero.charm.as_mut().unwrap().ap = (needed - ap) as u16;
    let leak = item_index("leak-scroll");
    hero.scrolls[1] = Some(skills::Socketed {
        scroll: leak as u16,
        ap: (skills::purify_needed(leak) - ap) as u16,
        gained: 0,
    });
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
        said.contains(&format!(
            "{} purified into {}!",
            ITEMS[sloth].name, ITEMS[haste].name
        )),
        "{said}"
    );
    assert!(said.contains(&format!("{} came loose!", ITEMS[leak].name)));
    let hero = &game.party[0];
    assert_eq!((hero.scrolls[1], game.inventory[leak]), (None, 1));
    assert_eq!((hero.charm, game.inventory[haste]), (None, 1));
    assert_eq!(hero.get(Stat::Speed), speed);
    // The weapon's scroll had all the AP too, as if alone.
    let had = hero.scrolls[0].unwrap().ap - fury_ap;
    assert!(said.contains(&format!(" {had} AP")), "{had}: {said}");
}

/// Something that heals all, in battle: no one to choose, everyone
/// gets it.
#[test]
fn heal_all_in_battle() {
    let mut game = Game::with_map(Map::new(arena(monster("Slime"))), Point::new(16, 46));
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
    while game.battle.is_none() {
        game.update(right);
    }
    // The bag, the roast meat: everyone pointed at, nothing yet; back to
    // the picker; the roast meat again, confirmed.
    let b = Buttons {
        b: true,
        ..Buttons::default()
    };
    fight_until(&mut game, &[X, A], |game| {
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
    fight_until(&mut game, &[X, A, A], |game| {
        game.party.iter().all(|s| s.hp > 1)
    });
    assert_eq!(game.inventory[medipack], 0);
}

/// MP back in battle rises over the head in blue, as in Chrono
/// Trigger: a number of its own, not healing's green.
#[test]
fn mp_back_in_battle_shows_blue() {
    let water = item_index("spring-water");
    let mut game = Game::with_map(Map::new(arena(monster("Slime"))), Point::new(16, 46));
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
    fight_until(&mut game, &[X, A, A], |game| game.inventory[water] == 0);
    let [hp, _, mp, _] = game.battle.as_ref().unwrap().numbers();
    assert_eq!((hp, mp), (vec![], vec![10]));
    assert_eq!(game.party[0].mp, 11);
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

    let mut game = Game::with_map(Map::new(arena(monster("Slime"))), Point::new(16, 46));
    let hero = &mut game.party[0];
    (hero.max_hp, hero.hp, hero.defense) = (999, 999, 999);
    game.inventory[sushi] = 1;
    let right = Buttons {
        right: true,
        ..Buttons::default()
    };
    while game.battle.is_none() {
        game.update(right);
    }
    let delay = game
        .battle
        .as_ref()
        .unwrap()
        .delay_of(Fighter::Party(0), &game.party);
    let boost = |game: &Game| game.battle.as_ref().unwrap().boost(Fighter::Party(0));
    fight_until(&mut game, &[X, A, A], |game| boost(game).is_some());
    assert_eq!(boost(&game), Some(items::Boost::Haste));
    assert_eq!(game.inventory[sushi], 0, "not eaten");
    // At full HP, what it gives still shows.
    let heal = game.party[0].heal_of(sushi).unwrap();
    assert!(game.battle.as_ref().unwrap().numbers()[0].contains(&heal));
    let battle = game.battle.as_ref().unwrap();
    assert_eq!(battle.delay_of(Fighter::Party(0), &game.party), delay / 2);
    assert!(battle.message().contains("Haste"), "{}", battle.message());
    fight_until(&mut game, &DEFEND, |game| boost(game).is_none());
    // Regen: a tenth back at the next turn.
    game.inventory[stew] = 1;
    game.party[0].hp = 500;
    fight_until(&mut game, &[X, A, A], |game| boost(game).is_some());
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
    let mut game = Game::with_map(Map::new(arena(monster("Slime"))), Point::new(16, 46));
    let hero = &mut game.party[0];
    (hero.max_hp, hero.hp, hero.defense) = (999, 999, 999);
    let attack = hero.attack;
    game.inventory[sushi] = 1;
    let right = Buttons {
        right: true,
        ..Buttons::default()
    };
    while game.battle.is_none() {
        game.update(right);
    }
    fight_until(&mut game, &[X, A, A], |game| game.inventory[sushi] == 0);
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

#[test]
fn a_smoke_bomb_gives_a_moment_to_leave() {
    let right = Buttons {
        right: true,
        ..Buttons::default()
    };
    let none = Buttons::default();
    // Walk into the monster from the left.
    let mut game = Game::with_map(Map::new(arena(monster("Slime"))), Point::new(16, 46));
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
    // The bag, the smoke bomb, confirmed: always works.
    for _ in 0..200 {
        if game.battle.as_ref().unwrap().commanding() {
            for input in [X, none, A, none, A] {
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

/// Every point of defense takes something off a blow, half a point on
/// average, an odd one as well as an even one.
#[test]
fn every_point_of_defense_counts() {
    let mut game = fight(monster("Slime"));
    let battle = game.battle.as_mut().unwrap();
    let mut taken = |defense: u16| -> f32 {
        let blows = 20_000;
        let all: u32 = (0..blows)
            .map(|_| u32::from(battle.blow(20, defense)))
            .sum();
        all as f32 / blows as f32
    };
    for defense in 6..12 {
        let less = taken(defense) - taken(defense + 1);
        assert!((0.3..0.7).contains(&less), "{defense}: {less}");
    }
}
