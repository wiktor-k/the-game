//! The world as a graph, for checking what can be reached and got: each
//! map's walkable areas (by the game's own collision), joined by warps
//! and by gates (things in the way while a flag is or isn't set), and its
//! scripts as rules: what a section needs on the way to what it gives.
//! From the start it opens up in rounds, until nothing more does.
//!
//! Generous on purpose: any branch of a script may run, and what's needed
//! once can be had again. Gold is never short.
//!
//! `cargo test -p game world -- --nocapture` prints the report;
//! `WORLD_DOT=world.dot` also writes the graph for Graphviz
//! (`dot -Tsvg world.dot > world.svg`).

use std::collections::{BTreeMap, BTreeSet, HashMap, VecDeque};
use std::fmt::Write as _;
use std::string::{String, ToString};
use std::vec::Vec;
use std::{format, vec};

use embedded_graphics::prelude::*;
use embedded_graphics::primitives::Rectangle;

use crate::actor::{Actor, Dir, Sprite};
use crate::assets::{self, MapData};
use crate::flute::{SongDef, tune};
use crate::map::Map;
use crate::npc::{CAST_EVENT, NpcDef, Op};
use crate::pastimes::{SONG_ELSE, SONG_REACH};

/// Grid of the player's hitbox's top left corner, in pixels.
const STEP: i32 = 2;
const HITBOX: Size = Size::new(10, 7);
/// How close the player's hitbox comes to touch something or be found by
/// a monster; talking and casting are as the game does, ahead of the feet.
const MONSTER: i32 = 24;
const CAST: i32 = 48;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Class {
    Wall,
    Free,
    /// In the way of the NPC with this index, a gate.
    Gate(usize),
    /// Water Ice freezes: walked on once the party can cast it. Sliding
    /// on it isn't followed: as if walked.
    Ice,
}

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug, Hash)]
enum Need {
    Flag(u16),
    Item(u16),
    Skill(u16),
    Member(u16),
}

#[derive(Clone, PartialEq, Eq, PartialOrd, Ord, Debug)]
enum Gain {
    Flag(u16),
    Item(u16),
    Member(u16),
    Gold,
    Warp(u16),
    Fight(u16),
    Event(&'static str),
    /// A card for the Cards.
    Card(u16),
    /// A game of cards with someone: who, and whether it's friendly.
    Duel(&'static str, bool),
}

/// One way through a script section.
#[derive(Clone, Debug, Default)]
struct Path {
    needs: BTreeSet<Need>,
    gains: Vec<Gain>,
    /// What it needs not to be so: a flag unset, an item not had.
    nots: BTreeSet<Need>,
    /// Whether it takes something (gold, an item) on the way: a trade.
    takes: bool,
    /// The flags it sets or hides its NPC: whether it can run again.
    sets: BTreeSet<u16>,
    clears: BTreeSet<u16>,
    hides: bool,
    /// What it had set when it hid its NPC first.
    hid_after: Option<BTreeSet<u16>>,
    /// The shops it opens: wares and prices.
    shops: Vec<&'static [(u16, u16)]>,
    /// The gold it gives, so much a time.
    gold: u32,
    /// Whether it heals the party, or puts them to bed.
    rests: bool,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Trigger {
    Start,
    Talk,
    Touch,
    Cast,
    Event(&'static str),
}

/// A connected part of a map, by one class: walkable, or a gate's.
struct Comp {
    map: usize,
    class: Class,
    /// A spot in it (feet), for the report.
    at: Point,
}

/// A map's grid: each (level, cell) is in a component, or none (walls and
/// what can't be got to from where the map's entered).
struct Grid {
    w: i32,
    h: i32,
    comp: Vec<u32>,
}

impl Grid {
    fn index(&self, x: i32, y: i32, level: usize) -> usize {
        (level * self.h as usize + y as usize) * self.w as usize + x as usize
    }
}

fn hitbox(x: i32, y: i32) -> Rectangle {
    Rectangle::new(Point::new(x * STEP, y * STEP), HITBOX)
}

/// How far apart `a` and `b` are, 0 if they touch or overlap.
fn gap(a: &Rectangle, b: &Rectangle) -> i32 {
    let (a1, b1) = (a.top_left + a.size, b.top_left + b.size);
    let dx = (a.top_left.x - b1.x).max(b.top_left.x - a1.x).max(0);
    let dy = (a.top_left.y - b1.y).max(b.top_left.y - a1.y).max(0);
    dx.max(dy)
}

fn npc_hitbox(map: &Map, def: &NpcDef) -> Rectangle {
    Actor::new(def.sprite, map, def.feet, def.level, Dir::Down).hitbox()
}

/// The flag that takes it away for good: its `unless`, or one its start
/// section hides it on, like the cave's rubble.
fn opens(def: &NpcDef) -> Option<u16> {
    def.unless.or_else(|| {
        let start = paths(def.ops, usize::from(def.start?));
        start
            .iter()
            .filter(|p| p.hides)
            .find_map(|p| match *p.needs.iter().next()? {
                Need::Flag(f) if p.needs.len() == 1 => Some(f),
                _ => None,
            })
    })
}

/// Whether it's in the way while its flag says so: a gate. Not a monster,
/// not something flat, not a spot walked onto.
fn is_gate(def: &NpcDef) -> bool {
    (def.when.is_some() || opens(def).is_some())
        && def.monster.is_none()
        && !matches!(def.sprite, Sprite::Flat(_))
        && !(matches!(def.sprite, Sprite::Hidden(_)) && def.touch.is_some())
}

struct World {
    comps: Vec<Comp>,
    /// Components side by side.
    edges: BTreeSet<(usize, usize)>,
    grids: Vec<Grid>,
    /// Per map, per warp: the components it's walked into from.
    warps_from: Vec<Vec<BTreeSet<usize>>>,
    rules: Vec<Rule>,
    /// Per map, per NPC: the walkable components it's talked to, touched,
    /// cast at, met or heard from.
    near: Vec<Vec<[BTreeSet<usize>; 5]>>,
}

struct Rule {
    map: usize,
    npc: usize,
    trigger: Trigger,
    path: Path,
}

/// Where warp `to` (feet) puts the player on `map`: its component.
fn arrival(world: &World, map: usize, to: Point) -> Option<usize> {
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

/// Every place a map is entered: warps into it, scripts' (where a game
/// begins too).
fn entries(map: usize) -> Vec<Point> {
    (assets::MAPS.iter().flat_map(|m| m.warps.iter()))
        .chain(assets::SCRIPT_WARPS)
        .chain(assets::MAPS.iter().filter_map(|m| m.exit.as_ref()))
        .filter(|w| usize::from(w.map) == map)
        .map(|w| w.to)
        .collect()
}

fn build_grid(index: usize, data: &'static MapData, world: &mut World) {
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
                    if warp.area.contains(me.center()) {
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
                            || map.is_blocked(
                                &Rectangle::new(ahead(dir, 8), Size::new(1, 1)),
                                level as u8,
                            ) && target.contains(ahead(dir, 8 + 16))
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

/// Every way through `ops` from `pc`, as needs and gains.
fn paths(ops: &[Op], pc: usize) -> Vec<Path> {
    let mut out = Vec::new();
    let mut stack = vec![(pc, Path::default(), None::<u16>, BTreeSet::<usize>::new())];
    while let Some((mut pc, mut path, picked, mut been)) = stack.pop() {
        if out.len() > 2000 {
            break;
        }
        loop {
            if pc >= ops.len() || !been.insert(pc) {
                out.push(path);
                break;
            }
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
                }
                Op::Clear(f) => {
                    path.clears.insert(f);
                }
                Op::Give(item, _) => path.gains.push(Gain::Item(item)),
                Op::GiveCard(card, _) => path.gains.push(Gain::Card(card)),
                Op::Cards { who, rules, .. } => {
                    path.gains.push(Gain::Duel(who, rules.friendly));
                }
                Op::GiveGold(n) => {
                    path.gains.push(Gain::Gold);
                    if let crate::npc::Num::Int(n) = n {
                        path.gold += n;
                    }
                }
                Op::Join(c) => path.gains.push(Gain::Member(c)),
                Op::Warp(n) | Op::WakeAt(n) => path.gains.push(Gain::Warp(n)),
                Op::Fight { monster, .. } => path.gains.push(Gain::Fight(monster)),
                Op::Trigger(e) => path.gains.push(Gain::Event(e)),
                Op::Shop(wares) | Op::ScaleShop(wares) => {
                    if matches!(ops[pc], Op::Shop(_)) {
                        path.shops.push(wares);
                    }
                    path.gains.extend(wares.iter().map(|&(i, _)| Gain::Item(i)));
                    path.takes = true;
                }
                Op::Take(..) | Op::TakeGold(_) | Op::TakePicked => path.takes = true,
                // Cards for scales, on the giving screen.
                Op::GiveCards => {
                    path.gains.push(Gain::Item(assets::SCALE as u16));
                    path.takes = true;
                }
                Op::Heal | Op::Sleep => path.rests = true,
                Op::Hide | Op::Vanish => {
                    path.hides = true;
                    path.hid_after.get_or_insert_with(|| path.sets.clone());
                }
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
                    if let Some(o) = otherwise {
                        jump(o, None, None);
                    }
                    for &item in items {
                        jump(pc as u16 + 1, Some((Need::Item(item), true)), Some(item));
                    }
                    break;
                }
                Op::AskCast {
                    spells, otherwise, ..
                } => {
                    if let Some(o) = otherwise {
                        jump(o, None, None);
                    }
                    for &spell in spells {
                        jump(pc as u16 + 1, Some((Need::Skill(spell), true)), Some(spell));
                    }
                    break;
                }
                Op::Ask(_) => {
                    for op in &ops[pc + 1..] {
                        match *op {
                            Op::Choice(_, target) => jump(target, None, picked),
                            _ => break,
                        }
                    }
                    break;
                }
                // As if any code's known.
                Op::Key(_, target) => {
                    jump(target, None, picked);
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
                | Op::JumpIfLost { target, .. }
                | Op::JumpIfOn { target, .. }
                | Op::JumpIfOver { target, .. }
                | Op::JumpIfCalm { target, .. }
                | Op::JumpIfFull { target, .. }
                | Op::JumpIfCursed { target, .. }
                | Op::JumpIfChance { target, .. }
                | Op::JumpIfCompare { target, .. } => jump(target, None, picked),
                Op::Jump(target) => {
                    pc = usize::from(target);
                    continue;
                }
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

fn build() -> World {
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
                for mut path in paths(def.ops, usize::from(pc)) {
                    // There only once its flag's set.
                    path.needs.extend(
                        def.when
                            .map(Need::Flag)
                            .filter(|_| trigger != Trigger::Start),
                    );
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

/// What's been got, and in which round first.
#[derive(Default)]
struct Have {
    comps: BTreeMap<usize, usize>,
    flags: BTreeMap<u16, usize>,
    items: BTreeMap<u16, usize>,
    members: BTreeMap<u16, usize>,
    fought: BTreeMap<u16, usize>,
    /// Cards, from scripts, chests and fishing: not monsters', by chance.
    cards: BTreeMap<u16, usize>,
    events: BTreeMap<(usize, &'static str), usize>,
    /// Rules that ran, and in which round first.
    ran: BTreeMap<usize, usize>,
    /// Where each flag, item and member first came from.
    from: BTreeMap<Need, Src>,
}

/// Where something came from.
#[derive(Clone, Copy, Debug)]
enum Src {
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
    fn got(&mut self, need: Need, round: usize, src: Src) {
        let (map, key) = match need {
            Need::Flag(f) => (&mut self.flags, f),
            Need::Item(i) => (&mut self.items, i),
            Need::Member(c) => (&mut self.members, c),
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

    fn has(&self, need: Need) -> bool {
        match need {
            Need::Flag(f) => self.flags.contains_key(&f),
            Need::Item(i) => self.items.contains_key(&i),
            Need::Member(c) => self.members.contains_key(&c),
            Need::Skill(s) => (self.items.keys())
                .any(|&i| crate::skills::taught(usize::from(i)) == Some(usize::from(s))),
        }
    }

    /// Whether what the `(on song …)` event `e` waits for can be played: the
    /// Pan Flute got, and the song learnt, any of them for `else`. A tune
    /// takes no learning.
    fn plays(&self, e: &str) -> bool {
        let learnt = |s: &SongDef| self.flags.contains_key(&s.flag);
        let known = match e {
            SONG_ELSE => assets::SONGS.iter().any(learnt),
            _ if tune(e).is_some() => true,
            _ => assets::SONGS.iter().any(|s| s.event == e && learnt(s)),
        };
        known && self.items.contains_key(&(assets::PAN_FLUTE as u16))
    }
}

fn walk(world: &World) -> Have {
    let mut have = Have::default();
    // A new game: what the start screen's new-game gives, and where it
    // wakes the leader.
    let start = &assets::TITLE.npcs[0];
    let new_game = start.events.iter().find(|&&(e, _)| e == "new-game");
    for path in new_game.map_or_else(Vec::new, |&(_, pc)| paths(start.ops, usize::from(pc))) {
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
            have.events.len(),
        );
        // Walk as far as the gates let them, and ice.
        let ice = (assets::ICE_SPELLS.iter()).any(|&s| have.has(Need::Skill(s)));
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
                Trigger::Event(e) => have.events.contains_key(&(rule.map, e)),
            };
            if triggered && rule.path.needs.iter().all(|&n| have.has(n)) {
                have.ran.entry(r).or_insert(round);
                gains.extend(rule.path.gains.iter().map(|g| (r, g.clone())));
            }
        }
        for (r, gain) in gains {
            let map = world.rules[r].map;
            match gain {
                Gain::Flag(f) => have.got(Need::Flag(f), round, Src::Rule(r)),
                Gain::Item(i) => have.got(Need::Item(i), round, Src::Rule(r)),
                Gain::Member(c) => have.got(Need::Member(c), round, Src::Rule(r)),
                Gain::Gold | Gain::Duel(..) => {}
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
        // `tomorrow:x` into `x` and growing what's planted (or weeds),
        // fish biting where there's water, a rod and bait.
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
            for def in assets::MAPS[m].npcs {
                if let Some(plot) = def.plot {
                    have.got(Need::Flag(plot.weeds), round, Src::Engine);
                    if plot.seeds.iter().any(|(f, _)| have.flags.contains_key(f)) {
                        have.got(Need::Flag(plot.ripe), round, Src::Engine);
                    }
                }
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
            have.events.len(),
        );
        if after == before {
            break;
        }
    }
    have
}

fn flag(f: u16) -> &'static str {
    assets::FLAG_NAMES[usize::from(f)]
}

/// Items nothing anywhere gives, reached or not: no script, chest or
/// shop, no monster's drop or steal, no catch; not in a box opened, nor a
/// card's Card★, nor what a bad scroll purifies into, nor burned into
/// one of those or worn from the start.
fn unused(world: &World) -> Vec<u16> {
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

fn item(i: u16) -> &'static str {
    assets::ITEM_IDS[usize::from(i)]
}

fn need(n: Need) -> String {
    match n {
        Need::Flag(f) => flag(f).to_string(),
        Need::Item(i) => item(i).to_string(),
        Need::Skill(s) => format!("can cast {}", assets::SKILL_IDS[usize::from(s)]),
        Need::Member(c) => assets::CHARACTER_IDS[usize::from(c)].to_string(),
    }
}

/// An NPC's name for a key in `world.lisp`: its name, else where it is.
fn who(def: &NpcDef) -> String {
    match def.name {
        "" => format!("at-{}-{}", def.feet.x, def.feet.y),
        name => name.to_string(),
    }
}

fn place(map: usize, npc: usize) -> String {
    let data = assets::MAPS[map];
    let def = &data.npcs[npc];
    format!(
        "{} \"{}\" ({}, {})",
        data.id, def.name, def.feet.x, def.feet.y
    )
}

/// What's on the way to monster `boss`, for the boss bench's journey.
pub(crate) struct Way {
    /// The round it's first fought in.
    pub round: usize,
    /// What's got before from chests and people: not drops, trades or
    /// fishing, which the journey wins for itself.
    pub items: Vec<u16>,
    /// Who's in the party by then.
    pub members: Vec<u16>,
    /// Who joins in the fight's own script, just before it, as they come
    /// (Hana, hurt, at the ambush): no rest for them first.
    pub late: Vec<u16>,
    /// The monsters met before, in the order they're reached, grouped as
    /// the game does: touching one, those near it join; no bosses. On which
    /// map each group is.
    pub foes: Vec<(usize, Vec<u16>)>,
    /// The maps with somewhere to rest by then, on them or a warp away:
    /// the party heals there, not going home.
    pub rest_near: BTreeSet<usize>,
    /// The boss, and who joins it.
    pub boss: Vec<u16>,
    /// The flags set by then, and where the boss is met: a map and feet.
    pub flags: Vec<u16>,
    pub map: usize,
    pub at: Point,
    /// What shops sell by then, for gold: each item at its lowest price.
    pub wares: Vec<(u16, u16)>,
    /// Gold given by then, each giving once.
    pub gold: u32,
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
    /// The cards the party has by then, one of each kind: given, found in
    /// chests or fished, not won from monsters by chance.
    pub cards: Vec<u16>,
}

/// Every game of cards in the scripts, friendly or not, as first met, in
/// the order they're met.
pub(crate) fn card_games() -> Vec<CardGame> {
    let world = build();
    let have = walk(&world);
    let mut games: Vec<CardGame> = Vec::new();
    for (r, rule) in world.rules.iter().enumerate() {
        let Some(&round) = have.ran.get(&r) else {
            continue;
        };
        for gain in &rule.path.gains {
            let &Gain::Duel(who, friendly) = gain else {
                continue;
            };
            let ops = assets::MAPS[rule.map].npcs[rule.npc].ops;
            let Some(&Op::Cards {
                deck, skill, rules, ..
            }) = ops.iter().find(
                |op| matches!(op, Op::Cards { who: w, rules, .. } if *w == who && rules.friendly == friendly),
            ) else {
                continue;
            };
            match games
                .iter_mut()
                .find(|g| (g.who, g.rules.friendly) == (who, friendly))
            {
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
        let had = have.cards.iter().filter(|&(_, &got)| got <= game.round);
        game.cards = had.map(|(&c, _)| c).collect();
    }
    games.sort_by_key(|g| (g.round, g.who, g.rules.friendly));
    games
}

/// The way to `boss`, if it's ever fought.
pub(crate) fn way_to(boss: u16) -> Option<Way> {
    let world = build();
    let have = walk(&world);
    let (round, met) = (world.rules.iter().enumerate())
        .filter(|(_, rule)| rule.path.gains.contains(&Gain::Fight(boss)))
        .filter_map(|(r, rule)| Some((*have.ran.get(&r)?, rule)))
        .min_by_key(|&(round, _)| round)?;
    let given = |i: &u16| matches!(have.from.get(&Need::Item(*i)), Some(Src::Rule(r)) if !world.rules[*r].path.takes);
    let items = (have.items.iter())
        .filter(|&(i, &got)| got < round && given(i))
        .map(|(&i, _)| i)
        .collect();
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
            (got <= round).then_some((got, rule.map, rule.npc))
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
    for &(_, m, n) in &standing {
        let monster = assets::MAPS[m].npcs[n].monster.unwrap_or_default();
        if !taken.contains(&(m, n)) && !assets::MONSTERS[usize::from(monster)].boss {
            foes.push((m, group(m, n, &mut taken)));
        }
    }
    let before = |r: &usize| have.ran.get(r).is_some_and(|&got| got < round);
    let mut wares: Vec<(u16, u16)> = (world.rules.iter().enumerate())
        .filter(|(r, _)| before(r))
        .flat_map(|(_, rule)| rule.path.shops.iter().flat_map(|w| w.iter().copied()))
        .collect();
    wares.sort_unstable();
    wares.dedup_by_key(|w| w.0);
    // Of the ways through one person's scripts, the one that gives most.
    let mut given: BTreeMap<(usize, usize), u32> = BTreeMap::new();
    for (_, rule) in world.rules.iter().enumerate().filter(|(r, _)| before(r)) {
        let most = given.entry((rule.map, rule.npc)).or_default();
        *most = (*most).max(rule.path.gold);
    }
    let gold = given.values().sum();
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
    Some(Way {
        round,
        items,
        members,
        late,
        foes,
        boss: boss_group,
        flags,
        map: met.map,
        at: spot.unwrap_or(assets::SCRIPT_WARPS[assets::NEW_GAME].to),
        wares,
        gold,
        rest_near,
    })
}

/// Where `src` is, in words.
fn describe(world: &World, src: Src) -> String {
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
fn played(e: &str) -> bool {
    e.starts_with("song:")
}

/// Where `src` is: a component it's got from, for the graph.
fn src_comp(world: &World, have: &Have, src: Src) -> Option<usize> {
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
fn need_src(have: &Have, n: Need) -> Option<(String, Src)> {
    let n = match n {
        Need::Skill(s) => Need::Item(
            *(have.items.iter())
                .filter(|&(&i, _)| crate::skills::taught(usize::from(i)) == Some(usize::from(s)))
                .min_by_key(|&(_, &round)| round)?
                .0,
        ),
        n => n,
    };
    Some((need(n), *have.from.get(&n)?))
}

/// Something to look at: its key for `world.lisp`, like `repeatable
/// village statue`, and what it says.
struct Finding {
    key: String,
    text: String,
}

/// The report: what opens up in each round, then what never does; and
/// those findings.
fn report(world: &World, have: &Have) -> (String, Vec<Finding>) {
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
                .any(|r| r.path.gains.iter().any(|g| matches!(g, Gain::Item(_))));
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
    // A start section that's only (when x (hide)): (unless x) says it,
    // and is checked all the time.
    for (m, data) in assets::MAPS.iter().enumerate() {
        for (n, def) in data.npcs.iter().enumerate() {
            let Some(start) = def.start.map(usize::from) else {
                continue;
            };
            // Not if a script hides it before the flag's set, like a
            // scene's zone: `unless` would show it again.
            let hides_early = |f: u16| {
                (world.rules.iter())
                    .filter(|r| r.map == m && r.npc == n && r.trigger != Trigger::Start)
                    .any(|r| {
                        r.path
                            .hid_after
                            .as_ref()
                            .is_some_and(|set| !set.contains(&f))
                    })
            };
            if let [
                Op::JumpIf {
                    flag: f,
                    value: false,
                    target,
                },
                Op::Hide,
                Op::End,
                ..,
            ] = def.ops[start..]
                && usize::from(target) == start + 2
                && def.unless.is_none()
                && !hides_early(f)
            {
                find(
                    format!("start-hide {} {}", data.id, who(def)),
                    format!(
                        "{}: (on start (when {} (hide))) is (unless {}) said longer",
                        place(m, n),
                        flag(f),
                        flag(f)
                    ),
                );
            }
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
                Need::Skill(_) => false,
            });
        // Events are closed, or not, where they're triggered.
        let event = matches!(rule.trigger, Trigger::Event(_) | Trigger::Start);
        if !free.is_empty() && !path.takes && !closes && !event && def.monster.is_none() {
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

/// Whether there's a way around `gates` on map `m`: what's on their
/// sides (two at least) is joined without going through them.
fn around(world: &World, m: usize, gates: &[usize]) -> bool {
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
fn dot(world: &World, have: &Have) -> String {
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

/// The findings `world.lisp` allows: `(allow key)`, one a line.
fn allowed() -> Vec<String> {
    (include_str!("../world.lisp").lines())
        .filter_map(|line| line.trim().strip_prefix("(allow ")?.strip_suffix(')'))
        .map(|key| key.split_whitespace().collect::<Vec<_>>().join(" "))
        .collect()
}

/// A song's heard once it's learnt and there's a flute to play it on; a
/// tune takes only the flute, and `else` any song.
#[test]
fn songs_wait_for_the_flute() {
    let song = &assets::SONGS[0];
    let other = assets::SONGS[1].event;
    let mut have = Have::default();
    have.flags.insert(song.flag, 0);
    assert!(!have.plays(song.event) && !have.plays("song:425"));
    have.items.insert(assets::PAN_FLUTE as u16, 0);
    assert!(have.plays(song.event) && have.plays(SONG_ELSE) && have.plays("song:425"));
    assert!(!have.plays(other), "not learnt");
    have.flags.clear();
    assert!(!have.plays(SONG_ELSE), "no song at all");
}

/// Fails on findings `world.lisp` doesn't allow, and on what it allows
/// that's no longer found.
#[test]
fn world() {
    let world = build();
    let have = walk(&world);
    let (text, findings) = report(&world, &have);
    std::println!("{text}");
    if let Ok(path) = std::env::var("WORLD_DOT") {
        std::fs::write(&path, dot(&world, &have)).unwrap();
    }
    assert!(have.comps.len() > 1, "the start leads somewhere");
    let allowed = allowed();
    let new: Vec<String> = (findings.iter())
        .filter(|f| !allowed.contains(&f.key))
        .map(|f| format!("  {}\n    (allow {})", f.text, f.key))
        .collect();
    let stale: Vec<&String> = (allowed.iter())
        .filter(|key| !findings.iter().any(|f| f.key == **key))
        .collect();
    assert!(
        new.is_empty(),
        "new findings; fix them, or allow them in game/world.lisp:\n{}",
        new.join("\n")
    );
    assert!(
        stale.is_empty(),
        "game/world.lisp allows what's no longer found, remove: {stale:?}"
    );
}
