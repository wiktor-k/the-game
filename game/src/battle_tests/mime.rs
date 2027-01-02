//! Tests of Mime: what was done last, done again.

use super::*;
use defs::{Kind, Spell};

/// The skill copying what was done last by anyone, or their own side.
fn mime(allies: bool) -> usize {
    let wanted = Kind::Mime { allies };
    (0..assets::SKILLS.len())
        .find(|&s| assets::SKILLS[s].kind == wanted)
        .expect("a skill like that")
}

/// The hero, knowing Fire, and another who knows both kinds of Mime, before
/// a foe that only attacks, with lots of HP all of them, the hero's turn.
fn copier() -> Game {
    let mut game = fight(monster("Snake"));
    let _ = game.party.push(Stats::new(1));
    for stats in &mut game.party {
        (stats.hp, stats.max_hp, stats.mp, stats.max_mp) = (900, 900, 50, 50);
        stats.learnt = [0; assets::SKILL_COUNT];
    }
    game.party[0].learnt[skill_index("fire")] = 1;
    (
        game.party[1].learnt[mime(false)],
        game.party[1].learnt[mime(true)],
    ) = (1, 1);
    let battle = game.battle.as_mut().unwrap();
    battle.set_enemy_hp(0, 9999);
    turn_of(&mut game, 0);
    game
}

/// On till party member `m` chooses, whoever else does nothing to copy.
fn turn_of(game: &mut Game, m: usize) {
    for _ in 0..4000 {
        let battle = game.battle.as_mut().unwrap();
        match battle.choosing() {
            Some(who) if who == m => return,
            Some(_) => battle.skip(),
            None => {}
        }
        game.update(PRESS_NONE);
    }
    panic!("never their turn");
}

/// The hero casts Fire at the foe, and it's done.
fn fire(game: &mut Game) {
    let battle = game.battle.as_mut().unwrap();
    let foe = battle::Fighter::Enemy(0);
    battle.try_cast(&mut game.party, 0, skill_index("fire"), foe);
    game.update(PRESS_NONE);
}

/// What party member 1 would copy, of anyone's and of their side's.
fn copied(game: &Game) -> [Option<std::string::String>; 2] {
    let battle = game.battle.as_ref().unwrap();
    [false, true].map(|allies| Some(battle.would_mime(1, mime(allies))?.to_string()))
}

/// Mime's whatever anyone did last, the foe too; the other only what
/// someone on their side did. Done, it isn't there to do again.
#[test]
fn the_last_thing_done_is_done_again() {
    let mut game = copier();
    fire(&mut game);
    assert_eq!(copied(&game), ["Fire"; 2].map(|name| Some(name.into())));
    game.battle.as_mut().unwrap().foe_attacked();
    assert_eq!(
        copied(&game),
        ["Attack", "Fire"].map(|name| Some(name.into()))
    );
    // Picked from the list, it's as if they'd picked Fire, for no MP.
    turn_of(&mut game, 1);
    let was = game.battle.as_ref().unwrap().enemy_hp(0);
    let battle = game.battle.as_mut().unwrap();
    battle.pick(&game.party, 1, mime(true));
    press_all(&mut game, &[A]);
    // B goes back to it, and on again.
    press_all(&mut game, &[B, A, A]);
    fight_until(&mut game, &[], |game| {
        game.battle.as_ref().unwrap().enemy_hp(0) < was
    });
    assert_eq!(game.party[1].mp, 50);
    assert_eq!(copied(&game)[1], None, "once");
    let allowed = |s| game.battle.as_ref().unwrap().allows(s, &game.party);
    assert!(!allowed(mime(true)));
}

/// Defending's copied too: at once, and as quick.
#[test]
fn defending_is_copied() {
    let mut game = copier();
    let battle = game.battle.as_mut().unwrap();
    battle.choose(battle::Choice::Defend);
    press_all(&mut game, &[A]);
    assert_eq!(copied(&game), ["Defend"; 2].map(|name| Some(name.into())));
    turn_of(&mut game, 1);
    let battle = game.battle.as_mut().unwrap();
    let plain = battle.defense_now(1, &game.party);
    battle.pick(&game.party, 1, mime(true));
    press_all(&mut game, &[A, A]);
    let battle = game.battle.as_ref().unwrap();
    assert_eq!(battle.defense_now(1, &game.party), 2 * plain);
}

/// A monster does it with whatever the party did: their Fire comes back.
#[test]
fn a_monster_copies_the_party() {
    let mut game = copier();
    let copies = doing(vec![crate::npc::Op::Skill(mime(false) as u16)]);
    game.battle.as_mut().unwrap().set_def(0, copies);
    game.party.iter_mut().for_each(|s| s.hp = 900);
    fire(&mut game);
    let struck = std::cell::Cell::new(None);
    game.inventory[assets::TILE_BAG] = 1;
    fight_until(&mut game, &[], |game| {
        let battle = game.battle.as_ref().unwrap();
        struck.set(struck.get().or(battle.spell_at_party()));
        battle.read_now().0
    });
    // Its name's Mime's, and what's read is Fire.
    let battle = game.battle.as_ref().unwrap();
    assert_eq!(battle.doing(), Some(skills::def(mime(false)).name));
    press_all(&mut game, &[X]);
    let read = game.battle.as_ref().unwrap().read_now().1;
    assert_eq!(
        read.map(|(tiles, _)| tiles),
        Some(skills::def(skill_index("fire")).tiles)
    );
    press_all(&mut game, &[X]);
    fight_until(&mut game, &[], |game| {
        let battle = game.battle.as_ref().unwrap();
        struck.set(struck.get().or(battle.spell_at_party()));
        game.party.iter().any(|s| s.hp < 900)
    });
    assert_eq!(struck.get(), Some(Spell::Fire));
}
