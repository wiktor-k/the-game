//! Tests of height levels: a bridge and what's under it.

use super::*;
use crate::assets::{Level, MapData, Zone};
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
        },
        Level {
            layers: &[],
            collision: &BRIDGE,
            ground: 0,
        },
    ],
    above: &[],
    zones: &[zone(0, 0), zone(1, 1), zone(3, 1), zone(4, 0)],
    fishing: &[],
    lying: &[],
    flowing: &[],
    plates: &[],
    gaps: &[],
    warps: &[],
    music: None,
    exit: None,
    id: "test",
    name: "Test",
    npcs: &[],
    birds: &[],
    leaves: 0,
    clouds: 0,
    rain: false,
    overworld: false,
    dark: false,
    torches: &[],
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
