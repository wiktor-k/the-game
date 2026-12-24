//! Small maps made for tests, drawn in letters, one thing each: the game's
//! own can change without them.

use embedded_graphics::{prelude::*, primitives::Rectangle};

use crate::{
    Game,
    assets::{self, Level, MapData, Warp},
    map::{Map, TILE},
};

/// An empty map to make others from, `..BARE`.
pub(crate) const BARE: MapData = MapData {
    width: 0,
    height: 0,
    levels: &[],
    above: &[],
    zones: &[],
    fishing: &[],
    lying: &[],
    flowing: &[],
    plates: &[],
    ice: &[],
    gaps: &[],
    warps: &[],
    npcs: &[],
    birds: &[],
    leaves: 0,
    clouds: 0,
    rain: false,
    snow: false,
    overworld: false,
    played_as: None,
    faded: false,
    announced: false,
    dark: false,
    torches: &[],
    music: None,
    exit: None,
    id: "test",
    name: "Test",
};

/// Kept till the tests are done.
pub(crate) fn leak<T>(value: T) -> &'static T {
    Box::leak(Box::new(value))
}

/// A level drawn a string a row, a letter a tile: `#` is a wall, `~` still
/// water, no walking there, `=` something drawn to walk on, and `.`
/// nothing.
fn level(rows: &[&str]) -> Level {
    let water = (1..u16::MAX)
        .find(|&t| assets::frozen(t).is_some())
        .expect("no water in the tiles");
    let cells = || rows.iter().flat_map(|row| row.chars());
    let layer: Vec<u16> = cells()
        .map(|c| match c {
            '~' => water,
            '=' | '#' => 1,
            _ => 0,
        })
        .collect();
    let collision: Vec<u8> = cells().map(|c| u8::from(matches!(c, '#' | '~'))).collect();
    Level {
        layers: leak([&*layer.leak()]),
        collision: collision.leak(),
        ground: 1,
    }
}

/// A map drawn a string a row, see [`level`]: the ground, then the levels
/// over it.
pub(crate) fn drawn(levels: &[&[&str]]) -> MapData {
    let (width, height) = (levels[0][0].len() as u32, levels[0].len() as u32);
    for rows in levels {
        assert_eq!(rows.len(), height as usize, "a level not as tall");
        assert!(rows.iter().all(|row| row.len() == width as usize));
    }
    let levels: Vec<Level> = levels.iter().map(|rows| level(rows)).collect();
    MapData {
        width,
        height,
        levels: levels.leak(),
        ..BARE
    }
}

/// The middle of the bottom of tile (`x`, `y`): where feet are.
pub(crate) fn on(x: i32, y: i32) -> Point {
    Point::new(x, y) * TILE + Point::new(8, 14)
}

/// Tile (`x`, `y`).
pub(crate) fn tile(x: i32, y: i32) -> Rectangle {
    Rectangle::new(Point::new(x, y) * TILE, Size::new(16, 16))
}

/// A door on tile (`x`, `y`), out to one of the game's maps, any where the
/// party walks as it is.
pub(crate) fn door(x: i32, y: i32) -> Warp {
    let plain = |m: &&MapData| m.played_as.is_none() && !m.overworld;
    let out = assets::MAPS.iter().position(plain);
    Warp {
        area: tile(x, y),
        map: out.expect("a map to walk") as u8,
        to: on(2, 2),
        facing: None,
        secret: false,
    }
}

/// A game on `map`, the leader on tile (`x`, `y`).
pub(crate) fn game_on(map: MapData, x: i32, y: i32) -> Game {
    Game::with_map(Map::new(leak(map)), on(x, y))
}

/// A room of ten by ten tiles, a wall round it, the leader in the middle.
pub(crate) fn room() -> Game {
    const WALL: &str = "##########";
    const FLOOR: &str = "#........#";
    let rows = [
        WALL, FLOOR, FLOOR, FLOOR, FLOOR, FLOOR, FLOOR, FLOOR, FLOOR, WALL,
    ];
    game_on(drawn(&[&rows]), 5, 5)
}
