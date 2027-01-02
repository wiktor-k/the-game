//! The shortest way there, tile by tile, around what's in the way: for
//! scripts' `(walk-to …)` and `(lead …)`, and for their tests.

use embedded_graphics::{prelude::*, primitives::Rectangle};

use crate::{
    actor::{Actor, Dir},
    assets::MAX_CELLS,
    map::{Map, TILE, tile_of},
};

/// The height levels told apart, 0 and 1.
const LEVELS: usize = 2;
/// The most places on the edge of what's been looked at, at a time.
const EDGE: usize = 2048;
/// The most tiles a way has.
pub const LONGEST: usize = 256;
pub type Way = heapless::Vec<Point, LONGEST>;

/// Where feet stand in the middle of `tile`.
pub fn middle(tile: Point) -> Point {
    tile * TILE + Point::new(8, 14)
}

const DIRS: [Dir; 4] = [Dir::Up, Dir::Down, Dir::Left, Dir::Right];

/// Where `actor` goes next on the shortest way to `to` on `map`, in
/// sub-pixels: from the middle of a tile to the next one's, out of the way
/// of the map's walls and what `taken` says is there, on a level.
pub fn next(
    map: &Map,
    actor: &Actor,
    to: Point,
    taken: impl Fn(&Rectangle, u8) -> bool,
) -> Option<Point> {
    let open = |level: u8, tile: Point| {
        let feet = middle(tile);
        let level = map.zone_level(feet).unwrap_or(level);
        let area = actor.hitbox_at(Actor::pos_for(feet));
        (!map.is_blocked(&area, level) && !taken(&area, level)).then_some(level)
    };
    let (here, goal) = (tile_of(actor.feet()), tile_of(to));
    let in_middle = |tile: Point| Actor::pos_for(middle(tile));
    if here == goal {
        return Some(Actor::pos_for(to));
    }
    // Between tiles, up against something maybe: into the middle of one.
    if actor.pos != in_middle(here) {
        if open(actor.level, here).is_some() {
            return Some(in_middle(here));
        }
        let beside = DIRS.map(|dir| here + dir.delta()).into_iter();
        return beside
            .filter(|&tile| open(actor.level, tile).is_some())
            .map(in_middle)
            .min_by_key(|&at| (at - actor.pos).x.abs() + (at - actor.pos).y.abs());
    }
    let columns = map.size_px().width as i32 / TILE;
    let way = way(columns, (here, actor.level), &[goal], open)?;
    match way.first() {
        Some(&tile) if tile != goal => Some(in_middle(tile)),
        _ => Some(Actor::pos_for(to)),
    }
}

/// The shortest way from the tile `from`, on its level, to one of `goals`,
/// on a map `columns` wide: stepping onto a tile of it if `open` says on
/// which level from the one before. The tiles, without `from`.
pub fn way(
    columns: i32,
    from: (Point, u8),
    goals: &[Point],
    open: impl Fn(u8, Point) -> Option<u8>,
) -> Option<Way> {
    let place = |(at, level): (Point, u8)| {
        (at.y * columns + at.x) as usize + usize::from(level) * MAX_CELLS
    };
    // How each place was reached: one more than the direction's number, and
    // after all those, the same from the level above; 0 for not at all. In a
    // byte, as the world's map is big and the console's memory isn't.
    let mut came = [0u8; MAX_CELLS * LEVELS];
    let ways = DIRS.len() as u8;
    let mut queue: heapless::Deque<(i16, i16, u8), EDGE> = heapless::Deque::new();
    let _ = queue.push_back((from.0.x as i16, from.0.y as i16, from.1));
    while let Some((x, y, level)) = queue.pop_front() {
        let at = (Point::new(x.into(), y.into()), level);
        if goals.contains(&at.0) {
            let mut way = Way::new();
            let mut back = at;
            while back != from {
                way.push(back.0).ok()?;
                let how = came[place(back)] - 1;
                let dir = DIRS[usize::from(how % ways)];
                back = (back.0 - dir.delta(), how / ways);
            }
            way.reverse();
            return Some(way);
        }
        for (n, dir) in DIRS.into_iter().enumerate() {
            let tile = at.0 + dir.delta();
            let Some(on) = open(level, tile).filter(|&on| usize::from(on) < LEVELS) else {
                continue;
            };
            let to = (tile, on);
            if to != from && came[place(to)] == 0 {
                came[place(to)] = n as u8 + 1 + level * ways;
                let _ = queue.push_back((tile.x as i16, tile.y as i16, on));
            }
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Around a wall, and over a bridge on its own level; none where there's
    /// none.
    #[test]
    fn around_and_over() {
        let map = [
            ".....", //
            ".###.", "..#..",
        ];
        let tile = |at: Point| map.get(at.y as usize)?.as_bytes().get(at.x as usize);
        let open = |_, at: Point| (tile(at) == Some(&b'.')).then_some(0);
        let from = (Point::new(1, 2), 0);
        let found = way(5, from, &[Point::new(3, 2)], open).unwrap();
        assert_eq!(found.len(), 10);
        assert_eq!(found.first(), Some(&Point::new(0, 2)));
        assert_eq!(found.last(), Some(&Point::new(3, 2)));
        assert_eq!(way(5, from, &[from.0], open), Some(Way::new()));
        assert_eq!(way(5, from, &[Point::new(2, 1)], open), None);
        // Up at the second tile, and only there across what's a wall below.
        let over = |level, at: Point| match (at.x, at.y) {
            (1, 0) => Some(1),
            (2, 0) => (level == 1).then_some(1),
            (3, 0) => Some(0),
            _ => None,
        };
        let found = way(5, (Point::zero(), 0), &[Point::new(3, 0)], over);
        assert_eq!(found.unwrap().len(), 3);
    }
}
