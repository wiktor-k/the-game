//! Blows held back till the next turn: who lands them, on whom, and what
//! breaks them.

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
        casts: [None; 4],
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
