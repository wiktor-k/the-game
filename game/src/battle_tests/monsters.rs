//! What monsters do on their turns and answer blows with, what becomes of
//! them, and what they leave.

use super::*;

/// Beaten, a boss that retreats gets away in smoke without a blink, the
/// battle won: gold, AP and what it leaves; and it stays gone.
#[test]
fn a_beaten_boss_gets_away() {
    let mut game = fight(monster("Ninja"));
    let hero = &mut game.party[0];
    (hero.max_hp, hero.hp, hero.defense) = (9999, 9999, 999);
    let (gold, bomb) = (game.gold, item_index("smoke-bomb"));
    game.battle.as_mut().unwrap().set_enemy_hp(0, 1);
    game.party[0].attack = 999;
    let (mut said, mut smoke) = (std::string::String::new(), false);
    for _ in 0..3000 {
        let Some(battle) = &game.battle else { break };
        if !said.ends_with(battle.message()) {
            said += battle.message();
        }
        smoke |= !battle.look(battle::Fighter::Enemy(0), &game.party).visible;
        game.update(A);
        game.update(Buttons::default());
    }
    assert!(said.contains("Enough of this") && smoke, "{said}");
    assert_eq!(game.gold, gold + 500);
    assert_eq!(game.inventory[bomb], 1);
    assert!(game.npcs.iter().all(|n| n.monster.is_none() || n.hidden));
}

/// A monster's Mirror, for three of its turns: a spell at it comes back
/// at whoever cast it, its ring showing it. Its zone techniques hit those
/// beside the target too.
#[test]
fn a_monster_mirrors_and_sweeps() {
    let arena = arena(monster("Ninja"));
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
        let doing = game.battle.as_ref().unwrap().doing();
        doing.is_some_and(|name| name.contains("Mirror"))
    });
    fight_until(&mut game, &[], |game| {
        let battle = game.battle.as_ref().unwrap();
        seen.set(seen.get() || battle.ring(Fighter::Enemy(0)).is_some());
        battle.commanding()
    });
    for _ in 0..40 {
        seen.set(
            seen.get()
                || game
                    .battle
                    .as_ref()
                    .unwrap()
                    .ring(Fighter::Enemy(0))
                    .is_some(),
        );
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
        let zone = battle.doing() == Some(assets::SKILLS[skill_index("pinwheel")].name);
        both.set(zone && game.party.iter().all(|s| s.hp < 9999));
        both.get()
    });
}

/// A monster's technique at a line hits all of the party who stand in it,
/// as the party's does, and nobody beside it.
#[test]
fn a_monster_cuts_through_a_line() {
    let hurt = |second: Point| {
        let mut game = fight(monster("Slime"));
        let _ = game.party.push(Stats::new(0));
        for stats in game.party.iter_mut() {
            (stats.max_hp, stats.hp, stats.defense) = (999, 999, 0);
        }
        let cut = skill_index("passing-cut") as u16;
        let battle = game.battle.as_mut().unwrap();
        battle.set_def(0, doing(vec![crate::npc::Op::Skill(cut)]));
        battle.set_steady(true);
        battle.stand(0, Point::new(0, 40));
        battle.stand(1, second);
        let hurt = |game: &Game| game.party.iter().filter(|s| s.hp < 999).count();
        fight_until(&mut game, &DEFEND, |game| hurt(game) > 0);
        blow_over(&mut game, |_| {});
        hurt(&game)
    };
    assert_eq!(hurt(Point::new(0, 80)), 2);
    assert_eq!(hurt(Point::new(50, 40)), 1);
}

/// An octopus strikes with one arm after another, `(anim arms)`'s three
/// hits: the blow split between them, their numbers one over the other.
#[test]
fn an_octopus_strikes_arm_after_arm() {
    let mut game = fight(monster("Octopus"));
    (game.party[0].max_hp, game.party[0].hp) = (9999, 9999);
    // Till a blow lands: its ink takes MP, not HP.
    fight_until(&mut game, &DEFEND, |game| game.party[0].hp < 9999);
    let mut left = std::vec![9999, game.party[0].hp];
    blow_over(&mut game, |game| {
        if left.last() != Some(&game.party[0].hp) {
            left.push(game.party[0].hp);
        }
    });
    let blows: Vec<u16> = left.windows(2).map(|w| w[0] - w[1]).collect();
    assert_eq!(blows.len(), 3, "{blows:?}");
    assert!(blows[0] == blows[1] && blows[2] < blows[0] + 3, "{blows:?}");
    let battle = game.battle.as_ref().unwrap();
    let rises = battle.popup_rises();
    let line = crate::ui::CHAR.height as i32;
    assert!(rises.windows(2).all(|r| r[0] >= r[1] + line), "{rises:?}");
}

/// A fallen monster leaves one thing at most, cards only with the
/// Cards; a boss's sure drops, its key and a scroll, come on top.
#[test]
fn one_drop_a_monster() {
    let mut game = fight(monster("Slime"));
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
    let cyclops = kind_of(monster("Cyclops"));
    battle.set_def(0, cyclops);
    for _ in 0..200 {
        assert!((2..=3).contains(&battle.leaves(0).0));
    }
}

/// A golem: on its first turn it gathers its strength, its own flag
/// set, doing nothing; next, a rock spell; ice in between breaks it.
/// Struck, it says so; anything else falls to `(on attacked …)`.
fn golem() -> &'static crate::battle::MonsterDef {
    use crate::npc::{Num, Op};
    let ops = vec![
        // (on turn
        Op::JumpIfSelf {
            flag: 0,
            value: false,
            target: 3,
        },
        Op::ClearSelf(0),
        uses("rock"),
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
        Op::Attack(100),
        Op::End,
        // (on element ice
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
        ops: ops.leak(),
        turn: Some(0),
        elements: [None, Some(9), None, None],
        hit: Some(13),
        attacked: Some(15),
        dead: None,
        attack: 1,
        ..*kind_of(monster("Slime"))
    }))
}

/// A monster's own flag and turns: it charges, then the blow lands.
#[test]
fn a_monster_charges() {
    let mut game = fight(monster("Slime"));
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
    assert_eq!(game.party[0].hp, 999 - strength("rock"));
}

/// Ice breaks the charge; a strike landing has its own answer, a spell
/// of an element without one the usual.
#[test]
fn a_monster_answers_what_hit_it() {
    let mut game = fight(monster("Slime"));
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
    let (fire_it, ice_it) = ([Y, A, A], [Y, down, A, A]);
    said(&mut game, &DEFEND, "Gathering...");
    said(&mut game, &ice_it, "Broken!");
    fight_until(&mut game, &DEFEND, |game| battle(game).enemy_turns(0) >= 3);
    assert!(game.party[0].hp > 999 - strength("rock"), "the blow landed");
    said(&mut game, &[A, A], "Ouch!");
    said(&mut game, &fire_it, "Attacked");
}

/// A monster's actions aimed: at the last to attack it, and healing
/// whoever gave it something.
#[test]
fn a_monster_aims() {
    use crate::npc::{Aim, Op};
    let mut game = Game::with_map(Map::new(arena(monster("Slime"))), Point::new(16, 46));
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
    let ops = vec![
        Op::Aim(Aim::Last),
        Op::Attack(100),
        Op::End,
        Op::Aim(Aim::Giver),
        uses("heal"),
        Op::End,
    ];
    let cookie = item_index("cookie");
    let racoon = Box::leak(Box::new(crate::battle::MonsterDef {
        ops: ops.leak(),
        turn: Some(0),
        items: Box::leak(Box::new([(cookie as u16, 3)])),
        dead: None,
        ..*kind_of(monster("Slime"))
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
    assert_eq!(game.party[0].hp, 100 + strength("heal"));
}

/// A monster that changes into another kind keeps its share of HP.
#[test]
fn a_monster_becomes_another() {
    use crate::npc::Op;
    let mut game = fight(monster("Slime"));
    let bat = monster("Bat");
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
    let mut game = fight(monster("Slime"));
    let before = game.npcs.len();
    let summoner = doing(vec![Op::Summon(monster("Bat")), Op::End]);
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
    let mut game = fight(monster("Slime"));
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

/// A spell of an element can set it off too, and of no other: what's left
/// is shared.
#[test]
fn a_spell_splits_a_monster() {
    use crate::{items::Spell, npc::Op};
    let after = |spell: &str| {
        let mut game = fight(monster("Slime"));
        let hero = &mut game.party[0];
        (hero.hp, hero.max_hp, hero.defense, hero.mp) = (999, 999, 999, 99);
        let skill = skill_index(spell);
        hero.learnt[skill] = 1;
        let mut elements = [None; 4];
        elements[Spell::Thunder as usize] = Some(0);
        let foe = crate::battle::MonsterDef {
            elements,
            turn: None,
            ..*doing(vec![Op::Split { full: false }, Op::End])
        };
        let fighting = game.battle.as_mut().unwrap();
        fighting.set_def(0, Box::leak(Box::new(foe)));
        fighting.set_enemy_most(0, 900);
        let start = fighting.enemy_count();
        fight_until(&mut game, &[], |game| {
            game.battle.as_ref().unwrap().commanding()
        });
        let battle = game.battle.as_mut().unwrap();
        battle.choose(battle::Choice::Skill(skill, Fighter::Enemy(0)));
        press_all(&mut game, &[A]);
        // Defending, below Skill.
        fight_until(&mut game, &DEFEND, |game| {
            game.battle.as_ref().unwrap().enemy_turns(0) >= 2
        });
        let battle = game.battle.as_ref().unwrap();
        let split = battle.enemy_count() > start;
        (battle.enemy_hp(0), split.then(|| battle.enemy_hp(start)))
    };
    let (left, other) = after("fire");
    assert!(left < 900 && other.is_none(), "split by fire");
    let (left, other) = after("bolt");
    let other = other.expect("not split by thunder");
    assert!(left < 450 && left - other <= 1, "{left} and {other}");
}

/// A monster eats, as the party would: shown while it heals.
#[test]
fn a_monster_uses_food() {
    use crate::npc::Op;
    let mut game = fight(monster("Slime"));
    let cookie = item_index("cookie");
    let eater = doing(vec![Op::UseOwn(cookie as u16), Op::End]);
    let fighting = game.battle.as_mut().unwrap();
    fighting.set_def(0, eater);
    fighting.set_enemy_hp(0, 5);
    let Effect::Heal(heal) = ITEMS[cookie].effect else {
        panic!("a cookie doesn't heal");
    };
    fight_until(&mut game, &DEFEND, |game| {
        game.battle.as_ref().unwrap().using() == Some(cookie)
    });
    lands(&mut game);
    let full = kind_of(monster("Slime")).hp;
    let fed = (5 + heal).min(full);
    assert_eq!(game.battle.as_ref().unwrap().enemy_hp(0), fed);
    // Once whole, it does what comes next: it attacks, as with nothing.
    let hp = game.party[0].hp;
    fight_until(&mut game, &DEFEND, |game| game.party[0].hp < hp);
}

/// A monster that steals takes something from the bag, never a key
/// item; beaten, it gives it back.
#[test]
fn a_monster_steals_and_gives_back() {
    let mut game = fight(monster("Slime"));
    game.inventory = [0; assets::ITEM_COUNT];
    let (apple, key) = (item_index("apple"), item_index("small-key"));
    (game.inventory[apple], game.inventory[key]) = (1, 1);
    let thief = Box::leak(Box::new(crate::battle::MonsterDef {
        ops: vec![uses("steal"), crate::npc::Op::End].leak(),
        turn: Some(0),
        dead: None,
        ..*kind_of(monster("Slime"))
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

/// A boss hit plays its frames of being hit, one after another, and
/// doesn't blink; a monster without them blinks.
#[test]
fn a_boss_hit_flinches() {
    let flinches = |name: &str| {
        let mut game = fight(monster("Slime"));
        let def = kind_of(monster(name));
        let battle = game.battle.as_mut().unwrap();
        battle.set_def(0, def);
        battle.set_enemy_hp(0, 999);
        let (mut frames, mut blinked) = (Vec::new(), false);
        for _ in 0..300 {
            let Some(battle) = &game.battle else {
                break;
            };
            let look = battle.look(Fighter::Enemy(0), &game.party);
            if look.act.is_some() && frames.last() != Some(&look.act) {
                frames.push(look.act);
            }
            blinked |= !look.visible;
            game.update(A);
            game.update(Buttons::default());
        }
        (frames, blinked)
    };
    let (frames, blinked) = flinches("Cyclops");
    assert!(
        frames.starts_with(&[0, 1, 2].map(|n| Some((crate::battle::Act::Flinch, n)))),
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
    let mut game = fight(monster("Slime"));
    let eye = item_index("cyclops-eye");
    let cyclops = kind_of(monster("Cyclops"));
    let battle = game.battle.as_mut().unwrap();
    battle.set_def(0, cyclops);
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
    let gold = cyclops.gold;
    let line = line.unwrap();
    let icon = |c: &char| ('\u{E000}'..='\u{F8FF}').contains(c);
    let text: std::string::String = line.chars().filter(|c| !icon(c)).collect();
    let named = |item: usize| ITEMS[item].name;
    let (scroll, eye) = (named(item_index("fury-scroll")), named(eye));
    assert_eq!(text, format!("Got {scroll}, {eye} and ${gold}"));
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
    let music = kind_of(game.npcs[cyclops].def.monster.unwrap()).music;
    let music = AudioEvent::Music(music.expect("boss music"));
    game.update(Buttons::default());
    assert!(game.take_audio().contains(&music));

    // The bag, the smoke bomb, confirmed: never works, and isn't used up.
    let bomb = assets::ITEM_IDS
        .iter()
        .position(|&id| id == "smoke-bomb")
        .unwrap();
    game.inventory[bomb] = 1;
    let mut tries = 0;
    while tries < 5 {
        if game.battle.as_ref().is_some_and(|b| b.commanding()) {
            for input in [X, Buttons::default(), A, Buttons::default(), A] {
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
    assert!(
        said.contains(ITEMS[item_index("cyclops-eye")].name),
        "{said}"
    );
}

/// Now and then a bat's bite drains: the hero loses what the bat gets
/// back.
#[test]
fn bats_drain() {
    let bat = monster("Bat");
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
    blow_over(&mut game, |_| {});
    let lost = hp - game.party[0].hp;
    assert!(lost > 0);
    let max = kind_of(bat).hp;
    assert_eq!(battle(&game).enemy_hp(0), (bat_hp + lost).min(max));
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
    blow_over(&mut game, |_| {});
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
    let turns = play(&mut game, &DEFEND, |game| {
        let message = battle(game).message();
        countered.set(countered.get() || battle(game).countering());
        let mut said = said.borrow_mut();
        if !message.is_empty() && said.last().is_none_or(|last: &String| last != message) {
            said.push(message.into());
        }
        flams_alive(game) == 2
    });
    // By its name, the two of them together.
    let called = battle(&game).message().to_owned();
    assert!(called.ends_with("Call: Flams"), "{called}");
    assert!(crate::rich::has_icons(&called));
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
        play(&mut game, &DEFEND, |game| battle(game).countering());
    }
    // Nobody vanished but what waits for the Cyclops to be beaten.
    assert!(game.npcs.iter().all(|n| !n.hidden || n.def.when.is_some()));
}

/// Rin walks behind the player into the monster: when the battle starts
/// she steps out beside him, a little back, and turns to it.
/// A skull's script: now and then, falling, it bites one last time,
/// then goes up in smoke.
#[test]
fn a_falling_skull_may_bite_once_more() {
    let skull = monster("Skull");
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
                blow_over(&mut game, |_| {});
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

/// Something a monster wants, in battle: for the party at first, as ever,
/// but it can go to the monster: it takes it, the battle's over, and what
/// that triggers runs, the player staying for it. It doesn't attack
/// meanwhile, and goes in a puff of smoke.
#[test]
fn a_gift_ends_the_battle() {
    use crate::npc::Op;
    static OPS: [Op; 5] = [
        Op::Lock(false),
        Op::Wait(4 * TICKS_PER_SECOND as u16),
        Op::Say("Fed."),
        Op::Vanish,
        Op::End,
    ];
    let first = arena(monster("Bear"));
    let bear = NpcDef {
        ops: &OPS,
        events: &[("test-fed", 0)],
        ..first.npcs[0]
    };
    let map = MapData {
        npcs: Box::leak(Box::new([bear])),
        ..*first
    };
    let honey = item_index("honey");
    let mut game = Game::with_map(Map::new(Box::leak(Box::new(map))), Point::new(46, 46));
    game.inventory[honey] = 2;
    let hero = &mut game.party[0];
    (hero.max_hp, hero.hp, hero.defense) = (200, 50, 999);
    game.update(Buttons::default());
    // Use, the honey: the hero eats it.
    fight_until(&mut game, &[X, A, A], |game| game.inventory[honey] == 1);
    assert!(game.battle.is_some());
    // Down past the party, to the bear.
    fight_until(&mut game, &[X, A, DOWN, A], |game| game.battle.is_none());
    assert_eq!(game.inventory[honey], 0);
    // Long past the moment after a battle when nobody attacks, trying to
    // walk away: the player stays for it.
    let stood = game.player.feet();
    let away = Buttons {
        left: true,
        ..Buttons::default()
    };
    for _ in 0..3 * TICKS_PER_SECOND {
        game.update(away);
    }
    assert!(game.battle.is_none(), "it attacked");
    assert_eq!(game.player.feet(), stood, "walked away");
    let mut puffed = false;
    for i in 0..4 * TICKS_PER_SECOND {
        if game.dialogue.is_some() && i % 20 == 0 {
            game.update(A);
        }
        game.update(Buttons::default());
        puffed |= !game.puffs.is_empty();
        assert!(game.battle.is_none(), "it attacked");
    }
    assert!(game.npcs[0].hidden && puffed, "didn't go");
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
    let ops: &'static [crate::npc::Op] = Box::leak(Box::new([
        crate::npc::Op::UseOwn(rock),
        crate::npc::Op::End,
    ]));
    let caster = Box::leak(Box::new(crate::battle::MonsterDef {
        ops,
        turn: Some(0),
        ..*kind_of(monster("Slime"))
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

/// Sap, an ice spell, takes MP from whoever in the party has most, no
/// more than they have, the number white with "MP".
#[test]
fn sap_takes_mp() {
    let (mut game, _) = scroll_fight("Snake", "rock-scroll");
    let _ = game.party.push(Stats::new(1));
    let ops = vec![uses("sap"), crate::npc::Op::End].leak();
    let sapper = Box::leak(Box::new(crate::battle::MonsterDef {
        ops,
        turn: Some(0),
        ..*kind_of(monster("Slime"))
    }));
    game.battle.as_mut().unwrap().set_def(0, sapper);
    for stats in game.party.iter_mut() {
        (stats.max_hp, stats.hp, stats.defense) = (999, 999, 999);
    }
    (game.party[0].mp, game.party[1].mp) = (2, 10);
    fight_until(&mut game, &DEFEND, |game| game.party[1].mp < 10);
    assert_eq!(
        (game.party[0].mp, game.party[1].mp),
        (2, 10 - strength("sap"))
    );
    (game.party[0].mp, game.party[1].mp) = (2, 1);
    fight_until(&mut game, &DEFEND, |game| game.party[0].mp < 2);
    assert_eq!((game.party[0].mp, game.party[1].mp), (0, 1));
    let [hp, _, _, lost] = game.battle.as_ref().unwrap().numbers();
    assert!(hp.is_empty() && lost.ends_with(&[2]), "{lost:?}");
}

/// A monster's skills take its MP: without enough for one, it goes on in its
/// script, and what it said for that is taken back. What it saps is its own,
/// to its most; and it can't be sapped for more than it has.
#[test]
fn a_monsters_skills_take_its_mp() {
    use crate::npc::Op;
    let (fire, sap) = (skill_index("fire"), skill_index("sap"));
    let mp = assets::SKILLS[fire].mp;
    let shouts = crate::battle::MonsterDef {
        mp: mp + 1,
        ..*doing(vec![
            Op::Say("Burn!"),
            Op::Skill(fire as u16),
            Op::Attack(100),
        ])
    };
    let mut game = fight(monster("Slime"));
    let hero = &mut game.party[0];
    (hero.max_hp, hero.hp, hero.mp, hero.max_mp) = (9999, 9999, 50, 99);
    let battle = game.battle.as_mut().unwrap();
    battle.set_def(0, Box::leak(Box::new(shouts)));
    battle.set_enemy_hp(0, 9999);
    fight_until(&mut game, &DEFEND, |game| game.party[0].hp < 9999);
    let battle = game.battle.as_mut().unwrap();
    assert_eq!((battle.message(), battle.enemy_mp(0)), ("Burn!", 1));
    blow_over(&mut game, |_| {});
    let hp = game.party[0].hp;
    fight_until(&mut game, &DEFEND, |game| {
        let battle = game.battle.as_ref().unwrap();
        assert!(battle.spell_at_party().is_none(), "cast without the MP");
        game.party[0].hp < hp
    });
    let battle = game.battle.as_mut().unwrap();
    assert_eq!((battle.message(), battle.enemy_mp(0)), ("", 1));
    fight_until(&mut game, &DEFEND, |game| {
        game.battle.as_ref().unwrap().commanding()
    });
    let battle = game.battle.as_mut().unwrap();
    game.party[0].learnt[sap] = 1;
    battle.try_cast(&mut game.party, 0, sap, Fighter::Enemy(0));
    game.party[0].learnt[sap] = 0;
    let had = game.party[0].mp;
    fight_until(&mut game, &[], |game| game.party[0].mp > had);
    assert_eq!(game.party[0].mp, had + 1, "all it had");

    // Dry, it draws all it can, then only up to its most.
    let drawn = strength("sap");
    let thirsty = crate::battle::MonsterDef {
        mp: drawn + 1,
        ..*doing(vec![Op::Skill(sap as u16)])
    };
    let battle = game.battle.as_mut().unwrap();
    battle.set_def(0, Box::leak(Box::new(thirsty)));
    battle.set_enemy_mp(0, 0);
    for has in [drawn, drawn + 1] {
        let mp = game.party[0].mp;
        fight_until(&mut game, &DEFEND, |game| game.party[0].mp < mp);
        assert_eq!(game.battle.as_ref().unwrap().enemy_mp(0), has);
    }
}

/// What's a skill always lands, whoever's, however lucky who it's at; a
/// plain attack doesn't.
#[test]
fn skills_never_miss() {
    use crate::npc::Op;
    let trip = skill_index("trip");
    let missed = |op: Op, tech: bool| {
        let mut game = fight(monster("Slime"));
        let lucky = crate::battle::MonsterDef {
            luck: 1,
            ..*doing(vec![op])
        };
        let hero = &mut game.party[0];
        (hero.max_hp, hero.hp, hero.mp) = (9999, 9999, 999);
        hero.learnt[trip] = 1;
        let battle = game.battle.as_mut().unwrap();
        battle.set_def(0, Box::leak(Box::new(lucky)));
        battle.set_enemy_hp(0, 9999);
        battle.set_steady(false);
        let misses = std::cell::Cell::new(0);
        for _ in 0..20 {
            fight_until(&mut game, &[], |game| {
                game.battle.as_ref().unwrap().commanding()
            });
            let battle = game.battle.as_mut().unwrap();
            match tech {
                true => _ = battle.try_cast(&mut game.party, 0, trip, Fighter::Enemy(0)),
                false => battle.skip(),
            }
            for _ in 0..200 {
                let battle = game.battle.as_ref().unwrap();
                if battle.commanding() {
                    break;
                }
                let miss = battle.popup_texts().iter().any(|text| text == "Miss");
                misses.set(misses.get() + u32::from(miss));
                game.update(PRESS_NONE);
            }
        }
        misses.get()
    };
    assert!(missed(Op::Attack(100), false) > 0);
    assert_eq!(missed(Op::Skill(trip as u16), true), 0);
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
        let mut game = Game::with_map(Map::new(arena(monster("Slime"))), Point::new(16, 46));
        game.inventory[assets::CARD_CASE] = case;
        let right = Buttons {
            right: true,
            ..Buttons::default()
        };
        while game.battle.is_none() {
            game.update(right);
        }
        // Strong only now, or the slime would run.
        (game.party[0].attack, game.party[0].defense) = (999, 999);
        let dropper = Box::leak(Box::new(crate::battle::MonsterDef {
            ops: &OPS,
            dead: Some(0),
            ..*kind_of(monster("Slime"))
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

/// A monster gathers itself for a turn, a bubble over it all the while, and
/// strikes three times as hard the next; not on someone defending.
#[test]
fn a_big_blow_is_warned_of() {
    use crate::npc::Op;
    const BUBBLE: u8 = 21;
    let foe = doing(vec![
        Op::JumpIfSelf {
            flag: 0,
            value: true,
            target: 4,
        },
        Op::SetSelf(0),
        Op::Emote(BUBBLE, None),
        Op::Pass,
        Op::ClearSelf(0),
        Op::Attack(300),
    ]);
    let emote = |game: &Game| game.battle.as_ref().unwrap().emote_of(0);
    for (doing, most, least) in [
        // Up to half as much again, by luck.
        (&[A, A][..], 200 - 3 * foe.attack, 0),
        (&DEFEND, 199, 200 - foe.attack * 3 / 2),
    ] {
        let mut game = fight(monster("Slime"));
        game.battle.as_mut().unwrap().set_def(0, foe);
        let hero = &mut game.party[0];
        (hero.hp, hero.max_hp, hero.attack, hero.defense) = (200, 200, 1, 0);
        fight_until(&mut game, doing, |game| emote(game).is_some());
        assert_eq!((emote(&game), game.party[0].hp), (Some(BUBBLE), 200));
        fight_until(&mut game, doing, |game| game.party[0].hp < 200);
        assert_eq!(emote(&game), None);
        let hp = game.party[0].hp;
        assert!((least..=most).contains(&hp), "{hp}");
    }
}

/// A dish a monster eats is for everyone hurt on its side at once.
#[test]
fn monsters_heal_all() {
    let mut game = cyclops_hall();
    game.party[0].defense = 999;
    let up = Buttons {
        up: true,
        ..Buttons::default()
    };
    for _ in 0..200 {
        if game.battle.is_some() {
            break;
        }
        game.update(up);
    }
    // The Cyclops has a dish for all, its two Flams hurt.
    let dish = |i: &usize| matches!(ITEMS[*i].effect, Effect::HealAll(_));
    let dish = (0..ITEMS.len()).find(dish).unwrap();
    let Effect::HealAll(heals) = ITEMS[dish].effect else {
        panic!()
    };
    let ops = vec![
        crate::npc::Op::UseOwn(dish as u16),
        crate::npc::Op::Attack(100),
    ];
    let cyclops = monster("Cyclops");
    let healer = Box::leak(Box::new(crate::battle::MonsterDef {
        ops: ops.leak(),
        turn: Some(0),
        attacked: None,
        ..*kind_of(cyclops)
    }));
    let battle = game.battle.as_mut().unwrap();
    battle.set_def(0, healer);
    battle.set_enemy_hp(1, 1);
    battle.set_enemy_hp(2, 1);
    let hp = |game: &Game, e| game.battle.as_ref().unwrap().enemy_hp(e);
    // Defend until it does.
    fight_until(&mut game, &DEFEND, |game| hp(game, 1) > 1);
    assert_eq!((hp(&game, 1), hp(&game, 2)), (1 + heals, 1 + heals));
}

/// A monster heals a hurt one of its side, itself too.
#[test]
fn monsters_heal() {
    let mut game = Game::with_map(Map::new(arena(monster("Slime"))), Point::new(16, 46));
    game.party[0].defense = 999;
    game.party[0].attack = 1;
    let right = Buttons {
        right: true,
        ..Buttons::default()
    };
    while game.battle.is_none() {
        game.update(right);
    }
    let ops = vec![uses("heal"), crate::npc::Op::Attack(100)];
    let healer = Box::leak(Box::new(crate::battle::MonsterDef {
        ops: ops.leak(),
        turn: Some(0),
        ..*kind_of(monster("Slime"))
    }));
    game.battle.as_mut().unwrap().set_def(0, healer);
    let full = kind_of(monster("Slime")).hp;
    let hp = |game: &Game| game.battle.as_ref().unwrap().enemy_hp(0);
    // Struck for 1, it heals itself back to full.
    fight_until(&mut game, &[A, A], |game| hp(game) < full);
    fight_until(&mut game, &[], |game| hp(game) == full);
}

/// Two slimes against the Hero and Rin, hard to hurt, the first of them
/// doing only `ops`, the others nothing, seldom.
fn two_foes(ops: Vec<crate::npc::Op>) -> Game {
    use crate::npc::Op;
    let mut game = cyclops_hall();
    let _ = game.party.push(Stats::new(1));
    for stats in &mut game.party {
        (stats.hp, stats.max_hp, stats.defense) = (999, 999, 50);
    }
    let up = Buttons {
        up: true,
        ..Buttons::default()
    };
    while game.battle.is_none() {
        game.update(up);
    }
    let battle = game.battle.as_mut().unwrap();
    battle.set_def(0, doing(ops));
    for e in 1..battle.enemy_count() {
        let slow = crate::battle::MonsterDef {
            speed: 1,
            ..*doing(vec![Op::Pass])
        };
        battle.set_def(e, Box::leak(Box::new(slow)));
    }
    battle.set_enemy_hp(0, 999);
    game
}

/// Bracing itself, a monster takes less from a strike till its next turn,
/// ringed as with Guard.
#[test]
fn a_monster_defends() {
    use crate::npc::Op;
    let hurt = |op| {
        let mut game = fight(monster("Slime"));
        let hero = &mut game.party[0];
        (hero.attack, hero.hp, hero.max_hp) = (60, 999, 999);
        let braced = Box::leak(Box::new(crate::battle::MonsterDef {
            defense: 40,
            ..*doing(vec![op])
        }));
        let battle = game.battle.as_mut().unwrap();
        battle.set_def(0, braced);
        battle.set_enemy_hp(0, 999);
        fight_until(&mut game, &DEFEND, |game| {
            let battle = game.battle.as_ref().unwrap();
            battle.enemy_turns(0) == 1 && battle.commanding()
        });
        let battle = game.battle.as_mut().unwrap();
        let ringed = battle.rings(Fighter::Enemy(0)).len();
        battle.reseed(7);
        fight_until(&mut game, &[A, A], |game| {
            game.battle.as_ref().unwrap().enemy_hp(0) < 999
        });
        (999 - game.battle.as_ref().unwrap().enemy_hp(0), ringed)
    };
    let ((open, plain), (braced, ringed)) = (hurt(Op::Pass), hurt(Op::Defend));
    assert!(braced < open, "{braced}, {open}");
    assert_eq!((plain, ringed), (0, 1));
}

/// Haste goes to a friend before its own, once each, whoever casts it
/// hopping; then there's nobody to help, and the script goes on.
#[test]
fn a_monster_hastes_its_friends() {
    use crate::{items::Boost, npc::Op};
    let mut game = two_foes(vec![uses("haste"), Op::Say("Hm."), Op::Pass]);
    let foes = game.battle.as_ref().unwrap().enemy_count();
    let hasted = |game: &Game| {
        let boost = |e: &usize| game.battle.as_ref().unwrap().boost(Fighter::Enemy(*e));
        let hasted = (0..foes).filter(|e| boost(e) == Some(Boost::Haste));
        hasted.collect::<Vec<_>>()
    };
    fight_until(&mut game, &DEFEND, |game| !hasted(game).is_empty());
    assert_ne!(hasted(&game), [0], "itself first");
    let hopping = |game: &Game| {
        let battle = game.battle.as_ref().unwrap();
        let hops = |e: &usize| battle.look(Fighter::Enemy(*e), &game.party).hop > 0;
        (0..foes).filter(hops).collect::<Vec<_>>()
    };
    fight_until(&mut game, &[], |game| !hopping(game).is_empty());
    assert_eq!(hopping(&game), [0]);
    let said = |game: &Game| game.battle.as_ref().unwrap().message() == "Hm.";
    fight_until(&mut game, &DEFEND, said);
    assert_eq!(hasted(&game).len(), foes);
}

/// A stare rings whom it's at in red, and its next turn is a hard blow at
/// them, whatever its script would do.
#[test]
fn a_monster_stares_then_strikes() {
    let mut game = two_foes(vec![uses("scan")]);
    let ringed = |game: &Game| {
        let battle = game.battle.as_ref().unwrap();
        let ringed = (0..2).filter(|&m| !battle.rings(Fighter::Party(m)).is_empty());
        ringed.collect::<Vec<_>>()
    };
    fight_until(&mut game, &DEFEND, |game| !ringed(game).is_empty());
    let [seen] = ringed(&game)[..] else {
        panic!("{:?}", ringed(&game));
    };
    assert_eq!([game.party[0].hp, game.party[1].hp], [999, 999]);
    fight_until(&mut game, &DEFEND, |game| {
        game.party.iter().any(|stats| stats.hp < 999)
    });
    assert!(game.party[seen].hp < 999, "the other was hit");
    assert_eq!(ringed(&game), []);
}

/// Behind a Mirror already, a monster does something else.
#[test]
fn one_mirror_at_a_time() {
    use crate::npc::Op;
    let mut game = fight(monster("Slime"));
    let battle = game.battle.as_mut().unwrap();
    battle.set_def(0, doing(vec![uses("mirror"), Op::Say("Hm."), Op::Pass]));
    battle.set_enemy_hp(0, 999);
    let battle = |game: &Game| game.battle.as_ref().unwrap().message() == "Hm.";
    fight_until(&mut game, &DEFEND, battle);
    let turns = game.battle.as_ref().unwrap().enemy_turns(0);
    assert_eq!(turns, 2);
}

/// A monster's next turn is as far away as the rank of what it does, as
/// the party's: Defend sooner, a slow technique later.
#[test]
fn rank_counts_for_monsters() {
    use crate::npc::Op;
    let wait = |op: Op| {
        let mut game = fight(monster("Slime"));
        let hero = &mut game.party[0];
        (hero.hp, hero.max_hp, hero.defense) = (999, 999, 999);
        let battle = game.battle.as_mut().unwrap();
        battle.set_def(0, doing(vec![op]));
        battle.set_enemy_hp(0, 999);
        fight_until(&mut game, &DEFEND, |game| {
            game.battle.as_ref().unwrap().enemy_turns(0) == 1
        });
        game.battle.as_ref().unwrap().wait_of(Fighter::Enemy(0))
    };
    let slow = "falling-petals";
    let rank = u32::from(assets::SKILLS[skill_index(slow)].rank);
    assert_ne!(rank, 3);
    let usual = wait(Op::Attack(100));
    assert_eq!(wait(uses(slow)), usual * rank / 3);
    assert_eq!(wait(Op::Defend), usual * 2 / 3);
}

/// A monster doing a skill hops, whether it casts or strikes, and the skill's
/// name is all that's said. With the Tile Bag, X takes out what it's written in,
/// and the fight waits till it's put away; without the bag, nothing.
#[test]
fn what_a_monster_does_can_be_read() {
    let tiled = |kind: fn(&defs::Kind) -> bool| {
        let fits = |&s: &usize| kind(&assets::SKILLS[s].kind) && crate::tiles::written(s).is_some();
        (0..assets::SKILL_COUNT).find(fits).unwrap()
    };
    let spell = tiled(|kind| matches!(kind, defs::Kind::Spell(..)));
    let tech = tiled(|kind| matches!(kind, defs::Kind::Tech(_, defs::Reach::One)));
    let unrolled = crate::tiles::UNROLLED;
    for (skill, bag) in [(spell, true), (tech, true), (tech, false)] {
        let mut game = fight(monster("Slime"));
        game.inventory[assets::TILE_BAG] = u8::from(bag);
        (game.party[0].hp, game.party[0].max_hp) = (999, 999);
        let uses = vec![crate::npc::Op::Skill(skill as u16), crate::npc::Op::End];
        let battle = game.battle.as_mut().unwrap();
        battle.set_def(0, doing(uses));
        battle.set_enemy_hp(0, 999);
        let foe = battle::Fighter::Enemy(0);
        let now = |game: &Game| game.battle.as_ref().unwrap().read_now();
        fight_until(&mut game, &DEFEND, |game| {
            game.battle.as_ref().unwrap().doing().is_some()
        });
        let battle = game.battle.as_ref().unwrap();
        assert_eq!(battle.doing(), Some(assets::SKILLS[skill].name));
        assert_eq!((battle.message(), now(&game)), ("", (bag, None)));
        // It's up in the air before its blow lands.
        fight_until(&mut game, &[], |game| {
            assert_eq!(game.party[0].hp, 999, "no hop");
            let battle = game.battle.as_ref().unwrap();
            battle.look(foe, &game.party).hop > 0
        });
        // Out, it stays, and all else with it.
        game.update(X);
        for _ in 0..600 {
            game.update(PRESS_NONE);
        }
        let read = bag.then_some((assets::SKILLS[skill].tiles, unrolled));
        assert_eq!(now(&game).1, read);
        assert_eq!(game.party[0].hp == 999, bag);
        if !bag {
            continue;
        }
        // Put away, it rolls up, and the blow lands.
        game.update(A);
        for _ in 0..unrolled {
            game.update(PRESS_NONE);
        }
        assert_eq!(now(&game).1, None);
        fight_until(&mut game, &[], |game| game.party[0].hp < 999);
    }
}

/// Whatever a monster does against the party is written in tiles; but for
/// copying, which is read as what's copied is.
#[test]
fn all_monsters_do_is_written() {
    for monster in assets::MONSTERS {
        for op in monster.ops {
            let crate::npc::Op::Skill(skill) = *op else {
                continue;
            };
            let def = skills::def(skill.into());
            let mimes = matches!(def.kind, defs::Kind::Mime { .. });
            assert_eq!(
                def.tiles.is_empty(),
                mimes,
                "{}'s {}",
                monster.name,
                &*def.name
            );
        }
    }
}

/// What a monster does is named for a second at least, its turn over sooner, and
/// beside what it says as it does it.
#[test]
fn what_a_monster_does_is_named_long_enough() {
    let mut game = fight(monster("Slime"));
    (game.party[0].hp, game.party[0].max_hp, game.party[0].mp) = (999, 999, 20);
    let uses = vec![
        crate::npc::Op::Say("Ink!"),
        crate::npc::Op::Skill(skill_index("sap") as u16),
        crate::npc::Op::End,
    ];
    game.battle.as_mut().unwrap().set_def(0, doing(uses));
    fight_until(&mut game, &DEFEND, |game| {
        game.battle.as_ref().unwrap().doing().is_some()
    });
    let mut named = 0;
    while game.battle.as_ref().unwrap().doing().is_some() {
        assert_eq!(game.battle.as_ref().unwrap().message(), "Ink!");
        game.update(PRESS_NONE);
        named += 1;
    }
    assert!((60..90).contains(&named), "{named} ticks");
}
