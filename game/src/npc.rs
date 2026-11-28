//! NPCs and the interpreter for their scripts, compiled by the `script`
//! crate at build time. Every NPC runs its script a little each tick, so
//! scripts never stop the game.

use embedded_graphics::{prelude::*, primitives::Rectangle};

use crate::{
    actor::{Actor, Dir, SUBPX, Sprite, overlaps},
    dialogue::Dialogue,
    items::MAX_COUNT,
    map::{Map, TILE},
};

/// Walking speed in sub-pixels per tick.
const SPEED: i32 = 8;
/// Ops run per tick at most, so a loop without waiting can't hang the game.
const MAX_OPS_PER_TICK: usize = 64;

/// See `script::Op`.
#[derive(Clone, Copy, Debug)]
#[allow(dead_code)] // which ops are created depends on the scripts
pub enum Op {
    Say(&'static str),
    Walk(Dir, u8),
    Face(Dir),
    FacePlayer,
    Wait(u16),
    Set(u16),
    Clear(u16),
    Give(u16, u8),
    Take(u16, u8),
    JumpIf {
        flag: u16,
        value: bool,
        target: u16,
    },
    JumpIfHas {
        item: u16,
        count: u8,
        value: bool,
        target: u16,
    },
    Jump(u16),
    End,
}

/// An NPC as placed in Tiled.
pub struct NpcDef {
    /// Name in Tiled, for debugging.
    #[allow(dead_code)]
    pub name: &'static str,
    pub sprite: Sprite,
    /// For chests: the flag that says it's open.
    pub chest: Option<u16>,
    /// In pixels.
    pub feet: Point,
    pub level: u8,
    pub dir: Dir,
    pub ops: &'static [Op],
    /// Where the `start` and `talk` sections begin.
    pub start: Option<u16>,
    pub talk: Option<u16>,
}

/// What a script sees and changes outside its own NPC.
pub struct World<'a> {
    pub map: &'a Map,
    pub flags: &'a mut [bool],
    /// How many of each item the player has.
    pub inventory: &'a mut [u8],
    pub dialogue: &'a mut Option<Dialogue>,
    pub player: &'a Actor,
    /// Hitbox and level of the player (first) and every NPC.
    pub actors: &'a [(Rectangle, u8)],
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum Wait {
    Ready,
    Ticks(u16),
    /// Direction and sub-pixels left to walk.
    Walk(Dir, i32),
    /// Until our text box is closed.
    Say,
    Done,
}

#[derive(Clone, Copy, Debug)]
struct Thread {
    pc: u16,
    wait: Wait,
}

impl Thread {
    fn new(entry: Option<u16>) -> Self {
        match entry {
            Some(pc) => Thread {
                pc,
                wait: Wait::Ready,
            },
            None => Thread {
                pc: 0,
                wait: Wait::Done,
            },
        }
    }
}

pub struct Npc {
    pub def: &'static NpcDef,
    pub actor: Actor,
    start: Thread,
    /// Runs instead of `start` while talking.
    talk: Option<Thread>,
}

impl Npc {
    pub fn new(def: &'static NpcDef, map: &Map) -> Self {
        Self {
            def,
            actor: Actor::new(def.sprite, map, def.feet, def.level, def.dir),
            start: Thread::new(def.start),
            talk: None,
        }
    }

    /// Starts the talk section, if there is one and it isn't running.
    pub fn talk(&mut self) {
        if self.talk.is_none() && self.def.talk.is_some() {
            self.talk = Some(Thread::new(self.def.talk));
        }
    }

    pub fn stop_talking(&mut self) {
        self.talk = None;
    }

    /// Runs the script for one tick. `me` is the index of this NPC.
    pub fn update(&mut self, me: usize, world: &mut World) {
        if let Some(flag) = self.def.chest {
            self.actor.sprite = Sprite::Chest {
                open: world.flags[usize::from(flag)],
            };
        }
        match self.talk {
            Some(mut thread) => {
                self.run(&mut thread, me, world);
                self.talk = (thread.wait != Wait::Done).then_some(thread);
            }
            None => {
                let mut thread = self.start;
                self.run(&mut thread, me, world);
                self.start = thread;
            }
        }
    }

    /// Runs `thread` until it has to wait.
    fn run(&mut self, thread: &mut Thread, me: usize, world: &mut World) {
        let mut moved = 0;
        for _ in 0..MAX_OPS_PER_TICK {
            match thread.wait {
                Wait::Done => break,
                Wait::Ticks(n) if n > 0 => {
                    thread.wait = Wait::Ticks(n - 1);
                    break;
                }
                Wait::Walk(dir, left) if left > 0 => {
                    moved = self.walk(dir, SPEED.min(left), me, world);
                    thread.wait = Wait::Walk(dir, left - moved);
                    break;
                }
                Wait::Say
                    if world
                        .dialogue
                        .as_ref()
                        .is_some_and(|d| d.speaker == Some(me)) =>
                {
                    break;
                }
                _ => {}
            }
            thread.wait = Wait::Ready;
            let op = self.def.ops[usize::from(thread.pc)];
            thread.pc += 1;
            match op {
                Op::Say(text) => {
                    if world.dialogue.is_some() {
                        // Someone else is talking: try again next tick.
                        thread.pc -= 1;
                        break;
                    }
                    *world.dialogue = Some(Dialogue::new(text, Some(me)));
                    thread.wait = Wait::Say;
                }
                Op::Walk(dir, tiles) => {
                    self.actor.dir = dir;
                    thread.wait = Wait::Walk(dir, i32::from(tiles) * TILE * SUBPX);
                }
                Op::Face(dir) => self.actor.dir = dir,
                Op::FacePlayer => {
                    self.actor.dir = Dir::towards(self.actor.feet(), world.player.feet())
                }
                Op::Wait(ticks) => thread.wait = Wait::Ticks(ticks),
                Op::Set(flag) => world.flags[usize::from(flag)] = true,
                Op::Clear(flag) => world.flags[usize::from(flag)] = false,
                Op::Give(item, count) => {
                    let n = &mut world.inventory[usize::from(item)];
                    *n = n.saturating_add(count).min(MAX_COUNT);
                }
                Op::Take(item, count) => {
                    let n = &mut world.inventory[usize::from(item)];
                    *n = n.saturating_sub(count);
                }
                Op::JumpIfHas {
                    item,
                    count,
                    value,
                    target,
                } => {
                    if (world.inventory[usize::from(item)] >= count) == value {
                        thread.pc = target;
                    }
                }
                Op::JumpIf {
                    flag,
                    value,
                    target,
                } => {
                    if world.flags[usize::from(flag)] == value {
                        thread.pc = target;
                    }
                }
                Op::Jump(target) => thread.pc = target,
                Op::End => thread.wait = Wait::Done,
            }
        }
        self.actor.walk = if moved > 0 { self.actor.walk + 1 } else { 0 };
    }

    /// Walks around the map's walls and the other actors on our level.
    fn walk(&mut self, dir: Dir, amount: i32, me: usize, world: &World) -> i32 {
        let (map, level) = (world.map, self.actor.level);
        let blocked =
            |area: &Rectangle| {
                map.is_blocked(area, level)
                    || world.actors.iter().enumerate().any(|(i, (hitbox, l))| {
                        i != me + 1 && *l == level && overlaps(hitbox, area)
                    })
            };
        self.actor.move_by(map, dir.delta() * amount, blocked)
    }
}
