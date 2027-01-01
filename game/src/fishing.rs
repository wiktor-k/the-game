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

#[cfg(test)]
pub(crate) mod bot;
mod draw;
pub mod log;
mod pond;

pub use pond::*;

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
    /// Brought in, held up now.
    Caught(Catch),
    /// It got away: scared off, not hooked in time, or ran off with the
    /// line; or the line snapped.
    GotAway,
    Snapped,
    /// Reeled in before a bite, or done holding up the catch.
    Done,
}

/// What was brought in.
#[derive(Debug, PartialEq, Eq)]
pub struct Catch {
    pub what: Gain,
    /// What was lying there, if it was.
    pub lying: Option<&'static Lying>,
    /// Where it was, an index into [`WATERS`](assets::WATERS), and how big
    /// it is, in cm.
    pub water: u8,
    pub size: u8,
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

    /// How far out a cast lands, A held `t` ticks, in pixels: as far as the
    /// bar was full, where there's water.
    fn lands(&self, map: &Map, t: u16) -> i32 {
        let power = i32::from(Self::power(t));
        let aim = self.near + (FARTHEST - self.near) * power / i32::from(CHARGE);
        (self.near..=aim)
            .rev()
            .find(|&d| map.fishing_at(self.from + self.dir.delta() * d).is_some())
            .unwrap_or(self.near)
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
                self.out = self.lands(map, t) * SUB;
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
            let Fish { lying, water, .. } = pond.fish[fish];
            pond.caught(fish);
            self.phase = Phase::Caught { what, left: HOLD };
            return Step::Caught(Catch {
                what,
                lying,
                water: (map.waters().get(usize::from(water))).map_or(0, |w| w.water),
                size: match what {
                    Gain::Item(item) => log::size(item, self.big_bait, &mut pond.rng),
                    Gain::Card(_) | Gain::Cards => 0,
                },
            });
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
}

/// Ticks between `least` and `most`.
fn between((least, most): (u16, u16), rng: &mut u32) -> u16 {
    least + (roll(rng) % u32::from(most.saturating_sub(least)).max(1)) as u16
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
