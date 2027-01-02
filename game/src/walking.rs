//! Walking about: the leader's steps, jumps and slides, blocks pushed, and
//! those following.

use embedded_graphics::{prelude::*, primitives::Rectangle};

use crate::{
    Buttons, FOLLOW_GAP, Game, Step, TICKS_PER_SECOND,
    actor::{self, Actor, Dir, SUBPX, Sprite, overlaps},
    assets::{self, Sfx},
    items::{MAX_PARTY, Stats},
    map::{self, Map},
    npc::Npc,
    save::Moored,
    way,
};

/// Walking speed in sub-pixels per tick (1 px per tick).
pub(crate) const SPEED: i32 = SUBPX;
/// Pixels a tick on ice.
const SLIDE: usize = 2;
/// Ticks leaning on a block before it moves.
const PUSH_LEAN: u16 = 20;
/// Ticks leaning over a gap before jumping it, see [`MapData::gaps`].
const JUMP_LEAN: u16 = 16;
/// The farthest a jump goes, in pixels, and how fast.
pub(crate) const MAX_JUMP: i32 = 48;
const JUMP_SPEED: u8 = 2;
/// How high a jump goes over the middle of a gap, in pixels.
pub(crate) const JUMP_HEIGHT: i32 = 10;
/// How many pixels off a wall in the way can be to still slip past it.
const SLIP: i32 = 4;
/// How fast someone out of line catches up, in sub-pixels per tick: twice
/// the walking speed.
const CATCH_UP: i32 = 2 * SPEED;

/// Steps every two ticks running, one and a half a tick, as the party
/// does unless B is held to walk, as in the newer Chrono Trigger: each a
/// step of the trail, so those following keep their distance.
const RUN: [usize; 2] = [1, 2];
/// Ticks a script's `(lead …)` walks the party at most, in case they
/// never get there.
const LEAD_TICKS: u16 = 10 * TICKS_PER_SECOND as u16;

/// Where a script leads the party, and how it's going.
pub(crate) struct Lead {
    pub to: &'static assets::Warp,
    /// Ticks so far.
    ticks: u16,
    /// Where next on the way around something, in sub-pixels; `None`
    /// straight there.
    next: Option<Point>,
}

impl Lead {
    pub fn new(to: &'static assets::Warp) -> Self {
        Self {
            to,
            ticks: 0,
            next: None,
        }
    }
}

/// How far the joystick goes in a step, in sub-pixels.
fn joystick(input: Buttons) -> Point {
    Point::new(
        input.right as i32 - input.left as i32,
        input.down as i32 - input.up as i32,
    ) * SPEED
}

/// What the party rides, see [`npc::Op::Ride`].
pub(crate) struct Ride {
    /// An NPC by its name, and the map it's on.
    pub name: &'static str,
    map: &'static assets::MapData,
    /// Whether the player steers it.
    steered: bool,
    /// Whether they get out as they go to another map: it doesn't wait.
    pub over: bool,
    /// As it was, and the music, when they went off to another map, inside
    /// it maybe: back here, it all goes on from there.
    left: Option<(Npc, Option<u8>)>,
}

impl Game {
    /// The NPC the party rides on this map, by its place in `npcs`.
    pub(crate) fn riding(&self) -> Option<usize> {
        let ride = self.ride.as_ref()?;
        let here = core::ptr::eq(ride.map, self.map.data());
        (self.npcs.iter()).position(|npc| here && npc.def.name == ride.name)
    }

    /// Whether the player steers what they ride.
    pub(crate) fn steering(&self) -> bool {
        self.riding().is_some() && self.ride.as_ref().is_some_and(|ride| ride.steered)
    }

    /// Gets the party into the NPC called `ride`, for the player to steer
    /// or not, or, `None`, out of what they ride, where it is.
    pub(crate) fn board(&mut self, ride: Option<(&'static str, bool)>) {
        // There or not by the flags as they are now, maybe set only this tick,
        // by the map's init: from here on it stays as it is.
        self.hide_by_flags();
        self.ride = ride.map(|(name, steered)| Ride {
            name,
            map: self.map.data(),
            steered,
            over: false,
            left: None,
        });
        if ride.is_some() && self.riding().is_none() {
            let _ = self.traps.push("ride: nobody there by that name");
        }
        self.go_along();
        self.reset_trail();
    }

    /// The party's where what they ride is, looking where it's headed.
    pub(crate) fn go_along(&mut self) {
        if let Some(i) = self.riding() {
            let actor = &self.npcs[i].actor;
            (self.player.pos, self.player.level) = (actor.pos, actor.level);
            self.player.dir = actor.dir;
        }
    }

    /// Steers what the party rides as the joystick says, if the player's
    /// to: wherever there's water, and nobody in the way.
    pub(crate) fn steer(&mut self, input: Buttons) {
        let Some(i) = self.riding().filter(|_| self.steering()) else {
            return;
        };
        let mut ship = self.npcs[i].actor;
        let (delta, level) = (joystick(input), ship.level);
        ship.turn(delta);
        ship.move_by(&self.map, delta, |area| {
            let taken = |(j, npc): (usize, &Npc)| {
                j != i
                    && npc.solid()
                    && npc.actor.level == level
                    && overlaps(&npc.actor.hitbox(), area)
            };
            !self.map.afloat(area) || self.npcs.iter().enumerate().any(taken)
        });
        self.npcs[i].actor = ship;
        self.go_along();
    }

    /// Off to another map: what they ride waits here, as it is, unless
    /// they've got out.
    pub(crate) fn leave_ride(&mut self) {
        if self.ride.as_ref().is_some_and(|ride| ride.over) {
            self.ride = None;
        }
        if let Some(i) = self.riding()
            && let Some(ride) = &mut self.ride
        {
            ride.left = Some((self.npcs[i].clone(), self.music));
        }
    }

    /// What they steer, waiting on another map, for a save.
    pub(crate) fn moored(&self) -> Option<Moored> {
        let ride = self
            .ride
            .as_ref()
            .filter(|ride| ride.steered && !ride.over)?;
        let (npc, _) = ride.left.as_ref()?;
        Some(Moored {
            map: (assets::MAPS.iter()).position(|map| core::ptr::eq(*map, ride.map))?,
            npc: (ride.map.npcs.iter()).position(|def| def.name == ride.name)?,
            at: npc.actor.px(),
            dir: npc.actor.dir,
        })
    }

    /// It waits there again, out of a save, its script at its start, which gets
    /// them into it. Aground, the map painted anew since, it sets off anew.
    pub(crate) fn moor(&mut self, moored: Option<Moored>) {
        let Some(moored) = moored else {
            return;
        };
        let map = Map::new(assets::MAPS[moored.map]);
        let mut npc = Npc::new(&map.npcs()[moored.npc], &map);
        (npc.actor.pos, npc.actor.dir) = (moored.at * crate::actor::SUBPX, moored.dir);
        if map.afloat(&npc.actor.hitbox()) {
            self.ride = Some(Ride {
                name: npc.def.name,
                map: map.data(),
                steered: true,
                over: false,
                left: Some((npc, map.data().music)),
            });
        }
    }

    /// Back on its map: they're in it again, and it goes on.
    pub(crate) fn rejoin_ride(&mut self) {
        if let Some(i) = self.riding()
            && let Some((mut npc, music)) = self.ride.as_mut().and_then(|ride| ride.left.take())
        {
            npc.stop_talking();
            self.npcs[i] = npc;
            self.play_music(music);
            self.go_along();
        }
    }

    /// Everyone following gathers on the player, e.g. after a warp.
    pub(crate) fn reset_trail(&mut self) {
        self.trail.clear();
        self.followers.clear();
        self.record_step();
        self.update_followers(false);
    }

    /// After getting away from a battle: everyone runs back the way they
    /// came, two steps a tick, as far as the trail goes.
    pub(crate) fn retreat(&mut self) {
        let before: heapless::Vec<Point, MAX_PARTY> = core::iter::once(&self.player)
            .chain(&self.followers)
            .map(|a| a.pos)
            .collect();
        for _ in 0..2 {
            if self.trail.len() < 2 {
                break;
            }
            self.trail.pop_front();
        }
        if let Some(step) = self.trail.front() {
            (self.player.pos, self.player.level) = (step.pos, step.level);
        }
        self.player.walk += 1;
        self.update_followers(true);
        // Facing where they run; standing where the trail ran out.
        let actors = core::iter::once(&mut self.player).chain(&mut self.followers);
        for (actor, from) in actors.zip(before) {
            if actor.pos == from {
                actor.walk = 0;
            } else {
                actor.dir = Dir::towards(from, actor.pos);
            }
        }
    }

    /// The party walked on by `way`: where there are no monsters, their limit
    /// breaks' gauges drop a little every tile.
    pub(crate) fn calm_down(&mut self, way: Point) {
        if !self.map.safe() {
            return;
        }
        self.calm += way.x.abs().max(way.y.abs());
        if self.calm >= map::TILE * SUBPX {
            self.calm = 0;
            for stats in &mut self.party {
                stats.limit = stats.limit.map(|full| full.saturating_sub(1));
            }
        }
    }

    pub(crate) fn record_step(&mut self) {
        if self.trail.is_full() {
            self.trail.pop_back();
        }
        let p = &self.player;
        let _ = self.trail.push_front(Step {
            pos: p.pos,
            dir: p.dir,
            level: p.level,
        });
    }

    /// Puts each party member after the first a few steps behind the one
    /// before, walking if the player is. The first is the player.
    pub(crate) fn update_followers(&mut self, walking: bool) {
        let leader = |leader: &Stats| {
            Sprite::Character(assets::CHARACTERS[usize::from(leader.character)].sprite)
        };
        if let Some(sprite) = (self.map.played_as()).or(self.party.first().map(leader)) {
            self.player.sprite = sprite;
        }
        // Someone in the party's place walks alone; the others come back,
        // gathered on the leader, with the next map.
        let members = match self.map.played_as().is_some() {
            true => 0,
            false => self.everyone().count().saturating_sub(1),
        };
        self.followers.truncate(members);
        // Staged for a scene till the player walks.
        if walking {
            self.staged.clear();
        }
        let here = Step {
            pos: self.player.pos,
            dir: self.player.dir,
            level: self.player.level,
        };
        for i in 0..members {
            let step = (self.trail.iter().nth((i + 1) * FOLLOW_GAP))
                .or(self.trail.back())
                .copied()
                .unwrap_or(here);
            let step = self.staged.get(i).copied().unwrap_or(step);
            let Some(character) = self.everyone().nth(i + 1).map(|s| s.character) else {
                break;
            };
            let sprite = Sprite::Character(assets::CHARACTERS[usize::from(character)].sprite);
            if i >= self.followers.len() {
                // Out of the NPC that had them join, if one did.
                let _ = self.followers.push(Actor {
                    pos: self.joined_at.take().unwrap_or(step.pos),
                    level: step.level,
                    dir: step.dir,
                    walk: 0,
                    sprite,
                });
            }
            let f = &mut self.followers[i];
            (f.level, f.sprite) = (step.level, sprite);
            // Out of line, like after a battle: walk back into it.
            let d = step.pos - f.pos;
            if d.x.abs().max(d.y.abs()) > CATCH_UP {
                f.dir = Dir::towards(f.pos, step.pos);
                f.pos += Point::new(
                    d.x.clamp(-CATCH_UP, CATCH_UP),
                    d.y.clamp(-CATCH_UP, CATCH_UP),
                );
                f.walk += 1;
            } else {
                (f.pos, f.dir) = (step.pos, step.dir);
                f.walk = if walking { f.walk + 1 } else { 0 };
            }
        }
    }

    /// Whether `actor` (NPC `me`, if it is one) can walk in a straight line
    /// from `from` to `to` (top left corners of its sprite) and stand there
    /// in plain sight: no walls, props or other NPCs in the way, nothing
    /// drawn over it.
    pub(crate) fn can_walk(
        &self,
        actor: &Actor,
        me: Option<usize>,
        from: Point,
        to: Point,
    ) -> bool {
        let level = actor.level;
        if self.map.is_covered(&actor.bounds_at(to), level) {
            return false;
        }
        let others = |hitbox: &Rectangle| {
            self.npcs.iter().enumerate().any(|(j, other)| {
                Some(j) != me
                    && other.solid()
                    && other.actor.level == level
                    && overlaps(&other.actor.hitbox(), hitbox)
            })
        };
        let d = to - from;
        let steps = d.x.abs().max(d.y.abs()) / 4 + 1;
        (0..=steps).all(|k| {
            let hitbox = actor.hitbox_at((from + d * k / steps) * actor::SUBPX);
            !self.map.is_blocked(&hitbox, level) && !others(&hitbox)
        })
    }

    /// Runs the NPCs' scripts once on a new map, before it's drawn, so what
    /// they do right away, like Rin hiding when she's in the party, never
    /// shows.
    pub(crate) fn settle(&mut self) {
        self.update_npcs();
    }

    /// The party's steps this tick: where a script leads, jumping, sliding,
    /// or as the joystick says; none while something holds them.
    pub(crate) fn walk_party(&mut self, input: Buttons, held: bool) {
        let before = self.player.pos;
        if let Some(lead) = self.lead.take() {
            self.lead = self.lead_step(lead);
        } else if held || self.fishing.is_some() || self.holding.is_some() {
            self.player.walk = 0;
        } else if let Some((dir, left)) = self.jump {
            self.jump_step(dir, left);
        } else if let Some(dir) = self.slide {
            self.slide_step(dir);
        } else {
            self.repeat = None;
            let steps = if input.b {
                1
            } else {
                RUN[self.tick as usize % 2]
            };
            for _ in 0..steps {
                let from = self.player.pos;
                self.move_player(input);
                if self.player.pos != from {
                    self.record_step();
                }
            }
            // Onto ice, or off again from where it stopped: sliding.
            if self.player.pos != before && self.on_ice() {
                self.slide = Some(self.player.dir);
            }
        }
    }

    pub(crate) fn move_player(&mut self, input: Buttons) {
        self.walk_player(joystick(input));
    }

    /// A step towards where a script leads the party, see
    /// [`npc::Op::Lead`]: straight there, or around what turns out to be in
    /// the way; `None` once the leader is there, facing the point's way, or
    /// can't get any closer.
    pub(crate) fn lead_step(&mut self, mut lead: Lead) -> Option<Lead> {
        lead.ticks += 1;
        let from = self.player.pos;
        let there = Actor::pos_for(lead.to.to);
        if lead.next.is_some_and(|next| next == from) && from != there {
            lead.next = self.around_to(lead.to);
        }
        let d = lead.next.unwrap_or(there) - from;
        self.walk_player(Point::new(
            d.x.clamp(-SPEED, SPEED),
            d.y.clamp(-SPEED, SPEED),
        ));
        if self.player.pos != from {
            self.record_step();
            return (lead.ticks < LEAD_TICKS).then_some(lead);
        }
        if from != there && lead.next.is_none() {
            lead.next = self.around_to(lead.to);
            if lead.next.is_some() {
                return Some(lead);
            }
        }
        self.player.walk = 0;
        self.player.dir = lead.to.facing.unwrap_or(self.player.dir);
        None
    }

    /// Where the leader goes next on the shortest way `to` a point, around
    /// what's there, in sub-pixels.
    fn around_to(&self, to: &assets::Warp) -> Option<Point> {
        way::next(&self.map, &self.player, to.to, |area, level| {
            self.npcs.iter().any(|npc| {
                npc.solid() && npc.actor.level == level && overlaps(&npc.actor.hitbox(), area)
            })
        })
    }

    /// Whether the leader stands on ice.
    pub(crate) fn on_ice(&self) -> bool {
        let tile = map::tile_of(self.player.feet());
        self.player.level == 0 && self.map.iced(tile.x, tile.y)
    }

    /// A tick of sliding on ice, `dir` as it started, down the middle of
    /// its tiles: until something's in the way, or off the ice and square
    /// on a tile. Then the leader may walk, or slide another way.
    pub(crate) fn slide_step(&mut self, dir: Dir) {
        let d = dir.delta();
        let along = |at: Point| at.x * d.x.abs() + at.y * d.y.abs();
        for _ in 0..SLIDE {
            let px = self.player.px();
            let square = map::tile_of(self.player.feet()) * map::TILE;
            if !self.on_ice() && along(px) == along(square) {
                self.slide = None;
                return;
            }
            let across = Point::new(
                (square.x - px.x).signum() * d.y.abs(),
                (square.y - px.y).signum() * d.x.abs(),
            );
            let from = self.player.pos;
            self.walk_player((d + across) * SPEED);
            (self.player.dir, self.player.walk) = (dir, 0);
            if along(self.player.pos) == along(from) {
                self.slide = None;
                return;
            }
            self.record_step();
        }
    }

    /// Leaning over the edge of a gap (`leaning`, the way the leader
    /// faces) for a moment jumps it, to the nearest spot past it with
    /// room, within `MAX_JUMP` pixels.
    pub(crate) fn leap(&mut self, leaning: bool) {
        let (dir, level) = (self.player.dir, self.player.level);
        let hitbox = self.player.hitbox();
        let gaps = self.map.gaps();
        let over = |area: &Rectangle| gaps.iter().any(|gap| overlaps(gap, area));
        let brink = leaning && self.jump.is_none() && over(&hitbox.translate(dir.delta()));
        self.brink = match (brink, self.brink) {
            (true, Some((d, t))) if d == dir => Some((dir, t + 1)),
            (true, _) => Some((dir, 1)),
            (false, _) => None,
        };
        if self.brink.is_none_or(|(_, t)| t < JUMP_LEAN) {
            return;
        }
        self.brink = None;
        let room = |area: &Rectangle| {
            !over(area)
                && !self.map.is_blocked(area, level)
                && !(self.npcs.iter()).any(|npc| {
                    npc.solid() && npc.actor.level == level && overlaps(&npc.actor.hitbox(), area)
                })
        };
        if let Some(d) = (1..=MAX_JUMP).find(|&d| room(&hitbox.translate(dir.delta() * d))) {
            self.jump = Some((dir, d as u8));
            self.play(Sfx::Jump);
        }
    }

    /// A tick of jumping over a gap, `left` pixels to go: up and over
    /// whatever's in the way. Landed, with none to go, the others jump
    /// after, onto where the leader landed, before anyone moves on.
    pub(crate) fn jump_step(&mut self, dir: Dir, left: u8) {
        if left == 0 {
            for _ in 0..JUMP_SPEED {
                self.record_step();
            }
            let behind = self.followers.iter().any(|f| f.pos != self.player.pos);
            self.jump = behind.then_some((dir, 0));
            return;
        }
        let step = left.min(JUMP_SPEED);
        for _ in 0..step {
            self.player.pos += dir.delta() * SPEED;
            self.record_step();
        }
        (self.player.dir, self.player.walk) = (dir, 0);
        self.jump = Some((dir, left - step));
    }

    /// How high `actor` is over a gap it's jumping (its hitbox over it,
    /// where no one walks), by how far across, from touching the gap's
    /// near edge to clearing the far one. `None` on the ground.
    pub(crate) fn airborne(&self, actor: &Actor) -> Option<i32> {
        let hitbox = actor.hitbox();
        let gap = (self.map.gaps().iter()).find(|gap| overlaps(gap, &hitbox))?;
        let (gap_at, at, gap_size, size) = match actor.dir.delta().x {
            0 => (
                gap.top_left.y,
                hitbox.top_left.y,
                gap.size.height,
                hitbox.size.height,
            ),
            _ => (
                gap.top_left.x,
                hitbox.top_left.x,
                gap.size.width,
                hitbox.size.width,
            ),
        };
        let (t, span) = (at - gap_at + size as i32, (gap_size + size) as i32);
        Some(4 * JUMP_HEIGHT * t * (span - t) / (span * span))
    }

    /// Walks the player `delta` sub-pixels, as far as they can.
    pub(crate) fn walk_player(&mut self, delta: Point) {
        let p = &mut self.player;
        p.turn(delta);
        let (map, npcs, level, at) = (&self.map, &self.npcs, p.level, p.hitbox());
        // Places on an overworld are entered with A, not walked over. One
        // that's secret is: running into it would give it away.
        let places = || map.warps().iter().filter(|w| map.overworld() && !w.secret);
        // Whoever the player already overlaps, changing levels at a
        // bridge's end, doesn't block them: they walk apart.
        let blocked = |area: &Rectangle| {
            map.is_blocked(area, level)
                || places().any(|w| overlaps(&w.area, area) && !overlaps(&w.area, &at))
                || npcs.iter().any(|npc| {
                    let other = npc.actor.hitbox();
                    npc.solid()
                        && npc.actor.level == level
                        && overlaps(&other, area)
                        && !overlaps(&other, &at)
                })
        };
        let moved = p.move_by(map, delta, blocked);
        // Walking straight into the edge of a wall or the water by only a
        // few pixels slips past it, a pixel sideways at a time; along a
        // slope that's sliding. Not around people and chests, though.
        let forward = Point::new(delta.x.signum(), delta.y.signum());
        let ahead = p.hitbox_at(p.pos + forward * actor::SUBPX);
        if moved == 0 && (delta.x == 0) != (delta.y == 0) && map.is_blocked(&ahead, level) {
            let side = Point::new(forward.y.abs(), forward.x.abs());
            for k in 1..=SLIP {
                for s in [-1, 1] {
                    let shift = side * (s * k * actor::SUBPX);
                    if !blocked(&p.hitbox_at(p.pos + shift + forward * actor::SUBPX)) {
                        p.move_by(map, side * (s * SPEED), blocked);
                        return;
                    }
                }
            }
        }
    }

    /// Leaning on a block (`leaning`) for a moment slides it a tile away,
    /// a pixel a tick, if there's room there; and plates under blocks
    /// have their flags set, the others cleared.
    pub(crate) fn push_blocks(&mut self, leaning: bool) {
        let level = self.player.level;
        let block = leaning
            .then(|| self.npc_in_front())
            .flatten()
            .filter(|&i| self.npcs[i].def.push && self.pushing.is_none());
        self.leaning = match (block, self.leaning) {
            (Some(i), Some((j, t))) if i == j => Some((i, t + 1)),
            (Some(i), _) => Some((i, 1)),
            (None, _) => None,
        };
        if let Some((i, t)) = self.leaning
            && t >= PUSH_LEAN
        {
            let dir = self.player.dir;
            let to = self.npcs[i]
                .actor
                .hitbox()
                .translate(dir.delta() * map::TILE);
            let others = (self.npcs.iter().enumerate()).any(|(j, npc)| {
                j != i
                    && npc.solid()
                    && npc.actor.level == level
                    && overlaps(&npc.actor.hitbox(), &to)
            });
            if !self.map.is_blocked(&to, level) && !others {
                self.pushing = Some((i, dir, map::TILE as u8));
            }
            self.leaning = None;
        }
        if let Some((i, dir, left)) = self.pushing {
            self.npcs[i].actor.pos += dir.delta() * SPEED;
            self.pushing = (left > 1).then_some((i, dir, left - 1));
            if left == 1 {
                self.play(Sfx::Rock);
            }
        }
        for &(area, flag) in self.map.plates() {
            let on = |npc: &Npc| npc.def.push && npc.present() && area.contains(npc.actor.feet());
            self.flags[usize::from(flag)] = self.npcs.iter().any(on);
        }
    }
}
