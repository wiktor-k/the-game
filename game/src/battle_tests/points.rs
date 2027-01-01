//! What isn't a foe in a battle: its points, and what it offers to do.

use super::*;
use crate::battle::Battle;

const LEFT: Buttons = Buttons {
    left: true,
    ..PRESS_NONE
};

/// A fight with the host, both of the party sturdy, the second Rin.
fn hosted() -> Game {
    let mut game = Game::with_map(Map::new(arena(monster("Host"))), Point::new(46, 46));
    let rin = assets::CHARACTER_IDS.iter().position(|&id| id == "rin");
    let _ = game.party.push(Stats::new(rin.unwrap() as u16));
    for stats in &mut game.party {
        (stats.hp, stats.max_hp, stats.mp, stats.max_mp) = (500, 999, 20, 50);
    }
    game.update(Buttons::default());
    gather(&mut game);
    game
}

fn battle(game: &Game) -> &Battle {
    game.battle.as_ref().unwrap()
}

/// Everyone defends till someone can do `word` by Left; who.
fn wait_for(game: &mut Game, word: &str) -> usize {
    fight_until(game, &DEFEND, |game| {
        battle(game).offers(&game.party) == Some(word)
    });
    battle(game).choosing().unwrap()
}

/// A point comes with its monster, in sight, where the map says; it takes no
/// turns, however quick, isn't needed to win, and goes with it. What an
/// element does to it is its own, and its monster can tell.
#[test]
fn a_point_is_struck_but_never_strikes() {
    let mut game = hosted();
    assert_eq!(battle(&game).enemy_count(), 2);
    assert!(battle(&game).look(Fighter::Enemy(1), &game.party).visible);
    let order = battle(&game).turn_order(&game.party);
    assert!(order.iter().all(|&(who, _)| who != Fighter::Enemy(1)));
    // Cooled, it's another, and the monster's at a loss.
    let ice = skill_index("ice");
    game.party[0].learnt[ice] = 1;
    fight_until(&mut game, &DEFEND, |game| {
        battle(game).choosing() == Some(0) && battle(game).offers(&game.party).is_some()
    });
    let party = &mut game.party;
    let battle_now = game.battle.as_mut().unwrap();
    battle_now.try_cast(party, 0, ice, Fighter::Enemy(1));
    fight_until(&mut game, &DEFEND, |game| {
        battle(game).enemy_name(1) == "Ash"
    });
    fight_until(&mut game, &DEFEND, |game| {
        battle(game).message() == "So cold."
    });
    // Won without it, and nobody's left.
    game.battle.as_mut().unwrap().set_enemy_hp(0, 1);
    fight_until(&mut game, &[A, A], |game| game.battle.is_none());
    assert!(game.npcs.iter().all(|npc| npc.hidden), "a point left");

    // Where the map has it.
    let map = MapData {
        stands: Box::leak(Box::new([(monster("Brazier"), Point::new(96, 80))])),
        ..*arena(monster("Host"))
    };
    let mut game = Game::with_map(Map::new(Box::leak(Box::new(map))), Point::new(46, 46));
    gather(&mut game);
    assert_eq!(game.npcs[1].actor.px(), Point::new(96, 80));
}

/// What a monster offers is done by Left, then A, for the turn, by whoever
/// it's for, once; B goes back. Theirs comes before anyone's. It lasts as the
/// monster turns into another, as its flags do.
#[test]
fn offers_are_taken_up_once() {
    let mut game = hosted();
    let hero = wait_for(&mut game, "HELP");
    assert_eq!(battle(&game).enemy_name(0), "Moved", "still itself");
    // Not without A.
    press_all(
        &mut game,
        &[
            LEFT,
            Buttons {
                b: true,
                ..PRESS_NONE
            },
        ],
    );
    assert_eq!(battle(&game).offers(&game.party), Some("HELP"));
    // Rin has one of her own: his Mirror's down by it.
    let rin = wait_for(&mut game, "TALK");
    assert_eq!(rin, 1);
    press_all(&mut game, &[LEFT, A]);
    assert_eq!(battle(&game).message(), "He listens.");
    let guard = Some(crate::items::Boost::Guard);
    assert_eq!(battle(&game).boost(Fighter::Party(rin)), guard);
    fight_until(&mut game, &DEFEND, |game| {
        battle(game).message() == "Sorry."
    });
    // Hers lasts, as it says.
    for _ in 0..6 {
        press_all(&mut game, &DEFEND);
        fight_until(&mut game, &DEFEND, |game| {
            battle(game).choosing() == Some(rin) && battle(game).commanding()
        });
    }
    assert_eq!(battle(&game).boost(Fighter::Party(rin)), guard);
    // Anyone's, the fallen up by it too, all with all their HP and MP.
    while wait_for(&mut game, "HELP") != hero {
        press_all(&mut game, &DEFEND);
    }
    game.party[1].hp = 0;
    press_all(&mut game, &[LEFT, A]);
    fight_until(&mut game, &[], |game| {
        let well = |s: &Stats| (s.hp, s.mp) == (s.most_hp(), s.most_mp());
        game.party.iter().all(well)
    });
    // That was all.
    for _ in 0..2000 {
        game.update(Buttons::default());
        assert_eq!(battle(&game).offers(&game.party), None);
        if battle(&game).commanding() {
            press_all(&mut game, &DEFEND);
        }
    }
}
