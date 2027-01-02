//! The interpreter for NPCs' scripts, compiled by the `script` crate at
//! build time: what a script waits for, and its ops, one after another.

use super::*;
use crate::{
    assets::{SCALE, WAYPOINTS},
    leaves::Shed,
    listing::{Listed, Listing},
    way,
};

/// Walking speed in sub-pixels per tick, a stroll; and running speed, as
/// fast as the party runs.
pub(super) const SPEED: i32 = 8;
pub(super) const RUN_SPEED: i32 = 3 * SUBPX / 2;
/// How fast a monster runs from the party: a little slower than they run.
const SCARED: i32 = 5 * SUBPX / 4;
/// How long someone walking to a point stands, somebody in the way, before
/// looking for another way, in ticks.
const STANDS: u8 = 20;
/// Ops run per tick at most, so a loop without waiting can't hang the game.
pub(super) const MAX_OPS_PER_TICK: usize = 64;

/// The ways to wander.
pub(super) const WANDER: [Dir; 4] = [Dir::Up, Dir::Right, Dir::Down, Dir::Left];

/// Whether someone in the party knows `spell` or the bag holds a scroll
/// of it.
pub(super) fn castable(world: &World, spell: usize) -> bool {
    can_cast(world.party, world.inventory, spell)
}

/// `dir` turned a quarter, as a dancer turns.
pub(super) fn turned(dir: Dir) -> Dir {
    match dir {
        Dir::Down => Dir::Left,
        Dir::Left => Dir::Up,
        Dir::Up => Dir::Right,
        Dir::Right => Dir::Down,
    }
}

/// Ticks between a dancer's turns, and a chatter's bubbles.
pub(super) const DANCE_TURN: u16 = 16;
pub(super) const CHAT_BUBBLE: u16 = 60;

#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) enum Wait {
    Ready,
    Ticks(u16),
    /// Direction, sub-pixels left to walk and how many a tick.
    Walk(Dir, i32, i32),
    /// The same, wandering: given up when something's in the way, so
    /// nobody waits on anybody for good.
    Stroll(Dir, i32),
    /// Busy, see [`Idle`], for so many more ticks, or till woken.
    Idle(u16),
    /// Walking to a point: its number, see [`place`]; where next on the way
    /// there, in sub-pixels, once that's found; ticks to stand, somebody in
    /// the way; and how fast.
    To(u16, Option<Point>, u8, i32),
    /// Until our text box is closed.
    Say,
    /// Until our question is answered; the `Ask` op's index.
    Ask(u16),
    /// Until an amount's picked.
    Money(u16),
    /// Until a code's entered; the `Code` op's index.
    Code(u16),
    /// Showing buttons to repeat, this one, for so many ticks more.
    Signals(Signals, u8, u16),
    /// Until they're repeated, or not.
    Repeat(Signals),
    /// Until the shop closes.
    Shop,
    /// Until the Cards close, given away.
    Giving,
    /// Until the save screen closes.
    Save,
    List,
    /// For who walks along to be chosen.
    Choose,
    /// Until the leader is up again.
    Sleep,
    /// Until the leader is where a script leads them.
    Lead,
    /// Until a spark has run its course.
    Spark,
    /// Until the song's been played after its notes, or not.
    Teach,
    /// Until the screen has faded.
    Fade,
    /// Until the player picks an item, or doesn't; where to go then.
    Pick(Option<u16>),
    /// Until the one with this name has done what they were to.
    With(&'static str),
    /// Until the battle is over.
    Fight,
    Done,
}

/// Buttons to repeat, see [`Op::Simon`]: so many of the first `keys`, all
/// from one random number.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Signals {
    pub(super) seed: u32,
    pub count: u8,
    pub(super) keys: u8,
    pub(super) text: &'static str,
}

impl Signals {
    /// The `n`th, as [`crate::flute::note`] has them.
    pub fn key(self, n: u8) -> u8 {
        let mixed =
            (self.seed ^ u32::from(n + 1).wrapping_mul(0x9E37_79B9)).wrapping_mul(0x85EB_CA6B);
        ((mixed >> 16) % u32::from(self.keys)) as u8
    }
}

/// Ticks each button to repeat takes to show.
pub const SIGNAL_TICKS: u16 = 38;

/// The button a bubble shows, by [`crate::flute::note`], if it's none of
/// `EMOTES`: those come after them.
pub fn shown_key(emote: u8) -> Option<usize> {
    usize::from(emote).checked_sub(EMOTES.len())
}

#[derive(Clone, Copy)]
pub(super) struct Thread {
    /// Whose script it runs: its own, or someone else's, see [`Op::With`].
    pub(super) def: &'static NpcDef,
    pub(super) pc: u16,
    pub(super) wait: Wait,
    /// See [`Op::Open`] and [`Op::Lock`].
    pub(super) open: bool,
    pub(super) locked: bool,
    /// Whether the player may skip it, locked.
    pub(super) skippable: bool,
}

impl Thread {
    pub(super) fn new(def: &'static NpcDef, entry: Option<u16>) -> Self {
        Thread {
            def,
            pc: entry.unwrap_or_default(),
            wait: match entry {
                Some(_) => Wait::Ready,
                None => Wait::Done,
            },
            open: false,
            locked: false,
            skippable: false,
        }
    }
}

/// The place `n` names in `(warp …)`, `(lead …)`, `(walk-to …)` and `(run-to …)`; past the
/// game's, the tests'.
fn place(n: u16) -> &'static Warp {
    let n = usize::from(n);
    #[cfg(test)]
    if let Some(n) = n.checked_sub(SCRIPT_WARPS.len()) {
        return &crate::fixtures::TEST_WARPS[n];
    }
    &SCRIPT_WARPS[n]
}

/// Whether what a script waits for is over, see [`Npc::waits`].
pub(super) enum Waits {
    /// It is: on with the next op.
    Over,
    /// Not yet: the next tick.
    Still,
    /// Something else is waited for, now.
    Next,
}

impl Npc {
    /// Who of the party what the script does is about: whoever cast what it
    /// answers, else the leader.
    fn doer(&self, world: &World) -> usize {
        match self.acting {
            Some(CAST_EVENT) => world.caster,
            _ => 0,
        }
    }

    /// A tick of being busy, `left` ticks to go: a dancer turns now and
    /// then, a chatter's bubbles come and go.
    pub(super) fn idling(&mut self, left: u16, me: usize, world: &mut World) {
        match self.idle {
            Some(Idle::Dance) if left.is_multiple_of(DANCE_TURN) => {
                self.actor.dir = turned(self.actor.dir);
            }
            Some(Idle::Chat) if left.is_multiple_of(CHAT_BUBBLE) => {
                let said = CHATTER[usize::from(left / CHAT_BUBBLE) % CHATTER.len()];
                let _ = world.emotes.push((Bubbler::Npc(me), said as u8));
            }
            _ => {}
        }
    }

    /// A tick of running from the leader: the way that leads farthest off, or
    /// the next best with something in it. On the way it's on rather than
    /// another about as good, so it doesn't turn about at each step.
    pub fn run_off(&mut self, me: usize, world: &World) {
        self.scared -= 1;
        self.idle = None;
        let from = self.actor.feet() - world.player.feet();
        let mut ways = WANDER;
        ways.sort_unstable_by_key(|way| {
            let way_off = from.x * way.delta().x + from.y * way.delta().y;
            -(way_off + if *way == self.actor.dir { TILE } else { 0 })
        });
        // Not back to them, though.
        ways[..3]
            .iter()
            .any(|&way| self.walk(way, SCARED, me, world) > 0);
    }

    /// What `thread` waits for, a tick more of it: whether that's over.
    /// Walking, how far it `moved`.
    pub(super) fn waits(
        &mut self,
        thread: &mut Thread,
        me: usize,
        world: &mut World,
        moved: &mut i32,
    ) -> Waits {
        match thread.wait {
            Wait::Done => return Waits::Still,
            Wait::Ticks(n) if n > 0 => {
                thread.wait = Wait::Ticks(n - 1);
                return Waits::Still;
            }
            Wait::Idle(n) if n > 0 && self.idle.is_some() => {
                thread.wait = Wait::Idle(n - 1);
                self.idling(n, me, world);
                return Waits::Still;
            }
            Wait::Idle(_) => self.idle = None,
            Wait::Walk(dir, left, speed) if left > 0 => {
                *moved = self.walk(dir, speed.min(left), me, world);
                thread.wait = Wait::Walk(dir, left - *moved, speed);
                // Whoever's in the way goes on some time; a wall doesn't.
                if *moved == 0 && self.at_wall(dir, world.map) {
                    thread.wait = Wait::Ready;
                    let told = core::mem::replace(&mut self.stuck, true);
                    if !told && self.talk.is_some() {
                        let _ = world.traps.push("walk: into a wall");
                    }
                }
                return Waits::Still;
            }
            Wait::To(n, next, 0, speed) => {
                if let Some(wait) = self.step_to(n, next, speed, me, world, moved) {
                    thread.wait = wait;
                    return Waits::Still;
                }
            }
            Wait::To(n, next, rest, speed) => {
                thread.wait = Wait::To(n, next, rest - 1, speed);
                return Waits::Still;
            }
            Wait::Stroll(dir, left) if left > 0 => {
                *moved = self.walk(dir, SPEED.min(left), me, world);
                thread.wait = match *moved {
                    0 => Wait::Ready,
                    _ => Wait::Stroll(dir, left - *moved),
                };
                return Waits::Still;
            }
            Wait::Say
                if world
                    .dialogue
                    .as_ref()
                    .is_some_and(|d| d.speaker == Some(me)) =>
            {
                return Waits::Still;
            }
            Wait::With(npc) if world.helping.contains(&npc) => return Waits::Still,
            Wait::Shop if world.shop.is_some() => return Waits::Still,
            Wait::Giving if *world.giving => return Waits::Still,
            Wait::Save if *world.saving => return Waits::Still,
            Wait::List if world.listing.is_some() => return Waits::Still,
            Wait::Choose if world.choosing.is_some() => return Waits::Still,
            Wait::Sleep if world.sleep.is_some() => return Waits::Still,
            Wait::Lead if world.lead.is_some() => return Waits::Still,
            Wait::Spark if world.spark.is_some() => return Waits::Still,
            Wait::Teach if world.teach.is_some() => return Waits::Still,
            Wait::Fade if world.light.0 != world.light.1 => return Waits::Still,
            Wait::Pick(otherwise) => match *world.pick {
                Pick::Asking { .. }
                | Pick::Casting { .. }
                | Pick::Forging(_)
                | Pick::Cooking
                | Pick::Teaching
                | Pick::Stealing(..) => {
                    return Waits::Still;
                }
                Pick::Stolen(success) => {
                    *world.pick = Pick::None;
                    self.won = success;
                    if let (Some(false), Some(caught)) = (success, otherwise) {
                        thread.pc = caught;
                    }
                }
                Pick::Smithing(made, card) => {
                    *world.pick = Pick::None;
                    (self.picked, self.burnt) = (Some(made), Some(card));
                }
                Pick::Picked(picked) => {
                    *world.pick = Pick::None;
                    self.picked = picked;
                    match (picked, otherwise) {
                        (Some(_), _) => {}
                        (None, Some(target)) => thread.pc = target,
                        (None, None) => {
                            thread.wait = Wait::Done;
                            return Waits::Still;
                        }
                    }
                }
                Pick::None => {}
            },
            Wait::Fight => match *world.fight {
                Fight::Asking { .. } | Fight::Cards { .. } | Fight::Dice { .. } => {
                    return Waits::Still;
                }
                Fight::Fought(won) => {
                    *world.fight = Fight::None;
                    self.won = won;
                }
                Fight::None => {}
            },
            Wait::Money(at) => match world.dialogue.as_ref() {
                Some(d) if d.speaker == Some(me) => {
                    let Some(offered) = d.offered() else {
                        return Waits::Still;
                    };
                    (*world.offered, *world.dialogue) = (offered, None);
                    if let Op::AskAmount {
                        otherwise: Some(target),
                        ..
                    } = thread.def.ops[usize::from(at)]
                        && offered == 0
                    {
                        thread.pc = target;
                    }
                }
                // None offered: nothing's run.
                _ => {
                    thread.wait = Wait::Done;
                    return Waits::Still;
                }
            },
            Wait::Code(at) => match world.dialogue.as_ref() {
                Some(d) if d.speaker == Some(me) => {
                    let Some(entered) = d.entered() else {
                        return Waits::Still;
                    };
                    let mut keys =
                        (thread.def.ops[usize::from(at) + 1..].iter()).map_while(|op| match op {
                            Op::Key(code, target) => Some((*code, *target)),
                            _ => None,
                        });
                    let past = at + 1 + keys.clone().count() as u16;
                    let opened = keys.find(|&(code, _)| code == entered);
                    thread.pc = opened.map_or(past, |(_, target)| target);
                    *world.dialogue = None;
                }
                // Closed: nothing's run.
                _ => {
                    thread.wait = Wait::Done;
                    return Waits::Still;
                }
            },
            Wait::Signals(signals, n, left) if left > 0 => {
                if left == SIGNAL_TICKS {
                    let key = signals.key(n);
                    let _ = (world.emotes).push((Bubbler::Npc(me), EMOTES.len() as u8 + key));
                    let _ = world.sounds.push(NOTE_SFX[usize::from(key)]);
                }
                thread.wait = Wait::Signals(signals, n, left - 1);
                return Waits::Still;
            }
            Wait::Signals(signals, n, _) if n + 1 < signals.count => {
                thread.wait = Wait::Signals(signals, n + 1, SIGNAL_TICKS);
                return Waits::Next;
            }
            Wait::Signals(signals, ..) => {
                if world.dialogue.is_some() {
                    return Waits::Still;
                }
                let d = Dialogue::code(signals.text, Some(me), signals.count.into());
                *world.dialogue = Some(d);
                thread.wait = Wait::Repeat(signals);
                return Waits::Still;
            }
            // A wrong one ends it.
            Wait::Repeat(signals) => match world.dialogue.as_ref() {
                Some(d) if d.speaker == Some(me) => {
                    let typed = d.typed();
                    let right = typed.iter().zip(0..).all(|(&k, n)| k == signals.key(n));
                    if right && d.entered().is_none() {
                        return Waits::Still;
                    }
                    self.won = Some(right);
                    *world.dialogue = None;
                }
                // Closed: nothing more's run.
                _ => {
                    thread.wait = Wait::Done;
                    return Waits::Still;
                }
            },
            Wait::Ask(at) => match world.dialogue.as_ref() {
                Some(d) if d.speaker == Some(me) => {
                    let Some(answer) = d.answer() else {
                        return Waits::Still;
                    };
                    *world.dialogue = None;
                    let ops = &thread.def.ops[usize::from(at)..];
                    // Past the choices: none of them.
                    if let Some(&Op::Choice(_, target)) = ops.get(1 + answer) {
                        thread.pc = target;
                    } else if let Op::Ask(_, Some(target)) = ops[0] {
                        thread.pc = target;
                    }
                }
                // Walked away without answering.
                _ => {
                    thread.wait = Wait::Done;
                    return Waits::Still;
                }
            },
            _ => {}
        }
        Waits::Over
    }

    /// Runs `thread` until it has to wait.
    pub(super) fn run(&mut self, thread: &mut Thread, me: usize, world: &mut World) {
        let mut moved = 0;
        for _ in 0..MAX_OPS_PER_TICK {
            match self.waits(thread, me, world, &mut moved) {
                Waits::Over => {}
                Waits::Still => break,
                Waits::Next => continue,
            }
            #[cfg(debug_assertions)]
            if world.trace.stops(
                (me, self.def.name),
                thread.pc,
                self.talk.is_none(),
                thread.def.lines,
            ) {
                thread.wait = Wait::Ready;
                break;
            }
            thread.wait = Wait::Ready;
            world.picked = self.picked;
            let op = thread.def.ops[usize::from(thread.pc)];
            thread.pc += 1;
            match op {
                Op::Say(_) | Op::Think(_) | Op::Page(_) | Op::Describe(_) => {
                    if world.dialogue.is_some() {
                        // Someone else is talking: try again next tick.
                        thread.pc -= 1;
                        break;
                    }
                    let text = match op {
                        Op::Say(text) | Op::Think(text) | Op::Page(text) => text,
                        Op::Describe(name) if let Some(item) = world.item_held(name) => {
                            ITEMS[item].description
                        }
                        _ => {
                            let _ = world.traps.push("describe: nothing held");
                            continue;
                        }
                    };
                    let said = Dialogue::new(text, Some(me));
                    *world.dialogue = Some(match op {
                        Op::Think(_) => said.thought(),
                        Op::Page(_) => said.page(),
                        _ => said,
                    });
                    thread.wait = Wait::Say;
                }
                Op::Walk(dir, tiles) | Op::Run(dir, tiles) => {
                    self.actor.dir = dir;
                    let speed = if let Op::Run(..) = op {
                        RUN_SPEED
                    } else {
                        SPEED
                    };
                    thread.wait = Wait::Walk(dir, i32::from(tiles) * TILE * SUBPX, speed);
                }
                Op::Sidle {
                    dir,
                    look,
                    tiles,
                    run,
                } => {
                    self.actor.dir = look;
                    let speed = if run { RUN_SPEED } else { SPEED };
                    thread.wait = Wait::Walk(dir, i32::from(tiles) * TILE * SUBPX, speed);
                }
                Op::WalkTo(n) => thread.wait = Wait::To(n, None, 0, SPEED),
                Op::RunTo(n) => thread.wait = Wait::To(n, None, 0, RUN_SPEED),
                Op::Hop(who) => {
                    let who = who.map_or(Bubbler::Npc(me), Bubbler::Member);
                    let _ = world.hops.push(who);
                    thread.wait = Wait::Ticks(crate::HOP_TICKS.into());
                }
                Op::Shake(ticks) => *world.shake = ticks,
                // In the dark, or just out of it, nobody sees it change.
                Op::Tint(colour) => world.weather.set_tint(colour, world.light.0 < 2),
                Op::JumpIfQuiet { value, target } => {
                    if world.quiet == value {
                        thread.pc = target;
                    }
                }
                Op::Face(dir) => self.actor.dir = dir,
                Op::FacePlayer => {
                    self.actor.dir = Dir::towards(self.actor.feet(), world.player.feet())
                }
                Op::Wait(ticks) => thread.wait = Wait::Ticks(ticks),
                Op::Set(flag) => world.flags[usize::from(flag)] = true,
                Op::Clear(flag) => world.flags[usize::from(flag)] = false,
                Op::Hold(name, number) => {
                    let number = world.num(number);
                    world.held[usize::from(name)] = number;
                }
                // None's 0.
                Op::HoldItem(name, thing) => {
                    let item = world.thing(thing).map_or(0, |item| item as u32 + 1);
                    world.held[usize::from(name)] = item;
                }
                Op::GiveThing(thing, count) => match world.thing(thing) {
                    Some(item) => {
                        let count = world.how_many(count);
                        world.give(item, count);
                    }
                    None => {
                        let _ = world.traps.push("give: nothing held");
                    }
                },
                Op::Give(item, count) => {
                    let count = world.how_many(count);
                    world.give(item.into(), count);
                }
                Op::GiveCard(card, count) if world.inventory[CARD_CASE] > 0 => {
                    for _ in 0..world.how_many(count) {
                        let new = crate::cards::Card::new(usize::from(card), world.rng);
                        world.cards.add(new);
                    }
                }
                Op::GiveCard(..) => {}
                Op::Take(item, count) => {
                    let count = world.how_many(count);
                    let n = &mut world.inventory[usize::from(item)];
                    *n = n.saturating_sub(count);
                }
                Op::TakeThing(thing, count) => {
                    let count = world.how_many(count);
                    if let Some(item) = world.thing(thing) {
                        let n = &mut world.inventory[item];
                        *n = n.saturating_sub(count);
                    }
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
                Op::JumpIfMember {
                    member,
                    value,
                    target,
                } => {
                    if world.along().any(|s| s.character == member) == value {
                        thread.pc = target;
                    }
                }
                Op::JumpIfWorn {
                    item,
                    value,
                    target,
                } => {
                    let worn = |s: &crate::items::Stats| s.gear.contains(&Some(item));
                    if world.along().any(|s| worn(s)) == value {
                        thread.pc = target;
                    }
                }
                Op::JumpIfPicked {
                    item,
                    value,
                    target,
                } => {
                    if (self.picked == Some(item)) == value {
                        thread.pc = target;
                    }
                }
                Op::JumpIfCards { value, target } => {
                    let cards = world.cards.total();
                    let enough = world.inventory[CARD_CASE] > 0 && cards >= crate::cards::HAND;
                    if enough == value {
                        thread.pc = target;
                    }
                }
                Op::JumpIfAllCards {
                    card,
                    value,
                    target,
                } => {
                    let counts = world.cards.counts();
                    let has = match card {
                        Some(c) => counts[usize::from(c)] > 0,
                        None => counts.iter().all(|&n| n > 0),
                    };
                    if has == value {
                        thread.pc = target;
                    }
                }
                Op::JumpIfCaught {
                    item,
                    value,
                    target,
                } => {
                    let caught = world.log.catches.iter().any(|c| c.item == item);
                    if caught == value {
                        thread.pc = target;
                    }
                }
                Op::JumpIfFreed { value, target } => {
                    let room = ITEMS[SCALE].most > world.inventory[SCALE];
                    if (room && world.cards.freed > 0) == value {
                        thread.pc = target;
                    }
                }
                Op::EndBattle => {}
                // They start once everyone's had their tick.
                Op::With { npc, end } => {
                    let asked = (npc, thread.def, thread.pc);
                    thread.pc = end;
                    if npc == self.def.name || world.with.push(asked).is_err() {
                        let _ = world.traps.push("with: themselves, or too many at once");
                        continue;
                    }
                    thread.wait = Wait::With(npc);
                    break;
                }
                Op::Trigger(event) => {
                    if world.events.push(event).is_err() {
                        let _ = world.traps.push("trigger: too many events at once");
                    }
                }
                Op::Stance(pose) => {
                    let posed = |sheet, directional| Sprite::Posed(sheet, directional);
                    self.actor.sprite = match (pose, self.def.poses) {
                        (Some(Pose::Attack), Some(p)) => posed(p.attack, true),
                        (Some(Pose::Down), Some(p)) => posed(p.down, false),
                        (Some(Pose::Cheer), Some(p)) => posed(p.cheer, false),
                        _ => self.def.sprite,
                    };
                }
                Op::Camera(npc) => *world.camera = npc,
                Op::Ride(npc, steered) => *world.ride = npc.map(|npc| (npc, steered)),
                Op::Music(track) => *world.music = Some(track.map(|n| n as u8)),
                Op::Spread => {
                    let _ = world.stage.push(Stage::Spread);
                }
                Op::TurnTo(member) => {
                    let _ = world.stage.push(Stage::TurnTo(member));
                }
                Op::JumpIfWon { value, target } => {
                    if (self.won == Some(true)) == value {
                        thread.pc = target;
                    }
                }
                Op::JumpIfLost { value, target } => {
                    if (self.won == Some(false)) == value {
                        thread.pc = target;
                    }
                }
                Op::JumpIfOver {
                    event,
                    value,
                    target,
                } => {
                    if world.acting.contains(&event) != value {
                        thread.pc = target;
                    }
                }
                Op::JumpIfCalm { value, target } => {
                    if world.calm == value {
                        thread.pc = target;
                    }
                }
                Op::JumpIfOn { value, target } => {
                    let on = self.actor.hitbox().contains(world.player.feet())
                        && world.player.level == self.actor.level;
                    if on == value {
                        thread.pc = target;
                    }
                }
                Op::JumpIfCursed { value, target } => {
                    let cursed = world
                        .along()
                        .any(|s| SLOTS.iter().any(|&slot| s.clings(slot).is_some()));
                    if cursed == value {
                        thread.pc = target;
                    }
                }
                Op::Snatch(item) => {
                    let all = world.party.iter_mut().chain(&mut *world.waiting);
                    crate::items::lose(item.into(), all, world.inventory);
                }
                Op::LearnLimit(who) => {
                    let learner = world.along().find(|s| s.character == who);
                    if let Some(stats) = learner {
                        let new = stats.limit.is_none();
                        stats.limit = Some(crate::items::LIMIT_FULL);
                        if new {
                            *world.learner = Some(*stats);
                        }
                    }
                }
                Op::LiftCurse => {
                    for stats in world.party.iter_mut().chain(&mut *world.waiting) {
                        stats.lift_curse(world.inventory);
                    }
                }
                Op::JumpIfChance {
                    percent,
                    value,
                    target,
                } => {
                    if (roll(world.rng) % 100 < u32::from(percent)) == value {
                        thread.pc = target;
                    }
                }
                // Monsters', never in an NPC's script.
                Op::JumpIfAlone { .. }
                | Op::JumpIfHpBelow { .. }
                | Op::SetSelf(_)
                | Op::ClearSelf(_)
                | Op::JumpIfSelf { .. }
                | Op::JumpIfPoint { .. }
                | Op::Dispel
                | Op::Boost { .. }
                | Op::Offer { .. }
                | Op::Pass
                | Op::Aim(_)
                | Op::Become { .. }
                | Op::Summon(_)
                | Op::Hurt { .. }
                | Op::Split { .. }
                | Op::UseOwn(_)
                | Op::Attack(_)
                | Op::Skill(_)
                | Op::Defend
                | Op::Flee
                | Op::Retreat
                | Op::Drop { .. }
                | Op::DropCard { .. } => {}
                Op::OneOf(n) => thread.pc += (roll(world.rng) % u32::from(n.max(1))) as u16,
                Op::Wander(tiles) => {
                    let reach = i32::from(tiles) * TILE;
                    let first = roll(world.rng) as usize;
                    let level = self.actor.level;
                    // Someone else there, the player first.
                    let taken = |to: &Rectangle| {
                        (world.actors.iter().enumerate()).any(|(i, (hitbox, l))| {
                            i != me + 1 && *l == level && overlaps(hitbox, to)
                        })
                    };
                    let free = (0..4).map(|k| WANDER[(first + k) % 4]).find(|dir| {
                        let step = dir.delta() * TILE;
                        let away = self.actor.feet() + step - self.home;
                        let to = self.actor.hitbox().translate(step);
                        away.x.abs() <= reach
                            && away.y.abs() <= reach
                            && !world.map.is_blocked(&to, level)
                            && !taken(&to)
                    });
                    if let Some(dir) = free {
                        self.actor.dir = dir;
                        thread.wait = Wait::Stroll(dir, TILE * SUBPX);
                    }
                }
                Op::Idle(idle, ticks) => {
                    self.idle = Some(idle);
                    self.actor.walk = 0;
                    match idle {
                        Idle::Eat => self.actor.dir = Dir::Down,
                        Idle::Chat => {
                            let feet = self.actor.feet();
                            let others = (world.actors.iter().enumerate().skip(1))
                                .filter(|&(i, &(_, level))| {
                                    i != me + 1 && level == self.actor.level
                                })
                                .map(|(_, (hitbox, _))| hitbox.center() + Point::new(0, 6) - feet);
                            let near = others
                                .filter(|d| d.x.abs() <= 3 * TILE && d.y.abs() <= 3 * TILE)
                                .min_by_key(|d| d.x * d.x + d.y * d.y);
                            if let Some(d) = near {
                                self.actor.dir = Dir::towards(Point::zero(), d);
                            }
                        }
                        _ => {}
                    }
                    thread.wait = Wait::Idle(ticks);
                }
                Op::Jump(target) => thread.pc = target,
                Op::End => thread.wait = Wait::Done,
                Op::Ask(text, otherwise) => {
                    if world.dialogue.is_some() {
                        thread.pc -= 1;
                        break;
                    }
                    let at = thread.pc - 1;
                    let choices = thread.def.ops[usize::from(thread.pc)..]
                        .iter()
                        .map_while(|op| match op {
                            Op::Choice(text, _) => Some(*text),
                            _ => None,
                        })
                        .take(MAX_CHOICES)
                        .collect();
                    let ask = Dialogue::ask(text, Some(me), choices);
                    *world.dialogue = Some(match otherwise {
                        Some(_) => ask.or_none(),
                        None => ask,
                    });
                    thread.wait = Wait::Ask(at);
                }
                Op::Code(text, length) => {
                    if world.dialogue.is_some() {
                        thread.pc -= 1;
                        break;
                    }
                    *world.dialogue = Some(Dialogue::code(text, Some(me), length.into()));
                    thread.wait = Wait::Code(thread.pc - 1);
                }
                Op::AskAmount {
                    text,
                    amounts,
                    otherwise,
                } => {
                    if world.dialogue.is_some() {
                        thread.pc -= 1;
                        break;
                    }
                    let least = world.num(amounts.least).max(1);
                    let usual = world.num(amounts.usual);
                    let have = match amounts.item {
                        Some(item) => world.inventory[usize::from(item)].into(),
                        None => *world.gold,
                    };
                    let most = world.num(amounts.most).min(have);
                    let step = amounts.step.map_or(least, |n| world.num(n)).max(1);
                    if most < least {
                        let _ = world.traps.push("ask-money, ask-item: there isn't as much");
                        thread.wait = Wait::Done;
                        break;
                    }
                    let asked = (least, usual, most, step);
                    let mut offer = Dialogue::offer(text, Some(me), asked, amounts.back);
                    if let Some(item) = amounts.item {
                        offer = offer.of(item.into(), have);
                    }
                    *world.dialogue = Some(match otherwise {
                        Some(_) => offer.or_none(),
                        None => offer,
                    });
                    thread.wait = Wait::Money(thread.pc - 1);
                }
                Op::Simon { text, count, keys } => {
                    let signals = Signals {
                        seed: *world.rng,
                        count,
                        keys,
                        text,
                    };
                    thread.wait = Wait::Signals(signals, 0, SIGNAL_TICKS);
                }
                // Only reached through `Ask` and `Code`.
                Op::Choice(..) | Op::Key(..) => {}
                Op::Trap(text) => {
                    let _ = world.traps.push(text);
                }
                Op::Log(text) => {
                    let mut line = crate::Log::new();
                    let _ = line.push_str(text);
                    let _ = world.logs.push(line);
                }
                Op::Join(member) if world.along().any(|s| s.character == member) => {}
                Op::Join(member) => {
                    // With no room, once nothing else is up.
                    let busy = world.dialogue.is_some() || world.choosing.is_some();
                    if world.party.is_full() && busy {
                        thread.pc -= 1;
                        break;
                    }
                    let back = world.bench.iter().position(|s| s.character == member);
                    let stats = match back {
                        Some(i) => world.bench.remove(i),
                        None => Stats::new(member),
                    };
                    match world.party.push(stats) {
                        // They step out of the NPC that has them join.
                        Ok(()) if self.present() => *world.joined_at = Some(self.actor.pos),
                        Ok(()) => {}
                        Err(stats) => {
                            let _ = world.waiting.push(stats);
                            // Till now this NPC, if it looks like them.
                            let sprite = crate::assets::CHARACTERS[usize::from(member)].sprite;
                            let them = matches!(self.actor.sprite, Sprite::Character(s) if core::ptr::eq(s, sprite));
                            let many = world.party.len();
                            *world.choosing =
                                Some(Choosing::new(many, Some(member), them.then_some(me)));
                            let _ = world.sounds.push(Sfx::Open);
                            thread.wait = Wait::Choose;
                        }
                    }
                }
                Op::ChooseParty => {
                    if world.dialogue.is_some() || world.choosing.is_some() {
                        thread.pc -= 1;
                        break;
                    }
                    // Nobody to choose from: that's who walks.
                    if !world.waiting.is_empty() {
                        *world.choosing = Some(Choosing::new(world.party.len(), None, None));
                        let _ = world.sounds.push(Sfx::Open);
                        thread.wait = Wait::Choose;
                    }
                }
                // Anyone but the last one; the next one leads if the leader
                // goes, and who's waiting steps in. Their gear goes in the bag,
                // they go on the bench.
                Op::Leave(member) => {
                    let them = |s: &Stats| s.character == member;
                    let walks = world.party.iter().position(them);
                    let waits = world.waiting.iter().position(them);
                    let gone = match (walks, waits) {
                        (Some(i), _) if world.party.len() + world.waiting.len() > 1 => {
                            let gone = world.party.remove(i);
                            if !world.waiting.is_empty() {
                                let _ = world.party.push(world.waiting.remove(0));
                            }
                            Some(gone)
                        }
                        (None, Some(i)) => Some(world.waiting.remove(i)),
                        _ => None,
                    };
                    if let Some(mut stats) = gone {
                        for slot in SLOTS {
                            stats.unequip(world.inventory, slot);
                        }
                        let _ = world.bench.push(stats);
                    }
                }
                Op::Hide => (self.hidden, self.gone) = (true, true),
                Op::Vanish => {
                    (self.hidden, self.gone) = (true, true);
                    let at = self.actor.feet() - Point::new(0, 8);
                    let _ = world.puffs.push((at, 0));
                }
                // Beaten in a scene's fight, it's back on its feet.
                Op::Show => {
                    (self.hidden, self.gone, self.beaten) = (false, false, false);
                }
                Op::Notes => {
                    let _ = world.notes.push(self.actor.px() + Point::new(8, 0));
                }
                Op::Emote(emote, who) => {
                    let who = who.map_or(Bubbler::Npc(me), Bubbler::Member);
                    let _ = world.emotes.push((who, emote));
                }
                Op::Bubble { number, leader } => {
                    let who = match world.party.first() {
                        Some(first) if leader => Bubbler::Member(first.character),
                        _ => Bubbler::Npc(me),
                    };
                    *world.bubble = number.map(|n| (who, world.num(n)));
                }
                Op::Heal => {
                    for stats in world.along() {
                        (stats.hp, stats.mp) = (stats.most_hp(), stats.most_mp());
                    }
                    *world.healed = true;
                }
                // Away from here: the script's over.
                Op::Warp(n) => {
                    *world.warp = Some(place(n));
                    thread.wait = Wait::Done;
                }
                Op::SetSpot { spot, place } => {
                    world.spots[usize::from(spot)] = Some(place);
                }
                Op::WarpSpot { spot, otherwise } => {
                    let to = world.spots[usize::from(spot)].unwrap_or(otherwise);
                    *world.warp = Some(place(to));
                    thread.wait = Wait::Done;
                }
                Op::WakeAt(n) => {
                    *world.wake = Some(place(n));
                    thread.wait = Wait::Done;
                }
                Op::Lead(n) => {
                    *world.lead = Some(place(n));
                    thread.wait = Wait::Lead;
                }
                Op::Spark(n) => {
                    *world.spark = Some(crate::field::Spark::new(
                        crate::assets::SCRIPT_LINES[usize::from(n)],
                    ));
                    thread.wait = Wait::Spark;
                }
                Op::GiveGold(gold) => {
                    let gold = world.num(gold);
                    *world.gold = world.gold.saturating_add(gold);
                    let _ = world.sounds.push(Sfx::Coin);
                }
                Op::TakeGold(gold) => {
                    let gold = world.num(gold);
                    if *world.gold < gold {
                        let _ = world.traps.push("take-money: not that much money");
                    }
                    *world.gold = world.gold.saturating_sub(gold);
                    let _ = world.sounds.push(Sfx::Coin);
                }
                Op::JumpIfCompare {
                    left,
                    cmp,
                    right,
                    value,
                    target,
                } => {
                    if cmp.holds(world.num(left), world.num(right)) == value {
                        thread.pc = target;
                    }
                }
                Op::Wake => {
                    *world.sleep = Some(Sleep {
                        pillow: self.pillow(),
                        from: world.player.pos,
                        dir: world.player.dir,
                        ticks: crate::days::WAKE,
                    });
                }
                Op::Fight {
                    npc,
                    monster,
                    deadly,
                    one,
                    practice,
                } => {
                    if world.dialogue.is_some() || *world.fight != Fight::None {
                        thread.pc -= 1;
                        break;
                    }
                    *world.fight = Fight::Asking {
                        npc,
                        monster,
                        deadly,
                        one,
                        practice,
                    };
                    thread.wait = Wait::Fight;
                }
                Op::Cards {
                    who,
                    deck,
                    skill,
                    rules,
                } => {
                    if world.dialogue.is_some() || *world.fight != Fight::None {
                        thread.pc -= 1;
                        break;
                    }
                    let cards = world.cards.total();
                    if world.inventory[CARD_CASE] == 0 || cards < crate::cards::HAND {
                        let _ = world.traps.push("cards: not enough cards to play");
                    }
                    *world.fight = Fight::Cards {
                        who,
                        deck,
                        skill,
                        rules,
                    };
                    thread.wait = Wait::Fight;
                }
                Op::Dice {
                    levels,
                    each,
                    lesson,
                } => {
                    if world.dialogue.is_some() || *world.fight != Fight::None {
                        thread.pc -= 1;
                        break;
                    }
                    *world.fight = Fight::Dice {
                        levels,
                        each,
                        lesson,
                        who: me,
                    };
                    thread.wait = Wait::Fight;
                }
                Op::Sound(n) => {
                    let _ = world.sounds.push(SFX_ALL[usize::from(n)]);
                }
                Op::Errand(n) => {
                    let n = n as u8;
                    if world.journal.note(n) {
                        *world.news = Some(n);
                    }
                }
                Op::Done(n) => world.journal.done(n as u8),
                Op::Teach { song, .. } => {
                    *world.teach = Some(song);
                    thread.wait = Wait::Teach;
                }
                Op::Use {
                    items,
                    title,
                    otherwise,
                    pairs,
                } => {
                    if world.dialogue.is_some() || *world.pick != Pick::None {
                        thread.pc -= 1;
                        break;
                    }
                    *world.pick = Pick::Asking {
                        items,
                        title,
                        pairs,
                    };
                    thread.wait = Wait::Pick(otherwise);
                }
                Op::Forge { wares, otherwise } => {
                    if world.dialogue.is_some() || *world.pick != Pick::None {
                        thread.pc -= 1;
                        break;
                    }
                    *world.pick = Pick::Forging(wares);
                    thread.wait = Wait::Pick(otherwise);
                }
                Op::Cookbook => {
                    if world.dialogue.is_some() || *world.pick != Pick::None {
                        thread.pc -= 1;
                        break;
                    }
                    *world.pick = Pick::Cooking;
                    thread.wait = Wait::Pick(Some(thread.pc));
                }
                Op::TeachMonsters => {
                    if world.dialogue.is_some() || *world.pick != Pick::None {
                        thread.pc -= 1;
                        break;
                    }
                    *world.pick = Pick::Teaching;
                    thread.wait = Wait::Pick(None);
                }
                Op::Steals { pockets, caught } => {
                    if world.dialogue.is_some() || *world.pick != Pick::None {
                        thread.pc -= 1;
                        break;
                    }
                    *world.pick = Pick::Stealing(pockets, self.doer(world));
                    thread.wait = Wait::Pick(Some(caught));
                }
                Op::Sway { home, by } => {
                    let (who, home) = (self.doer(world), usize::from(home));
                    skills::sway(world.party, who, home, by);
                    if home == skills::LEAF {
                        *world.shed = Some(Shed::new(who, by < 0));
                    }
                }
                Op::Forged { free } => {
                    let made = self.picked.map(usize::from);
                    let recipe = made.and_then(|made| Some((made, ITEMS[made].forged?)));
                    // The very card, or one just like it.
                    let burnt = self.burnt.take();
                    let card = world.cards.all.iter().position(|&c| Some(c) == burnt);
                    let (Some((made, recipe)), Some(card)) = (recipe, card) else {
                        continue;
                    };
                    let price = if free { 0 } else { u32::from(recipe.gold) };
                    let counts = world.cards.counts();
                    if (recipe.lacks(world.inventory, &counts, *world.gold, price)).is_none() {
                        world.inventory[recipe.weapon] -= 1;
                        world.cards.remove(card);
                        *world.gold -= price;
                        crate::items::add(world.inventory, made, 1);
                        *world.given = Some(made);
                    }
                }
                Op::AskCast {
                    spells,
                    scrolls,
                    otherwise,
                } => {
                    if world.dialogue.is_some() || *world.pick != Pick::None {
                        thread.pc -= 1;
                        break;
                    }
                    // Nobody knows any of them and no scroll of one, nor a
                    // flute to play instead: as if nothing was picked, with
                    // no empty picker.
                    if !spells.iter().any(|&s| castable(world, usize::from(s))) && !world.flute {
                        match otherwise {
                            Some(target) => thread.pc = target,
                            None => thread.wait = Wait::Done,
                        }
                        continue;
                    }
                    *world.pick = Pick::Casting {
                        spells,
                        scrolls,
                        at: CastAt::Npc(me),
                    };
                    thread.wait = Wait::Pick(otherwise);
                }
                Op::JumpIfCanCast {
                    spell,
                    value,
                    target,
                } => {
                    if castable(world, usize::from(spell)) == value {
                        thread.pc = target;
                    }
                }
                Op::Open => thread.open = true,
                Op::Close => thread.open = false,
                Op::Lock(skippable) => (thread.locked, thread.skippable) = (true, skippable),
                Op::Unlock => thread.locked = false,
                Op::Shop(wares, off)
                | Op::ScaleShop(wares, off)
                | Op::ShopSome { wares, off, .. } => {
                    if world.dialogue.is_some() || world.shop.is_some() {
                        thread.pc -= 1;
                        break;
                    }
                    let off = match self.wary {
                        true => -WARY,
                        false => world.num(off).min(100) as i8,
                    };
                    let wares = Wares::new(wares);
                    *world.shop = Some(match op {
                        Op::ScaleShop(..) => Shop::Scales(wares, off),
                        // Others each day, and not the same at each shop's.
                        Op::ShopSome { some, of, .. } => {
                            let seed =
                                defs::hash(self.def.name.as_bytes()) ^ u32::from(world.nights);
                            Shop::Gold(wares.with_some(some, of, seed | 1 << 31), off)
                        }
                        _ => Shop::Gold(wares, off),
                    });
                    thread.wait = Wait::Shop;
                }
                Op::GiveCards => {
                    if world.dialogue.is_some() || *world.giving {
                        thread.pc -= 1;
                        break;
                    }
                    *world.giving = true;
                    thread.wait = Wait::Giving;
                }
                Op::PayFreed => {
                    let room = ITEMS[SCALE].most.saturating_sub(world.inventory[SCALE]);
                    let paid = world.cards.freed.min(room);
                    world.inventory[SCALE] += paid;
                    world.cards.freed -= paid;
                }
                Op::Pose(pose) => *world.pose = pose,
                Op::Clouds(n) => world.weather.set_clouds(n),
                Op::Rain(on) => world.weather.set_rain(on),
                Op::Leaves(n) => world.leaves.set(n),
                Op::Fade(light) => {
                    world.light.1 = light;
                    thread.wait = Wait::Fade;
                }
                Op::Flash => *world.flash = FLASH_TICKS,
                Op::Save => {
                    if world.dialogue.is_some() || *world.saving {
                        thread.pc -= 1;
                        break;
                    }
                    *world.saving = true;
                    thread.wait = Wait::Save;
                }
                Op::Waypoint(n) => {
                    world.flags[usize::from(WAYPOINTS[usize::from(n)].flag)] = true;
                }
                Op::Travel | Op::Flags => {
                    if world.dialogue.is_some() || world.listing.is_some() {
                        thread.pc -= 1;
                        break;
                    }
                    let what = match op {
                        Op::Travel => Listed::Places,
                        _ => Listed::Flags,
                    };
                    *world.listing = Some(Listing::new(what));
                    thread.wait = Wait::List;
                }
                Op::Sleep => {
                    if world.dialogue.is_some() || world.sleep.is_some() {
                        thread.pc -= 1;
                        break;
                    }
                    *world.sleep = Some(Sleep {
                        pillow: self.pillow(),
                        from: world.player.pos,
                        dir: world.player.dir,
                        ticks: 0,
                    });
                    thread.wait = Wait::Sleep;
                }
            }
        }
        self.actor.walk = if moved > 0 { self.actor.walk + 1 } else { 0 };
    }

    /// A tick's walk to the point `n` of `SCRIPT_WARPS`, to `next` on the
    /// way if that's been found: what to wait for then, `None` once it's
    /// there, facing the point's way, or there's no way.
    fn step_to(
        &mut self,
        n: u16,
        next: Option<Point>,
        speed: i32,
        me: usize,
        world: &mut World,
        moved: &mut i32,
    ) -> Option<Wait> {
        let to = place(n);
        if self.actor.pos == Actor::pos_for(to.to) {
            self.actor.dir = to.facing.unwrap_or(self.actor.dir);
            return None;
        }
        let next = next.filter(|&next| next != self.actor.pos);
        let Some(next) = next.or_else(|| self.way_to(to.to, me, world)) else {
            let _ = world.traps.push("walk-to: no way there");
            return None;
        };
        let d = next - self.actor.pos;
        let (across, along) = (d.x.signum(), d.y.signum());
        let dirs = [Point::new(across, 0), Point::new(0, along)]
            .map(|d| (d != Point::zero()).then(|| Dir::towards(Point::zero(), d)));
        // The longer way first; if that's blocked, a corner maybe, the other.
        let longer = usize::from(d.x.abs() < d.y.abs());
        for (dir, left) in [longer, 1 - longer].map(|i| (dirs[i], [d.x.abs(), d.y.abs()][i])) {
            let Some(dir) = dir.filter(|_| *moved == 0) else {
                continue;
            };
            self.actor.dir = dir;
            *moved = self.walk(dir, speed.min(left), me, world);
        }
        // Somebody's in the way: a moment, then another way maybe.
        Some(match *moved {
            0 => Wait::To(n, None, STANDS, speed),
            _ => Wait::To(n, Some(next), 0, speed),
        })
    }

    /// Where it goes next on the shortest way to `to`, in sub-pixels, around
    /// who's there if there's room.
    fn way_to(&self, to: Point, me: usize, world: &World) -> Option<Point> {
        let somebody = |area: &Rectangle, level: u8| {
            (world.actors.iter().enumerate())
                .any(|(i, (hitbox, l))| i != me + 1 && *l == level && overlaps(hitbox, area))
        };
        way::next(world.map, &self.actor, to, somebody)
            .or_else(|| way::next(world.map, &self.actor, to, |_, _| false))
    }

    /// Whether a wall of the map's is right ahead that way.
    fn at_wall(&self, dir: Dir, map: &Map) -> bool {
        let mut ahead = self.actor.hitbox();
        ahead.top_left += dir.delta();
        map.is_blocked(&ahead, self.actor.level)
    }

    /// Walks around the map's walls and the other actors on our level. What
    /// the party rides goes anywhere: over water, along rails. A party kept
    /// where they are by a scene is walked through: they can't step aside.
    pub(super) fn walk(&mut self, dir: Dir, amount: i32, me: usize, world: &World) -> i32 {
        let (map, level, at) = (world.map, self.actor.level, self.actor.hitbox());
        let ridden = world.ride.is_some_and(|(npc, _)| npc == self.def.name);
        // Whoever it already overlaps doesn't block it: they walk apart.
        let blocked = |area: &Rectangle| {
            (!ridden && map.is_blocked(area, level))
                || world.actors.iter().enumerate().any(|(i, (hitbox, l))| {
                    let party = i == 0;
                    i != me + 1
                        && !(party && world.locked)
                        && *l == level
                        && overlaps(hitbox, area)
                        && !overlaps(hitbox, &at)
                })
        };
        self.actor.move_by(map, dir.delta() * amount, blocked)
    }
}
