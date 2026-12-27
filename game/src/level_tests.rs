//! Tests of height levels: a bridge and what's under it.

use super::*;
use crate::assets::{Level, MapData, Zone};
use crate::fixtures::BARE;
use crate::walking::SPEED;

// 5×5 tiles: a wall across row 2 on level 0, a bridge over it in column 2
// on level 1 with railings in columns 1 and 3, zones at the bridge ends.
#[rustfmt::skip]
static GROUND: [u8; 25] = [
    0, 0, 0, 0, 0,
    0, 0, 0, 0, 0,
    1, 1, 1, 1, 1,
    0, 0, 0, 0, 0,
    0, 0, 0, 0, 0,
];
#[rustfmt::skip]
static BRIDGE: [u8; 25] = [
    0, 0, 0, 0, 0,
    0, 1, 0, 1, 0,
    0, 1, 0, 1, 0,
    0, 1, 0, 1, 0,
    0, 0, 0, 0, 0,
];

const fn zone(row: i32, level: u8) -> Zone {
    let area = Rectangle::new(Point::new(32, row * 16), Size::new(16, 16));
    Zone { area, level }
}

static BRIDGE_MAP: MapData = MapData {
    width: 5,
    height: 5,
    levels: &[
        Level {
            layers: &[],
            collision: &GROUND,
            ground: 0,
            shade: &[],
        },
        Level {
            layers: &[],
            collision: &BRIDGE,
            ground: 0,
            shade: &[],
        },
    ],
    zones: &[zone(0, 0), zone(1, 1), zone(3, 1), zone(4, 0)],
    ..BARE
};

fn walk(actor: &mut Actor, map: &Map, delta: Point, ticks: u32) {
    for _ in 0..ticks {
        let level = actor.level;
        actor.move_by(map, delta * SPEED, |area| map.is_blocked(area, level));
    }
}

fn player(map: &Map, feet: Point) -> Actor {
    Actor::new(Sprite::Character(NINJA), map, feet, 0, Dir::Down)
}

#[test]
fn bridge_can_be_crossed_on_top() {
    let map = Map::new(&BRIDGE_MAP);
    let mut player = player(&map, Point::new(40, 14));
    assert_eq!(player.level, 0);
    walk(&mut player, &map, Point::new(0, 1), 64);
    assert_eq!(player.feet().y / 16, 4, "didn't cross the bridge");
    assert_eq!(player.level, 0);
}

#[test]
fn wall_blocks_next_to_the_bridge() {
    let map = Map::new(&BRIDGE_MAP);
    let mut player = player(&map, Point::new(8, 14));
    walk(&mut player, &map, Point::new(0, 1), 64);
    assert!(player.feet().y < 32, "walked through the wall");
}

#[test]
fn entering_the_bridge_from_the_side_does_not_get_stuck() {
    // Walk left into the end of the bridge from beside it, where the
    // railing is on level 1.
    let map = Map::new(&BRIDGE_MAP);
    let mut player = player(&map, Point::new(56, 22));
    walk(&mut player, &map, Point::new(-1, 0), 20);
    assert!(player.feet().x <= 42, "stuck at x = {}", player.feet().x);
    assert_eq!(player.level, 1);
    let y = player.feet().y;
    walk(&mut player, &map, Point::new(0, 1), 20);
    assert!(player.feet().y > y, "can't walk onto the bridge");
}

#[test]
fn railings_block_on_the_bridge() {
    let map = Map::new(&BRIDGE_MAP);
    let mut player = player(&map, Point::new(40, 14));
    walk(&mut player, &map, Point::new(0, 1), 24);
    assert_eq!(player.level, 1);
    walk(&mut player, &map, Point::new(-1, 0), 32);
    assert_eq!(player.feet().x / 16, 2, "fell off the bridge");
}

// A bridge over a path as well, down from row 1 to 4: on level 0 the walls
// of the river, and of its ends, only the path in row 2 open below it.
#[rustfmt::skip]
static PATH: [u8; 30] = [
    0, 0, 0, 0, 0,
    1, 1, 1, 1, 1,
    0, 0, 0, 0, 0,
    1, 1, 1, 1, 1,
    1, 1, 1, 1, 1,
    0, 0, 0, 0, 0,
];
#[rustfmt::skip]
static OVER_PATH: [u8; 30] = [
    0, 0, 0, 0, 0,
    0, 1, 0, 1, 0,
    0, 1, 0, 1, 0,
    0, 1, 0, 1, 0,
    0, 1, 0, 1, 0,
    0, 0, 0, 0, 0,
];

/// The zone where one stepping on the bridge is on it, `y` to `end`, or
/// off it, a tile wider on each side.
const fn end(y: i32, end: i32, level: u8) -> Zone {
    let (x, width) = if level == 1 { (32, 16) } else { (16, 48) };
    let area = Rectangle::new(Point::new(x, y), Size::new(width, (end - y) as u32));
    Zone { area, level }
}

static PATH_MAP: MapData = MapData {
    width: 5,
    height: 6,
    levels: &[
        Level {
            layers: &[],
            collision: &PATH,
            ground: 0,
            shade: &[],
        },
        Level {
            layers: &[],
            collision: &OVER_PATH,
            ground: 0,
            shade: &[],
        },
    ],
    // Onto it from half a tile before it, where they overlap.
    zones: &[end(0, 16, 0), end(8, 32, 1), end(64, 88, 1), end(80, 96, 0)],
    ..BARE
};

/// Whoever walks under a bridge stays there: they can't step up through
/// its end. Those before it can, and over it, and past its ends.
#[test]
fn nobody_steps_onto_a_bridge_from_below_it() {
    let map = Map::new(&PATH_MAP);
    let mut below = player(&map, Point::new(40, 40));
    walk(&mut below, &map, Point::new(0, -1), 64);
    assert_eq!((below.feet().y / 16, below.level), (2, 0), "stepped up");

    let mut over = player(&map, Point::new(40, 8));
    walk(&mut over, &map, Point::new(0, 1), 24);
    assert_eq!(over.level, 1, "not on the bridge");
    walk(&mut over, &map, Point::new(0, 1), 64);
    assert_eq!((over.feet().y / 16, over.level), (5, 0), "not across");

    // Along the river, brushing the bridge's end, and off to the side.
    let mut past = player(&map, Point::new(8, 12));
    walk(&mut past, &map, Point::new(0, 1), 8);
    let y = past.feet().y;
    walk(&mut past, &map, Point::new(1, 0), 128);
    assert_eq!(past.feet().y, y);
    assert_eq!((past.feet().x / 16, past.level), (4, 0), "not past it");
}
