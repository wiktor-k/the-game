//! Fishing, with the Fishing Rod. Fish swim in a map's `fishing`
//! rectangles, shadows in the water ([`Pond`]), each one of the water's
//! catches. Facing one, A held charges a cast, a bar under the leader
//! filling and emptying again; let go, the float flies out as far, the
//! fuller the farther. A fish near it comes over, nibbles (A then scares
//! it off) and bites, a "!": the bait's taken, and A in time hooks it.
//! Then the fight: A held reels in, the line straining, a bar under the
//! leader filling, slowly while the fish is calm, fast while it thrashes;
//! let go, it empties, and a thrashing fish runs with the line. Full, the
//! line snaps; brought in near the bank, it's caught. B before a bite
//! reels in, the bait kept. A bait for big fish only brings big ones,
//! from farther. A shadow is the shape of what it is. Things lying in the
//! water (a map's `catch` points) don't swim: the float landing on one,
//! the hook catches on it, no bait taken, and it comes in without a
//! fight, once. Fish keep away from them.

use embedded_graphics::{
    pixelcolor::Rgb565,
    prelude::*,
    primitives::{Ellipse, Line, PrimitiveStyle, Rectangle},
};

use crate::{
    Buttons,
    actor::{Actor, Dir},
    assets::{self, Lying, Sfx, Water},
    items::{self, Gain},
    map::Map,
    npc::roll,
    ui,
};

/// Sub-pixels a pixel, for the float and the fish moving slowly.
const SUB: i32 = 64;
/// Out from where the line goes out, in pixels: the nearest and the
/// farthest a cast lands (where there's water), how far past the nearest
/// water a fish is landed, and how far out a running fish is gone.
const NEAREST: i32 = 8;
const FARTHEST: i32 = 44;
const LAND: i32 = 6;
const GONE: i32 = 52;
/// Ticks: the cast bar filling (and as long emptying), the float flying
/// out, a nibble, a bite left to hook, the catch held up, a fish winding
/// up to thrash.
const CHARGE: u16 = 50;
const FLY: u16 = 14;
const NIBBLE: u16 = 12;
const BITE: u16 = 30;
const HOLD: u16 = 60;
const TELL: u16 = 16;
/// Hooked, a fish runs off with the line first, sub-pixels a tick, at
/// least so many pixels and past [`LAND`] by so many more.
const RUN_SPEED: i32 = 22;
const RUN: i32 = 4;
const RUN_PAST: i32 = 10;
/// The line's strain when it snaps, and how fast it eases when let go.
const FULL: u16 = 1000;
const EASE: u16 = 16;
/// A fish within this many pixels of the float may notice it, one tick
/// in this many (in the rain, twice as often); small and big, and a big
/// one at bait for big fish only.
const NOTICE: (i32, i32, i32) = (16, 22, 32);
const NOTICES: (u32, u32) = (50, 25);
/// Fish at most in a water, and one for so many square pixels of it.
const PER_WATER: usize = 4;
const FISH_AREA: u32 = 800;
/// A catch rarer than this (of the water's weights) is a big fish.
const BIG_BELOW: u8 = 20;
/// Ticks before a fish caught is replaced.
const RESPAWN: u16 = 600;
/// How fast fish swim, sub-pixels a tick: about, small and big; coming to
/// the float, faster; fleeing.
const SWIM: (i32, i32) = (12, 7);
const FLEE: i32 = 38;
/// How light the water is in a fish's shadow, in eighths; how big a
/// shadow is at most, pixels.
pub const SHADOW_LIGHT: u8 = 6;
const SHADOW: u32 = 10;
/// The hook catches on something lying in the water within this many
/// pixels of the float, this many ticks after it lands.
const SNAG: i32 = 6;
const SNAGGING: u16 = 20;
/// Fish keep this far from what's lying in the water, pixels: by it, it's
/// all there is to catch.
pub const KEEP: i32 = 64;
/// The most fish on a map: a harbour's waters, `PER_WATER` each.
pub const MAX_FISH: usize = 36;

/// How a fish fights: how fast it's reeled in and runs, sub-pixels a
/// tick; ticks calm and thrashing, at least and at most; and how much the
/// line strains a tick reeling it in, calm and thrashing (of [`FULL`]).
struct Fight {
    reel: i32,
    run: i32,
    calm: (u16, u16),
    thrash: (u16, u16),
    tug: u16,
    pull: u16,
}
const SMALL: Fight = Fight {
    reel: 8,
    run: 6,
    calm: (70, 130),
    thrash: (30, 45),
    tug: 3,
    pull: 18,
};
const BIG: Fight = Fight {
    reel: 6,
    run: 5,
    calm: (60, 110),
    thrash: (40, 60),
    tug: 4,
    pull: 24,
};
/// Something lying in the water: heavy, but it doesn't fight.
const STILL: Fight = Fight {
    reel: 8,
    run: 0,
    calm: (u16::MAX, u16::MAX),
    thrash: (1, 2),
    tug: 2,
    pull: 0,
};

const ROD: Rgb565 = Rgb565::new(21, 27, 7);
const ROD_SHADE: Rgb565 = Rgb565::new(13, 16, 5);
const LINE: Rgb565 = Rgb565::new(28, 57, 28);
const RIPPLE: Rgb565 = Rgb565::new(26, 61, 31);
const INK: Rgb565 = Rgb565::new(2, 6, 3);
const RED: Rgb565 = Rgb565::new(28, 14, 9);
/// The float, top down: `#` ink, `r` red, `w` white.
const FLOAT: [&str; 4] = [".#.", "#r#", "#w#", ".#."];
/// Drops thrown up by a bite, around the float.
const SPLASH: [(i32, i32); 7] = [
    (-3, 0),
    (-2, -2),
    (0, -3),
    (2, -2),
    (3, 0),
    (-1, -1),
    (1, -1),
];
/// A fish, its shadow swimming in a water; or something lying there.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Fish {
    /// Where it is, and where it's going, in sub-pixels on the map.
    at: Point,
    to: Point,
    /// Ticks before it swims on, about.
    wait: u16,
    /// Which of the map's waters it's in.
    water: u8,
    /// What it is, caught.
    catch: Gain,
    big: bool,
    state: Swim,
    /// Which way it faces: left, as its icon, or mirrored.
    left: bool,
    /// What it is if it's lying in the water: it doesn't swim.
    lying: Option<&'static Lying>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Swim {
    About,
    /// To the float, and there.
    Coming,
    AtFloat,
    Hooked,
    Fleeing,
}

/// The fish of the map's waters, and those caught to come back.
#[derive(Default)]
pub struct Pond {
    fish: heapless::Vec<Fish, MAX_FISH>,
    /// The water a fish caught comes back to, and ticks till then.
    coming: heapless::Vec<(u8, u16), MAX_FISH>,
    /// Their own dice, so they don't change the game's.
    rng: u32,
}

/// One of `catches` by how often, the weight with it; a card only with
/// the Cards to keep it in (`case`).
fn pick(catches: &[(Gain, u8)], case: bool, rng: &mut u32) -> Option<(Gain, u8)> {
    let choice = items::pick(catches, case, rng)?;
    catches.iter().copied().find(|&(gain, _)| gain == choice)
}

/// A point in `water` that's water, away from what lies `still` there, in
/// sub-pixels, if one's found.
fn somewhere(map: &Map, water: &Water, still: &[Point], rng: &mut u32) -> Option<Point> {
    let area = water.area.offset(-4);
    (0..8).find_map(|_| {
        let x = area.top_left.x + (roll(rng) % area.size.width.max(1)) as i32;
        let y = area.top_left.y + (roll(rng) % area.size.height.max(1)) as i32;
        let at = Point::new(x, y);
        let wet = map.fishing_at(at).is_some();
        (wet && !by(still, at * SUB)).then_some(at * SUB)
    })
}

/// Whether `at` is by what lies `still` in the water, in sub-pixels.
fn by(still: &[Point], at: Point) -> bool {
    still.iter().any(|&s| {
        let d = (at - s) / SUB;
        d.x.abs().max(d.y.abs()) < KEEP
    })
}

impl Pond {
    /// What's lying in `map`'s waters, unless caught (its flag set in
    /// `flags`), and fish in each, by its size, away from it: what each is
    /// from its catches. A card only with the Cards, `case`.
    pub fn stock(map: &Map, case: bool, flags: &[bool], seed: u32) -> Self {
        let mut pond = Pond {
            rng: seed | 1,
            ..Pond::default()
        };
        for lying in map.lying() {
            let water = map.waters().iter().position(|w| w.area.contains(lying.at));
            let card = matches!(lying.catch, Gain::Card(_));
            if let Some(w) = water
                && !flags[usize::from(lying.flag)]
                && (case || !card)
            {
                let _ = pond.fish.push(Fish {
                    at: lying.at * SUB,
                    to: lying.at * SUB,
                    wait: 0,
                    water: w as u8,
                    catch: lying.catch,
                    big: false,
                    state: Swim::About,
                    left: true,
                    lying: Some(lying),
                });
            }
        }
        for (w, water) in map.waters().iter().enumerate() {
            let size = water.area.size;
            let count = ((size.width * size.height / FISH_AREA) as usize).clamp(1, PER_WATER);
            for _ in 0..count {
                pond.spawn(map, w, case);
            }
        }
        pond
    }

    /// A new fish in water `w`, if there's room and water.
    fn spawn(&mut self, map: &Map, w: usize, case: bool) {
        let Some(water) = map.waters().get(w) else {
            return;
        };
        let Some((catch, weight)) = pick(water.catches, case, &mut self.rng) else {
            return;
        };
        let still = self.still();
        let (Some(at), Some(to)) = (
            somewhere(map, water, &still, &mut self.rng),
            somewhere(map, water, &still, &mut self.rng),
        ) else {
            return;
        };
        let _ = self.fish.push(Fish {
            at,
            to,
            wait: (roll(&mut self.rng) % 60) as u16,
            water: w as u8,
            catch,
            big: weight < BIG_BELOW,
            state: Swim::About,
            left: true,
            lying: None,
        });
    }

    /// Where things lie in the water, in sub-pixels.
    fn still(&self) -> heapless::Vec<Point, MAX_FISH> {
        let lying = self.fish.iter().filter_map(|fish| fish.lying);
        lying.map(|lying| lying.at * SUB).collect()
    }

    /// A tick: each fish swims on, about its water, to the float or away
    /// from it, turning back short of what's lying there; with no line in
    /// (`fishing` not), those at it swim off. One caught comes back after
    /// a while.
    pub fn swim(&mut self, map: &Map, case: bool, fishing: bool) {
        let still = self.still();
        let rng = &mut self.rng;
        for fish in &mut self.fish {
            let speed = if fish.big { SWIM.1 } else { SWIM.0 };
            if !fishing && matches!(fish.state, Swim::Coming | Swim::AtFloat | Swim::Hooked) {
                fish.state = Swim::About;
            }
            if fish.lying.is_some() {
                continue;
            }
            let was = fish.at;
            match fish.state {
                Swim::About if fish.wait > 0 => fish.wait -= 1,
                Swim::About => {
                    if (fish.step(speed) || fish.shy(was, &still))
                        && let Some(water) = map.waters().get(usize::from(fish.water))
                    {
                        fish.to = somewhere(map, water, &still, rng).unwrap_or(fish.at);
                        fish.wait = 20 + (roll(rng) % 70) as u16;
                    }
                }
                Swim::Coming => {
                    fish.step(speed * 3 / 2);
                }
                Swim::Fleeing => {
                    if fish.step(FLEE) || fish.shy(was, &still) {
                        fish.state = Swim::About;
                    }
                }
                Swim::AtFloat | Swim::Hooked => {}
            }
        }
        for (_, left) in &mut self.coming {
            *left = left.saturating_sub(1);
        }
        while let Some(i) = self.coming.iter().position(|&(_, left)| left == 0) {
            let (w, _) = self.coming.swap_remove(i);
            self.spawn(map, usize::from(w), case);
        }
    }

    /// Fish `i` off to somewhere else in its water, away from the float.
    fn flee(&mut self, map: &Map, i: usize) {
        let still = self.still();
        let water = map.waters().get(usize::from(self.fish[i].water));
        let to = water.and_then(|water| somewhere(map, water, &still, &mut self.rng));
        let fish = &mut self.fish[i];
        (fish.state, fish.to) = (Swim::Fleeing, to.unwrap_or(fish.at));
    }

    /// Fish `i`, caught: gone, another coming in its water in a while;
    /// something lying there, gone for good.
    fn caught(&mut self, i: usize) {
        let fish = self.fish.remove(i);
        if fish.lying.is_none() {
            let _ = self.coming.push((fish.water, RESPAWN));
        }
    }

    /// No fish, for tests.
    #[cfg(test)]
    pub fn clear(&mut self) {
        self.fish.clear();
        self.coming.clear();
    }

    /// A fish at `at` (in pixels) in water `water`, what it is, for tests.
    #[cfg(test)]
    pub fn put(&mut self, at: Point, water: u8, catch: Gain, big: bool) {
        let _ = self.fish.push(Fish {
            at: at * SUB,
            to: at * SUB,
            wait: u16::MAX,
            water,
            catch,
            big,
            state: Swim::About,
            left: true,
            lying: None,
        });
    }

    /// Where each fish is, in pixels, and its water, for tests.
    #[cfg(test)]
    pub fn fish(&self) -> impl Iterator<Item = (Point, u8)> + '_ {
        self.fish.iter().map(|f| (f.at / SUB, f.water))
    }

    /// The shadows: for each fish, its top left on the map, its size and
    /// its shape, its catch's icon's: a row of pixels each, the leftmost
    /// the highest bit.
    pub fn shadows(&self) -> impl Iterator<Item = (Point, Size, heapless::Vec<u16, 16>)> + '_ {
        self.fish.iter().map(|fish| {
            let icon = match fish.catch {
                Gain::Item(item) => assets::ITEMS[item].icon,
                Gain::Card(_) | Gain::Cards => &assets::CARD_ICON,
            };
            let (size, shape) = icon.shape(Size::new(SHADOW, SHADOW), !fish.left);
            let at = fish.at / SUB - size / 2;
            (at, size, shape)
        })
    }
}

impl Fish {
    /// A step toward where it's going, `speed` sub-pixels at most, turned
    /// that way; whether it's there.
    fn step(&mut self, speed: i32) -> bool {
        let d = self.to - self.at;
        let len = d.x.abs().max(d.y.abs());
        if len <= speed {
            self.at = self.to;
            return true;
        }
        if d.x != 0 {
            self.left = d.x < 0;
        }
        self.at += Point::new(d.x * speed / len, d.y * speed / len);
        false
    }

    /// Back where it `was` and stopping there, if it's just come by what
    /// lies `still` in the water: whether it has.
    fn shy(&mut self, was: Point, still: &[Point]) -> bool {
        let shy = by(still, self.at) && !by(still, was);
        if shy {
            (self.at, self.to) = (was, was);
        }
        shy
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Mood {
    Calm,
    /// Winding up to thrash.
    Tell,
    Thrash,
}

#[derive(Clone, Copy)]
enum Phase {
    /// A held: ticks so far.
    Charging(u16),
    /// The float flying out: ticks so far.
    Flying(u16),
    /// The float in the water: the fish coming to it or at it, if any,
    /// ticks till it nibbles or bites again and nibbles left before it
    /// bites; ticks left of a nibble, and whether it's biting.
    Waiting {
        fish: Option<usize>,
        left: u16,
        nibbles: u8,
        nibble: u16,
        biting: bool,
    },
    /// A fish hooked, what it is and how it fights: its mood and ticks
    /// left of it, the line's strain, and how far out it's running first
    /// (in sub-pixels, 0 once it's run).
    Fighting {
        fish: usize,
        what: Gain,
        fight: &'static Fight,
        mood: Mood,
        left: u16,
        strain: u16,
        run: i32,
    },
    /// Holding up what was caught.
    Caught { what: Gain, left: u16 },
}

pub struct Fishing {
    /// Where the line goes out from, and which way.
    from: Point,
    dir: Dir,
    /// Out from `from` along `dir`, in sub-pixels: where the float is.
    out: i32,
    /// The nearest water out from `from`, in pixels.
    near: i32,
    /// The bait on the hook, an item, taken by a fish biting; whether only
    /// big fish go for it.
    pub bait: usize,
    big_bait: bool,
    phase: Phase,
    /// Whether A's held, reeling in.
    held: bool,
    tick: u32,
}

/// What a tick of fishing came to.
#[derive(Debug, PartialEq, Eq)]
pub enum Step {
    Nothing,
    Sound(Sfx),
    /// A fish took the bait: it's biting.
    Bite,
    /// The hook caught on something lying in the water, the bait kept.
    Snag,
    /// Brought in: what, held up now, and what was lying there if it was.
    Caught(Gain, Option<&'static Lying>),
    /// It got away: scared off, not hooked in time, or ran off with the
    /// line; or the line snapped.
    GotAway,
    Snapped,
    /// Reeled in before a bite, or done holding up the catch.
    Done,
}

/// Where the line goes out from, `feet` facing `dir`: facing up, off to
/// the side where the rod points, clear of the bubble over the head.
fn line_from(feet: Point, dir: Dir) -> Point {
    match dir {
        Dir::Up => feet + Point::new(10, 0),
        _ => feet,
    }
}

impl Fishing {
    /// The nearest water out from `feet` facing `dir` within reach, in
    /// pixels, if there's water to fish in.
    pub fn water(map: &Map, feet: Point, dir: Dir) -> Option<i32> {
        let from = line_from(feet, dir);
        (NEAREST..=FARTHEST).find(|&d| map.fishing_at(from + dir.delta() * d).is_some())
    }

    /// A held facing water: charging a cast with `bait` on the hook, if
    /// there's water to fish.
    pub fn charge(map: &Map, feet: Point, dir: Dir, bait: usize) -> Option<Self> {
        let near = Self::water(map, feet, dir)?;
        Some(Fishing {
            from: line_from(feet, dir),
            dir,
            out: near * SUB,
            near,
            bait,
            big_bait: assets::ITEMS[bait].bait == Some(items::Bait::Big),
            phase: Phase::Charging(0),
            held: true,
            tick: 0,
        })
    }

    /// How full the cast bar is, of [`CHARGE`], `t` ticks held: filling,
    /// then emptying again, and so on.
    fn power(t: u16) -> u16 {
        let k = t % (2 * CHARGE);
        if k < CHARGE { k } else { 2 * CHARGE - k }
    }

    /// Where the float is, in pixels on the map.
    fn float(&self) -> Point {
        self.from + self.dir.delta() * (self.out / SUB)
    }

    /// A tick, A `held` or not, buttons just `pressed`; fish in `pond`.
    /// Fish notice the float sooner while `eager` (in the rain).
    pub fn update(
        &mut self,
        pond: &mut Pond,
        map: &Map,
        held: bool,
        pressed: Buttons,
        eager: bool,
    ) -> Step {
        (self.tick, self.held) = (self.tick.wrapping_add(1), held);
        match self.phase {
            Phase::Charging(_) if pressed.b => Step::Done,
            Phase::Charging(t) if held => {
                self.phase = Phase::Charging(t + 1);
                Step::Nothing
            }
            Phase::Charging(t) => {
                // Out as far as the bar was full, where there's water.
                let power = i32::from(Self::power(t));
                let aim = self.near + (FARTHEST - self.near) * power / i32::from(CHARGE);
                let lands = (self.near..=aim)
                    .rev()
                    .find(|&d| map.fishing_at(self.from + self.dir.delta() * d).is_some());
                self.out = lands.unwrap_or(self.near) * SUB;
                self.phase = Phase::Flying(0);
                Step::Sound(Sfx::Slash)
            }
            Phase::Flying(t) => {
                self.phase = match t + 1 {
                    FLY => Phase::Waiting {
                        fish: None,
                        left: 0,
                        nibbles: 0,
                        nibble: 0,
                        biting: false,
                    },
                    t => Phase::Flying(t),
                };
                Step::Nothing
            }
            Phase::Waiting { .. } => self.wait(pond, map, pressed, eager),
            Phase::Fighting { .. } => self.fight(pond, map, held),
            Phase::Caught { what, left } => {
                self.phase = Phase::Caught {
                    what,
                    left: left.saturating_sub(1),
                };
                if left <= 1 { Step::Done } else { Step::Nothing }
            }
        }
    }

    /// The float in the water: the hook catches on something lying by it,
    /// or a fish nearby notices it and comes, nibbles and bites; A hooks it
    /// then, scares a fish off before, reels in with none at it; B reels
    /// in.
    fn wait(&mut self, pond: &mut Pond, map: &Map, pressed: Buttons, eager: bool) -> Step {
        let Phase::Waiting {
            mut fish,
            mut left,
            mut nibbles,
            mut nibble,
            mut biting,
        } = self.phase
        else {
            return Step::Nothing;
        };
        let float = self.float();
        let at_float = (float + Point::new(0, 2)) * SUB;
        let here = map
            .fishing_at(float)
            .and_then(|w| map.waters().iter().position(|o| core::ptr::eq(o, w)));
        let mut step = Step::Nothing;
        nibble = nibble.saturating_sub(1);
        match fish {
            // Reeled in, a fish at it scared off; or hooked.
            _ if pressed.a || pressed.b => {
                let Some(i) = fish else {
                    return Step::Done;
                };
                if biting && pressed.a {
                    return self.hook(pond, i);
                }
                // A fish at it is scared off; what's lying there stays.
                let scared = pond.fish[i].state == Swim::AtFloat && pond.fish[i].lying.is_none();
                match scared {
                    true => pond.flee(map, i),
                    false => pond.fish[i].state = Swim::About,
                }
                return if scared && pressed.a {
                    Step::GotAway
                } else {
                    Step::Done
                };
            }
            // Something lying by it caught on the hook, after a moment.
            None if let Some(i) = pond.fish.iter().position(|f| {
                let d = f.at / SUB - float;
                f.lying.is_some() && f.state == Swim::About && d.x.abs().max(d.y.abs()) <= SNAG
            }) =>
            {
                pond.fish[i].state = Swim::AtFloat;
                (fish, left, nibbles) = (Some(i), SNAGGING, 0);
            }
            // A fish nearby noticing it.
            None => {
                let big_bait = self.big_bait;
                let near = |f: &&Fish| {
                    let reach = match (f.big, big_bait) {
                        (false, _) => NOTICE.0,
                        (true, false) => NOTICE.1,
                        (true, true) => NOTICE.2,
                    };
                    let d = f.at / SUB - float;
                    f.state == Swim::About
                        && f.lying.is_none()
                        && Some(usize::from(f.water)) == here
                        && (f.big || !big_bait)
                        && d.x.abs().max(d.y.abs()) <= reach
                };
                let chance = if eager { NOTICES.1 } else { NOTICES.0 };
                let noticed = (pond.fish.iter())
                    .filter(near)
                    .find(|_| roll(&mut pond.rng).is_multiple_of(chance));
                if let Some(noticed) = noticed {
                    let i = pond.fish.iter().position(|f| f == noticed);
                    if let Some(i) = i {
                        (pond.fish[i].state, pond.fish[i].to) = (Swim::Coming, at_float);
                        fish = Some(i);
                    }
                }
            }
            Some(i) => match pond.fish[i].state {
                Swim::Coming if pond.fish[i].at == at_float => {
                    pond.fish[i].state = Swim::AtFloat;
                    left = 40 + (roll(&mut pond.rng) % 30) as u16;
                    nibbles = (roll(&mut pond.rng) % 3) as u8;
                }
                Swim::AtFloat => {
                    let lying = pond.fish[i].lying.is_some();
                    left = left.saturating_sub(1);
                    if left == 0 {
                        if biting && lying {
                            // Caught on the hook, it waits to be pulled in.
                        } else if biting {
                            pond.flee(map, i);
                            return Step::GotAway;
                        } else if lying {
                            (biting, step) = (true, Step::Snag);
                        } else if nibbles > 0 {
                            nibbles -= 1;
                            left = 30 + (roll(&mut pond.rng) % 30) as u16;
                            nibble = NIBBLE;
                            step = Step::Sound(Sfx::Talk);
                        } else {
                            (biting, left) = (true, BITE);
                            step = Step::Bite;
                        }
                    }
                }
                _ => {}
            },
        }
        self.phase = Phase::Waiting {
            fish,
            left,
            nibbles,
            nibble,
            biting,
        };
        step
    }

    /// Fish `i` hooked: it runs off with the line first; something lying
    /// in the water doesn't fight.
    fn hook(&mut self, pond: &mut Pond, i: usize) -> Step {
        let fish = &mut pond.fish[i];
        fish.state = Swim::Hooked;
        let (fight, run) = match (fish.lying, fish.big) {
            (Some(_), _) => (&STILL, 0),
            (None, big) => (
                if big { &BIG } else { &SMALL },
                (self.out + RUN * SUB).max((self.near + LAND + RUN_PAST) * SUB),
            ),
        };
        self.phase = Phase::Fighting {
            fish: i,
            what: fish.catch,
            fight,
            mood: Mood::Calm,
            left: between(fight.calm, &mut pond.rng),
            strain: 0,
            run,
        };
        Step::Sound(Sfx::Hit)
    }

    /// The fight: reeling in strains the line, more while the fish thrashes;
    /// let go, it eases, and a thrashing fish runs.
    fn fight(&mut self, pond: &mut Pond, map: &Map, held: bool) -> Step {
        let Phase::Fighting {
            fish,
            what,
            fight,
            mut mood,
            mut left,
            mut strain,
            mut run,
        } = self.phase
        else {
            return Step::Nothing;
        };
        if run > 0 {
            self.out += RUN_SPEED;
            // As far as it runs, and only as far as there's water.
            if map.fishing_at(self.float()).is_none() {
                self.out -= RUN_SPEED;
                run = 0;
            }
            if self.out >= run {
                run = 0;
            }
        } else {
            left = left.saturating_sub(1);
            if left == 0 {
                (mood, left) = match mood {
                    Mood::Calm => (Mood::Tell, TELL),
                    Mood::Tell => (Mood::Thrash, between(fight.thrash, &mut pond.rng)),
                    Mood::Thrash => (Mood::Calm, between(fight.calm, &mut pond.rng)),
                };
            }
            if held {
                strain += if mood == Mood::Thrash {
                    fight.pull
                } else {
                    fight.tug
                };
                self.out -= fight.reel;
            } else {
                strain = strain.saturating_sub(EASE);
                if mood == Mood::Thrash {
                    self.out += fight.run;
                }
            }
        }
        // It can't run onto the land.
        while self.out > self.near * SUB && map.fishing_at(self.float()).is_none() {
            self.out -= SUB;
        }
        pond.fish[fish].at = (self.float() + Point::new(0, 2)) * SUB;
        if strain >= FULL {
            pond.flee(map, fish);
            return Step::Snapped;
        }
        if self.out >= GONE * SUB {
            pond.flee(map, fish);
            return Step::GotAway;
        }
        if run == 0 && self.out <= (self.near + LAND) * SUB {
            let lying = pond.fish[fish].lying;
            pond.caught(fish);
            self.phase = Phase::Caught { what, left: HOLD };
            return Step::Caught(what, lying);
        }
        self.phase = Phase::Fighting {
            fish,
            what,
            fight,
            mood,
            left,
            strain,
            run,
        };
        Step::Nothing
    }

    /// Whether a fish is biting, for tests.
    #[cfg(test)]
    pub fn biting(&self) -> bool {
        matches!(self.phase, Phase::Waiting { biting: true, .. })
    }

    /// Whether a fish is hooked, for tests.
    #[cfg(test)]
    pub fn fighting(&self) -> bool {
        matches!(self.phase, Phase::Fighting { .. })
    }

    /// Whether a hooked fish is calm, done running off, and the line
    /// strained less than half: safe to reel in, for tests.
    #[cfg(test)]
    pub fn calm(&self) -> bool {
        matches!(
            self.phase,
            Phase::Fighting {
                mood: Mood::Calm,
                run: 0,
                strain,
                ..
            } if strain < FULL / 2
        )
    }

    /// Whether the float's in the water, for tests.
    #[cfg(test)]
    pub fn waiting(&self) -> bool {
        matches!(self.phase, Phase::Waiting { .. })
    }

    /// Whether a fish is coming to the float, or at it, for tests.
    #[cfg(test)]
    pub fn noticed(&self) -> bool {
        matches!(self.phase, Phase::Waiting { fish: Some(_), .. })
    }

    /// How far out the float is from where the line goes out, in pixels;
    /// where, on the map; for tests.
    #[cfg(test)]
    pub fn out(&self) -> (i32, Point) {
        (self.out / SUB, self.float())
    }

    /// Holding up the catch.
    pub fn holding_up(&self) -> bool {
        matches!(self.phase, Phase::Caught { .. })
    }

    /// The rod in `hero`'s hands, the line and the float, a bubble over the
    /// head while waiting or at a bite, a bar under the hero charging a
    /// cast or straining in a fight; or the catch held up. On the map.
    pub fn draw<D: DrawTarget<Color = Rgb565>>(
        &self,
        d: &mut D,
        hero: &Actor,
    ) -> Result<(), D::Error> {
        let px = hero.px();
        let over_head =
            |size: Size| px + Point::new(8 - size.width as i32 / 2, -(size.height as i32));
        // A bar under the hero, as the party's HP bars in battle.
        let bar = |d: &mut D, filled: u32, color: Rgb565| {
            let frame = Rectangle::new(px + Point::new(1, 17), Size::new(14, 4));
            d.fill_solid(&frame, Rgb565::BLACK)?;
            let inside = Size::new(filled.min(12), 2);
            d.fill_solid(
                &Rectangle::new(frame.top_left + Point::new(1, 1), inside),
                color,
            )
        };
        let (hand, tip) = match hero.dir {
            Dir::Up => (Point::new(12, 9), Point::new(15, -5)),
            Dir::Down => (Point::new(11, 11), Point::new(14, 22)),
            Dir::Left => (Point::new(3, 10), Point::new(-9, 3)),
            Dir::Right => (Point::new(12, 10), Point::new(24, 3)),
        };
        let (hand, mut tip) = (px + hand, px + tip);
        let mut float = self.float() - Point::new(1, 2);
        let (mut sunk, mut ripple, mut bubble, mut splash) = (0, 4, None, false);
        let (mut line, mut slack) = (LINE, false);
        match self.phase {
            Phase::Caught { what, .. } => {
                let icon = match what {
                    Gain::Item(item) => assets::ITEMS[item].icon,
                    Gain::Card(_) | Gain::Cards => &assets::CARD_ICON,
                };
                return icon.draw_all(d, over_head(icon.size()) + Point::new(0, 2));
            }
            Phase::Charging(t) => {
                rod(d, hand, tip)?;
                let filled = u32::from(Self::power(t)) * 12 / u32::from(CHARGE);
                return bar(d, filled, ui::WHITE);
            }
            Phase::Flying(t) => {
                // Out from the tip in an arc.
                let (t, fly) = (i32::from(t), i32::from(FLY));
                let lift = 40 * t * (fly - t) / (fly * fly);
                float = tip + (float - tip) * t / fly - Point::new(0, lift);
                ripple = 0;
            }
            Phase::Waiting { nibble, biting, .. } => {
                bubble = Some(if biting {
                    &assets::EMOTE_BITE
                } else {
                    &assets::EMOTE_WAIT
                });
                if biting {
                    (sunk, ripple, splash) = (3, 5, true);
                } else if nibble > 0 {
                    (sunk, ripple) = ((self.tick / 3 % 2) as i32, 2);
                }
            }
            Phase::Fighting { mood, strain, .. } => {
                let thrash = mood == Mood::Thrash;
                (sunk, ripple) = match mood {
                    Mood::Thrash => (2, 5),
                    Mood::Tell => (
                        (self.tick / 8 % 2) as i32 + 1,
                        3 + (self.tick / 4 % 3) as i32,
                    ),
                    Mood::Calm => (1, 3),
                };
                if thrash {
                    let jerk = if (self.tick / 4).is_multiple_of(2) {
                        1
                    } else {
                        -1
                    };
                    float += match self.dir {
                        Dir::Up | Dir::Down => Point::new(jerk, 0),
                        Dir::Left | Dir::Right => Point::new(0, jerk),
                    };
                    splash = (self.tick / 4).is_multiple_of(2);
                }
                line = match strain {
                    s if s >= FULL * 3 / 4 => ui::RED,
                    s if s >= FULL / 2 => ui::YELLOW,
                    _ => LINE,
                };
                slack = !self.held;
                // The rod bends toward the float, reeling in.
                if !slack {
                    let d = float - tip;
                    tip += Point::new(d.x.signum(), d.y.signum());
                }
                let filled = (u32::from(strain) * 12).div_ceil(u32::from(FULL));
                let color = match strain {
                    s if s >= FULL * 3 / 4 => ui::RED,
                    s if s >= FULL / 2 => ui::YELLOW,
                    _ => ui::GREEN,
                };
                bar(d, filled, color)?;
            }
        }
        rod(d, hand, tip)?;
        let end = float + Point::new(1, sunk);
        if slack {
            sag(d, tip, end, line)?;
        } else {
            Line::new(tip, end)
                .into_styled(PrimitiveStyle::with_stroke(line, 1))
                .draw(d)?;
        }
        let water = float + Point::new(1, 3);
        if ripple > 0 {
            Ellipse::with_center(water, Size::new(2 * ripple as u32 + 1, 3))
                .into_styled(PrimitiveStyle::with_stroke(RIPPLE, 1))
                .draw(d)?;
        }
        let rows = FLOAT.iter().take(4 - sunk as usize).enumerate();
        let pixels = rows.flat_map(|(y, row)| {
            row.bytes().enumerate().filter_map(move |(x, c)| {
                let color = match c {
                    b'#' => INK,
                    b'r' => RED,
                    b'w' => ui::WHITE,
                    _ => return None,
                };
                Some(Pixel(float + Point::new(x as i32, y as i32 + sunk), color))
            })
        });
        d.draw_iter(pixels)?;
        if splash {
            let drops = SPLASH
                .iter()
                .map(|&(x, y)| Pixel(water + Point::new(x, y - 1), ui::WHITE));
            d.draw_iter(drops)?;
        }
        if let Some(bubble) = bubble {
            bubble.draw_all(d, over_head(bubble.size()))?;
        }
        Ok(())
    }
}

/// Ticks between `least` and `most`.
fn between((least, most): (u16, u16), rng: &mut u32) -> u16 {
    least + (roll(rng) % u32::from(most.saturating_sub(least)).max(1)) as u16
}

/// The rod, from the `hand` to its `tip`, shaded.
fn rod<D: DrawTarget<Color = Rgb565>>(d: &mut D, hand: Point, tip: Point) -> Result<(), D::Error> {
    Line::new(hand, tip)
        .into_styled(PrimitiveStyle::with_stroke(ROD, 1))
        .draw(d)?;
    let shade = Point::new(1, 0);
    Line::new(hand + shade, tip + shade)
        .into_styled(PrimitiveStyle::with_stroke(ROD_SHADE, 1))
        .draw(d)
}

/// A slack line from `a` to `b`: bowed out sideways three pixels, toward
/// the bottom of the screen where it can.
fn sag<D: DrawTarget<Color = Rgb565>>(
    d: &mut D,
    a: Point,
    b: Point,
    color: Rgb565,
) -> Result<(), D::Error> {
    let span = b - a;
    let len = span.x.abs().max(span.y.abs()).max(1);
    // Across the line, down (or right) of it.
    let mut across = Point::new(-span.y, span.x);
    if across.y < 0 || (across.y == 0 && across.x < 0) {
        across = -across;
    }
    let bow = (a + b) / 2 + across * 6 / len;
    let style = PrimitiveStyle::with_stroke(color, 1);
    let mut from = a;
    for i in 1..=8 {
        let (t, u) = (i, 8 - i);
        let to = (a * (u * u) + bow * (2 * u * t) + b * (t * t)) / 64;
        Line::new(from, to).into_styled(style).draw(d)?;
        from = to;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Every map's fish fit, and what lies in its waters: none are left out.
    #[test]
    fn a_maps_fish_fit() {
        for data in assets::MAPS {
            let map = Map::new(data);
            let most = map.lying().len() + map.waters().len() * PER_WATER;
            assert!(most <= MAX_FISH, "{}: {most} fish", data.id);
        }
    }

    /// A shadow is the outline of what's caught: its icon's, cropped,
    /// shrunk to fit, and mirrored swimming right.
    #[test]
    fn shadows_are_what_is_caught() {
        let mut pond = Pond::default();
        let cup = Gain::Item(crate::tests::item_index("silver-cup"));
        pond.put(Point::new(40, 40), 0, cup, false);
        let (at, size, left) = pond.shadows().next().unwrap();
        // Drawn 9 by 11 in its icon.
        assert_eq!((at, size), (Point::new(36, 35), Size::new(8, 10)));
        assert!(left.iter().all(|row| row & 0x00ff == 0), "wider than drawn");
        assert!(left.iter().any(|row| row & 0x8000 != 0), "not cropped");
        pond.fish[0].left = false;
        let (_, _, right) = pond.shadows().next().unwrap();
        for (l, r) in left.iter().zip(&right) {
            assert_eq!(l.reverse_bits() << 8, *r, "not mirrored");
        }
    }

    /// The cast bar fills, then empties again.
    #[test]
    fn the_cast_bar_comes_and_goes() {
        assert_eq!(Fishing::power(0), 0);
        assert_eq!(Fishing::power(CHARGE), CHARGE);
        assert_eq!(Fishing::power(2 * CHARGE - 10), 10);
    }
}
