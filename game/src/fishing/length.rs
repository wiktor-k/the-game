//! How long a fish is, by chance as it comes, and what goes by it: how big
//! its shadow is, what bait it comes for, and how it fights.

use super::*;

/// A fish this long, in cm, is a big one: it comes for bait for big fish, and
/// from farther away.
pub(super) const BIG: u8 = 40;
/// A card fights as a fish this long.
const CARD: u8 = 45;
/// The shadow of something lying in the water, at most, in pixels.
const LYING: u32 = 10;
/// What goes by length is set at these, in cm, and in between by how near
/// each is, see [`by_length`].
const LENGTHS: [i32; 4] = [5, 30, 70, 240];

/// What's so much `at` each of [`LENGTHS`], for a fish `size` long.
fn by_length(size: u8, at: [i32; 4]) -> i32 {
    let size = i32::from(size).clamp(LENGTHS[0], LENGTHS[3]);
    let k = (1..3).find(|&k| size <= LENGTHS[k]).unwrap_or(3);
    let (from, to) = (LENGTHS[k - 1], LENGTHS[k]);
    at[k - 1] + (at[k] - at[k - 1]) * (size - from) / (to - from)
}

/// How long one caught as `catch` is, in cm: between what its kind may be,
/// by two dice, so seldom near either end.
pub(super) fn length(catch: Gain, rng: &mut u32) -> u8 {
    let Gain::Item(item) = catch else {
        return CARD;
    };
    let (from, to) = assets::ITEMS[item].size.unwrap_or_default();
    let span = u32::from(to.saturating_sub(from)) + 1;
    from + ((roll(rng) % span + roll(rng) % span) / 2) as u8
}

/// How big the shadow of a fish `size` long is at most, in pixels.
pub(super) fn shadow(fish: &Fish) -> u32 {
    match fish.lying {
        Some(_) => LYING,
        None => by_length(fish.size, [5, 9, 12, 16]) as u32,
    }
}

/// How a fish fights: how fast it's reeled in and runs, sub-pixels a
/// tick; ticks calm and thrashing, at least and at most; and how much the
/// line strains a tick reeling it in, calm and thrashing (of [`FULL`]).
#[derive(Clone, Copy)]
pub(super) struct Fight {
    pub reel: i32,
    pub run: i32,
    pub calm: (u16, u16),
    pub thrash: (u16, u16),
    pub tug: u16,
    pub pull: u16,
}

impl Fight {
    /// Something lying in the water: heavy, but it doesn't fight.
    pub const STILL: Self = Self {
        reel: 8,
        run: 0,
        calm: (u16::MAX, u16::MAX),
        thrash: (1, 2),
        tug: 2,
        pull: 0,
    };

    /// A fish `size` long: the longer, the slower it's reeled in, the more
    /// the line strains, and the longer it thrashes.
    pub fn of(size: u8) -> Self {
        let ticks = |at| by_length(size, at) as u16;
        Self {
            reel: by_length(size, [9, 8, 6, 5]),
            run: by_length(size, [6, 6, 5, 4]),
            calm: (ticks([80, 70, 60, 50]), ticks([140, 130, 110, 90])),
            thrash: (ticks([20, 30, 40, 50]), ticks([30, 45, 60, 75])),
            tug: ticks([2, 3, 4, 7]),
            pull: ticks([14, 18, 24, 42]),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::assets::{FLAG_COUNT, ITEM_COUNT, ITEMS};

    /// As long as its kind is.
    #[test]
    fn as_long_as_its_kind() {
        let item = (0..ITEM_COUNT).find(|&i| ITEMS[i].size.is_some()).unwrap();
        let (from, to) = ITEMS[item].size.unwrap();
        let mut rng = 7;
        let all = (0..500).map(|_| length(Gain::Item(item), &mut rng));
        let all: std::vec::Vec<u8> = all.collect();
        assert!(all.iter().all(|size| (from..=to).contains(size)));
        assert!(all.iter().any(|&size| size != all[0]));
    }

    /// The longer, the harder, and the bigger its shadow, step by step: none
    /// easier than one shorter.
    #[test]
    fn the_longer_the_harder() {
        let mut pond = Pond::default();
        let mut sizes = (1..=u8::MAX).map(|size| {
            pond.clear();
            pond.put(Point::zero(), 0, Gain::Item(0), size);
            (Fight::of(size), shadow(&pond.fish[0]))
        });
        let (mut before, mut small) = sizes.next().unwrap();
        for (fight, shade) in sizes {
            assert!(fight.reel <= before.reel && shade >= small);
            assert!(fight.tug >= before.tug && fight.pull >= before.pull);
            assert!(fight.thrash >= before.thrash && fight.calm <= before.calm);
            (before, small) = (fight, shade);
        }
    }

    /// Any length can be landed by whoever sees a third of a second later what
    /// it does; the long ones not by someone half as quick, the short ones
    /// still. From a step back from the water too.
    #[test]
    fn all_can_be_landed() {
        let banks = crate::world::banks();
        let bank = &banks[0];
        let map = Map::new(assets::MAPS[bank.map]);
        // Of a hundred hooked, how many are landed.
        let landed = |size: u8, slow: u32| {
            let mut fished = bot::Fished::default();
            for seed in 1..=20 {
                let mut pond = Pond::stock(&map, false, &[false; FLAG_COUNT], seed);
                pond.fish.retain(|fish| fish.lying.is_none());
                for fish in pond.fish.iter_mut() {
                    fish.size = size;
                }
                let spot = bank.spots[seed as usize * 7 % bank.spots.len()];
                bot::cast(&map, &mut pond, spot, (25, 1, slow), false, &mut fished);
            }
            fished.caught.len() as u32 * 100 / fished.bites
        };
        let (short, long) = (LENGTHS[0] as u8, LENGTHS[3] as u8);
        for size in [short, 80, long] {
            assert!(landed(size, 20) > 90, "{size} cm");
        }
        assert!(landed(short, 40) > 90 && landed(long, 40) < 10);
    }
}
