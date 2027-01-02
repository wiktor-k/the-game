//! Small maps made for tests, drawn in letters, and monsters, in
//! `fixtures/monsters.lisp`, one thing each: the game's own can change
//! without them.

use std::sync::LazyLock;

use embedded_graphics::{pixelcolor::Rgb565, prelude::*, primitives::Rectangle};

use crate::{
    Game,
    assets::{self, Level, MONSTERS, MapData, Warp},
    battle::MonsterDef,
    flow::WATER,
    map::{Map, TILE},
};

/// An empty map to make others from, `..BARE`.
pub(crate) const BARE: MapData = MapData {
    width: 0,
    height: 0,
    levels: &[],
    gates: &[],
    above: &[],
    clear: 0,
    zones: &[],
    fishing: &[],
    lying: &[],
    forage: &[],
    ambients: &[],
    flowing: &[],
    winds: &[],
    plates: &[],
    hints: &[],
    ice: &[],
    gaps: &[],
    mirrors: &[],
    warps: &[],
    npcs: &[],
    birds: &[],
    leaves: 0,
    clouds: 0,
    rain: false,
    snow: false,
    far: false,
    overworld: false,
    played_as: None,
    faded: false,
    announced: false,
    dark: 0,
    patches: &[],
    stands: &[],
    lit: None,
    torches: &[],
    grown: false,
    music: None,
    music_volume: 255,
    exit: None,
    id: "test",
    name: "Test",
};

/// Kept till the tests are done.
pub(crate) fn leak<T>(value: T) -> &'static T {
    Box::leak(Box::new(value))
}

/// A level drawn a string a row, a letter a tile: `#` is a wall, `~` still
/// water, no walking there, `%` poison, `=` something drawn to walk on, and
/// `.` nothing.
fn level(rows: &[&str]) -> Level {
    let plain = |color: fn(Rgb565) -> bool| {
        let all = |t: &u16| {
            let mut pixels = tile(0, 0).points().map(|p| assets::tile_pixel(*t, p, 0));
            pixels.all(|pixel| pixel.is_some_and(color))
        };
        let mut tiles = (1..u16::MAX).filter(|&t| assets::frozen(t).is_some());
        tiles.find(all).expect("none of it in the tiles")
    };
    let (water, poison) = (plain(|color| color == WATER), plain(crate::poison::is));
    let cells = || rows.iter().flat_map(|row| row.chars());
    let layer: Vec<u16> = cells()
        .map(|c| match c {
            '~' => water,
            '%' => poison,
            '=' | '#' => 1,
            _ => 0,
        })
        .collect();
    let collision: Vec<u8> = cells().map(|c| u8::from(matches!(c, '#' | '~'))).collect();
    Level {
        layers: leak([&*layer.leak()]),
        collision: collision.leak(),
        ground: 1,
        shade: &[],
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
/// party walks as it is and there's music.
pub(crate) fn door(x: i32, y: i32) -> Warp {
    let plain = |m: &&MapData| m.played_as.is_none() && !m.overworld && m.music.is_some();
    let out = assets::MAPS.iter().position(plain);
    Warp {
        area: tile(x, y),
        map: out.expect("a map to walk") as u8,
        to: on(2, 2),
        facing: None,
        secret: false,
        visited: None,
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

/// Places for the tests' scripts, numbered from `SCRIPT_WARPS.len()`.
pub(crate) static TEST_WARPS: [Warp; 1] = [Warp {
    area: Rectangle::new(Point::zero(), Size::zero()),
    map: 0,
    to: Point::new(5 * TILE + 8, TILE + 14),
    facing: Some(crate::actor::Dir::Up),
    secret: false,
    visited: None,
}];

/// The tests' monsters, numbered from `MONSTERS.len()`, see
/// [`crate::battle::kind_of`].
pub(crate) static TEST_MONSTERS: LazyLock<Vec<MonsterDef>> = LazyLock::new(test_monsters);

/// The number of the tests' monster of this name.
pub(crate) fn monster(name: &str) -> u16 {
    let n = TEST_MONSTERS.iter().position(|m| m.name == name);
    let n = n.unwrap_or_else(|| panic!("no {name} in fixtures/monsters.lisp"));
    (MONSTERS.len() + n) as u16
}

/// Reads `fixtures/monsters.lisp`, after the game's own so both are
/// numbered as one list, with the game's items, skills and the rest for
/// what they name.
fn test_monsters() -> Vec<MonsterDef> {
    let mut items = script::items(include_str!("../items.lisp")).unwrap();
    let skills = script::skills(include_str!("../skills.lisp")).unwrap();
    script::burn_in(&mut items, &skills).unwrap();
    let anims = script::anims(include_str!("../anims.lisp")).unwrap();
    let defs = script::Defs {
        items: &items,
        skills: &skills,
        cards: &script::cards(include_str!("../cards.lisp")).unwrap(),
        characters: &script::characters(include_str!("../party.lisp")).unwrap(),
        sounds: &script::sounds(),
        songs: &script::songs(include_str!("../songs.lisp")).unwrap(),
        ..script::Defs::default()
    };
    let list = [
        include_str!("../monsters.lisp"),
        include_str!("fixtures/monsters.lisp"),
    ];
    let all = script::monsters(&list.concat(), &mut script::Flags::default(), defs)
        .unwrap_or_else(|e| panic!("fixtures/monsters.lisp, after monsters.lisp: {e}"));
    let kind = |id: &str| all.iter().position(|m| m.id == id).unwrap() as u16;
    let item = |id: &str| items.iter().position(|i| i.id == id).unwrap() as u16;
    let anim = |name: &Option<String>, usual| match name {
        Some(name) => anims.named(name).unwrap(),
        None => usual,
    };
    let section = |at: Option<usize>| at.map(|at| at as u16);
    let flinching = MONSTERS.iter().find(|m| m.flinch.is_some());
    (all[MONSTERS.len()..].iter().enumerate())
        .map(|(n, m)| {
            let strike = anim(&m.anim, anims.named("claw").unwrap());
            let script = &m.script;
            let handled = script.items.iter().map(|(id, at)| (item(id), *at as u16));
            MonsterDef {
                name: leak(m.name.clone()),
                about: "",
                hp: m.hp,
                attack: m.attack,
                mp: m.mp,
                defense: m.defense,
                speed: m.speed,
                luck: m.luck,
                ap: m.ap,
                gold: m.gold,
                // Another than the usual, whichever.
                music: m.music.as_ref().map(|_| assets::BATTLE_MUSIC + 1),
                boss: m.boss,
                element: m.element,
                affinity: m.affinity,
                no_status: m.no_status,
                inflicts: m.inflicts,
                timed: m.timed,
                // Each its own look, whosever; a boss's with frames of
                // being hit.
                sprite: MONSTERS[n].sprite,
                flinch: flinching.filter(|_| m.boss).and_then(|m| m.flinch),
                raise: None,
                strike: None,
                anim: strike,
                drain_anim: anim(&m.drain_anim, strike),
                sap_anim: anim(&m.sap_anim, anims.named("ice").unwrap()),
                rare: m.rare.as_ref().map(|(id, chance)| (kind(id), *chance)),
                points: (m.points.iter())
                    .map(|(id, secret)| (kind(id), *secret))
                    .collect::<Vec<_>>()
                    .leak(),
                items: handled.collect::<Vec<_>>().leak(),
                // What it may drop, rarest first.
                steals: {
                    let drops = script.ops.iter().filter_map(|op| match *op {
                        defs::Op::Drop {
                            item,
                            chance: n @ ..100,
                        } => Some((item, n)),
                        _ => None,
                    });
                    let mut drops: Vec<(u16, u8)> = drops.collect();
                    drops.sort_by_key(|&(_, chance)| chance);
                    drops.leak()
                },
                card: script.ops.iter().find_map(|op| match *op {
                    defs::Op::DropCard { card, .. } => Some(card),
                    _ => None,
                }),
                skills: m.skills(&skills).leak(),
                ops: script.ops.clone().leak(),
                turn: section(script.turn),
                attacked: section(script.attacked),
                hit: section(script.hit),
                elements: script.elements.map(section),
                hurt: section(script.hurt),
                dead: section(script.dead),
            }
        })
        .collect()
}
