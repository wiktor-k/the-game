//! What gear with runes on it does by itself in battle.

use super::*;
use crate::{battle::MonsterDef, npc::Op, skills::Laid};
use defs::{Affinity, Board, MOST_ROWS, Spell, Status};

/// Fire struck, strike, once; leaf and steel once; fire struck take; fire struck
/// cure.
const BACK: &[&str] = &["rt rp", "rw ..", "rx .."];
const EDGE: &[&str] = &["rt ..", "rw rp", "rx rt"];
const EARLY: &[&str] = &["rt ..", "rw rd", "rx rx"];
const AGAIN: &[&str] = &["gx ..", "gt ..", "gw gd", ".. gx"];
const FIRST: &[&str] = &["yw yd", "yt yx", "yx .."];
const EATS: &[&str] = &["rt rp", "rw rd", "rx ro"];
const PROOF: &[&str] = &["rt rp", "rw ro", "rx .."];

/// Two fighting a monster that does `op`, the first with an accessory with these
/// `rows` of runes on it.
fn wearing(rows: &[&str], op: Op) -> Game {
    let rows: heapless::Vec<_, MOST_ROWS> = rows.iter().map(|r| defs::row(r).unwrap()).collect();
    let laid = Laid::at_home(Board::new(&rows), 0);
    assert!(laid.worn().is_some());
    let mut game = Game::with_map(Map::new(arena(monster("Slime"))), Point::new(46, 46));
    let _ = game.party.push(Stats::new(1));
    for stats in game.party.iter_mut() {
        (stats.hp, stats.max_hp, stats.mp, stats.max_mp) = (900, 999, 90, 99);
    }
    game.party[0].pieces[1] = Some(laid);
    game.update(PRESS_NONE);
    let battle = game.battle.as_mut().unwrap();
    battle.set_steady(true);
    battle.set_def(0, doing(vec![op]));
    battle.set_enemy_most(0, 9999);
    game
}

fn lost(game: &Game) -> u16 {
    9999 - game.battle.as_ref().unwrap().enemy_hp(0)
}

/// What they say is cast as a battle starts, before anyone's turn, for its MP;
/// not by who hasn't enough.
#[test]
fn as_a_battle_starts() {
    for mp in [90, 0] {
        let mut game = wearing(EARLY, Op::Pass);
        let laid = game.party[0].pieces[1].unwrap();
        let (skill, costs) = (laid.casts().unwrap(), laid.costs().unwrap());
        game.party[0].mp = mp;
        fight_until(&mut game, &[], |game| {
            game.battle.as_ref().unwrap().commanding()
        });
        let hurt = match mp {
            0 => (0, 0),
            _ => (game.party[0].power(skill, None), 90 - costs),
        };
        assert_eq!((lost(&game), game.party[0].mp), hurt);
    }
}

/// Struck, now and then: cast at who did it, each time for its MP, and nothing
/// for a spell, which is no blow.
#[test]
fn as_one_is_struck() {
    let mut game = wearing(BACK, Op::Attack(100));
    let costs = game.party[0].pieces[1].unwrap().costs().unwrap();
    game.party[1].hp = 0;
    fight_until(&mut game, &DEFEND, |game| lost(game) > 0);
    assert_eq!(game.party[0].mp, 90 - costs);
    fight_until(&mut game, &DEFEND, |game| {
        game.party[0].mp == 90 - 2 * costs
    });

    let mut game = wearing(BACK, uses("rock"));
    game.party[1].hp = 0;
    fight_until(&mut game, &DEFEND, |game| game.party[0].hp < 200);
    assert_eq!((lost(&game), game.party[0].mp), (0, 90));
}

/// Attacks have its element, and only theirs.
#[test]
fn as_one_strikes() {
    let mut game = wearing(EDGE, Op::Pass);
    let hit = |game: &mut Game, m| {
        let battle = game.battle.as_mut().unwrap();
        // One that takes none of fire.
        let none = MonsterDef {
            element: Some((Affinity::Immune, Spell::Fire)),
            ..*doing(vec![Op::Pass])
        };
        battle.set_def(0, Box::leak(Box::new(none)));
        battle.set_enemy_most(0, 9999);
        battle.try_attack(&game.party, m, 0);
        for _ in 0..200 {
            game.update(PRESS_NONE);
        }
        lost(game)
    };
    for stats in game.party.iter_mut() {
        stats.gear = [None; _];
    }
    assert_eq!(hit(&mut game, 0), 0);
    assert!(hit(&mut game, 1) > 0);
}

/// Fallen, they get up again, with a part of their HP: once.
#[test]
fn up_again_once() {
    let mut game = wearing(AGAIN, Op::Attack(100));
    game.party[1].hp = 0;
    gather(&mut game);
    game.party[0].hp = 1;
    let most = game.party[0].most_hp();
    fight_until(&mut game, &DEFEND, |game| game.party[0].hp > 1);
    assert!((most / 5..most / 2).contains(&game.party[0].hp));
    game.party[0].hp = 1;
    fight_until(&mut game, &DEFEND, |game| {
        let battle = game.battle.as_ref().unwrap();
        battle.message().contains("fallen")
    });
}

/// The first turn is theirs, however slow they are; the others' come as before.
#[test]
fn first() {
    for rows in [FIRST, EATS] {
        let mut game = wearing(rows, Op::Pass);
        let battle = game.battle.as_ref().unwrap();
        let wait = battle.wait_of(Fighter::Party(0));
        assert_eq!(wait == 0, rows == FIRST);
        assert!(battle.wait_of(Fighter::Enemy(0)) > 0);
        gather(&mut game);
    }
}

/// An element now and then heals instead, and a status rarely sticks.
#[test]
fn guards() {
    let mut game = wearing(EATS, uses("fire"));
    game.party[1].hp = 0;
    fight_until(&mut game, &DEFEND, |game| game.party[0].hp > 900);

    let count = |rows| {
        let mut game = wearing(rows, Op::Pass);
        let battle = game.battle.as_mut().unwrap();
        let catches = |_: &i32| battle.try_catch(0, Status::Burn, &game.party);
        (0..100).filter(catches).count()
    };
    assert_eq!(count(EATS), 100);
    assert!((5..40).contains(&count(PROOF)));
}
