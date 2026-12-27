//! Tests of Call: monsters out of cards, in battle.

use crate::{
    Buttons, Game,
    assets::{self, CARDS, MONSTERS, SKILLS},
    battle::{Choice, Fighter, MonsterDef, Pose, Status, elemental, kind_of},
    battle_tests::{A, B, DOWN, arena_of, doing, fight, fight_until, press_all, skill_index},
    cards::{self, Card, LEVELS},
    fixtures::monster,
    items::{Slot, Spell, Stats},
    map::Map,
    npc::Op,
    skills::{CAST_STEP, Kind, LEAF},
};
use defs::Affinity;
use embedded_graphics::prelude::Point;

/// A card that can be called, the first `wanted`.
fn callable(wanted: impl Fn(usize) -> bool) -> usize {
    (0..CARDS.len())
        .find(|&c| cards::callable(c) && wanted(c))
        .expect("a card like that")
}

/// Whether whoever `card` calls feeds on an element.
fn feeds(card: usize) -> bool {
    let calls = CARDS[card].calls[0];
    let element = MONSTERS[usize::from(calls)].element;
    matches!(element, Some((Affinity::Absorb, _)))
}

/// A monster of no element, or this one, that only ever attacks.
fn foe(element: Option<(Affinity, Spell)>) -> &'static MonsterDef {
    Box::leak(Box::new(MonsterDef {
        element,
        defense: 0,
        turn: None,
        attacked: None,
        hit: None,
        casts: [None; 4],
        hurt: None,
        dead: None,
        ..*kind_of(monster("Snake"))
    }))
}

/// A battle with a tough monster, the hero alone, knowing Call and with
/// `copies` of `card` in the Cards, waiting for his command.
fn caller(card: usize, copies: &[Card]) -> Game {
    let mut game = fight(monster("Snake"));
    game.party.truncate(1);
    let hero = &mut game.party[0];
    hero.learnt = [0; assets::SKILL_COUNT];
    hero.scrolls = [None; 2];
    hero.learnt[skill_index("call")] = 1;
    hero.max_hp = 200;
    for &copy in copies {
        game.cards.add(copy);
    }
    let battle = game.battle.as_mut().unwrap();
    battle.cards = true;
    battle.set_def(0, foe(None));
    battle.set_enemy_hp(0, 9999);
    fight_until(&mut game, &[], |game| {
        game.battle.as_ref().unwrap().commanding()
    });
    game.party[0].hp = 77;
    // To the Skill list, its only one, and the cards.
    press_all(&mut game, &[DOWN, A, A]);
    assert!(game.battle.as_ref().unwrap().calling());
    game.battle.as_mut().unwrap().call_from(card);
    game
}

/// On, till whoever's turn it is chooses, or it's over.
fn till_command(game: &mut Game) {
    game.update(Buttons::default());
    fight_until(game, &[], |game| {
        (game.battle.as_ref()).is_none_or(|battle| battle.commanding())
    });
}

/// Called by a card of two, a monster takes the caster's place at once,
/// stronger by the card picked, which is used up; back home, the caster's
/// as they were.
#[test]
fn a_monster_called_and_sent_home() {
    let card = callable(|_| true);
    let plain = Card::plain(card);
    let best = Card {
        exp: LEVELS[2],
        ..plain
    };
    // The weakest is chosen, unless the player goes to another.
    let mut game = caller(card, &[plain, best]);
    press_all(&mut game, &[A, A]);
    till_command(&mut game);
    assert_eq!(game.cards.best(card), Some(best));
    let mut game = caller(card, &[plain, best]);
    let left = Buttons {
        left: true,
        ..Buttons::default()
    };
    press_all(&mut game, &[A, left, A]);
    till_command(&mut game);
    let called = game.party[0];
    let kind = &MONSTERS[usize::from(CARDS[card].calls[0])];
    assert_eq!(called.name, kind.name);
    let of = |card: Card| Stats::called(&Stats::new(0), card, None).unwrap();
    assert_eq!(called.max_hp, of(best).max_hp);
    assert!(of(best).max_hp > of(plain).max_hp && of(best).attack > of(plain).attack);
    assert_eq!(
        (game.cards.count(card), game.cards.best(card)),
        (1, Some(plain))
    );
    // Return, the last command.
    game.party[0].hp -= 1;
    let up = Buttons {
        up: true,
        ..Buttons::default()
    };
    press_all(&mut game, &[up, A, A]);
    fight_until(&mut game, &[], |game| game.party[0].called.is_none());
    assert_eq!((game.party[0].hp, game.party[0].max_hp), (77, 200));
    assert_eq!(game.cards.count(card), 1, "it's used up");
}

/// A monster called hops as it casts, as those it's up against do.
#[test]
fn a_monster_called_hops_to_cast() {
    let card = callable(|_| true);
    let mut game = caller(card, &[Card::plain(card); 2]);
    press_all(&mut game, &[A, A]);
    till_command(&mut game);
    let (heal, me) = (skill_index("heal"), Fighter::Party(0));
    (game.party[0].learnt[heal], game.party[0].mp) = (1, 99);
    let battle = game.battle.as_mut().unwrap();
    battle.try_cast(&mut game.party, 0, heal, me);
    fight_until(&mut game, &[], |game| {
        game.battle.as_ref().unwrap().look(me, &game.party).hop > 0
    });
}

/// A copy that points more ways is quicker, and better guarded; no
/// stronger.
#[test]
fn arrows_make_it_quicker() {
    let few = Card {
        arrows: 0b1,
        ..Card::plain(callable(|_| true))
    };
    let many = Card {
        arrows: 0b1111,
        ..few
    };
    let [few, many] = [few, many].map(|card| Stats::called(&Stats::new(0), card, None).unwrap());
    assert!(many.speed > few.speed && many.defense > few.defense);
    assert_eq!((many.max_hp, many.attack), (few.max_hp, few.attack));
}

/// What feeds on an element is at home in it, and as far from its opposite
/// as that: called, its fire heals it and ice hurts it as when it's met.
#[test]
fn its_at_home_in_its_element() {
    let card = callable(feeds);
    let called = Stats::called(&Stats::new(0), Card::plain(card), None).unwrap();
    let kind = called.monster().unwrap();
    let (_, own) = kind.element.unwrap();
    let away = own.opposite();
    let at_home = called.affinity[own as usize];
    assert!(at_home > 0, "{:?}", called.affinity);
    // Of the elements: one that heals is at home in leaf magic too.
    for (n, &a) in called.affinity[..LEAF].iter().enumerate() {
        let expected = match n {
            n if n == own as usize => at_home,
            n if n == away as usize => -at_home,
            _ => 0,
        };
        assert_eq!(a, expected, "{:?}", called.affinity);
    }
    assert_eq!(called.suffers(own, 10), (10, true));
    assert_eq!(called.suffers(away, 10), elemental(kind, away, 10));
    assert!(elemental(kind, away, 10).0 > 10);
}

/// What its kind says it's at home in, `(affinity …)`, goes before what it
/// casts, whatever its card.
#[test]
fn its_kind_may_say_where_its_at_home() {
    for card in (0..CARDS.len()).filter(|&c| cards::callable(c)) {
        let Some(said) = kind_of(CARDS[card].calls[0]).affinity else {
            continue;
        };
        for card in [Card::plain(card), Card::plain(card).raised(3)] {
            let called = Stats::called(&Stats::new(0), card, None).unwrap();
            assert_eq!(called.affinity, said, "{}", called.name);
        }
    }
}

/// A skill monsters of a kind were taught is known by whoever comes of it,
/// by any copy of their card, or along with another; the next one goes in
/// its place. Those not taught know what they did.
#[test]
fn whats_taught_is_known_by_the_kind() {
    let mut game = all_called();
    let kinds: Vec<u16> = game.party.iter().filter_map(|s| s.called).collect();
    let along = kinds[1];
    let card = callable(|c| CARDS[c].calls[0] == along);
    let unknown = |s: &usize| !kind_of(along).skills.contains(&(*s as u16));
    let new: Vec<usize> = (0..SKILLS.len()).filter(unknown).take(2).collect();
    for &skill in &new {
        game.cards.teach(card, skill);
        assert_eq!(game.cards.taught(along), Some(skill));
    }
    assert_eq!(game.cards.taught(kinds[0]), None);
    for level in 0..2 {
        let (copy, taught) = (Card::plain(card).raised(level), game.cards.taught(along));
        let called = Stats::called(&Stats::new(0), copy, taught).unwrap();
        assert_eq!((called.learnt[new[0]], called.learnt[new[1]]), (0, 1));
    }
    // Along with another: called home, then again.
    let by = sleeper(|c| CARDS[c].calls[0] == kinds[0]);
    let mut game = waker(by, true);
    game.cards.teach(card, new[1]);
    for n in 1..3 {
        let _ = game.party.push(Stats::new(n));
    }
    press_all(&mut game, &[A, A]);
    till_command(&mut game);
    assert_eq!(game.party[1].called, Some(along));
    assert!(game.party[1].learnt[new[1]] > 0 && game.party[0].learnt[new[1]] == 0);
}

/// The more at home in leaf magic whoever calls, the more HP it has; and
/// calling makes them more so.
#[test]
fn leaf_magic_wakes_it() {
    let card = callable(|_| true);
    let mut leafy = Stats::new(0);
    leafy.affinity = [0; 5];
    let plain = Stats::called(&leafy, Card::plain(card), None).unwrap();
    leafy.affinity[LEAF] = 20;
    let more = Stats::called(&leafy, Card::plain(card), None).unwrap();
    assert_eq!(more.max_hp, plain.max_hp * 120 / 100);
    assert_eq!((more.hp, more.attack), (more.max_hp, plain.attack));

    let mut game = caller(card, &[Card::plain(card); 2]);
    let was = game.party[0].affinity[LEAF];
    press_all(&mut game, &[A, A]);
    till_command(&mut game);
    game.battle.as_mut().unwrap().break_off();
    for _ in 0..200 {
        game.update(Buttons::default());
    }
    assert_eq!(game.party[0].affinity[LEAF], was + CAST_STEP);
}

/// Each call counts its card's strength towards mastering Call: then
/// Call★ is there beside it.
#[test]
fn stronger_cards_master_it_sooner() {
    let (call, star) = (skill_index("call"), skill_index("call-star"));
    let toward = |points: u8| {
        let card = callable(|c| CARDS[c].strength == points);
        let mut game = caller(card, &[Card::plain(card); 2]);
        crate::items::add(&mut game.inventory, scroll(), 1);
        let slotted = |i: &usize| assets::ITEMS[*i].slots > 0;
        let weapon = (0..assets::ITEM_COUNT).find(slotted);
        game.party[0].gear[Slot::Weapon as usize] = weapon.map(|w| w as u16);
        game.party[0].affinity[LEAF] = 50;
        game.party[0].socket(&mut game.inventory, 0, Some(scroll()));
        press_all(&mut game, &[A, A]);
        till_command(&mut game);
        game.battle.as_mut().unwrap().break_off();
        for _ in 0..200 {
            game.update(Buttons::default());
        }
        let (skill, progress) = game.party[0].mastering(0).expect("to be mastered");
        assert_eq!(skill, call);
        progress.ap
    };
    let strengths = || (0..CARDS.len()).filter(|&c| cards::callable(c));
    let most = strengths().map(|c| CARDS[c].strength).max().unwrap();
    let least = strengths().map(|c| CARDS[c].strength).min().unwrap();
    assert!(most > least);
    assert_eq!([toward(least), toward(most)], [least.into(), most.into()]);
    let mut stats = Stats::new(0);
    for (learnt, there) in [(1, false), (2, true)] {
        stats.learnt[call] = learnt;
        assert_eq!(stats.spells().iter().any(|&(s, _)| s == star), there);
        assert!(!stats.starred(call), "that's the other one's");
    }
}

/// The scroll that teaches Call.
fn scroll() -> usize {
    let teaches = |&i: &usize| crate::skills::taught(i) == Some(skill_index("call"));
    (0..assets::ITEM_COUNT)
        .find(teaches)
        .expect("a scroll that teaches Call")
}

/// A card that's one of a kind that Call★ wakes someone by, the first
/// `wanted`.
fn sleeper(wanted: impl Fn(usize) -> bool) -> usize {
    (0..CARDS.len())
        .find(|&c| CARDS[c].unique && !CARDS[c].calls.is_empty() && wanted(c))
        .expect("a card like that")
}

/// A battle as [`caller`]'s, the hero having mastered Call, choosing
/// from `card` with it or, `star`red, with Call★.
fn waker(card: usize, star: bool) -> Game {
    let mut game = caller(card, &[Card::plain(card)]);
    press_all(&mut game, &[B, B]);
    game.party[0].learnt[skill_index("call")] = 2;
    press_all(&mut game, &[A]);
    if star {
        press_all(&mut game, &[DOWN]);
    }
    press_all(&mut game, &[A]);
    game.battle.as_mut().unwrap().call_from(card);
    game
}

/// Call★ wakes who's in a card that's one of a kind, and nobody else, as
/// Call doesn't wake them: the card stays, at rest till a night's sleep.
#[test]
fn call_star_wakes_one_of_a_kind() {
    let card = sleeper(|_| true);
    let calling = |game: &Game| game.battle.as_ref().unwrap().calling();
    let mut game = waker(card, false);
    press_all(&mut game, &[A, A]);
    assert!(calling(&game), "not by Call");
    let other = callable(|_| true);
    let mut game = waker(other, true);
    press_all(&mut game, &[A, A]);
    assert!(calling(&game), "not by Call★");

    let mut game = waker(card, true);
    press_all(&mut game, &[A, A]);
    till_command(&mut game);
    assert_eq!(game.party[0].called, Some(CARDS[card].calls[0]));
    assert_eq!(game.cards.count(card), 1);
    let resting = |game: &Game| game.cards.resting.contains(&(card as u8));
    assert!(resting(&game));
    // Home, and not again today.
    let up = Buttons {
        up: true,
        ..Buttons::default()
    };
    press_all(&mut game, &[up, A, A]);
    fight_until(&mut game, &[], |game| game.party[0].called.is_none());
    till_command(&mut game);
    press_all(&mut game, &[DOWN, A, DOWN, A]);
    game.battle.as_mut().unwrap().call_from(card);
    press_all(&mut game, &[A, A]);
    assert!(calling(&game));

    game.battle.as_mut().unwrap().break_off();
    for _ in 0..200 {
        game.update(Buttons::default());
    }
    game.sleep = Some(crate::npc::Sleep {
        pillow: game.player.px(),
        from: game.player.pos,
        dir: game.player.dir,
        ticks: 0,
    });
    for _ in 0..1000 {
        game.update(Buttons::default());
    }
    assert!(!resting(&game));
}

/// Three of the party, in a battle with someone a card brings with others
/// along, just called by the first of them.
fn all_called() -> Game {
    let card = sleeper(|c| {
        let recalls = |s: &u16| matches!(SKILLS[usize::from(*s)].kind, Kind::Recall { .. });
        CARDS[c].calls.len() == 3 && kind_of(CARDS[c].calls[0]).skills.iter().any(recalls)
    });
    let mut game = waker(card, true);
    for n in 1..3 {
        let _ = game.party.push(Stats {
            hp: 50 + n,
            ..Stats::new(n)
        });
    }
    press_all(&mut game, &[A, A]);
    till_command(&mut game);
    for (m, &monster) in CARDS[card].calls.iter().enumerate() {
        assert_eq!(game.party[m].called, Some(monster));
        game.party[m].hp = 50;
    }
    game
}

/// Whether party member `m` shows, in the next few ticks.
fn shows(game: &mut Game, m: usize) -> bool {
    (0..4).any(|_| {
        game.update(Buttons::default());
        let battle = game.battle.as_ref().unwrap();
        battle.look(Fighter::Party(m), &game.party).visible
    })
}

/// Those who come along take everyone's places; fallen, one's gone till
/// it's called again; once whoever was called falls, all of the party's
/// back.
#[test]
fn the_party_makes_room_for_them() {
    let mut game = all_called();
    let recalls = |s: &usize| matches!(SKILLS[*s].kind, Kind::Recall { .. });
    let recall = (0..SKILLS.len()).find(recalls).unwrap();
    let allowed = |game: &Game| game.battle.as_ref().unwrap().allows(recall, &game.party);
    assert!(!allowed(&game), "nobody has fallen");
    // One felled isn't seen again, and it's not lost.
    game.party[2].hp = 0;
    let battle = game.battle.as_mut().unwrap();
    battle.try_attack(&game.party, 0, 0);
    till_command(&mut game);
    assert!(!shows(&mut game, 2) && shows(&mut game, 1) && allowed(&game));
    let battle = game.battle.as_mut().unwrap();
    battle.try_cast(&mut game.party, 0, recall, Fighter::Party(0));
    till_command(&mut game);
    assert!(game.party[2].hp > 0 && shows(&mut game, 2));
    // Whoever was called falls.
    game.party[0].hp = 0;
    let battle = game.battle.as_mut().unwrap();
    battle.try_attack(&game.party, 1, 0);
    fight_until(&mut game, &[], |game| {
        game.party.iter().all(|s| s.called.is_none())
    });
    let hp: Vec<u16> = game.party.iter().map(|s| s.hp).collect();
    assert_eq!(hp, [77, 51, 52]);
    till_command(&mut game);
    assert!(game.battle.is_some());
}

/// Called, a card that does something does it for everyone it can, once,
/// nobody taking the caster's place: every foe hurt, or all of the party
/// healed or boosted, by any of what it may do.
#[test]
fn a_card_that_does_something_does_it_once() {
    let does = |c: &usize| CARDS[*c].does.len() > 1 && !CARDS[*c].unique;
    let card = (0..CARDS.len()).find(does).expect("a card like that");
    let mut seen = std::collections::BTreeSet::new();
    for seed in 1..40 {
        let mut game = caller(card, &[Card::plain(card); 2]);
        let _ = game.party.push(Stats {
            max_hp: 900,
            ..Stats::new(1)
        });
        game.party[1].hp = 100;
        game.battle.as_mut().unwrap().reseed(seed);
        press_all(&mut game, &[A, A]);
        let mut said = std::string::String::new();
        for _ in 0..2000 {
            game.update(Buttons::default());
            let battle = game.battle.as_ref().unwrap();
            if battle.message().contains('!') {
                said = battle.message().into();
            }
            if battle.commanding() || matches!(battle.turn_and_wait(0).0, Fighter::Enemy(_)) {
                break;
            }
        }
        assert!(game.party.iter().all(|s| s.called.is_none()));
        assert_eq!(game.cards.count(card), 1, "used up");
        let battle = game.battle.as_ref().unwrap();
        let hurt = battle.enemy_hp(0) < 9999;
        let helped = game.party[1].hp > 100 || battle.boost(Fighter::Party(1)).is_some();
        assert!(hurt != helped, "{said}: {hurt} {helped}");
        assert!(crate::rich::has_icons(&said), "{said}");
        seen.insert(said);
    }
    assert_eq!(seen.len(), CARDS[card].does.len(), "{seen:?}");
}

/// One of a kind does it by Call★, at every foe there is, and rests.
#[test]
fn a_card_one_of_a_kind_does_it_once_a_day() {
    let does = |c: &usize| !CARDS[*c].does.is_empty() && CARDS[*c].unique;
    let card = (0..CARDS.len()).find(does).expect("a card like that");
    let mut game = waker(card, true);
    press_all(&mut game, &[A, A]);
    fight_until(&mut game, &[], |game| {
        game.battle.as_ref().unwrap().enemy_hp(0) < 9999
    });
    assert_eq!(game.cards.count(card), 1);
    assert!(game.cards.resting.contains(&(card as u8)));
}

/// Covering, one steps in before whoever else is struck at, takes the blow
/// for them, and is back where it stood after.
#[test]
fn it_covers_the_others() {
    let cover = skill_index("cover");
    let fought = |covers: bool| {
        let mut game = caller(callable(|_| true), &[]);
        press_all(&mut game, &[B, B]);
        let _ = game.party.push(Stats::new(1));
        for stats in &mut game.party {
            (stats.hp, stats.max_hp, stats.mp) = (900, 900, 99);
            stats.defense = 0;
        }
        game.party[0].learnt[cover] = 1;
        let home = game.battle.as_ref().unwrap().spot(0);
        let mut stepped = false;
        for _ in 0..12 {
            let battle = game.battle.as_mut().unwrap();
            assert_eq!(battle.spot(0), home);
            if covers && battle.choosing() == Some(0) {
                battle.try_cast(&mut game.party, 0, cover, Fighter::Party(0));
            } else {
                battle.choose(Choice::Defend);
                press_all(&mut game, &[A]);
            }
            while !game.battle.as_ref().unwrap().commanding() {
                game.update(Buttons::default());
                stepped |= game.battle.as_ref().unwrap().spot(0) != home;
            }
        }
        (game.party[0].hp < 900, game.party[1].hp < 900, stepped)
    };
    assert_eq!(fought(true), (true, false, true));
    assert_eq!(fought(false), (true, true, false));
}

/// A monster covers its side, too.
#[test]
fn a_monster_covers_its_side() {
    let mut game = Game::with_map(
        Map::new(arena_of(&[monster("Snake"), monster("Knight")])),
        Point::new(46, 46),
    );
    game.update(Buttons::default());
    till_command(&mut game);
    let battle = game.battle.as_mut().unwrap();
    assert_eq!(battle.enemy_count(), 2);
    let knight = (0..2).find(|&e| battle.enemy_name(e) == "Knight").unwrap();
    for e in 0..2 {
        battle.set_enemy_hp(e, 999);
    }
    battle.set_steady(true);
    battle.set_wait(Fighter::Enemy(knight), 0);
    battle.choose(Choice::Defend);
    press_all(&mut game, &[A]);
    till_command(&mut game);
    let battle = game.battle.as_mut().unwrap();
    battle.try_attack(&game.party, 0, 1 - knight);
    fight_until(&mut game, &[], |game| {
        let battle = game.battle.as_ref().unwrap();
        (0..2).any(|e| battle.enemy_hp(e) < 999)
    });
    let battle = game.battle.as_ref().unwrap();
    assert_eq!(battle.enemy_hp(1 - knight), 999);
}

/// The last of a kind stays in the Cards, and so do those of nobody
/// who'd come.
#[test]
fn it_takes_two_and_a_monster() {
    let card = callable(|_| true);
    let mut game = caller(card, &[Card::plain(card)]);
    press_all(&mut game, &[A, A]);
    assert!(game.battle.as_ref().unwrap().calling());
    let nobody = (0..CARDS.len()).find(|&c| CARDS[c].calls.is_empty());
    let nobody = nobody.expect("a card of nobody");
    let mut game = caller(nobody, &[Card::plain(nobody); 3]);
    press_all(&mut game, &[A, A]);
    assert!(game.battle.as_ref().unwrap().calling());
    press_all(&mut game, &[B]);
    assert!(game.battle.as_ref().unwrap().choosing_skill());
}

/// Fallen, the monster's gone, and the caster fights on: it isn't lost.
#[test]
fn whoever_called_is_back_when_it_falls() {
    let card = callable(|_| true);
    let mut game = caller(card, &[Card::plain(card); 2]);
    press_all(&mut game, &[A, A]);
    till_command(&mut game);
    assert!(game.party[0].called.is_some());
    (game.party[0].hp, game.party[0].defense) = (1, 0);
    fight_until(&mut game, &[A, A], |game| game.party[0].called.is_none());
    assert_eq!(game.party[0].hp, 77);
    till_command(&mut game);
    assert!(game.battle.is_some());
}

/// Won with the monster on the field: the caster's back to cheer, and
/// learns from it.
#[test]
fn whoever_called_is_back_when_its_won() {
    let card = callable(|_| true);
    let mut game = caller(card, &[Card::plain(card); 2]);
    press_all(&mut game, &[A, A]);
    till_command(&mut game);
    game.battle.as_mut().unwrap().set_enemy_hp(0, 1);
    press_all(&mut game, &[A, A]);
    fight_until(&mut game, &[], |game| {
        let battle = game.battle.as_ref().unwrap();
        battle.look(Fighter::Party(0), &game.party).pose == Pose::Cheer
            && game.party[0].called.is_none()
    });
    assert_eq!(game.party[0].hp, 77);
    for _ in 0..500 {
        press_all(&mut game, &[A]);
    }
    assert!(game.battle.is_none() && game.party[0].hp == 77);
}

/// However it ends, whoever's away is back: got away from, with a monster
/// on the field.
#[test]
fn whoever_called_is_back_when_it_ends() {
    let card = callable(|_| true);
    let mut game = caller(card, &[Card::plain(card); 2]);
    press_all(&mut game, &[A, A]);
    till_command(&mut game);
    game.battle.as_mut().unwrap().break_off();
    for _ in 0..200 {
        game.update(Buttons::default());
    }
    assert!(game.battle.is_none());
    assert!(game.party[0].called.is_none() && game.party[0].hp == 77);
}

/// One that feeds on an element strikes in it: what's immune takes
/// nothing, and what it hurts most, twice.
#[test]
fn its_element_is_in_its_blows() {
    let card = callable(feeds);
    let calls = CARDS[card].calls[0];
    let (_, spell) = MONSTERS[usize::from(calls)].element.unwrap();
    let hurt = |affinity| {
        let mut game = caller(card, &[Card::plain(card); 2]);
        press_all(&mut game, &[A, A]);
        till_command(&mut game);
        let battle = game.battle.as_mut().unwrap();
        battle.set_def(0, foe(affinity));
        battle.reseed(7);
        press_all(&mut game, &[A, A]);
        till_command(&mut game);
        9999 - game.battle.as_ref().unwrap().enemy_hp(0)
    };
    let plain = hurt(None);
    assert!(plain > 0);
    assert_eq!(hurt(Some((Affinity::Immune, spell))), 0);
    assert!(hurt(Some((Affinity::Immune, spell.opposite()))) > plain * 3 / 2);
}

/// What hurts it most says so over it, as over a monster met; its own
/// element heals it, and says no word. Spells or plain attacks: a monster
/// met strikes in the element it feeds on, as one called does.
#[test]
fn its_element_says_so_over_it() {
    let card = callable(feeds);
    let calls = CARDS[card].calls[0];
    let (_, own) = MONSTERS[usize::from(calls)].element.unwrap();
    let said = |op: Op, element: Option<Spell>| {
        let mut game = caller(card, &[Card::plain(card); 2]);
        press_all(&mut game, &[A, A]);
        till_command(&mut game);
        let hp = game.party[0].hp / 2;
        game.party[0].hp = hp;
        let foe = Box::leak(Box::new(MonsterDef {
            element: element.map(|e| (Affinity::Absorb, e)),
            ..*doing(vec![op])
        }));
        game.battle.as_mut().unwrap().set_def(0, foe);
        fight_until(&mut game, &[A, A], |game| game.party[0].hp != hp);
        let battle = game.battle.as_ref().unwrap();
        (game.party[0].hp > hp, battle.popup_words())
    };
    let casts = |element: Spell| {
        let mut skills = SKILLS.iter();
        let skill = skills.position(|s| matches!(s.kind, Kind::Spell(e, _) if e == element));
        said(Op::Skill(skill.unwrap() as u16), None)
    };
    let strikes = |element| said(Op::Attack(100), element);
    assert_eq!(casts(own.opposite()), (false, vec!["WEAK"]));
    assert_eq!(casts(own), (true, vec![]));
    assert_eq!(strikes(Some(own.opposite())), (false, vec!["WEAK"]));
    assert_eq!(strikes(Some(own)), (true, vec![]));
    assert_eq!(strikes(None), (false, vec![]));
}

/// It knows the skills its kind's script uses, Drain among them: chosen as
/// the party's are, for its MP, what it takes off a foe its own.
#[test]
fn it_drains_when_told_to() {
    let drains = |skill: &u16| matches!(SKILLS[usize::from(*skill)].kind, Kind::Drain(_));
    let skills = |card: usize| kind_of(CARDS[card].calls[0]).skills;
    let card = callable(|c| skills(c).iter().any(drains));
    let skill = usize::from(*skills(card).iter().find(|s| drains(s)).unwrap());
    let mut game = caller(card, &[Card::plain(card); 2]);
    press_all(&mut game, &[A, A]);
    till_command(&mut game);
    let called = &mut game.party[0];
    let known: Vec<usize> = called.spells().iter().map(|&(s, _)| s).collect();
    assert_eq!(known.len(), skills(card).len());
    (called.hp, called.defense) = (1, 9999);
    let mp = called.mp;
    let battle = game.battle.as_mut().unwrap();
    battle.try_cast(&mut game.party, 0, skill, Fighter::Enemy(0));
    fight_until(&mut game, &[], |game| {
        game.battle.as_ref().unwrap().enemy_hp(0) < 9999
    });
    let took = 9999 - game.battle.as_ref().unwrap().enemy_hp(0);
    assert_eq!(game.party[0].hp, 1 + took);
    assert_eq!(game.party[0].mp, mp - SKILLS[skill].mp);
}

/// Its blows leave what its kind's do, poison, on the foe.
#[test]
fn its_bite_poisons() {
    let inflicts = |c: usize| kind_of(CARDS[c].calls[0]).inflicts;
    let card = callable(|c| inflicts(c).is_some() && !feeds(c));
    let (status, _) = inflicts(card).unwrap();
    let mut game = caller(card, &[Card::plain(card); 2]);
    press_all(&mut game, &[A, A]);
    till_command(&mut game);
    game.battle.as_mut().unwrap().set_sure_statuses(true);
    press_all(&mut game, &[A, A]);
    fight_until(&mut game, &[], |game| {
        game.battle.as_ref().unwrap().enemy_hp(0) < 9999
    });
    let battle = game.battle.as_ref().unwrap();
    assert_eq!(battle.status_of(0), Some(status));
}

/// Of the MP it has when it's met, it has half by a card just got, more a
/// level, and all by one at its last.
#[test]
fn its_mp_goes_by_the_cards_level() {
    let card = callable(|c| kind_of(CARDS[c].calls[0]).mp > 5);
    let most = kind_of(CARDS[card].calls[0]).mp;
    let mp = |level| {
        let card = Card::plain(card).raised(level);
        Stats::called(&Stats::new(0), card, None).unwrap().mp
    };
    let last = LEVELS.len() as u8;
    assert_eq!((mp(0), mp(last)), (most / 2, most));
    assert!((0..last).all(|level| mp(level) < mp(level + 1)));
}

/// What no status sticks to when it's met has none called either, and
/// flinches as it does there; what one sticks to has it.
#[test]
fn no_status_sticks_to_it() {
    let kind = |c: usize| kind_of(CARDS[c].calls[0]);
    let tough = waker(
        sleeper(|c| kind(c).no_status && kind(c).flinch.is_some()),
        true,
    );
    let plain = callable(|c| !kind(c).no_status);
    let plain = caller(plain, &[Card::plain(plain); 2]);
    for (mut game, poisoned) in [(tough, false), (plain, true)] {
        press_all(&mut game, &[A, A]);
        till_command(&mut game);
        let hp = game.party[0].hp;
        let bites = MonsterDef {
            inflicts: Some((Status::Poison, 100)),
            ..*doing(vec![Op::Attack(100)])
        };
        let battle = game.battle.as_mut().unwrap();
        battle.set_def(0, Box::leak(Box::new(bites)));
        fight_until(&mut game, &[A, A], |game| game.party[0].hp < hp);
        let battle = game.battle.as_ref().unwrap();
        assert_eq!(battle.party_status(0).is_some(), poisoned);
        let look = battle.look(Fighter::Party(0), &game.party);
        assert_eq!(look.flinch.is_some(), !poisoned);
    }
}

/// Its scroll goes in the weapon of whoever's enough at home in leaf magic,
/// whoever that is, and it says how much it takes.
#[test]
fn for_who_is_at_home_in_leaf() {
    let scroll = scroll();
    let only = assets::ITEMS[scroll].only.expect("only for someone");
    let (home, least) = only.home.expect("for a home");
    assert_eq!(usize::from(home), LEAF);
    for who in 0..assets::CHARACTERS.len() as u16 {
        let mut stats = Stats::new(who);
        stats.affinity[LEAF] = least - 1;
        let why = stats.keeps_out(scroll).expect("in all the same");
        assert!(why.contains("leaf") && why.contains(&std::format!("{least}")));
        stats.affinity[LEAF] = least;
        assert!(stats.takes(scroll));
    }
}

/// A double it can do with one of the party is in both their lists while
/// it's there: its technique, their spell.
#[test]
fn its_doubles_are_theirs_too() {
    let double = |c: usize| {
        let knows = |s: usize| {
            let skills = kind_of(CARDS[c].calls[0]).skills;
            skills.contains(&(s as u16))
        };
        (0..SKILLS.len()).find_map(|d| match SKILLS[d].kind {
            Kind::Double { tech, spell, .. } if knows(tech) => Some((d, spell)),
            _ => None,
        })
    };
    let card = callable(|c| double(c).is_some());
    let (double, spell) = double(card).unwrap();
    let mut hero = Stats::new(0);
    hero.learnt[spell] = 1;
    let called = Stats::called(&Stats::new(1), Card::plain(card), None).unwrap();
    let party = [hero, called].into_iter().collect();
    for (m, with) in [(0, 1), (1, 0)] {
        let list = crate::battle::skill_list(&party, m);
        assert!(list.contains(&(double, None, Some(with))), "{m}");
    }
}

/// Return asks first, as Defend does: B takes it back.
#[test]
fn return_is_confirmed() {
    let card = callable(|_| true);
    let mut game = caller(card, &[Card::plain(card); 2]);
    press_all(&mut game, &[A, A]);
    till_command(&mut game);
    let up = Buttons {
        up: true,
        ..Buttons::default()
    };
    press_all(&mut game, &[up, A]);
    let battle = |game: &Game| game.battle.as_ref().unwrap().commanding();
    assert!(!battle(&game) && game.party[0].called.is_some());
    press_all(&mut game, &[B]);
    assert!(battle(&game) && game.party[0].called.is_some());
    press_all(&mut game, &[A, A]);
    fight_until(&mut game, &[], |game| game.party[0].called.is_none());
}
