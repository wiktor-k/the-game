//! Techniques reaching more than one monster, a line or a zone of them (see
//! [`Reach`]): whom they reach, and how they play out, from where everyone
//! stands. Points are sprites' middles.

use embedded_graphics::prelude::*;

use crate::{actor::Dir, battle::MAX_ENEMIES, skills::Reach};

/// How far either side of its line a line reaches, in pixels.
pub const LINE_REACH: i32 = 10;
/// Pixels a tick a dash or a shuriken goes, and a stone.
const SPEED: i32 = 4;
const STONE_SPEED: i32 = 3;
/// How far a dash and the stone go past the last monster.
const PAST: i32 = 20;
/// A dash's pause at its end, and the way back.
const HOLD: u16 = 10;
const BACK: u16 = 8;
/// Ticks of the throw before the stone flies.
const THROW: u16 = 6;
/// A zone's turn round its monster, in ticks.
const TURN: u16 = 32;
/// How far short of its monster the user stops to spin.
const SHORT: i32 = 12;
/// Petals in a spin.
const PETALS: usize = 6;
/// Points round a circle 64 across: cosines and sines.
pub(crate) const ROUND: [(i32, i32); 32] = [
    (64, 0),
    (63, 12),
    (59, 24),
    (53, 36),
    (45, 45),
    (36, 53),
    (24, 59),
    (12, 63),
    (0, 64),
    (-12, 63),
    (-24, 59),
    (-36, 53),
    (-45, 45),
    (-53, 36),
    (-59, 24),
    (-63, 12),
    (-64, 0),
    (-63, -12),
    (-59, -24),
    (-53, -36),
    (-45, -45),
    (-36, -53),
    (-24, -59),
    (-12, -63),
    (0, -64),
    (12, -63),
    (24, -59),
    (36, -53),
    (45, -45),
    (53, -36),
    (59, -24),
    (63, -12),
];
/// Facing round, spinning.
const SPIN: [Dir; 4] = [Dir::Down, Dir::Left, Dir::Up, Dir::Right];

/// How far round its monster a zone reaches, and how far out the shuriken
/// or the petals go round it, in pixels: the shuriken flies wider. The
/// spin's is also a mastered spell's zone (Fire★).
fn zone(reach: Reach) -> (i32, i32) {
    match reach {
        Reach::Shuriken => (36, 32),
        _ => (32, 28),
    }
}

fn len(v: Point) -> i32 {
    (v.x * v.x + v.y * v.y).isqrt()
}

/// `k` in `n` of the way from `a` to `b`.
fn lerp(a: Point, b: Point, k: u16, n: u16) -> Point {
    a + (b - a) * i32::from(k) / i32::from(n.max(1))
}

/// How far along the line from `from` through `to` `at` is, and how far
/// off it.
fn along(from: Point, to: Point, at: Point) -> (i32, i32) {
    let (d, v) = (to - from, at - from);
    let l = len(d).max(1);
    (
        (v.x * d.x + v.y * d.y) / l,
        (v.x * d.y - v.y * d.x).abs() / l,
    )
}

/// Whether a technique done `reach`'s way from `from` at `to` reaches `at`:
/// on the line from one through the other and on, or round `to`.
pub fn reaches(reach: Reach, from: Point, to: Point, at: Point) -> bool {
    match reach {
        Reach::One => at == to,
        Reach::Dash | Reach::Stone => {
            let (ahead, off) = along(from, to, at);
            ahead > 0 && off <= LINE_REACH
        }
        Reach::Shuriken | Reach::Spin => len(at - to) <= zone(reach).0,
    }
}

/// How a technique plays out: the user dashes along its line, the stone
/// skips from monster to monster along it, the shuriken flies round its
/// zone, or the user spins there in a swirl of petals.
pub struct Course {
    reach: Reach,
    from: Point,
    to: Point,
    /// From `from` towards `to`, 64 long.
    unit: Point,
    /// Where round `to` a zone's turn starts: the side facing the user.
    start: usize,
    /// Ticks to the far end of a dash, the stone's last stop, the start
    /// of the turn round a zone.
    go: u16,
    /// How far a dash goes.
    far: i32,
    /// The stone's stops, and when it gets to each.
    stops: heapless::Vec<(Point, u16), { MAX_ENEMIES + 1 }>,
}

impl Course {
    /// From `from` at `to`, reaching `foes`: monsters' numbers and middles.
    pub fn new(reach: Reach, from: Point, to: Point, foes: &[(usize, Point)]) -> Course {
        let unit = (to - from) * 64 / len(to - from).max(1);
        let start = (0..ROUND.len())
            .max_by_key(|&k| {
                let (x, y) = ROUND[k];
                (from - to).x * x + (from - to).y * y
            })
            .unwrap_or(0);
        let ahead = |at: Point| along(from, to, at).0;
        let far = foes.iter().map(|&(_, at)| ahead(at)).max().unwrap_or(0) + PAST;
        let mut course = Course {
            reach,
            from,
            to,
            unit,
            start,
            go: 0,
            far,
            stops: heapless::Vec::new(),
        };
        course.go = match reach {
            Reach::One => 0,
            Reach::Dash => (far / SPEED) as u16,
            Reach::Stone => {
                let mut order: heapless::Vec<Point, MAX_ENEMIES> =
                    foes.iter().map(|&(_, at)| at).collect();
                order.sort_unstable_by_key(|&at| ahead(at));
                let (mut at, mut t) = (from, THROW);
                for stop in order.into_iter().chain([from + unit * far / 64]) {
                    t += (len(stop - at) / STONE_SPEED).max(4) as u16;
                    let _ = course.stops.push((stop, t));
                    at = stop;
                }
                t
            }
            Reach::Shuriken => (len(course.round(0) - from) / SPEED).max(1) as u16,
            Reach::Spin => (len(course.spot()) / SPEED).max(1) as u16,
        };
        course
    }

    /// Until when it cuts, in ticks.
    pub fn cutting(&self) -> u16 {
        match self.reach {
            Reach::One | Reach::Dash | Reach::Stone => self.go,
            Reach::Shuriken | Reach::Spin => self.go + TURN,
        }
    }

    /// When each of `foes` is hit, in ticks, by their numbers; 0 for the
    /// rest: when what cuts passes closest.
    pub fn hits(&self, foes: &[(usize, Point)]) -> [u16; MAX_ENEMIES] {
        let mut hits = [0; MAX_ENEMIES];
        for &(e, at) in foes {
            let closest = (1..=self.cutting().max(1))
                .filter_map(|t| Some((len(self.mover(t)? - at), t)))
                .min();
            hits[e] = closest.map_or(1, |(_, t)| t);
        }
        hits
    }

    /// How long it takes.
    pub fn end(&self) -> u16 {
        match self.reach {
            Reach::One | Reach::Stone => self.go,
            Reach::Dash => self.go + HOLD + BACK,
            Reach::Shuriken => self.go * 2 + TURN,
            Reach::Spin => self.go + TURN + BACK,
        }
    }

    /// The point `step`s of [`ROUND`] round a zone's turn.
    fn round(&self, step: usize) -> Point {
        let (x, y) = ROUND[(self.start + step) % ROUND.len()];
        self.to + Point::new(x, y) * zone(self.reach).1 / 64
    }

    /// Where the user spins, from where they stand.
    fn spot(&self) -> Point {
        self.to - self.from - self.unit * SHORT / 64
    }

    /// Where what cuts is `t` ticks in, while it shows: the dashing user,
    /// the stone, the shuriken, the first petal.
    pub fn mover(&self, t: u16) -> Option<Point> {
        let turn = |t: u16| usize::from(t) * ROUND.len() / usize::from(TURN);
        match self.reach {
            Reach::One => None,
            Reach::Dash => Some(self.from + self.user(t).0),
            Reach::Stone => {
                let (mut at, mut left) = (self.from, THROW);
                for &(stop, when) in &self.stops {
                    if (left..=when).contains(&t) {
                        // Arcing, as high as a quarter of the way.
                        let (k, n) = (i32::from(t - left), i32::from(when - left).max(1));
                        let lift = len(stop - at) * k * (n - k) / (n * n);
                        return Some(lerp(at, stop, t - left, when - left) - Point::new(0, lift));
                    }
                    (at, left) = (stop, when);
                }
                None
            }
            Reach::Shuriken => {
                let (go, edge) = (self.go, self.round(0));
                match t {
                    _ if t <= go => Some(lerp(self.from, edge, t, go)),
                    _ if t <= go + TURN => Some(self.round(turn(t - go))),
                    _ if t <= self.end() => Some(lerp(edge, self.from, t - go - TURN, go)),
                    _ => None,
                }
            }
            Reach::Spin => (self.go..=self.go + TURN)
                .contains(&t)
                .then(|| self.round(turn(t - self.go))),
        }
    }

    /// The user `t` ticks in: from where they stand, facing, and whether
    /// striking a pose.
    pub fn user(&self, t: u16) -> (Point, Dir, bool) {
        let (go, face) = (self.go, Dir::towards(self.from, self.to));
        match self.reach {
            Reach::One => (Point::zero(), face, false),
            Reach::Dash => {
                let far = self.unit * self.far / 64;
                let at = match t {
                    _ if t <= go => self.unit * SPEED * i32::from(t) / 64,
                    _ if t <= go + HOLD => far,
                    _ => lerp(far, Point::zero(), t - go - HOLD, BACK),
                };
                (at, face, true)
            }
            Reach::Stone => (Point::zero(), face, t < THROW + 4),
            // Throwing it, and catching it.
            Reach::Shuriken => (Point::zero(), face, t < 6 || t + 6 > self.end()),
            Reach::Spin => match t {
                _ if t <= go => (lerp(Point::zero(), self.spot(), t, go), face, true),
                _ if t <= go + TURN => (self.spot(), SPIN[usize::from(t / 2) % 4], true),
                _ => (
                    lerp(self.spot(), Point::zero(), t - go - TURN, BACK),
                    face,
                    true,
                ),
            },
        }
    }

    /// Afterimages of the dashing user, from where they stand.
    pub fn trail(&self, t: u16) -> [Option<Point>; 2] {
        let behind = |k: u16| {
            (self.reach == Reach::Dash && t <= self.go && t >= k).then(|| self.user(t - k).0)
        };
        [behind(2), behind(4)]
    }

    /// The petals swirling round a spin.
    pub fn petals(&self, t: u16) -> impl Iterator<Item = Point> + '_ {
        let first = self.mover(t).filter(|_| self.reach == Reach::Spin);
        first.into_iter().flat_map(move |_| {
            let step = usize::from(t - self.go) * ROUND.len() / usize::from(TURN);
            (0..PETALS).map(move |p| self.round(step + p * ROUND.len() / PETALS))
        })
    }

    /// The dots showing where it'll reach, while aiming: its line, from
    /// past the user to past the last monster, or its zone's edge.
    pub fn guide(&self) -> impl Iterator<Item = Point> + '_ {
        let line = self
            .reach
            .line()
            .then(|| (10..self.far).filter(|i| i % 4 < 2))
            .into_iter()
            .flatten()
            .map(|i| self.from + self.unit * i / 64);
        let zone = self
            .reach
            .zone()
            .then_some(ROUND)
            .into_iter()
            .flatten()
            .map(|(x, y)| self.to + Point::new(x, y) * zone(self.reach).0 / 64);
        line.chain(zone)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const FROM: Point = Point::new(0, 0);

    #[test]
    fn a_line_reaches_on_past_its_monster_and_a_zone_round_it() {
        let to = Point::new(40, 0);
        let reach = |reach, x, y| reaches(reach, FROM, to, Point::new(x, y));
        assert!(reach(Reach::Dash, 80, 8) && reach(Reach::Stone, 20, -10));
        assert!(!reach(Reach::Dash, 80, 14) && !reach(Reach::Dash, -20, 0));
        let (spin, shuriken) = (zone(Reach::Spin).0, zone(Reach::Shuriken).0);
        assert!(reach(Reach::Spin, 40, spin) && !reach(Reach::Spin, 40, spin + 1));
        // The shuriken's wider.
        assert!(shuriken > spin);
        assert!(reach(Reach::Shuriken, 40, shuriken) && !reach(Reach::Shuriken, 40, shuriken + 1));
    }

    #[test]
    fn what_cuts_reaches_each_in_turn() {
        let foes = [(2, Point::new(80, 0)), (0, Point::new(40, 0))];
        for reach in [Reach::Dash, Reach::Stone] {
            let course = Course::new(reach, FROM, Point::new(40, 0), &foes);
            let hits = course.hits(&foes);
            // The nearer first, both before the end.
            assert!(0 < hits[0] && hits[0] < hits[2] && hits[2] <= course.end());
            assert_eq!(hits[1], 0);
            let at = |e: usize| course.mover(hits[e]).unwrap();
            assert!(len(at(0) - foes[1].1) <= SPEED && len(at(2) - foes[0].1) <= SPEED);
        }
        // A dash ends past the last, and back.
        let course = Course::new(Reach::Dash, FROM, Point::new(40, 0), &foes);
        assert!(course.user(course.go).0.x >= 80 + PAST - SPEED);
        assert_eq!(course.user(course.end()).0, Point::zero());
    }

    #[test]
    fn a_zone_is_gone_round() {
        let to = Point::new(60, 0);
        let foes = [
            (0, to),
            (1, to + Point::new(0, 20)),
            (3, to + Point::new(20, 0)),
        ];
        for reach in [Reach::Shuriken, Reach::Spin] {
            let course = Course::new(reach, FROM, to, &foes);
            let hits = course.hits(&foes);
            // Round from the user's side, over the top: the one aimed at
            // first, then the far one, then the one below.
            assert!(course.go <= hits[0] && hits[0] < hits[3] && hits[3] < hits[1]);
            assert!(hits[1] <= course.go + TURN && course.go + TURN <= course.end());
        }
        let spin = Course::new(Reach::Spin, FROM, to, &foes);
        assert_eq!(spin.petals(spin.go).count(), PETALS);
        assert_eq!(spin.user(spin.end()).0, Point::zero());
    }
}
