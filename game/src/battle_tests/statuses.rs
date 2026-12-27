//! What monsters' spells and bites leave on the party.

use super::*;
use crate::{
    battle::{MonsterDef, Status},
    npc::Op,
};

/// The Hero with 100 HP, hard to hurt, against a monster doing only `ops`,
/// which inflicts what `inflicts` says; every status sticks.
fn against(ops: Vec<Op>, inflicts: Option<(Status, u8)>) -> Game {
    let mut game = fight(monster("Slime"));
    let hero = &mut game.party[0];
    (hero.hp, hero.max_hp, hero.defense) = (100, 100, 999);
    let battle = game.battle.as_mut().unwrap();
    battle.set_def(
        0,
        Box::leak(Box::new(MonsterDef {
            inflicts,
            ..*doing(ops)
        })),
    );
    battle.set_enemy_hp(0, 999);
    battle.set_sure_statuses(true);
    game
}

fn has(game: &Game) -> Option<Status> {
    game.battle.as_ref().unwrap().party_status(0)
}

fn give(game: &mut Game, status: Status) {
    game.battle.as_mut().unwrap().give_status(0, status);
}

/// Each element's spell leaves what the party's leave on monsters.
#[test]
fn spells_leave_statuses_on_the_party() {
    for (spell, status) in [
        ("rock", Status::Stun),
        ("fire", Status::Burn),
        ("ice", Status::Slow),
        ("bolt", Status::Shock),
    ] {
        let mut game = against(vec![uses(spell)], None);
        fight_until(&mut game, &DEFEND, |game| has(game).is_some());
        assert_eq!(has(&game), Some(status));
    }
}

/// Burning takes a tenth of their HP on each of three turns, but never
/// their last.
#[test]
fn burning_hurts_for_three_turns() {
    for (hp, left) in [(100, 70), (15, 1)] {
        let mut game = against(vec![Op::Pass], None);
        game.party[0].hp = hp;
        give(&mut game, Status::Burn);
        fight_until(&mut game, &DEFEND, |game| has(game).is_none());
        assert_eq!(game.party[0].hp, left);
    }
}

/// Stunned, the turn's gone before anything's chosen, the next isn't.
#[test]
fn stunned_a_turn_is_lost() {
    let mut game = against(vec![Op::Pass], None);
    let commanding = |game: &Game| game.battle.as_ref().unwrap().commanding();
    fight_until(&mut game, &DEFEND, |game| !commanding(game));
    give(&mut game, Status::Stun);
    fight_until(&mut game, &[], |game| {
        assert!(!commanding(game));
        has(game).is_none()
    });
    fight_until(&mut game, &[], commanding);
}

/// Slowed, their next turn is twice as far off; shocked, their defense is
/// half.
#[test]
fn slowed_and_shocked() {
    let mut game = against(vec![Op::Pass], None);
    game.party[0].defense = 400;
    let commanding = |game: &Game| game.battle.as_ref().unwrap().commanding();
    fight_until(&mut game, &DEFEND, |game| !commanding(game));
    let wait = |game: &Game| game.battle.as_ref().unwrap().turn_and_wait(0).1;
    let before = wait(&game);
    give(&mut game, Status::Slow);
    assert_eq!(wait(&game), 2 * before);
    let defense = |game: &Game| {
        let battle = game.battle.as_ref().unwrap();
        battle.defense_now(0, &game.party)
    };
    let whole = defense(&game);
    give(&mut game, Status::Shock);
    assert_eq!(defense(&game), whole / 2);
}

/// A bite may poison: a twentieth of their HP a turn, turn after turn, till
/// Care cures it; food only gives HP.
#[test]
fn poison_lasts_till_cared_for() {
    let mut game = against(vec![Op::Attack(100)], Some((Status::Poison, 25)));
    fight_until(&mut game, &DEFEND, |game| has(game).is_some());
    assert_eq!(has(&game), Some(Status::Poison));
    let battle = game.battle.as_mut().unwrap();
    battle.set_def(0, doing(vec![Op::Pass]));
    let hp = game.party[0].hp;
    fight_until(&mut game, &DEFEND, |game| game.party[0].hp <= hp - 5 * 5);
    assert_eq!(has(&game), Some(Status::Poison));
    let food = item_index("onigiri");
    game.inventory[food] = 1;
    let down = Buttons {
        down: true,
        ..PRESS_NONE
    };
    fight_until(&mut game, &[down, down, A, A, A], |game| {
        game.inventory[food] == 0
    });
    assert_eq!(has(&game), Some(Status::Poison), "cured by food");
    let care = skill_index("heal");
    let hero = &mut game.party[0];
    (hero.learnt[care], hero.mp) = (1, 99);
    let battle = game.battle.as_mut().unwrap();
    battle.try_cast(&mut game.party, 0, care, Fighter::Party(0));
    let hp = game.party[0].hp;
    fight_until(&mut game, &[], |game| game.party[0].hp > hp);
    assert_eq!(has(&game), None);
}
