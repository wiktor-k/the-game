//! The way to a boss, for the battle bench, and the games of cards met.

use super::*;
use crate::actor::Dir;
use crate::fishing::{Fishing, bot::Bank};

/// What's on the way to monster `boss`, for the boss bench's journey. What
/// comes in a round can be had once the rounds before are over.
pub(crate) struct Way {
    /// The round it's first fought in.
    pub round: usize,
    /// What's got before from chests and people: not drops, trades or
    /// fishing, which the journey wins for itself.
    pub finds: Vec<Find>,
    /// Who joins in the fight's own script, just before it, as they come
    /// (Hana, hurt, at the ambush): no rest for them first.
    pub late: Vec<u16>,
    /// The monsters met before, in the order they're reached, grouped as
    /// the game does: touching one, those near it join; no bosses. In which
    /// round and on which map each group is.
    pub foes: Vec<(usize, usize, Vec<u16>)>,
    /// The maps with somewhere to rest by then, on them or a warp away:
    /// the party heals there, not going home.
    pub rest_near: BTreeSet<usize>,
    /// The boss, and who joins it.
    pub boss: Vec<u16>,
    /// The flags set by then, and where the boss is met: a map and feet.
    pub flags: Vec<u16>,
    pub map: usize,
    pub at: Point,
    /// What shops sell for gold, and for Scales.
    pub wares: Vec<Ware>,
    pub scale_wares: Vec<Ware>,
    /// The games of cards for keeps met by then.
    pub games: Vec<CardGame>,
    /// Where there's fishing by then, a map each.
    pub banks: Vec<Bank>,
    /// What's made of what, or given for it, by then: dishes, gardens.
    pub swaps: Vec<Swap>,
    /// The weapons a forge makes by then, from which round on each.
    pub forges: Vec<(usize, u16)>,
    /// Whom there's something to steal from by then.
    pub victims: Vec<Victim>,
    /// The songs taught by then: from which round on, which, and what it
    /// takes to be taught it.
    pub songs: Vec<(usize, usize, Takes)>,
}

/// What it takes to get to something, besides walking there: skills, a bit
/// each by their numbers, and playing the Pan Flute. But for what the way to
/// the boss takes itself: that's had by then, however long it took to find.
#[derive(Clone, Copy, Default, PartialEq, Eq, PartialOrd, Ord, Debug)]
pub(crate) struct Takes(u64);

const _: () = assert!(Takes::FLUTE < 64);

impl Takes {
    /// The flute's bit, past the skills'.
    pub const FLUTE: usize = assets::SKILL_COUNT;

    pub fn nothing(self) -> bool {
        self.0 == 0
    }

    pub fn each(self) -> impl Iterator<Item = usize> {
        (0..64).filter(move |bit| self.0 & 1 << bit != 0)
    }
}

/// Something sold, from a round on.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug)]
pub(crate) struct Ware {
    pub round: usize,
    pub item: u16,
    pub price: u16,
    pub takes: Takes,
}

/// Someone to steal from, on a map, one of its NPCs: from which round on, and
/// what it takes besides getting there.
#[derive(Clone, Copy)]
pub(crate) struct Victim {
    pub round: usize,
    pub takes: Takes,
    pub name: &'static str,
    pub pockets: &'static Pockets,
}

/// Items for others: a dish cooked, seeds sown, a worm for the hen, bad gear
/// refined.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Swap {
    /// From which round on.
    pub round: usize,
    /// Who with: a map, and which of its NPCs, a garden square too.
    pub who: (usize, usize),
    pub takes: Vec<u16>,
    pub gives: Vec<u16>,
    /// How often it comes to this, in a hundred.
    pub odds: u32,
    /// Done once, never again.
    pub once: bool,
    /// What it gives is there the next day, one at a time.
    pub overnight: bool,
    /// Only with something cursed on, the curse lifted.
    pub lifts: bool,
}

/// Something got on the way, once.
#[derive(Clone, Copy)]
pub(crate) struct Find {
    /// From which round on, and on which map.
    pub round: usize,
    pub map: usize,
    pub takes: Takes,
    /// Whom the script has them fight for it, the master for his sword.
    pub beat: Option<u16>,
    pub what: Found,
}

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug)]
pub(crate) enum Found {
    Item(u16),
    Card(u16),
    Gold(u32),
    /// Someone joins.
    Member(u16),
    /// Someone learns their limit break.
    Limit(u16),
}

/// What's got before `round`, each from whoever gives it or the chest it's
/// in: as many as come at once; of gold, the most one gives.
fn finds(world: &World, have: &Have, round: usize, takes: impl Fn(usize) -> Takes) -> Vec<Find> {
    let grown: BTreeSet<u16> = (world.rules.iter())
        .filter_map(|rule| overnight(rule).filter(|_| !rule.path.taken.is_empty()))
        .collect();
    // By where it's from, what, and which of the same; gold by where only.
    type From = (usize, usize, Option<Found>, usize);
    let mut found: BTreeMap<From, Find> = BTreeMap::new();
    let mut add = |npc: usize, nth: usize, find: Find| {
        let what = Some(find.what).filter(|what| !matches!(what, Found::Gold(_)));
        let first = found.entry((find.map, npc, what, nth)).or_insert(find);
        // The soonest and easiest way to it.
        first.round = first.round.min(find.round);
        first.takes.0 &= find.takes.0;
        first.beat = first.beat.and(find.beat);
        first.what = first.what.max(find.what);
    };
    for (r, rule) in world.rules.iter().enumerate() {
        let there = |&&got: &&usize| got < round && finished(rule.map);
        let Some(&got) = have.ran.get(&r).filter(there) else {
            continue;
        };
        let path = &rule.path;
        // What grew: a swap's, see [`swaps`].
        if !path.clears.is_disjoint(&grown) {
            continue;
        }
        let sold: BTreeSet<u16> = path.wares().collect();
        let mut find = Find {
            round: got,
            map: rule.map,
            takes: takes(r),
            beat: None,
            what: Found::Gold(path.gold),
        };
        if path.gold > 0 {
            add(rule.npc, 0, find);
        }
        let mut nth: BTreeMap<Found, usize> = BTreeMap::new();
        for gain in &path.gains {
            find.what = match *gain {
                Gain::Fight(monster) => {
                    find.beat = Some(monster);
                    continue;
                }
                Gain::Item(i) if !path.takes && !sold.contains(&i) => Found::Item(i),
                Gain::Card(c) => Found::Card(c),
                Gain::Limit(c) => Found::Limit(c),
                _ => continue,
            };
            let n = nth.entry(find.what).or_default();
            add(rule.npc, *n, find);
            *n += 1;
        }
    }
    // Whoever joins is along for the fights that come with them.
    let joining = (have.members.iter()).map(|(&c, &got)| (Found::Member(c), got.saturating_sub(1)));
    let home = usize::from(assets::SCRIPT_WARPS[assets::NEW_GAME].map);
    let joining = joining.filter(|&(_, got)| got < round);
    (found.into_values())
        .chain(joining.map(|(what, round)| Find {
            round,
            map: home,
            takes: Takes::default(),
            beat: None,
            what,
        }))
        .collect()
}

/// Where there's fishing before `round`, a map each: the spots by its
/// waters walked to by the round it's first fished in.
fn banks_by(world: &World, have: &Have, round: usize) -> Vec<Bank> {
    let mut banks = Vec::new();
    for (m, data) in assets::MAPS.iter().enumerate() {
        if data.fishing.is_empty() {
            continue;
        }
        let map = Map::new(data);
        let grid = &world.grids[m];
        let mut spots: Vec<(usize, (Point, Dir))> = Vec::new();
        for (x, y) in (0..grid.h).flat_map(|y| (0..grid.w).map(move |x| (x, y))) {
            let c = grid.comp[grid.index(x, y, 0)] as usize;
            let Some(&got) = have.comps.get(&c).filter(|&&got| got < round) else {
                continue;
            };
            if world.comps[c].class != Class::Free {
                continue;
            }
            let feet = hitbox(x, y).center();
            let dirs = [Dir::Up, Dir::Down, Dir::Left, Dir::Right];
            let wet = dirs
                .into_iter()
                .filter(|&dir| Fishing::water(&map, feet, dir).is_some());
            spots.extend(wet.map(|dir| (got, (feet, dir))));
        }
        let Some(first) = spots.iter().map(|spot| spot.0).min() else {
            continue;
        };
        banks.push(Bank {
            round: first,
            map: m,
            spots: (spots.into_iter())
                .filter(|spot| spot.0 == first)
                .map(|spot| spot.1)
                .collect(),
        });
    }
    banks.sort_by_key(|bank| bank.round);
    banks
}

/// Everywhere there's fishing.
pub(crate) fn banks() -> Vec<Bank> {
    let world = build();
    let have = walk(&world);
    banks_by(&world, &have, usize::MAX)
}

/// The items `path` gives, not sold.
fn given(path: &Path) -> Vec<u16> {
    let sold: BTreeSet<u16> = path.wares().collect();
    let items = path.gains.iter().filter_map(|gain| match gain {
        Gain::Item(i) if !sold.contains(i) => Some(*i),
        _ => None,
    });
    items.collect()
}

/// The flag a night makes something of that `rule` leaves till then: of
/// `(tomorrow x)`, `x`; a garden square's, of what's sown there.
fn overnight(rule: &Rule) -> Option<u16> {
    let plot = assets::MAPS[rule.map].npcs[rule.npc].plot;
    rule.path.gains.iter().find_map(|gain| {
        let Gain::Flag(f) = *gain else { return None };
        if let Some(name) = flag(f).strip_prefix("tomorrow:") {
            let there = assets::FLAG_NAMES.iter().position(|&n| n == name);
            return there.map(|f| f as u16);
        }
        plot?.seeds.iter().any(|&(seed, _)| seed == f).then_some(f)
    })
}

/// The weapons made at a forge reached before `round`, and in which; the
/// finer ones come of a better card, instead of these.
fn forges(world: &World, have: &Have, round: usize) -> Vec<(usize, u16)> {
    let finer: BTreeSet<u16> = (assets::ITEMS.iter())
        .filter_map(|item| item.finer.map(|(i, _)| i))
        .collect();
    let forged = |i: &u16| assets::ITEMS[usize::from(*i)].forged.is_some() && !finer.contains(i);
    let mut made: BTreeMap<u16, usize> = BTreeMap::new();
    for (r, rule) in world.rules.iter().enumerate() {
        let there = |&&got: &&usize| got < round && finished(rule.map);
        let Some(&got) = have.ran.get(&r).filter(there) else {
            continue;
        };
        for item in given(&rule.path).into_iter().filter(forged) {
            let first = made.entry(item).or_insert(got);
            *first = (*first).min(got);
        }
    }
    made.into_iter().map(|(item, got)| (got, item)).collect()
}

/// What's made of what before `round`: whatever a script gives for items,
/// or leaves for the next day.
fn swaps(world: &World, have: &Have, round: usize) -> Vec<Swap> {
    // By who, for what, and what: the same another way is no other swap.
    type Key = ((usize, usize), Vec<u16>, Vec<u16>);
    let mut found: BTreeMap<Key, Swap> = BTreeMap::new();
    for (r, rule) in world.rules.iter().enumerate() {
        let path = &rule.path;
        let Some(&got) = have.ran.get(&r).filter(|&&got| got < round) else {
            continue;
        };
        if path.taken.is_empty() || !finished(rule.map) {
            continue;
        }
        let mut gives = given(path);
        // Picked the day after, nothing but what this left there.
        let tomorrow = overnight(rule).filter(|_| gives.is_empty());
        if let Some(f) = tomorrow {
            let picks = world
                .rules
                .iter()
                .filter(|rule| rule.path.clears.contains(&f) && rule.path.taken.is_empty());
            let least = picks
                .map(|rule| given(&rule.path))
                .filter(|gives| !gives.is_empty());
            gives = least.min_by_key(Vec::len).unwrap_or_default();
        }
        if gives.is_empty() {
            continue;
        }
        let mut takes = path.taken.clone();
        takes.sort_unstable();
        gives.sort_unstable();
        let again = |f: &u16| !path.nots.contains(&Need::Flag(*f));
        let swap = Swap {
            round: got,
            who: (rule.map, rule.npc),
            takes: takes.clone(),
            gives: gives.clone(),
            odds: path
                .luck
                .iter()
                .fold(100, |odds, &n| odds * u32::from(n) / 100),
            once: tomorrow.is_none() && !path.sealed.iter().all(again),
            overnight: tomorrow.is_some(),
            lifts: path.lifts,
        };
        let known = found
            .entry((swap.who, takes, gives))
            .or_insert(swap.clone());
        known.round = known.round.min(swap.round);
        known.once &= swap.once;
        known.odds = known.odds.max(swap.odds);
    }
    // Given more or less by what they have already: the most of it.
    let all: Vec<Swap> = found.into_values().collect();
    let most = |swap: &&Swap| {
        let better = |other: &Swap| {
            (other.who, &other.takes, other.odds) == (swap.who, &swap.takes, 100)
                && other.gives.len() > swap.gives.len()
        };
        swap.odds < 100 || !all.iter().any(better)
    };
    all.iter().filter(most).cloned().collect()
}

/// A game of cards met on the way, for the card bench.
pub(crate) struct CardGame {
    pub who: &'static str,
    pub deck: &'static [u16],
    /// How well they play at first, and at most.
    pub skill: (u8, u8),
    pub rules: crate::duel::Rules,
    /// The round it's first played in.
    pub round: usize,
    /// The cards the party has by then, see [`cards_by`].
    pub cards: Vec<u16>,
}

/// The cards the party has by `round`: given, found in chests, glinting
/// on the ground or fished, not won from monsters by chance; as many of a
/// kind as there are people and places giving one.
fn cards_by(world: &World, have: &Have, round: usize) -> Vec<u16> {
    let mut giving: BTreeMap<u16, BTreeSet<(usize, usize)>> = BTreeMap::new();
    for (r, rule) in world.rules.iter().enumerate() {
        if have.ran.get(&r).is_some_and(|&got| got <= round) {
            for gain in &rule.path.gains {
                if let Gain::Card(card) = *gain {
                    giving.entry(card).or_default().insert((rule.map, rule.npc));
                }
            }
        }
    }
    (have.cards.iter())
        .filter(|&(_, &got)| got <= round)
        .flat_map(|(&card, _)| {
            let places = giving.get(&card).map_or(1, |g| g.len());
            std::iter::repeat_n(card, places)
        })
        .collect()
}

/// Every game of cards in the scripts, by its rules, as first met, in
/// the order they're met.
pub(crate) fn card_games() -> Vec<CardGame> {
    let world = build();
    let have = walk(&world);
    games_in(&world, &have)
}

/// The same, of the `world` walked.
fn games_in(world: &World, have: &Have) -> Vec<CardGame> {
    let mut games: Vec<CardGame> = Vec::new();
    for (r, rule) in world.rules.iter().enumerate() {
        let Some(&round) = have.ran.get(&r).filter(|_| finished(rule.map)) else {
            continue;
        };
        for gain in &rule.path.gains {
            let &Gain::Duel(who, by) = gain else {
                continue;
            };
            let ops = assets::MAPS[rule.map].npcs[rule.npc].ops;
            let Some(&Op::Cards {
                deck, skill, rules, ..
            }) = ops.iter().find(
                |op| matches!(op, Op::Cards { who: w, rules, .. } if (*w, *rules) == (who, by)),
            )
            else {
                continue;
            };
            match games.iter_mut().find(|g| (g.who, g.rules) == (who, by)) {
                Some(game) if game.round <= round => {}
                Some(game) => game.round = round,
                None => games.push(CardGame {
                    who,
                    deck,
                    skill,
                    rules,
                    round,
                    cards: Vec::new(),
                }),
            }
        }
    }
    for game in &mut games {
        game.cards = cards_by(world, have, game.round);
    }
    games.sort_by_key(|g| (g.round, g.who, g.rules.friendly));
    games
}

/// A map only walked through: not finished, so what's on it doesn't count
/// for [`takes`].
const UNFINISHED: &str = "grod";

/// Whether map `m` counts.
fn finished(m: usize) -> bool {
    !assets::MAPS[m].id.starts_with(UNFINISHED)
}

/// What things on the maps take besides getting there, a skill, a mastered
/// one for what's hidden: each with the places it opens something at, those
/// a code locks among what hearing it takes; no need for what only has to
/// be heard, or listened to.
pub(crate) fn takes() -> BTreeMap<Option<usize>, BTreeSet<String>> {
    let world = build();
    let skills = |path: &Path| -> BTreeSet<usize> {
        let skill = |n: &Need| match *n {
            Need::Skill(s) => Some(usize::from(s)),
            _ => None,
        };
        path.needs.iter().filter_map(skill).collect()
    };
    // What the easiest way to hear a code takes.
    let hearing = |code: &'static [u8]| {
        (world.rules.iter())
            .filter(|rule| rule.path.gains.contains(&Gain::Code(code)))
            .map(|rule| skills(&rule.path))
            .min_by_key(BTreeSet::len)
            .unwrap_or_default()
    };
    let mut takes: BTreeMap<Option<usize>, BTreeSet<String>> = BTreeMap::new();
    for rule in &world.rules {
        let data = assets::MAPS[rule.map];
        let nothing = rule.path.gains.is_empty() && rule.path.pockets.is_none();
        if !finished(rule.map) || nothing {
            continue;
        }
        let place = format!("{} {}", data.id, who(&data.npcs[rule.npc]));
        let mut needs = skills(&rule.path);
        let codes = rule.path.needs.iter().filter_map(|n| match n {
            Need::Code(code) => Some(*code),
            _ => None,
        });
        for code in codes {
            let heard = hearing(code);
            if heard.is_empty() {
                takes.entry(None).or_default().insert(place.clone());
            }
            needs.extend(heard);
        }
        for skill in needs {
            takes.entry(Some(skill)).or_default().insert(place.clone());
        }
    }
    let Need::Skill(star) = scan_star() else {
        return takes;
    };
    for data in assets::MAPS {
        // On an overworld A enters them all the same.
        for warp in data.warps.iter().filter(|w| w.secret && !data.overworld) {
            let to = assets::MAPS[usize::from(warp.map)].id;
            let places = takes.entry(Some(usize::from(star))).or_default();
            places.insert(format!("{} to {to}", data.id));
        }
    }
    takes
}

/// Whether `item` is something to eat or drink.
pub(crate) fn food(item: usize) -> bool {
    let def = &assets::ITEMS[item];
    let drink = matches!(def.effect, crate::items::Effect::Mp(_));
    def.food || drink
}

/// The items that are `wanted`, and where each comes from: who sells it, for
/// gold or Scales, makes it of something else or gives it, what drops it or
/// has it stolen, which card's Card★, and whether it's fished.
pub(crate) fn sources(wanted: impl Fn(usize) -> bool) -> Vec<(usize, BTreeSet<String>)> {
    let world = build();
    let have = walk(&world);
    let from = |item: usize| -> BTreeSet<String> {
        let gain = Gain::Item(item as u16);
        let ran = have.ran.keys().map(|&r| &world.rules[r]);
        let rules = ran.filter(|rule| finished(rule.map));
        let mut places: BTreeSet<String> = BTreeSet::new();
        for rule in rules {
            let who = || who(&assets::MAPS[rule.map].npcs[rule.npc]);
            let path = &rule.path;
            if path.wares().any(|ware| usize::from(ware) == item) {
                places.insert(format!("sold {}", who()));
            } else if path.gains.contains(&gain) {
                let how = if path.takes { "made" } else { "given" };
                places.insert(format!("{how} {}", who()));
            }
            let mut things = path.pockets.iter().flat_map(|p| p.things);
            if things.any(|&(loot, _)| loot == Loot::Item(item as u16)) {
                places.insert(format!("stolen {}", who()));
            }
            for gain in &path.gains {
                let Gain::Fight(m) = gain else { continue };
                let def = &assets::MONSTERS[usize::from(*m)];
                let drops =
                    |op: &Op| matches!(op, Op::Drop { item: i, .. } if usize::from(*i) == item);
                if def.ops.iter().any(drops) {
                    places.insert(format!("dropped {}", def.name));
                }
                if def.steals.iter().any(|&(i, _)| usize::from(i) == item) {
                    places.insert(format!("stolen {}", def.name));
                }
            }
        }
        let caught =
            |(catch, _): &(crate::items::Gain, u8)| *catch == crate::items::Gain::Item(item);
        if assets::MAPS
            .iter()
            .any(|m| m.fishing.iter().any(|w| w.catches.iter().any(caught)))
        {
            places.insert("fished".into());
        }
        for card in assets::CARDS {
            if card.becomes.contains(&(item as u16)) {
                places.insert(format!("card {}", card.name));
            }
        }
        places
    };
    (0..assets::ITEM_COUNT)
        .filter(|&item| wanted(item))
        .map(|item| (item, from(item)))
        .collect()
}

/// The way to `boss`, if it's ever fought.
pub(crate) fn way_to(boss: u16) -> Option<Way> {
    let world = build();
    let have = walk(&world);
    let (round, met) = fights(&world, &have)
        .filter(|(_, rule)| rule.path.gains.contains(&Gain::Fight(boss)))
        .min_by_key(|&(round, _)| round)?;
    Some(way_by(&world, &have, boss, round, met))
}

/// The way through all there is, to whichever monster's met last.
pub(crate) fn way_through() -> Option<Way> {
    let world = build();
    let have = walk(&world);
    let (_, met) = fights(&world, &have).max_by_key(|&(round, _)| round)?;
    let boss = met.path.gains.iter().find_map(|gain| match gain {
        Gain::Fight(monster) => Some(*monster),
        _ => None,
    })?;
    let round = have.ran.values().max()? + 1;
    Some(way_by(&world, &have, boss, round, met))
}

/// The `world` walked without each thing scripts and the ground ask for, a
/// skill or the flute: its bit in [`Takes`], and what's got all the same.
fn without(world: &World) -> Vec<(usize, Have)> {
    let asked = (world.rules.iter()).flat_map(|rule| rule.path.needs.iter().copied());
    let ice = (assets::ICE_SPELLS.iter()).map(|&s| Need::Skill(s));
    let skills = asked.chain(ice).chain([scan_star()]);
    let skills = skills.filter_map(|need| match need {
        Need::Skill(s) => Some((usize::from(s), need)),
        _ => None,
    });
    let flute = (Takes::FLUTE, Need::Item(assets::PAN_FLUTE as u16));
    let all: BTreeMap<usize, Need> = skills.chain([flute]).collect();
    (all.into_iter())
        .map(|(bit, need)| (bit, walk_lacking(world, need)))
        .collect()
}

/// The scripts with a fight in them that ran, and in which round first.
fn fights<'w>(world: &'w World, have: &Have) -> impl Iterator<Item = (usize, &'w Rule)> {
    (world.rules.iter().enumerate())
        .filter(|(_, rule)| rule.path.gains.iter().any(|g| matches!(g, Gain::Fight(_))))
        .filter_map(|(r, rule)| Some((*have.ran.get(&r)?, rule)))
}

/// The way to `boss`, `met` by that script, with all there is before
/// `round`.
fn way_by(world: &World, have: &Have, boss: u16, round: usize, met: &Rule) -> Way {
    // What takes what, but for what the boss itself does.
    let own = |have: &Have| !have.ran.keys().any(|&r| std::ptr::eq(&world.rules[r], met));
    let lacks: Vec<(usize, Have)> = (without(world).into_iter())
        .filter(|(_, have)| !own(have))
        .collect();
    let takes = |r: usize| {
        let bits = lacks.iter().filter(|(_, have)| !have.ran.contains_key(&r));
        Takes(bits.fold(0, |all, (bit, _)| all | 1 << bit))
    };
    // Those joining by then, and those the fight's own script has join
    // first, through events it triggers on the map (Hana, at the ambush).
    let events: Vec<&str> = (met.path.gains.iter())
        .take_while(|&g| *g != Gain::Fight(boss))
        .filter_map(|g| match g {
            Gain::Event(e) => Some(*e),
            _ => None,
        })
        .collect();
    let joining = (world.rules.iter())
        .filter(|r| {
            r.map == met.map && matches!(r.trigger, Trigger::Event(e) if events.contains(&e))
        })
        .flat_map(|r| &r.path.gains)
        .filter_map(|g| match g {
            Gain::Member(c) => Some(*c),
            _ => None,
        });
    let members: Vec<u16> = (have.members.iter())
        .filter(|&(_, &got)| got <= round)
        .map(|(&c, _)| c)
        .collect();
    let mut late: Vec<u16> = Vec::new();
    for c in joining {
        if !members.contains(&c) && !late.contains(&c) {
            late.push(c);
        }
    }
    // Every monster standing where they go by then, as it's reached.
    let mut standing: Vec<(usize, usize, usize)> = (world.rules.iter().enumerate())
        .filter_map(|(r, rule)| {
            let def = &assets::MAPS[rule.map].npcs[rule.npc];
            def.monster.filter(|_| rule.trigger == Trigger::Touch)?;
            let got = *have.ran.get(&r)?;
            (got <= round && finished(rule.map)).then_some((got, rule.map, rule.npc))
        })
        .collect();
    standing.sort_unstable();
    standing.dedup();
    // Touching the one at `(m, n)`: it, and those near enough to join.
    let group = |m: usize, n: usize, taken: &mut BTreeSet<(usize, usize)>| {
        let first = &assets::MAPS[m].npcs[n];
        let mut group = vec![first.monster.unwrap_or_default()];
        taken.insert((m, n));
        for &(_, om, on) in &standing {
            let other = &assets::MAPS[om].npcs[on];
            let d = other.feet - first.feet;
            let near = om == m
                && other.level == first.level
                && d.x * d.x + d.y * d.y <= crate::battle::JOIN_DISTANCE.pow(2);
            if near && group.len() < crate::battle::MAX_ENEMIES && taken.insert((om, on)) {
                group.push(other.monster.unwrap_or_default());
            }
        }
        group
    };
    let mut taken = BTreeSet::new();
    // The boss's first, so its company isn't met before.
    let boss_group = match assets::MAPS[met.map].npcs[met.npc].monster {
        Some(m) if m == boss => group(met.map, met.npc, &mut taken),
        _ => vec![boss],
    };
    let mut foes = Vec::new();
    for &(got, m, n) in &standing {
        let monster = assets::MAPS[m].npcs[n].monster.unwrap_or_default();
        if !taken.contains(&(m, n)) && !assets::MONSTERS[usize::from(monster)].boss {
            foes.push((got, m, group(m, n, &mut taken)));
        }
    }
    // The bosses a scene has them fight on the way, once each.
    let mut scenes: Vec<(usize, usize, u16)> = Vec::new();
    for (got, rule) in fights(world, have).filter(|&(got, r)| got < round && finished(r.map)) {
        for gain in &rule.path.gains {
            if let Gain::Fight(m) = *gain
                && m != boss
                && assets::MONSTERS[usize::from(m)].boss
                && !scenes.iter().any(|s| s.2 == m)
                && !standing
                    .iter()
                    .any(|&(_, map, n)| assets::MAPS[map].npcs[n].monster == Some(m))
            {
                scenes.push((got, rule.map, m));
            }
        }
    }
    foes.extend(scenes.into_iter().map(|(got, map, m)| (got, map, vec![m])));
    foes.sort_by_key(|&(got, map, _)| (got, map));
    let sold = |shops: fn(&Path) -> &Vec<Wares>| {
        let mut wares: BTreeSet<Ware> = BTreeSet::new();
        for (r, rule) in world.rules.iter().enumerate() {
            let there = |&&got: &&usize| got <= round && finished(rule.map);
            if let Some(&got) = have.ran.get(&r).filter(there) {
                let sold = shops(&rule.path).iter().flat_map(|w| w.iter());
                wares.extend(sold.map(|&(item, price)| Ware {
                    round: got,
                    item,
                    price,
                    takes: takes(r),
                }));
            }
        }
        wares.into_iter().collect()
    };
    let mut taught: BTreeMap<usize, (usize, Takes)> = BTreeMap::new();
    for (r, rule) in world.rules.iter().enumerate() {
        let there = |&&got: &&usize| got < round && finished(rule.map);
        let Some(&got) = have.ran.get(&r).filter(there) else {
            continue;
        };
        for (n, song) in assets::SONGS.iter().enumerate() {
            if rule.path.gains.contains(&Gain::Flag(song.flag)) {
                let first = taught.entry(n).or_insert((got, takes(r)));
                (first.0, first.1.0) = (first.0.min(got), first.1.0 & takes(r).0);
            }
        }
    }
    let songs = (taught.into_iter())
        .map(|(n, (got, takes))| (got, n, takes))
        .collect();
    // Each by the soonest and easiest way to them.
    let mut victims: Vec<Victim> = Vec::new();
    for (r, rule) in world.rules.iter().enumerate() {
        let there = |&&got: &&usize| got < round && finished(rule.map);
        let ran = have.ran.get(&r).filter(there);
        let (Some(&got), Some(pockets)) = (ran, rule.path.pockets) else {
            continue;
        };
        let takes = takes(r);
        match (victims.iter_mut()).find(|v| v.pockets.who == pockets.who) {
            Some(known) => {
                known.round = known.round.min(got);
                known.takes.0 &= takes.0;
            }
            None => victims.push(Victim {
                round: got,
                takes,
                name: assets::MAPS[rule.map].npcs[rule.npc].name,
                pockets,
            }),
        }
    }
    let rests: BTreeSet<usize> = (world.rules.iter().enumerate())
        .filter(|(r, rule)| rule.path.rests && have.ran.get(r).is_some_and(|&got| got <= round))
        .map(|(_, rule)| rule.map)
        .collect();
    let rest_near = (0..assets::MAPS.len())
        .filter(|&m| {
            let next = |a: usize, b: usize| {
                assets::MAPS[a]
                    .warps
                    .iter()
                    .any(|w| usize::from(w.map) == b)
            };
            rests.iter().any(|&r| r == m || next(m, r) || next(r, m))
        })
        .collect();
    let flags = (have.flags.iter())
        .filter(|&(&f, &got)| got < round && !flag(f).starts_with("here:"))
        .map(|(&f, _)| f)
        .collect();
    // Where to stand: as near the boss as can be walked to, out of its
    // reach (in tiles) by two.
    let def = &assets::MAPS[met.map].npcs[met.npc];
    let target = npc_hitbox(&Map::new(assets::MAPS[met.map]), def);
    let away = (i32::from(def.reach) + 2) * 16;
    let grid = &world.grids[met.map];
    let spot = (0..grid.h)
        .flat_map(|y| (0..grid.w).map(move |x| (x, y)))
        .filter(|&(x, y)| {
            let c = grid.comp[grid.index(x, y, 0)];
            c != u32::MAX
                && world.comps[c as usize].class == Class::Free
                && have.comps.contains_key(&(c as usize))
        })
        .map(|(x, y)| (gap(&hitbox(x, y), &target), hitbox(x, y).center()))
        .filter(|&(gap, _)| gap >= away)
        .min_by_key(|&(gap, _)| gap)
        .map(|(_, feet)| feet);
    Way {
        round,
        finds: finds(world, have, round, takes),
        songs,
        victims,
        late,
        foes,
        boss: boss_group,
        flags,
        map: met.map,
        at: spot.unwrap_or(assets::SCRIPT_WARPS[assets::NEW_GAME].to),
        wares: sold(|p| &p.shops),
        scale_wares: sold(|p| &p.scale_shops),
        rest_near,
        games: (games_in(world, have).into_iter())
            .filter(|g| g.round < round && !g.rules.friendly)
            .collect(),
        banks: banks_by(world, have, round),
        swaps: swaps(world, have, round),
        forges: forges(world, have, round),
    }
}
