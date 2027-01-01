//! Limit breaks: what fills them, and how each is done.

use super::*;
use crate::{
    battle::Battle,
    items::{FilledBy, Input, LIMIT_FULL},
};

const UP: Buttons = Buttons {
    up: true,
    ..PRESS_NONE
};

/// The character whose limit break is done by `input`.
fn whose(input: Input) -> u16 {
    let limits = |c: &items::CharacterDef| c.limit.as_ref().is_some_and(|l| l.input == input);
    assets::CHARACTERS.iter().position(limits).unwrap() as u16
}

/// The three of them against a sturdy monster, that one in front, with
/// everyone's learnt, and empty.
fn three(front: Input) -> Game {
    let all = [Input::Mash, Input::Steps, Input::Bells].map(whose);
    let mut party = Party::new();
    let _ = party.push(Stats::new(whose(front)));
    for who in all.into_iter().filter(|&who| who != whose(front)) {
        let _ = party.push(Stats::new(who));
    }
    for stats in &mut party {
        (stats.hp, stats.max_hp, stats.mp, stats.max_mp) = (500, 1000, 50, 100);
        (stats.defense, stats.limit) = (0, Some(0));
    }
    let mut game = Game::with_map(Map::new(arena(monster("Cyclops"))), Point::new(46, 46));
    game.party = party;
    game.update(Buttons::default());
    gather(&mut game);
    let battle = game.battle.as_mut().unwrap();
    battle.set_enemy_most(0, 9000);
    battle.set_enemy_hp(0, 9000);
    game
}

fn battle(game: &Game) -> &Battle {
    game.battle.as_ref().unwrap()
}

/// The leader's done, each part as `press` has it of what would be right.
fn done(game: &mut Game, press: impl Fn(Buttons) -> Buttons) {
    game.party[0].limit = Some(LIMIT_FULL);
    fight_until(game, &DEFEND, |game| {
        battle(game).choosing() == Some(0) && battle(game).commanding()
    });
    press_all(game, &[UP, A]);
    assert_eq!(game.party[0].limit, Some(0), "not begun");
    for _ in 0..1000 {
        let Some(right) = battle(game).limit_press() else {
            if battle(game).limit_word().is_none() && !battle(game).limiting() {
                return;
            }
            game.update(Buttons::default());
            continue;
        };
        game.update(press(right));
    }
    panic!("never over");
}

/// A gauge fills by what it's filled by, once it's learnt, and stays full.
#[test]
fn what_fills_a_limit() {
    for (who, by) in [
        (Input::Mash, FilledBy::Hurt),
        (Input::Steps, FilledBy::Others),
        (Input::Bells, FilledBy::Magic),
    ] {
        let mut game = three(who);
        assert_eq!(game.party[0].limit_break().unwrap().by, by);
        let full = |game: &Game| [0, 1, 2].map(|m| game.party[m].limit.unwrap());
        let (battle, party) = (game.battle.as_mut().unwrap(), &mut game.party);
        battle.strain(0, 100, party);
        let hurt = full(&game);
        assert_eq!(hurt[0] > 0, by == FilledBy::Hurt, "{by:?}");
        game.battle
            .as_mut()
            .unwrap()
            .strain(1, 100, &mut game.party);
        let hurt = (full(&game), hurt[0]);
        assert_eq!(hurt.0[0] > hurt.1, by == FilledBy::Others, "{by:?}");
        let (battle, party) = (game.battle.as_mut().unwrap(), &mut game.party);
        battle.strive(0, 50, party);
        assert_eq!(full(&game)[0] > hurt.0[0], by == FilledBy::Magic, "{by:?}");
        // No further than full; nothing before it's learnt.
        let (battle, party) = (game.battle.as_mut().unwrap(), &mut game.party);
        for m in [0, 1, 2] {
            battle.strain(m, 9999, party);
            battle.strive(m, 9999, party);
        }
        assert_eq!(full(&game), [LIMIT_FULL; 3]);
        game.party[0].limit = None;
        assert!(!game.party[0].fill_limit(50) && !game.party[0].at_limit());
    }
}

/// Up does nothing till it's full; B goes back, with the gauge as it was.
#[test]
fn a_limit_waits_till_its_full() {
    let mut game = three(Input::Mash);
    fight_until(&mut game, &DEFEND, |game| {
        battle(game).choosing() == Some(0)
    });
    game.party[0].limit = Some(LIMIT_FULL - 1);
    press_all(&mut game, &[UP]);
    assert!(battle(&game).commanding());
    game.party[0].limit = Some(LIMIT_FULL);
    press_all(&mut game, &[UP]);
    assert!(!battle(&game).commanding());
    press_all(&mut game, &[B]);
    assert!(battle(&game).commanding() && game.party[0].at_limit());
}

/// Mashing: a blow each time A's pressed, none if it isn't.
#[test]
fn a_blow_for_each_press() {
    let hurt = |press: fn(Buttons) -> Buttons| {
        let mut game = three(Input::Mash);
        let hp = battle(&game).enemy_hp(0);
        done(&mut game, press);
        hp - battle(&game).enemy_hp(0)
    };
    assert_eq!(hurt(|_| Buttons::default()), 0);
    assert!(hurt(|right| right) >= 20);
}

/// Steps: a cut for each right arrow, and one at every foe if they all were;
/// a wrong one is only lost.
#[test]
fn a_cut_for_each_step() {
    let turned = |right: Buttons| Buttons {
        up: right.down,
        down: right.left,
        left: right.right,
        right: right.up,
        ..right
    };
    let mut game = three(Input::Steps);
    let hp = battle(&game).enemy_hp(0);
    done(&mut game, turned);
    assert_eq!(battle(&game).enemy_hp(0), hp);
    let mut game = Game::with_map(
        Map::new(arena_of(&[monster("Cyclops"), monster("Snake")])),
        Point::new(46, 46),
    );
    game.party = three(Input::Steps).party;
    game.update(Buttons::default());
    gather(&mut game);
    let others = battle(&game).enemy_hp(1);
    done(&mut game, |right| right);
    assert!(battle(&game).enemy_hp(1) < others, "no last cut");
}

/// The last foe may fall before all of it's done: the fight's won.
#[test]
fn the_rest_is_at_nobody() {
    for who in [Input::Mash, Input::Steps] {
        let mut game = three(who);
        game.battle.as_mut().unwrap().set_enemy_hp(0, 1);
        done(&mut game, |right| right);
        fight_until(&mut game, &[A], |game| game.battle.is_none());
        assert!(game.slots.is_none(), "{who:?} lost");
    }
}

/// Bells: HP and MP for everyone standing at each in time, none for mashing;
/// all of them, the fallen up and Regen for everyone.
#[test]
fn bells_for_everyone() {
    let mut game = three(Input::Bells);
    let mut beat = false;
    let hp: Vec<u16> = game.party.iter().map(|s| s.hp).collect();
    game.party[0].limit = Some(LIMIT_FULL);
    fight_until(&mut game, &DEFEND, |game| {
        battle(game).choosing() == Some(0)
    });
    press_all(&mut game, &[UP, A]);
    while battle(&game).limiting() {
        beat = !beat;
        game.update(if beat { A } else { PRESS_NONE });
    }
    assert!(game.party.iter().zip(&hp).all(|(s, &hp)| s.hp <= hp));

    let mut game = three(Input::Bells);
    game.party[1].hp = 0;
    let before = (game.party[2].hp, game.party[2].mp);
    done(&mut game, |right| right);
    assert!(game.party[1].hp > 0, "still down");
    assert!(game.party[2].hp > before.0 && game.party[2].mp > before.1);
    for m in [0, 1, 2] {
        assert_eq!(
            battle(&game).boost(Fighter::Party(m)),
            Some(crate::items::Boost::Regen)
        );
    }
}

/// Where there are no monsters the gauge drops with every step, and a
/// night's sleep empties it.
#[test]
fn a_limit_cools_off() {
    let mut game = crate::fixtures::room();
    game.party[0].limit = Some(LIMIT_FULL);
    let at = game.player.pos;
    while (game.player.pos - at).x.abs() < map::TILE * crate::actor::SUBPX {
        let before = game.player.pos;
        game.update(Buttons {
            right: true,
            ..PRESS_NONE
        });
        assert_ne!(game.player.pos, before, "up against something");
    }
    assert!(game.party[0].limit.unwrap() < LIMIT_FULL);
}
