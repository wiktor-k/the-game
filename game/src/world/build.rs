//! Building the graph: each map's walkable areas, and its scripts as
//! rules, a way through a section each.

use super::*;
use crate::actor::overlaps;

/// Where warp `to` (feet) puts the player on `map`: its component.
pub(super) fn arrival(world: &World, map: usize, to: Point) -> Option<usize> {
    let grid = &world.grids[map];
    let (x, y) = ((to.x - 5) / STEP, (to.y - 3) / STEP);
    // Near it, if just there is in a wall.
    (0..6).find_map(|r: i32| {
        (-r..=r)
            .flat_map(|dy| (-r..=r).map(move |dx| (dx, dy)))
            .find_map(|(dx, dy)| {
                let (x, y) = (x + dx, y + dy);
                if x < 0 || y < 0 || x >= grid.w || y >= grid.h {
                    return None;
                }
                let c = grid.comp[grid.index(x, y, 0)];
                (c != u32::MAX && world.comps[c as usize].class == Class::Free)
                    .then_some(c as usize)
            })
    })
}

/// How many are given or taken, of those known with this one `picked`: of
/// what's only worked out as it's played, one.
fn at_least(n: Num, picked: Option<u16>) -> usize {
    match n {
        Num::Int(n) => n as usize,
        Num::Of(Property::Yield, thing, default) => {
            let item = which(thing, picked).map(|item| &assets::ITEMS[usize::from(item)]);
            item.and_then(|item| item.yields)
                .map_or(default as usize, usize::from)
        }
        _ => 1,
    }
}

/// How many of what the name `held` holds the script of these `ops` gives
/// later, with this one `picked` now.
fn many_of(held: u16, ops: &[Op], picked: Option<u16>) -> usize {
    let many = ops.iter().find_map(|op| match *op {
        Op::GiveThing(Thing::Held(name), Num::Held(many)) if name == held => Some(many),
        _ => None,
    });
    let set = ops.iter().find_map(|op| match *op {
        Op::Hold(name, n) if Some(name) == many => Some(at_least(n, picked)),
        _ => None,
    });
    set.unwrap_or(1)
}

/// Whether the name `held` is an object's own, kept.
fn own(held: u16) -> bool {
    assets::OWN.iter().any(|own| own.held == held)
}

/// The item `thing` is with this one `picked`, if that says; not what a name
/// holds.
fn which(thing: Thing, picked: Option<u16>) -> Option<u16> {
    match thing {
        Thing::Item(item) => Some(item),
        Thing::Held(_) => None,
        Thing::Picked => picked,
        Thing::Grows(of, default) => which(*of, picked)
            .and_then(|item| assets::ITEMS[usize::from(item)].grows)
            .or(default),
    }
}

/// The places any script has the `spot:` name `spot` hold.
fn held_by(spot: u16) -> impl Iterator<Item = u16> {
    let ops = (assets::MAPS.iter().flat_map(|m| m.npcs)).flat_map(|npc| npc.ops);
    ops.filter_map(move |op| match *op {
        Op::SetSpot { spot: of, place } if of == spot => Some(place),
        _ => None,
    })
}

/// Every place a map is entered: warps into it, scripts' (where a game
/// begins too).
pub(super) fn entries(map: usize) -> Vec<Point> {
    (assets::MAPS.iter().flat_map(|m| m.warps.iter()))
        .chain(assets::SCRIPT_WARPS)
        .chain(assets::MAPS.iter().filter_map(|m| m.exit.as_ref()))
        .filter(|w| usize::from(w.map) == map)
        .map(|w| w.to)
        .collect()
}

pub(super) fn build_grid(index: usize, data: &'static MapData, world: &mut World) {
    let map = Map::new(data);
    let size = map.size_px();
    let (w, h) = (size.width as i32 / STEP, size.height as i32 / STEP);
    let levels = data.levels.len().max(1);
    let gates: Vec<(usize, Rectangle)> = (data.npcs.iter().enumerate())
        .filter(|(_, def)| is_gate(def))
        .map(|(i, def)| (i, npc_hitbox(&map, def)))
        .collect();
    // The map with all the water that can freeze frozen.
    let mut iced = Map::new(data);
    for ty in 0..data.height as i32 {
        for tx in 0..data.width as i32 {
            iced.freeze(tx, ty);
        }
    }
    let class = |x: i32, y: i32, level: usize| {
        let hitbox = hitbox(x, y);
        if map.is_blocked(&hitbox, level as u8) {
            match level == 0 && !iced.is_blocked(&hitbox, 0) {
                true => Class::Ice,
                false => Class::Wall,
            }
        } else if let Some(&(g, _)) = gates
            .iter()
            .find(|(_, r)| crate::actor::overlaps(r, &hitbox))
        {
            Class::Gate(g)
        } else {
            Class::Free
        }
    };
    let mut classes = vec![Class::Wall; (w * h) as usize * levels];
    let at =
        |x: i32, y: i32, level: usize| (level * h as usize + y as usize) * w as usize + x as usize;
    for level in 0..levels {
        for y in 0..h {
            for x in 0..w {
                classes[at(x, y, level)] = class(x, y, level);
            }
        }
    }
    // Steps to the side, or jumps over a gap to the first spot past it,
    // switching level on a zone as the player does.
    let (classes, map) = (&classes, &map);
    let inside = move |x: i32, y: i32| x >= 0 && y >= 0 && x < w && y < h;
    let over =
        |x: i32, y: i32| (data.gaps.iter()).any(|gap| crate::actor::overlaps(gap, &hitbox(x, y)));
    let steps = move |x: i32, y: i32, level: usize| {
        [(0, -1), (1, 0), (0, 1), (-1, 0)]
            .into_iter()
            .filter_map(move |(dx, dy)| {
                let wall =
                    |x: i32, y: i32| !inside(x, y) || classes[at(x, y, level)] == Class::Wall;
                let (x, y) = match wall(x + dx, y + dy) && over(x + dx, y + dy) {
                    true => (1..=crate::walking::MAX_JUMP / STEP)
                        .map(|k| (x + dx * k, y + dy * k))
                        .find(|&(x, y)| !inside(x, y) || !over(x, y) && !wall(x, y))?,
                    false => (x + dx, y + dy),
                };
                if wall(x, y) {
                    return None;
                }
                let feet = hitbox(x, y).center();
                let level = match map.zone_level(feet) {
                    Some(l)
                        if usize::from(l) < levels
                            && classes[at(x, y, usize::from(l))] != Class::Wall =>
                    {
                        usize::from(l)
                    }
                    _ => level,
                };
                Some((x, y, level))
            })
    };
    // Everything that can be got to from where it's entered, gates or not.
    let mut seen = vec![false; classes.len()];
    let mut queue = VecDeque::new();
    for to in entries(index) {
        let (x, y) = ((to.x - 5) / STEP, (to.y - 3) / STEP);
        let start = (0..6).find_map(|r: i32| {
            (-r..=r)
                .flat_map(|dy| (-r..=r).map(move |dx| (x + dx, y + dy)))
                .find(|&(x, y)| {
                    x >= 0 && y >= 0 && x < w && y < h && classes[at(x, y, 0)] == Class::Free
                })
        });
        if let Some((x, y)) = start
            && !seen[at(x, y, 0)]
        {
            seen[at(x, y, 0)] = true;
            queue.push_back((x, y, 0));
        }
    }
    while let Some((x, y, l)) = queue.pop_front() {
        for (x, y, l) in steps(x, y, l) {
            if !seen[at(x, y, l)] {
                seen[at(x, y, l)] = true;
                queue.push_back((x, y, l));
            }
        }
    }
    // Into components of one class each.
    let mut comp = vec![u32::MAX; classes.len()];
    for level in 0..levels {
        for y in 0..h {
            for x in 0..w {
                let i = at(x, y, level);
                if !seen[i] || comp[i] != u32::MAX {
                    continue;
                }
                let id = world.comps.len() as u32;
                world.comps.push(Comp {
                    map: index,
                    class: classes[i],
                    at: hitbox(x, y).center(),
                });
                comp[i] = id;
                queue.push_back((x, y, level));
                while let Some((x, y, l)) = queue.pop_front() {
                    for (nx, ny, nl) in steps(x, y, l) {
                        let j = at(nx, ny, nl);
                        if !seen[j] {
                            continue;
                        }
                        if classes[j] == classes[i] && comp[j] == u32::MAX {
                            comp[j] = id;
                            queue.push_back((nx, ny, nl));
                        }
                    }
                }
            }
        }
    }
    // Side by side.
    for level in 0..levels {
        for y in 0..h {
            for x in 0..w {
                let a = comp[at(x, y, level)];
                if a == u32::MAX {
                    continue;
                }
                for (nx, ny, nl) in steps(x, y, level) {
                    let b = comp[at(nx, ny, nl)];
                    if b != u32::MAX && b != a {
                        world.edges.insert((a.min(b) as usize, a.max(b) as usize));
                    }
                }
            }
        }
    }
    let grid = Grid { w, h, comp };
    // Warps, from where their area holds the feet.
    let mut warps_from = vec![BTreeSet::new(); data.warps.len()];
    // NPCs: from where they're talked to, touched, cast at, met, heard.
    let mut near = vec![[(); 5].map(|_| BTreeSet::new()); data.npcs.len()];
    let boxes: Vec<Rectangle> = data.npcs.iter().map(|def| npc_hitbox(map, def)).collect();
    for level in 0..levels {
        for y in 0..h {
            for x in 0..w {
                let c = grid.comp[grid.index(x, y, level)];
                if c == u32::MAX {
                    continue;
                }
                // A warp may be where a gate stands, like behind a door.
                let me = hitbox(x, y);
                for (i, warp) in data.warps.iter().enumerate() {
                    // On an overworld it's a place, up against it will do.
                    let place = data.overworld
                        && overlaps(&warp.area.offset(crate::field::PLACE_REACH), &me);
                    if place || warp.area.contains(me.center()) {
                        warps_from[i].insert(c as usize);
                    }
                }
                if !matches!(world.comps[c as usize].class, Class::Free | Class::Ice) {
                    continue;
                }
                for (i, npc) in boxes.iter().enumerate() {
                    let gap = gap(&me, npc);
                    if gap > SONG_REACH.max(CAST + 16) {
                        continue;
                    }
                    // Facing it: just ahead, or across a counter, as
                    // `Game::npc_in_front`; casting up to three tiles.
                    let feet = me.center();
                    let target = npc.offset(4);
                    let ahead = |dir: Dir, d: i32| feet + dir.delta() * d;
                    let dirs = [Dir::Up, Dir::Right, Dir::Down, Dir::Left];
                    let talk = dirs.iter().any(|&dir| {
                        target.contains(ahead(dir, 8))
                            || data.npcs[i].across()
                                && map.is_blocked(
                                    &Rectangle::new(ahead(dir, 8), Size::new(1, 1)),
                                    level as u8,
                                )
                                && target.contains(ahead(dir, 8 + 16))
                    });
                    let cast = dirs.iter().any(|&dir| {
                        (8..=CAST)
                            .step_by(4)
                            .any(|d| target.contains(ahead(dir, d)))
                    });
                    let d = data.npcs[i].feet - feet;
                    let heard = d.x * d.x + d.y * d.y <= SONG_REACH * SONG_REACH;
                    for (k, near_enough) in [talk, gap == 0, cast, gap <= MONSTER, heard]
                        .into_iter()
                        .enumerate()
                    {
                        if near_enough {
                            near[i][k].insert(c as usize);
                        }
                    }
                }
            }
        }
    }
    world.grids.push(grid);
    world.warps_from.push(warps_from);
    world.near.push(near);
}

/// Where a question nobody answers goes, with no `else`: past the end, what
/// was done by then kept.
const STOP: u16 = u16::MAX;

/// Every way through `def`'s script from `pc`, as needs and gains.
pub(super) fn paths(def: &NpcDef, pc: usize) -> Vec<Path> {
    let ops = def.ops;
    let mut out = Vec::new();
    let mut stack = vec![(pc, Path::default(), None::<u16>, BTreeSet::<usize>::new())];
    while let Some((mut pc, mut path, picked, mut been)) = stack.pop() {
        // Enough: a script that asks after many things once has more, all
        // much the same.
        if out.len() > 2000 {
            break;
        }
        loop {
            if pc >= ops.len() || !been.insert(pc) {
                out.push(path);
                break;
            }
            let told = def.codes.iter().filter(|(op, _)| usize::from(*op) == pc);
            path.gains.extend(told.map(|&(_, code)| Gain::Code(code)));
            // Jumping there: with `need` if `value`, without it if not.
            let mut jump = |target: u16, need: Option<(Need, bool)>, picked: Option<u16>| {
                let mut path = path.clone();
                match need {
                    Some((need, true)) => path.needs.insert(need),
                    Some((need, false)) => path.nots.insert(need),
                    None => false,
                };
                stack.push((usize::from(target), path, picked, been.clone()));
            };
            match ops[pc] {
                // A song taught: as if played right.
                Op::Set(f) | Op::Teach { flag: f, .. } => {
                    path.gains.push(Gain::Flag(f));
                    path.sets.insert(f);
                    if !path.taken.is_empty() {
                        path.sealed.insert(f);
                    }
                }
                Op::Clear(f) => {
                    path.clears.insert(f);
                }
                Op::Give(item, n) => {
                    path.gains
                        .extend(std::iter::repeat_n(Gain::Item(item), at_least(n, picked)));
                }
                // Kept there for later, like what's sown.
                Op::HoldItem(name, thing) if own(name) => {
                    let kept = which(thing, picked).into_iter().cycle();
                    let kept = kept.take(many_of(name, ops, picked));
                    path.gains.extend(kept.map(Gain::Item));
                    path.later = true;
                }
                // Held out, by name, and given somewhere later.
                Op::HoldItem(_, thing) => path.gains.extend(which(thing, picked).map(Gain::Item)),
                // Gained as it was held, but for what's there from the start.
                Op::GiveThing(Thing::Held(name), n) => {
                    let start = |name| assets::HELD_START[usize::from(name)];
                    let many = match n {
                        Num::Held(many) => start(many) as usize,
                        n => at_least(n, picked),
                    };
                    let item = start(name).checked_sub(1).map(|i| Gain::Item(i as u16));
                    path.gains.extend(item.iter().cycle().take(many).cloned());
                }
                Op::GiveThing(thing, n) => {
                    let given = which(thing, picked).into_iter().cycle();
                    path.gains
                        .extend(given.take(at_least(n, picked)).map(Gain::Item));
                }
                Op::GiveCard(card, _) => path.gains.push(Gain::Card(card)),
                Op::Cards { who, rules, .. } => {
                    path.gains.push(Gain::Duel(who, rules));
                }
                Op::GiveGold(n) => {
                    path.gains.push(Gain::Gold);
                    if let crate::npc::Num::Int(n) = n {
                        path.gold += n;
                    }
                }
                Op::Join(c) => path.gains.push(Gain::Member(c)),
                Op::LearnLimit(c) => path.gains.push(Gain::Limit(c)),
                Op::Warp(n) | Op::WakeAt(n) => path.gains.push(Gain::Warp(n)),
                Op::WarpSpot { spot, otherwise } => {
                    path.gains.push(Gain::Warp(otherwise));
                    path.gains.extend(held_by(spot).map(Gain::Warp));
                }
                Op::Fight { monster, .. } => path.gains.push(Gain::Fight(monster)),
                Op::Trigger(e) => path.gains.push(Gain::Event(e)),
                Op::ShopSome { wares, of, .. } => {
                    for wares in [wares, of] {
                        path.shops.push(wares);
                        path.gains.extend(wares.iter().map(|&(i, _)| Gain::Item(i)));
                    }
                }
                Op::Shop(wares, _) | Op::ScaleShop(wares, _) => {
                    match ops[pc] {
                        Op::Shop(..) => path.shops.push(wares),
                        _ => path.scale_shops.push(wares),
                    }
                    path.gains.extend(wares.iter().map(|&(i, _)| Gain::Item(i)));
                }
                // The weapon picked at the forge, for another and a card.
                Op::Forged { .. } => {
                    let finer = picked.and_then(|i| assets::ITEMS[usize::from(i)].finer);
                    let made = picked.into_iter().chain(finer.map(|(item, _)| item));
                    path.gains.extend(made.map(Gain::Item));
                    path.takes = true;
                }
                Op::Take(item, n) => {
                    path.takes = true;
                    path.taken
                        .extend(std::iter::repeat_n(item, at_least(n, picked)));
                }
                Op::TakeThing(thing, n) => {
                    path.takes = true;
                    path.taken.extend(
                        which(thing, picked)
                            .into_iter()
                            .cycle()
                            .take(at_least(n, picked)),
                    );
                }
                Op::TakeGold(_) => path.takes = true,
                Op::LiftCurse => path.lifts = true,
                // Cards for scales, on the giving screen or set free.
                Op::GiveCards | Op::PayFreed => {
                    path.gains.push(Gain::Item(assets::SCALE as u16));
                    path.takes = true;
                }
                // Scrolls, for what a monster learns.
                Op::TeachMonsters => path.takes = true,
                Op::Say(text) => {
                    let who = assets::CHARACTERS.iter().position(|c| {
                        text.strip_prefix(c.name)
                            .is_some_and(|rest| rest.starts_with(": "))
                    });
                    path.speaks.extend(who.map(|c| c as u16));
                }
                Op::Leave(member) => {
                    path.leaves.insert(member);
                }
                Op::TurnTo(member) => {
                    path.speaks.insert(member);
                }
                Op::Heal | Op::Sleep => path.rests = true,
                Op::Hide | Op::Vanish => path.hides = true,
                Op::JumpIf {
                    flag,
                    value,
                    target,
                } => {
                    let need = Need::Flag(flag);
                    jump(target, Some((need, value)), picked);
                    match value {
                        true => path.nots.insert(need),
                        false => path.needs.insert(need),
                    };
                }
                Op::JumpIfHas {
                    item,
                    value,
                    target,
                    ..
                } => {
                    let need = Need::Item(item);
                    jump(target, Some((need, value)), picked);
                    match value {
                        true => path.nots.insert(need),
                        false => path.needs.insert(need),
                    };
                }
                // Worn, it's had.
                Op::JumpIfWorn {
                    item,
                    value,
                    target,
                } => {
                    let need = Need::Item(item);
                    jump(target, Some((need, value)), picked);
                    match value {
                        true => path.nots.insert(need),
                        false => path.needs.insert(need),
                    };
                }
                Op::JumpIfMember {
                    member,
                    value,
                    target,
                } => {
                    let need = Need::Member(member);
                    jump(target, Some((need, value)), picked);
                    match value {
                        true => path.nots.insert(need),
                        false => path.needs.insert(need),
                    };
                }
                Op::JumpIfCanCast {
                    spell,
                    value,
                    target,
                } => {
                    let need = Need::Skill(spell);
                    jump(target, Some((need, value)), picked);
                    match value {
                        true => path.nots.insert(need),
                        false => path.needs.insert(need),
                    };
                }
                Op::JumpIfPicked {
                    item,
                    value,
                    target,
                } => match picked {
                    Some(p) if (p == item) == value => {
                        pc = usize::from(target);
                        continue;
                    }
                    Some(_) => {}
                    None => jump(target, None, picked),
                },
                Op::Use {
                    items, otherwise, ..
                } => {
                    jump(otherwise.unwrap_or(STOP), None, None);
                    for &item in items {
                        jump(pc as u16 + 1, Some((Need::Item(item), true)), Some(item));
                    }
                    break;
                }
                Op::Steals { pockets, caught } => {
                    jump(caught, None, picked);
                    path.pockets = Some(pockets);
                }
                Op::Forge { wares, otherwise } => {
                    jump(otherwise.unwrap_or(STOP), None, None);
                    for &(item, _) in wares {
                        if let Some(recipe) = assets::ITEMS[usize::from(item)].forged {
                            let need = Need::Item(recipe.weapon as u16);
                            jump(pc as u16 + 1, Some((need, true)), Some(item));
                        }
                    }
                    break;
                }
                Op::AskCast {
                    spells, otherwise, ..
                } => {
                    jump(otherwise.unwrap_or(STOP), None, None);
                    for &spell in spells {
                        jump(pc as u16 + 1, Some((Need::Skill(spell), true)), Some(spell));
                    }
                    break;
                }
                Op::AskAmount { otherwise, .. } => {
                    jump(otherwise.unwrap_or(STOP), None, picked);
                    jump(pc as u16 + 1, None, picked);
                    break;
                }
                Op::Ask(_, otherwise) => {
                    jump(otherwise.unwrap_or(STOP), None, picked);
                    for op in &ops[pc + 1..] {
                        match *op {
                            Op::Choice(_, target) => jump(target, None, picked),
                            _ => break,
                        }
                    }
                    break;
                }
                Op::Key(code, target) => {
                    jump(target, Some((Need::Code(code), true)), picked);
                    jump(pc as u16 + 1, None, picked);
                    break;
                }
                Op::OneOf(n) => {
                    for k in 0..n {
                        jump(pc as u16 + 1 + k, None, picked);
                    }
                    break;
                }
                Op::JumpIfWon { target, .. }
                | Op::JumpIfCards { target, .. }
                | Op::JumpIfAllCards { target, .. }
                | Op::JumpIfFreed { target, .. }
                | Op::JumpIfCaught { target, .. }
                | Op::JumpIfLost { target, .. }
                | Op::JumpIfOn { target, .. }
                | Op::JumpIfOver { target, .. }
                | Op::JumpIfCalm { target, .. }
                | Op::JumpIfQuiet { target, .. }
                | Op::JumpIfFull { target, .. }
                | Op::JumpIfCursed { target, .. }
                | Op::JumpIfCompare { target, .. } => {
                    jump(target, None, picked);
                    if let Op::JumpIfCompare {
                        left: Num::Held(name),
                        ..
                    } = ops[pc]
                    {
                        path.asked.extend(Some(name).filter(|&name| own(name)));
                    }
                }
                Op::Hold(name, _) => path.changes |= path.asked.contains(&name),
                Op::JumpIfChance {
                    percent,
                    value,
                    target,
                } => {
                    let there = if value { percent } else { 100 - percent };
                    let mut path_there = path.clone();
                    path_there.luck.push(there);
                    path.luck.push(100 - there);
                    stack.push((usize::from(target), path_there, picked, been.clone()));
                }
                Op::Jump(target) => {
                    pc = usize::from(target);
                    continue;
                }
                // Of what someone else does: the script goes on.
                Op::End
                    if ops.iter().any(
                        |op| matches!(op, Op::With { end, .. } if usize::from(*end) == pc + 1),
                    ) => {}
                Op::End => {
                    out.push(path);
                    break;
                }
                _ => {}
            }
            pc += 1;
        }
    }
    out
}

pub(super) fn build() -> World {
    let mut world = World {
        comps: Vec::new(),
        edges: BTreeSet::new(),
        grids: Vec::new(),
        warps_from: Vec::new(),
        rules: Vec::new(),
        near: Vec::new(),
    };
    for (i, data) in assets::MAPS.iter().enumerate() {
        build_grid(i, data, &mut world);
        for (n, def) in data.npcs.iter().enumerate() {
            let mut sections: Vec<(Trigger, u16)> = Vec::new();
            sections.extend(def.start.map(|pc| (Trigger::Start, pc)));
            sections.extend(def.talk.map(|pc| (Trigger::Talk, pc)));
            sections.extend(def.touch.map(|pc| (Trigger::Touch, pc)));
            for &(event, pc) in def.events {
                let trigger = if event == CAST_EVENT {
                    Trigger::Cast
                } else {
                    Trigger::Event(event)
                };
                sections.push((trigger, pc));
            }
            for (trigger, pc) in sections {
                for mut path in paths(def, usize::from(pc)) {
                    // There only once its flag's set.
                    path.needs.extend(
                        def.when
                            .map(Need::Flag)
                            .filter(|_| trigger != Trigger::Start),
                    );
                    // Hidden, only Scan★ shows it.
                    path.needs.extend(def.secret.then(scan_star));
                    world.rules.push(Rule {
                        map: i,
                        npc: n,
                        trigger,
                        path,
                    });
                }
            }
            // A monster: beaten, it drops what it drops.
            if let Some(m) = def.monster {
                let mut path = Path::default();
                path.gains.push(Gain::Fight(m));
                path.gains.extend(def.defeated.map(Gain::Flag));
                path.needs.extend(def.when.map(Need::Flag));
                world.rules.push(Rule {
                    map: i,
                    npc: n,
                    trigger: Trigger::Touch,
                    path,
                });
            }
        }
    }
    world
}
