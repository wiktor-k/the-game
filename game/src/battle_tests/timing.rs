//! A pressed as a blow lands, see `battle/timing.rs`; and a double that
//! takes two monsters.

use super::*;
use crate::{battle::MonsterDef, npc::Op};
use defs::Kind;

/// The Hero, hard to fell, against a monster that hardly acts, with 999 HP.
fn sparring() -> Game {
    let mut game = fight(monster("Slime"));
    let hero = &mut game.party[0];
    (hero.hp, hero.max_hp, hero.mp, hero.max_mp) = (999, 999, 99, 99);
    hero.attack = 40;
    let foe = MonsterDef {
        attacked: None,
        hit: None,
        casts: [None; 4],
        element: None,
        ..*doing(vec![Op::Pass])
    };
    let battle = game.battle.as_mut().unwrap();
    battle.set_def(0, Box::leak(Box::new(foe)));
    battle.set_enemy_most(0, 999);
    fight_until(&mut game, &[], |game| {
        game.battle.as_ref().unwrap().commanding()
    });
    game
}

/// The Hero does `choice`, A pressed whenever `press` says, given how many
/// ticks have gone and whether it'd be on time: what the monster lost, and
/// what the numbers said.
fn blow(choice: battle::Choice, press: impl Fn(u16, bool) -> bool) -> (u16, Vec<String>) {
    let mut game = sparring();
    game.battle.as_mut().unwrap().choose(choice);
    press_all(&mut game, &[A]);
    let mut said: Vec<String> = Vec::new();
    for tick in 0..120 {
        let battle = game.battle.as_ref().unwrap();
        let now = battle.on_time() == Some(true);
        for text in battle.popup_texts() {
            if !said.contains(&text) {
                said.push(text);
            }
        }
        game.update(match press(tick, now) {
            true => A,
            false => PRESS_NONE,
        });
        if game.battle.as_ref().unwrap().commanding() {
            break;
        }
    }
    (999 - game.battle.as_ref().unwrap().enemy_hp(0), said)
}

/// A blow on time lands a quarter harder, once, the rest its own number;
/// too soon, it doesn't, however often A's pressed after.
#[test]
fn a_blow_on_time_lands_harder() {
    let attack = battle::Choice::Attack(0);
    let (plain, said) = blow(attack, |_, _| false);
    assert_eq!(said, [format!("{plain}")]);
    let more = plain.div_ceil(4);
    let both = [format!("{plain}"), format!("+{more}")];
    assert_eq!(blow(attack, |_, now| now), (plain + more, both.to_vec()));
    // Right away, and on: the first press is the one.
    assert_eq!(blow(attack, |tick, _| tick % 2 == 0).0, plain);
}

/// A spell too; what heals has nothing to time.
#[test]
fn spells_are_timed_too() {
    let mut game = sparring();
    let bolt = skill_index("bolt");
    let cast = |timed: bool| {
        let mut game = sparring();
        game.party[0].learnt[bolt] = 1;
        let battle = game.battle.as_mut().unwrap();
        battle.choose(battle::Choice::Skill(bolt, Fighter::Enemy(0)));
        press_all(&mut game, &[A]);
        fight_until(&mut game, &[], |game| {
            game.battle.as_ref().unwrap().on_time() == Some(true)
        });
        press_all(&mut game, &[if timed { A } else { PRESS_NONE }]);
        for _ in 0..60 {
            game.update(PRESS_NONE);
        }
        999 - game.battle.as_ref().unwrap().enemy_hp(0)
    };
    let plain = cast(false);
    assert_eq!(cast(true), plain + plain.div_ceil(4));
    let heal = skill_index("heal");
    let hero = &mut game.party[0];
    (hero.learnt[heal], hero.hp) = (1, 500);
    let battle = game.battle.as_mut().unwrap();
    battle.choose(battle::Choice::Skill(heal, Fighter::Party(0)));
    press_all(&mut game, &[A]);
    fight_until(&mut game, &[], |game| {
        assert_eq!(game.battle.as_ref().unwrap().on_time(), None);
        game.party[0].hp > 500
    });
}

/// A monster's strikes are on time by its own `(timed n)`.
#[test]
fn a_monster_on_time() {
    let struck = |timed| {
        let mut game = sparring();
        let foe = MonsterDef {
            attack: 60,
            speed: 60,
            timed,
            attacked: None,
            hit: None,
            ..*doing(vec![Op::Attack(100)])
        };
        let battle = game.battle.as_mut().unwrap();
        battle.set_def(0, Box::leak(Box::new(foe)));
        fight_until(&mut game, &DEFEND, |game| game.party[0].hp < 999);
        let said = game.battle.as_ref().unwrap().popup_texts();
        (999 - game.party[0].hp, said)
    };
    let (plain, said) = struck(0);
    assert!(said.iter().all(|t| !t.starts_with('+')), "{said:?}");
    let (hard, said) = struck(100);
    assert_eq!(hard, plain + plain.div_ceil(4));
    assert!(
        said.contains(&format!("+{}", plain.div_ceil(4))),
        "{said:?}"
    );
}

/// A monster's `op` at the Hero, A pressed whenever `press` says, given
/// whether it'd be on time; `ready` sets the battle up. What it took, and
/// what the numbers said.
fn struck(
    op: Op,
    press: impl Fn(bool) -> bool,
    ready: impl Fn(&mut battle::Battle),
) -> (u16, Vec<String>) {
    let mut game = sparring();
    game.party[0].attack = 1;
    let foe = MonsterDef {
        attack: 60,
        speed: 60,
        attacked: None,
        hit: None,
        ..*doing(vec![op])
    };
    let battle = game.battle.as_mut().unwrap();
    battle.set_def(0, Box::leak(Box::new(foe)));
    battle.set_wait(Fighter::Enemy(0), 0);
    battle.choose(battle::Choice::Defend);
    press_all(&mut game, &[A]);
    fight_until(&mut game, &[], |game| {
        let playing = game.battle.as_ref().unwrap().playing();
        playing.is_some_and(|(_, lands)| lands.is_some())
    });
    ready(game.battle.as_mut().unwrap());
    let mut said: Vec<String> = Vec::new();
    for _ in 0..200 {
        let battle = game.battle.as_ref().unwrap();
        if battle.playing().is_none() {
            break;
        }
        let now = battle.on_time() == Some(true);
        game.update(if press(now) { A } else { PRESS_NONE });
        for text in game.battle.as_ref().unwrap().popup_texts() {
            if !said.contains(&text) {
                said.push(text);
            }
        }
    }
    (999 - game.party[0].hp, said)
}

/// A monster's blow parried on time takes a quarter less, a spell's too;
/// too soon or not at all, and asleep, all of it.
#[test]
fn a_blow_parried_takes_less() {
    let fire = skill_index("fire") as u16;
    for op in [Op::Attack(100), Op::Skill(fire)] {
        let (all, said) = struck(op, |_| false, |_| {});
        assert_eq!(said, [format!("{all}")]);
        let less = all - all.div_ceil(4);
        let both = [format!("{less}"), format!("-{}", all - less)];
        let parried = struck(op, |now| now, |_| {});
        assert_eq!(parried, (less, both.to_vec()));
        assert_eq!(struck(op, |_| true, |_| {}).0, all, "too soon");
        let sleeps = |battle: &mut battle::Battle| {
            battle.give_status(0, defs::Status::Sleep);
        };
        assert_eq!(struck(op, |now| now, sleeps).0, all, "asleep");
    }
}

/// Two monsters do a double that heals: all of their side, the other's next
/// turn waiting; alone, its script goes on.
#[test]
fn a_double_of_monsters() {
    let double = (0..assets::SKILL_COUNT)
        .find(|&s| crate::skills::mends(s))
        .unwrap();
    let Kind::Double { hit, tech, spell } = assets::SKILLS[double].kind else {
        unreachable!()
    };
    let Kind::Heal(heals) = assets::SKILLS[spell].kind else {
        unreachable!()
    };
    let slime = monster("Slime");
    let pair = |giver: &'static [u16]| {
        let mut game = Game::with_map(Map::new(arena_of(&[slime, slime])), Point::new(46, 46));
        game.update(PRESS_NONE);
        gather(&mut game);
        let hero = &mut game.party[0];
        (hero.hp, hero.max_hp, hero.defense) = (999, 999, 999);
        let battle = game.battle.as_mut().unwrap();
        let known: &'static [u16] = vec![tech as u16].leak();
        let foe = |ops, skills| -> &'static MonsterDef {
            Box::leak(Box::new(MonsterDef {
                skills,
                ..*doing(ops)
            }))
        };
        battle.set_def(0, foe(vec![Op::Skill(double as u16), Op::Defend], known));
        battle.set_def(1, foe(vec![Op::Pass], giver));
        for e in 0..2 {
            battle.set_enemy_most(e, 900);
            battle.set_enemy_hp(e, 400);
        }
        // The first one's turn, then what it does.
        battle.set_wait(Fighter::Enemy(1), 5000);
        fight_until(&mut game, &DEFEND, |game| {
            game.battle.as_ref().unwrap().enemy_turns(0) >= 1
        });
        let before = game.battle.as_ref().unwrap().wait_of(Fighter::Enemy(1));
        for _ in 0..150 {
            game.update(PRESS_NONE);
        }
        let battle = game.battle.as_ref().unwrap();
        ([0, 1].map(|e| battle.enemy_hp(e)), before)
    };
    let mended = 400 + (u32::from(heals) * u32::from(hit) / 100) as u16;
    let (healed, waits) = pair(vec![spell as u16].leak());
    assert_eq!(healed, [mended; 2]);
    let (alone, usual) = pair(&[]);
    assert_eq!(alone, [400; 2], "done alone");
    assert!(waits > usual, "the other didn't wait: {waits}, {usual}");
}
