//! Into battles and out of them, and games of cards.

use core::fmt::Write;

use embedded_graphics::{prelude::*, primitives::Rectangle};

use crate::{
    Buttons, Game, Note, Opens, Step, TICKS_PER_SECOND,
    actor::{self, Actor, Dir, SUBPX, Sprite, overlaps},
    assets::{self, Sfx},
    audio::AudioEvent,
    battle::{self, Battle, JOIN_DISTANCE, MAX_ENEMIES, Outcome, Strike},
    cards,
    duel::{self, Duel},
    flute,
    items::{Gain, MAX_PARTY},
    map,
    npc::{self, Fight, Npc},
    save::{self, Slots},
};

/// How far ahead of the leader A reaches a monster, to strike first:
/// further than touching it, so there's room to stop short.
const FIRST_STRIKE: u32 = 16;
/// How far the party spreads out for a battle: to the side, and back.
pub(crate) const SPREAD: i32 = 24;
pub(crate) const BACK: i32 = 6;
/// How far back those step who only look on as one of them fights.
const ASIDE: i32 = 32;
/// How far the camera may move to show a battle, in steps of two pixels,
/// and a monster walk to be seen, in steps of four.
const CAMERA_REACH: i32 = 24;
const MONSTER_REACH: i32 = 16;
/// Room a battle's camera leaves above the monster touched if it can: a
/// damage number's height, and a bit.
const HEADROOM: i32 = 14;
/// Room left between fighters, in pixels.
const GAP: i32 = 3;
/// Size of a character's sprite.
pub(crate) const SPRITE: Size = Size::new(16, 16);
/// How often to try a spot for a `random` monster, and how far from the
/// player it must be, in pixels.
const SCATTER_TRIES: usize = 64;
pub(crate) const SCATTER_AWAY: i32 = 5 * map::TILE;

/// Offsets on a grid of `step` pixels, ring by ring outwards, `rings` of
/// them, starting with no offset.
fn rings(step: i32, rings: i32) -> impl Iterator<Item = Point> {
    (0..=rings).flat_map(move |k| {
        (-k..=k).flat_map(move |y| {
            (-k..=k)
                .filter(move |x| x.abs() == k || y.abs() == k)
                .map(move |x| Point::new(x, y) * step)
        })
    })
}

/// How close, in pixels, a weak monster sees the party coming at least, and
/// how long it runs on once they're off, in ticks.
const SHY: i32 = 2 * map::TILE;
const RUNS: u8 = 40;

/// Whether monster `npc` sees the `player`, a hitbox: within `reach` pixels,
/// ahead of it, in the quarter of a circle it faces.
fn sees(npc: &Npc, player: &Rectangle, reach: i32) -> bool {
    let body = npc.actor.hitbox();
    // Centre to centre: its reach from the edges of both.
    let d = player.center() - body.center();
    let ahead = npc.actor.dir.delta();
    let along = d.x * ahead.x + d.y * ahead.y;
    let side = (d.x * ahead.y + d.y * ahead.x).abs();
    let r = reach + (body.size.width + player.size.width) as i32 / 2;
    along > 0 && side <= along && along * along + side * side <= r * r
}

/// Whether `body` is clear of all those `others`.
fn clear(others: &[Rectangle], body: &Rectangle) -> bool {
    others.iter().all(|other| !overlaps(other, body))
}

impl Game {
    /// Stands the party for a scene, see [`npc::Stage`]: side by side,
    /// each where they can walk to from the leader; or turned to one of
    /// them, who turns to the leader.
    pub(crate) fn stage_party(&mut self, stage: npc::Stage) {
        let (leader, dir, level) = (self.player.pos, self.player.dir, self.player.level);
        const TILE: i32 = map::TILE;
        match stage {
            npc::Stage::Spread => {
                self.staged.clear();
                let side = match dir {
                    Dir::Up | Dir::Down => Point::new(TILE, 0),
                    Dir::Left | Dir::Right => Point::new(0, TILE),
                };
                let back = match dir {
                    Dir::Up => Point::new(0, TILE),
                    Dir::Down => Point::new(0, -TILE),
                    Dir::Left => Point::new(TILE, 0),
                    Dir::Right => Point::new(-TILE, 0),
                };
                let at = self.player.px();
                let spots = [
                    side,
                    -side,
                    side * 2,
                    -side * 2,
                    back,
                    back + side,
                    back - side,
                ];
                let mut taken: heapless::Vec<Point, MAX_PARTY> = heapless::Vec::new();
                for follower in self.followers.iter() {
                    let free = spots
                        .iter()
                        .map(|&d| at + d)
                        .find(|&to| !taken.contains(&to) && self.can_walk(follower, None, at, to));
                    let to = free.unwrap_or(at);
                    let _ = taken.push(to);
                    let pos = to * actor::SUBPX;
                    let _ = self.staged.push(Step { pos, dir, level });
                }
            }
            npc::Stage::TurnTo(character) => {
                let Some(j) = self.party.iter().position(|s| s.character == character) else {
                    return;
                };
                // Where they stand, or will, staged already.
                let pos = |k: usize| match k {
                    0 => leader,
                    k => (self.staged.get(k - 1).map(|s| s.pos))
                        .or(self.followers.get(k - 1).map(|f| f.pos))
                        .unwrap_or(leader),
                };
                // They turn to the leader; the leader, if it's them, to the
                // next.
                let theirs = Dir::towards(pos(j), pos(usize::from(j == 0)));
                let facing = |k: usize| {
                    if k == j {
                        theirs
                    } else {
                        Dir::towards(pos(k), pos(j))
                    }
                };
                let staged = (1..self.party.len()).map(|k| Step {
                    pos: pos(k),
                    dir: facing(k),
                    level,
                });
                let staged: heapless::Vec<Step, MAX_PARTY> = staged.collect();
                (self.player.dir, self.staged) = (facing(0), staged);
            }
        }
    }

    /// Spreads the party out to fight monsters at `foe`, like in Chrono
    /// Trigger: everyone after the player steps out to a side and a little
    /// back, where there's room and not in the way of `avoid`; or well back,
    /// with only the first to fight. Returns where everyone stood. Clear of
    /// those looking on, `others`, if it can be.
    fn spread_out(
        &mut self,
        foe: Point,
        avoid: &[Rectangle],
        others: &[Rectangle],
    ) -> heapless::Vec<Point, MAX_PARTY> {
        let from: heapless::Vec<Point, MAX_PARTY> = core::iter::once(&self.player)
            .chain(&self.followers)
            .map(Actor::px)
            .collect();
        let (from, back) = match self.aside.is_empty() {
            true => (from, BACK),
            false => (self.aside.stood.clone(), ASIDE),
        };
        let forward = Dir::towards(self.player.feet(), foe).delta();
        let side = Point::new(-forward.y, forward.x);
        let mut taken: heapless::Vec<Rectangle, { MAX_PARTY + MAX_ENEMIES }> =
            avoid.iter().copied().collect();
        let here = self.player.px();
        let _ = taken.push(Rectangle::new(here, SPRITE));
        for i in 0..self.followers.len() {
            // Right, then left.
            let sign = if i % 2 == 0 { 1 } else { -1 };
            let want = here + side * (sign * SPREAD) - forward * back;
            let start = from[i + 1];
            let follower = &self.followers[i];
            let fits = |at: &Point| {
                let sprite = Rectangle::new(*at, SPRITE);
                taken.iter().all(|t| !overlaps(t, &sprite))
                    && self.can_walk(follower, None, start, *at)
            };
            let spots = |reach| rings(4, reach).map(|d| want + d);
            let clear = |at: &Point| clear(others, &Rectangle::new(*at, SPRITE));
            // Round someone in the way, a little farther.
            let spot = (spots(6).find(|at| fits(at) && clear(at)))
                .or_else(|| spots(3).find(fits))
                .unwrap_or(start);
            let _ = taken.push(Rectangle::new(spot, SPRITE));
            self.followers[i].pos = spot * actor::SUBPX;
        }
        from
    }

    /// A monster NPC close enough to attack: right next to the player, or
    /// with the player within its sight ahead of it, the quarter of a
    /// circle it faces; one in ambush, unseen, all round it. Lurking ones
    /// too. Not one dozing, see [`Npc::sight`].
    pub(crate) fn monster_near(&self) -> Option<(usize, u16)> {
        let player = self.player.hitbox();
        self.npcs.iter().enumerate().find_map(|(i, npc)| {
            let body = npc.actor.hitbox();
            let reach = 2 + npc.sight()?;
            let touching = overlaps(&body.offset(2), &player);
            let around = npc.def.ambush && overlaps(&body.offset(reach), &player);
            let seen = !self.weak(npc) && sees(npc, &player, reach);
            // Not while busy, like with an event, or asleep.
            let near = !npc.hidden
                && !npc.busy()
                && !npc.asleep
                && npc.actor.level == self.player.level
                && (touching || around || seen);
            npc.monster.filter(|_| near).map(|m| (i, m))
        })
    }

    /// Whether `npc` is a monster roaming about that the leader would fell in
    /// one blow: it runs instead of attacking, and falls if it's caught. Not
    /// a boss, one in ambush or in a chest, nor one that's `brave`.
    pub(crate) fn weak(&self, npc: &Npc) -> bool {
        let def = npc.def;
        let stands = def.brave || def.ambush || def.chest.is_some() || def.defeated.is_some();
        let kind = npc.monster.filter(|_| !stands).map(battle::kind_of);
        kind.is_some_and(|kind| !kind.boss && battle::fells(&self.party[0], kind))
    }

    /// Weak monsters that see the party are off, with an alarm, and run on as
    /// long as they're near.
    pub(crate) fn scare(&mut self) {
        let player = self.player.hitbox();
        for i in 0..self.npcs.len() {
            let npc = &self.npcs[i];
            let Some(reach) = npc.sight().filter(|_| self.weak(npc)) else {
                continue;
            };
            let here = npc.present() && !npc.busy() && !npc.asleep;
            let (running, reach) = (npc.scared > 0, reach.max(SHY));
            let near = overlaps(&npc.actor.hitbox().offset(reach + map::TILE), &player);
            let level = npc.actor.level == self.player.level;
            if !here || !level || !(running && near || sees(npc, &player, reach)) {
                continue;
            }
            self.npcs[i].scared = RUNS;
            if !running {
                let who = npc::Bubbler::Npc(i);
                self.emotes.retain(|&(w, _, _)| w != who);
                let _ = self.emotes.push((who, assets::ALERT as u8, 0));
            }
        }
    }

    /// Monsters dozing within a tile of the leader wake, unless the leader
    /// is `sneaking` (B held, walking slowly): an alarm, and they face them.
    pub(crate) fn wake_dozers(&mut self, sneaking: bool) {
        if sneaking || self.battle.is_some() {
            return;
        }
        let (near, feet) = (self.player.hitbox().offset(map::TILE), self.player.feet());
        for (i, npc) in self.npcs.iter_mut().enumerate() {
            let dozing = npc.idle == Some(npc::Idle::Doze) && npc.present();
            if dozing && overlaps(&npc.actor.hitbox(), &near) {
                npc.idle = None;
                npc.actor.dir = Dir::towards(npc.actor.feet(), feet);
                let who = npc::Bubbler::Npc(i);
                self.emotes.retain(|&(w, _, _)| w != who);
                let _ = self.emotes.push((who, assets::ALERT as u8, 0));
            }
        }
    }

    /// A battle with NPC `npc` as `monster`, sneaked up on: `strike` at it
    /// first.
    pub(crate) fn strike_first(&mut self, npc: usize, monster: u16, strike: Strike) {
        self.start_battle(npc, monster);
        if let Some(battle) = &mut self.battle {
            battle.first_strike = Some(strike);
        }
    }

    /// A monster the leader faces, close enough for A to strike it first:
    /// not a boss, nor one lying in ambush, nor from what they ride.
    pub(crate) fn monster_ahead(&self) -> Option<(usize, u16)> {
        if self.riding().is_some() {
            return None;
        }
        let p = &self.player;
        let hitbox = p.hitbox();
        let ahead = Rectangle::new(
            hitbox.top_left + p.dir.delta().component_min(Point::zero()) * FIRST_STRIKE as i32,
            hitbox.size
                + Size::new(
                    p.dir.delta().x.unsigned_abs() * FIRST_STRIKE,
                    p.dir.delta().y.unsigned_abs() * FIRST_STRIKE,
                ),
        );
        self.npcs.iter().enumerate().find_map(|(i, npc)| {
            let m = npc.monster?;
            let can = !npc.hidden
                && !npc.busy()
                && !npc.def.ambush
                && !battle::kind_of(m).boss
                && npc.actor.level == p.level
                && overlaps(&npc.actor.hitbox(), &ahead);
            can.then_some((i, m))
        })
    }

    /// A battle against NPC `first` as `monster`, and the monsters near it.
    pub(crate) fn start_battle(&mut self, first: usize, monster: u16) {
        // The battle moves the camera its own way.
        (self.fishing, self.camera_on, self.panning) = (None, None, false);
        let center = self.npcs[first].actor.feet();
        let mut foes: heapless::Vec<(usize, u16), MAX_ENEMIES> = heapless::Vec::new();
        let _ = foes.push((first, monster));
        // Their points take up room too.
        let size = |monster: u16| 1 + battle::kind_of(monster).points.len();
        let mut taken = size(monster);
        for (i, npc) in self.npcs.iter().enumerate() {
            let d = npc.actor.feet() - center;
            if let Some(monster) = npc.monster
                && i != first
                && !npc.hidden
                && !npc.busy()
                && npc.actor.level == self.player.level
                && d.x * d.x + d.y * d.y <= JOIN_DISTANCE * JOIN_DISTANCE
                && taken + size(monster) <= MAX_ENEMIES
            {
                taken += size(monster);
                let _ = foes.push((i, monster));
            }
        }
        let foe = self.npcs[first].actor.feet();
        let monsters: heapless::Vec<Rectangle, MAX_ENEMIES> = foes
            .iter()
            .map(|&(i, _)| &self.npcs[i].actor)
            .map(|actor| actor.sprite.body().translate(actor.px()))
            .collect();
        // Who only looks on, in grey, where they stand.
        let others: heapless::Vec<Rectangle, { crate::MAX_NPCS }> = (self.npcs.iter())
            .enumerate()
            .filter(|&(i, npc)| npc.present() && foes.iter().all(|&(foe, _)| foe != i))
            .filter(|(_, npc)| !npc.actor.sprite.prop())
            .map(|(_, npc)| npc.actor.sprite.body().translate(npc.actor.px()))
            .collect();
        let party_from = self.spread_out(foe, &monsters, &others);
        // Everyone in view: the camera moves to show the party clear of
        // the windows, the monsters walk to the nearest spot in view.
        let view = self.world_view();
        let party: heapless::Vec<Rectangle, MAX_PARTY> = core::iter::once(&self.player)
            .chain(&self.followers)
            .map(|a| Rectangle::new(a.px(), SPRITE))
            .collect();
        // The menu and messages go at the top or the bottom, away from
        // everyone; the buttons stay in their corner.
        let middle = party
            .iter()
            .chain(&monsters)
            .map(|r| r.center().y)
            .sum::<i32>()
            / (party.len() + monsters.len()) as i32;
        let panel_top = middle - self.camera(view).y > view.height as i32 / 2;
        let windows = battle::windows(view, panel_top);
        let center = self.player.px() + Point::new(8, 8);
        let shows = |sprite: &Rectangle, camera: Point| {
            let on_screen = sprite.translate(-camera);
            let screen = Rectangle::new(Point::zero(), view);
            screen.intersection(&on_screen) == on_screen
                && windows.iter().all(|w| !overlaps(w, &on_screen))
        };
        // The party in view, and as much as can be of the monster touched
        // where it stands (a message may come over it now and then): a
        // boss is too big to walk into view.
        let actor = &self.npcs[first].actor;
        let touched = actor.sprite.body().translate(actor.px());
        let area = |r: Rectangle| r.size.width * r.size.height;
        let hidden = |camera: Point| {
            let on_screen = touched.translate(-camera);
            let seen = Rectangle::new(Point::zero(), view).intersection(&on_screen);
            let covered: u32 = windows[..2]
                .iter()
                .map(|w| area(w.intersection(&seen)))
                .sum();
            area(on_screen) - area(seen) + covered
        };
        // Then room above it for the numbers of its damage.
        let crowded = |camera: Point| (HEADROOM - (touched.top_left.y - camera.y)).max(0);
        self.shift_to = rings(2, CAMERA_REACH)
            .filter(|&shift| {
                let camera = self.camera_at(center + shift, view);
                party.iter().all(|sprite| shows(sprite, camera))
            })
            .min_by_key(|&shift| {
                let camera = self.camera_at(center + shift, view);
                (hidden(camera), crowded(camera))
            })
            .unwrap_or_default();
        let camera = self.camera_at(center + self.shift_to, view);
        let mut taken: heapless::Vec<Rectangle, { MAX_PARTY + MAX_ENEMIES }> =
            party.iter().copied().collect();
        let mut from: heapless::Vec<Point, MAX_ENEMIES> = heapless::Vec::new();
        for &(i, m) in &foes {
            // A mimic, a chest till now, shows what it is.
            if let Sprite::Chest { .. } = self.npcs[i].actor.sprite {
                self.npcs[i].actor.sprite = battle::kind_of(m).sprite;
            }
            let start = self.npcs[i].actor.px();
            let body = self.npcs[i].actor.sprite.body();
            let fits = |at: &Point| {
                let sprite = body.translate(*at);
                shows(&sprite, camera)
                    && taken.iter().all(|t| !overlaps(&t.offset(GAP), &sprite))
                    && self.can_walk(&self.npcs[i].actor, Some(i), start, *at)
            };
            let spots = || rings(4, MONSTER_REACH).map(|d| start + d);
            let clear = |at: &Point| clear(&others, &body.translate(*at));
            let spot = (spots().find(|at| fits(at) && clear(at)))
                .or_else(|| spots().find(fits))
                .unwrap_or(start);
            let _ = taken.push(body.translate(spot));
            // An ambush springs right where it's seen.
            let _ = from.push(if self.npcs[i].lurking { spot } else { start });
            let npc = &mut self.npcs[i].actor;
            npc.pos = spot * actor::SUBPX;
            npc.dir = Dir::towards(spot, self.player.px());
            npc.walk = 0;
        }
        // Everyone turns the way the player faces the monster touched, where
        // it stands now.
        let foe = self.npcs[first].actor.feet();
        let facing = Dir::towards(self.player.feet(), foe);
        let mut spots: heapless::Vec<Point, MAX_PARTY> = heapless::Vec::new();
        for actor in core::iter::once(&mut self.player).chain(self.followers.iter_mut()) {
            actor.dir = facing;
            actor.walk = 0;
            let _ = spots.push(actor.px());
        }
        self.dialogue = None;
        let mut battle = Battle::new(
            &foes,
            &from,
            &self.npcs,
            &self.party,
            &spots,
            &party_from,
            self.rng,
        );
        battle.panel_top = panel_top;
        battle.sparring = matches!(self.fight, Fight::Asking { .. });
        battle.practice = matches!(self.fight, Fight::Asking { practice: true, .. });
        if battle.practice {
            self.before = Some((self.party.clone(), self.inventory));
        }
        battle.cards = self.inventory[assets::CARD_CASE] > 0;
        battle.forage = self.map.forage();
        let learnt = |s: &flute::SongDef| self.flags[usize::from(s.flag)];
        battle.flute = self.inventory[assets::PAN_FLUTE] > 0 && assets::SONGS.iter().any(learnt);
        // A boss brings its own music; it starts with the turns shown.
        let music = foes
            .iter()
            .find_map(|&(_, m)| battle::kind_of(m).music)
            .unwrap_or(assets::BATTLE_MUSIC);
        battle.music = Some(music);
        self.battle = Some(battle);
        for &(i, _) in &foes {
            self.npcs[i].lurking = false;
        }
        self.play(Sfx::Encounter);
    }

    /// The game of cards is over: a card changes hands, unless it was
    /// friendly, and the script that dealt goes on.
    pub(crate) fn end_duel(&mut self, outcome: duel::Outcome) {
        let Some(duel) = self.duel.take() else {
            return;
        };
        if let Ok(hand) = heapless::Vec::from_slice(duel.hand())
            && !duel.hand().is_empty()
        {
            self.hand = hand;
        }
        let who = match self.fight {
            Fight::Cards { who, .. } => save::hash(who.as_bytes()),
            _ => 0,
        };
        // Wins against them, friendly too, as many as cards a win takes:
        // one, or a whole hand for a perfect game.
        let won = outcome.wins();
        if won > 0 {
            match self.wins.iter_mut().find(|p| p.0 == who) {
                Some(p) => p.1 = p.1.saturating_add(won),
                None => {
                    let _ = self.wins.push((who, won));
                }
            }
        }
        // Experience for the cards played, then the cards won and lost:
        // one, or all after a perfect game, as they are.
        // A note for each that went up a level, and how strong it is now.
        for &(id, exp) in duel.gains() {
            let Some(card) = self.cards.all.get_mut(usize::from(id)) else {
                continue;
            };
            let was = card.level();
            card.exp = card.exp.saturating_add(exp);
            if card.level() > was {
                let mut line = battle::Line::new();
                let name = assets::CARDS[usize::from(card.card)].name;
                let (level, strength) = (card.level(), card.strength());
                let _ = write!(line, "{name} card: level {level}, strength {strength}!");
                let _ = self.notes.push_back(Note::Line(line, false, None));
            }
        }
        let (won, mut lost): (
            heapless::Vec<cards::Placed, { cards::HAND }>,
            heapless::Vec<cards::Placed, { cards::HAND }>,
        ) = match outcome {
            duel::Outcome::Won(Some(card)) => {
                (heapless::Vec::from_iter([card]), heapless::Vec::new())
            }
            duel::Outcome::Lost(Some(card)) => {
                (heapless::Vec::new(), heapless::Vec::from_iter([card]))
            }
            duel::Outcome::WonAll => (duel.all_taken().collect(), heapless::Vec::new()),
            duel::Outcome::LostAll => (heapless::Vec::new(), duel.all_taken().collect()),
            _ => Default::default(),
        };
        // Theirs as they were, their arrows and experience; the player's
        // by their places among the player's cards, the last first.
        lost.sort_unstable_by_key(|p| core::cmp::Reverse(p.id));
        for card in &lost {
            if usize::from(card.id) >= self.cards.total() {
                continue;
            }
            let card = self.cards.remove(usize::from(card.id));
            // Full: the oldest the player still has one of goes, so a card
            // there's only one of can be won back.
            if self.taken.is_full() {
                let owned = |t: &(u32, cards::Card)| self.cards.count(usize::from(t.1.card)) > 0;
                let oldest = self.taken.iter().position(owned).unwrap_or(0);
                self.taken.remove(oldest);
            }
            let _ = self.taken.push((who, card));
        }
        for card in won {
            let card = card.kept();
            self.cards.add(card);
            if let Some(i) = self.taken.iter().position(|&t| t == (who, card)) {
                self.taken.remove(i);
            }
            let _ = self
                .notes
                .push_back(Note::Got(Gain::Card(usize::from(card.card)), 1));
        }
        self.fight = Fight::Fought(match outcome {
            duel::Outcome::Won(_) | duel::Outcome::WonAll => Some(true),
            duel::Outcome::Lost(_) | duel::Outcome::LostAll => Some(false),
            _ => None,
        });
        if let Some(track) = self.music {
            let _ = self.audio.push(AudioEvent::Music(track));
        }
    }

    /// Now and then a monster on a map just entered is a rare kind
    /// instead, looking it from afar, at most one a map.
    pub(crate) fn rare_monsters(&mut self) {
        for npc in &mut self.npcs {
            let Some(monster) = npc.monster else {
                continue;
            };
            let Some((rare, chance)) = battle::kind_of(monster).rare else {
                continue;
            };
            if npc::roll(&mut self.rng) % 100 < u32::from(chance) {
                npc.monster = Some(rare);
                npc.actor.sprite = battle::kind_of(rare).sprite;
                break;
            }
        }
    }

    /// Puts `random` monsters on free spots of the map, away from the
    /// player and each other, and not in a way a tile wide, a ladder or a
    /// door, say.
    pub(crate) fn scatter_monsters(&mut self) {
        let size = self.map.size_px() / map::TILE as u32;
        let (width, height) = (size.width, size.height);
        for i in 0..self.npcs.len() {
            if !self.npcs[i].def.random {
                continue;
            }
            for _ in 0..SCATTER_TRIES {
                let tx = npc::roll(&mut self.rng) % width;
                let ty = npc::roll(&mut self.rng) % height;
                let feet = map::feet_on(Point::new(tx as i32, ty as i32));
                let mut moved = Npc::new(self.npcs[i].def, &self.map);
                moved.place(feet, &self.map);
                let area = moved.actor.hitbox();
                let near = (feet - self.player.feet()).abs();
                let level = moved.actor.level;
                let wall = |x: i32, y: i32| {
                    let beside = area.translate(Point::new(x, y) * map::TILE);
                    self.map.is_blocked(&beside, level)
                };
                let narrow = wall(-1, 0) && wall(1, 0) || wall(0, -1) && wall(0, 1);
                let free = !wall(0, 0)
                    && !narrow
                    && !self.map.poison(feet)
                    && near.x.max(near.y) >= SCATTER_AWAY
                    && !(0..self.npcs.len())
                        .any(|j| j != i && overlaps(&self.npcs[j].actor.hitbox(), &area));
                if free {
                    self.npcs[i].place(feet, &self.map);
                    break;
                }
            }
        }
    }

    /// A battle going on: its tick, whoever it summoned, and its end.
    pub(crate) fn update_battle(&mut self, input: Buttons, pressed: Buttons) {
        let Some(battle) = &mut self.battle else {
            return;
        };
        // Any button cuts the cheer short, so holding a way walks off.
        if input.any() {
            battle.hurry();
        }
        battle.has_runes = self.inventory[assets::RUNES] > 0;
        battle.found = self.found;
        // Nothing goes on while a monster's scroll is read.
        if battle.read(pressed) {
            return;
        }
        let (outcome, sound) = battle.update(
            pressed,
            &mut self.party,
            &mut self.inventory,
            &mut self.cards,
            &mut self.gold,
            &mut self.npcs,
        );
        self.found = battle.found;
        // A mimic beaten is a chest again, still and shut.
        for i in battle.beaten() {
            if self.npcs[i].def.chest.is_some() {
                self.npcs[i].actor.sprite = Sprite::Chest { open: false };
            }
        }
        // Monsters summoned: NPCs like whoever summoned them, beside
        // them, gone again when it's over.
        for summon in battle.take_summons() {
            let mut npc = self.npcs[summon.npc].clone();
            npc.actor.pos += summon.offset * SUBPX;
            npc.actor.sprite = summon.sprite;
            // A point, where the map has it.
            let at = (summon.point).and_then(|(kind, _)| self.map.stand(kind));
            if let Some(at) = at {
                npc.actor.pos += (at - npc.actor.px()) * SUBPX;
            }
            (npc.hidden, npc.gone, npc.beaten, npc.lurking) = (false, false, false, false);
            if self.npcs.push(npc).is_ok() {
                battle.join(self.npcs.len() - 1, &summon, &self.npcs, &self.party);
            }
        }
        if outcome != Outcome::Fighting
            && let Some(first) = battle.summoned_from
        {
            self.npcs.truncate(first);
        }
        let fleeing = battle.fleeing();
        let fluting = battle.fluting();
        // What fallen monsters left, in the bag already: a note each,
        // unless it was won, when the "Got" line named it all.
        if outcome != Outcome::Fighting {
            for (gain, n) in core::mem::take(&mut battle.drops) {
                let _ = self.notes.push_back(Note::Got(gain, n));
            }
        }
        // And what winning brought, said in notes while they walk off.
        if outcome == Outcome::Won {
            for (line, long, gain) in battle.take_results() {
                let _ = self
                    .notes
                    .push_back(Note::Line(line, long, gain.map(Opens::Gain)));
            }
        }
        let events: heapless::Vec<&'static str, 4> = battle.events().iter().copied().collect();
        // Who got away in smoke stays gone.
        let gone: heapless::Vec<usize, { battle::MAX_ENEMIES }> = battle.retreated().collect();
        if let Some(track) = battle.take_music() {
            let _ = self.audio.push(AudioEvent::Music(track));
        }
        if let Some(sfx) = sound {
            self.play(sfx);
        }
        if fleeing {
            self.retreat();
        }
        if fluting {
            self.flute_up(flute::Flute::battle());
        }
        if outcome != Outcome::Fighting {
            self.end_battle(outcome, &events, &gone);
        }
    }

    /// The battle's over: back to the map, or to a save if it's lost, and
    /// what it set off, `events`. Who's `gone` in smoke stays gone.
    fn end_battle(&mut self, outcome: Outcome, events: &[&'static str], gone: &[usize]) {
        self.battle = None;
        self.shift_to = Point::zero();
        // Only practice: who fought is as they were before, and the bag too.
        if let Some(before) = self.before.take() {
            (self.party, self.inventory) = before;
        }
        self.bring_back();
        // A script's fight: whoever it was stays, and losing isn't
        // the end, unless it's deadly.
        let scripted = matches!(self.fight, Fight::Asking { deadly: false, .. });
        if let Fight::Asking { npc, .. } = self.fight {
            self.fight = Fight::Fought(match outcome {
                Outcome::Won => Some(true),
                Outcome::Lost => Some(false),
                _ => None,
            });
            for (i, foe) in self.npcs.iter_mut().enumerate() {
                if foe.def.name == npc && !gone.contains(&i) {
                    foe.hidden = false;
                }
            }
            if outcome == Outcome::Lost {
                for stats in self.party.iter_mut() {
                    stats.hp = stats.hp.max(1);
                }
            }
        }
        match outcome {
            // Lost: the load screen, to go on from a save.
            Outcome::Lost if !scripted => self.slots = Some(Slots::load(&self.saves)),
            _ => {
                if matches!(outcome, Outcome::Fled | Outcome::Ended) {
                    self.encounter_cooldown = 2 * TICKS_PER_SECOND as u16;
                }
                // What the monsters set off, for whoever's waiting
                // for it.
                for event in events {
                    for npc in self.npcs.iter_mut() {
                        npc.trigger(event);
                    }
                }
                // Beaten monsters with a `defeated` flag stay gone,
                // or with an `away` one till tomorrow.
                if outcome == Outcome::Won {
                    for npc in self.npcs.iter().filter(|npc| npc.hidden) {
                        for flag in [npc.def.defeated, npc.def.away].into_iter().flatten() {
                            self.flags[usize::from(flag)] = true;
                        }
                    }
                    self.maybe_cleared();
                }
                if let Some(track) = self.music {
                    let _ = self.audio.push(AudioEvent::Music(track));
                }
            }
        }
    }

    /// With the last monster on the map just beaten, tells everyone there:
    /// `(on event cleared …)`.
    fn maybe_cleared(&mut self) {
        let left = |npc: &Npc| npc.monster.is_some() && (npc.present() || npc.lurking);
        if !self.npcs.iter().any(left) {
            for npc in self.npcs.iter_mut() {
                npc.trigger(defs::CLEARED);
            }
        }
    }

    /// A game of cards going on.
    pub(crate) fn update_duel(&mut self, pressed: Buttons) {
        let Some(duel) = &mut self.duel else { return };
        let (outcome, sound) = duel.update(pressed, &self.cards);
        if let Some(sfx) = sound {
            self.play(sfx);
        }
        if outcome != duel::Outcome::Playing {
            self.end_duel(outcome);
        }
    }

    /// A game of liar's dice going on; over, whoever's across the table
    /// plays a level better if the player won, worse if not.
    pub(crate) fn update_dice(&mut self, pressed: Buttons) {
        let Some(dice) = &mut self.dice else { return };
        let (won, sound) = dice.update(pressed, &mut self.rng);
        if let Some(sfx) = sound {
            self.play(sfx);
        }
        let (Some(won), Fight::Dice { levels, .. }) = (won, self.fight) else {
            return;
        };
        let best = levels.len() as u8 - 1;
        self.dice_level = match won {
            true => (self.dice_level + 1).min(best),
            false => self.dice_level.min(best).saturating_sub(1),
        };
        self.dice = None;
        self.fight = Fight::Fought(Some(won));
    }

    /// Deals the cards a script asked for: the opponent's hand from their
    /// deck and what they won before.
    pub(crate) fn deal(&mut self) {
        let Fight::Cards {
            who,
            deck,
            skill,
            rules,
        } = self.fight
        else {
            return;
        };
        let key = save::hash(who.as_bytes());
        let won: heapless::Vec<cards::Card, { duel::TAKEN }> = self
            .taken
            .iter()
            .filter(|t| t.0 == key)
            .map(|&(_, card)| card)
            .collect();
        let (cards, hand) = (&self.cards, &self.hand);
        let wins = self.wins.iter().find(|p| p.0 == key).map_or(0, |p| p.1);
        let (skill, most) = skill;
        let duel = Duel::new(
            deck,
            &won,
            (skill, most, wins),
            rules,
            cards,
            hand,
            self.rng,
        );
        self.duel = Some(duel);
        self.play(Sfx::Open);
        let _ = self.audio.push(AudioEvent::Music(assets::CARD_MUSIC));
    }
}
