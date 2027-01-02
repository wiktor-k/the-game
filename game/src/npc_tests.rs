//! Tests of NPCs, scripts, fishing and the flute, on small maps.

use super::*;
use crate::{
    actor::{SUBPX, overlaps},
    assets::{Level, MapData},
    days::SLEEP_TICKS,
    fixtures::BARE,
    items::Slot,
    npc::{NpcDef, Op},
    pastimes::SONG_REACH,
};
use defs::{Amounts, Calc, Num};

static OPEN: [u8; 64] = [0; 64];

pub(crate) static NPC_MAP: MapData = MapData {
    width: 8,
    height: 8,
    levels: &[Level {
        layers: &[],
        collision: &OPEN,
        ground: 0,
        shade: &[],
    }],
    npcs: &[
        NpcDef {
            name: "talker",
            sprite: Sprite::Character(NINJA),
            feet: Point::new(40, 30),
            dir: Dir::Left,
            ops: &[Op::FacePlayer, Op::Say("Hello there, traveller!"), Op::End],
            talk: Some(0),
            a: "TALK",
            ..NpcDef::PROBE
        },
        NpcDef {
            name: "walker",
            sprite: Sprite::Character(NINJA),
            feet: Point::new(8, 14),
            ops: &[Op::Walk(Dir::Down, 4), Op::End],
            start: Some(0),
            a: "TALK",
            ..NpcDef::PROBE
        },
    ],
    // Right below the talker, facing up.
    ..BARE
};

const NONE: Buttons = Buttons {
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
const A: Buttons = Buttons { a: true, ..NONE };

fn game() -> Game {
    let mut game = Game::with_map(Map::new(&NPC_MAP), Point::new(40, 38));
    game.player.dir = Dir::Up;
    game
}

/// The test map with the talker doing `ops` instead, the player below
/// facing them.
pub(crate) fn talking(ops: &'static [Op]) -> Game {
    alone_with(NpcDef {
        ops,
        ..NPC_MAP.npcs[0]
    })
}

/// The test map with only someone running `ops` from the start on it;
/// `restart` them once the test's set.
pub(crate) fn starting(ops: &'static [Op]) -> Game {
    alone_with(NpcDef {
        ops,
        start: Some(0),
        talk: None,
        ..NPC_MAP.npcs[0]
    })
}

/// An open map `size` tiles square with only `npc` on it, the player
/// at `feet`.
fn roomy(size: u32, npc: NpcDef, feet: Point) -> Game {
    let cells = (size * size) as usize;
    let map: &'static MapData = Box::leak(Box::new(MapData {
        width: size,
        height: size,
        levels: Box::leak(Box::new([Level {
            layers: &[],
            collision: vec![0; cells].leak(),
            ground: 0,
            shade: &[],
        }])),
        npcs: Box::leak(Box::new([npc])),
        ..NPC_MAP
    }));
    Game::with_map(Map::new(map), feet)
}

/// Someone wandering, `(wander 4)` and waits, in the middle of a
/// roomy map, the player in a corner.
fn wanderer() -> Game {
    static OPS: [Op; 5] = [
        Op::Wander(4),
        Op::Wait(15),
        Op::Wander(4),
        Op::Wait(40),
        Op::Jump(0),
    ];
    let npc = NpcDef {
        ops: &OPS,
        start: Some(0),
        talk: None,
        feet: Point::new(128, 128),
        ..NPC_MAP.npcs[0]
    };
    roomy(16, npc, Point::new(8, 14))
}

/// A wanderer never goes more than its tiles from where it started,
/// but it does get about.
#[test]
fn wanderers_stay_near_home() {
    let mut game = wanderer();
    let home = game.npcs[0].actor.feet();
    let mut seen = std::collections::HashSet::new();
    for _ in 0..3000 {
        game.update(NONE);
        let away = game.npcs[0].actor.feet() - home;
        assert!(away.x.abs() <= 4 * map::TILE && away.y.abs() <= 4 * map::TILE);
        seen.insert((away.x / map::TILE, away.y / map::TILE));
    }
    assert!(seen.len() > 4, "hardly moved: {seen:?}");
}

/// Someone in a wanderer's way doesn't hold it up for good: it gives
/// way and wanders elsewhere, so neither waits on the other.
#[test]
fn wanderers_give_way() {
    use crate::tests::press;
    let mut game = wanderer();
    // Once it sets off, the player steps right in front of it.
    for _ in 0..3000 {
        game.update(NONE);
        if game.npcs[0].actor.walk > 0 {
            break;
        }
    }
    let actor = game.npcs[0].actor;
    assert!(actor.walk > 0, "it never set off");
    game.player.pos = actor.pos + actor.dir.delta() * (12 * actor::SUBPX);
    game.player.dir = actor.dir;
    // Bumped into the player by now.
    press(&mut game, NONE, 40);
    let stopped = game.npcs[0].actor.pos;
    let mut moved = false;
    for _ in 0..600 {
        game.update(NONE);
        moved |= game.npcs[0].actor.pos != stopped;
    }
    assert!(moved, "it waits for the player for good");
}

/// Overlapping someone, as after changing levels at a bridge's end,
/// isn't stuck: they walk apart, the player from something that never
/// moves, and someone walking from the player.
#[test]
fn overlapping_isnt_stuck() {
    let chest = NpcDef {
        sprite: Sprite::Chest { open: false },
        ops: &[Op::End],
        ..NPC_MAP.npcs[0]
    };
    let feet = chest.feet;
    let mut game = alone_with(chest);
    game.player.pos = Actor::pos_for(feet + Point::new(0, 6));
    assert!(overlaps(
        &game.player.hitbox(),
        &game.npcs[0].actor.hitbox()
    ));
    let at = game.player.pos;
    for _ in 0..10 {
        game.update(Buttons { down: true, ..NONE });
    }
    assert_ne!(game.player.pos, at, "stuck");
    // Someone on top of the player, walking off.
    let mut game = wanderer();
    game.npcs[0].actor.pos = game.player.pos + Point::new(3, 4) * actor::SUBPX;
    for _ in 0..200 {
        game.update(NONE);
    }
    let (them, player) = (game.npcs[0].actor.hitbox(), game.player.hitbox());
    assert!(!overlaps(&them, &player), "they didn't walk off");
}

/// Facing someone with something to say, a marker over them, as in
/// Sea of Stars; not facing away, nor while they talk.
#[test]
fn a_marker_over_what_a_starts() {
    use crate::tests::tap;
    let mut game = talking(&[Op::Say("Hi."), Op::End]);
    assert_eq!(game.actionable(), Some(0));
    game.player.dir = Dir::Down;
    assert_eq!(game.actionable(), None, "facing away");
    game.player.dir = Dir::Up;
    tap(&mut game, A);
    assert!(game.dialogue.is_some());
    assert_eq!(game.actionable(), None, "while talking");
}

/// Walking into a doorway a few pixels off slips the player in: a
/// tile-wide door, six pixels right of it (three into the wall
/// beside it), not nine.
#[test]
fn slipping_into_a_doorway() {
    use crate::tests::press;
    let door = crate::fixtures::door(2, 1);
    let house = usize::from(door.map);
    // A wall but for the door.
    let wall: Vec<u8> = (0..64)
        .map(|i| u8::from(i / 8 == 1 && i % 8 != 2))
        .collect();
    let map: &'static MapData = Box::leak(Box::new(MapData {
        levels: Box::leak(Box::new([Level {
            layers: &[],
            collision: wall.leak(),
            ground: 0,
            shade: &[],
        }])),
        warps: Box::leak(Box::new([door])),
        ..open_map()
    }));
    for (dx, enters) in [(6, true), (9, false)] {
        let mut game = Game::with_map(Map::new(map), Point::new(40 + dx, 62));
        press(&mut game, Buttons { up: true, ..NONE }, 40);
        press(&mut game, NONE, TRANSITION.into());
        let inside = game.map.index() == house && game.map.size_px() != Map::new(map).size_px();
        assert_eq!(inside, enters, "{dx} px off");
    }
}

/// Arriving on an exit, like stairs that lead both ways, doesn't take
/// the player straight back: only stepping off and on again does.
#[test]
fn arriving_on_an_exit_waits_until_stepped_off() {
    use crate::tests::press;
    let stairs = crate::fixtures::door(2, 2);
    let map: &'static MapData = Box::leak(Box::new(MapData {
        warps: Box::leak(Box::new([stairs])),
        ..open_map()
    }));
    let on = stairs.area.center();
    let mut game = Game::with_map(Map::new(map), on);
    press(&mut game, NONE, 20);
    assert!(game.transition.is_none(), "taken straight back");
    let place = |game: &mut Game, feet| {
        game.player = Actor::new(Sprite::Character(NINJA), &game.map, feet, 0, Dir::Down);
        press(game, NONE, 2);
    };
    place(&mut game, on + Point::new(0, 64));
    place(&mut game, on);
    assert!(game.transition.is_some(), "stepping on again does nothing");
}

/// The test map with no one on it, to change and leak.
pub(crate) fn open_map() -> MapData {
    MapData {
        npcs: &[],
        ..NPC_MAP
    }
}

/// The test map with no one on it, the player in the middle: for what's
/// not about any map.
pub(crate) fn open_ground() -> Game {
    let map: &'static MapData = Box::leak(Box::new(MapData {
        npcs: &[],
        ..NPC_MAP
    }));
    Game::with_map(Map::new(map), Point::new(64, 70))
}

/// The test map with only `npc` on it, the player right below where the
/// talker stands, facing up.
pub(crate) fn alone_with(npc: NpcDef) -> Game {
    let map: &'static MapData = Box::leak(Box::new(MapData {
        npcs: Box::leak(Box::new([npc])),
        ..NPC_MAP
    }));
    let mut game = Game::with_map(Map::new(map), Point::new(40, 38));
    game.player.dir = Dir::Up;
    game
}

/// Whether something was caught some time, by the Fishing Log.
#[test]
fn what_was_caught_is_known() {
    let mut game = starting(&[
        Op::JumpIfCaught {
            item: 5,
            value: false,
            target: 2,
        },
        Op::Set(0),
        Op::End,
    ]);
    for (caught, known) in [(4, false), (5, true)] {
        assert!(game.log.caught(0, caught, 20));
        game.npcs[0].restart();
        crate::tests::press(&mut game, NONE, 5);
        assert_eq!(game.flags[0], known);
    }
}

/// As rain starts on a map, or the party comes while it rains, everyone
/// there is told, once; not where it doesn't rain.
#[test]
fn rain_is_told() {
    use crate::tests::press;
    let on = |rain: bool| {
        let map: &'static MapData = Box::leak(Box::new(MapData {
            npcs: Box::leak(Box::new([NpcDef {
                ops: &[Op::GiveGold(Num::Int(5)), Op::End],
                events: &[(defs::RAIN, 0)],
                start: None,
                talk: None,
                ..NPC_MAP.npcs[0]
            }])),
            rain,
            ..NPC_MAP
        }));
        let mut game = Game::with_map(Map::new(map), Point::new(40, 38));
        game.gold = 0;
        game
    };
    let after = |game: &mut Game, raining: bool| {
        game.flags[usize::from(assets::RAINING)] = raining;
        press(game, NONE, 20);
        game.gold
    };
    let (mut wet, mut dry) = (on(true), on(false));
    assert_eq!(after(&mut wet, false), 0);
    assert_eq!(after(&mut wet, true), 5, "it starts");
    assert_eq!(after(&mut wet, false), 5);
    assert_eq!(after(&mut wet, true), 10, "and again");
    assert_eq!(after(&mut dry, true), 0);
    let mut there = on(true);
    assert_eq!(after(&mut there, true), 5, "it rains as they come");
}

/// A song is heard by those within `SONG_REACH` of the player: their
/// `(on song …)` runs. Not by those farther off.
#[test]
fn songs_heard_nearby() {
    use crate::tests::press;
    let event = assets::SONGS[assets::LULLABY].event;
    let heard = |off: i32| {
        let mut game = alone_with(NpcDef {
            ops: &[Op::Say("Zzz..."), Op::End],
            talk: None,
            events: Box::leak(Box::new([(event, 0)])),
            ..NPC_MAP.npcs[0]
        });
        game.player.pos += Point::new(0, off) * SUBPX;
        game.sing(assets::LULLABY);
        press(&mut game, NONE, 5);
        game.dialogue.is_some()
    };
    assert!(heard(0), "not heard nearby");
    assert!(!heard(SONG_REACH), "heard from afar");
}

/// A tune someone nearby listens for, `(on song (notes …))`: with no
/// song learnt the flute's of use there; played, the last notes the
/// tune, it's heard, the flute put away and their section run. Other
/// notes, nothing.
#[test]
fn a_tune_heard_nearby() {
    use crate::tests::{press, tap};
    let mut game = alone_with(NpcDef {
        ops: &[Op::Say("Open!"), Op::End],
        talk: None,
        events: &[("song:133", 0)],
        ..NPC_MAP.npcs[0]
    });
    game.inventory[assets::PAN_FLUTE] = 1;
    assert!(game.flute_useful(), "of no use");
    let note = |n: usize| {
        let mut b = NONE;
        *[&mut b.down, &mut b.left, &mut b.right, &mut b.up][n] = true;
        b
    };
    game.flute_up(flute::Flute::new());
    for n in [0, 1, 3] {
        tap(&mut game, note(n));
    }
    press(&mut game, NONE, 60);
    assert!(game.dialogue.is_none() && game.flute.is_some(), "heard");
    for n in [1, 3, 3] {
        tap(&mut game, note(n));
    }
    assert!(game.flute.is_some(), "put away at once");
    press(&mut game, NONE, 60);
    assert!(game.flute.is_none(), "still up");
    assert_eq!(game.dialogue.as_ref().map(|d| d.text), Some("Open!"));
}

/// A wall ends a walk, and the script goes on; in a talk, that traps.
#[test]
fn a_wall_ends_a_walk() {
    use crate::fixtures::{drawn, leak};
    let ops: &[Op] = &[Op::Walk(Dir::Right, 9), Op::Set(0), Op::End];
    let walked = |start, talk| {
        let walker = NpcDef {
            ops,
            start,
            talk,
            feet: Point::new(24, 30),
            ..NPC_MAP.npcs[0]
        };
        let map = MapData {
            npcs: leak([walker]),
            ..drawn(&[&["#######", "#....##", "#.....#", "#######"]])
        };
        let mut game = Game::with_map(Map::new(leak(map)), Point::new(24, 38));
        game.player.dir = Dir::Up;
        crate::tests::tap(&mut game, A);
        crate::tests::press(&mut game, NONE, 400);
        assert!(game.flags[0] && game.npcs[0].stuck, "still at it");
        game.take_traps()
    };
    assert!(walked(Some(0), None).is_empty());
    assert_eq!(walked(None, Some(0))[..], ["walk: into a wall"]);
}

/// A question with an end of its own for B: closed, it goes on there, and
/// a choice picked goes on at its own; asked for money too.
#[test]
fn b_closes_a_question() {
    use crate::fixtures::{drawn, leak};
    use crate::tests::{press, tap};
    let choices: &[Op] = &[
        Op::Ask("Well?", Some(5)),
        Op::Choice("Yes", 3),
        Op::Choice("No", 3),
        Op::Set(0),
        Op::End,
        Op::Set(1),
        Op::End,
    ];
    let money: &[Op] = &[
        Op::AskAmount {
            text: "Well?",
            amounts: &Amounts {
                item: None,
                least: Num::Int(10),
                usual: Num::Int(50),
                most: Num::Int(100),
                step: None,
                back: "NO",
            },
            otherwise: Some(3),
        },
        Op::Set(0),
        Op::End,
        Op::Set(1),
        Op::End,
    ];
    let b = Buttons { b: true, ..NONE };
    let ways = [choices, money].map(|ops| [(ops, A, true), (ops, b, false)]);
    for (ops, button, picked) in ways.into_iter().flatten() {
        let asker = NpcDef {
            ops,
            feet: Point::new(24, 30),
            ..NPC_MAP.npcs[0]
        };
        let map = MapData {
            npcs: leak([asker]),
            ..drawn(&[&["#####", "#...#", "#...#", "#####"]])
        };
        let mut game = Game::with_map(Map::new(leak(map)), Point::new(24, 38));
        (game.player.dir, game.gold) = (Dir::Up, 100);
        tap(&mut game, A);
        press(&mut game, NONE, 60);
        assert!(game.dialogue.is_some());
        tap(&mut game, button);
        press(&mut game, NONE, 3);
        assert!(game.dialogue.is_none(), "still up");
        assert_eq!((game.flags[0], game.flags[1]), (picked, !picked));
    }
}

/// So many of an item are asked for, no more than there are; those picked
/// can be taken, and more given, worked out. With too few it isn't asked.
#[test]
fn an_item_is_asked_for() {
    use crate::fixtures::{drawn, leak};
    use crate::tests::{press, tap};
    let asker = NpcDef {
        ops: &[
            Op::AskAmount {
                text: "How many?",
                amounts: &Amounts {
                    item: Some(0),
                    least: Num::Int(2),
                    usual: Num::Int(3),
                    most: Num::Int(10),
                    step: Some(Num::Int(1)),
                    back: "NO",
                },
                otherwise: None,
            },
            Op::Take(0, Num::Offered),
            Op::Give(1, Num::Calc(Calc::Mul, &Num::Int(2), &Num::Offered)),
            Op::Give(2, Num::Int(0)),
            Op::End,
        ],
        feet: Point::new(24, 30),
        ..NPC_MAP.npcs[0]
    };
    let map = leak(MapData {
        npcs: leak([asker]),
        ..drawn(&[&["#####", "#...#", "#...#", "#####"]])
    });
    let asked = |have: u8| {
        let mut game = Game::with_map(Map::new(map), Point::new(24, 38));
        (game.player.dir, game.inventory[0]) = (Dir::Up, have);
        tap(&mut game, A);
        press(&mut game, NONE, 60);
        game
    };
    let mut game = asked(5);
    // Up by five at once: as many as there are.
    tap(&mut game, Buttons { up: true, ..NONE });
    let up = game.dialogue.as_ref().and_then(|d| d.offering_now());
    assert_eq!(up, Some(5));
    tap(&mut game, Buttons { left: true, ..NONE });
    tap(&mut game, A);
    press(&mut game, NONE, 3);
    assert_eq!(game.inventory[..3], [1, 8, 0]);
    assert!(asked(1).dialogue.is_none(), "too few");
}

/// A `spot:` name holds a place, to be taken to; the other one named with it
/// while it holds none.
#[test]
fn places_are_remembered() {
    let to = |ops: &'static [Op]| {
        let mut game = talking(ops);
        crate::tests::tap(&mut game, A);
        game.transition.expect("gone nowhere").0
    };
    let spot = Op::WarpSpot {
        spot: 0,
        otherwise: PLACE,
    };
    static KEPT: [Op; 3] = [
        Op::SetSpot { spot: 0, place: 0 },
        Op::WarpSpot {
            spot: 0,
            otherwise: PLACE,
        },
        Op::End,
    ];
    let other = to(crate::fixtures::leak([spot, Op::End]));
    assert!(core::ptr::eq(other, &crate::fixtures::TEST_WARPS[0]));
    assert!(core::ptr::eq(to(&KEPT), &assets::SCRIPT_WARPS[0]));
}

/// The number of the tests' only place, on tile (5, 1), facing up.
const PLACE: u16 = assets::SCRIPT_WARPS.len() as u16;

/// A favour asked is in the journal: a note says which, and X just then
/// opens it.
#[test]
fn a_new_entry_is_named() {
    use crate::tests::press;
    let mut game = alone_with(NpcDef {
        ops: &[Op::Errand(0), Op::End],
        start: Some(0),
        talk: None,
        ..NPC_MAP.npcs[0]
    });
    press(&mut game, NONE, 5);
    let Some(crate::Note::Line(line, ..)) = game.notes.front() else {
        panic!("no note");
    };
    assert!(line.ends_with(assets::ERRANDS[0].title), "{line}");
    press(&mut game, Buttons { x: true, ..NONE }, 1);
    assert!(game.menu.is_some(), "X didn't open it");
}

/// Hidden by a script, someone's gone till the map's entered again, though
/// a flag would have them there; shown again, they're back.
#[test]
fn hidden_whatever_the_flags_say() {
    use crate::tests::press;
    let hides: &[Op] = &[Op::Hide, Op::End];
    let and_shows: &[Op] = &[Op::Hide, Op::Wait(10), Op::Show, Op::End];
    for (ops, hidden) in [(hides, true), (and_shows, false)] {
        let mut game = alone_with(NpcDef {
            ops,
            start: Some(0),
            talk: None,
            unless: Some(0),
            ..NPC_MAP.npcs[0]
        });
        press(&mut game, NONE, 60);
        assert_eq!(game.npcs[0].hidden, hidden);
    }
}

/// Walking to a point goes around walls, waits for whoever stands in the
/// only way, and gets there facing the point's way; so does the party, led
/// there. Nothing walked where there's no way.
#[test]
fn to_a_point_around_whats_in_the_way() {
    use crate::fixtures::{drawn, game_on, leak, on};
    use crate::tests::press;
    let ops: &[Op] = &[Op::WalkTo(PLACE), Op::Set(0), Op::End];
    let walker = |ops| NpcDef {
        ops,
        start: Some(0),
        talk: None,
        feet: on(1, 1),
        ..NPC_MAP.npcs[0]
    };
    let rows = ["#######", "#..#..#", "#..#..#", "#.....#", "#######"];
    let map = MapData {
        npcs: leak([walker(ops)]),
        ..drawn(&[&rows])
    };
    let mut game = game_on(map, 3, 3);
    press(&mut game, NONE, 300);
    assert!(!game.flags[0], "through the party");
    game.player.pos = Actor::pos_for(on(1, 1));
    press(&mut game, NONE, 300);
    let there = game.npcs[0].actor;
    assert!(game.flags[0], "stuck at {}", there.feet());
    assert_eq!((there.pos, there.dir), (Actor::pos_for(on(5, 1)), Dir::Up));

    // Three times as fast, running.
    let took = |ops| {
        let map = MapData {
            npcs: leak([walker(ops)]),
            ..drawn(&[&rows])
        };
        let mut game = game_on(map, 1, 3);
        game.player.pos = Actor::pos_for(on(5, 3));
        (0..300)
            .take_while(|_| {
                press(&mut game, NONE, 1);
                !game.flags[0]
            })
            .count()
    };
    let (walk, run) = (took(ops), took(&[Op::RunTo(PLACE), Op::Set(0), Op::End]));
    assert!(run * 5 < walk * 2, "{run} ticks, walking {walk}");

    // Led there, from the other side of the wall.
    let leads: &[Op] = &[Op::Lead(PLACE), Op::Set(0), Op::End];
    let map = MapData {
        npcs: leak([NpcDef {
            feet: on(1, 3),
            ..walker(leads)
        }]),
        ..drawn(&[&rows])
    };
    let mut game = game_on(map, 1, 1);
    press(&mut game, NONE, 300);
    let there = game.player;
    assert!(game.flags[0] && game.lead.is_none());
    assert_eq!((there.pos, there.dir), (Actor::pos_for(on(5, 1)), Dir::Up));

    // Walled off: it goes on, with a trap.
    let map = MapData {
        npcs: leak([walker(ops)]),
        ..drawn(&[&["#######", "#..#..#", "#..#..#", "#..#..#", "#######"]])
    };
    let mut game = game_on(map, 2, 3);
    press(&mut game, NONE, 10);
    assert!(game.flags[0]);
    assert_eq!(game.take_traps()[..], ["walk-to: no way there"]);
}

/// The points scripts walk to, and lead the party to, are on their own maps.
#[test]
fn points_are_on_their_maps() {
    for (m, map) in assets::MAPS.iter().enumerate() {
        for op in map.npcs.iter().flat_map(|npc| npc.ops) {
            if let Op::WalkTo(n) | Op::RunTo(n) | Op::Lead(n) = *op {
                let on = usize::from(assets::SCRIPT_WARPS[usize::from(n)].map);
                assert_eq!(map.id, assets::MAPS[on].id, "{m}: {op:?}");
            }
        }
    }
}

/// Backing off keeps looking the same way; a hop goes up and comes down
/// before the script goes on; a shake moves the view, and a tint comes over
/// it, the script going on; till it's calm, or quiet.
#[test]
fn acting() {
    use crate::tests::press;
    let mut game = starting(&[
        Op::Sidle {
            dir: Dir::Right,
            look: Dir::Left,
            tiles: 1,
            run: false,
        },
        Op::Hop(None),
        Op::Shake(20),
        Op::Tint([200, 255, 255]),
        Op::Set(0),
        Op::Wait(1),
        Op::JumpIfCalm {
            value: false,
            target: 5,
        },
        Op::Set(1),
        Op::Sound(0),
        Op::Wait(1),
        Op::JumpIfQuiet {
            value: false,
            target: 9,
        },
        Op::Set(2),
        Op::End,
    ]);
    let from = Actor::pos_for(game.npcs[0].def.feet);
    while game.hops.is_empty() {
        game.update(NONE);
    }
    let actor = game.npcs[0].actor;
    assert_eq!(actor.pos - from, Point::new(map::TILE * SUBPX, 0));
    assert_eq!(actor.dir, Dir::Left);
    press(&mut game, NONE, 8);
    assert_eq!(game.hopping(&game.npcs[0].actor), HOP);
    assert!(!game.flags[0], "went on in the air");
    let still = game.camera(Size::new(64, 64));
    press(&mut game, NONE, 10);
    assert!(game.flags[0] && game.hopping(&game.npcs[0].actor) == 0);
    assert_ne!(game.camera(Size::new(64, 64)), still, "not shaking");
    assert!(!game.flags[1] && !game.calm());
    while !game.flags[1] {
        game.update(NONE);
    }
    assert!(game.shake == 0 && !game.weather.tinting(), "not calm yet");
    assert!(game.sounding > 0 && !game.flags[2], "quiet at once");
    assert_eq!(game.camera(Size::new(64, 64)), still);
    press(&mut game, NONE, 300);
    assert!(game.flags[2] && game.sounding == 0);
}

/// One script has someone else do things, as if they were in theirs, and
/// goes on once they're done; nobody by that name, or themselves, is a
/// trap.
#[test]
fn with_someone_else() {
    use crate::tests::press;
    const SCENE: &[Op] = &[
        Op::With {
            npc: "frog",
            end: 6,
        },
        Op::Walk(Dir::Down, 1),
        Op::Hop(None),
        Op::Set(0),
        Op::Say("Mine!"),
        Op::End,
        Op::Set(1),
        Op::End,
    ];
    let meet = |ops: &'static [Op]| {
        let host = NpcDef {
            name: "host",
            ops,
            ..NPC_MAP.npcs[1]
        };
        let frog = NpcDef {
            name: "frog",
            feet: Point::new(40, 14),
            ops: &[Op::Wait(500), Op::Set(2), Op::End],
            ..NPC_MAP.npcs[1]
        };
        let map: &'static MapData = Box::leak(Box::new(MapData {
            npcs: vec![host, frog].leak(),
            ..NPC_MAP
        }));
        Game::with_map(Map::new(map), Point::new(100, 100))
    };
    let mut game = meet(SCENE);
    let at = |game: &Game| [0, 1].map(|i| game.npcs[i].actor.feet());
    let before = at(&game);
    while game.dialogue.is_none() {
        assert!(!game.flags[1], "went on before they were done");
        game.update(NONE);
    }
    assert!(game.flags[0]);
    let down = Point::new(0, map::TILE);
    assert_eq!(at(&game), [before[0], before[1] + down]);
    assert_eq!(game.dialogue.as_ref().unwrap().speaker, Some(1));
    press(&mut game, A, 1);
    press(&mut game, NONE, 1);
    press(&mut game, A, 1);
    press(&mut game, NONE, 3);
    assert!(game.flags[1] && !game.flags[2], "not on, or their own lost");
    press(&mut game, NONE, 500);
    assert!(game.flags[2], "back to their own");

    for (npc, told) in [
        ("owl", "with: nobody there by that name"),
        ("host", "with: themselves, or too many at once"),
    ] {
        let ops = vec![Op::With { npc, end: 2 }, Op::End, Op::Set(1), Op::End].leak();
        let mut game = meet(ops);
        press(&mut game, NONE, 5);
        assert_eq!(game.take_traps()[..], [told]);
        assert!(game.flags[1]);
    }
}

/// The text box is at the bottom while the player's in the upper half of
/// the screen, else at the top; with the camera on someone, it's about them.
#[test]
fn the_text_box_out_of_the_way() {
    use crate::tests::press;
    let mut game = game();
    game.player.pos = Actor::pos_for(Point::new(40, 120));
    press(&mut game, NONE, 2);
    assert!(game.dialogue_top());
    game.camera_on = Some("talker");
    press(&mut game, NONE, 60);
    assert!(!game.dialogue_top());
    game.camera_on = None;
    press(&mut game, NONE, 60);
    assert!(game.dialogue_top());
}

/// A number in a bubble stays till the next one, over the NPC or the
/// leader, or till there's to be none; and it's there to be seen.
#[test]
fn a_number_in_a_bubble() {
    use crate::{npc::Bubbler, tests::press};
    let bubble = |number, leader| Op::Bubble { number, leader };
    let ops = vec![
        bubble(Some(Num::Money), false),
        Op::Wait(200),
        bubble(Some(Num::Int(5)), true),
        Op::Wait(200),
        bubble(None, false),
        Op::End,
    ];
    let mut game = starting(ops.leak());
    let shown = |game: &Game| game.bubble.map(|(who, number, _)| (who, number));
    let look = |game: &mut Game| crate::shots::drawn(game).0;
    game.gold = 40;
    game.npcs[0].restart();
    press(&mut game, NONE, 150);
    assert_eq!(shown(&game), Some((Bubbler::Npc(0), 40)));
    let seen = look(&mut game);
    press(&mut game, NONE, 150);
    let leader = Bubbler::Member(game.party[0].character);
    assert_eq!(shown(&game), Some((leader, 5)));
    assert!(seen != look(&mut game), "nothing moved");
    press(&mut game, NONE, 150);
    assert_eq!(shown(&game), None);
}

/// The Pan Flute from the bag: the menu closed, the Lullaby, the one
/// song learnt, there to play at once, its notes on the buttons; played
/// to the end it puts the monster nearby to sleep: still, and no fight
/// on touching it.
#[test]
fn lullaby_puts_monsters_to_sleep() {
    use crate::tests::{press, tap};
    let mut game = alone_with(NpcDef {
        monster: Some(0),
        ops: &[
            Op::Walk(Dir::Left, 1),
            Op::Wait(20),
            Op::Walk(Dir::Right, 1),
            Op::Wait(20),
            Op::Jump(0),
        ],
        start: Some(0),
        talk: None,
        ..NPC_MAP.npcs[0]
    });
    // Out of its reach.
    game.player.pos += Point::new(0, 3 * map::TILE) * SUBPX;
    game.inventory[assets::PAN_FLUTE] = 1;
    game.flags[usize::from(assets::SONGS[assets::LULLABY].flag)] = true;
    game.menu = Some(Menu::new(None));
    let at = (0..assets::ITEM_COUNT).filter(|&i| game.inventory[i] > 0);
    let flute = at.clone().position(|i| i == assets::PAN_FLUTE).unwrap();
    for _ in 0..flute {
        tap(&mut game, Buttons { down: true, ..NONE });
    }
    tap(&mut game, A);
    assert!(game.menu.is_none() && game.flute.is_some(), "no flute");
    for &n in assets::SONGS[assets::LULLABY].notes {
        let mut b = NONE;
        *[
            &mut b.down,
            &mut b.left,
            &mut b.right,
            &mut b.up,
            &mut b.a,
            &mut b.x,
            &mut b.y,
        ][usize::from(n)] = true;
        tap(&mut game, b);
    }
    for _ in 0..1000 {
        if game.flute.is_none() {
            break;
        }
        game.update(NONE);
    }
    assert!(game.flute.is_none(), "still playing");
    assert!(game.npcs[0].asleep, "awake");
    let at = game.npcs[0].actor.pos;
    press(&mut game, Buttons { up: true, ..NONE }, 60);
    assert_eq!(game.npcs[0].actor.pos, at, "moved in its sleep");
    assert!(game.battle.is_none(), "a fight with a sleeping one");
}

/// A `(lock)`ed talk keeps the player there, no walking off nor menu,
/// till it's done.
#[test]
fn a_locked_talk_keeps_the_player_there() {
    use crate::tests::{press, tap};
    static OPS: [Op; 4] = [Op::Lock(false), Op::Say("One"), Op::Say("Two"), Op::End];
    let mut game = talking(&OPS);
    let start = game.player.pos;
    let down = Buttons { down: true, ..NONE };
    tap(&mut game, A);
    press(&mut game, down, 30);
    assert_eq!(game.player.pos, start, "walked away");
    assert!(game.dialogue.is_some(), "stopped talking");
    tap(&mut game, Buttons { x: true, ..NONE });
    assert!(game.menu.is_none(), "opened the menu");
    for _ in 0..20 {
        if game.dialogue.is_some() {
            tap(&mut game, A);
        }
    }
    assert!(game.dialogue.is_none());
    press(&mut game, down, 30);
    assert_ne!(game.player.pos, start, "still held");
}

/// So does what someone does by themselves, `(on start (lock) …)`: a scene
/// begun as the map's entered.
#[test]
fn a_locked_start_keeps_the_player_there() {
    use crate::tests::press;
    let mut game = starting(&[Op::Lock(false), Op::Wait(60), Op::End]);
    let start = game.player.pos;
    let down = Buttons { down: true, ..NONE };
    press(&mut game, down, 40);
    assert_eq!(game.player.pos, start, "walked away");
    press(&mut game, down, 60);
    assert_ne!(game.player.pos, start, "still held");
}

/// `(once …)` keeps the player there till its end only: what's said after
/// may be walked away from.
#[test]
fn unlocked_the_player_may_leave() {
    use crate::tests::{press, tap};
    static OPS: [Op; 5] = [
        Op::Lock(false),
        Op::Say("One"),
        Op::Unlock,
        Op::Say("Two"),
        Op::End,
    ];
    let mut game = talking(&OPS);
    let start = game.player.pos;
    let down = Buttons { down: true, ..NONE };
    tap(&mut game, A);
    press(&mut game, down, 30);
    assert_eq!(game.player.pos, start, "walked away");
    let said = |game: &Game| game.dialogue.as_ref().map(|d| d.text);
    while said(&game) == Some("One") {
        tap(&mut game, A);
    }
    press(&mut game, NONE, 2);
    assert_eq!(said(&game), Some("Two"));
    press(&mut game, down, 120);
    assert_ne!(game.player.pos, start, "still held");
    assert!(game.dialogue.is_none(), "still talking");
}

/// `(sleep)` in a bed, a rectangle over it, talked to from its side:
/// the leader sleeps in it, alone, the head at its top, while the
/// screen and the music fade out and back in, a chime in between, then
/// gets up where they stood; a `(heal)` after, all well. No marker
/// over the bed meanwhile.
#[test]
fn sleeping_in_a_bed() {
    use crate::tests::press;
    let tap = |game: &mut Game, b: Buttons| {
        game.update(b);
        press(game, Buttons::default(), 2);
    };
    let a = Buttons {
        a: true,
        ..Default::default()
    };
    static OPS: [Op; 4] = [Op::Sleep, Op::Heal, Op::Say("Rested."), Op::End];
    // A bed a tile wide and two long, its top-left at (48, 32); the
    // player beside its foot, facing it.
    let bed = NpcDef {
        sprite: Sprite::Hidden(Size::new(16, 32)),
        feet: Point::new(56, 62),
        ops: &OPS,
        ..NPC_MAP.npcs[0]
    };
    let mut game = roomy(8, bed, Point::new(40, 56));
    game.player.dir = Dir::Right;
    assert_eq!(game.actionable(), Some(0), "the bed's out of reach");
    // The marker goes by all of it, so there's room for one somewhere.
    let whole = Rectangle::new(Point::new(48, 32), Size::new(16, 32));
    assert_eq!(game.npcs[0].actor.body(), whole);
    let _ = game.party.push(Stats::new(1));
    for stats in game.party.iter_mut() {
        (stats.hp, stats.mp) = (1, 0);
    }
    let stood = game.player.pos;
    game.take_audio();
    tap(&mut game, a);
    assert!(game.in_bed(), "not in bed");
    assert_eq!(game.player.px(), Point::new(48, 32 + TUCK));
    assert_eq!(game.actionable(), None, "a marker over the bed");
    let mut darkest = 8;
    let mut heard = std::vec::Vec::new();
    for _ in 0..SLEEP_TICKS {
        darkest = darkest.min(game.light());
        heard.extend(game.take_audio().into_iter().filter(|e| match e {
            AudioEvent::Sfx(sfx) => *sfx == Sfx::Rest,
            _ => matches!(e, AudioEvent::MusicVolume { .. }),
        }));
        game.update(Buttons::default());
    }
    assert_eq!(darkest, 0, "never dark");
    // The music fades out, the chime, the music fades back in.
    let volume = |e: &AudioEvent| match e {
        AudioEvent::MusicVolume { volume, .. } => Some(*volume),
        _ => None,
    };
    let heard: std::vec::Vec<_> = heard.iter().map(volume).collect();
    assert_eq!(heard, [Some(0), None, Some(255)]);
    assert!(game.sleep.is_none() && game.light() == 8, "still asleep");
    assert_eq!(game.player.pos, stood);
    assert!(
        game.party
            .iter()
            .all(|s| s.hp == s.max_hp && s.mp == s.max_mp)
    );
}

/// Waking somewhere, as a new game begins: in the nearest bed, the screen
/// dark and the music silent; then up beside it.
#[test]
fn waking_in_the_nearest_bed() {
    use crate::tests::press;
    static OPS: [Op; 2] = [Op::Sleep, Op::End];
    let bed = NpcDef {
        sprite: Sprite::Hidden(Size::new(16, 32)),
        feet: Point::new(56, 62),
        ops: &OPS,
        ..NPC_MAP.npcs[0]
    };
    let mut game = roomy(8, bed, Point::new(40, 56));
    let stood = game.player.pos;
    game.take_audio();
    game.wake_here();
    assert!(game.in_bed() && game.light() == 0, "not in bed in the dark");
    let silent = AudioEvent::MusicVolume { volume: 0, ms: 0 };
    assert_eq!(game.take_audio()[..], [silent]);
    press(&mut game, Buttons::default(), SLEEP_TICKS.into());
    assert!(game.sleep.is_none() && game.light() == 8, "still in bed");
    assert_eq!(game.player.pos, stood);
}

/// Cards given with the Cards are in them: one note, for the Cards,
/// held up.
#[test]
fn cards_come_in_the_cards() {
    use crate::tests::tap;
    static OPS: [Op; 4] = [
        Op::Give(assets::CARD_CASE as u16, Num::Int(1)),
        Op::GiveCard(0, Num::Int(1)),
        Op::GiveCard(1, Num::Int(2)),
        Op::End,
    ];
    let mut game = talking(&OPS);
    tap(&mut game, A);
    assert_eq!(game.cards.total(), 3);
    let notes: Vec<_> = (game.notes.iter())
        .filter_map(|n| match n {
            Note::Got(gain, _) => Some(*gain),
            Note::Line(..) => None,
        })
        .collect();
    assert_eq!(notes, [Gain::Item(assets::CARD_CASE)]);
    assert_eq!(game.holding.map(|(item, _)| item), Some(assets::CARD_CASE));
}

/// The test map with water along its top two rows to fish in, the
/// player below it facing it, with 10 worms; `flowing` water flows.
/// In the rain, fish notice the float twice as soon.
#[test]
fn fish_notice_sooner_in_the_rain() {
    let noticing = |rain: bool| {
        let mut game = by_water(false, rain);
        game.flags[usize::from(assets::RAINING)] = true;
        (1..60u32)
            .map(|seed| {
                game.pond = fishing::Pond::stock(&game.map, false, &game.flags, seed);
                game.pond.clear();
                let (_, float) = cast_for(&mut game, 0);
                game.pond
                    .put(float + Point::new(4, 0), 0, Gain::Item(0), 20);
                (0..1000)
                    .position(|_| {
                        game.update(NONE);
                        game.fishing.as_ref().is_some_and(Fishing::noticed)
                    })
                    .unwrap()
            })
            .sum::<usize>()
    };
    let (wet, dry) = (noticing(true), noticing(false));
    assert!(wet * 3 < dry * 2, "in the rain {wet}, dry {dry}");
}

fn by_the_water(flowing: bool) -> Game {
    by_water(flowing, false)
}

/// By the water, on a map where it rains or not.
fn by_water(flowing: bool, rain: bool) -> Game {
    static CATCHES: [(Gain, u8); 2] = [(Gain::Item(0), 9), (Gain::Card(0), 1)];
    let water = (1..u16::MAX)
        .find(|&t| assets::frozen(t).is_some())
        .unwrap();
    let layer: Vec<u16> = (0..64).map(|i| if i < 16 { water } else { 0 }).collect();
    let collision: Vec<u8> = (0..64).map(|i| u8::from(i < 16)).collect();
    let top = Rectangle::new(Point::zero(), Size::new(128, 32));
    let map: &'static MapData = Box::leak(Box::new(MapData {
        npcs: &[],
        levels: Box::leak(Box::new([Level {
            layers: Box::leak(Box::new([&*Box::leak(layer.into_boxed_slice())])),
            collision: Box::leak(collision.into_boxed_slice()),
            ground: 1,
            shade: &[],
        }])),
        fishing: Box::leak(Box::new([assets::Water {
            water: 0,
            area: top,
            catches: &CATCHES,
            gates: &[],
        }])),
        flowing: if flowing {
            Box::leak(Box::new([(top, Dir::Down)]))
        } else {
            &[]
        },
        rain,
        ..NPC_MAP
    }));
    let mut game = Game::with_map(Map::new(map), Point::new(40, 46));
    game.player.dir = Dir::Up;
    game.inventory[crate::tests::item_index("worms")] = 10;
    game
}

/// Casts, A held `ticks` ticks first, till the float's in the water:
/// how far out it is and where.
fn cast_for(game: &mut Game, ticks: u32) -> (i32, Point) {
    game.fishing = None;
    game.inventory[assets::FISHING_ROD] = 1;
    crate::tests::press(game, A, ticks + 1);
    game.update(NONE);
    while game.fishing.as_ref().is_some_and(|f| !f.waiting()) {
        game.update(NONE);
    }
    game.fishing.as_ref().map(Fishing::out).expect("no cast")
}

/// Waits for a bite, at most as long as one can take.
fn wait_for_a_bite(game: &mut Game) {
    for _ in 0..1000 {
        if game.fishing.as_ref().is_some_and(|f| f.biting()) {
            return;
        }
        game.update(NONE);
    }
    panic!("nothing bit");
}

/// Held longer, the cast goes farther, as far as the bar was full;
/// past full, it comes back.
#[test]
fn casting_farther_the_longer_a_is_held() {
    let mut game = by_the_water(false);
    let (short, _) = cast_for(&mut game, 10);
    let (long, _) = cast_for(&mut game, 45);
    let (back, _) = cast_for(&mut game, 90);
    assert!(short < long && back < long, "{short} {long} {back}");
}

/// The bait's taken only by a fish biting: reeled in before, it's
/// kept; without any, there's no casting.
#[test]
fn a_worm_a_bite() {
    use crate::tests::{item_index, said, tap};
    let mut game = by_the_water(false);
    let worms = item_index("worms");
    game.inventory[worms] = 1;
    cast_for(&mut game, 10);
    tap(&mut game, Buttons { b: true, ..NONE });
    assert!(game.fishing.is_none());
    assert_eq!(game.inventory[worms], 1, "reeled in, the worm gone");
    cast_for(&mut game, 10);
    wait_for_a_bite(&mut game);
    assert_eq!(game.inventory[worms], 0, "a bite, the worm kept");
    game.fishing = None;
    tap(&mut game, A);
    assert!(game.fishing.is_none(), "cast without bait");
    assert!(said(&mut game, 3).contains("sells worms"));
    // They can be eaten, just about.
    game.inventory[worms] = 1;
    game.party[0].hp = 1;
    let heal = game.party[0].heal_of(worms).unwrap();
    let said = items::use_on(&mut game.party, 0, &mut game.inventory, worms);
    assert_eq!(said, format!("Yuck! +{heal} HP").as_str());
    assert_eq!(game.party[0].hp, 1 + heal);
}

/// Something lying in the water, all there is to catch near it: cast short
/// of it, nothing comes; cast onto it, the hook catches on it, the worm
/// kept, and reeled in all the way the line doesn't snap. Held up with a
/// note, and what's said of it; gone for good.
#[test]
fn fishing_up_what_lies_there() {
    use crate::tests::{item_index, press, said, tap};
    const SAID: &str = "So that's where it went.";
    let worms = item_index("worms");
    // Water to the south, the player on its bank, the thing further out.
    let rows: Vec<&str> = (0..14)
        .map(|y| if y < 4 { "......" } else { "~~~~~~" })
        .collect();
    let lying: &'static [assets::Lying] = Box::leak(Box::new([assets::Lying {
        at: Point::new(40, 88),
        catch: Gain::Item(0),
        flag: 0,
        say: Some(SAID),
    }]));
    let lies = &lying[0];
    let map = MapData {
        fishing: Box::leak(Box::new([assets::Water {
            water: 0,
            area: Rectangle::new(Point::new(0, 64), Size::new(96, 160)),
            catches: &[(Gain::Item(1), 1)],
            gates: &[],
        }])),
        lying,
        ..crate::fixtures::drawn(&[&rows])
    };
    let mut game = crate::fixtures::game_on(map, 2, 3);
    game.player.pos = Actor::pos_for(Point::new(40, 62));
    game.inventory[worms] = 10;
    game.inventory[0] = 0;
    game.player.dir = Dir::Down;
    tap(&mut game, A);
    assert!(game.fishing.is_none(), "fished without a rod");
    game.inventory[assets::FISHING_ROD] = 1;
    game.player.dir = Dir::Up;
    tap(&mut game, A);
    assert!(game.fishing.is_none(), "fished in the grass");
    game.player.dir = Dir::Down;
    cast_for(&mut game, 0);
    press(&mut game, NONE, 300);
    assert!(
        game.fishing.as_ref().is_some_and(|f| !f.noticed()),
        "a fish came"
    );
    let (_, float) = cast_for(&mut game, 24);
    assert!((float - lies.at).y.abs() <= 5, "cast to {float}");
    let feet = game.player.feet();
    wait_for_a_bite(&mut game);
    assert_eq!(game.inventory[worms], 10, "the worm taken");
    game.update(A);
    assert!(game.fishing.as_ref().is_some_and(Fishing::fighting));
    for _ in 0..1000 {
        if game.fishing.as_ref().is_none_or(Fishing::holding_up) {
            break;
        }
        game.update(A);
    }
    assert!(game.fishing.as_ref().is_some_and(Fishing::holding_up));
    assert_eq!(game.inventory[0], 1);
    assert!(game.log.catches.is_empty(), "it was no fish");
    assert_eq!(game.notes.front(), Some(&Note::Got(lies.catch, 1)));
    assert_eq!(game.player.feet(), feet, "walked off fishing");
    // Held up while saying so, A let go first.
    game.update(NONE);
    assert!(said(&mut game, 3).contains(SAID));
    assert!(game.fishing.is_some(), "put away before reading");
    press(&mut game, NONE, 70);
    assert!(game.fishing.is_none(), "still holding it up");
    game.stock_pond();
    assert!(game.pond.fish().all(|(at, _)| at != lies.at), "back");
}

/// A fish hooked and reeled in while calm, let go while it thrashes or
/// the line's strained, is landed: what it is, gone from the water,
/// another coming later. Reeled in all along, the line snaps.
#[test]
fn reeling_in_a_fish() {
    let land = |game: &mut Game, steady: bool| {
        game.pond.clear();
        let (_, float) = cast_for(game, 30);
        game.pond
            .put(float + Point::new(2, 0), 0, Gain::Item(0), 60);
        wait_for_a_bite(game);
        game.update(A);
        for _ in 0..3000 {
            let Some(fishing) = &game.fishing else {
                break;
            };
            if fishing.holding_up() {
                break;
            }
            let reel = !steady || fishing.calm();
            game.update(if reel { A } else { NONE });
        }
    };
    let mut game = by_the_water(false);
    land(&mut game, true);
    assert!(
        game.fishing.as_ref().is_some_and(Fishing::holding_up),
        "not landed"
    );
    assert_eq!(game.inventory[0], 1);
    // In the Log, whether there's one in the bag or not.
    let had: Vec<(u8, u16, u16)> = (game.log.catches.iter())
        .map(|had| (had.water, had.item, had.count))
        .collect();
    assert_eq!(had, [(0, 0, 1)]);
    assert_eq!(game.pond.fish().count(), 0, "still in the water");
    crate::tests::press(&mut game, NONE, 700);
    assert_eq!(game.pond.fish().count(), 1, "none came back");
    let mut game = by_the_water(false);
    land(&mut game, false);
    assert!(game.fishing.is_none());
    let text = game.dialogue.as_ref().map(|d| d.text);
    assert_eq!(text, Some("The line snapped!"));
}

/// The rod worn by the Hero, bait in its slot: fishing with it, from
/// the bag, shrimp bringing only big fish; none of it left, it says
/// so. Worms unused.
#[test]
fn fishing_with_bait_in_the_rod() {
    use crate::tests::{item_index, said};
    let mut game = by_the_water(false);
    let (rod, worms, shrimp) = (
        item_index("fishing-rod"),
        item_index("worms"),
        item_index("shrimp"),
    );
    (game.inventory[rod], game.inventory[shrimp]) = (1, 2);
    game.party[0].use_item(&mut game.inventory, rod);
    game.party[0].purify(&mut game.inventory, Some(shrimp));
    assert_eq!((game.inventory[rod], game.inventory[shrimp]), (0, 1));
    game.pond.clear();
    let (_, float) = cast_for(&mut game, 30);
    assert!(game.fishing.is_some(), "no fishing with the rod worn");
    game.pond
        .put(float + Point::new(3, 0), 0, Gain::Item(0), 20);
    game.pond
        .put(float + Point::new(-20, 0), 0, Gain::Item(1), 60);
    wait_for_a_bite(&mut game);
    let at: Vec<Point> = game.pond.fish().map(|(at, _)| at).collect();
    assert_eq!(
        at,
        [float + Point::new(3, 0), float + Point::new(0, 2)],
        "not the big one"
    );
    assert_eq!((game.inventory[shrimp], game.inventory[worms]), (0, 10));
    game.update(A);
    assert!(game.fishing.as_ref().is_some_and(Fishing::fighting));
    game.fishing = None;
    game.update(NONE);
    game.update(A);
    assert!(game.fishing.is_none(), "cast without the bait");
    assert!(said(&mut game, 3).contains("rod's bait"));
}

/// Fish far from the float don't come.
#[test]
fn far_fish_dont_come() {
    let mut game = by_the_water(false);
    game.pond.clear();
    let (_, float) = cast_for(&mut game, 0);
    game.pond
        .put(float + Point::new(60, 0), 0, Gain::Item(0), 60);
    crate::tests::press(&mut game, NONE, 1000);
    assert!(game.fishing.as_ref().is_some_and(|f| !f.noticed()));
}

/// A bite left too long gets away, and says so.
#[test]
fn a_slow_hand_loses_the_fish() {
    let mut game = by_the_water(false);
    cast_for(&mut game, 10);
    wait_for_a_bite(&mut game);
    for _ in 0..40 {
        game.update(NONE);
    }
    assert!(game.fishing.is_none());
    let text = game.dialogue.as_ref().map(|d| d.text);
    assert_eq!(text, Some("It got away..."));
}

/// A water that's only there by a flag has fish, and can be fished in, only then.
#[test]
fn fish_come_with_their_water() {
    let map = MapData {
        fishing: Box::leak(Box::new([assets::Water {
            water: 0,
            area: Rectangle::new(Point::zero(), Size::new(320, 160)),
            catches: &[(Gain::Item(0), 1)],
            gates: &[(0, true)],
        }])),
        ..crate::fixtures::drawn(&[&["~~~~~~~~~~~~~~~~~~~~"; 16]])
    };
    let mut game = crate::fixtures::game_on(map, 10, 11);
    let there = |game: &mut Game| {
        game.update(NONE);
        let wet = game.map.fishing_at(Point::new(40, 80)).is_some();
        (game.pond.fish().next().is_some(), wet)
    };
    assert_eq!(there(&mut game), (false, false));
    game.flags[0] = true;
    assert_eq!(there(&mut game), (true, true));
    game.flags[0] = false;
    assert_eq!(there(&mut game), (false, false));
}

/// Fish swim about their own waters and stay in them, away from what lies
/// there.
#[test]
fn fish_stay_in_their_water() {
    let area = |x, y, w, h| Rectangle::new(Point::new(x, y), Size::new(w, h));
    let waters: &'static [assets::Water] = Box::leak(Box::new([
        assets::Water {
            water: 0,
            area: area(0, 0, 320, 160),
            catches: &[(Gain::Item(0), 9), (Gain::Item(1), 1)],
            gates: &[],
        },
        assets::Water {
            water: 0,
            area: area(0, 192, 320, 64),
            catches: &[(Gain::Item(1), 1)],
            gates: &[],
        },
    ]));
    let cup = Point::new(40, 80);
    let map = MapData {
        fishing: waters,
        lying: Box::leak(Box::new([assets::Lying {
            at: cup,
            catch: Gain::Item(0),
            flag: 0,
            say: None,
        }])),
        ..crate::fixtures::drawn(&[&["~~~~~~~~~~~~~~~~~~~~"; 16]])
    };
    let mut game = crate::fixtures::game_on(map, 10, 11);
    assert!(game.pond.fish().count() > waters.len(), "no fish");
    for _ in 0..1000 {
        game.update(NONE);
        for (at, water) in game.pond.fish() {
            let area = waters[usize::from(water)].area;
            assert!(area.contains(at), "{at} out of {area:?}");
            let d = at - cup;
            let far = d.x.abs().max(d.y.abs()) >= fishing::KEEP;
            assert!(at == cup || far, "{at} by the cup");
        }
    }
}

/// No casting on ice: the water ahead frozen over, A doesn't cast.
/// Flowing water doesn't freeze.
#[test]
fn no_fishing_on_ice() {
    use crate::tests::tap;
    let mut game = by_the_water(false);
    game.inventory[assets::FISHING_ROD] = 1;
    let near = Fishing::water(&game.map, game.player.feet(), Dir::Up).unwrap();
    let at = map::tile_of(game.player.feet() + Point::new(10, -near));
    assert!(game.map.freeze(at.x, at.y), "no water to freeze at {at}");
    assert!(Fishing::water(&game.map, game.player.feet(), Dir::Up).is_none());
    tap(&mut game, A);
    assert!(game.fishing.is_none());
    let mut game = by_the_water(true);
    assert!(!game.map.freeze(at.x, at.y), "flowing water froze at {at}");
}

/// Another map comes up lit, whatever the last one's light; but out of the
/// dark, as after `(fade out)`, it fades in.
#[test]
fn a_map_fades_in_from_the_dark() {
    let mut game = open_ground();
    let warp = crate::fixtures::door(0, 0);
    game.scene_light = (4, 4);
    game.enter(&warp);
    assert_eq!(game.light(), 8);
    game.scene_light = (0, 0);
    game.enter(&warp);
    assert_eq!(game.light(), 0);
    let lights: Vec<u8> = (0..100)
        .map(|_| {
            game.update(NONE);
            game.light()
        })
        .collect();
    assert!(
        lights.is_sorted() && lights.last() == Some(&8),
        "{lights:?}"
    );
}

/// A tint comes slowly, but in the dark it's there at once: a map come
/// into at night is so from the first.
#[test]
fn a_tint_in_the_dark_is_there_at_once() {
    use crate::tests::press;
    const OPS: &[Op] = &[Op::Wait(9), Op::Tint([104, 120, 192]), Op::End];
    for light in [0, 8] {
        let mut game = starting(OPS);
        game.scene_light = (light, light);
        press(&mut game, NONE, 12);
        assert_eq!(game.weather.tinting(), light == 8);
    }
}

/// A scene's commands: the camera on someone and back to the party,
/// the screen dimmed and lit again, a flash; the party side by side,
/// then turned to one of them, who faces the leader.
#[test]
fn scene_commands() {
    use crate::tests::tap;
    static OPS: [Op; 11] = [
        Op::Camera(Some("talker")),
        Op::Fade(6),
        Op::Flash,
        Op::Say("Look!"),
        Op::Camera(None),
        Op::Fade(8),
        Op::Spread,
        Op::TurnTo(2),
        Op::Say("Hi."),
        Op::End,
        Op::End,
    ];
    let mut game = talking(&OPS);
    let _ = game.party.push(Stats::new(1));
    let _ = game.party.push(Stats::new(2));
    game.update(A);
    let mut flashed = false;
    for _ in 0..100 {
        flashed |= game.flash > 0;
        if game.dialogue.is_some() {
            break;
        }
        game.update(NONE);
    }
    assert!(game.dialogue.as_ref().is_some_and(|d| d.text == "Look!"));
    assert_eq!((game.camera_on, game.light()), (Some("talker"), 6));
    assert!(flashed, "no flash");
    let text = |game: &Game| game.dialogue.as_ref().map(|d| d.text);
    for _ in 0..100 {
        match text(&game) {
            Some("Hi.") => break,
            Some(_) => tap(&mut game, A),
            None => game.update(NONE),
        }
    }
    assert_eq!(text(&game), Some("Hi."));
    assert_eq!((game.camera_on, game.light()), (None, 8));
    // Once they stand there.
    for _ in 0..30 {
        game.update(NONE);
    }
    let to = |from: Point| Dir::towards(from, game.followers[1].pos);
    assert_eq!(game.player.dir, to(game.player.pos));
    assert_eq!(game.followers[0].dir, to(game.followers[0].pos));
    let back = Dir::towards(game.followers[1].pos, game.player.pos);
    assert_eq!(game.followers[1].dir, back);
}

/// `(spread)` and `(turn-to …)` right after it: both, turned as they'll
/// stand side by side.
#[test]
fn spread_and_turned_at_once() {
    use crate::tests::press;
    static OPS: [Op; 4] = [Op::Wait(5), Op::Spread, Op::TurnTo(2), Op::End];
    let npc = NpcDef {
        ops: &OPS,
        start: Some(0),
        talk: None,
        feet: Point::new(8, 14),
        ..NPC_MAP.npcs[0]
    };
    let mut game = roomy(9, npc, map::feet_on(Point::new(4, 4)));
    let _ = game.party.push(Stats::new(1));
    let _ = game.party.push(Stats::new(2));
    press(&mut game, NONE, 30);
    let at = game.player.px();
    let off = |i: usize| game.followers[i].px() - at;
    assert_eq!(off(0), Point::zero() - off(1), "not to both sides");
    assert_eq!(off(0).x.abs() + off(0).y.abs(), map::TILE);
    let to = Dir::towards(game.followers[0].pos, game.followers[1].pos);
    assert_eq!(game.followers[0].dir, to);
}

/// A smoke bomb from the menu, asked first, takes the party out to
/// the map's exit; where there's none, it does nothing.
#[test]
fn smoke_bombs_leave_dungeons() {
    use crate::tests::tap;
    let bomb = (assets::ITEMS.iter())
        .position(|item| item.effect == items::Effect::Flee)
        .unwrap();
    let x = Buttons { x: true, ..NONE };
    let mut game = talking(&[Op::End]);
    game.inventory[bomb] = 2;
    tap(&mut game, x);
    tap(&mut game, A);
    assert!(game.transition.is_none(), "escaped from no dungeon");
    assert_eq!(game.inventory[bomb], 2);
    tap(&mut game, x);
    tap(&mut game, x);
    let out = crate::fixtures::door(0, 0);
    let map: &'static MapData = Box::leak(Box::new(MapData {
        exit: Some(out),
        ..NPC_MAP
    }));
    let mut game = Game::with_map(Map::new(map), Point::new(40, 70));
    game.inventory[bomb] = 2;
    tap(&mut game, x);
    tap(&mut game, A);
    assert!(game.transition.is_none(), "escaped unconfirmed");
    tap(&mut game, A);
    for _ in 0..TRANSITION {
        game.update(NONE);
    }
    assert_eq!(game.map.index(), usize::from(out.map));
    assert_ne!(game.map.size_px(), Map::new(map).size_px(), "still inside");
    assert_eq!(game.inventory[bomb], 1);
}

/// `(give-cards)`: a kind's copies, the worst chosen, asked first, given
/// for its strength in Scales and a point for each level; the last
/// one's kept. B closes the Cards and the talk goes on.
#[test]
fn cards_for_scales() {
    use crate::tests::tap;
    static OPS: [Op; 3] = [Op::GiveCards, Op::Say("Thanks."), Op::End];
    let mut game = talking(&OPS);
    game.inventory[assets::CARD_CASE] = 1;
    let bear = assets::CARD_IDS.iter().position(|&c| c == "bear-card");
    let bear = bear.unwrap();
    game.cards.set(bear, 2);
    tap(&mut game, A);
    assert!(game.give.is_some(), "the Cards didn't open");
    // To the bear, its copies, the worst chosen; asked: no, then yes.
    game.give.as_mut().unwrap().grid.cursor = bear;
    for _ in 0..3 {
        tap(&mut game, A);
    }
    assert_eq!(game.cards.count(bear), 2, "given on no");
    tap(&mut game, A);
    tap(&mut game, Buttons { down: true, ..NONE });
    tap(&mut game, A);
    let scales = game.inventory[assets::SCALE];
    let strength = assets::CARDS[bear].strength;
    assert_eq!((game.cards.count(bear), scales), (1, strength));
    // The last one is kept.
    tap(&mut game, A);
    assert_eq!(game.cards.count(bear), 1, "gave the last one");
    // A card's worth its kind's strength and a point for each level.
    game.cards.add(cards::Card {
        exp: cards::LEVELS[1],
        ..cards::Card::plain(bear)
    });
    let best = game.cards.of(bear)[0];
    assert_eq!(case::worth(&game.cards, best), strength + 2);
    tap(&mut game, Buttons { b: true, ..NONE });
    assert!(game.give.is_none());
    let text = game.dialogue.as_ref().map(|d| d.text);
    assert_eq!(text, Some("Thanks."));
}

/// `(teach-monsters)`: a kind by its card, a skill by its scrolls, asked
/// first: they're gone, and the script goes on. Without enough, nothing's
/// asked. Another in its place is asked about on No. Closed, the script
/// ends.
#[test]
fn a_monster_learns_from_scrolls() {
    use crate::tests::tap;
    static OPS: [Op; 3] = [Op::TeachMonsters, Op::Say("Thanks."), Op::End];
    let down = Buttons { down: true, ..NONE };
    let b = Buttons { b: true, ..NONE };
    // Somebody, and two scrolls of what it doesn't know.
    let card = (0..assets::CARDS.len()).find(|&c| cards::callable(c));
    let card = card.unwrap();
    let kind = assets::CARDS[card].calls[0];
    let new = |&i: &usize| {
        let knows = &battle::kind_of(kind).skills;
        let lesson = assets::ITEMS[i].lesson > 0;
        lesson && skills::taught(i).is_some_and(|s| !knows.contains(&(s as u16)))
    };
    let scrolls: Vec<usize> = (0..assets::ITEMS.len()).filter(new).take(2).collect();
    let mut game = talking(&OPS);
    game.inventory[assets::CARD_CASE] = 1;
    game.cards.set(card, 1);
    tap(&mut game, A);
    assert!(game.teaching.is_some(), "the Cards didn't open");
    // None in the bag; closed, nobody says a thing.
    tap(&mut game, A);
    tap(&mut game, b);
    assert!(game.teaching.is_none() && game.dialogue.is_none());
    // One too few, then enough.
    let lesson = |i: usize| assets::ITEMS[i].lesson;
    game.inventory[scrolls[0]] = lesson(scrolls[0]) - 1;
    for _ in 0..4 {
        tap(&mut game, A);
    }
    assert_eq!(game.cards.taught(kind), None, "taught for too few");
    game.inventory[scrolls[0]] = lesson(scrolls[0]) + 1;
    tap(&mut game, A);
    tap(&mut game, A);
    assert_eq!(game.inventory[scrolls[0]], 1);
    assert_eq!(game.cards.taught(kind), skills::taught(scrolls[0]));
    assert!(game.teaching.is_none());
    tap(&mut game, NONE);
    let text = game.dialogue.as_ref().map(|d| d.text);
    assert_eq!(text, Some("Thanks."));
    // Another: No at first, as it'd forget that one, which isn't listed.
    let mut game = talking(&OPS);
    game.cards.set(card, 1);
    game.cards.teach(card, skills::taught(scrolls[0]).unwrap());
    game.inventory[scrolls[0]] = 99;
    game.inventory[scrolls[1]] = lesson(scrolls[1]);
    for _ in 0..4 {
        tap(&mut game, A);
    }
    assert_eq!(game.cards.taught(kind), skills::taught(scrolls[0]));
    tap(&mut game, A);
    tap(&mut game, down);
    tap(&mut game, A);
    assert_eq!(game.cards.taught(kind), skills::taught(scrolls[1]));
    assert_eq!(game.inventory[scrolls[1]], 0);
}

/// `(forge …)`: on the worst copy of the card to begin with, along to the
/// best, at a level for the finer weapon; that copy goes, the other weapon
/// and the gold with it.
#[test]
fn a_better_card_makes_a_finer_weapon() {
    use crate::tests::tap;
    let base = |item: &items::ItemDef| item.finer.is_some();
    let made = assets::ITEMS.iter().position(base).unwrap();
    let recipe = assets::ITEMS[made].forged.unwrap();
    let (finer, level) = assets::ITEMS[made].finer.unwrap();
    let wares: &'static [(u16, u16)] = Box::leak(Box::new([(made as u16, recipe.gold)]));
    let ops: &'static [Op] = Box::leak(Box::new([
        Op::Forge {
            wares,
            otherwise: None,
        },
        Op::Forged { free: false },
        Op::End,
    ]));
    let plain = cards::Card::plain(recipe.card);
    let best = cards::Card {
        exp: cards::LEVELS[usize::from(level) - 1],
        ..plain
    };
    let left = Buttons { left: true, ..NONE };
    let up = Buttons { up: true, ..NONE };
    for (to, got, kept) in [(NONE, made, best), (left, finer.into(), plain)] {
        let mut game = talking(ops);
        game.gold = u32::from(recipe.gold);
        game.inventory[recipe.weapon] = 1;
        for card in [plain, best] {
            game.cards.add(card);
        }
        tap(&mut game, A);
        tap(&mut game, A);
        tap(&mut game, to);
        crate::shots::shot(&mut game, &std::format!("forge-{}", assets::ITEM_IDS[got]));
        for button in [A, up, A] {
            tap(&mut game, button);
        }
        assert_eq!((game.inventory[got], game.inventory[recipe.weapon]), (1, 0));
        assert_eq!((game.cards.all.as_slice(), game.gold), (&[kept][..], 0));
    }
}

/// `(leave …)` takes anyone but the last one out of the party, gear
/// into the bag; the next one leads. `(join …)` brings them back as
/// they were.
#[test]
fn leaving_the_party_and_coming_back() {
    static OPS: [Op; 6] = [
        Op::Leave(0),
        Op::Leave(1),
        Op::Wait(10),
        Op::Join(0),
        Op::Join(1),
        Op::End,
    ];
    let map: &'static MapData = Box::leak(Box::new(MapData {
        npcs: Box::leak(Box::new([NpcDef {
            ops: &OPS,
            ..NPC_MAP.npcs[0]
        }])),
        ..NPC_MAP
    }));
    let mut game = Game::with_map(Map::new(map), Point::new(40, 38));
    game.player.dir = Dir::Up;
    game.party[0].attack = 99;
    let _ = game.party.push(Stats::new(1));
    let gear = game.party[0]
        .worn(Slot::Weapon)
        .expect("the hero comes armed");
    let had = game.inventory[gear];
    game.update(NONE);
    assert_eq!(game.followers.len(), 1);
    game.update(A);
    game.update(NONE);
    assert_eq!(game.party.len(), 1, "the hero didn't leave, or Rin did");
    assert_eq!(game.party[0].character, 1);
    let rin = assets::CHARACTERS[1].sprite;
    let leads = matches!(game.player.sprite, Sprite::Character(s) if core::ptr::eq(s, rin));
    assert!(leads, "Rin leads");
    assert_eq!(game.inventory[gear], had + 1, "his gear's gone");
    assert!(game.followers.is_empty(), "still following");
    for _ in 0..12 {
        game.update(NONE);
    }
    let party: Vec<_> = game.party.iter().map(|s| (s.character, s.attack)).collect();
    let rin = assets::CHARACTERS[1].attack;
    assert_eq!(
        party,
        [(1, rin), (0, 99)],
        "back as he was, Rin still leading"
    );
    assert_eq!(
        game.party[1].worn(Slot::Weapon),
        None,
        "his gear's in the bag"
    );
    assert!(game.bench.is_empty());
}

/// With three already, who joins waits while it's chosen who walks; the script
/// goes on after. As one leaves, who waits steps in; and who waits can leave.
#[test]
fn joining_with_no_room_and_leaving_with_some() {
    static OPS: [Op; 6] = [
        Op::Join(3),
        Op::Leave(1),
        Op::Join(1),
        Op::Leave(1),
        Op::Set(0),
        Op::End,
    ];
    let map: &'static MapData = Box::leak(Box::new(MapData {
        npcs: Box::leak(Box::new([NpcDef {
            ops: &OPS,
            ..NPC_MAP.npcs[0]
        }])),
        ..NPC_MAP
    }));
    let mut game = Game::with_map(Map::new(map), Point::new(40, 38));
    game.player.dir = Dir::Up;
    for character in [1, 2] {
        let _ = game.party.push(Stats::new(character));
    }
    let who = |all: &[Stats]| -> Vec<u16> { all.iter().map(|s| s.character).collect() };
    let b = Buttons { b: true, ..NONE };
    game.update(NONE);
    game.update(A);
    game.update(NONE);
    assert!(game.choosing.is_some());
    assert_eq!(
        (who(&game.party), who(&game.waiting)),
        (vec![0, 1, 2], vec![3])
    );
    // Everyone stays as they are: then one leaves, and comes back.
    let done = |game: &mut Game| {
        game.update(b);
        for _ in 0..100 {
            game.update(NONE);
            if game.choosing.as_ref().is_none_or(|choosing| !choosing.over) {
                return;
            }
        }
    };
    done(&mut game);
    for _ in 0..3 {
        game.update(NONE);
    }
    assert!(game.choosing.is_some() && !game.flags[0]);
    assert_eq!(
        (who(&game.party), who(&game.waiting)),
        (vec![0, 2, 3], vec![1])
    );
    assert_eq!(game.followers.len(), 2);
    done(&mut game);
    for _ in 0..3 {
        game.update(NONE);
    }
    assert!(game.choosing.is_none() && game.flags[0]);
    assert!(game.waiting.is_empty() && who(&game.bench) == [1]);
}

#[test]
fn a_talks_and_closes_the_text() {
    let mut game = game();
    game.update(A);
    assert_eq!(
        game.dialogue.as_ref().map(|d| d.text),
        Some("Hello there, traveller!")
    );
    assert_eq!(game.npcs[0].actor.dir, Dir::Down, "should face the player");
    game.update(NONE);
    game.update(A); // shows the whole text
    game.update(NONE);
    game.update(A); // closes it
    assert!(game.dialogue.is_none());
}

#[test]
fn walking_away_closes_the_text() {
    let mut game = game();
    game.update(A);
    assert!(game.dialogue.is_some());
    let start = game.player.feet();
    for _ in 0..60 {
        game.update(Buttons { down: true, ..NONE });
    }
    assert!(
        game.player.feet().y > start.y + 40,
        "the player should keep walking"
    );
    assert!(game.dialogue.is_none());
}

#[test]
fn npcs_stop_for_the_player() {
    let mut game = game();
    let start = game.npcs[1].actor.feet();
    // Stand in the walker's way.
    game.player.pos = (Point::new(8, 54) - Point::new(8, 14)) * SUBPX;
    for _ in 0..600 {
        game.update(NONE);
    }
    let walker = &game.npcs[1].actor;
    assert!(walker.feet().y > start.y, "should have walked");
    assert!(
        !overlaps(&walker.hitbox(), &game.player.hitbox()),
        "walked into the player"
    );
}

/// A song of the player's own, no song's notes, over after a pause: heard
/// by who has an `(on song else …)`, the flute put away and its grade
/// kept; with nobody to hear it, back to choosing.
#[test]
fn own_songs_heard_nearby() {
    use crate::tests::{press, tap};
    let notes = [0, 1, 2, 1, 0];
    let play = |event| {
        let mut game = alone_with(NpcDef {
            ops: &[Op::Say("Bravo!"), Op::End],
            talk: None,
            events: Box::leak(Box::new([(event, 0)])),
            ..NPC_MAP.npcs[0]
        });
        game.inventory[assets::PAN_FLUTE] = 1;
        game.flute_up(flute::Flute::new());
        for n in notes {
            let mut b = NONE;
            *[&mut b.down, &mut b.left, &mut b.right][n] = true;
            tap(&mut game, b);
        }
        press(&mut game, NONE, 200);
        game
    };
    let heard = play(crate::pastimes::SONG_ELSE);
    assert!(heard.flute.is_none(), "still up");
    assert_eq!(heard.dialogue.as_ref().map(|d| d.text), Some("Bravo!"));
    let grade = crate::melody::grade(&[0, 1, 2, 1, 0]).points();
    assert!(grade > 0 && heard.grade == grade);
    let alone = play("else");
    assert!(alone.flute.is_some() && alone.dialogue.is_none());
}

/// A place, a rectangle nobody sees with nothing to talk to or bump into:
/// walked on, and it knows when the leader stands on it.
#[test]
fn a_place_is_walked_on() {
    use crate::tests::press;
    let mut game = alone_with(NpcDef {
        sprite: Sprite::Hidden(Size::new(16, 16)),
        ops: &[
            Op::JumpIfOn {
                value: false,
                target: 2,
            },
            Op::Say("On it."),
            Op::End,
        ],
        talk: None,
        events: &[("ask", 0)],
        ..NPC_MAP.npcs[0]
    });
    game.npcs[0].trigger("ask");
    press(&mut game, NONE, 5);
    assert!(game.dialogue.is_none(), "beside it");
    let at = game.npcs[0].actor.hitbox().center();
    let way = Dir::towards(game.player.feet(), at);
    let mut walk = NONE;
    match way {
        Dir::Up => walk.up = true,
        Dir::Down => walk.down = true,
        Dir::Left => walk.left = true,
        Dir::Right => walk.right = true,
    }
    for _ in 0..60 {
        if game.npcs[0].actor.hitbox().contains(game.player.feet()) {
            break;
        }
        press(&mut game, walk, 1);
    }
    game.npcs[0].trigger("ask");
    press(&mut game, NONE, 5);
    assert!(game.dialogue.is_some(), "in the way");
}

/// The party rides a raft over water nobody walks on: where it goes they
/// go, with no steps of their own, no bag, and X doing what it offers. Off
/// to another map and back, they're in it again, and it goes on from where
/// it was; out of it, they walk.
#[test]
fn riding() {
    use crate::{
        fixtures::{door, drawn, leak, on, room},
        tests::{press, tap},
    };
    static OPS: [Op; 6] = [
        Op::Ride(Some("raft"), false),
        Op::Walk(Dir::Right, 3),
        Op::Ride(None, false),
        Op::End,
        // What X does.
        Op::Say("Splash!"),
        Op::End,
    ];
    let raft = NpcDef {
        name: "raft",
        sprite: Sprite::Character(NINJA),
        feet: on(1, 1),
        ops: &OPS,
        start: Some(0),
        talk: Some(4),
        a: "DIVE",
        ..NpcDef::PROBE
    };
    let lake: &'static MapData = leak(MapData {
        npcs: leak([raft]),
        ..drawn(&[&["......", "######", "......"]])
    });
    let bank = Warp {
        to: on(0, 2),
        ..door(0, 0)
    };
    let right = Buttons {
        right: true,
        ..NONE
    };
    let mut game = room();
    let _ = game.party.push(Stats::new(1));
    game.arrive(Map::new(lake), &bank);
    assert_eq!(game.riding(), Some(0));
    press(&mut game, right, 40);
    assert_eq!((game.hints.a, game.hints.x), (None, Some("DIVE")));
    tap(&mut game, Buttons { x: true, ..NONE });
    assert!(game.menu.is_none(), "the bag's up");
    assert!(game.dialogue.take().is_some(), "X did nothing");
    let there = game.player.pos;
    assert_eq!(there, game.npcs[0].actor.pos);
    assert!(there.x > Actor::pos_for(on(1, 1)).x, "it's still there");
    // Elsewhere, on foot.
    let field = drawn(&[&["......", "......", "......"]]);
    game.arrive(Map::new(leak(field)), &bank);
    assert_eq!(game.riding(), None);
    press(&mut game, right, 5);
    assert_ne!(game.player.pos, Actor::pos_for(on(0, 2)), "stuck");
    // Back: it hasn't gone on without them, but for the tick they come in.
    game.arrive(Map::new(lake), &bank);
    assert_eq!(game.riding(), Some(0));
    assert!((0..SUBPX).contains(&(game.player.pos.x - there.x)));
    press(&mut game, NONE, 200);
    assert_eq!(game.riding(), None);
    assert_eq!(game.player.pos, Actor::pos_for(on(4, 1)));
}

/// Steered, the raft goes where the player has it go, but only where
/// there's water: up to the bank, and up to a jetty, which A works from
/// near it, whichever way the raft's headed.
#[test]
fn steering() {
    use crate::fixtures::{TEST_WARPS, drawn, leak, on, room};
    use crate::tests::{press, tap};
    static RIDE: [Op; 2] = [Op::Ride(Some("raft"), true), Op::End];
    // Out, and off to another map in the same go.
    static LAND: [Op; 3] = [Op::Ride(None, false), Op::Warp(PLACE), Op::End];
    let raft = NpcDef {
        name: "raft",
        sprite: Sprite::Character(NINJA),
        feet: on(1, 1),
        ops: &RIDE,
        start: Some(0),
        ..NpcDef::PROBE
    };
    let jetty = NpcDef {
        name: "jetty",
        sprite: Sprite::Hidden(Size::new(16, 16)),
        feet: on(6, 1),
        ops: &LAND,
        talk: Some(0),
        a: "LAND",
        ..NpcDef::PROBE
    };
    let mut game = room();
    let lake = MapData {
        npcs: leak([raft, jetty]),
        ..drawn(&[&["........", ".~~~~~~.", ".~~~~~~.", "........"]])
    };
    let bank = Warp {
        to: on(0, 0),
        ..crate::fixtures::door(0, 0)
    };
    game.arrive(Map::new(leak(lake)), &bank);
    let go = |x: i32, y: i32| Buttons {
        right: x > 0,
        left: x < 0,
        down: y > 0,
        up: y < 0,
        ..NONE
    };
    let water = Rectangle::new(on(1, 1) - Point::new(8, 14), Size::new(96, 32));
    for (x, y) in [(-1, 0), (0, 1), (1, 0), (1, 1), (0, -1), (-1, -1)] {
        press(&mut game, go(x, y), 120);
        let raft = game.npcs[0].actor;
        assert!(water.contains(raft.hitbox().top_left), "aground");
        assert!(water.contains(raft.hitbox().bottom_right().unwrap()));
        assert_eq!(game.player.pos, raft.pos);
        assert_eq!(game.riding(), Some(0));
    }
    tap(&mut game, A);
    assert_eq!(game.riding(), Some(0), "landed on the bank");
    press(&mut game, go(1, 0), 120);
    press(&mut game, go(0, 1), 1);
    assert_eq!(game.player.dir, Dir::Down);
    assert_eq!(game.hints.a, Some("LAND"));
    tap(&mut game, A);
    assert_eq!(game.riding(), Some(0), "in the water as the picture fades");
    press(&mut game, NONE, TRANSITION.into());
    assert_eq!(game.map.index(), usize::from(TEST_WARPS[0].map));
    assert_eq!(game.riding(), None);
    assert!(game.ride.is_none(), "it's waiting for them");
}

/// What they steer waits where they left it, in a save made inside too.
#[test]
fn a_save_keeps_where_the_ship_is() {
    use crate::tests::press;
    // Any that's steered, on the game's own maps, as saves know only those.
    let steered = |def: &NpcDef| {
        let gets_in = |op: &Op| matches!(op, Op::Ride(Some(name), true) if *name == def.name);
        def.ops.iter().any(gets_in)
    };
    let (map, def) = (assets::MAPS.iter().enumerate())
        .find_map(|(n, map)| Some((n, map.npcs.iter().find(|def| steered(def))?)))
        .expect("nothing to steer");
    let to = |map: usize| Warp {
        map: map as u8,
        ..*(assets::MAPS.iter().flat_map(|map| map.warps))
            .find(|way| usize::from(way.map) == map)
            .expect("no way there")
    };
    let inside = to((map + 1) % assets::MAPS.len());
    let mut game = Game::new();
    game.enter(&to(map));
    game.board(Some((def.name, true)));
    let port = game.player.px();
    let ways = [Dir::Down, Dir::Up, Dir::Left, Dir::Right].map(|dir| Buttons {
        down: dir == Dir::Down,
        up: dir == Dir::Up,
        left: dir == Dir::Left,
        right: dir == Dir::Right,
        ..NONE
    });
    ways.iter().for_each(|&way| press(&mut game, way, 50));
    let out = (game.player.px(), game.player.dir);
    assert_ne!(out.0, port);
    game.enter(&inside);
    game.save_to(0);
    let (_, bytes) = game.take_save().unwrap();
    let mut game = Game::resume(&bytes).unwrap();
    assert!(game.riding().is_none());
    game.enter(&to(map));
    press(&mut game, NONE, 5);
    assert!(game.steering());
    assert_eq!((game.player.px(), game.player.dir), out);
}

/// What they get into as they come is there by what the map's `init` has just
/// set, and stays, whatever becomes of that; what else goes by it doesn't.
#[test]
fn a_ride_is_there_by_the_maps_init() {
    use crate::fixtures::{drawn, leak, on, room};
    use crate::tests::press;
    static INIT: [Op; 2] = [Op::Set(0), Op::End];
    static RIDE: [Op; 4] = [
        Op::Ride(Some("raft"), true),
        Op::Wait(5),
        Op::Clear(0),
        Op::End,
    ];
    let init = NpcDef {
        name: ":init",
        sprite: Sprite::Hidden(Size::zero()),
        feet: Point::new(-64, -64),
        ops: &INIT,
        start: Some(0),
        ..NpcDef::PROBE
    };
    let raft = NpcDef {
        name: "raft",
        sprite: Sprite::Character(NINJA),
        feet: on(1, 1),
        ops: &RIDE,
        start: Some(0),
        when: Some(0),
        ..NpcDef::PROBE
    };
    let other = NpcDef {
        name: "other",
        feet: on(4, 1),
        ops: &[],
        start: None,
        when: None,
        unless: Some(0),
        ..raft
    };
    let mut game = room();
    let lake = MapData {
        npcs: leak([init, raft, other]),
        ..drawn(&[&["......", "######", "......"]])
    };
    let bank = Warp {
        to: on(0, 0),
        ..crate::fixtures::door(0, 0)
    };
    game.arrive(Map::new(leak(lake)), &bank);
    press(&mut game, NONE, 3);
    let there = |game: &Game| [1, 2].map(|n| game.npcs[n].present());
    assert_eq!((game.riding(), there(&game)), (Some(1), [true, false]));
    press(&mut game, NONE, 10);
    assert_eq!((game.flags[0], there(&game)), (false, [true, true]));
}

/// A shop's `(some n …)`: so many of them, the same all day, after its usual
/// ones; others another day, and each of them on some day.
#[test]
fn a_shop_has_some_of_a_list() {
    use crate::npc::{Shop, Wares};
    let of: Vec<(u16, u16)> = (10..22).map(|i| (i, 5)).collect();
    let day = |seed: u32| {
        let shop = Shop::Gold(Wares::new(&[(1, 2), (3, 4)]).with_some(4, &of, seed), 0);
        shop.wares().to_vec()
    };
    let mut seen = std::collections::BTreeSet::new();
    for seed in 1..60 {
        let wares = day(seed);
        assert_eq!(wares, day(seed), "not the same all day");
        assert_eq!(wares[..2], [(1, 2), (3, 4)]);
        assert_eq!(wares.len(), 6);
        let some = &wares[2..];
        assert!(some.is_sorted() && some.iter().all(|ware| of.contains(ware)));
        seen.extend(some.iter().copied());
    }
    assert_eq!(seen.len(), of.len(), "some never sold");
}

/// A song that brings someone: they come beside the leader, not into a wall,
/// do what they do, and go. Whoever a song brings is there to bring.
#[test]
fn a_song_brings_someone() {
    use crate::flute::OnMap;
    let brings = |s: &usize| matches!(assets::SONGS[*s].map, Some(OnMap::Visit { .. }));
    for song in (0..assets::SONGS.len()).filter(brings) {
        let Some(OnMap::Visit { map, who }) = assets::SONGS[song].map else {
            continue;
        };
        let at = assets::MAPS.iter().find(|m| m.id == map).expect(map);
        let def = at.npcs.iter().find(|n| n.name == who).expect(who);
        let comes = def.events.iter().any(|&(event, _)| event == defs::VISIT);
        assert!(comes, "{who} has no (on event visit …)");
        // Up against the wall above.
        let mut game = crate::fixtures::room();
        let before = game.npcs.len();
        for _ in 0..400 {
            game.update(Buttons {
                up: true,
                ..Buttons::default()
            });
        }
        game.sing(song);
        assert_eq!(game.npcs.len(), before + 1, "nobody came");
        let guest = game.npcs.last().unwrap();
        let (body, leader) = (guest.actor.hitbox(), game.player.hitbox());
        assert!(
            !game.map.is_blocked(&body, 0) && !overlaps(&body, &leader),
            "{body:?} by {leader:?}"
        );
        let way = guest.actor.feet() - game.player.feet();
        assert_eq!(way.x.abs() + way.y.abs(), map::TILE, "not beside them");
        // Played again, nobody else.
        game.sing(song);
        assert_eq!(game.npcs.len(), before + 1);
    }
}
