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
        elements: [None; 4],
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

/// A monster's `op` at the Hero, its strikes playing as `anim` if given, A
/// pressed whenever `press` says, given which try it's for and whether it'd
/// be on time; `ready` sets the battle up. What it took, and what the
/// numbers said.
fn struck(
    (op, anim): (Op, Option<usize>),
    press: impl Fn(usize, bool) -> bool,
    ready: impl Fn(&mut battle::Battle),
) -> (u16, Vec<String>) {
    let mut game = sparring();
    game.party[0].attack = 1;
    let foe = MonsterDef {
        attack: 60,
        speed: 60,
        attacked: None,
        hit: None,
        anim: anim.unwrap_or(assets::MONSTERS[0].anim),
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
    let mut held = false;
    for _ in 0..200 {
        let battle = game.battle.as_ref().unwrap();
        if battle.playing().is_none() {
            break;
        }
        let (n, now) = (battle.nth_try(), battle.on_time() == Some(true));
        // Let go again before the next press.
        held = !held && n.is_some_and(|n| press(n, now));
        game.update(if held { A } else { PRESS_NONE });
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
        let op = (op, None);
        let (all, said) = struck(op, |_, _| false, |_| {});
        assert_eq!(said, [format!("{all}")]);
        let less = all - all.div_ceil(4);
        let both = [format!("{less}"), format!("-{}", all - less)];
        let parried = struck(op, |_, now| now, |_| {});
        assert_eq!(parried, (less, both.to_vec()));
        assert_eq!(struck(op, |_, _| true, |_| {}).0, all, "too soon");
        let sleeps = |battle: &mut battle::Battle| {
            battle.give_status(0, defs::Status::Sleep);
        };
        assert_eq!(struck(op, |_, now| now, sleeps).0, all, "asleep");
    }
}

/// With gear that `(parry n)`, a blow parried gives n MP, up to the most they
/// have; one that isn't gives none.
#[test]
fn a_parry_gives_mp() {
    let Some(guard) = assets::ITEMS.iter().position(|item| item.parry > 0) else {
        return;
    };
    let gives = u16::from(assets::ITEMS[guard].parry);
    for (parry, left, gained) in [(true, 50, gives), (true, 1, 1), (false, 50, 0)] {
        let mut game = sparring();
        let stats = &mut game.party[0];
        stats.gear[items::Slot::Accessory as usize] = Some(guard as u16);
        (stats.max_mp, stats.mp) = (90, 90 - left);
        stats.mp = stats.most_mp() - left;
        let had = stats.mp;
        let foe = MonsterDef {
            attack: 60,
            speed: 60,
            attacked: None,
            hit: None,
            ..*doing(vec![Op::Attack(100)])
        };
        let battle = game.battle.as_mut().unwrap();
        battle.set_def(0, Box::leak(Box::new(foe)));
        battle.set_wait(Fighter::Enemy(0), 0);
        battle.choose(battle::Choice::Defend);
        press_all(&mut game, &[A]);
        let hp = game.party[0].hp;
        for _ in 0..200 {
            let on_time = game.battle.as_ref().unwrap().on_time() == Some(true);
            game.update(if on_time && parry { A } else { PRESS_NONE });
            if game.party[0].hp < hp {
                break;
            }
        }
        assert!(game.party[0].hp < hp, "never struck");
        assert_eq!(game.party[0].mp - had, gained, "{parry}, {left} left");
    }
}

/// Parried and on time at once, a monster's blow is less, then a quarter of
/// that more: a number each, side by side, at the edges of the screen too.
#[test]
fn parrying_a_blow_on_time() {
    let mut game = sparring();
    let foe = MonsterDef {
        attack: 60,
        speed: 60,
        timed: 100,
        attacked: None,
        hit: None,
        ..*doing(vec![Op::Attack(100)])
    };
    let battle = game.battle.as_mut().unwrap();
    battle.set_def(0, Box::leak(Box::new(foe)));
    battle.set_wait(Fighter::Enemy(0), 0);
    battle.choose(battle::Choice::Defend);
    press_all(&mut game, &[A]);
    for _ in 0..200 {
        let battle = game.battle.as_ref().unwrap();
        let press = battle.on_time() == Some(true);
        game.update(if press { A } else { PRESS_NONE });
        if game.battle.as_ref().unwrap().popup_texts().len() == 3 {
            break;
        }
    }
    let battle = game.battle.as_ref().unwrap();
    let texts = battle.popup_texts();
    assert!(
        texts[1].starts_with('-') && texts[2].starts_with('+'),
        "{texts:?}"
    );
    // The screen anywhere they'd still be on, from one edge to the other.
    let (at, size) = (game.player.px(), Size::new_equal(240));
    for off in 0..size.width as i32 {
        let screen = Rectangle::new(at - Point::new_equal(off), size);
        let areas = battle.popup_areas(screen);
        for area in &areas {
            assert_eq!(area.intersection(&screen), *area, "{off}: off the screen");
        }
        for pair in areas.windows(2) {
            let [one, next] = [pair[0], pair[1]].map(|a| (a.columns(), a.rows().start));
            assert!(one.0.end <= next.0.start, "{off}: {areas:?}");
            assert!((one.1 - next.1).abs() <= 1, "{off}: {areas:?}");
        }
    }
}

/// How many hits animation `anim` has, if they're more than one, and a try
/// each.
fn combo(anim: usize) -> Option<u16> {
    let (from, to) = (Point::new(0, 0), Point::new(40, 0));
    let play = crate::anim::Play::new(anim, (from, to), heapless::Vec::from_iter([(0, to)]));
    let (tries, hits) = (play.try_at(play.end())?.n + 1, play.hits().count());
    (tries > 1 && tries == hits).then_some(hits as u16)
}

/// A blow of several hits is a try for each: every one of a monster's can
/// be parried, and one missed isn't the end of it.
#[test]
fn a_combo_is_parried_blow_by_blow() {
    let mut anims = (assets::MONSTERS.iter()).filter_map(|m| Some((m.anim, combo(m.anim)?)));
    // No monster of the game's has one, there's nothing to try.
    let Some((anim, hits)) = anims.next() else {
        return;
    };
    let blow = (Op::Attack(100), Some(anim));
    let all = struck(blow, |_, _| false, |_| {}).0;
    // As much each, the last what's left; a quarter off those parried.
    let less = |parried: fn(u16) -> bool| -> u16 {
        let each = all / hits;
        let shares = (0..hits).map(|n| match n + 1 == hits {
            true => (n, all - each * n),
            false => (n, each),
        });
        shares
            .map(|(n, hp)| if parried(n) { hp - hp.div_ceil(4) } else { hp })
            .sum()
    };
    assert_eq!(struck(blow, |_, now| now, |_| {}).0, less(|_| true));
    let late = struck(blow, |n, now| n == 0 || now, |_| {}).0;
    assert_eq!(late, less(|n| n > 0), "the first too soon");
    let first = struck(blow, |n, now| n == 0 && now, |_| {}).0;
    assert_eq!(first, less(|n| n == 0), "only the first");
    assert_eq!(struck(blow, |_, _| true, |_| {}).0, all, "mashing");
}

/// A technique at more than one, timed: a quarter more on each it cuts,
/// one after another, by the one press.
#[test]
fn a_technique_on_time_is_for_all_it_cuts() {
    let reaches = |s: &usize| match assets::SKILLS[*s].kind {
        Kind::Tech(_, reach) => reach != defs::Reach::One,
        _ => false,
    };
    let mut several = 0;
    for tech in (0..assets::SKILL_COUNT).filter(reaches) {
        let cut = |timed: bool| {
            let slimes = [monster("Slime"); 3];
            let mut game = Game::with_map(Map::new(arena_of(&slimes)), Point::new(46, 46));
            game.update(PRESS_NONE);
            gather(&mut game);
            let hero = &mut game.party[0];
            (hero.attack, hero.mp, hero.max_mp, hero.learnt[tech]) = (40, 99, 99, 1);
            let foe = MonsterDef {
                attacked: None,
                hit: None,
                elements: [None; 4],
                element: None,
                ..*doing(vec![Op::Pass])
            };
            let foe: &'static MonsterDef = Box::leak(Box::new(foe));
            let battle = game.battle.as_mut().unwrap();
            for e in 0..3 {
                battle.set_def(e, foe);
                battle.set_enemy_most(e, 999);
            }
            battle.reseed(5);
            // At whoever has the most others in reach.
            let reached = |&e: &usize| battle.would_reach(&game.party, 0, tech, e).count_ones();
            let at = (0..3).max_by_key(reached).unwrap();
            battle.try_cast(&mut game.party, 0, tech, Fighter::Enemy(at));
            for _ in 0..200 {
                let battle = game.battle.as_ref().unwrap();
                if battle.playing().is_none() {
                    break;
                }
                let press = timed && battle.on_time() == Some(true);
                game.update(if press { A } else { PRESS_NONE });
            }
            [0, 1, 2].map(|e| 999 - game.battle.as_ref().unwrap().enemy_hp(e))
        };
        let (plain, timed) = (cut(false), cut(true));
        let name = assets::SKILLS[tech].name;
        several += u32::from(plain.iter().filter(|&&hp| hp > 0).count() > 1);
        assert_eq!(timed, plain.map(|hp| hp + hp.div_ceil(4)), "{name}");
    }
    assert!(several > 0, "none cut more than one");
}

/// Two monsters do a double that heals: all of their side, both hopping, the
/// other's next turn waiting; alone, its script goes on.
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
        let mut hopped = [false; 2];
        for _ in 0..150 {
            let battle = game.battle.as_ref().unwrap();
            for (e, hopped) in hopped.iter_mut().enumerate() {
                *hopped |= battle.look(Fighter::Enemy(e), &game.party).hop > 0;
            }
            game.update(PRESS_NONE);
        }
        let battle = game.battle.as_ref().unwrap();
        ([0, 1].map(|e| battle.enemy_hp(e)), hopped, before)
    };
    let mended = 400 + (u32::from(heals) * u32::from(hit) / 100) as u16;
    let (healed, hopped, waits) = pair(vec![spell as u16].leak());
    assert_eq!((healed, hopped), ([mended; 2], [true; 2]));
    let (alone, hopped, usual) = pair(&[]);
    assert_eq!((alone, hopped), ([400; 2], [false; 2]), "done alone");
    assert!(waits > usual, "the other didn't wait: {waits}, {usual}");
}

/// Once the party's been on time, the corner says there's a blow to hit with A,
/// all along till it's landed; and once they've parried one, to block. Not
/// before, nor to someone asleep.
#[test]
fn the_buttons_say_what_was_found_out() {
    // What it says A does as a blow plays, on time if `time`, and for how long.
    let play = |game: &mut Game, time: bool| {
        let (mut said, mut ticks) = (Vec::new(), 0);
        for _ in 0..200 {
            let battle = game.battle.as_ref().unwrap();
            if battle.playing().is_none() {
                break;
            }
            said.extend(battle.a_word(&game.party));
            let now = time && battle.on_time() == Some(true);
            game.update(if now { A } else { PRESS_NONE });
            ticks += 1;
        }
        let shown = said.len();
        said.dedup();
        (said, shown * 2 > ticks)
    };
    let strikes = MonsterDef {
        attack: 20,
        attacked: None,
        hit: None,
        ..*doing(vec![Op::Attack(100)])
    };
    let strikes: &'static MonsterDef = Box::leak(Box::new(strikes));
    let mut game = sparring();
    let mut turn = |ours: bool, time: bool, asleep: bool| {
        let battle = game.battle.as_mut().unwrap();
        let choice = match ours {
            true => battle::Choice::Attack(0),
            false => battle::Choice::Defend,
        };
        battle.choose(choice);
        if !ours {
            battle.set_def(0, strikes);
            battle.set_wait(Fighter::Enemy(0), 0);
        }
        press_all(&mut game, &[A]);
        fight_until(&mut game, &[], |game| {
            game.battle.as_ref().unwrap().playing().is_some()
        });
        if asleep {
            let battle = game.battle.as_mut().unwrap();
            battle.give_status(0, defs::Status::Sleep);
        }
        let said = play(&mut game, time);
        if !asleep {
            fight_until(&mut game, &[], |game| {
                game.battle.as_ref().unwrap().commanding()
            });
        }
        said
    };
    assert!(turn(true, false, false).0.is_empty());
    turn(true, true, false);
    assert_eq!(turn(true, false, false), (vec!["HIT"], true));
    assert!(turn(false, false, false).0.is_empty());
    turn(false, true, false);
    assert_eq!(turn(false, false, false), (vec!["BLOCK"], true));
    assert!(turn(false, false, true).0.is_empty());
    let found = game.found;
    assert!(found.hit && found.block);
}

/// With hits found out about, a ring sets off from A as its word comes up, and
/// another just as it's time; without, none.
#[test]
fn a_ring_calls_when_its_time() {
    for found in [true, false] {
        let mut game = sparring();
        game.found.hit = found;
        let battle = game.battle.as_mut().unwrap();
        battle.found.hit = found;
        battle.choose(battle::Choice::Attack(0));
        press_all(&mut game, &[A]);
        let (mut rings, mut timed) = (Vec::new(), None);
        for _ in 0..200 {
            let battle = game.battle.as_ref().unwrap();
            rings.extend(battle.a_ring());
            // A press from the next tick on is.
            let now = timed.is_none() && battle.on_time() == Some(true);
            game.update(PRESS_NONE);
            if now {
                timed = Some(game.battle.as_ref().unwrap().a_ring());
            }
        }
        let first = rings.first().map(|&ring| ring < 3);
        assert_eq!(first, found.then_some(true), "as the word comes up");
        assert_eq!(timed, Some(found.then_some(0)), "as it's time");
    }
}
