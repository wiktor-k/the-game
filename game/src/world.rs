//! The world as a graph, for checking what can be reached and got: each
//! map's walkable areas (by the game's own collision), joined by warps
//! and by gates (things in the way while a flag is or isn't set), and its
//! scripts as rules: what a section needs on the way to what it gives.
//! From the start it opens up in rounds, until nothing more does.
//!
//! Generous on purpose: any branch of a script may run, and what's needed
//! once can be had again. Gold is never short. But a code has to be told
//! first, `(hint code …)`, and what's hidden takes Scan★.
//!
//! `cargo test -p game world -- --nocapture` prints the report;
//! `WORLD_DOT=world.dot` also writes the graph for Graphviz
//! (`dot -Tsvg world.dot > world.svg`).

mod build;
mod report;
mod walk;
mod ways;

use build::*;
use report::*;
use walk::*;
pub(crate) use ways::*;

use std::collections::{BTreeMap, BTreeSet, HashMap, VecDeque};
use std::fmt::Write as _;
use std::string::{String, ToString};
use std::vec::Vec;
use std::{format, vec};

use defs::{Loot, Pockets};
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
    /// A code's buttons, told by someone, `(hint code …)`.
    Code(&'static [u8]),
}

#[derive(Clone, PartialEq, Eq, PartialOrd, Ord, Debug)]
enum Gain {
    Flag(u16),
    Item(u16),
    Member(u16),
    /// A limit break learnt: a character's.
    Limit(u16),
    Gold,
    Warp(u16),
    Fight(u16),
    Event(&'static str),
    /// A card for the Cards.
    Card(u16),
    /// A code told.
    Code(&'static [u8]),
    /// A game of cards with someone: who, and its rules.
    Duel(&'static str, crate::duel::Rules),
}

/// What a shop sells, each item at its price.
type Wares = &'static [(u16, u16)];

/// One way through a script section.
#[derive(Clone, Debug, Default)]
struct Path {
    needs: BTreeSet<Need>,
    gains: Vec<Gain>,
    /// What it needs not to be so: a flag unset, an item not had.
    nots: BTreeSet<Need>,
    /// Whether it takes something (gold, an item) on the way: a trade; not
    /// what its shops do, see [`Path::costs`].
    takes: bool,
    /// The items it takes, one by one.
    taken: Vec<u16>,
    /// Whether it lifts a curse from what the party wears.
    lifts: bool,
    /// How often luck lets it come this way, `(chance n)` after another, in
    /// a hundred each.
    luck: Vec<u8>,
    /// The flags it sets or hides its NPC: whether it can run again.
    sets: BTreeSet<u16>,
    /// Those of them set once it has taken something: what a swap done
    /// leaves.
    sealed: BTreeSet<u16>,
    clears: BTreeSet<u16>,
    hides: bool,
    /// What's to be stolen there, a few tries at it.
    pockets: Option<&'static Pockets>,
    /// The shops it opens: wares and prices; and those for Scales.
    shops: Vec<Wares>,
    scale_shops: Vec<Wares>,
    /// Who of the party speaks, or turns; and who leaves it.
    speaks: BTreeSet<u16>,
    leaves: BTreeSet<u16>,
    /// The gold it gives, so much a time.
    gold: u32,
    /// Whether it heals the party, or puts them to bed.
    rests: bool,
}

impl Path {
    /// Whether anything on the way costs something: taken, or bought.
    fn costs(&self) -> bool {
        self.takes || self.wares().next().is_some()
    }

    /// What's bought on the way, for gold or Scales.
    fn wares(&self) -> impl Iterator<Item = u16> + '_ {
        let shops = self.shops.iter().chain(&self.scale_shops);
        shops.flat_map(|wares| wares.iter().map(|&(item, _)| item))
    }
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
        let start = paths(def, usize::from(def.start?));
        let member = |n: &Need| matches!(n, Need::Member(_));
        start
            .iter()
            .filter(|p| p.hides)
            .find_map(|p| match *p.needs.iter().next()? {
                // Not for someone's not being along: that may change.
                Need::Flag(f) if p.needs.len() == 1 && !p.nots.iter().any(member) => Some(f),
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

/// What someone else does for a script is a part of it.
#[test]
fn a_way_goes_on_after_someone_else() {
    let def = NpcDef {
        ops: &[
            Op::With {
                npc: "frog",
                end: 3,
            },
            Op::Set(0),
            Op::End,
            Op::Set(1),
            Op::End,
        ],
        ..NpcDef::PROBE
    };
    let ways = paths(&def, 0);
    assert_eq!(ways.len(), 1);
    assert_eq!(ways[0].gains, [Gain::Flag(0), Gain::Flag(1)]);
}

/// What a script did before asking for an item is done without the item too.
#[test]
fn a_way_stops_at_a_question() {
    const ASKS: Op = Op::Use {
        items: &[7],
        title: None,
        otherwise: None,
        pairs: &[],
    };
    let def = NpcDef {
        ops: &[Op::Set(0), ASKS, Op::Set(1), Op::End],
        ..NpcDef::PROBE
    };
    let mut ways = paths(&def, 0);
    ways.sort_by_key(|p| p.gains.len());
    assert_eq!(ways.len(), 2);
    assert_eq!(ways[0].gains, [Gain::Flag(0)]);
    assert!(ways[0].needs.is_empty());
    assert_eq!(ways[1].needs, BTreeSet::from([Need::Item(7)]));
}

/// What a code locks opens only once it's told, by a way through a script
/// that goes by the hint.
#[test]
fn a_code_is_told_first() {
    let def = |ops: &'static [Op], codes| NpcDef {
        ops,
        codes,
        ..NpcDef::PROBE
    };
    let lock = def(&[Op::Key(&[3, 0], 2), Op::End, Op::Set(0), Op::End], &[]);
    let opened: Vec<Path> = (paths(&lock, 0).into_iter())
        .filter(|p| p.gains == [Gain::Flag(0)])
        .collect();
    assert_eq!(opened.len(), 1);
    let need = Need::Code(&[3, 0]);
    assert_eq!(opened[0].needs, BTreeSet::from([need]));
    let teller = def(
        &[
            Op::JumpIfChance {
                percent: 50,
                value: true,
                target: 3,
            },
            Op::Heal,
            Op::End,
            Op::End,
        ],
        &[(1, &[3, 0])],
    );
    let told = |p: &Path| p.gains.contains(&Gain::Code(&[3, 0]));
    assert!(paths(&teller, 0).iter().all(|p| told(p) == p.rests));
    let mut have = Have::default();
    assert!(!have.has(need));
    have.got(need, 0, Src::Start);
    assert!(have.has(need));
}

/// An item is obtainable once something that's reached gives it, not only as
/// some script does.
#[test]
fn an_item_nothing_gives_is_found() {
    let item = assets::CARD_CASE as u16;
    let mut have = Have::default();
    assert!(unobtainable(&have).contains(&item));
    have.got(Need::Item(item), 0, Src::Start);
    assert!(!unobtainable(&have).contains(&item));
}

/// The cookbook has dishes made as whoever cooks them makes them, of each two
/// things, and has each once they have.
#[test]
fn the_cookbook_says_what_they_cook() {
    let dishes = || crate::npc::Dishes::all();
    let book: BTreeSet<(usize, Vec<u16>)> = dishes()
        .flat_map(|(item, dish)| {
            dish.from
                .iter()
                .map(move |&(a, b)| (item, vec![a.min(b), a.max(b)]))
        })
        .collect();
    let mut cooked = BTreeSet::new();
    for rule in &build().rules {
        let path = &rule.path;
        for (item, dish) in dishes() {
            let learnt = path.gains.contains(&Gain::Flag(dish.flag));
            if learnt && path.gains.contains(&Gain::Item(item as u16)) {
                let mut taken = path.taken.clone();
                taken.sort_unstable();
                cooked.insert((item, taken));
            }
        }
    }
    assert_eq!(cooked, book);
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
    let allowed = assets::ALLOWED;
    let new: Vec<String> = (findings.iter())
        .filter(|f| !allowed.contains(&f.key.as_str()))
        .map(|f| format!("  {}\n    (allow {})", f.text, f.key))
        .collect();
    let stale: Vec<&&str> = (allowed.iter())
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
