//! Caves grown anew each time someone comes in, see
//! [`MapData::grown`](assets::MapData::grown): corridors one below the
//! other, some of them wide as rooms, shafts between them and side rooms off
//! those. On the walls' tops are ledges, up ladders, and bridges from one
//! ledge to the next, over the corridor in between. What doesn't come out
//! right, all of it to be walked to, is thrown away and grown again.

use embedded_graphics::{prelude::*, primitives::Rectangle};

use crate::{
    assets::{GROWN_CELLS as CELLS, MINE, Zone},
    map::TILE,
    npc::roll,
};

/// Rows from one corridor's to the next: a floor has as many corridors as
/// fit, at most `CORRIDORS`.
const PITCH: usize = 10;
const CORRIDORS: usize = 4;
/// The first one's upper row: over it are its wall, two rows, the ledge on
/// top of that, two more, and rock.
const TOP: usize = 6;
/// The most columns a floor has.
const COLUMNS: usize = 48;
/// How high corridors are, in rows, some oftener: most are as low as a
/// bridge likes them, some high enough for a fight.
const HEIGHTS: [u8; 6] = [2, 2, 2, 3, 4, 5];
/// The highest a corridor is under a bridge.
const UNDER_BRIDGE: u8 = 3;
/// How often a floor whose end is reached without a ladder is thrown away
/// before one is taken.
const HOPED: u32 = 60;
/// How high a corridor is where there's a pool in it, a tile to walk all
/// round, and how wide one is at least and at most.
const POOL: u8 = 4;
const POOL_WIDE: [usize; 2] = [3, 5];
/// Columns from one torch to the next.
const TORCHES: usize = 6;

/// The names of what's put where a floor's come in to, and where it goes on.
pub(crate) const WAY_IN: &str = "way-in";
pub(crate) const WAY_ON: &str = "way-on";

/// What a tile of the plan is; a ladder's top is on the ledge, too.
const FLOOR: u8 = 1;
const LEDGE: u8 = 2;
const BRIDGE: u8 = 4;
const LADDER: u8 = 8;

/// The tiles a cave's painted with, by what they're for.
pub struct Look {
    /// The floor's, one after another along a row, one on in the next.
    pub floor: [u16; 4],
    pub rock: u16,
    /// A wall's upper and lower row: its left end, three in turn, its right
    /// end, and one alone.
    pub wall: [[u16; 6]; 2],
    /// A ledge's far edge, the rest and its front edge: one tile wide, its
    /// left side, the middle and its right side.
    pub ledge: [[u16; 4]; 3],
    /// A ledge's inner corners, where a way onto it from above has its left
    /// and its right side.
    pub corners: [u16; 2],
    /// A ledge's front left of a ladder, at it and right of it.
    pub notch: [u16; 3],
    pub ladder: [u16; 3],
    /// A bridge's far end, the rest and its near end, two tiles wide.
    pub bridge: [[u16; 2]; 3],
    pub pebbles: [u16; 2],
    pub stump: u16,
    /// A pool's far edge, the rest and its near edge: its left side, the
    /// middle and its right side. Clear round it.
    pub pool: [[u16; 3]; 3],
    /// The shade on the floor by what casts it: what's above it 1, left of
    /// it 2, and above left 4.
    pub shade: [u16; 8],
}

/// A number under `n`.
fn below(rng: &mut u32, n: usize) -> usize {
    // The low bits of these numbers aren't as random.
    (roll(rng) >> 8) as usize % n
}

/// A corridor's upper row.
fn top(corridor: usize) -> usize {
    TOP + corridor * PITCH
}

/// A ledge over a corridor's wall, from one column to another.
#[derive(Clone, Copy)]
struct Ledge {
    corridor: usize,
    from: usize,
    to: usize,
}

/// A side room off a shaft down to a corridor, and its column farthest from
/// the shaft.
#[derive(Clone, Copy)]
struct Room {
    corridor: usize,
    from: usize,
    to: usize,
    far: usize,
}

/// Where everything is, before it's painted.
struct Plan {
    width: usize,
    height: usize,
    /// Each tile's `FLOOR`, `LEDGE`, `BRIDGE` and `LADDER`.
    cells: [u8; CELLS],
    /// How many rows high each corridor is in each column, 0 for rock.
    tall: [[u8; COLUMNS]; CORRIDORS],
    /// Where shafts come down to each corridor, through its wall.
    shafts: [[bool; COLUMNS]; CORRIDORS],
    rooms: heapless::Vec<Room, 8>,
    ledges: heapless::Vec<Ledge, 12>,
    /// The left column of each bridge, and the corridor it's over.
    bridges: heapless::Vec<(usize, usize), 16>,
    /// Each ladder's column, and the corridor it's up from.
    ladders: heapless::Vec<(usize, usize), 12>,
}

impl Plan {
    fn new(width: usize, height: usize, rng: &mut u32) -> Self {
        let mut plan = Self {
            width,
            height,
            cells: [0; CELLS],
            tall: [[0; COLUMNS]; CORRIDORS],
            shafts: [[false; COLUMNS]; CORRIDORS],
            rooms: heapless::Vec::new(),
            ledges: heapless::Vec::new(),
            bridges: heapless::Vec::new(),
            ladders: heapless::Vec::new(),
        };
        for corridor in 0..plan.corridors() {
            plan.dig_corridor(corridor, rng);
        }
        for corridor in 1..plan.corridors() {
            for _ in 0..below(rng, 3) {
                plan.dig_shaft(corridor, rng);
            }
        }
        plan.dig();
        for corridor in 0..plan.corridors() {
            plan.raise_ledges(corridor, rng);
        }
        for corridor in 0..plan.corridors() - 1 {
            plan.build_bridges(corridor, rng);
        }
        plan.put_ladders(rng);
        plan
    }

    fn corridors(&self) -> usize {
        ((self.height - 2) / PITCH).min(CORRIDORS)
    }

    fn cell(&self, x: usize, y: usize) -> usize {
        y * self.width + x
    }

    /// Whether tile (`x`, `y`) is any of `what`.
    fn has(&self, x: usize, y: usize, what: u8) -> bool {
        x < self.width && y < self.height && self.cells[self.cell(x, y)] & what != 0
    }

    fn put(&mut self, x: usize, y: usize, what: u8) {
        let cell = self.cell(x, y);
        self.cells[cell] |= what;
    }

    /// A corridor from one side to the other, higher here and lower there,
    /// now and then broken off in the middle.
    fn dig_corridor(&mut self, corridor: usize, rng: &mut u32) {
        let (from, to) = (2 + below(rng, 4), self.width - 3 - below(rng, 4));
        let room = (to - from).saturating_sub(22);
        let gap = match room > 0 && below(rng, 2) == 0 {
            true => from + 9 + below(rng, room),
            false => self.width,
        };
        let mut x = from;
        while x <= to {
            let tall = HEIGHTS[below(rng, HEIGHTS.len())];
            // None too narrow at the end.
            let wide = 4 + below(rng, 6);
            let wide = if x + wide + 3 > to { to + 1 - x } else { wide };
            for _ in 0..wide {
                if x <= to && !(gap..gap + 4).contains(&x) {
                    self.tall[corridor][x] = tall;
                }
                x += 1;
            }
        }
    }

    /// A shaft down to `corridor` from the one above, if there's room for
    /// it, and maybe a room beside it.
    fn dig_shaft(&mut self, corridor: usize, rng: &mut u32) {
        let x = 3 + below(rng, self.width - 7);
        let ways = [corridor - 1, corridor].map(|c| self.tall[c]);
        if ways.iter().any(|tall| tall[x] == 0 || tall[x + 1] == 0)
            || !self.whole(corridor, x - 2, x + 3)
        {
            return;
        }
        (self.shafts[corridor][x], self.shafts[corridor][x + 1]) = (true, true);
        let wide = 4 + below(rng, 3);
        let room = match below(rng, 4) {
            0 if x >= wide + 2 => (x - wide, x - 1, x - wide),
            1 if x + 2 + wide < self.width - 1 => (x + 2, x + 1 + wide, x + 1 + wide),
            _ => return,
        };
        let (from, to, far) = room;
        if !self.whole(corridor, from, to) {
            return;
        }
        // Its wall wants rock over it.
        for tall in &mut self.tall[corridor - 1][from..=to] {
            *tall = (*tall).min(2);
        }
        let _ = self.rooms.push(Room {
            corridor,
            from,
            to,
            far,
        });
    }

    /// Whether nothing breaks into the rock over `corridor`'s wall in the
    /// columns from `from` to `to`.
    fn whole(&self, corridor: usize, from: usize, to: usize) -> bool {
        let shaft = (from..=to).any(|x| self.shafts[corridor][x]);
        let room = |room: &Room| room.corridor == corridor && room.from <= to && from <= room.to;
        !shaft && !self.rooms.iter().any(room)
    }

    /// Makes floor of the corridors, shafts and rooms.
    fn dig(&mut self) {
        for corridor in 0..self.corridors() {
            for x in 0..self.width {
                for y in 0..usize::from(self.tall[corridor][x]) {
                    self.put(x, top(corridor) + y, FLOOR);
                }
                if self.shafts[corridor][x] {
                    for y in top(corridor - 1)..top(corridor) {
                        self.put(x, y, FLOOR);
                    }
                }
            }
        }
        for room in self.rooms.clone() {
            for x in room.from..=room.to {
                for y in 5..=7 {
                    self.put(x, top(room.corridor - 1) + y, FLOOR);
                }
            }
        }
    }

    /// Ledges on most of `corridor`'s walls, or on a part of them.
    fn raise_ledges(&mut self, corridor: usize, rng: &mut u32) {
        let mut x = 0;
        while x < self.width {
            let wall = |x: usize| {
                x < self.width && self.tall[corridor][x] > 0 && self.whole(corridor, x, x)
            };
            let wide = (x..).take_while(|&x| wall(x)).count();
            let (mut from, mut to) = (x, x + wide);
            x = to + 1;
            if wide < 6 || below(rng, 5) == 0 {
                continue;
            }
            if wide > 9 && below(rng, 2) == 0 {
                from += below(rng, wide - 8);
                to -= below(rng, to - from - 7);
            }
            for x in from..to {
                self.put(x, top(corridor) - 4, LEDGE);
                self.put(x, top(corridor) - 3, LEDGE);
            }
            let to = to - 1;
            let _ = self.ledges.push(Ledge { corridor, from, to });
        }
    }

    /// Bridges over `corridor`, from the ledges on its wall to those on the
    /// next one's.
    fn build_bridges(&mut self, corridor: usize, rng: &mut u32) {
        let on = |n: usize| move |ledge: &&Ledge| ledge.corridor == n;
        for far in self.ledges.clone().iter().filter(on(corridor)) {
            for near in self.ledges.clone().iter().filter(on(corridor + 1)) {
                let (from, to) = (far.from.max(near.from), far.to.min(near.to));
                if to <= from || below(rng, 5) == 0 {
                    continue;
                }
                let x = from + below(rng, to - from);
                let tall = self.tall[corridor][x];
                let apart = (self.bridges.iter()).all(|&(b, c)| c != corridor || b.abs_diff(x) > 4);
                if self.tall[corridor][x + 1] != tall || tall > UNDER_BRIDGE || !apart {
                    continue;
                }
                let end = top(corridor) + usize::from(tall);
                for x in [x, x + 1] {
                    (top(corridor) - 2..end).for_each(|y| self.put(x, y, BRIDGE));
                    // And on over the rock to the ledge.
                    (end..top(corridor + 1) - 4).for_each(|y| self.put(x, y, LEDGE));
                }
                let _ = self.bridges.push((x, corridor));
            }
        }
    }

    /// Ladders up to the ledges: to those without a bridge, and most others.
    fn put_ladders(&mut self, rng: &mut u32) {
        for Ledge { corridor, from, to } in self.ledges.clone() {
            let bridged = (self.bridges.iter())
                .any(|&(x, c)| (from..=to).contains(&x) && (c == corridor || c + 1 == corridor));
            if bridged && below(rng, 4) == 0 {
                continue;
            }
            for _ in 0..8 {
                let x = from + 2 + below(rng, to - from - 3);
                if !self.bridged(corridor, x) {
                    self.put(x, top(corridor) - 3, LADDER);
                    self.put(x, top(corridor) - 2, LADDER);
                    self.put(x, top(corridor) - 1, LADDER);
                    let _ = self.ladders.push((x, corridor));
                    break;
                }
            }
        }
    }

    /// Whether a bridge over `corridor` is at column `x`, or beside it.
    fn bridged(&self, corridor: usize, x: usize) -> bool {
        (self.bridges.iter()).any(|&(b, c)| c == corridor && (b..b + 4).contains(&(x + 1)))
    }

    /// Whether there's a ladder up from `corridor` at column `x`, or beside
    /// it.
    fn climbed(&self, corridor: usize, x: usize) -> bool {
        (self.ladders.iter()).any(|&(l, c)| c == corridor && l.abs_diff(x) <= 1)
    }

    /// Whether something can stand at `corridor`'s wall in column `x`, in
    /// nobody's way.
    fn clear(&self, corridor: usize, x: usize) -> bool {
        self.tall[corridor][x] > 0
            && !self.shafts[corridor][x]
            && !self.bridged(corridor, x)
            && !self.climbed(corridor, x)
    }

    /// Whether someone on a level gets onto `cell`.
    fn open(&self, cell: usize, level: usize) -> bool {
        let (x, y) = (cell % self.width, cell / self.width);
        let foot = || self.ladders.iter().any(|&(l, c)| l == x && top(c) == y);
        match level {
            0 => self.cells[cell] & (FLOOR | LADDER) != 0,
            _ => self.cells[cell] & (LEDGE | BRIDGE | LADDER) != 0 || foot(),
        }
    }

    /// How many steps it is from `from` to each tile, on the ground and
    /// then up on the ledges, 0 for no way there; without going up ladders
    /// unless `climbing`.
    fn steps(&self, from: usize, climbing: bool) -> [[u16; CELLS]; 2] {
        let mut steps = [[0; CELLS]; 2];
        let mut queue: heapless::Deque<(u16, u8), 256> = heapless::Deque::new();
        steps[0][from] = 1;
        let _ = queue.push_back((from as u16, 0));
        while let Some((cell, level)) = queue.pop_front() {
            let (cell, level) = (usize::from(cell), usize::from(level));
            for next in [cell - 1, cell + 1, cell - self.width, cell + self.width] {
                if !self.open(next, level) {
                    continue;
                }
                let on = match self.zone(next) {
                    Some(1) if !climbing => continue,
                    zone => zone.map_or(level, usize::from),
                };
                if steps[on][next] == 0 {
                    steps[on][next] = steps[level][cell] + 1;
                    let _ = queue.push_back((next as u16, on as u8));
                }
            }
        }
        steps
    }

    /// The level a ladder's top or foot takes one to, there.
    fn zone(&self, cell: usize) -> Option<u8> {
        let (x, y) = (cell % self.width, cell / self.width);
        (self.ladders.iter()).find_map(|&(l, c)| match l == x {
            true if y == top(c) => Some(0),
            true if y == top(c) - 3 => Some(1),
            _ => None,
        })
    }

    /// Where one comes in and where it goes on, at opposite corridors'
    /// walls, as far apart as can be; `None` if anything's out of reach, if
    /// there's no bridge, or, `hoping`, if it's all the same without
    /// ladders.
    fn ends(&self, hoping: bool, rng: &mut u32) -> Option<[(usize, usize); 2]> {
        if self.bridges.is_empty() {
            return None;
        }
        let last = self.corridors() - 1;
        let (first, last) = match below(rng, 2) {
            0 => (0, last),
            _ => (last, 0),
        };
        let start = below(rng, self.width);
        let start = (0..self.width)
            .map(|i| (start + i) % self.width)
            .find(|&x| self.clear(first, x))?;
        let inside = self.cell(start, top(first) + 1);
        let steps = self.steps(inside, true);
        let reached = (0..CELLS).all(|cell| {
            let what = self.cells[cell];
            (what & FLOOR == 0 || steps[0][cell] > 0)
                && (what & (LEDGE | BRIDGE) == 0 || steps[1][cell] > 0)
        });
        let at = |x: usize| self.cell(x, top(last) + 1);
        let end = (0..self.width)
            .filter(|&x| self.clear(last, x))
            .max_by_key(|&x| steps[0][at(x)])
            .filter(|_| reached)?;
        let easy = || self.steps(inside, false)[0][at(end)] > 0;
        (!hoping || !easy()).then_some([(start, first), (end, last)])
    }

    /// Whether tile (`x`, `y`) is a ledge or what a ledge goes on into: a
    /// bridge, or the wall under it.
    fn ledge(&self, x: usize, y: usize) -> bool {
        self.has(x, y, LEDGE | BRIDGE) || self.has(x, y - 1, LEDGE)
    }

    /// The tile of the ledge at (`x`, `y`).
    fn ledge_tile(&self, x: usize, y: usize) -> u16 {
        // A ladder's top has a way through the front edge.
        let ladder = |x: usize| self.has(x, y, LADDER);
        if let Some(i) = [x + 1, x, x - 1].iter().position(|&x| ladder(x)) {
            return MINE.notch[i];
        }
        let sides = (self.ledge(x - 1, y), self.ledge(x + 1, y));
        let column = match sides {
            (false, false) => 0,
            (false, true) => 1,
            (true, true) => 2,
            (true, false) => 3,
        };
        if !self.has(x, y - 1, LEDGE | BRIDGE) {
            return MINE.ledge[0][column];
        }
        let above = |x: usize| self.has(x, y - 1, LEDGE | BRIDGE);
        match (sides, above(x - 1), above(x + 1)) {
            ((true, true), false, _) => MINE.corners[0],
            ((true, true), _, false) => MINE.corners[1],
            _ => MINE.ledge[1][column],
        }
    }

    /// Which row of a wall tile (`x`, `y`) is: walls stand on the floor
    /// below them, two tiles high.
    fn wall(&self, x: usize, y: usize) -> Option<usize> {
        let floor = |up: usize| self.has(x, y + up, FLOOR);
        if floor(0) || self.has(x, y, LEDGE) && !self.has(x, y, LADDER) {
            return None;
        }
        [floor(2), floor(1)].iter().rposition(|&below| below)
    }

    fn wall_tile(&self, x: usize, y: usize, row: usize) -> u16 {
        let on = |x: usize| self.wall(x, y) == Some(row);
        MINE.wall[row][match (on(x - 1), on(x + 1)) {
            (true, true) => 1 + x % 3,
            (false, true) => 0,
            (true, false) => 4,
            (false, false) => 5,
        }]
    }
}

/// A floor as it's grown this time: what [`Level`](crate::assets::Level)s
/// are of maps painted in Tiled.
pub struct Floor {
    /// The ground, the walls on it, what's on those, and the bridges, which
    /// are the level above.
    layers: [[u16; CELLS]; 4],
    pub(crate) collision: [[u8; CELLS]; 2],
    /// The shade on the ground.
    pub(crate) shade: [u16; CELLS],
    pub(crate) zones: heapless::Vec<Zone, 24>,
    pub(crate) torches: heapless::Vec<Point, 40>,
    /// The tiles where one comes in, below what one came by, and where it
    /// goes on, both at a wall.
    pub(crate) start: Point,
    pub(crate) end: Point,
    /// Tiles out of the way, for chests, and their levels: up on the ledges
    /// and in side rooms first.
    pub(crate) nooks: heapless::Vec<(Point, u8), 8>,
}

impl Floor {
    /// The ground, and the ledges and bridges above it.
    pub(crate) const LEVELS: usize = 2;

    /// The layers of `level`, the lowest first.
    pub(crate) fn layers(&self, level: usize) -> &[[u16; CELLS]] {
        let (ground, above) = self.layers.split_at(3);
        if level == 0 { ground } else { above }
    }

    /// Grows a floor `width` by `height` tiles.
    pub fn grow(width: usize, height: usize, rng: &mut u32) -> Self {
        let mut tries = 0;
        loop {
            let plan = Plan::new(width, height, rng);
            if let Some(ends) = plan.ends(tries < HOPED, rng) {
                return Self::paint(&plan, ends, rng);
            }
            tries += 1;
        }
    }

    fn paint(plan: &Plan, [start, end]: [(usize, usize); 2], rng: &mut u32) -> Self {
        let tile = |x: usize, y: usize| Point::new(x as i32, y as i32);
        let mut floor = Self {
            layers: [[0; CELLS]; 4],
            collision: [[1; CELLS]; 2],
            shade: [0; CELLS],
            zones: heapless::Vec::new(),
            torches: heapless::Vec::new(),
            start: tile(start.0, top(start.1)),
            end: tile(end.0, top(end.1)),
            nooks: heapless::Vec::new(),
        };
        for cell in 0..plan.width * plan.height {
            floor.paint_tile(plan, cell, rng);
        }
        for &(x, corridor) in &plan.ladders {
            for (up, level) in [(3, 1), (0, 0)] {
                let at = tile(x, top(corridor) - up) * TILE;
                let area = Rectangle::new(at, Size::new(16, 16));
                let _ = floor.zones.push(Zone { area, level });
            }
        }
        floor.put_pools(plan, [start, end], rng);
        floor.put_stumps(plan, rng);
        floor.find_nooks(plan, [start, end], rng);
        floor
    }

    fn paint_tile(&mut self, plan: &Plan, cell: usize, rng: &mut u32) {
        let (x, y) = (cell % plan.width, cell / plan.width);
        let what = plan.cells[cell];
        let [ground, walls, decor, bridge] = &mut self.layers;
        if what & FLOOR != 0 {
            ground[cell] = MINE.floor[(x + 3 * y) % 4];
            if below(rng, 24) == 0 && plan.zone(cell).is_none() {
                decor[cell] = MINE.pebbles[below(rng, 2)];
            }
            // Under a bridge nobody sees any shade.
            let casts = |x: usize, y: usize| !plan.has(x, y, FLOOR) || plan.has(x, y, BRIDGE);
            if what & BRIDGE == 0 {
                self.shade[cell] = MINE.shade[usize::from(casts(x, y - 1))
                    + 2 * usize::from(casts(x - 1, y))
                    + 4 * usize::from(casts(x - 1, y - 1))];
            }
        } else if what & LEDGE != 0 {
            walls[cell] = plan.ledge_tile(x, y);
        } else if let Some(row) = plan.wall(x, y) {
            walls[cell] = plan.wall_tile(x, y, row);
            let lit = row == 1 && (x + y) % TORCHES == 0;
            if lit && what & BRIDGE == 0 && !(x - 1..=x + 1).any(|x| plan.has(x, y, LADDER)) {
                let _ = (self.torches).push(Point::new(x as i32 * TILE + 8, y as i32 * TILE + 4));
            }
        } else {
            walls[cell] = MINE.rock;
        }
        if what & LADDER != 0 {
            let up = (1..=3).position(|down| plan.has(x, y + down, FLOOR));
            decor[cell] = MINE.ladder[2 - up.unwrap_or(0)];
        }
        if what & BRIDGE != 0 {
            let row = match (plan.has(x, y - 1, BRIDGE), plan.has(x, y + 1, BRIDGE)) {
                (false, _) => 0,
                (_, true) => 1,
                _ => 2,
            };
            bridge[cell] = MINE.bridge[row][usize::from(plan.has(x - 1, y, BRIDGE))];
        }
        for (level, collision) in self.collision.iter_mut().enumerate() {
            collision[cell] = u8::from(!plan.open(cell, level));
        }
    }

    /// Stumps in the lower corners of the higher corridors, in nobody's
    /// way.
    fn put_stumps(&mut self, plan: &Plan, rng: &mut u32) {
        for corridor in 0..plan.corridors() {
            let tall = &plan.tall[corridor];
            for x in 1..plan.width - 1 {
                let y = top(corridor) + usize::from(tall[x]) - 1;
                let corner = [x - 1, x + 1]
                    .iter()
                    .any(|&beside| tall[beside] < tall[x] && tall[2 * x - beside] == tall[x]);
                let closed = (x - 1..=x + 1).all(|x| !plan.has(x, y + 1, FLOOR));
                // Nor in the way round a pool.
                let pool = |x| {
                    MINE.pool
                        .as_flattened()
                        .contains(&self.layers[2][plan.cell(x, y - 1)])
                };
                let free = !plan.has(x, y, BRIDGE) && !(x - 1..=x + 1).any(pool);
                if tall[x] > 2 && corner && closed && free && below(rng, 2) == 0 {
                    let cell = plan.cell(x, y);
                    self.layers[2][cell] = MINE.stump;
                    self.collision[0][cell] = 1;
                }
            }
        }
    }

    /// Pools of poison in the highest corridors, away from where one comes in and
    /// goes on, with a way round each.
    fn put_pools(&mut self, plan: &Plan, ends: [(usize, usize); 2], rng: &mut u32) {
        for corridor in 0..plan.corridors() {
            let tall = &plan.tall[corridor];
            let taken = |x: usize| {
                let shaft = (corridor + 1 < plan.corridors()) && plan.shafts[corridor + 1][x];
                let end = (ends.iter()).any(|&(e, c)| c == corridor && e.abs_diff(x) < 3);
                tall[x] < POOL || shaft || end
            };
            let mut x = 1;
            while x < plan.width {
                let wide = (x..plan.width).take_while(|&x| !taken(x)).count();
                let from = x + 1;
                x += wide + 1;
                let [narrow, widest] = POOL_WIDE;
                if wide < narrow + 2 {
                    continue;
                }
                let to = from + (narrow + below(rng, widest - narrow + 1)).min(wide - 2);
                let least = tall[from - 1..=to]
                    .iter()
                    .min()
                    .map_or(0, |&t| usize::from(t));
                let (high, low) = (top(corridor) + 1, top(corridor) + least - 1);
                for (x, y) in (high..low).flat_map(|y| (from..to).map(move |x| (x, y))) {
                    let side = |at: usize, first: usize, end: usize| match at {
                        _ if at == first => 0,
                        _ if at + 1 == end => 2,
                        _ => 1,
                    };
                    let cell = plan.cell(x, y);
                    self.layers[2][cell] = MINE.pool[side(y, high, low)][side(x, from, to)];
                }
            }
        }
    }

    /// Where chests go: the ledges' ends and the side rooms, as they come,
    /// then the corridors' ends.
    fn find_nooks(&mut self, plan: &Plan, ends: [(usize, usize); 2], rng: &mut u32) {
        let tile = |x: usize, y: usize| Point::new(x as i32, y as i32);
        let mut nooks: heapless::Vec<(Point, u8), 32> = heapless::Vec::new();
        for &Ledge { corridor, from, to } in &plan.ledges {
            for x in [from, to] {
                let landed = corridor > 0 && plan.bridged(corridor - 1, x);
                if !landed && !plan.bridged(corridor, x) && !plan.climbed(corridor, x) {
                    let _ = nooks.push((tile(x, top(corridor) - 3), 1));
                }
            }
        }
        for room in &plan.rooms {
            let _ = nooks.push((tile(room.far, top(room.corridor) - 5), 0));
        }
        shuffle(&mut nooks, rng);
        let first = nooks.len();
        for corridor in 0..plan.corridors() {
            for x in 1..plan.width - 1 {
                let tall = &plan.tall[corridor];
                let end = tall[x - 1] == 0 || tall[x + 1] == 0;
                let taken = (ends.iter()).any(|&(e, c)| c == corridor && e.abs_diff(x) < 3);
                if end && !taken && plan.clear(corridor, x) {
                    let _ = nooks.push((tile(x, top(corridor)), 0));
                }
            }
        }
        shuffle(&mut nooks[first..], rng);
        let most = self.nooks.capacity();
        self.nooks.extend(nooks.into_iter().take(most));
    }
}

/// Puts `things` in any order.
fn shuffle<T>(things: &mut [T], rng: &mut u32) {
    for i in (1..things.len()).rev() {
        things.swap(i, below(rng, i + 1));
    }
}

#[cfg(test)]
mod tests {
    use std::{collections::BTreeSet, vec::Vec};

    use super::*;
    use crate::{Game, assets, map::feet_on, npc::Npc};

    /// A game that just entered `data`, a map that's grown, the numbers it
    /// rolls from `seed`.
    fn entered(data: &assets::MapData, seed: u32) -> Game {
        let mut game = crate::fixtures::room();
        game.rng = seed;
        let map = assets::MAPS.iter().position(|m| m.id == data.id).unwrap();
        game.enter(&assets::Warp {
            area: Rectangle::zero(),
            map: map as u8,
            to: Point::zero(),
            facing: None,
            secret: false,
            visited: None,
        });
        game
    }

    /// The maps that are grown, entered often.
    fn floors() -> impl Iterator<Item = Game> {
        let grown = assets::MAPS.iter().filter(|map| map.grown);
        grown.flat_map(|&data| (1..=200).map(|seed| entered(data, seed * 7919)))
    }

    /// A tile on a level.
    type At = (i32, i32, u8);

    /// Where one gets to from where the party is, going by the map as they
    /// do, a tile at a time, and round what's `taken`.
    fn reached(game: &Game, taken: &BTreeSet<At>) -> BTreeSet<At> {
        let map = &game.map;
        let start = crate::map::tile_of(game.player.feet());
        let mut seen = BTreeSet::from([(start.x, start.y, game.player.level)]);
        let mut queue: Vec<_> = seen.iter().copied().collect();
        while let Some((x, y, level)) = queue.pop() {
            for (x, y) in [(x - 1, y), (x + 1, y), (x, y - 1), (x, y + 1)] {
                let tile = Rectangle::new(Point::new(x, y) * TILE, Size::new(16, 16));
                let to = map.zone_level(feet_on(Point::new(x, y))).unwrap_or(level);
                let next = (x, y, to);
                if !map.is_blocked(&tile, level) && !taken.contains(&next) && seen.insert(next) {
                    queue.push(next);
                }
            }
        }
        seen
    }

    /// Every way there is can be walked, some of them up on ledges and over
    /// bridges, and no tile's left bare.
    #[test]
    fn all_of_a_floor_is_reached() {
        for game in floors() {
            let (map, id) = (&game.map, game.map.data().id);
            let seen = reached(&game, &BTreeSet::new());
            let size = map.size_px();
            for at in Rectangle::new(Point::zero(), size / TILE as u32).points() {
                let tile = Rectangle::new(at * TILE, Size::new(16, 16));
                for level in 0..2 {
                    let here = map.zone_level(feet_on(at)).unwrap_or(level);
                    let gets = seen.contains(&(at.x, at.y, here));
                    let free = !map.is_blocked(&tile, level);
                    assert_eq!(free, gets, "{id} at {at} on {level}");
                }
                assert!(map.colour(tile.center(), 1).is_some(), "{id}: {at} bare");
            }
            let over = |&&(x, y, level): &&At| level == 1 && seen.contains(&(x, y, 0));
            assert!(seen.iter().filter(over).count() >= 4, "{id}: no bridge");
        }
    }

    /// What's on the map is where the party gets to it, and in nobody's
    /// way: they can go round it.
    #[test]
    fn everything_is_in_its_place() {
        for game in floors() {
            let seen = reached(&game, &BTreeSet::new());
            let there = |npc: &&Npc| !npc.gone && !npc.def.name.starts_with(':');
            let mut taken = BTreeSet::new();
            for npc in game.npcs.iter().filter(there) {
                let at = crate::map::tile_of(npc.actor.feet());
                let at = (at.x, at.y, npc.actor.level);
                assert!(seen.contains(&at), "{} at {at:?}", npc.def.name);
                if npc.monster.is_none() {
                    assert!(taken.insert(at), "two at {at:?}");
                }
            }
            let round = reached(&game, &taken);
            assert_eq!(round.len() + taken.len(), seen.len(), "some cut off");
        }
    }

    /// Poison's there to be waded through, in some of them, with nobody in it
    /// and nothing; and round, it's all reached too.
    #[test]
    fn poison_is_gone_round() {
        let mut pools = 0;
        for game in floors() {
            let (map, size) = (&game.map, game.map.size_px() / TILE as u32);
            let poison = Rectangle::new(Point::zero(), size).points();
            let poison = poison.filter(|&at| map.poison(feet_on(at)));
            let poison: BTreeSet<At> = poison.map(|at| (at.x, at.y, 0)).collect();
            pools += usize::from(!poison.is_empty());
            let there = game.npcs.iter().filter(|npc| npc.present());
            for npc in there {
                assert!(!map.poison(npc.actor.feet()), "{} in it", npc.def.name);
            }
            let all = reached(&game, &BTreeSet::new());
            let round = reached(&game, &poison);
            assert_eq!(round.len() + poison.len(), all.len(), "some cut off");
        }
        assert!(pools > 50, "{pools}");
    }

    /// Entered again, it's another floor, its chests shut again.
    #[test]
    fn another_floor_each_time() {
        let Some(data) = assets::MAPS.iter().find(|map| map.grown) else {
            return;
        };
        let mut game = entered(data, 1);
        let chests = data.npcs.iter().filter_map(|npc| npc.chest);
        let chests: Vec<usize> = chests.map(usize::from).collect();
        for &chest in &chests {
            game.flags[chest] = true;
        }
        let seen = reached(&game, &BTreeSet::new());
        let here = assets::Warp {
            map: assets::MAPS.iter().position(|m| m.id == data.id).unwrap() as u8,
            ..crate::fixtures::door(0, 0)
        };
        game.enter(&here);
        assert_ne!(reached(&game, &BTreeSet::new()), seen);
        let there = game.npcs.iter().filter(|npc| !npc.gone);
        let there: Vec<usize> = there
            .filter_map(|npc| npc.def.chest)
            .map(usize::from)
            .collect();
        assert!(!there.is_empty());
        assert!(there.iter().all(|&chest| !game.flags[chest]));
    }
}
