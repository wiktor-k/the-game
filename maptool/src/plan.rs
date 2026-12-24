//! The plan of a dungeon: its rooms, a cell of a grid each, and the ways
//! between them. Grown at random, many times, the best one kept; what's
//! wished for is how long the way through is and what hangs off it.

use std::collections::VecDeque;

use fastrand::Rng;

/// What a dungeon should be like.
#[derive(Clone, Copy, Debug)]
pub struct Wishes {
    /// Rooms from the way in to the end, both counted.
    pub way: usize,
    /// Side ways off it, each to something worth the walk.
    pub branches: usize,
    /// Doors on the way, each with its key down a side way before it.
    pub locks: usize,
    /// Ways back that open from the far side only.
    pub shortcuts: usize,
    /// Floors, the way in on the topmost.
    pub floors: usize,
    /// How many times the way goes down or up.
    pub stairs: usize,
}

impl Default for Wishes {
    fn default() -> Self {
        Self {
            way: 9,
            branches: 4,
            locks: 1,
            shortcuts: 1,
            floors: 2,
            stairs: 2,
        }
    }
}

/// A room's place: its floor, 0 the topmost, and its cell there.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Cell {
    pub floor: usize,
    pub x: usize,
    pub y: usize,
}

/// What a room is for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Role {
    Entrance,
    Fight,
    /// Nothing happens: a rest, a view, someone to talk to.
    Quiet,
    /// The key to door `n` is here.
    Key(usize),
    Treasure,
    End,
}

/// What a way between two rooms is like.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Passage {
    Open,
    /// Down or up, the rooms above each other.
    Stairs,
    /// Door `n`.
    Door(usize),
    /// Opened by a spell, only ever off the way: not everyone has it.
    Spell(Spell),
    /// A bolt on the first room's side: shut till it's drawn there.
    Bolt,
    /// A hole in the first room's floor, down into the second.
    Hole,
}

/// What's in the way, by the spell that deals with it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Spell {
    Fire,
    Ice,
    Rock,
    Care,
}

#[derive(Clone, Copy, Debug)]
pub struct Room {
    pub cell: Cell,
    pub role: Role,
}

#[derive(Clone, Copy, Debug)]
pub struct Link {
    pub from: usize,
    pub to: usize,
    pub passage: Passage,
}

/// Rooms and what joins them. The way through is the first rooms, in
/// order; the side ways come after.
#[derive(Clone, Debug)]
pub struct Plan {
    pub rooms: Vec<Room>,
    pub links: Vec<Link>,
    pub floors: usize,
    /// Of every floor, in cells.
    pub columns: usize,
    pub rows: usize,
    way: usize,
}

/// How many plans are tried for one.
const TRIES: usize = 4000;
/// Rooms round a shortcut, at least: less isn't worth a bolt.
const LAP: usize = 4;

impl Plan {
    /// The best of many plans as wished; `None` when there's none, as for
    /// more side ways than fit.
    pub fn grow(wishes: &Wishes, rng: &mut Rng) -> Option<Self> {
        (0..TRIES)
            .filter_map(|_| Self::grown(wishes, rng))
            .map(|plan| (plan.score(), plan))
            .max_by_key(|(score, _)| *score)
            .map(|(_, plan)| plan)
    }

    /// One plan, if it works out.
    fn grown(wishes: &Wishes, rng: &mut Rng) -> Option<Self> {
        let rooms = wishes.way + wishes.branches * 3 / 2;
        // A little more room than needed, wider than high like the screen.
        let cells = rooms.div_ceil(wishes.floors) * 3 / 2;
        let rows = (1..).find(|r| r * (r + 1) >= cells)?;
        let mut plan = Self {
            rooms: Vec::new(),
            links: Vec::new(),
            floors: wishes.floors,
            columns: rows + 1,
            rows,
            way: wishes.way,
        };
        plan.walk_through(wishes, rng)?;
        let doors = plan.doors(wishes, rng)?;
        plan.side_ways(wishes, &doors, rng)?;
        plan.shortcuts(wishes, rng)?;
        plan.solvable().then_some(plan)
    }

    fn at(&self, cell: Cell) -> Option<usize> {
        self.rooms.iter().position(|r| r.cell == cell)
    }

    /// The free cells beside `cell` on its floor.
    fn free_beside(&self, cell: Cell) -> Vec<Cell> {
        self.beside(cell)
            .filter(|&c| self.at(c).is_none())
            .collect()
    }

    /// The cells beside `cell` on its floor.
    fn beside(&self, Cell { floor, x, y }: Cell) -> impl Iterator<Item = Cell> + use<> {
        let (columns, rows) = (self.columns, self.rows);
        [
            (x.wrapping_sub(1), y),
            (x + 1, y),
            (x, y.wrapping_sub(1)),
            (x, y + 1),
        ]
        .into_iter()
        .filter(move |&(x, y)| x < columns && y < rows)
        .map(move |(x, y)| Cell { floor, x, y })
    }

    fn add(&mut self, cell: Cell, role: Role) -> usize {
        self.rooms.push(Room { cell, role });
        self.rooms.len() - 1
    }

    fn link(&mut self, from: usize, to: usize, passage: Passage) {
        self.links.push(Link { from, to, passage });
    }

    /// The way through, from the bottom of the top floor: a walk that never
    /// crosses itself, going down or up now and then.
    fn walk_through(&mut self, wishes: &Wishes, rng: &mut Rng) -> Option<()> {
        let mut cell = Cell {
            floor: 0,
            x: rng.usize(..self.columns),
            y: self.rows - 1,
        };
        self.add(cell, Role::Entrance);
        // The rooms it leaves by stairs, spread over the way.
        let stairs: Vec<usize> = (1..=wishes.stairs)
            .map(|k| k * wishes.way / (wishes.stairs + 1))
            .collect();
        let mut down = true;
        for i in 1..wishes.way {
            let passage = if stairs.contains(&i) && wishes.floors > 1 {
                if cell.floor + 1 == wishes.floors {
                    down = false;
                } else if cell.floor == 0 {
                    down = true;
                }
                cell.floor = if down { cell.floor + 1 } else { cell.floor - 1 };
                if self.at(cell).is_some() {
                    return None;
                }
                Passage::Stairs
            } else {
                cell = rng.choice(self.free_beside(cell))?;
                Passage::Open
            };
            // Two fights, then a rest; one before the end too.
            let role = if i + 1 == wishes.way {
                Role::End
            } else if i % 3 == 0 || i + 2 == wishes.way {
                Role::Quiet
            } else {
                Role::Fight
            };
            let room = self.add(cell, role);
            self.link(room - 1, room, passage);
        }
        Some(())
    }

    /// Shuts doors on the way, spread over it, never on stairs nor right at
    /// the start. Gives the room before each.
    fn doors(&mut self, wishes: &Wishes, rng: &mut Rng) -> Option<Vec<usize>> {
        let mut before = Vec::new();
        for n in 0..wishes.locks {
            // Its stretch of the way.
            let from = 2.max(n * self.way / wishes.locks);
            let to = ((n + 1) * self.way / wishes.locks).min(self.way) - 1;
            let ways: Vec<usize> = (from..to)
                .filter(|&i| self.links[i].passage == Passage::Open)
                .collect();
            let link = rng.choice(ways)?;
            self.links[link].passage = Passage::Door(n);
            before.push(link);
        }
        Some(before)
    }

    /// The side ways, a room or two long: first those to the keys, before
    /// their doors, then those to treasure, half of them behind a spell.
    fn side_ways(&mut self, wishes: &Wishes, doors: &[usize], rng: &mut Rng) -> Option<()> {
        let mut hosts = Vec::new();
        for n in 0..wishes.branches.max(doors.len()) {
            // A key's not in sight of its door, nor behind the last one.
            let (from, to, role) = match doors.get(n) {
                Some(&door) => {
                    let last = n.checked_sub(1).map_or(0, |last| doors[last] + 1);
                    (last, door, Role::Key(n))
                }
                None => (1, self.way - 1, Role::Treasure),
            };
            let free: Vec<usize> = (from..to)
                .filter(|host| !hosts.contains(host))
                .filter(|&host| !self.free_beside(self.rooms[host].cell).is_empty())
                .collect();
            let host = rng.choice(free)?;
            hosts.push(host);
            let mut room = host;
            let long = rng.u8(..3) == 0;
            for more in (0..=usize::from(long)).rev() {
                let cell = rng.choice(self.free_beside(self.rooms[room].cell))?;
                let role = if more == 0 { role } else { Role::Fight };
                let next = self.add(cell, role);
                let passage = match role {
                    Role::Treasure if rng.bool() => {
                        let spells = [Spell::Fire, Spell::Ice, Spell::Rock, Spell::Care];
                        Passage::Spell(rng.choice(spells)?)
                    }
                    _ => Passage::Open,
                };
                self.link(room, next, passage);
                room = next;
            }
        }
        Some(())
    }

    /// Joins rooms that are near but a long walk apart, from the later one
    /// back: by a bolt beside, a hole to the floor below.
    fn shortcuts(&mut self, wishes: &Wishes, rng: &mut Rng) -> Option<()> {
        for _ in 0..wishes.shortcuts {
            let mut found = Vec::new();
            for later in 0..self.way {
                let walk = self.walk_from(later, &|_| true);
                let cell = self.rooms[later].cell;
                let below = Cell {
                    floor: cell.floor + 1,
                    ..cell
                };
                let ways =
                    (self.beside(cell).map(|c| (c, Passage::Bolt))).chain([(below, Passage::Hole)]);
                for (cell, passage) in ways {
                    if let Some(room) = self.at(cell).filter(|&room| room < later)
                        && let Some(steps) = walk[room].filter(|&steps| steps >= LAP)
                    {
                        found.push((steps, later, room, passage));
                    }
                }
            }
            // One of the longest walks saved.
            found.sort_unstable_by_key(|&(steps, ..)| std::cmp::Reverse(steps));
            found.truncate(2);
            let (_, from, to, passage) = rng.choice(found)?;
            self.link(from, to, passage);
        }
        Some(())
    }

    /// How many ways lead to each room from `start`, through those that
    /// `open` lets through: at least so many.
    fn walk_from(&self, start: usize, open: &dyn Fn(Passage) -> bool) -> Vec<Option<usize>> {
        let mut steps = vec![None; self.rooms.len()];
        steps[start] = Some(0);
        let mut next = VecDeque::from([start]);
        while let Some(room) = next.pop_front() {
            for link in self.links.iter().filter(|l| open(l.passage)) {
                let to = match link.passage {
                    _ if link.from == room => link.to,
                    Passage::Bolt | Passage::Hole => continue,
                    _ if link.to == room => link.from,
                    _ => continue,
                };
                if steps[to].is_none() {
                    steps[to] = steps[room].map(|s| s + 1);
                    next.push_back(to);
                }
            }
        }
        steps
    }

    /// The rooms walked through to the end, fetching every key on the way,
    /// as its door comes up; `None` when a key's behind its own door.
    pub fn least_walk(&self) -> Option<usize> {
        let keys = |n: usize| self.rooms.iter().position(|r| r.role == Role::Key(n));
        let mut have = 0;
        let mut room = 0;
        let mut walked = 0;
        loop {
            let target = keys(have).unwrap_or(self.way - 1);
            walked += self.walk_from(room, &|p| match p {
                Passage::Door(n) => n < have,
                Passage::Spell(_) => false,
                _ => true,
            })[target]?;
            if keys(have).is_none() {
                return Some(walked);
            }
            (room, have) = (target, have + 1);
        }
    }

    /// Whether it can be played through, and every room left again.
    fn solvable(&self) -> bool {
        self.least_walk().is_some()
            && self.walk_from(0, &|_| true).iter().all(Option::is_some)
            && (0..self.rooms.len()).all(|room| self.walk_from(room, &|_| true)[0].is_some())
    }

    /// The ways out of `room`.
    pub fn ways(&self, room: usize) -> usize {
        let there = |l: &&Link| l.from == room || l.to == room;
        self.links.iter().filter(there).count()
    }

    /// How good a plan it is: turns on the way, side ways spread over it,
    /// no more of a square than needed, and shortcuts that save a lot.
    fn score(&self) -> i32 {
        let cell = |i: usize| self.rooms[i].cell;
        let step = |i: usize| {
            let (a, b) = (cell(i), cell(i + 1));
            (
                b.x as i32 - a.x as i32,
                b.y as i32 - a.y as i32,
                b.floor as i32 - a.floor as i32,
            )
        };
        let turns = (1..self.way - 1)
            .filter(|&i| step(i) != step(i - 1))
            .count() as i32;
        // Rooms on the way in a row that are only walked through.
        let mut run = 0;
        let mut dull = 0;
        for room in 0..self.way {
            run = if self.ways(room) > 2 { 0 } else { run + 1 };
            dull += i32::from(run > 2) * run;
        }
        let shut = |l: &Link| Link {
            passage: match l.passage {
                Passage::Bolt | Passage::Hole => Passage::Door(usize::MAX),
                p => p,
            },
            ..*l
        };
        let without = Self {
            links: self.links.iter().map(shut).collect(),
            ..self.clone()
        };
        let saved: i32 = (self.links.iter())
            .filter(|l| matches!(l.passage, Passage::Bolt | Passage::Hole))
            .filter_map(|l| {
                let open = |p| p != Passage::Door(usize::MAX);
                without.walk_from(l.from, &open)[l.to].map(|s| s as i32)
            })
            .sum();
        2 * turns + 2 * saved - 3 * dull
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Every plan can be played through, with what was wished for in it.
    #[test]
    fn plans_are_as_wished() {
        for (seed, wishes) in [
            (1, Wishes::default()),
            (
                2,
                Wishes {
                    way: 5,
                    branches: 1,
                    locks: 0,
                    shortcuts: 0,
                    floors: 1,
                    stairs: 0,
                },
            ),
            (
                3,
                Wishes {
                    way: 14,
                    branches: 6,
                    locks: 2,
                    shortcuts: 2,
                    floors: 3,
                    stairs: 3,
                },
            ),
        ] {
            let plan = Plan::grow(&wishes, &mut Rng::with_seed(seed)).expect("no plan");
            assert!(plan.solvable());
            let links =
                |is: fn(Passage) -> bool| plan.links.iter().filter(|l| is(l.passage)).count();
            assert_eq!(links(|p| matches!(p, Passage::Door(_))), wishes.locks);
            assert_eq!(links(|p| p == Passage::Stairs), wishes.stairs);
            assert_eq!(
                links(|p| matches!(p, Passage::Bolt | Passage::Hole)),
                wishes.shortcuts
            );
            let ends = |r: &&Room| matches!(r.role, Role::Key(_) | Role::Treasure);
            assert_eq!(plan.rooms.iter().filter(ends).count(), wishes.branches);
            // A room a cell.
            for (i, room) in plan.rooms.iter().enumerate() {
                assert_eq!(plan.at(room.cell), Some(i));
            }
            // At least the whole way, and the keys' side ways twice.
            assert!(plan.least_walk().unwrap() >= wishes.way - 1 + 2 * wishes.locks);
        }
    }

    /// The same seed gives the same plan.
    #[test]
    fn a_seed_is_a_plan() {
        let cells = |seed| {
            let plan = Plan::grow(&Wishes::default(), &mut Rng::with_seed(seed)).unwrap();
            plan.rooms.iter().map(|r| r.cell).collect::<Vec<_>>()
        };
        assert_eq!(cells(7), cells(7));
        assert_ne!(cells(7), cells(8));
    }
}
