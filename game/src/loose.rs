//! Loose ends in what the maps, monsters and songs say, for the world check
//! ([`crate::world`]): what's remembered and never asked about, promised and
//! never done, played and never heard; and who says the same all game long.
//! Unlike the rest of it, these look at the scripts only, not at what can be
//! reached.

use std::collections::{BTreeMap, BTreeSet};
use std::format;
use std::string::String;
use std::vec::Vec;

use crate::actor::Sprite;
use crate::assets;
use crate::npc::{NpcDef, Op};

/// Everyone on the maps, and on which.
fn everyone() -> impl Iterator<Item = (&'static str, &'static NpcDef)> {
    (assets::MAPS.iter()).flat_map(|map| map.npcs.iter().map(move |npc| (map.id, npc)))
}

/// Every step of every script there is: people's and monsters'.
fn ops() -> impl Iterator<Item = &'static Op> {
    let monsters = assets::MONSTERS.iter().flat_map(|m| m.ops);
    everyone().flat_map(|(_, npc)| npc.ops).chain(monsters)
}

/// A flag's name, but those the game keeps itself, `plot:…` and the like,
/// and what's only for a while.
fn named(flag: u16) -> Option<&'static str> {
    let name = assets::FLAG_NAMES[usize::from(flag)];
    (!name.contains(':')).then_some(name)
}

/// The loose ends, each its key for `world.lisp` and what it says.
pub fn ends() -> Vec<(String, String)> {
    let mut found = Vec::new();
    // Flags scripts set and nothing reads.
    let (mut set, mut read) = (BTreeSet::new(), BTreeSet::new());
    for op in ops() {
        match *op {
            Op::Set(flag) => set.insert(flag),
            Op::JumpIf { flag, .. } => read.insert(flag),
            _ => false,
        };
    }
    for (_, npc) in everyone() {
        read.extend(
            [npc.when, npc.unless, npc.away, npc.defeated]
                .into_iter()
                .flatten(),
        );
    }
    read.insert(assets::RAINING);
    for name in set.difference(&read).filter_map(|&flag| named(flag)) {
        found.push((
            format!("unread {name}"),
            format!("flag {name}: set, and nothing asks about it"),
        ));
    }
    // Favours asked and never done.
    let done: BTreeSet<u16> = (ops())
        .filter_map(|op| match *op {
            Op::Done(n) => Some(n),
            _ => None,
        })
        .collect();
    for (n, errand) in assets::ERRANDS.iter().enumerate() {
        // The main goal has no icon: another one takes its place.
        if errand.icon.is_some() && !done.contains(&(n as u16)) {
            found.push((
                format!("undone {}", errand.id),
                format!("errand {}: never done", errand.id),
            ));
        }
    }
    // Songs that do nothing, and that nobody has a word for.
    for song in assets::SONGS {
        let heard = everyone().any(|(_, npc)| npc.events.iter().any(|&(e, _)| e == song.event));
        if !heard && song.map.is_none() && song.battle.is_none() {
            found.push((
                format!("unheard {}", song.event),
                format!("song {}: does nothing, and nobody minds it", song.name),
            ));
        }
    }
    found
}

/// Whether what `npc` says may change as the game goes on: with a flag, who
/// or what's along, a game won; not by chance, nor by what's answered.
fn changes(npc: &NpcDef) -> bool {
    npc.when.is_some()
        || npc.unless.is_some()
        || npc.ops.iter().any(|op| {
            matches!(
                op,
                Op::JumpIf { .. }
                    | Op::JumpIfMember { .. }
                    | Op::JumpIfHas { .. }
                    | Op::JumpIfWorn { .. }
                    | Op::JumpIfAllCards { .. }
            )
        })
}

/// People who say the same from beginning to end, by map: nothing wrong
/// with that, but a place feels alive when some of them notice.
pub fn same_words() -> BTreeMap<&'static str, Vec<&'static str>> {
    let mut same: BTreeMap<_, Vec<_>> = BTreeMap::new();
    for (map, npc) in everyone() {
        let person = matches!(npc.sprite, Sprite::Character(_)) && npc.monster.is_none();
        let talks = npc.talk.is_some() && npc.ops.iter().any(|op| matches!(op, Op::Say(_)));
        if person && talks && !changes(npc) {
            same.entry(map).or_default().push(npc.name);
        }
    }
    same
}
