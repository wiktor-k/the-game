//! What's wrong with it, in words, and the graph for Graphviz.

use super::*;

pub(super) fn flag(f: u16) -> &'static str {
    assets::FLAG_NAMES[usize::from(f)]
}

/// Items nothing anywhere gives, reached or not: no script, chest or
/// shop, no monster's drop or steal, no catch; not in a box opened, nor a
/// card's Card★, nor what a bad scroll purifies into, nor burned into
/// one of those or worn from the start.
pub(super) fn unused(world: &World) -> Vec<u16> {
    use crate::items::{Effect, Gain as Got};
    let mut given: BTreeSet<u16> = (world.rules.iter())
        .flat_map(|r| r.path.gains.iter())
        .filter_map(|g| match g {
            Gain::Item(i) => Some(*i),
            _ => None,
        })
        .collect();
    for def in assets::MONSTERS {
        given.extend(def.steals.iter().map(|&(i, _)| i));
        given.extend(def.ops.iter().filter_map(|op| match *op {
            Op::Drop { item, .. } => Some(item),
            _ => None,
        }));
    }
    for map in assets::MAPS {
        given.extend(map.lying.iter().filter_map(|lying| match lying.catch {
            Got::Item(i) => Some(i as u16),
            _ => None,
        }));
        for water in map.fishing {
            given.extend(water.catches.iter().filter_map(|(catch, _)| match *catch {
                Got::Item(i) => Some(i as u16),
                _ => None,
            }));
        }
    }
    given.extend(assets::CARDS.iter().flat_map(|c| c.becomes));
    for c in assets::CHARACTERS {
        given.extend(c.gear.iter().flatten());
    }
    // And what those hold, and what that holds, …
    loop {
        let more: Vec<u16> = (given.iter())
            .flat_map(|&i| {
                let def = &assets::ITEMS[usize::from(i)];
                let inside: Vec<u16> = match def.effect {
                    Effect::Random(list) => (list.iter())
                        .filter_map(|(g, _)| match *g {
                            Got::Item(i) => Some(i as u16),
                            _ => None,
                        })
                        .collect(),
                    _ => Vec::new(),
                };
                inside
                    .into_iter()
                    .chain(def.purifies)
                    .chain(def.burned.iter().copied())
            })
            .filter(|i| !given.contains(i))
            .collect();
        if more.is_empty() {
            break;
        }
        given.extend(more);
    }
    (0..assets::ITEMS.len() as u16)
        .filter(|i| !given.contains(i))
        .collect()
}

pub(super) fn item(i: u16) -> &'static str {
    assets::ITEM_IDS[usize::from(i)]
}

pub(super) fn need(n: Need) -> String {
    match n {
        Need::Flag(f) => flag(f).to_string(),
        Need::Item(i) => item(i).to_string(),
        Need::Skill(s) => format!("can cast {}", assets::SKILL_IDS[usize::from(s)]),
        Need::Member(c) => assets::CHARACTER_IDS[usize::from(c)].to_string(),
        Need::Code(code) => format!("the code {}", buttons(code)),
    }
}

/// A code's buttons, as in `(hint code …)`.
pub(super) fn buttons(code: &[u8]) -> String {
    let names: Vec<&str> = (code.iter())
        .map(|&b| script::NOTES[usize::from(b)])
        .collect();
    names.join(" ")
}

/// An NPC's name for a key in `world.lisp`: its name, else where it is.
pub(super) fn who(def: &NpcDef) -> String {
    match def.name {
        "" => format!("at-{}-{}", def.feet.x, def.feet.y),
        name => name.to_string(),
    }
}

pub(super) fn place(map: usize, npc: usize) -> String {
    let data = assets::MAPS[map];
    let def = &data.npcs[npc];
    format!(
        "{} \"{}\" ({}, {})",
        data.id, def.name, def.feet.x, def.feet.y
    )
}

/// Where `src` is, in words.
pub(super) fn describe(world: &World, src: Src) -> String {
    match src {
        Src::Start => "start".into(),
        Src::Engine => "nights".into(),
        Src::Fishing(m) => format!("fishing, {}", assets::MAPS[m].id),
        Src::Plate(m) => format!("plate, {}", assets::MAPS[m].id),
        Src::Drop(r, m) => format!(
            "{}, {}",
            assets::MONSTERS[usize::from(m)].name,
            assets::MAPS[world.rules[r].map].id
        ),
        Src::Rule(r) => {
            let rule = &world.rules[r];
            let def = &assets::MAPS[rule.map].npcs[rule.npc];
            let who = match def.chest {
                Some(_) => "chest".to_string(),
                None if def.name.is_empty() => format!("({}, {})", def.feet.x, def.feet.y),
                None => def.name.to_string(),
            };
            let how = if rule.trigger == Trigger::Cast {
                "cast at "
            } else {
                ""
            };
            format!("{how}{who}, {}", assets::MAPS[rule.map].id)
        }
    }
}

/// Whether the event `e` is of something played on the Pan Flute.
pub(super) fn played(e: &str) -> bool {
    e.starts_with("song:")
}

/// Where `src` is: a component it's got from, for the graph.
pub(super) fn src_comp(world: &World, have: &Have, src: Src) -> Option<usize> {
    let anywhere = |m: usize| {
        (have.comps.keys().copied())
            .find(|&c| world.comps[c].map == m && world.comps[c].class == Class::Free)
    };
    let r = match src {
        Src::Rule(r) | Src::Drop(r, _) => r,
        Src::Fishing(m) => return anywhere(m),
        Src::Start | Src::Engine | Src::Plate(_) => return None,
    };
    let rule = &world.rules[r];
    let def = &assets::MAPS[rule.map].npcs[rule.npc];
    let k = match rule.trigger {
        Trigger::Talk => 0,
        Trigger::Touch if def.monster.is_some() => 3,
        Trigger::Touch => 1,
        Trigger::Cast => 2,
        Trigger::Event(e) if played(e) => 4,
        Trigger::Start | Trigger::Event(_) => return anywhere(rule.map),
    };
    let near = &world.near[rule.map][rule.npc][k];
    (near.iter().copied())
        .find(|c| have.comps.contains_key(c))
        .or(near.first().copied())
}

/// What `need` is called, and where it first came from: for a skill, the
/// first scroll of it got.
pub(super) fn need_src(have: &Have, n: Need) -> Option<(String, Src)> {
    let n = match n {
        Need::Skill(s) => Need::Item(
            *(have.items.iter())
                .filter(|&(&i, _)| teaches(i, s))
                .min_by_key(|&(_, &round)| round)?
                .0,
        ),
        n => n,
    };
    Some((need(n), *have.from.get(&n)?))
}

/// Something to look at: its key for `world.lisp`, like `repeatable
/// village statue`, and what it says.
pub(super) struct Finding {
    pub(super) key: String,
    pub(super) text: String,
}

/// The report: what opens up in each round, then what never does; and
/// those findings.
pub(super) fn report(world: &World, have: &Have) -> (String, Vec<Finding>) {
    let mut out = String::new();
    let rounds = (have
        .comps
        .values()
        .chain(have.items.values())
        .chain(have.flags.values()))
    .copied()
    .max()
    .unwrap_or(0);
    for round in 0..=rounds {
        let mut maps: Vec<&str> = (have.comps.iter())
            .filter(|&(&c, &r)| r == round && world.comps[c].class == Class::Free)
            .map(|(&c, _)| assets::MAPS[world.comps[c].map].id)
            .collect();
        maps.dedup();
        let items: Vec<String> = (have.items.iter())
            .filter(|&(_, &r)| r == round)
            .map(|(&i, _)| match have.from.get(&Need::Item(i)) {
                Some(&src) => format!("{} ({})", item(i), describe(world, src)),
                None => item(i).to_string(),
            })
            .collect();
        let items: Vec<&str> = items.iter().map(String::as_str).collect();
        let flags: Vec<&str> = (have.flags.iter())
            .filter(|&(&f, &r)| r == round && !flag(f).starts_with("chest:"))
            .map(|(&f, _)| flag(f))
            .collect();
        let members: Vec<&str> = (have.members.iter())
            .filter(|&(_, &r)| r == round)
            .map(|(&c, _)| assets::CHARACTER_IDS[usize::from(c)])
            .collect();
        let _ = writeln!(out, "Round {round}");
        for (what, list) in [
            ("places", maps),
            ("party", members),
            ("items", items),
            ("flags", flags),
        ] {
            if !list.is_empty() {
                let _ = writeln!(out, "  {what}: {}", list.join(", "));
            }
        }
    }
    let mut problems: Vec<Finding> = Vec::new();
    let mut find = |key: String, text: String| problems.push(Finding { key, text });
    // Codes no one tells, as far as the player gets, and those told that
    // open nothing.
    let asked = |def: &'static NpcDef| {
        def.ops.iter().filter_map(|op| match *op {
            Op::Key(code, _) => Some(code),
            _ => None,
        })
    };
    let locks: BTreeSet<&[u8]> = (assets::MAPS.iter())
        .flat_map(|data| data.npcs.iter().flat_map(asked))
        .collect();
    for (m, data) in assets::MAPS.iter().enumerate() {
        for (n, def) in data.npcs.iter().enumerate() {
            for code in asked(def).filter(|code| !have.codes.contains_key(code)) {
                find(
                    format!("untold {} {}", data.id, who(def)),
                    format!("{}: no one tells its code, {}", place(m, n), buttons(code)),
                );
            }
            for &(_, code) in def.codes.iter().filter(|(_, code)| !locks.contains(code)) {
                find(
                    format!("idle-hint {} {}", data.id, who(def)),
                    format!("{} tells {}, no lock's code", place(m, n), buttons(code)),
                );
            }
        }
    }
    // Never got to.
    let maps: BTreeSet<usize> = have.comps.keys().map(|&c| world.comps[c].map).collect();
    // Warps no one walks onto.
    for (m, data) in assets::MAPS.iter().enumerate() {
        for (w, warp) in data.warps.iter().enumerate() {
            let walked = world.warps_from[m][w]
                .iter()
                .any(|c| have.comps.contains_key(c));
            if maps.contains(&m) && !walked {
                let at = warp.area.center();
                find(
                    format!("unreachable-warp {} at-{}-{}", data.id, at.x, at.y),
                    format!(
                        "warp in {} at ({}, {}) to {} is never walked onto",
                        data.id,
                        at.x,
                        at.y,
                        assets::MAPS[usize::from(warp.map)].id
                    ),
                );
            }
        }
    }
    for (m, data) in assets::MAPS.iter().enumerate() {
        if !maps.contains(&m) {
            find(
                format!("unreached {}", data.id),
                format!("map {} is never reached", data.id),
            );
        }
    }
    for (m, data) in assets::MAPS.iter().enumerate() {
        for (n, def) in data.npcs.iter().enumerate() {
            let ran = (world.rules.iter().enumerate())
                .any(|(r, rule)| rule.map == m && rule.npc == n && have.ran.contains_key(&r));
            let has_rules = world
                .rules
                .iter()
                .any(|rule| rule.map == m && rule.npc == n);
            if !has_rules || ran || !maps.contains(&m) {
                continue;
            }
            let what = if def.chest.is_some() {
                "chest"
            } else if def.monster.is_some() {
                "monster"
            } else {
                "NPC"
            };
            // What it waits for, from its rules that are near enough.
            let missing: BTreeSet<String> = (world.rules.iter())
                .filter(|rule| rule.map == m && rule.npc == n)
                .flat_map(|rule| {
                    rule.path
                        .needs
                        .iter()
                        .filter(|&&n| !have.has(n))
                        .map(|&n| need(n))
                })
                .collect();
            let could = (world.rules.iter())
                .filter(|rule| rule.map == m && rule.npc == n)
                .any(|rule| rule.path.needs.iter().all(|&n| have.has(n)));
            let why = match could || missing.is_empty() {
                true => "can't be walked to".to_string(),
                false => format!(
                    "needs {}",
                    missing.into_iter().collect::<Vec<_>>().join(" or ")
                ),
            };
            find(
                format!("never-runs {} {}", data.id, who(def)),
                format!("{what} {}: never runs, {why}", place(m, n)),
            );
        }
    }
    for i in unused(world) {
        find(
            format!("unused {}", item(i)),
            format!("item {}: nothing gives it", item(i)),
        );
    }
    // Needed somewhere, got nowhere: things; flags no script sets.
    let mut needed = BTreeSet::new();
    for rule in &world.rules {
        needed.extend(rule.path.needs.iter().copied());
    }
    let set: BTreeSet<u16> = (world.rules.iter())
        .flat_map(|r| r.path.gains.iter())
        .filter_map(|g| match g {
            Gain::Flag(f) => Some(*f),
            _ => None,
        })
        .chain(have.flags.keys().copied())
        .collect();
    for n in needed {
        let missing = match n {
            Need::Flag(f) => !set.contains(&f) && !flag(f).starts_with("chest:"),
            _ => !have.has(n),
        };
        if missing {
            find(
                format!("missing {}", need(n)),
                format!("never got, but needed: {}", need(n)),
            );
        }
    }
    // In the way of nothing: all that's there until a flag is set, but
    // for what's picked up, and still every spot can be walked to.
    let mut by_flag: BTreeMap<(usize, u16), Vec<usize>> = BTreeMap::new();
    for (m, data) in assets::MAPS.iter().enumerate() {
        for (g, def) in data.npcs.iter().enumerate() {
            let picked_up = (world.rules.iter())
                .filter(|r| r.map == m && r.npc == g)
                .flat_map(|r| &r.path.gains)
                .any(|gain| matches!(gain, Gain::Item(_) | Gain::Card(_)));
            if let Some(f) = opens(def).filter(|_| is_gate(def) && !picked_up) {
                by_flag.entry((m, f)).or_default().push(g);
            }
        }
    }
    for ((m, f), gates) in by_flag {
        // A switch, not a gate: another script reads its flag.
        let switch = assets::MAPS.iter().enumerate().any(|(om, data)| {
            (data.npcs.iter().enumerate()).any(|(on, def)| {
                !(om == m && gates.contains(&on))
                    && def
                        .ops
                        .iter()
                        .any(|op| matches!(*op, Op::JumpIf { flag, .. } if flag == f))
            })
        });
        if !switch && around(world, m, &gates) {
            let names: Vec<String> = gates.iter().map(|&g| place(m, g)).collect();
            find(
                format!("way-around {} {}", assets::MAPS[m].id, flag(f)),
                format!(
                    "{} in the way until {} of nothing: there's a way around",
                    names.join(", "),
                    flag(f)
                ),
            );
        }
    }
    // Given for nothing again and again.
    let mut again: BTreeMap<(usize, usize), BTreeSet<String>> = BTreeMap::new();
    for rule in &world.rules {
        let def = &assets::MAPS[rule.map].npcs[rule.npc];
        let path = &rule.path;
        let free: Vec<&Gain> = (path.gains.iter())
            .filter(|g| matches!(g, Gain::Item(_) | Gain::Gold | Gain::Member(_)))
            .collect();
        // It closes itself: hiding, setting what it needed unset (or
        // what takes its NPC away), giving what it needed not had.
        let closes = path.hides
            || [def.unless, def.away, def.chest]
                .iter()
                .flatten()
                .any(|f| path.sets.contains(f))
            || path
                .needs
                .iter()
                .any(|n| matches!(n, Need::Flag(f) if path.clears.contains(f)))
            || path.nots.iter().any(|n| match n {
                Need::Flag(f) => path.sets.contains(f),
                Need::Item(i) => path.gains.contains(&Gain::Item(*i)),
                Need::Member(c) => path.gains.contains(&Gain::Member(*c)),
                Need::Skill(_) | Need::Code(_) => false,
            });
        // Events are closed, or not, where they're triggered.
        let event = matches!(rule.trigger, Trigger::Event(_) | Trigger::Start);
        if !free.is_empty() && !path.costs() && !closes && !event && def.monster.is_none() {
            let gains: Vec<String> = free
                .iter()
                .map(|g| match g {
                    Gain::Item(i) => item(*i).to_string(),
                    Gain::Gold => "gold".to_string(),
                    Gain::Member(c) => assets::CHARACTER_IDS[usize::from(*c)].to_string(),
                    _ => String::new(),
                })
                .collect();
            let entry = again.entry((rule.map, rule.npc)).or_default();
            entry.extend(gains);
        }
    }
    for ((m, n), gains) in again {
        let gains: Vec<String> = gains.into_iter().collect();
        find(
            format!(
                "repeatable {} {}",
                assets::MAPS[m].id,
                who(&assets::MAPS[m].npcs[n])
            ),
            format!("{} gives {} again and again", place(m, n), gains.join(", ")),
        );
    }
    for (c, m, n) in absent(world, have) {
        let c = assets::CHARACTER_IDS[usize::from(c)];
        let npc = who(&assets::MAPS[m].npcs[n]);
        find(
            format!("absent {c} {} {npc}", assets::MAPS[m].id),
            format!("{} has {c} speak, who may not be along", place(m, n)),
        );
    }
    for (m, n) in stuck() {
        find(
            format!(
                "stuck {} {}",
                assets::MAPS[m].id,
                who(&assets::MAPS[m].npcs[n])
            ),
            format!("{} walks into a wall", place(m, n)),
        );
    }
    // Bought here for less than shops pay for it.
    let mut cheap = BTreeSet::new();
    for rule in &world.rules {
        for &(item, price) in rule.path.shops.iter().copied().flatten() {
            let paid = assets::ITEMS[usize::from(item)].sell_price();
            if let Some(paid) = paid.filter(|&paid| paid >= price) {
                cheap.insert((rule.map, item, price, paid));
            }
        }
    }
    for (m, i, price, paid) in cheap {
        let (map, i) = (assets::MAPS[m].id, item(i));
        find(
            format!("cheap {map} {i}"),
            format!("{i} costs {price} on {map}, and any shop pays {paid} for it"),
        );
    }
    for (key, text) in crate::loose::ends() {
        find(key, text);
    }
    problems.dedup_by(|a, b| a.key == b.key);
    let _ = writeln!(out, "\n{} to look at:", problems.len());
    for p in &problems {
        let _ = writeln!(out, "  {} ({})", p.text, p.key);
    }
    let _ = writeln!(out, "\nPeople who always say the same:");
    for (map, names) in crate::loose::same_words() {
        let _ = writeln!(out, "  {map}: {}", names.join(", "));
    }
    (out, problems)
}

/// How long everyone's watched for walking into a wall, in ticks.
const WATCHED: u32 = 1200;

/// Who walks into a wall by themselves, going about on their map: which
/// NPC's, on which map.
fn stuck() -> Vec<(usize, usize)> {
    let walks = |def: &NpcDef| {
        let walk = |op: &Op| matches!(op, Op::Walk(..) | Op::Run(..) | Op::Sidle { .. });
        def.start.is_some() && def.ops.iter().any(walk)
    };
    let mut stuck = Vec::new();
    for (m, data) in assets::MAPS.iter().enumerate() {
        let Some(&feet) = entries(m).first().filter(|_| data.npcs.iter().any(walks)) else {
            continue;
        };
        let mut game = crate::Game::with_map(Map::new(data), feet);
        for _ in 0..WATCHED {
            game.update(crate::Buttons::default());
        }
        let npcs = game.npcs.iter().enumerate();
        stuck.extend(npcs.filter(|(_, npc)| npc.stuck).map(|(n, _)| (m, n)));
    }
    stuck
}

/// Scenes that have someone of the party speak who may not be along: not
/// joined by then, or gone again. Who, and which NPC's, on which map.
fn absent(world: &World, have: &Have) -> BTreeSet<(u16, usize, usize)> {
    let mut scenes: BTreeMap<u16, BTreeSet<(usize, usize)>> = BTreeMap::new();
    for (r, rule) in world.rules.iter().enumerate() {
        let map = assets::MAPS[rule.map];
        for &c in rule
            .path
            .speaks
            .iter()
            .filter(|_| have.ran.contains_key(&r))
        {
            let name = assets::CHARACTERS[usize::from(c)].name;
            // There as someone to talk to, or it's looked whether they're along.
            let there = (map.npcs.iter()).any(|npc| npc.name.eq_ignore_ascii_case(name));
            let asks = (map.npcs[rule.npc].ops.iter())
                .any(|op| matches!(*op, Op::JumpIfMember { member, .. } if member == c));
            if !there && !asks {
                scenes.entry(c).or_default().insert((rule.map, rule.npc));
            }
        }
    }
    let mut absent = BTreeSet::new();
    for (c, scenes) in scenes {
        let joins = |rule: &Rule| rule.path.gains.contains(&Gain::Member(c));
        let before = walk_without(world, joins);
        let ran =
            |have: &Have, is: &dyn Fn(&Rule) -> bool| have.ran.keys().any(|&r| is(&world.rules[r]));
        for (m, n) in scenes {
            let scene = |rule: &Rule| (rule.map, rule.npc) == (m, n);
            let speaks = |rule: &Rule| scene(rule) && rule.path.speaks.contains(&c);
            let early = !before.members.contains_key(&c) && ran(&before, &speaks);
            // Gone before it's played.
            let leaves = |rule: &Rule| rule.path.leaves.contains(&c);
            let late = || ran(have, &leaves) && ran(&walk_without(world, scene), &leaves);
            if early || late() {
                absent.insert((c, m, n));
            }
        }
    }
    absent
}

/// Whether there's a way around `gates` on map `m`: what's on their
/// sides (two at least) is joined without going through them.
pub(super) fn around(world: &World, m: usize, gates: &[usize]) -> bool {
    let theirs = |c: usize| matches!(world.comps[c].class, Class::Gate(g) if world.comps[c].map == m && gates.contains(&g));
    let sides: BTreeSet<usize> = (world.edges.iter())
        .filter_map(|&(a, b)| match (theirs(a), theirs(b)) {
            (true, false) => Some(b),
            (false, true) => Some(a),
            _ => None,
        })
        .filter(|&c| world.comps[c].class == Class::Free)
        .collect();
    // A warp where they stand, they're in the way of.
    let warp = (world.warps_from[m].iter()).any(|from| from.iter().any(|&c| theirs(c)));
    let Some(&first) = sides.iter().next().filter(|_| !warp) else {
        return false;
    };
    let mut seen = BTreeSet::from([first]);
    let mut queue = VecDeque::from([first]);
    while let Some(c) = queue.pop_front() {
        for &(a, b) in &world.edges {
            let n = match (a == c, b == c) {
                (true, _) => b,
                (_, true) => a,
                _ => continue,
            };
            if !theirs(n) && seen.insert(n) {
                queue.push_back(n);
            }
        }
    }
    sides.is_subset(&seen)
}

/// The graph for Graphviz: a box per map, its areas and gates in it,
/// warps between; red what's never reached.
pub(super) fn dot(world: &World, have: &Have) -> String {
    let mut out = String::from("digraph world {\n  rankdir=LR; node [shape=box, fontsize=10];\n");
    for (m, data) in assets::MAPS.iter().enumerate() {
        let _ = writeln!(out, "  subgraph cluster_{m} {{ label=\"{}\";", data.id);
        for (c, comp) in world
            .comps
            .iter()
            .enumerate()
            .filter(|(_, comp)| comp.map == m)
        {
            let color = if have.comps.contains_key(&c) {
                "black"
            } else {
                "red"
            };
            let (label, shape) = match comp.class {
                Class::Gate(g) => {
                    let def = &data.npcs[g];
                    let cond = match (def.when, opens(def)) {
                        (_, Some(f)) => match have.from.get(&Need::Flag(f)) {
                            Some(&src) => format!("until {}\\n← {}", flag(f), describe(world, src)),
                            None => format!("until {}", flag(f)),
                        },
                        (Some(f), None) => format!("while not {}", flag(f)),
                        _ => String::new(),
                    };
                    (format!("{}\\n{cond}", def.name), "diamond")
                }
                _ => {
                    // What's in it: chests and NPCs talked to from here.
                    let mut what: Vec<String> = Vec::new();
                    for (n, def) in data.npcs.iter().enumerate() {
                        if world.near[m][n][0].contains(&c)
                            && (def.chest.is_some() || def.monster.is_some())
                        {
                            let gives = (world.rules.iter())
                                .filter(|r| r.map == m && r.npc == n)
                                .flat_map(|r| r.path.gains.iter())
                                .find_map(|g| match g {
                                    Gain::Item(i) => Some(item(*i).to_string()),
                                    Gain::Fight(f) => {
                                        Some(assets::MONSTERS[usize::from(*f)].name.to_string())
                                    }
                                    _ => None,
                                });
                            what.extend(gives);
                        }
                    }
                    what.dedup();
                    (
                        format!("({}, {})\\n{}", comp.at.x, comp.at.y, what.join("\\n")),
                        "box",
                    )
                }
            };
            let _ = writeln!(
                out,
                "    c{c} [label=\"{label}\", shape={shape}, color={color}];"
            );
        }
        out += "  }\n";
    }
    // What opens each gate, from where it's got: its flag from whoever
    // sets it, or what its own script needs (Ice for the puddle).
    for (c, comp) in world.comps.iter().enumerate() {
        let Class::Gate(g) = comp.class else { continue };
        let Some(f) = opens(&assets::MAPS[comp.map].npcs[g]) else {
            continue;
        };
        let Some(&src) = have.from.get(&Need::Flag(f)) else {
            continue;
        };
        let mut arrows: Vec<(Option<usize>, String)> = Vec::new();
        match src {
            Src::Rule(r) if world.rules[r].map == comp.map && world.rules[r].npc == g => {
                for &n in &world.rules[r].path.needs {
                    let skip = matches!(n, Need::Flag(f) if flag(f).starts_with("chest:"));
                    if let Some((name, from)) = need_src(have, n).filter(|_| !skip) {
                        arrows.push((src_comp(world, have, from), name));
                    }
                }
            }
            src => arrows.push((src_comp(world, have, src), flag(f).to_string())),
        }
        for (from, label) in arrows {
            if let Some(from) = from {
                let _ = writeln!(
                    out,
                    "  c{from} -> c{c} [style=dotted, color=blue, fontcolor=blue, fontsize=9, label=\"{label}\"];"
                );
            }
        }
    }
    for &(a, b) in &world.edges {
        let _ = writeln!(out, "  c{a} -> c{b} [dir=none];");
    }
    for (m, data) in assets::MAPS.iter().enumerate() {
        for (w, warp) in data.warps.iter().enumerate() {
            let Some(to) = arrival(world, usize::from(warp.map), warp.to) else {
                continue;
            };
            for &from in &world.warps_from[m][w] {
                let _ = writeln!(out, "  c{from} -> c{to} [style=dashed];");
            }
        }
    }
    out += "}\n";
    out
}
