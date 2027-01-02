//! Walking it: what's had by which round, till nothing more opens up.

use super::*;
use crate::skills::Kind;

/// What's been got, and in which round first.
#[derive(Default)]
pub(super) struct Have {
    pub(super) comps: BTreeMap<usize, usize>,
    pub(super) flags: BTreeMap<u16, usize>,
    pub(super) items: BTreeMap<u16, usize>,
    pub(super) members: BTreeMap<u16, usize>,
    /// Codes told.
    pub(super) codes: BTreeMap<&'static [u8], usize>,
    pub(super) fought: BTreeMap<u16, usize>,
    /// Cards, from scripts, chests and fishing: not monsters', by chance.
    pub(super) cards: BTreeMap<u16, usize>,
    pub(super) events: BTreeMap<(usize, &'static str), usize>,
    /// Rules that ran, and in which round first.
    pub(super) ran: BTreeMap<usize, usize>,
    /// Where each flag, item and member first came from.
    pub(super) from: BTreeMap<Need, Src>,
    /// What's never had, whatever's got, see [`walk_lacking`].
    lacking: Option<Need>,
}

/// Where something came from.
#[derive(Clone, Copy, Debug)]
pub(super) enum Src {
    Start,
    Rule(usize),
    /// Monster `.1`'s drop or steal, met by rule `.0`.
    Drop(usize, u16),
    Fishing(usize),
    /// Nights, rain.
    Engine,
    /// A plate on this map, a block pushed on to it: as if one always can.
    Plate(usize),
}

impl Have {
    /// Got `need` in `round` from `src`, unless they had it.
    pub(super) fn got(&mut self, need: Need, round: usize, src: Src) {
        // Worn or identified, it's what it is.
        if let Need::Item(i) = need
            && let Some(what) = assets::ITEMS[usize::from(i)].unknown
        {
            self.got(Need::Item(what), round, src);
        }
        let (map, key) = match need {
            Need::Flag(f) => (&mut self.flags, f),
            Need::Item(i) => (&mut self.items, i),
            Need::Member(c) => (&mut self.members, c),
            Need::Code(code) => {
                self.codes.entry(code).or_insert(round);
                self.from.entry(need).or_insert(src);
                return;
            }
            Need::Skill(_) => return,
        };
        // A sure source over a chance one got the same round.
        let chancy = |s: Option<&Src>| matches!(s, Some(Src::Drop(..) | Src::Fishing(_)));
        match map.get(&key) {
            None => {
                map.insert(key, round);
                self.from.insert(need, src);
            }
            Some(&r) if r == round && chancy(self.from.get(&need)) && !chancy(Some(&src)) => {
                self.from.insert(need, src);
            }
            Some(_) => {}
        }
    }

    pub(super) fn has(&self, need: Need) -> bool {
        match need {
            _ if self.lacking == Some(need) => false,
            Need::Flag(f) => self.flags.contains_key(&f),
            Need::Item(i) => self.items.contains_key(&i) || self.comes_apart(i),
            Need::Member(c) => self.members.contains_key(&c),
            Need::Code(code) => self.codes.contains_key(code),
            Need::Skill(s) => (self.items.keys()).any(|&i| teaches(i, s)),
        }
    }

    /// Whether rune `i`, an item, is in a scroll there is, to be taken apart.
    fn comes_apart(&self, i: u16) -> bool {
        let runes = |&s: &u16| {
            assets::ITEMS[usize::from(s)]
                .runes
                .iter()
                .flatten()
                .flatten()
        };
        (usize::from(i) >= assets::FIRST_RUNE)
            && (self.items.keys().flat_map(runes))
                .any(|&rune| crate::runes::item_of(rune) == usize::from(i))
    }

    /// Whether what the `(on song …)` event `e` waits for can be played: the
    /// Pan Flute got, and the song learnt, any of them for `else`. A tune
    /// takes no learning.
    pub(super) fn plays(&self, e: &str) -> bool {
        let learnt = |s: &SongDef| self.flags.contains_key(&s.flag);
        let known = match e {
            SONG_ELSE => assets::SONGS.iter().any(learnt),
            _ if tune(e).is_some() => true,
            _ => assets::SONGS.iter().any(|s| s.event == e && learnt(s)),
        };
        known && self.has(Need::Item(assets::PAN_FLUTE as u16))
    }
}

/// Whether item `i` is a scroll that teaches `skill`; or for one mastered,
/// its plain one: with time, it's mastered.
pub(super) fn teaches(i: u16, skill: u16) -> bool {
    let plain = match assets::SKILLS[usize::from(skill)].kind {
        Kind::Star { of, own: false, .. }
        | Kind::Reveal { of }
        | Kind::Redeem { of }
        | Kind::Wake { of } => of,
        _ => skill.into(),
    };
    crate::skills::taught(i.into()) == Some(plain)
}

/// What it takes to see what's hidden.
pub(super) fn scan_star() -> Need {
    Need::Skill(assets::REVEAL_SPELLS[0])
}

pub(super) fn walk(world: &World) -> Have {
    walk_without(world, |_| false)
}

/// As [`walk`], but for the rules that are `left` out.
pub(super) fn walk_without(world: &World, left: impl Fn(&Rule) -> bool) -> Have {
    walk_on(world, Have::default(), left)
}

/// As [`walk`], never having `need`.
pub(super) fn walk_lacking(world: &World, need: Need) -> Have {
    let lacking = Some(need);
    let have = Have {
        lacking,
        ..Have::default()
    };
    walk_on(world, have, |_| false)
}

/// Walking on from what they `have`, but for the rules that are `left` out.
fn walk_on(world: &World, mut have: Have, left: impl Fn(&Rule) -> bool) -> Have {
    // A new game: what the start screen's new-game gives, and where it
    // wakes the leader.
    let start = &assets::TITLE.npcs[0];
    let new_game = start.events.iter().find(|&&(e, _)| e == "new-game");
    for path in new_game.map_or_else(Vec::new, |&(_, pc)| paths(start, usize::from(pc))) {
        for gain in path.gains {
            match gain {
                Gain::Flag(f) => have.got(Need::Flag(f), 0, Src::Start),
                Gain::Item(i) => have.got(Need::Item(i), 0, Src::Start),
                Gain::Member(c) => have.got(Need::Member(c), 0, Src::Start),
                Gain::Warp(n) => {
                    let warp = &assets::SCRIPT_WARPS[usize::from(n)];
                    if let Some(c) = arrival(world, usize::from(warp.map), warp.to) {
                        have.comps.insert(c, 0);
                    }
                }
                _ => {}
            }
        }
    }
    let neighbours = {
        let mut n: HashMap<usize, Vec<usize>> = HashMap::new();
        for &(a, b) in &world.edges {
            n.entry(a).or_default().push(b);
            n.entry(b).or_default().push(a);
        }
        n
    };
    for round in 0.. {
        let before = (
            have.comps.len(),
            have.flags.len(),
            have.items.len(),
            have.members.len(),
            have.codes.len(),
            have.events.len(),
        );
        // Walk as far as the gates let them, and ice.
        let ice = (assets::ICE_SPELLS.iter()).any(|&s| have.has(Need::Skill(s)));
        let star = have.has(scan_star());
        let mut queue: VecDeque<usize> = have.comps.keys().copied().collect();
        while let Some(c) = queue.pop_front() {
            let open = |c: usize| match world.comps[c].class {
                Class::Free => true,
                Class::Wall => false,
                Class::Ice => ice,
                Class::Gate(g) => {
                    let def = &assets::MAPS[world.comps[c].map].npcs[g];
                    def.when.is_some() || opens(def).is_some_and(|f| have.flags.contains_key(&f))
                }
            };
            for &n in neighbours.get(&c).map_or(&[][..], |v| v) {
                if !have.comps.contains_key(&n) && open(n) {
                    have.comps.insert(n, round);
                    queue.push_back(n);
                }
            }
            let map = world.comps[c].map;
            for (w, from) in world.warps_from[map].iter().enumerate() {
                let warp = &assets::MAPS[map].warps[w];
                if from.contains(&c)
                    && (!warp.secret || star || assets::MAPS[map].overworld)
                    && let Some(to) = arrival(world, usize::from(warp.map), warp.to)
                    && !have.comps.contains_key(&to)
                {
                    have.comps.insert(to, round);
                    queue.push_back(to);
                }
            }
        }
        // What the scripts and monsters give, with what they have now.
        let reached_maps: BTreeSet<usize> =
            have.comps.keys().map(|&c| world.comps[c].map).collect();
        let mut gains = Vec::new();
        for (r, rule) in world.rules.iter().enumerate() {
            let near = &world.near[rule.map][rule.npc];
            let reached = |k: usize| near[k].iter().any(|c| have.comps.contains_key(c));
            let triggered = match rule.trigger {
                Trigger::Start => reached_maps.contains(&rule.map),
                Trigger::Talk => reached(0),
                Trigger::Touch if assets::MAPS[rule.map].npcs[rule.npc].monster.is_some() => {
                    reached(3)
                }
                Trigger::Touch => reached(1) || reached(0),
                Trigger::Cast => reached(2),
                Trigger::Event(e) if played(e) => have.plays(e) && reached(4),
                // All the monsters there: whoever gets there can beat them.
                Trigger::Event(defs::CLEARED | defs::VISIT | defs::RAIN) => {
                    reached_maps.contains(&rule.map)
                }
                Trigger::Event(e) => have.events.contains_key(&(rule.map, e)),
            };
            if triggered && !left(rule) && rule.path.needs.iter().all(|&n| have.has(n)) {
                have.ran.entry(r).or_insert(round);
                gains.extend(rule.path.gains.iter().map(|g| (r, g.clone())));
                let things = rule.path.pockets.iter().flat_map(|p| p.things);
                gains.extend(things.filter_map(|&(loot, _)| match loot {
                    Loot::Item(item) => Some((r, Gain::Item(item))),
                    // By chance: no more counted on than those monsters leave.
                    Loot::Card(_) | Loot::Gold(_) => None,
                }));
            }
        }
        for (r, gain) in gains {
            let map = world.rules[r].map;
            match gain {
                Gain::Flag(f) => have.got(Need::Flag(f), round, Src::Rule(r)),
                Gain::Item(i) => have.got(Need::Item(i), round, Src::Rule(r)),
                Gain::Member(c) => have.got(Need::Member(c), round, Src::Rule(r)),
                Gain::Code(code) => have.got(Need::Code(code), round, Src::Rule(r)),
                Gain::Gold | Gain::Limit(_) | Gain::Duel(..) => {}
                Gain::Card(c) => {
                    have.cards.entry(c).or_insert(round);
                }
                Gain::Event(e) => {
                    have.events.entry((map, e)).or_insert(round);
                }
                Gain::Warp(n) => {
                    let warp = &assets::SCRIPT_WARPS[usize::from(n)];
                    if let Some(c) = arrival(world, usize::from(warp.map), warp.to) {
                        have.comps.entry(c).or_insert(round);
                    }
                }
                Gain::Fight(m) => {
                    have.fought.entry(m).or_insert(round);
                    let def = &assets::MONSTERS[usize::from(m)];
                    for op in def.ops {
                        if let Op::Drop { item, .. } = *op {
                            have.got(Need::Item(item), round, Src::Drop(r, m));
                        }
                    }
                    for &(item, _) in def.steals {
                        have.got(Need::Item(item), round, Src::Drop(r, m));
                    }
                }
            }
        }
        // What the game itself does: rain some days, nights turning
        // `tomorrow:x` into `x`, fish biting where there's water, a rod and bait.
        have.got(Need::Flag(assets::RAINING), round, Src::Engine);
        let names: Vec<(u16, &str)> = (have.flags.keys())
            .filter_map(|&f| flag(f).strip_prefix("tomorrow:").map(|name| (f, name)))
            .collect();
        for (_, name) in names {
            if let Some(f) = assets::FLAG_NAMES.iter().position(|&n| n == name) {
                have.got(Need::Flag(f as u16), round, Src::Engine);
            }
        }
        for &m in &reached_maps {
            for &(_, flag) in assets::MAPS[m].plates {
                have.got(Need::Flag(flag), round, Src::Plate(m));
            }
            let fishing = [assets::FISHING_ROD, assets::BAIT]
                .iter()
                .all(|&i| have.items.contains_key(&(i as u16)));
            for lying in assets::MAPS[m].lying.iter().filter(|_| fishing) {
                match lying.catch {
                    crate::items::Gain::Item(i) => {
                        have.got(Need::Item(i as u16), round, Src::Fishing(m));
                    }
                    crate::items::Gain::Card(c) => {
                        have.cards.entry(c as u16).or_insert(round);
                    }
                    crate::items::Gain::Cards => {}
                }
                have.got(Need::Flag(lying.flag), round, Src::Fishing(m));
            }
            for water in assets::MAPS[m].fishing.iter().filter(|_| fishing) {
                let mut when = water.gates.iter().filter(|(_, set)| *set);
                if !when.all(|&(f, _)| have.flags.contains_key(&f)) {
                    continue;
                }
                for (catch, _) in water.catches {
                    match *catch {
                        crate::items::Gain::Item(i) => {
                            have.got(Need::Item(i as u16), round, Src::Fishing(m));
                        }
                        crate::items::Gain::Card(c) => {
                            have.cards.entry(c as u16).or_insert(round);
                        }
                        crate::items::Gain::Cards => {}
                    }
                }
            }
        }
        let after = (
            have.comps.len(),
            have.flags.len(),
            have.items.len(),
            have.members.len(),
            have.codes.len(),
            have.events.len(),
        );
        if after == before {
            break;
        }
    }
    have
}
