//! A bot that fishes, for the boss bench's journeys: the real thing, a
//! map's own waters, fish and line, with a person's slowness. It sees what
//! happened a moment ago: a bite it may press A for too late, a thrashing
//! fish it lets go of with the line strained already.

use std::collections::VecDeque;
use std::vec::Vec;

use super::*;

/// Somewhere to fish.
pub(crate) struct Bank {
    /// From which round on, see [`crate::world`], and the map.
    pub round: usize,
    pub map: usize,
    /// Where to stand, and facing which way.
    pub spots: Vec<(Point, Dir)>,
}

/// What came of fishing somewhere.
#[derive(Default)]
pub(crate) struct Fished {
    /// Fish that bit, each a bait gone.
    pub bites: u32,
    pub caught: Vec<Gain>,
}

/// Spots looked at for each cast, for the one nearest to a fish.
const LOOKS: usize = 8;
/// Casts for each bite wanted, at most: some bring nothing.
const CASTS: u32 = 3;
/// Ticks between casts, off to another spot; and with nothing coming
/// before reeling in.
const WALK: u32 = 120;
const PATIENCE: u32 = 600;
/// Ticks a cast takes at most: a fish may tire them out.
const LONGEST: u32 = 60 * 60;

/// Fishes from `bank` till `bites` have been at the bait, `slow` ticks to
/// see and do something, half as many or half as many again; cards bite
/// only with the Cards, `case`.
pub(crate) fn fish(bank: &Bank, bites: u32, slow: u32, case: bool, seed: u32) -> Fished {
    let map = Map::new(assets::MAPS[bank.map]);
    let mut pond = Pond::stock(&map, case, &[false; assets::FLAG_COUNT], seed);
    let mut rng = seed | 1;
    let mut fished = Fished::default();
    for _ in 0..bites * CASTS {
        if fished.bites >= bites {
            break;
        }
        for _ in 0..WALK {
            pond.swim(&map, case, false);
        }
        let mut looks: Vec<(i32, (Point, Dir), u32)> = Vec::new();
        for _ in 0..LOOKS {
            let spot = bank.spots[roll(&mut rng) as usize % bank.spots.len()];
            looks.extend(aim(&map, &pond, spot).map(|(off, hold)| (off, spot, hold)));
        }
        let Some((_, spot, hold)) = looks.into_iter().min_by_key(|look| look.0) else {
            break;
        };
        let late = slow / 2 + roll(&mut rng) % (slow + 1);
        cast(&map, &mut pond, spot, (hold, late, late), case, &mut fished);
    }
    fished
}

/// How far a cast from `spot` lands from the fish nearest to it, at best,
/// and how many ticks A is held for that.
fn aim(map: &Map, pond: &Pond, (feet, dir): (Point, Dir)) -> Option<(i32, u32)> {
    let mut line = Fishing::charge(map, feet, dir, assets::BAIT)?;
    let off = |float: Point| {
        let far = |fish: Point| (fish - float).x.abs().max((fish - float).y.abs());
        pond.fish().map(|(at, _)| far(at)).min()
    };
    (0..=CHARGE)
        .filter_map(|hold| {
            line.out = line.lands(map, hold) * SUB;
            Some((off(line.float())?, hold.into()))
        })
        .min()
}

/// One cast from `spot`, A held for so many ticks, till the line's in
/// again, a bite seen so `late` and how the fish fights so `late`, in ticks:
/// what bit and what's caught is noted in `fished`.
pub(super) fn cast(
    map: &Map,
    pond: &mut Pond,
    (feet, dir): (Point, Dir),
    (hold, late, slow): (u32, u32, u32),
    case: bool,
    fished: &mut Fished,
) {
    let Some(mut fishing) = Fishing::charge(map, feet, dir, assets::BAIT) else {
        return;
    };
    // Whether a fish was biting, and fine to reel in, so long ago.
    let ago = |ticks: u32| (0..ticks).map(|_| false).collect::<VecDeque<bool>>();
    let (mut bites, mut calms) = (ago(late), ago(slow));
    let mut alone = 0;
    for tick in 0..LONGEST {
        bites.push_back(fishing.biting());
        calms.push_back(fishing.calm());
        let bit = bites.pop_front().unwrap_or_default();
        let calm = calms.pop_front().unwrap_or_default();
        alone = if fishing.waiting() && !fishing.noticed() {
            alone + 1
        } else {
            0
        };
        let pressed = Buttons {
            a: bit && fishing.biting(),
            b: alone > PATIENCE,
            ..Buttons::default()
        };
        let held = tick < hold || pressed.a || calm;
        let step = fishing.update(pond, map, held, pressed, false);
        pond.swim(map, case, true);
        match step {
            Step::Bite => fished.bites += 1,
            Step::Caught(catch) => fished.caught.push(catch.what),
            Step::GotAway | Step::Snapped | Step::Done => return,
            _ => {}
        }
    }
}

/// A quick hand lands most of what bites on every map's banks, a slow one
/// less; nobody lands what never bit.
#[test]
fn quick_hands_land_more() {
    let banks = crate::world::banks();
    assert!(!banks.is_empty(), "nowhere to fish");
    let landed = |slow: u32| {
        let all =
            (banks.iter()).flat_map(|b| (1..6).map(move |seed| fish(b, 4, slow, false, seed)));
        let (bites, caught) = all.fold((0, 0), |(bites, caught), f| {
            (bites + f.bites, caught + f.caught.len())
        });
        caught as u32 * 100 / bites.max(1)
    };
    let (quick, slow) = (landed(8), landed(40));
    assert!(quick > 80 && slow < quick, "quick {quick}%, slow {slow}%");
}
