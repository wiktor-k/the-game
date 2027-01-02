//! Tests of battles, played on a small map.

mod casting;
mod charges;
mod forage;
mod gear;
mod itself;
mod limits;
mod meeting;
mod mime;
mod monsters;
mod own;
mod points;
mod statuses;
mod timing;

use super::*;
use crate::{
    actor::overlaps,
    assets::{ITEMS, Level, MapData},
    battle::{Fighter, MAX_ENEMIES, kind_of},
    fights::{BACK, SCATTER_AWAY, SPREAD, SPRITE},
    fixtures::{BARE, monster},
    flute::OnMap,
    items::{Effect, Slot, Stat},
    npc::NpcDef,
    tests::{item_index, tap},
};

/// What's playing, or about to, plays till it's over, nothing pressed;
/// `each` tick looked at.
fn blow_over(game: &mut Game, mut each: impl FnMut(&Game)) {
    let mut last = 0;
    for _ in 0..400 {
        match game.battle.as_ref().and_then(|battle| battle.playing()) {
            Some((ticks, _)) if ticks >= last => last = ticks,
            None if last == 0 => {}
            _ => return,
        }
        game.update(Buttons::default());
        each(game);
    }
    panic!("nothing played, or never over");
}

static OPEN: [u8; 64] = [0; 64];
static LEVELS: [Level; 1] = [Level {
    layers: &[],
    collision: &OPEN,
    ground: 0,
    shade: &[],
}];

/// An open 8×8 room with a monster (`MONSTERS[n]`) at tile (3, 2).
pub(crate) fn arena(monster: u16) -> &'static MapData {
    arena_under(monster, &[])
}

/// The same with up to four monsters, the first where that one is, the
/// others beside it: near enough to join the fight.
pub(crate) fn arena_of(monsters: &[u16]) -> &'static MapData {
    let first = arena(monsters[0]);
    let spots = [(56, 46), (72, 46), (56, 62), (72, 62)];
    let npcs: std::vec::Vec<NpcDef> = (monsters.iter().zip(spots))
        .map(|(&m, (x, y))| NpcDef {
            monster: Some(m),
            feet: Point::new(x, y),
            ..first.npcs[0]
        })
        .collect();
    Box::leak(Box::new(MapData {
        npcs: npcs.leak(),
        ..*first
    }))
}

/// The same, with `above` layers.
fn arena_under(monster: u16, above: &'static [&'static [u16]]) -> &'static MapData {
    arena_with(monster, above, (0, false))
}

/// The same, the monster with a reach (in tiles), maybe lying in
/// ambush; facing left.
fn arena_with(
    monster: u16,
    above: &'static [&'static [u16]],
    (reach, ambush): (u8, bool),
) -> &'static MapData {
    let npcs: &'static [NpcDef] = Box::leak(Box::new([NpcDef {
        name: "foe",
        sprite: Sprite::Character(NINJA),
        monster: Some(monster),
        feet: Point::new(56, 46),
        dir: Dir::Left,
        reach,
        ambush,
        a: "TALK",
        ..NpcDef::PROBE
    }]));
    Box::leak(Box::new(MapData {
        width: 8,
        height: 8,
        levels: &LEVELS,
        above,
        npcs,
        ..BARE
    }))
}

pub(crate) const A: Buttons = Buttons {
    a: true,
    up: false,
    down: false,
    left: false,
    right: false,
    center: false,
    b: false,
    x: false,
    y: false,
    repeat: false,
};

/// A game standing right next to the monster, the battle started.
pub(crate) fn fight(monster: u16) -> Game {
    let mut game = Game::with_map(Map::new(arena(monster)), Point::new(46, 46));
    game.update(Buttons::default());
    assert!(
        game.battle.is_some(),
        "touching a monster didn't start a battle"
    );
    gather(&mut game);
    game
}

/// Lets the monsters walk into view.
fn gather(game: &mut Game) {
    for _ in 0..=battle::GATHER_TICKS {
        game.update(Buttons::default());
    }
}

/// A monster whose turn is only `ops`.
pub(crate) fn doing(ops: Vec<crate::npc::Op>) -> &'static crate::battle::MonsterDef {
    Box::leak(Box::new(crate::battle::MonsterDef {
        ops: ops.leak(),
        turn: Some(0),
        dead: None,
        mp: 999,
        ..*kind_of(monster("Slime"))
    }))
}

/// A monster that only turns into a Bat, once anything of `element` hits it.
pub(crate) fn minding(element: crate::items::Spell) -> crate::battle::MonsterDef {
    let becomes = crate::npc::Op::Become {
        monster: monster("Bat"),
        full: true,
    };
    let mut elements = [None; 4];
    elements[element as usize] = Some(0);
    crate::battle::MonsterDef {
        elements,
        turn: None,
        attacked: None,
        hit: None,
        ..*doing(vec![becomes, crate::npc::Op::End])
    }
}

/// Right next to a monster that's awake and standing still, not yet
/// fought: no sneaking up on it.
fn awake(monster: u16) -> Game {
    let base = arena(monster);
    let npcs = Box::leak(Box::new([NpcDef {
        ops: &[crate::npc::Op::Wait(60), crate::npc::Op::Jump(0)],
        start: Some(0),
        ..base.npcs[0]
    }]));
    let map = Box::leak(Box::new(MapData { npcs, ..*base }));
    Game::with_map(Map::new(map), Point::new(46, 46))
}

/// A monster right by the party waits for a scene that keeps them there to
/// be over: a battle would cut it short.
#[test]
fn no_monster_breaks_into_a_scene() {
    use crate::npc::Op;
    let base = arena(monster("Slime"));
    let scene = NpcDef {
        monster: None,
        feet: Point::new(24, 30),
        ops: &[Op::Lock(false), Op::Wait(60), Op::Set(0), Op::End],
        start: None,
        events: &[("scene", 0)],
        ..base.npcs[0]
    };
    let foe = NpcDef { ..base.npcs[0] };
    let npcs = Box::leak(Box::new([foe, scene]));
    let map = Box::leak(Box::new(MapData { npcs, ..*base }));
    let mut game = Game::with_map(Map::new(map), Point::new(46, 46));
    game.npcs[1].trigger("scene");
    let mut ticks = 0;
    while game.battle.is_none() && ticks < 300 {
        assert!(!game.flags[0] || ticks >= 60);
        game.update(Buttons::default());
        ticks += 1;
    }
    assert!(game.battle.is_some() && game.flags[0], "{ticks}");
}

/// The Cyclops and its two Flams, placed as in its hall: the Cyclops
/// seeing two tiles ahead, down the room, the player some way below.
fn cyclops_hall() -> Game {
    let base = arena(monster("Cyclops"));
    // All gone once it's beaten, as there.
    let beaten = Some(0);
    let foe = |name: &str, (x, y): (i32, i32), reach: u8| NpcDef {
        monster: Some(monster(name)),
        feet: Point::new(x, y),
        reach,
        dir: Dir::Down,
        defeated: beaten,
        ..base.npcs[0]
    };
    // The Flams staying put beside it, where they'd come to in the
    // fight there.
    let still = |npc: NpcDef| NpcDef {
        ops: &[crate::npc::Op::Wait(60), crate::npc::Op::Jump(0)],
        start: Some(0),
        ..npc
    };
    let npcs = vec![
        foe("Cyclops", (184, 126), 2),
        still(foe("Flam", (184, 146), 0)),
        still(foe("Flam", (204, 146), 0)),
    ];
    // Room enough around them for the fight, the hall's size.
    let (width, height) = (23, 21);
    let open = vec![0; width * height].leak();
    let map = Box::leak(Box::new(MapData {
        npcs: npcs.leak(),
        width: width as u32,
        height: height as u32,
        levels: Box::leak(Box::new([Level {
            layers: &[],
            collision: open,
            ground: 0,
            shade: &[],
        }])),
        ..*base
    }));
    Game::with_map(Map::new(map), Point::new(184, 186))
}

/// Presses `inputs` in turn, a tick apart.
pub(crate) fn press_all(game: &mut Game, inputs: &[Buttons]) {
    for &input in inputs {
        game.update(input);
        game.update(Buttons::default());
    }
}

pub(crate) const DOWN: Buttons = Buttons {
    down: true,
    ..PRESS_NONE
};
pub(crate) const B: Buttons = Buttons {
    b: true,
    ..PRESS_NONE
};

/// A big enough blow that fells a monster is an overkill, as in Final
/// Fantasy X: its AP count more, and its drop has two goes, so as if
/// the rarer of two were left; a card it leaves comes a level up.
#[test]
fn overkills() {
    let mut game = fight(monster("Slime"));
    let hero = &mut game.party[0];
    hero.gear[Slot::Weapon as usize] = Some(item_index("bo-staff") as u16);
    let scroll = item_index("fury-scroll");
    let mut bag = [0; assets::ITEM_COUNT];
    bag[scroll] = 1;
    hero.socket(&mut bag, 0, Some(scroll));
    hero.attack = 999;
    let mut said = std::string::String::new();
    for _ in 0..2000 {
        let Some(battle) = &game.battle else {
            break;
        };
        said += &battle.result().unwrap_or_default();
        game.update(A);
        game.update(Buttons::default());
    }
    let ap = u32::from(kind_of(monster("Slime")).ap) * battle::OVERKILL_BONUS / 100;
    assert!(said.contains(&format!("{ap} AP")), "{said}");
    // Most of the time something, rather than two times in three.
    let mut game = fight(monster("Slime"));
    let battle = game.battle.as_mut().unwrap();
    battle.set_overkilled(0);
    let items: u32 = (0..1000).map(|_| battle.leaves(0).0).sum();
    assert!((850..950).contains(&items), "{items} drops");
    // A card it leaves comes a level up.
    battle.cards = true;
    while battle.leaves(0).1 == 0 {}
    let (mut bag, mut cards) = ([0; assets::ITEM_COUNT], cards::Collection::default());
    battle.take_drops(&mut bag, &mut cards);
    assert_eq!(
        cards
            .all
            .iter()
            .map(|c| c.level())
            .collect::<std::vec::Vec<_>>(),
        [1]
    );
}

#[test]
fn critical_hits_flash_and_hit_twice_as_hard() {
    let attack = Stats::new(0).get(Stat::Attack);
    let defense = kind_of(monster("Slime")).defense;
    let most = attack + attack / 2 - defense / 2;
    let least_critical = 2 * (attack - defense / 2);
    assert!(least_critical > most, "can't tell them apart");
    fn battle(game: &Game) -> &Battle {
        game.battle.as_ref().expect("in battle")
    }
    let (mut critical, mut normal) = (0, 0);
    // A slime that doesn't split when struck.
    let plain = Box::leak(Box::new(crate::battle::MonsterDef {
        hit: None,
        ..*kind_of(monster("Slime"))
    }));
    for seed in 1..100 {
        let mut game = fight(monster("Slime"));
        game.battle.as_mut().unwrap().reseed(seed);
        game.battle.as_mut().unwrap().set_def(0, plain);
        for _ in 0..200 {
            if battle(&game).commanding() {
                break;
            }
            game.update(Buttons::default());
        }
        let hp = battle(&game).enemy_hp(0);
        // Attack, then the target.
        game.update(A);
        game.update(Buttons::default());
        game.update(A);
        let mut flashed = false;
        blow_over(&mut game, |game| flashed |= battle(game).flashing());
        let dealt = hp - battle(&game).enemy_hp(0);
        if flashed {
            critical += 1;
            assert!(dealt >= least_critical.min(hp), "critical {dealt}");
        } else {
            normal += 1;
            assert!(dealt <= most, "normal {dealt}");
        }
    }
    assert!(critical > 0 && normal > critical, "{critical} of 99");
}

#[test]
fn attacking_wins_and_the_monster_is_gone() {
    let mut game = fight(monster("Slime"));
    let audio = game.take_audio();
    assert!(audio.contains(&AudioEvent::Sfx(Sfx::Encounter)));
    assert!(audio.contains(&AudioEvent::Music(assets::BATTLE_MUSIC)));
    // Attack whenever it's our turn, read on through the results.
    for _ in 0..2000 {
        if game.battle.is_none() {
            break;
        }
        game.update(A);
        game.update(Buttons::default());
    }
    assert!(game.battle.is_none(), "battle didn't end");
    assert!(game.npcs[0].hidden, "beaten monster still there");
    assert_eq!(game.gold, u32::from(kind_of(monster("Slime")).gold));
    // Doesn't start again: the monster is gone.
    game.update(Buttons::default());
    assert!(game.battle.is_none());
}

/// Hiro steps in, the hit lands, he steps back.
#[test]
fn a_strike_lands_when_it_connects() {
    let mut game = fight(monster("Slime"));
    let hp = game.battle.as_ref().unwrap().enemy_hp(0);
    game.update(A); // Attack
    game.update(Buttons::default());
    game.update(A); // that monster
    let lands = |game: &Game| {
        let playing = game.battle.as_ref().and_then(|battle| battle.playing());
        playing.is_some_and(|(ticks, lands)| lands == Some(ticks + 1))
    };
    while !lands(&game) {
        game.update(Buttons::default());
    }
    let battle = game.battle.as_ref().unwrap();
    assert_eq!(battle.enemy_hp(0), hp, "hit before connecting");
    let look = battle.look(Fighter::Party(0), &game.party);
    assert!(look.offset.x > 0, "not stepping in: {look:?}");
    assert_eq!(look.pose, Pose::Attack);
    game.update(Buttons::default());
    assert!(
        game.battle.as_ref().unwrap().enemy_hp(0) < hp,
        "didn't land"
    );
    blow_over(&mut game, |_| {});
    let look = game
        .battle
        .as_ref()
        .unwrap()
        .look(Fighter::Party(0), &game.party);
    assert_eq!(look.offset, Point::zero(), "not back");
}

/// The beaten monster blinks before it's gone; a fallen member lies down.
#[test]
fn the_beaten_vanish_and_the_fallen_lie_down() {
    let mut game = fight(monster("Slime"));
    let _ = game.party.push(Stats::new(1));
    game.party[1].hp = 0;
    let look = game
        .battle
        .as_ref()
        .unwrap()
        .look(Fighter::Party(1), &game.party);
    assert_eq!(look.pose, Pose::Down);
    game.party[0].attack = 999;
    game.update(A);
    game.update(Buttons::default());
    game.update(A);
    blow_over(&mut game, |_| {});
    assert!(!game.npcs[0].hidden, "gone without blinking");
    for _ in 0..battle::BLINK {
        game.update(Buttons::default());
    }
    assert!(game.npcs[0].hidden, "still there");
    // The fallen get up after the win, the rest cheer a moment.
    for _ in 0..200 {
        if game.battle.as_ref().is_some_and(|b| b.result().is_some()) {
            break;
        }
        game.update(Buttons::default());
    }
    let battle = game.battle.as_ref().expect("ended without a cheer");
    assert_eq!(
        battle.look(Fighter::Party(0), &game.party).pose,
        Pose::Cheer
    );
    assert_eq!(game.party[1].hp, 1);
}

/// Ranks, as in Final Fantasy X: defending brings the next turn sooner
/// than attacking; the turn column shows it while choosing, and it
/// holds once chosen.
#[test]
fn ranks_set_the_next_turn() {
    let mut game = fight(monster("Slime"));
    for _ in 0..200 {
        if game.battle.as_ref().unwrap().commanding() {
            break;
        }
        game.update(Buttons::default());
    }
    let next = |game: &Game| {
        let order = game.battle.as_ref().unwrap().turn_order(&game.party);
        let mut hiro = order
            .iter()
            .skip(1)
            .filter(|&&(f, _)| f == Fighter::Party(0));
        hiro.next().map(|&(_, at)| at).unwrap()
    };
    let press = |game: &mut Game, button: Buttons| {
        game.update(button);
        game.update(Buttons::default());
    };
    let attack = next(&game);
    press(&mut game, B);
    let defend = next(&game);
    assert!(defend < attack, "defending {defend}, attacking {attack}");
    // Two thirds, give or take what's lost rounding.
    assert!((defend * 3).abs_diff(attack * 2) < 3, "not two thirds");
    // Asked first: B goes back.
    press(&mut game, B);
    assert!(
        game.battle.as_ref().unwrap().commanding(),
        "B didn't go back"
    );
    press(&mut game, B);
    assert!(!game.battle.as_ref().unwrap().commanding());
    press(&mut game, A);
    assert_eq!(game.battle.as_ref().unwrap().message(), "", "said");
    assert_eq!(next(&game), defend, "not as shown");
}

#[test]
fn faster_fighters_get_more_turns() {
    let mut game = Game::with_map(Map::new(arena(monster("Slime"))), Point::new(46, 46));
    let _ = game.party.push(Stats::new(1));
    game.update(Buttons::default());
    gather(&mut game);
    let order = game.battle.as_ref().unwrap().turn_order(&game.party);
    let count = |f: Fighter| order.iter().filter(|&&(o, _)| o == f).count();
    let (rin, hiro, slime) = (
        count(Fighter::Party(1)),
        count(Fighter::Party(0)),
        count(Fighter::Enemy(0)),
    );
    assert!(
        rin >= hiro && hiro > slime,
        "Rin {rin}, Hiro {hiro}, slime {slime}"
    );
    // Each with how long from now it comes, in order.
    assert_eq!(order[0].1, 0);
    assert!(order.windows(2).all(|pair| pair[0].1 <= pair[1].1));
}

/// Losing brings up the load screen; New Game starts over.
#[test]
fn losing_brings_up_the_load_screen() {
    let mut game = fight(3);
    game.party[0].hp = 1;
    for _ in 0..2000 {
        if game.battle.is_none() {
            break;
        }
        game.update(A);
        game.update(Buttons::default());
    }
    assert!(game.battle.is_none(), "battle didn't end");
    assert!(game.slots.is_some(), "no load screen");
    game.update(Buttons::default());
    game.update(A); // New Game
    assert!(game.slots.is_none());
    crate::tests::through_the_start(&mut game);
    assert_eq!(game.player.feet(), Game::new().player.feet());
    assert_eq!(game.party[0].hp, Stats::new(0).hp);
}

/// Plays turns with `inputs` on the party's, until `done`.
pub(crate) fn fight_until(game: &mut Game, inputs: &[Buttons], done: impl Fn(&Game) -> bool) {
    for _ in 0..5000 {
        if done(game) {
            return;
        }
        if game.battle.as_ref().unwrap().commanding() {
            for &input in inputs {
                game.update(input);
                game.update(Buttons::default());
            }
        }
        game.update(Buttons::default());
    }
    panic!("never done");
}

/// In a battle in the arena with a `foe`, the party hard to hurt,
/// holding `scroll`, the monster sturdy enough to take it.
fn scroll_fight(foe: &str, scroll: &str) -> (Game, usize) {
    let mut game = Game::with_map(Map::new(arena(monster(foe))), Point::new(16, 46));
    let scroll = assets::ITEM_IDS.iter().position(|&i| i == scroll).unwrap();
    game.inventory[scroll] = 1;
    game.party[0].defense = 999;
    let right = Buttons {
        right: true,
        ..Buttons::default()
    };
    while game.battle.is_none() {
        game.update(right);
    }
    let battle = game.battle.as_mut().unwrap();
    battle.set_enemy_hp(0, 200);
    battle.set_sure_statuses(true);
    (game, scroll)
}

/// The skills, and the bag.
pub(crate) const Y: Buttons = Buttons {
    y: true,
    ..PRESS_NONE
};
pub(crate) const X: Buttons = Buttons {
    x: true,
    ..PRESS_NONE
};
pub(crate) const PRESS_NONE: Buttons = Buttons {
    up: false,
    down: false,
    left: false,
    right: false,
    center: false,
    a: false,
    b: false,
    x: false,
    y: false,
    repeat: false,
};
/// Defend, then sure of it.
const DEFEND: [Buttons; 2] = [B, A];

pub(crate) fn skill_index(id: &str) -> usize {
    assets::SKILL_IDS.iter().position(|&s| s == id).unwrap()
}

/// A monster's op using skill `id`.
fn uses(id: &str) -> crate::npc::Op {
    crate::npc::Op::Skill(skill_index(id) as u16)
}

/// What skill `id` does just learnt: damage, HP or MP.
fn strength(id: &str) -> u16 {
    use defs::Kind;
    match assets::SKILLS[skill_index(id)].kind {
        Kind::Spell(_, n) | Kind::Heal(n) | Kind::Sap(n) => n,
        kind => panic!("{kind:?}"),
    }
}

/// Won, the party cheers a moment and walks off; what it brought comes
/// in notes at the top, learning in one that lingers, the scroll
/// crumbling said with it.
#[test]
fn winning_ends_in_notes() {
    let mut game = fight(monster("Slime"));
    let (fury, scroll) = (skill_index("fury"), item_index("fury-scroll"));
    let hero = &mut game.party[0];
    hero.gear[Slot::Weapon as usize] = Some(item_index("bo-staff") as u16);
    let mut bag = [0; assets::ITEM_COUNT];
    bag[scroll] = 1;
    hero.socket(&mut bag, 0, Some(scroll));
    hero.scrolls[0].as_mut().unwrap().ap = (hero.needed(fury) - 1) as u16;
    hero.attack = 999;
    game.battle.as_mut().unwrap().set_steady(true);
    fight_until(&mut game, &[A, A], |game| {
        game.battle.as_ref().is_none_or(|b| b.result().is_some())
    });
    // Nothing pressed: the cheer's over in a moment.
    for _ in 0..TICKS_PER_SECOND + 2 {
        game.update(Buttons::default());
    }
    assert!(game.battle.is_none(), "still in the battle");
    // Holding a way cuts it short, walking off right away.
    let mut walked = fight(monster("Slime"));
    walked.party[0].attack = 999;
    walked.battle.as_mut().unwrap().set_steady(true);
    fight_until(&mut walked, &[A, A], |game| {
        game.battle.as_ref().is_none_or(|b| b.result().is_some())
    });
    let up = Buttons {
        up: true,
        ..PRESS_NONE
    };
    walked.update(up);
    assert!(walked.battle.is_none(), "cheering on");
    let at = walked.player.pos;
    walked.update(up);
    assert_ne!(walked.player.pos, at, "not walking off");
    let lines: Vec<(&str, bool)> = (game.notes.iter())
        .map(|n| match n {
            Note::Line(text, long, _) => (text.as_str(), *long),
            Note::Got(..) => ("a note of its own", false),
        })
        .collect();
    assert_eq!(lines.len(), 2, "{lines:?}");
    assert!(lines[0].0.starts_with("Got ") && !lines[0].1);
    let skills::Kind::Gain(_, gain) = assets::SKILLS[fury].kind else {
        panic!("not a gain");
    };
    let learnt = format!(
        "{} learnt {}! ATK +{gain} The scroll crumbles away.",
        game.party[0].name,
        assets::SKILLS[fury].name
    );
    assert_eq!(lines[1], (learnt.as_str(), true));
    // The spoils go first, the learning lingers.
    let width = game.view().width;
    for _ in 0..game.notes.front().unwrap().ticks(width) {
        game.update(Buttons::default());
    }
    assert!(matches!(game.notes.front(), Some(Note::Line(_, true, _))));
    assert!(game.notes.front().unwrap().ticks(width) >= LONG_NOTE_TICKS);
}

/// Casts the scroll at the monster, then waits for it to land.
fn cast(game: &mut Game, scroll: usize) {
    fight_until(game, &[X, A, A], |game| game.inventory[scroll] == 0);
    fight_until(game, &DEFEND, |game| {
        game.battle.as_ref().unwrap().casting().is_none()
    });
    for _ in 0..30 {
        game.update(Buttons::default());
    }
}

/// A strike lands as often as the striker's luck in a hundred of the
/// target's, within MIN_HIT and MAX_HIT.
#[test]
fn luck_decides_what_lands() {
    let (mut game, _) = scroll_fight("Snake", "rock-scroll");
    let battle = game.battle.as_mut().unwrap();
    battle.set_steady(false);
    let (you, it) = (battle::Fighter::Party(0), battle::Fighter::Enemy(0));
    let lands = |battle: &mut battle::Battle, who, target| {
        (0..1000)
            .filter(|_| battle.lands(who, target, &game.party))
            .count()
    };
    let near = |n: usize, chance: u32| n.abs_diff(chance as usize * 10) < 50;
    // As lucky: as likely as can be.
    assert!(near(lands(battle, you, it), battle::MAX_HIT));
    let lucky = Box::leak(Box::new(crate::battle::MonsterDef {
        luck: 40,
        ..*kind_of(monster("Slime"))
    }));
    battle.set_def(0, lucky);
    // Four times luckier: hard to hit, and it hardly misses.
    assert!(near(lands(battle, you, it), battle::MIN_HIT));
    assert!(near(lands(battle, it, you), battle::MAX_HIT));
}

/// Monsters' HP at the start and spells' damage vary by SPREAD in a
/// hundred, either way.
#[test]
fn hp_and_damage_vary_a_little() {
    let (mut game, _) = scroll_fight("Snake", "rock-scroll");
    let battle = game.battle.as_mut().unwrap();
    battle.set_steady(false);
    let spread: Vec<u16> = (0..1000).map(|_| battle.spread(100)).collect();
    let (low, high) = (100 - battle::SPREAD as u16, 100 + battle::SPREAD as u16);
    assert!(spread.iter().all(|n| (low..=high).contains(n)));
    assert!(spread.contains(&low) && spread.contains(&high));
    assert_eq!(battle.spread(1), 1, "at least 1");
}

/// Defending, twice the defense until the next turn: a slime's bites
/// go from a few HP to one each.
#[test]
fn defending_halves_the_bites() {
    let mut game = Game::with_map(Map::new(arena(monster("Slime"))), Point::new(16, 46));
    let hero = &mut game.party[0];
    // A slime bites for 8 to 12, less half the defense: 2 to 6 HP, 1
    // when defending.
    (hero.max_hp, hero.hp, hero.defense) = (999, 999, 12);
    let right = Buttons {
        right: true,
        ..Buttons::default()
    };
    while game.battle.is_none() {
        game.update(right);
    }
    fight_until(&mut game, &DEFEND, |game| game.party[0].hp <= 996);
    assert_eq!(game.party[0].hp, 996, "bitten hard while defending");
}

/// A moment, for the HP healing gives to land.
fn lands(game: &mut Game) {
    for _ in 0..4 {
        game.update(Buttons::default());
    }
}

/// Each button does its thing on a party member's turn: A picks whom to
/// attack, B asks about defending, X opens the bag, and Y the skills, if
/// they've any; and B goes back.
#[test]
fn a_button_for_each_command() {
    let mut game = fight(monster("Slime"));
    game.party[0].learnt.fill(0);
    game.party[0].scrolls.fill(None);
    let battle = |game: &Game| game.battle.as_ref().unwrap().commanding();
    fight_until(&mut game, &[], battle);
    press_all(&mut game, &[Y]);
    assert!(battle(&game), "no skills, but a list");
    game.party[0].learnt[skill_index("fire")] = 1;
    press_all(&mut game, &[Y]);
    assert!(game.battle.as_ref().unwrap().choosing_skill());
    press_all(&mut game, &[B, X]);
    assert!(!battle(&game), "no bag");
    for button in [A, B] {
        press_all(&mut game, &[B]);
        assert!(battle(&game), "B didn't go back");
        press_all(&mut game, &[button]);
        assert!(!battle(&game));
    }
}

/// Y on a skill in the list opens all about it, as in the menu: meanwhile the
/// cursor stays, and B or Y close only that. With the Runes, what it's written
/// in is there too.
#[test]
fn all_about_a_skill() {
    let mut game = fight(monster("Slime"));
    game.party[0].learnt.fill(0);
    game.party[0].scrolls.fill(None);
    for id in ["fire", "ice"] {
        game.party[0].learnt[skill_index(id)] = 1;
    }
    let battle = |game: &Game| game.battle.as_ref().unwrap().commanding();
    fight_until(&mut game, &[], battle);
    let now = |game: &mut Game| {
        let battle = game.battle.as_ref().unwrap();
        let at = (battle.choosing_skill(), battle.reading_up());
        (at, crate::shots::drawn(game).0)
    };
    press_all(&mut game, &[Y]);
    let (list, plain) = now(&mut game);
    assert_eq!(list, (true, false));
    press_all(&mut game, &[Y, DOWN]);
    let (open, without) = now(&mut game);
    assert_eq!(open, (true, true));
    assert!(without != plain, "nothing to see");
    game.battle.as_mut().unwrap().has_runes = true;
    assert!(now(&mut game).1 != without, "no runes");
    press_all(&mut game, &[B]);
    assert_eq!(now(&mut game).0, (true, false));
    press_all(&mut game, &[Y, Y]);
    assert_eq!(now(&mut game).0, (true, false));
    press_all(&mut game, &[B]);
    assert!(battle(&game));
}

/// Aiming at a foe, about to defend, or giving someone food, only the cursor
/// says at whom: no window hides the ground. What a golden dish raises is in
/// one.
#[test]
fn aiming_hides_nothing() {
    let mut game = fight(monster("Slime"));
    let first = |is: fn(&Effect) -> bool| {
        let mut plain = (ITEMS.iter()).map(|item| is(&item.effect) && item.boost.is_none());
        plain.position(|is| is).unwrap()
    };
    let food = first(|effect| matches!(effect, Effect::Heal(_)));
    let dish = first(|effect| matches!(effect, Effect::Grow(..)));
    game.inventory = [0; ITEMS.len()];
    game.party[0].hp = 1;
    fight_until(&mut game, &[], |game| {
        game.battle.as_ref().unwrap().commanding()
    });
    // The bottom left corner, where windows start.
    let corner = |game: &mut Game| -> std::vec::Vec<_> {
        let screen = crate::shots::drawn(game);
        let rows = screen.0.chunks(240).skip(200);
        rows.flat_map(|row| row[..80].to_vec()).collect()
    };
    let ground = corner(&mut game);
    for button in [A, B] {
        press_all(&mut game, &[button]);
        assert!(corner(&mut game) == ground);
        press_all(&mut game, &[B]);
    }
    for (item, hides) in [(food, false), (dish, true)] {
        game.inventory = [0; ITEMS.len()];
        game.inventory[item] = 1;
        press_all(&mut game, &[X, A]);
        assert_eq!(corner(&mut game) != ground, hides, "{}", ITEMS[item].name);
        press_all(&mut game, &[B, B]);
    }
}

/// What a healing spell would give is on the bar while it's chosen, and
/// till it lands; then the bar fills up to it.
#[test]
fn a_bar_shows_what_is_coming() {
    let mut game = fight(monster("Slime"));
    game.battle.as_mut().unwrap().set_enemy_hp(0, 999);
    let hero = &mut game.party[0];
    hero.learnt.fill(0);
    hero.scrolls.fill(None);
    hero.learnt[skill_index("heal")] = 1;
    (hero.max_hp, hero.hp, hero.max_mp, hero.mp) = (200, 50, 50, 50);
    fight_until(&mut game, &[], |game| {
        game.battle.as_ref().unwrap().commanding()
    });
    let gauge = |game: &Game| game.battle.as_ref().unwrap().gauge(0);
    let had = game.party[0].hp;
    lands(&mut game);
    assert_eq!(gauge(&game).2, None);
    press_all(&mut game, &[Y, A]);
    let (_, _, coming) = gauge(&game);
    let after = coming.expect("what Care gives");
    assert!(after > had);
    // Not for it, back in the list; chosen again and cast.
    press_all(&mut game, &[B]);
    assert!(matches!(gauge(&game), (hp, _, None) if hp == had));
    press_all(&mut game, &[A, A]);
    for _ in 0..200 {
        if game.party[0].hp > had {
            break;
        }
        assert_eq!(gauge(&game).2, Some(after), "till it lands");
        game.update(Buttons::default());
    }
    assert_eq!(game.party[0].hp, after);
    let filled = gauge(&game).0;
    assert!(filled < after, "bit by bit");
    lands(&mut game);
    assert!(gauge(&game).0 > filled);
    // A blow shows at once.
    game.party[0].hp = 10;
    game.update(Buttons::default());
    assert_eq!(gauge(&game).0, 10);
}

/// MP has a bar only while something gives it, till that's full.
#[test]
fn mp_has_a_bar_when_it_is_given() {
    let mut game = fight(monster("Slime"));
    let water = (ITEMS.iter()).position(|item| matches!(item.effect, Effect::Mp(_)));
    game.inventory = [0; ITEMS.len()];
    game.inventory[water.unwrap()] = 1;
    (game.party[0].max_mp, game.party[0].mp) = (12, 0);
    fight_until(&mut game, &[], |game| {
        game.battle.as_ref().unwrap().commanding()
    });
    lands(&mut game);
    let gauge = |game: &Game| game.battle.as_ref().unwrap().gauge(0);
    assert_eq!(gauge(&game).2, None);
    press_all(&mut game, &[X, A]);
    let after = gauge(&game).2.expect("what it gives");
    press_all(&mut game, &[A]);
    assert_eq!(game.party[0].mp, after);
    let mut last = 0;
    while let (_, mp, Some(_)) = gauge(&game) {
        assert!(mp >= last && mp <= after);
        last = mp;
        game.update(Buttons::default());
    }
    assert_eq!(last, after, "gone once it's full");
}

/// Beaten, a monster stays so for who's soon back: on this map entered
/// again and the last few left; not after more, or a night's sleep.
#[test]
fn the_beaten_stay_so_for_who_is_soon_back() {
    use crate::{days::LEFT, fixtures::door};
    let monsters: &'static MapData = arena(monster("Slime"));
    let others: Vec<&'static MapData> = (0..=LEFT)
        .map(|_| &*Box::leak(Box::new(crate::fixtures::drawn(&[&["....", "...."]]))))
        .collect();
    // Whether it's still beaten, back by way of so many other maps.
    let beaten = |by: usize, slept: bool| {
        let mut game = Game::with_map(Map::new(monsters), Point::new(46, 46));
        (game.npcs[0].hidden, game.npcs[0].beaten) = (true, true);
        for other in &others[..by] {
            game.arrive(Map::new(other), &door(0, 0));
        }
        if slept {
            game.left.clear();
        }
        game.arrive(Map::new(monsters), &door(0, 0));
        game.npcs[0].beaten
    };
    assert!((0..=LEFT).all(|by| beaten(by, false)));
    assert!(!beaten(LEFT + 1, false));
    assert!(!beaten(1, true));
}

/// On a map just come to, even right by a monster, there's no battle till
/// the first step: time for the menu.
#[test]
fn no_battle_before_the_first_step() {
    let mut game = Game::with_map(Map::new(&crate::fixtures::BARE), Point::new(8, 14));
    let by_it = Warp {
        to: Point::new(46, 46),
        ..crate::fixtures::door(0, 0)
    };
    game.arrive(Map::new(arena(monster("Slime"))), &by_it);
    for _ in 0..120 {
        game.update(Buttons::default());
    }
    assert!(game.battle.is_none(), "stood still");
    for _ in 0..2 {
        game.update(Buttons {
            left: true,
            ..Buttons::default()
        });
    }
    assert!(game.battle.is_some());
}

/// The last monster on the map beaten, whoever waits for it hears: not
/// while another's left, be it in ambush; one that's away doesn't count.
#[test]
fn the_last_one_beaten_is_told() {
    let heard = |other: NpcDef, away: bool| {
        let waits = NpcDef {
            events: &[(defs::CLEARED, 0)],
            ops: &[npc::Op::Set(0), npc::Op::End],
            ..NpcDef::PROBE
        };
        let first = arena(monster("Slime"));
        let npcs = Box::leak(Box::new([NpcDef { ..first.npcs[0] }, other, waits]));
        let map = Box::leak(Box::new(MapData { npcs, ..*first }));
        let mut game = Game::with_map(Map::new(map), Point::new(46, 46));
        game.npcs[1].hidden = away;
        for hero in game.party.iter_mut() {
            hero.attack = 999;
        }
        game.update(Buttons::default());
        gather(&mut game);
        fight_until(&mut game, &[A, A], |game| game.battle.is_none());
        for _ in 0..10 {
            game.update(Buttons::default());
        }
        game.flags[0]
    };
    let far = NpcDef {
        feet: Point::new(120, 120),
        ..arena(monster("Slime")).npcs[0]
    };
    let hides = NpcDef {
        ambush: true,
        ..far
    };
    assert!(!heard(hides, false), "one's in ambush");
    assert!(!heard(NpcDef { ..far }, false), "one's left");
    assert!(heard(far, true));
}
