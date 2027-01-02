//! Skills out of tiles of one's own, in battle: each as what it is at heart,
//! but for what else its tiles say.

use super::*;
use crate::{
    npc::Op,
    skills::{Laid, MAX_SLOTS},
};
use defs::{Board, Kind, MOST_ROWS};

const FOE: Fighter = Fighter::Enemy(0);

/// What these rows of tiles say, known by party member 0 of a fight with
/// `foes`, who don't do a thing.
fn knowing(rows: &[&str], foes: &[u16]) -> (Game, usize) {
    let rows: heapless::Vec<_, MOST_ROWS> = rows.iter().map(|r| defs::row(r).unwrap()).collect();
    let laid = Laid::at_home(Board::new(&rows), 0);
    let mut game = Game::with_map(Map::new(arena_of(foes)), Point::new(46, 46));
    let _ = game.party.push(Stats::new(1));
    game.party[0].own[0] = Some(laid);
    for stats in game.party.iter_mut() {
        stats.scrolls = [None; MAX_SLOTS];
        (stats.hp, stats.max_hp, stats.mp, stats.max_mp) = (500, 999, 99, 99);
        stats.affinity = [0; 5];
    }
    gather(&mut game);
    let battle = game.battle.as_mut().unwrap();
    battle.set_steady(true);
    for e in 0..foes.len() {
        battle.set_def(e, doing(vec![Op::Pass]));
        battle.set_enemy_most(e, 9999);
    }
    (game, laid.skill().unwrap())
}

/// Once what's playing has.
fn played(game: &mut Game) {
    while (game.battle.as_ref()).is_some_and(|battle| battle.playing().is_some()) {
        game.update(PRESS_NONE);
    }
}

fn lost(game: &Game, e: usize) -> u16 {
    9999 - game.battle.as_ref().unwrap().enemy_hp(e)
}

/// For its own MP, as strong as it says; of two colours, a line of foes.
#[test]
fn as_strong_as_it_says() {
    for (rows, far) in [
        (["rt ..", "rw ..", "rx .."], false),
        (["rt rd", "bw ..", "gx .."], true),
    ] {
        let (mut game, skill) = knowing(&rows, &[monster("Slime"); 3]);
        let (power, mp) = (game.party[0].power(skill, None), skills::def(skill).mp);
        let battle = game.battle.as_mut().unwrap();
        battle.try_cast(&mut game.party, 0, skill, FOE);
        played(&mut game);
        assert_eq!(game.party[0].mp, 99 - mp);
        let hurt = [0, 1, 2].map(|e| lost(&game, e));
        let others = if far { power } else { 0 };
        assert_eq!(hurt, [power, others, others]);
    }
}

/// Held back: nothing yet but the MP gone, then all of it on their next turn;
/// or nothing, if the opposite element gets to them first.
#[test]
fn held_back_a_turn() {
    for broken in [false, true] {
        let (mut game, skill) = knowing(&[".. rt", ".. rw", "rp rx", "rd .."], &[monster("Slime")]);
        let power = game.party[0].power(skill, None);
        let battle = game.battle.as_mut().unwrap();
        battle.try_cast(&mut game.party, 0, skill, FOE);
        played(&mut game);
        assert_eq!(lost(&game, 0), 0);
        let battle = game.battle.as_ref().unwrap();
        assert_eq!(battle.holding(Fighter::Party(0)), Some(skill));
        if broken {
            let battle = game.battle.as_mut().unwrap();
            let ice = Op::Skill(skill_index("ice") as u16);
            battle.set_def(0, doing(vec![ice]));
            battle.set_enemy_most(0, 9999);
            let holds = |game: &Game| {
                let battle = game.battle.as_ref().unwrap();
                battle.holding(Fighter::Party(0)).is_some()
            };
            game.party[1].hp = 0;
            fight_until(&mut game, &[], |game| !holds(game));
        } else {
            fight_until(&mut game, &DEFEND, |game| lost(game, 0) > 0);
            played(&mut game);
        }
        assert_eq!(lost(&game, 0), if broken { 0 } else { power });
    }
}

/// Healing, a boost and a Mirror further than one: for everyone standing.
#[test]
fn for_everyone() {
    let all: [&[&str]; 3] = [
        &["gx ..", "bt ..", "gw .."],
        &["yt ..", "yx ..", "bw ..", "yo yd"],
        &["bx bo", "bw bd", "rt .."],
    ];
    for rows in all {
        let (mut game, skill) = knowing(rows, &[monster("Slime")]);
        let count = game.party.len();
        assert!(count > 1 && skills::on_party(skill) && skills::at_all(skill));
        let power = game.party[0].power(skill, None);
        let battle = game.battle.as_mut().unwrap();
        battle.try_cast(&mut game.party, 0, skill, Fighter::Party(0));
        played(&mut game);
        let battle = game.battle.as_ref().unwrap();
        for m in 0..count {
            match assets::SKILLS[skills::base(skill)].kind {
                Kind::Heal(_) => assert_eq!(game.party[m].hp, 500 + power),
                Kind::Boost(boost) => assert_eq!(battle.boost(Fighter::Party(m)), Some(boost)),
                Kind::Mirror(_) => assert_eq!(u16::from(battle.mirror(m)), power),
                _ => unreachable!(),
            }
        }
    }
}

/// Nonsense: a dull thud for all its MP, of no element; or two spells by turns at
/// whoever they like, four of them, the party too, and healing heals anyone.
#[test]
fn nonsense_does_something() {
    let (mut game, skill) = knowing(&["rt bo", "gd yo"], &[monster("Slime"); 3]);
    let (power, mp) = (game.party[0].power(skill, None), skills::def(skill).mp);
    let battle = game.battle.as_mut().unwrap();
    battle.try_cast(&mut game.party, 0, skill, FOE);
    played(&mut game);
    assert_eq!(game.party[0].mp, 99 - mp);
    assert_eq!([0, 1, 2].map(|e| lost(&game, e)), [power; 3], "at them all");

    let wild = ["gx rt", "gt rw", "gw rx"];
    let (mut ours, mut healed) = (0, 0);
    for seed in 0..10 {
        let (mut game, skill) = knowing(&wild, &[monster("Slime"); 3]);
        let battle = game.battle.as_mut().unwrap();
        for _ in 0..seed {
            battle.status_sticks(false);
        }
        battle.try_cast(&mut game.party, 0, skill, FOE);
        played(&mut game);
        let hurt = (0..3).filter(|&e| lost(&game, e) > 0).count();
        let party = game.party.iter().map(|s| s.hp);
        ours += party.clone().filter(|&hp| hp < 500).count();
        healed += party.filter(|&hp| hp > 500).count();
        assert!(hurt <= 2, "the other two heal");
    }
    assert!(ours > 0 && healed > 0);
}

/// A technique that leaves a status, as a scroll's or out of tiles.
#[test]
fn a_technique_leaves_a_status() {
    let leaves = |&s: &usize| assets::SKILLS[s].inflicts.is_some();
    for base in (0..assets::SKILL_COUNT).filter(leaves) {
        let (mut game, _) = knowing(&["rt ..", "rw ..", "rx .."], &[monster("Slime")]);
        game.party[0].learnt[base] = 1;
        let battle = game.battle.as_mut().unwrap();
        battle.set_sure_statuses(true);
        battle.try_cast(&mut game.party, 0, base, FOE);
        played(&mut game);
        let battle = game.battle.as_ref().unwrap();
        let status = assets::SKILLS[base].inflicts.map(|(status, _)| status);
        assert_eq!(battle.status_of(0), status);
    }
}
