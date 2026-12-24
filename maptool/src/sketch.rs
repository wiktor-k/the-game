//! A plan drawn out: its rooms as tiles, narrow ones to rest in and wide
//! ones to fight in, ways two tiles wide between them, and marks for what
//! goes where.

use fastrand::Rng;

use crate::plan::{Cell, Passage, Plan, Role, Room, Spell};

/// A cell of the plan's grid in tiles, with what keeps rooms apart in it:
/// walls are two tiles high, seen above whatever's walked on.
const CELL: (usize, usize) = (13, 11);
const ABOVE: usize = 3;
const BESIDE: usize = 1;
/// How wide the ways between rooms are.
const WAY: usize = 2;
/// How often a plan is drawn before giving up on it.
const TRIES: usize = 400;

/// Something to put on a tile, or how a way is shut there.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Mark {
    Monster,
    /// Nothing happens in this room.
    Rest,
    Key(usize),
    Door(usize),
    Treasure,
    Spell(Spell),
    /// Drawn from the side of its [`Mark::Arrow`].
    Bolt,
    /// Beside a bolt, the way it opens.
    Arrow(Side),
    /// Down to the floor below, and there the ladder back up.
    Down(usize),
    Up(usize),
    /// A hole to fall through, and where one lands.
    Hole,
    Landing,
    End,
}

impl Mark {
    /// Whether nobody gets past it, till it's opened.
    pub fn is_shut(self) -> bool {
        matches!(self, Self::Door(_) | Self::Spell(_) | Self::Bolt)
    }
}

/// A direction on the map.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Side {
    Left,
    Right,
    Up,
    Down,
}

/// A rectangle of tiles.
#[derive(Clone, Copy, Debug)]
struct Area {
    x: usize,
    y: usize,
    width: usize,
    height: usize,
}

impl Area {
    fn middle(&self) -> (usize, usize) {
        (self.x + self.width / 2, self.y + self.height / 2)
    }

    fn tiles(self) -> impl Iterator<Item = (usize, usize)> {
        (self.y..self.y + self.height)
            .flat_map(move |y| (self.x..self.x + self.width).map(move |x| (x, y)))
    }
}

/// A floor of the dungeon in tiles.
#[derive(Clone, Debug)]
pub struct Floor {
    pub width: usize,
    pub height: usize,
    /// Row by row, whether it's walked on.
    ground: Vec<bool>,
    pub marks: Vec<(usize, usize, Mark)>,
    /// The left one of the two tiles the way in comes up from, on the edge.
    pub entrance: Option<(usize, usize)>,
}

impl Floor {
    /// Whether (`x`, `y`) is walked on; outside isn't.
    pub fn is_ground(&self, x: isize, y: isize) -> bool {
        let inside = |v: isize, size: usize| usize::try_from(v).ok().filter(|&v| v < size);
        match (inside(x, self.width), inside(y, self.height)) {
            (Some(x), Some(y)) => self.ground[y * self.width + x],
            _ => false,
        }
    }

    fn dig(&mut self, area: Area) {
        for (x, y) in area.tiles() {
            self.ground[y * self.width + x] = true;
        }
    }

    /// Digs away walls too thin to be drawn, where a way runs along a room.
    fn thicken(&mut self) {
        for x in 0..self.width {
            let mut above = None;
            for y in 0..self.height {
                if !self.ground[y * self.width + x] {
                    continue;
                }
                if let Some(above) = above.filter(|&above| y - above <= ABOVE) {
                    for y in above..y {
                        self.ground[y * self.width + x] = true;
                    }
                }
                above = Some(y);
            }
        }
    }

    /// What's joined to what on foot, a number a tile, past nothing shut.
    fn parts(&self) -> Vec<usize> {
        let shut = |x: usize, y: usize| {
            self.marks
                .iter()
                .any(|&(mx, my, mark)| (mx, my) == (x, y) && mark.is_shut())
        };
        let mut parts = vec![0; self.ground.len()];
        let mut part = 0;
        for start in 0..self.ground.len() {
            if parts[start] != 0 || !self.ground[start] {
                continue;
            }
            part += 1;
            let mut next = vec![start];
            while let Some(i) = next.pop() {
                let (x, y) = (i % self.width, i / self.width);
                if parts[i] != 0 || !self.ground[i] || shut(x, y) {
                    continue;
                }
                parts[i] = part;
                // The edges are never dug, but for the way in.
                next.extend([i.saturating_sub(1), i + 1, i.saturating_sub(self.width)]);
                next.extend(
                    [i + self.width]
                        .into_iter()
                        .filter(|&i| i < self.ground.len()),
                );
            }
        }
        parts
    }

    /// Cuts off what's empty round it, a tile of rock left on every side
    /// and room for the walls above.
    fn crop(&mut self) {
        let dug = || (0..self.ground.len()).filter(|&i| self.ground[i]);
        let left = dug().map(|i| i % self.width).min().unwrap_or(0) - BESIDE;
        let right = dug().map(|i| i % self.width).max().unwrap_or(0) + BESIDE;
        let top = dug().map(|i| i / self.width).min().unwrap_or(0) - ABOVE;
        let bottom = match self.entrance {
            Some((_, y)) => y,
            None => dug().map(|i| i / self.width).max().unwrap_or(0) + BESIDE,
        };
        let (width, height) = (right + 1 - left, bottom + 1 - top);
        self.ground = (0..width * height)
            .map(|i| self.ground[(i / width + top) * self.width + i % width + left])
            .collect();
        (self.width, self.height) = (width, height);
        for (x, y, _) in &mut self.marks {
            (*x, *y) = (*x - left, *y - top);
        }
        if let Some((x, y)) = &mut self.entrance {
            (*x, *y) = (*x - left, *y - top);
        }
    }
}

/// Draws `plan`: the floors, top one first; `None` when its rooms won't fit
/// together, seldom.
pub fn draw(plan: &Plan, rng: &mut Rng) -> Option<Vec<Floor>> {
    (0..TRIES).find_map(|_| drawn(plan, rng))
}

fn drawn(plan: &Plan, rng: &mut Rng) -> Option<Vec<Floor>> {
    let areas = areas(plan, rng)?;
    let (width, height) = (
        plan.columns * CELL.0 + BESIDE,
        // The way in goes on down.
        plan.rows * CELL.1 + ABOVE,
    );
    let bare = Floor {
        width,
        height,
        ground: vec![false; width * height],
        marks: Vec::new(),
        entrance: None,
    };
    let mut floors = vec![bare; plan.floors];
    for (room, &area) in plan.rooms.iter().zip(&areas) {
        dig_room(&mut floors[room.cell.floor], room, area, rng);
    }
    for link in &plan.links {
        let (from, to) = (plan.rooms[link.from].cell, plan.rooms[link.to].cell);
        if from.floor == to.floor {
            let ends = (areas[link.from], areas[link.to]);
            dig_way(&mut floors[from.floor], (from, to), ends, link.passage, rng);
        }
    }
    let start = areas[0].middle();
    let floor = &mut floors[0];
    floor.dig(Area {
        x: start.0,
        y: start.1,
        width: WAY,
        height: height - start.1,
    });
    floor.entrance = Some((start.0, height - 1));
    for floor in &mut floors {
        floor.thicken();
    }
    if !as_planned(plan, &areas, &floors) {
        return None;
    }
    for (n, link) in plan.links.iter().enumerate() {
        let (a, b) = (link.from, link.to);
        let floor = |room: usize| plan.rooms[room].cell.floor;
        match link.passage {
            Passage::Stairs => {
                let (upper, lower) = if floor(a) < floor(b) { (a, b) } else { (b, a) };
                put(&mut floors[floor(upper)], areas[upper], Mark::Down(n), rng)?;
                put_ladder(&mut floors[floor(lower)], areas[lower], n, rng)?;
            }
            Passage::Hole => {
                put(&mut floors[floor(a)], areas[a], Mark::Hole, rng)?;
                put(&mut floors[floor(b)], areas[b], Mark::Landing, rng)?;
            }
            _ => {}
        }
    }
    for (room, &area) in plan.rooms.iter().zip(&areas) {
        let floor = &mut floors[room.cell.floor];
        let mark = match room.role {
            Role::Entrance => continue,
            Role::Fight => {
                for _ in 0..(area.width * area.height).div_ceil(25) {
                    put(floor, area, Mark::Monster, rng)?;
                }
                continue;
            }
            Role::Quiet => Mark::Rest,
            Role::Key(n) => Mark::Key(n),
            Role::Treasure => Mark::Treasure,
            Role::End => Mark::End,
        };
        put(floor, area, mark, rng)?;
    }
    for floor in &mut floors {
        floor.crop();
    }
    Some(floors)
}

/// How big rooms of each kind are: least and most, wide and high.
fn sizes(role: Role) -> [std::ops::RangeInclusive<usize>; 2] {
    match role {
        Role::Entrance => [5..=7, 4..=5],
        Role::Fight => [7..=11, 4..=7],
        Role::Quiet => [3..=5, 3..=4],
        Role::Key(_) | Role::Treasure => [4..=6, 3..=5],
        Role::End => [10..=11, 6..=7],
    }
}

/// A place for every room in its cell, those joined on a floor in reach of
/// a straight way.
fn areas(plan: &Plan, rng: &mut Rng) -> Option<Vec<Area>> {
    let place = |room: &Room, rng: &mut Rng| {
        let [width, height] = sizes(room.role).map(|size| rng.usize(size));
        Area {
            x: room.cell.x * CELL.0 + rng.usize(BESIDE..=CELL.0 - BESIDE - width),
            y: room.cell.y * CELL.1 + rng.usize(ABOVE..=CELL.1 - BESIDE - height),
            width,
            height,
        }
    };
    let mut areas: Vec<Area> = plan.rooms.iter().map(|room| place(room, rng)).collect();
    for _ in 0..TRIES {
        let apart = plan.links.iter().find(|link| {
            let (a, b) = (plan.rooms[link.from].cell, plan.rooms[link.to].cell);
            a.floor == b.floor && shared((a, b), (areas[link.from], areas[link.to])).is_none()
        });
        let Some(link) = apart else {
            return Some(areas);
        };
        let room = if rng.bool() { link.from } else { link.to };
        areas[room] = place(&plan.rooms[room], rng);
    }
    None
}

/// Where a straight way can go between rooms in the cells next to each
/// other: the first and the last of its rows, or its columns.
fn shared((a, b): (Cell, Cell), (from, to): (Area, Area)) -> Option<(usize, usize)> {
    let span = |area: Area| match a.y == b.y {
        true => (area.y, area.y + area.height),
        false => (area.x, area.x + area.width),
    };
    let (from, to) = (span(from), span(to));
    let (first, end) = (from.0.max(to.0), from.1.min(to.1));
    (first + WAY <= end).then(|| (first, end - WAY))
}

/// Digs a room; a wide one with a corner left standing, more often than not.
fn dig_room(floor: &mut Floor, room: &Room, area: Area, rng: &mut Rng) {
    floor.dig(area);
    if room.role != Role::Fight || area.width < 8 || area.height < 5 || rng.u8(..3) == 0 {
        return;
    }
    let (width, height) = (
        rng.usize(2..=area.width / 3),
        rng.usize(1..=(area.height - 1) / 2),
    );
    let corner = Area {
        x: area.x + if rng.bool() { 0 } else { area.width - width },
        y: area.y + if rng.bool() { 0 } else { area.height - height },
        width,
        height,
    };
    for (x, y) in corner.tiles() {
        floor.ground[y * floor.width + x] = false;
    }
}

/// Digs the way between two rooms next to each other, shut halfway if it is.
fn dig_way(
    floor: &mut Floor,
    (a, b): (Cell, Cell),
    (from, to): (Area, Area),
    passage: Passage,
    rng: &mut Rng,
) {
    let Some((first, last)) = shared((a, b), (from, to)) else {
        return;
    };
    let line = rng.usize(first..=last);
    let mark = match passage {
        Passage::Door(n) => Some(Mark::Door(n)),
        Passage::Spell(spell) => Some(Mark::Spell(spell)),
        Passage::Bolt => Some(Mark::Bolt),
        _ => None,
    };
    let (start, end) = (from.middle(), to.middle());
    if a.y == b.y {
        let (left, right) = (start.0.min(end.0), start.0.max(end.0));
        floor.dig(Area {
            x: left,
            y: line,
            width: right + 1 - left,
            height: WAY,
        });
        // Halfway between the walls, not the middles.
        let gap = if a.x < b.x {
            from.x + from.width + to.x
        } else {
            to.x + to.width + from.x
        };
        let x = gap / 2;
        if let Some(mark) = mark {
            floor.marks.extend((0..WAY).map(|i| (x, line + i, mark)));
        }
        if passage == Passage::Bolt {
            let (x, side) = if a.x < b.x {
                (x - 1, Side::Right)
            } else {
                (x + 1, Side::Left)
            };
            floor.marks.push((x, line, Mark::Arrow(side)));
        }
    } else {
        let (top, bottom) = (start.1.min(end.1), start.1.max(end.1));
        floor.dig(Area {
            x: line,
            y: top,
            width: WAY,
            height: bottom + 1 - top,
        });
        let gap = if a.y < b.y {
            from.y + from.height + to.y
        } else {
            to.y + to.height + from.y
        };
        let y = gap / 2;
        if let Some(mark) = mark {
            floor.marks.extend((0..WAY).map(|i| (line + i, y, mark)));
        }
        if passage == Passage::Bolt {
            let (y, side) = if a.y < b.y {
                (y - 1, Side::Down)
            } else {
                (y + 1, Side::Up)
            };
            floor.marks.push((line, y, Mark::Arrow(side)));
        }
    }
}

/// Whether what's joined on foot is what the plan says, no more, no less.
fn as_planned(plan: &Plan, areas: &[Area], floors: &[Floor]) -> bool {
    let parts: Vec<Vec<usize>> = floors.iter().map(Floor::parts).collect();
    let part = |room: usize| {
        let floor = plan.rooms[room].cell.floor;
        let (x, y) = areas[room].middle();
        (floor, parts[floor][y * floors[floor].width + x])
    };
    // Rooms joined by open ways, as a number each, the least of them.
    let mut joined: Vec<usize> = (0..plan.rooms.len()).collect();
    for _ in 0..plan.rooms.len() {
        for link in plan.links.iter().filter(|l| l.passage == Passage::Open) {
            let least = joined[link.from].min(joined[link.to]);
            (joined[link.from], joined[link.to]) = (least, least);
        }
    }
    (0..joined.len()).all(|a| (0..a).all(|b| (joined[a] == joined[b]) == (part(a) == part(b))))
}

/// Puts `mark` on a free tile of the room, away from the others if it can
/// be: ground all round it, so nothing's shut off by it.
fn put(floor: &mut Floor, area: Area, mark: Mark, rng: &mut Rng) -> Option<()> {
    let round = |(x, y): (usize, usize)| {
        (-1..=1).all(|dy| (-1..=1).all(|dx| floor.is_ground(x as isize + dx, y as isize + dy)))
    };
    let near = |(x, y): (usize, usize)| {
        let distance = |&(mx, my, _): &(usize, usize, Mark)| mx.abs_diff(x).max(my.abs_diff(y));
        floor.marks.iter().map(distance).min().unwrap_or(usize::MAX)
    };
    let free: Vec<_> = area.tiles().filter(|&at| round(at)).collect();
    let best = free.iter().map(|&at| near(at).min(3)).max()?;
    if best == 0 {
        return None;
    }
    let (x, y) = rng.choice(
        free.into_iter()
            .filter(|&at| near(at).min(3) == best)
            .collect::<Vec<_>>(),
    )?;
    floor.marks.push((x, y, mark));
    Some(())
}

/// Puts the ladder of link `n` on the wall above the room.
fn put_ladder(floor: &mut Floor, area: Area, n: usize, rng: &mut Rng) -> Option<()> {
    let walls: Vec<_> = (area.x..area.x + area.width)
        .filter_map(|x| {
            let y = (area.y..area.y + area.height)
                .find(|&y| floor.is_ground(x as isize, y as isize))?;
            // A whole wall over it, and to both sides.
            (-1..=1)
                .all(|dx| {
                    (1..=2).all(|dy| !floor.is_ground(x as isize + dx, y as isize - dy))
                        && floor.is_ground(x as isize + dx, y as isize)
                })
                .then_some((x, y - 1))
        })
        .collect();
    let (x, y) = rng.choice(walls)?;
    floor.marks.push((x, y, Mark::Up(n)));
    Some(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::plan::Wishes;

    /// Plans get drawn, all that's in them marked, once, on the ground, and
    /// every wall high enough to be seen.
    #[test]
    fn plans_are_drawn() {
        for seed in 0..12 {
            let mut rng = Rng::with_seed(seed);
            let plan = Plan::grow(&Wishes::default(), &mut rng).unwrap();
            let floors = draw(&plan, &mut rng).unwrap_or_else(|| panic!("seed {seed}: not drawn"));
            let marks = |is: fn(Mark) -> bool| {
                (floors.iter().flat_map(|f| &f.marks))
                    .filter(|m| is(m.2))
                    .count()
            };
            let roles = |is: fn(Role) -> bool| plan.rooms.iter().filter(|r| is(r.role)).count();
            assert_eq!(marks(|m| m == Mark::End), 1);
            assert_eq!(
                marks(|m| m == Mark::Treasure),
                roles(|r| r == Role::Treasure)
            );
            assert_eq!(
                marks(|m| matches!(m, Mark::Key(_))),
                roles(|r| matches!(r, Role::Key(_)))
            );
            assert_eq!(marks(|m| matches!(m, Mark::Down(_))), 2);
            assert_eq!(marks(|m| matches!(m, Mark::Up(_))), 2);
            assert!(floors[0].entrance.is_some());
            for floor in &floors {
                for x in 0..floor.width as isize {
                    let ground = |y: isize| floor.is_ground(x, y);
                    for y in 1..floor.height as isize {
                        if ground(y) && !ground(y - 1) {
                            assert!(
                                !ground(y - 2) && y >= 2,
                                "seed {seed}: a low wall at {x}, {y}"
                            );
                        }
                    }
                }
                for &(x, y, mark) in &floor.marks {
                    let on_ground = floor.is_ground(x as isize, y as isize);
                    assert_eq!(on_ground, !matches!(mark, Mark::Up(_)), "{mark:?}");
                }
            }
        }
    }
}
