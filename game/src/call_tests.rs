//! Tests of Call: monsters out of cards, in battle.

use crate::{
    Buttons, Game,
    assets::{self, CARDS, MONSTERS, SKILLS},
    battle::{Fighter, MonsterDef, Pose, elemental, kind_of},
    battle_tests::{A, B, DOWN, fight, fight_until, press_all, skill_index},
    cards::{Card, LEVELS},
    fixtures::monster,
    items::{Spell, Stats},
    skills::{CAST_STEP, Kind, LEAF},
};
use defs::Affinity;

/// A card that can be called, the first `wanted`.
fn callable(wanted: impl Fn(usize) -> bool) -> usize {
    (0..CARDS.len())
        .find(|&c| CARDS[c].calls.is_some() && wanted(c))
        .expect("a card like that")
}

/// Whether whoever `card` calls feeds on an element.
fn feeds(card: usize) -> bool {
    let calls = CARDS[card].calls.unwrap();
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
    let kind = &MONSTERS[usize::from(CARDS[card].calls.unwrap())];
    assert_eq!(called.name, kind.name);
    let of = |card: Card| Stats::called(&Stats::new(0), card).unwrap();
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
    let [few, many] = [few, many].map(|card| Stats::called(&Stats::new(0), card).unwrap());
    assert!(many.speed > few.speed && many.defense > few.defense);
    assert_eq!((many.max_hp, many.attack), (few.max_hp, few.attack));
}

/// What feeds on an element is at home in it, and as far from its opposite
/// as that: called, its fire heals it and ice hurts it as when it's met.
#[test]
fn its_at_home_in_its_element() {
    let card = callable(feeds);
    let called = Stats::called(&Stats::new(0), Card::plain(card)).unwrap();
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

/// The more at home in leaf magic whoever calls, the more HP it has; and
/// calling makes them more so.
#[test]
fn leaf_magic_wakes_it() {
    let card = callable(|_| true);
    let mut leafy = Stats::new(0);
    leafy.affinity = [0; 5];
    let plain = Stats::called(&leafy, Card::plain(card)).unwrap();
    leafy.affinity[LEAF] = 20;
    let more = Stats::called(&leafy, Card::plain(card)).unwrap();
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

/// The last of a kind stays in the Cards, and so do those of nobody
/// who'd come.
#[test]
fn it_takes_two_and_a_monster() {
    let card = callable(|_| true);
    let mut game = caller(card, &[Card::plain(card)]);
    press_all(&mut game, &[A, A]);
    assert!(game.battle.as_ref().unwrap().calling());
    let nobody = (0..CARDS.len()).find(|&c| CARDS[c].calls.is_none());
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
    let calls = CARDS[card].calls.unwrap();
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

/// It knows the skills its kind's script uses, Drain among them: chosen as
/// the party's are, for its MP, what it takes off a foe its own.
#[test]
fn it_drains_when_told_to() {
    let drains = |skill: &u16| matches!(SKILLS[usize::from(*skill)].kind, Kind::Drain(_));
    let skills = |card: usize| kind_of(CARDS[card].calls.unwrap()).skills;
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
    let inflicts = |c: usize| kind_of(CARDS[c].calls.unwrap()).inflicts;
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

/// Only for who it's for: the others' weapons don't take its scroll.
#[test]
fn only_hers() {
    let scroll = (0..assets::ITEM_COUNT)
        .find(|&i| {
            let skill = crate::skills::taught(i);
            skill.is_some_and(|s| assets::SKILLS[s].kind == Kind::Call)
        })
        .expect("a scroll that teaches Call");
    let only = assets::ITEMS[scroll].only.expect("only for someone");
    for who in 0..assets::CHARACTERS.len() as u16 {
        assert_eq!(Stats::new(who).takes(scroll), only.who.contains(&who));
    }
}

/// A double it can do with one of the party is in both their lists while
/// it's there: its technique, their spell.
#[test]
fn its_doubles_are_theirs_too() {
    let double = |c: usize| {
        let knows = |s: usize| {
            let skills = kind_of(CARDS[c].calls.unwrap()).skills;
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
    let called = Stats::called(&Stats::new(1), Card::plain(card)).unwrap();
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
