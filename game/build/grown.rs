//! What caves grown on the way in are painted with, see the game's
//! `grown.rs`: the tiles the caves painted in Tiled are.

use super::*;

/// How wide and how high a map that's grown may be: at least two corridors
/// fit, at most the four there's room for.
const WIDE: std::ops::RangeInclusive<u32> = 30..=48;
const HIGH: std::ops::RangeInclusive<u32> = 22..=48;

/// That a map that's grown can be: its size, and what's put where the party
/// comes in and goes on.
pub fn check(map: &MapParts) -> Result<(), String> {
    if !WIDE.contains(&map.width) || !HIGH.contains(&map.height) {
        return Err(format!("grown, it must be {WIDE:?} wide and {HIGH:?} high"));
    }
    for name in ["way-in", "way-on"] {
        if !map.names.iter().any(|n| n == name) {
            return Err(format!("grown, it needs an object named {name}"));
        }
    }
    Ok(())
}

/// The game's `MINE`, a `Look`, and `GROWN_CELLS`, how many tiles the
/// biggest of the `maps` that are grown has.
pub fn code(maps: &[MapParts], ctx: &mut Context) -> String {
    let cells = maps.iter().filter(|map| map.grown);
    let cells = cells.map(|map| map.width * map.height).max().unwrap_or(0);
    let mut tiles = |set: &str, at: &[(u32, u32)]| -> Vec<u16> {
        let path = format!("maps/tilesets/{set}.tsx");
        let set = tiled::Loader::new().load_tsx_tileset(&path);
        let set = set.unwrap_or_else(|e| panic!("{path}: {e}"));
        let add = |&(x, y): &(u32, u32)| {
            let id = y * set.columns + x;
            (ctx.atlas).add(&set, id, Turn::default(), &mut ctx.images)
        };
        at.iter().map(add).collect()
    };
    let floor = tiles("interior-floor", &[(12, 14), (13, 13), (12, 13), (13, 14)]);
    let rock = tiles("wall-simple", &[(0, 5)])[0];
    let wall = [5, 7].map(|y| tiles("relief", &[4, 10, 5, 9, 6, 8].map(|x| (x, y))));
    let ledge = [5, 6, 7].map(|y| tiles("relief", &[0, 1, 2, 3].map(|x| (x, y))));
    let corners = tiles("relief", &[(0, 8), (1, 8)]);
    let notch = tiles("relief", &[(5, 9), (2, 7), (4, 9)]);
    let ladder = tiles("relief-detail", &[(3, 3), (3, 4), (3, 5)]);
    let bridge = [12, 13, 14].map(|y| tiles("water", &[(0, y), (2, y)]));
    let pebbles = tiles("relief-detail", &[(0, 3), (0, 5)]);
    let stump = tiles("nature", &[(15, 9)])[0];
    let pool = [0, 1, 2].map(|y| tiles("pool", &[(0, y), (1, y), (2, y)]));
    let shade: Vec<u16> = (0..8).map(|casts| ctx.shade(shape(casts))).collect();
    format!(
        "/// Tiles of the biggest map that's grown.\npub const GROWN_CELLS: usize = {cells};\n\
         pub static MINE: Look = Look {{ floor: {floor:?}, rock: {rock}, wall: {wall:?}, \
         ledge: {ledge:?}, corners: {corners:?}, notch: {notch:?}, ladder: {ladder:?}, \
         bridge: {bridge:?}, pebbles: {pebbles:?}, stump: {stump}, pool: {pool:?}, shade: {shade:?} }};\n"
    )
}

/// The shade on a tile of the ground from what stands beside it: above it,
/// 1, left of it, 2, and above left, 4.
fn shape(casts: u32) -> [u16; 16] {
    let dark = |x: i32, y: i32| {
        (1..=shade::REACH as i32).any(|n| {
            casts
                & match (x < n, y < n) {
                    (false, false) => 0,
                    (false, true) => 1,
                    (true, false) => 2,
                    (true, true) => 4,
                }
                != 0
        })
    };
    std::array::from_fn(|y| (0..16).fold(0, |row, x| row << 1 | u16::from(dark(x, y as i32))))
}
