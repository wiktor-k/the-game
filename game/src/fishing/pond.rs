//! The fish in a map's waters: where they are, what each is, how they
//! swim about, come to a float and flee.

use super::*;

/// A fish within this many pixels of the float may notice it, one tick
/// in this many (in the rain, twice as often); small and big, and a big
/// one at bait for big fish only.
pub(super) const NOTICE: (i32, i32, i32) = (16, 22, 32);
pub(super) const NOTICES: (u32, u32) = (50, 25);
/// Fish at most in a water, and one for so many square pixels of it.
pub(super) const PER_WATER: usize = 4;
pub(super) const FISH_AREA: u32 = 800;
/// A catch rarer than this (of the water's weights) is a big fish.
pub(super) const BIG_BELOW: u8 = 20;
/// Ticks before a fish caught is replaced.
pub(super) const RESPAWN: u16 = 600;
/// How fast fish swim, sub-pixels a tick: about, small and big; coming to
/// the float, faster; fleeing.
pub(super) const SWIM: (i32, i32) = (12, 7);
pub(super) const FLEE: i32 = 38;
/// How light the water is in a fish's shadow, in eighths; how big a
/// shadow is at most, pixels.
pub const SHADOW_LIGHT: u8 = 6;
pub(super) const SHADOW: u32 = 10;
/// The hook catches on something lying in the water within this many
/// pixels of the float, this many ticks after it lands.
pub(super) const SNAG: i32 = 6;
pub(super) const SNAGGING: u16 = 20;
/// Fish keep this far from what's lying in the water, pixels: by it, it's
/// all there is to catch.
pub const KEEP: i32 = 64;
/// The most fish on a map: a harbour's waters, `PER_WATER` each.
pub const MAX_FISH: usize = 36;

/// A fish, its shadow swimming in a water; or something lying there.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct Fish {
    /// Where it is, and where it's going, in sub-pixels on the map.
    pub(super) at: Point,
    pub(super) to: Point,
    /// Ticks before it swims on, about.
    pub(super) wait: u16,
    /// Which of the map's waters it's in.
    pub(super) water: u8,
    /// What it is, caught.
    pub(super) catch: Gain,
    pub(super) big: bool,
    pub(super) state: Swim,
    /// Which way it faces: left, as its icon, or mirrored.
    pub(super) left: bool,
    /// What it is if it's lying in the water: it doesn't swim.
    pub(super) lying: Option<&'static Lying>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Swim {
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
    pub(super) fish: heapless::Vec<Fish, MAX_FISH>,
    /// The water a fish caught comes back to, and ticks till then.
    pub(super) coming: heapless::Vec<(u8, u16), MAX_FISH>,
    /// Their own dice, so they don't change the game's.
    pub(super) rng: u32,
}

/// One of `catches` by how often, the weight with it; a card only with
/// the Cards to keep it in (`case`).
pub(super) fn pick(catches: &[(Gain, u8)], case: bool, rng: &mut u32) -> Option<(Gain, u8)> {
    let can = |gain| case || !matches!(gain, Gain::Card(_));
    let choice = items::pick(catches, can, rng)?;
    catches.iter().copied().find(|&(gain, _)| gain == choice)
}

/// A point in `water` that's water, away from what lies `still` there, in
/// sub-pixels, if one's found.
pub(super) fn somewhere(map: &Map, water: &Water, still: &[Point], rng: &mut u32) -> Option<Point> {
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
pub(super) fn by(still: &[Point], at: Point) -> bool {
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
    pub(super) fn spawn(&mut self, map: &Map, w: usize, case: bool) {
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
    pub(super) fn still(&self) -> heapless::Vec<Point, MAX_FISH> {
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
    pub(super) fn flee(&mut self, map: &Map, i: usize) {
        let still = self.still();
        let water = map.waters().get(usize::from(self.fish[i].water));
        let to = water.and_then(|water| somewhere(map, water, &still, &mut self.rng));
        let fish = &mut self.fish[i];
        (fish.state, fish.to) = (Swim::Fleeing, to.unwrap_or(fish.at));
    }

    /// Fish `i`, caught: gone, another coming in its water in a while;
    /// something lying there, gone for good.
    pub(super) fn caught(&mut self, i: usize) {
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
    pub(super) fn step(&mut self, speed: i32) -> bool {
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
    pub(super) fn shy(&mut self, was: Point, still: &[Point]) -> bool {
        let shy = by(still, self.at) && !by(still, was);
        if shy {
            (self.at, self.to) = (was, was);
        }
        shy
    }
}
