//! Blows held back till the next turn: who lands them, on whom, and what
//! breaks them; and stances, answering a strike.

use super::*;
use crate::{battle::MonsterDef, npc::Op};
use defs::Kind;

/// A charge a monster's script uses, broken by an element or a hard blow,
/// and that element.
fn charge() -> (usize, crate::items::Spell, u8) {
    let both = |s: usize| match assets::SKILLS[s].kind {
        Kind::Charge {
            element: Some(element),
            blow: Some(blow),
            ..
        } => Some((s, element, blow)),
        _ => None,
    };
    (0..assets::SKILL_COUNT).find_map(both).unwrap()
}

/// The Hero, hard to fell, against a monster that only does `op`.
fn against(op: Op) -> Game {
    let mut game = fight(monster("Slime"));
    let hero = &mut game.party[0];
    (hero.hp, hero.max_hp, hero.defense) = (999, 999, 0);
    (hero.mp, hero.max_mp) = (99, 99);
    let battle = game.battle.as_mut().unwrap();
    let foe = MonsterDef {
        attack: 20,
        attacked: None,
        hit: None,
        elements: [None; 4],
        ..*doing(vec![op])
    };
    battle.set_def(0, Box::leak(Box::new(foe)));
    battle.set_enemy_most(0, 999);
    game
}

fn holding(game: &Game, who: Fighter) -> bool {
    game.battle.as_ref().unwrap().holding(who).is_some()
}

const FOE: Fighter = Fighter::Enemy(0);
const HERO: Fighter = Fighter::Party(0);

/// A monster's: ringed as it holds it, nothing lands; on its next turn,
/// all of it, but on whoever defends no more than any other blow.
#[test]
fn a_blow_held_back_lands_next_turn() {
    let (skill, ..) = charge();
    let Kind::Charge { hit, .. } = assets::SKILLS[skill].kind else {
        panic!()
    };
    let lost = |inputs: &[Buttons]| {
        let mut game = against(Op::Skill(skill as u16));
        fight_until(&mut game, inputs, |game| holding(game, FOE));
        assert_eq!(game.party[0].hp, 999);
        assert_eq!(game.battle.as_ref().unwrap().rings(FOE).len(), 1);
        // Weak blows don't break it.
        game.party[0].attack = 1;
        fight_until(&mut game, inputs, |game| game.party[0].hp < 999);
        assert!(!holding(&game, FOE));
        assert_eq!(game.battle.as_ref().unwrap().enemy_turns(0), 2);
        999 - game.party[0].hp
    };
    let least = 20 * hit / 100;
    let whole = lost(&[A, A]);
    assert!((least..=least * 3 / 2).contains(&whole), "{whole}");
    let guarded = lost(&DEFEND);
    assert!((20..=30).contains(&guarded), "{guarded}");
}

/// Held back for someone, whoever struck last say, it rings them in red;
/// for anyone, nobody knows yet.
#[test]
fn a_blow_held_for_someone_rings_them() {
    let skill = Op::Skill(charge().0 as u16);
    let last = Op::Aim(defs::Aim::Last);
    for (ops, ringed) in [(vec![last, skill], 1), (vec![skill], 0)] {
        let mut game = against(skill);
        let battle = game.battle.as_mut().unwrap();
        battle.set_def(0, doing(ops));
        battle.set_enemy_most(0, 999);
        game.party[0].attack = 1;
        let struck = |game: &Game| game.battle.as_ref().unwrap().enemy_hp(0) < 999;
        fight_until(&mut game, &[A, A], struck);
        fight_until(&mut game, &DEFEND, |game| !holding(game, FOE));
        fight_until(&mut game, &DEFEND, |game| holding(game, FOE));
        assert_eq!(game.battle.as_ref().unwrap().rings(HERO).len(), ringed);
    }
}

/// A boss with frames of it holds what it strikes with up till the blow
/// lands, then is seen striking, then stands as before.
#[test]
fn a_boss_is_seen_raising_and_striking() {
    use crate::battle::Act;
    let Some(boss) = (assets::MONSTERS.iter()).find(|m| m.raise.is_some() && m.strike.is_some())
    else {
        return;
    };
    let mut game = against(Op::Pass);
    let charge = Op::Skill(charge().0 as u16);
    let foe = MonsterDef {
        sprite: boss.sprite,
        raise: boss.raise,
        strike: boss.strike,
        anim: boss.anim,
        ..*doing(vec![charge])
    };
    let battle = game.battle.as_mut().unwrap();
    battle.set_def(0, Box::leak(Box::new(foe)));
    battle.set_enemy_most(0, 999);
    let act = |game: &Game| {
        let look = game.battle.as_ref().unwrap().look(FOE, &game.party);
        look.act.map(|(act, _)| act)
    };
    assert_eq!(act(&game), None);
    fight_until(&mut game, &DEFEND, |game| holding(game, FOE));
    fight_until(&mut game, &DEFEND, |game| act(game) != Some(Act::Raise));
    assert!(!holding(&game, FOE), "down too soon");
    fight_until(&mut game, &DEFEND, |game| act(game) == Some(Act::Strike));
    fight_until(&mut game, &DEFEND, |game| act(game).is_none());
}

/// Its element breaks it, and a hard blow; then it starts over.
#[test]
fn what_breaks_a_blow() {
    let (skill, element, blow) = charge();
    let hurt = |game: &Game| game.battle.as_ref().unwrap().enemy_hp(0) < 999;
    let breaks = |spell: Option<&str>, attack: u16| {
        let mut game = against(Op::Skill(skill as u16));
        fight_until(&mut game, &DEFEND, |game| holding(game, FOE));
        let (hero, battle) = (&mut game.party, game.battle.as_mut().unwrap());
        hero[0].attack = attack;
        match spell {
            Some(spell) => {
                let spell = skill_index(spell);
                hero[0].learnt[spell] = 1;
                battle.try_cast(hero, 0, spell, FOE);
                fight_until(&mut game, &DEFEND, hurt);
            }
            None => fight_until(&mut game, &[A, A], hurt),
        }
        !holding(&game, FOE)
    };
    // A spell of any other element is too weak for so many HP.
    for (spell, id) in ["fire", "ice", "bolt", "rock"].iter().map(|id| {
        let Kind::Spell(spell, _) = assets::SKILLS[skill_index(id)].kind else {
            panic!()
        };
        (spell, *id)
    }) {
        assert_eq!(breaks(Some(id), 1), spell == element, "{id}");
    }
    assert!(!breaks(None, 1));
    assert!(breaks(None, 999 * u16::from(blow) / 100 + 20));
}

/// One of the party's: chosen as any skill, for its MP; it lands by itself,
/// no command asked. Any blow breaks the one a scroll teaches.
#[test]
fn the_partys_own() {
    let learnt = |&s: &usize| {
        matches!(assets::SKILLS[s].kind, Kind::Charge { .. }) && assets::SKILLS[s].learn > 0
    };
    let skill = (0..assets::SKILL_COUNT).find(learnt).unwrap();
    let start = |op: Op| {
        let mut game = against(op);
        fight_until(&mut game, &[], |game| {
            game.battle.as_ref().unwrap().commanding()
        });
        game.party[0].learnt[skill] = 1;
        let battle = game.battle.as_mut().unwrap();
        battle.choose(battle::Choice::Skill(skill, FOE));
        press_all(&mut game, &[A]);
        assert!(holding(&game, HERO));
        assert_eq!(game.party[0].mp, 99 - assets::SKILLS[skill].mp);
        game
    };
    let mut game = start(Op::Pass);
    for _ in 0..2000 {
        if !holding(&game, HERO) {
            break;
        }
        assert!(!game.battle.as_ref().unwrap().commanding(), "asked");
        game.update(Buttons::default());
    }
    fight_until(&mut game, &[], |game| {
        game.battle.as_ref().unwrap().enemy_hp(0) < 999
    });
    let mut game = start(Op::Attack(100));
    fight_until(&mut game, &[], |game| game.party[0].hp < 999);
    assert!(!holding(&game, HERO), "kept");
}

/// In a stance a monster takes less, and answers the first strike with a
/// harder one of its own, not the next, nor a spell; over by its next turn.
#[test]
fn a_stance_answers_once() {
    let stance = |&s: &usize| matches!(assets::SKILLS[s].kind, Kind::Stance(_));
    let skill = (0..assets::SKILL_COUNT).find(stance).unwrap();
    let Kind::Stance(answer) = assets::SKILLS[skill].kind else {
        panic!()
    };
    // Slow, so the Hero has turns before its next.
    let start = || {
        let mut game = against(Op::Skill(skill as u16));
        fight_until(&mut game, &DEFEND, |game| holding(game, FOE));
        let battle = game.battle.as_mut().unwrap();
        assert_eq!(battle.rings(FOE).len(), 2);
        battle.set_wait(FOE, 99999);
        game.party[0].attack = 1;
        game
    };
    let mut game = start();
    fight_until(&mut game, &[A, A], |game| game.party[0].hp < 999);
    let least = 20 * answer / 100;
    let lost = 999 - game.party[0].hp;
    assert!((least..=least * 3 / 2).contains(&lost), "{lost}");
    assert!(!holding(&game, FOE));
    // Once.
    let (hp, foe) = (game.party[0].hp, game.battle.as_ref().unwrap().enemy_hp(0));
    fight_until(&mut game, &[A, A], |game| {
        let battle = game.battle.as_ref().unwrap();
        battle.enemy_hp(0) < foe && battle.commanding()
    });
    assert_eq!(game.party[0].hp, hp);
    // A spell goes unanswered.
    let mut game = start();
    let fire = skill_index("fire");
    game.party[0].learnt[fire] = 1;
    let battle = game.battle.as_mut().unwrap();
    battle.try_cast(&mut game.party, 0, fire, FOE);
    fight_until(&mut game, &[], |game| {
        let battle = game.battle.as_ref().unwrap();
        battle.enemy_hp(0) < 999 && battle.commanding()
    });
    assert_eq!(game.party[0].hp, 999);
    assert!(holding(&game, FOE));
}

/// One of the party in a stance: for themselves alone, and a monster's
/// strike is answered.
#[test]
fn the_partys_stance() {
    let stance = |&s: &usize| matches!(assets::SKILLS[s].kind, Kind::Stance(_));
    let skill = (0..assets::SKILL_COUNT).find(stance).unwrap();
    let mut game = against(Op::Attack(100));
    let _ = game.party.push(Stats::new(1));
    // Fallen, so it's the Hero who's struck.
    game.party[1].hp = 0;
    fight_until(&mut game, &DEFEND, |game| {
        game.battle.as_ref().unwrap().commanding()
    });
    game.party[0].learnt[skill] = 1;
    let battle = game.battle.as_mut().unwrap();
    battle.choose(battle::Choice::Skill(skill, HERO));
    press_all(&mut game, &[DOWN, A]);
    assert!(holding(&game, HERO));
    // Struck before the next turn.
    game.battle.as_mut().unwrap().set_wait(HERO, 99999);
    fight_until(&mut game, &[], |game| {
        game.battle.as_ref().unwrap().enemy_hp(0) < 999
    });
    assert!(!holding(&game, HERO));
}
