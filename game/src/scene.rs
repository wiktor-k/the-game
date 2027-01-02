//! Drawing the map and all that's over it.

use core::fmt::Write;

use defs::MAX_NPCS;
use embedded_graphics::{
    mono_font::MonoTextStyleBuilder, mono_font::ascii::FONT_6X10, pixelcolor::Rgb565, prelude::*,
    primitives::Rectangle, text::Baseline, text::Text,
};

use crate::{
    Game, HOLD_TICKS, Note, REVEAL, SCALES, SCAN_RAMP, TICKS_PER_SECOND, TRANSITION,
    actor::{self, Actor, Dir, Sprite, overlaps},
    assets,
    battle::{self, Fighter, Pose},
    birds::Bird,
    dark,
    dialogue::LOOK,
    field::Peek,
    fishing::{self, Fishing},
    flow, flute,
    items::{Gain, MAX_PARTY, Slot, Stats},
    line_room,
    mirror::{self, Behind, Glass, Water},
    npc::{self, Npc},
    poison::{self, Wading},
    rich,
    scaled::{self, Cast, Dim, GRAY_FULL, Gray, SHADOW_SIZE, SWAY_MAX, Scaled, Shade, Wave},
    spell_fx, ui, weather,
};

impl Game {
    /// Who has a bubble over them, and which: nobody with a number in one,
    /// as that's what matters.
    pub(crate) fn emoting(&self) -> impl Iterator<Item = (npc::Bubbler, u8)> + '_ {
        let numbered = self.bubble.map(|(who, ..)| who);
        let emotes = self.emotes.iter().map(|&(who, emote, _)| (who, emote));
        emotes.filter(move |&(who, _)| Some(who) != numbered)
    }
}

/// A boss seen doing something, `shown` by its frames of that, in place of
/// its own: they're as tall.
fn look_like(shown: &mut Actor, look: &battle::Look, kind: &battle::MonsterDef) {
    if let Some((act, frame)) = look.act
        && let Some(sheet) = kind.frames(act)
    {
        (shown.sprite, shown.walk) = (Sprite::Big(sheet), frame * 8);
    }
}

/// The top of a head, where a bubble's tail points, from the top left of
/// its sprite.
pub(crate) const CROWN: Point = Point::new(8, -1);
/// Height the slot screen needs, in game pixels.
const SLOTS_HEIGHT: u32 = 120;
const SCALE_LABELS: [&str; 3] = ["1x", "2x", "3x"];
const HOLD_RISE: u16 = 12;
const HOLD_BLINK: u16 = 24;
/// How high banks are above the water, in pixels.
pub(crate) const BANK: i32 = 7;
/// How someone on the map is drawn: as they are, as the water shows them, or
/// as a mirror behind them does, from their other side.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Seen {
    Plain,
    Water,
    Glass,
}

/// Those on the map to draw, and who each is in a battle.
pub(crate) type Actors<'a> = heapless::Vec<(&'a Actor, Option<Fighter>), { MAX_NPCS + MAX_PARTY }>;
const HEAD: u32 = 9;
/// Around maps smaller than the screen, the dark of the interior tilesets.
const BACKDROP: Rgb565 = Rgb565::new(20 >> 3, 27 >> 2, 27 >> 3);

/// How far the screen is off to a side, shaking for `ticks` more.
pub(crate) fn shaken(ticks: u16) -> i32 {
    match ticks {
        0 => 0,
        t if (t / 2).is_multiple_of(2) => 2,
        _ => -2,
    }
}

impl Game {
    /// Where the shadow under `actor` goes, and on which level: under
    /// everyone who walks, not the leader in bed.
    pub(crate) fn shadow(&self, actor: &Actor, fighter: Option<Fighter>) -> Option<(Point, u8)> {
        // Its middle on the row of the feet.
        let feet = match actor.sprite {
            Sprite::Character(_) if actor.sprite.size() == 16 => 15,
            Sprite::Animal(_, feet) => i32::from(feet),
            _ => return None,
        };
        if fighter == Some(Fighter::Party(0)) && self.in_bed() || self.wades(actor) {
            return None;
        }
        // In a battle, under them as they step in, lunge and run.
        let offset = match (&self.battle, fighter) {
            (Some(battle), Some(fighter)) => {
                let look = battle.look(fighter, &self.party);
                if !look.visible {
                    return None;
                }
                look.offset
            }
            _ => Point::zero(),
        };
        let half = SHADOW_SIZE.height as i32 / 2;
        Some((
            actor.px() + offset + Point::new(2, feet - half),
            actor.level,
        ))
    }

    /// The row the water mirrors `actor` in at `time_ms`, if there's any
    /// where they'd show: as far under their feet as they stand above it.
    /// Right by the edge it's closer, for their feet to meet those of the
    /// reflection there. Behind falling water they don't show.
    pub(crate) fn waterline(
        &self,
        actor: &Actor,
        fighter: Option<Fighter>,
        time_ms: u32,
    ) -> Option<i32> {
        if self.map.clear(actor.feet(), time_ms).is_some() {
            return None;
        }
        let feet = match self.shadow(actor, fighter) {
            Some((at, _)) => at.y + SHADOW_SIZE.height as i32 / 2 + 1,
            None => actor.px().y + 16,
        };
        let bounds = actor.bounds_at(actor.px());
        let below = Rectangle::new(
            Point::new(bounds.top_left.x, feet),
            bounds.size + Size::new(0, 2 * BANK as u32),
        );
        if !self.map.water_in(&below) {
            return None;
        }
        let shows = |y| self.map.water(Point::new(bounds.center().x, y), time_ms);
        let edge = (0..2 * BANK).find(|&down| shows(feet + down).is_some());
        Some(feet + edge.map_or(BANK, |down| down / 2))
    }

    /// How high `actor` is off the ground in a hop, see [`npc::Op::Hop`].
    pub(crate) fn hopping(&self, actor: &Actor) -> i32 {
        let hop = self
            .hops
            .iter()
            .find(|&&(who, _)| self.bubbling(who).is_some_and(|a| core::ptr::eq(a, actor)));
        hop.map_or(0, |&(_, t)| crate::hop(t.into()))
    }

    /// Who's meant, if they're there.
    fn bubbling(&self, who: npc::Bubbler) -> Option<&Actor> {
        match who {
            npc::Bubbler::Npc(i) => self.npcs.get(i).filter(|n| n.present()).map(|n| &n.actor),
            npc::Bubbler::Member(c) => (self.party.iter())
                .position(|s| s.character == c)
                .and_then(|k| core::iter::once(&self.player).chain(&self.followers).nth(k)),
        }
    }

    /// Draws someone on the map as they're `seen`; in a battle as the battle
    /// says: stepping in, blinking, in a pose.
    fn draw_actor<D: DrawTarget<Color = Rgb565>>(
        &self,
        d: &mut D,
        actor: &Actor,
        fighter: Option<Fighter>,
        seen: Seen,
    ) -> Result<(), D::Error> {
        let mut shown = *actor;
        let turned = |dir: Dir| match seen {
            Seen::Glass => dir.mirrored(),
            _ => dir,
        };
        shown.dir = turned(actor.dir);
        let npc = self.npcs.iter().find(|n| core::ptr::eq(&n.actor, actor));
        if seen != Seen::Plain
            && let Some(sprite) = npc.and_then(|n| n.def.reflection)
        {
            shown.sprite = sprite;
        }
        if fighter == Some(Fighter::Party(0))
            && self.in_bed()
            && let Sprite::Character(sheet) = actor.sprite
        {
            let head = Rectangle::new(Point::zero(), Size::new(16, HEAD));
            return sheet.draw(d, head, actor.px());
        }
        // Holding up a catch, or an item just got; casting a spell.
        let held = fighter == Some(Fighter::Party(0))
            && (self.fishing.as_ref().is_some_and(Fishing::holding_up) || self.holding.is_some());
        let casting = |m| matches!(self.spell_fx, Some((.., caster)) if caster == m);
        if let Some(Fighter::Party(m)) = fighter
            && self.battle.is_none()
            && (held || casting(m))
        {
            let poses = &assets::CHARACTERS[usize::from(self.party[m].character)].poses;
            return poses.cheer.draw_tile(d, (0, 0), actor.px());
        }
        // Jumping over a gap.
        if let (None, Some(Fighter::Party(m))) = (&self.battle, fighter)
            && let Some(lift) = self.airborne(actor)
        {
            let poses = &assets::CHARACTERS[usize::from(self.party[m].character)].poses;
            let column = match shown.dir {
                Dir::Down => 0,
                Dir::Up => 1,
                Dir::Left => 2,
                Dir::Right => 3,
            };
            return poses
                .jump
                .draw_tile(d, (column, 0), actor.px() - Point::new(0, lift));
        }
        // Striking a pose a script asked for.
        if let (None, Some(pose), Some(Fighter::Party(m))) = (&self.battle, self.pose, fighter) {
            return Self::draw_member(d, &shown, pose, &self.party[m]);
        }
        let (Some(battle), Some(fighter)) = (&self.battle, fighter) else {
            // Bosses breathe even standing still; dots glint, not all at
            // the same time.
            if let Sprite::Big(_) | Sprite::Dot = shown.sprite {
                let at = shown.px();
                shown.walk = self.tick + 1 + (at.x * 7 + at.y * 3) as u32;
                return shown.draw(d);
            }
            // A tile's own animation plays, as it does on the map.
            if let Sprite::Tile(_) | Sprite::Tall(_) = shown.sprite {
                shown.walk = self.tick;
            }
            // A monster dancing hops, one eating nibbles.
            let lift = match npc.and_then(|n| n.idle) {
                Some(npc::Idle::Dance) if (self.tick / 6).is_multiple_of(2) => 2,
                Some(npc::Idle::Eat) if (self.tick / 10).is_multiple_of(2) => -1,
                _ => 0,
            };
            shown.pos.y -= (lift + self.hopping(actor)) * actor::SUBPX;
            let turned = match fighter {
                Some(Fighter::Party(m)) => self.poison.turned(m),
                _ => 0,
            };
            let wades = self.wades(&shown);
            return shown.draw(&mut Wading::new(d, &shown, (wades, turned), self.tick)?);
        };
        let look = battle.look(fighter, &self.party);
        if !look.visible {
            return Ok(());
        }
        shown.pos += (look.offset - Point::new(0, look.hop)) * actor::SUBPX;
        shown.dir = turned(look.face.unwrap_or(actor.dir));
        if look.walk > 0 {
            shown.walk = look.walk;
        }
        let wades = look.hop == 0 && self.wades(&shown);
        let d = &mut Wading::new(d, &shown, (wades, 0), self.tick)?;
        let m = match fighter {
            Fighter::Party(m) => m,
            Fighter::Enemy(e) => {
                // Monsters fidget while they wait; a status blinks a ring
                // around them.
                shown.walk = self.tick / 2 + 1;
                look_like(&mut shown, &look, battle.foe(e));
                if let Some(color) = battle.ring(Fighter::Enemy(e)) {
                    let area = shown.bounds_at(shown.px()).offset(1);
                    scaled::ring(d, area, color, None, |mask| shown.draw(mask))?;
                }
                return shown.draw(d);
            }
        };
        // Whoever fights, or sits it out.
        let Some(member) = self.everyone().nth(m) else {
            return Ok(());
        };
        // A monster called: as itself, fidgeting.
        if let Some(kind) = member.monster() {
            shown.sprite = kind.sprite;
            shown.walk = self.tick / 2 + 1;
            look_like(&mut shown, &look, kind);
        }
        // Afterimages, dashing, every other tick.
        if self.tick.is_multiple_of(2) {
            for offset in look.trail.into_iter().flatten() {
                let mut ghost = shown;
                ghost.pos = actor.pos + offset * actor::SUBPX;
                Self::draw_member(d, &ghost, look.pose, member)?;
            }
        }
        // A dish's boost, or a status, blinks a ring around them.
        if let Some(color) = battle.ring(Fighter::Party(m)) {
            let area = shown.bounds_at(shown.px()).offset(1);
            scaled::ring(d, area, color, None, |mask| {
                Self::draw_member(mask, &shown, look.pose, member)
            })?;
        }
        Self::draw_member(d, &shown, look.pose, member)
    }

    /// Party member `member` in battle, as `shown`, in `pose`.
    fn draw_member<D: DrawTarget<Color = Rgb565>>(
        d: &mut D,
        shown: &Actor,
        pose: Pose,
        member: &Stats,
    ) -> Result<(), D::Error> {
        // Monsters have no poses.
        if member.called.is_some() {
            return shown.draw(d);
        }
        let poses = &assets::CHARACTERS[usize::from(member.character)].poses;
        let (column, hand) = match shown.dir {
            Dir::Down => (0, Point::new(13, 12)),
            Dir::Up => (1, Point::new(4, 1)),
            Dir::Left => (2, Point::new(1, 11)),
            Dir::Right => (3, Point::new(14, 11)),
        };
        match pose {
            Pose::Stand => shown.draw(d),
            Pose::Raise => {
                // The weapon up over the shoulder, behind them unless they
                // face away.
                let up = match shown.dir {
                    Dir::Down | Dir::Left => Point::new(13, 3),
                    Dir::Up | Dir::Right => Point::new(3, 3),
                };
                if shown.dir != Dir::Up {
                    Self::draw_held(d, member, 1, shown.px() + up)?;
                }
                shown.draw(d)?;
                if shown.dir == Dir::Up {
                    Self::draw_held(d, member, 1, shown.px() + up)?;
                }
                Ok(())
            }
            Pose::Attack => {
                // The weapon out of the hand, behind them when facing away.
                if shown.dir == Dir::Up {
                    Self::draw_held(d, member, column, shown.px() + hand)?;
                }
                poses.attack.draw_tile(d, (column, 0), shown.px())?;
                if shown.dir != Dir::Up {
                    Self::draw_held(d, member, column, shown.px() + hand)?;
                }
                Ok(())
            }
            Pose::Down => poses.down.draw_tile(d, (0, 0), shown.px()),
            Pose::Cheer => poses.cheer.draw_tile(d, (0, 0), shown.px()),
        }
    }

    /// `member`'s weapon, if it's one to see, its middle at `at`, pointing
    /// down, up, left or right by `column`.
    fn draw_held<D: DrawTarget<Color = Rgb565>>(
        d: &mut D,
        member: &Stats,
        column: i32,
        at: Point,
    ) -> Result<(), D::Error> {
        let worn = member.worn(Slot::Weapon);
        let Some(sheet) = worn.and_then(|w| assets::ITEMS[w].in_hand) else {
            return Ok(());
        };
        let frame = sheet.size().height as i32;
        let src = Rectangle::new(
            Point::new(column * frame, 0),
            Size::new(frame as u32, frame as u32),
        );
        sheet.draw(d, src, at - Point::new(frame / 2, frame / 2))
    }

    /// Who goes under what's drawn over them, ordered by level and from the
    /// back, and who stands in front of it all, from the back.
    pub(crate) fn layered<'a>(&self, actors: Actors<'a>) -> (Actors<'a>, Actors<'a>) {
        let (mut under, mut front): (Actors, Actors) =
            actors.into_iter().partition(|(a, _)| self.stands_under(a));
        // Whoever stands behind someone gone under, overlapping them, goes
        // under too, to stay behind them: a chest behind a follower whose
        // feet are under a bush.
        let bounds = |a: &Actor| a.bounds_at(a.px());
        while let Some(i) = front.iter().position(|(a, _)| {
            under
                .iter()
                .any(|(b, _)| a.feet().y < b.feet().y && overlaps(&bounds(a), &bounds(b)))
        }) {
            let _ = under.push(front.swap_remove(i));
        }
        // On one spot, as they come out of somewhere, the leader's on top,
        // then whoever's next: the way they'll walk off.
        let rank = |who: &Option<Fighter>| match who {
            Some(Fighter::Party(i)) => MAX_PARTY - i,
            _ => 0,
        };
        under.sort_unstable_by_key(|(a, who)| (a.level, a.feet().y, rank(who)));
        front.sort_unstable_by_key(|(a, who)| (a.feet().y, a.level, rank(who)));
        (under, front)
    }

    /// Draws a shadow on the ground of `level`: the ground again, darker,
    /// and what lies flat on it, under what stands there.
    fn draw_cast<D: DrawTarget<Color = Rgb565>>(
        &self,
        d: &mut D,
        cast: &Cast,
        level: usize,
        time_ms: u32,
    ) -> Result<(), D::Error> {
        let mut shade = Shade {
            inner: d,
            at: cast.at,
            shape: cast.shape,
            light: cast.light,
            dark: true,
            around: false,
        };
        let area = Rectangle::new(cast.at, cast.size);
        self.map
            .draw_shadow(&mut shade, 0..=level, &area, time_ms)?;
        let flat = (self.npcs.iter())
            .filter(|npc| npc.present() && npc.flat() && usize::from(npc.actor.level) == level);
        for npc in flat {
            npc.actor.draw(&mut shade)?;
        }
        Ok(())
    }

    /// Whether `actor` goes under something drawn over it: a higher level,
    /// like a bridge over the road, wherever they overlap, so it doesn't
    /// pop from over the bridge to under it; or a tree top at its feet, as
    /// far as it's wide, so it doesn't pop either as it goes under from the
    /// side, and whoever stands in front of the tree isn't cut by it.
    pub(crate) fn stands_under(&self, actor: &Actor) -> bool {
        let body = actor.bounds_at(actor.px());
        let at_feet = Rectangle::new(
            Point::new(body.top_left.x, actor.feet().y),
            Size::new(body.size.width, 1),
        );
        self.map.is_under_level(&body, actor.level) || self.map.is_under_above(&at_feet)
    }

    /// `menu`, with all it has to show.
    fn draw_menu<D: DrawTarget<Color = Rgb565>>(
        &self,
        screen: &mut Scaled<D>,
        menu: &crate::menu::Menu,
    ) -> Result<(), D::Error> {
        let gold = match self.shop {
            Some(npc::Shop::Scales(..)) => u32::from(self.inventory[assets::SCALE]),
            _ => self.gold,
        };
        let (bag, along) = (&self.inventory, self.along());
        menu.draw(screen, bag, &self.cards, &along, gold, &self.saves)?;
        menu.draw_hints(screen, bag, &along)
    }

    pub fn draw<D: DrawTarget<Color = Rgb565>>(&self, target: &mut D) -> Result<(), D::Error> {
        ui::CLOCK.store(self.tick, core::sync::atomic::Ordering::Relaxed);
        if let Some(slots) = &self.slots {
            // Big enough for the slots, at most as big as the game.
            let fits = (target.bounding_box().size.height / SLOTS_HEIGHT).max(1);
            let mut screen = Scaled::new(target, SCALES[self.scale].min(fits));
            return slots.draw_screen(&mut screen, &self.saves);
        }
        if let Some(title) = &self.title {
            let ms = (u64::from(self.tick) * 1000 / u64::from(TICKS_PER_SECOND)) as u32;
            // In the scene's light: a script can fade it out.
            let mut dim = Dim {
                inner: target,
                light: self.light(),
            };
            title.draw_cube(&mut dim, ms)?;
            let mut screen = Scaled::new(target, SCALES[self.scale]);
            return match &self.dialogue {
                Some(dialogue) => dialogue.draw(&mut screen, false, self.tick, &LOOK),
                None if self.npcs.iter().any(Npc::busy) => Ok(()),
                None => title.draw_menu(&mut screen),
            };
        }
        if let Some(duel) = &self.duel {
            // As big as fits, in the middle.
            let size = target.bounding_box().size;
            let mut screen = Scaled::new(target, (size.width.min(size.height) / 120).max(1));
            let size = screen.size();
            ui::backdrop(&mut screen, &Rectangle::new(Point::zero(), size))?;
            let middle = Point::new(size.width as i32 - 120, size.height as i32 - 120) / 2;
            return duel.draw(&mut screen.translated(middle), &self.cards);
        }
        let scale = SCALES[self.scale];
        if self.skip.on {
            return self.draw_skipping(&mut Scaled::new(target, scale));
        }
        let size = target.bounding_box().size;
        // As big as fits, for a table over the map.
        let table_scale = (size.width.min(size.height) / 120).max(1);
        let mut dim = Dim {
            inner: target,
            // Darker under the menu, or the Cards; and behind a table with
            // dice, as it comes up.
            light: match &self.dice {
                Some(dice) => (8 - dice.up() as u8 / 16).min(self.light()),
                None if self.menu.is_some()
                    || self.under.is_some()
                    || self.give.is_some()
                    || self.teaching.is_some()
                    || self.listing.is_some() =>
                {
                    ui::POPUP_LIGHT.min(self.light())
                }
                None => match &self.choosing {
                    Some(choosing) => choosing.light().min(self.light()),
                    None => self.hushed().min(self.light()),
                },
            },
        };
        let mut screen = Scaled::new(&mut dim, self.world_scale());
        let size = screen.size();
        let view = Rectangle::new(self.camera(size), size);
        let time_ms = (u64::from(self.tick) * 1000 / u64::from(TICKS_PER_SECOND)) as u32;
        let map_size = self.map.size_px();
        if map_size.width < size.width || map_size.height < size.height {
            screen.clear(BACKDROP)?;
        }

        // Each level, then the characters on it, from the back to the front.
        // The player walks on a bridge of its own level and under higher ones.
        // Everyone, with who they are in a battle.
        let mut actors: Actors = heapless::Vec::new();
        // Out of sight in what they ride; the others while the leader sleeps. And
        // who's choosing who walks along has them over the dark.
        let riding = self.riding().is_some();
        let choosing = self.choosing.as_ref();
        if !riding && choosing.is_none() {
            let _ = actors.push((&self.player, Some(Fighter::Party(0))));
        }
        for (i, follower) in self.followers.iter().enumerate() {
            if self.sleep.is_none() && !riding && choosing.is_none() {
                let _ = actors.push((follower, Some(Fighter::Party(i + 1))));
            }
        }
        for (i, npc) in self
            .npcs
            .iter()
            .enumerate()
            .filter(|(_, npc)| npc.present() && !npc.flat())
            .filter(|&(i, _)| choosing.is_none_or(|choosing| choosing.from != Some(i)))
        {
            let enemy = self
                .battle
                .as_ref()
                .and_then(|b| b.enemy_of(i))
                .map(Fighter::Enemy);
            let _ = actors.push((&npc.actor, enemy));
        }
        let (under, front) = self.layered(actors);
        let shadows: heapless::Vec<(Point, u8), { MAX_NPCS + MAX_PARTY }> = under
            .iter()
            .chain(&front)
            .filter_map(|&(actor, fighter)| self.shadow(actor, fighter))
            .collect();
        // Whoever's by the water, and the row they're mirrored in.
        let in_water: heapless::Vec<_, { MAX_NPCS + MAX_PARTY }> = (under.iter())
            .chain(&front)
            .filter_map(|&(actor, fighter)| {
                Some((actor, fighter, self.waterline(actor, fighter, time_ms)?))
            })
            .collect();
        // And before a mirror, how far up they show in it: from the farthest
        // behind the glass, who's the farthest before it.
        let in_glass: heapless::Vec<_, { MAX_NPCS + MAX_PARTY }> = (under.iter())
            .chain(&front)
            .rev()
            .filter_map(|&(actor, fighter)| {
                let mut mirrors = self.map.mirrors().iter();
                mirrors.find_map(|&area| Some((actor, fighter, area, mirror::up(&area, actor)?)))
            })
            .collect();
        // In a battle every fighter glows in the dark, where they stand.
        let glowing: heapless::Vec<(Point, i32), { dark::MAX_LIGHTS }> = (under.iter())
            .chain(&front)
            .filter(|&&(_, fighter)| self.dark() && self.battle.is_some() && fighter.is_some())
            .map(|&(actor, _)| {
                let bounds = actor.bounds_at(actor.px());
                (bounds.center(), bounds.size.width as i32)
            })
            .take(dark::MAX_LIGHTS)
            .collect();
        // Whoever may be behind something clear, like falling water.
        let behind = match self.map.has_clear() {
            true => under.clone(),
            false => Actors::new(),
        };
        let mut actors = under.into_iter().peekable();
        let mut moved = screen.translated(-view.top_left);
        // Black away from the lights, in the dark.
        let torches = self.map.torches();
        // Lanterns carried about the map; put away in a battle.
        let mut carried = dark::Lights::new();
        for (n, npc) in self.npcs.iter().enumerate() {
            let near = view.offset(i32::from(npc.def.glows) + 16);
            let at = npc.actor.feet() - Point::new(0, 6);
            if npc.def.glows > 0 && npc.present() && self.battle.is_none() && near.contains(at) {
                let _ = carried.push(dark::Light::own(npc.def, at, n, time_ms));
            }
        }
        let leader = self.dark().then(|| self.player.feet() - Point::new(0, 6));
        let lights = dark::lights(
            torches,
            &view,
            leader,
            self.lantern(),
            glowing.into_iter(),
            &carried,
            time_ms,
        );
        let mut moved = dark::Dark {
            inner: &mut moved,
            dark: dark::shade(self.darkness()),
            patches: &dark::near(self.map.data().patches, &view),
            lights: &lights,
        };
        // Swaying outside what Scan★ reveals, then grey but for what it
        // reveals, as its look comes in.
        let (at, scan) = (self.scan.0, i32::from(self.scan.1));
        let ramp = i32::from(SCAN_RAMP);
        let still = core::cell::Cell::new((scan > 0).then_some((at, REVEAL)));
        let mut waved = Wave {
            inner: &mut moved,
            still: &still,
            tick: self.tick,
            most: (scan.min(ramp) * SWAY_MAX + ramp - 1) / ramp,
        };
        let grey_all = ((scan - ramp).max(0) * i32::from(GRAY_FULL) / ramp) as u8;
        let grey = core::cell::Cell::new(grey_all);
        let mut greyed = Gray {
            inner: &mut waved,
            on: &grey,
        };
        // In colour: what's secret, and a battle's secret points.
        let point = |i: usize| self.battle.as_ref().is_some_and(|b| b.secret_npc(i));
        let secret = |actor: &Actor| {
            (self.npcs.iter().enumerate())
                .any(|(i, npc)| (npc.def.secret || point(i)) && core::ptr::eq(&npc.actor, actor))
        };
        // Grey: who only looks on in a battle; props are as they were.
        let fights = |fighter: Option<Fighter>| match fighter {
            Some(Fighter::Party(i)) => i < self.party.len(),
            fighter => fighter.is_some(),
        };
        let colour = |actor: &Actor, fighter: Option<Fighter>| {
            grey.set(match () {
                _ if secret(actor) => 0,
                _ if self.battle.is_some() && !fights(fighter) && !actor.sprite.prop() => GRAY_FULL,
                _ => grey_all,
            })
        };
        // Darker under clouds and in the rain.
        let mut world = weather::Shaded {
            inner: &mut greyed,
            weather: &self.weather,
            carried: &carried,
            wash: self.battle.as_ref().and_then(|battle| battle.wash()),
        };
        let birds = self.birds.iter().filter(|_| self.battle.is_none());
        for level in 0..self.map.level_count() {
            self.map
                .draw_levels(&mut world, level..=level, &view, time_ms)?;
            // Reflections in the water on it, and in mirrors.
            for &(actor, fighter, line) in in_water.iter().filter(|_| level == 0) {
                let mut water = Water {
                    inner: &mut world,
                    map: &self.map,
                    line,
                    time_ms,
                };
                colour(actor, fighter);
                self.draw_actor(&mut water, actor, fighter, Seen::Water)?;
            }
            for &(actor, fighter, area, up) in in_glass.iter().filter(|_| level == 0) {
                let mut glass = Glass {
                    inner: &mut world,
                    map: &self.map,
                    area,
                    up,
                };
                colour(actor, fighter);
                self.draw_actor(&mut glass, actor, fighter, Seen::Glass)?;
            }
            grey.set(grey_all);
            // What lies flat on it, like ice, is part of the ground.
            let flat = self
                .npcs
                .iter()
                .filter(|npc| npc.present() && npc.flat() && usize::from(npc.actor.level) == level);
            for npc in flat {
                npc.actor.draw(&mut world)?;
            }
            self.prints.draw(&mut world, level)?;
            if level == 0 {
                poison::draw_bubbles(&mut world, &self.map, &view, self.tick)?;
                flow::draw_leaves(&mut world, self.map.flows(), time_ms)?;
                for (n, &at) in torches.iter().enumerate() {
                    dark::draw_torch(&mut world, at, n, time_ms)?;
                }
                // Fish in the water: the water again, darker, through their
                // shapes; under ice, the ice over them.
                for (at, size, shape) in self.pond.shadows() {
                    let cast = Cast {
                        at,
                        size,
                        shape: &shape,
                        light: fishing::SHADOW_LIGHT,
                    };
                    self.draw_cast(&mut world, &cast, level, time_ms)?;
                }
            }
            // Shadows on it, under everyone: the ground again, darker, and
            // what stands on it over them.
            for &(at, _) in shadows.iter().filter(|&&(_, l)| usize::from(l) == level) {
                let cast = Cast {
                    at,
                    size: SHADOW_SIZE,
                    shape: &scaled::SHADOW,
                    light: scaled::SHADOW_LIGHT,
                };
                self.draw_cast(&mut world, &cast, level, time_ms)?;
            }
            // Birds' shadows, those in the air too; and birds on the ground:
            // under everyone, under tree tops.
            if level == 0 {
                for cast in birds.clone().filter_map(Bird::shadow) {
                    self.draw_cast(&mut world, &cast, level, time_ms)?;
                }
                for bird in birds.clone() {
                    bird.draw(&mut world, false)?;
                }
            }
            while let Some((actor, fighter)) =
                actors.next_if(|(a, _)| usize::from(a.level) <= level)
            {
                colour(actor, fighter);
                self.draw_actor(&mut world, actor, fighter, Seen::Plain)?;
            }
            grey.set(grey_all);
        }
        for (actor, fighter) in actors {
            colour(actor, fighter);
            self.draw_actor(&mut world, actor, fighter, Seen::Plain)?;
        }
        grey.set(grey_all);
        self.map.draw_above(&mut world, &view, time_ms)?;
        for (actor, fighter) in behind {
            let mut behind = Behind {
                inner: &mut world,
                map: &self.map,
                time_ms,
            };
            self.draw_actor(&mut behind, actor, fighter, Seen::Plain)?;
        }
        for (actor, fighter) in front {
            colour(actor, fighter);
            self.draw_actor(&mut world, actor, fighter, Seen::Plain)?;
        }
        grey.set(grey_all);
        // What a monster would take, blinking over it in colour, still.
        let hint = self.battle.as_ref().and_then(|b| b.hint());
        if let (Some(t), Some((npc, item))) = (self.scan_hint, hint)
            && (t / 6).is_multiple_of(2)
        {
            let actor = &self.npcs[npc].actor;
            let icon = assets::ITEMS[item].icon;
            let size = icon.size();
            let at = Point::new(
                actor.px().x + 8 - size.width as i32 / 2,
                actor.top() - 2 - size.height as i32,
            );
            let looking = still.replace(Some((at + size / 2, size.width as i32)));
            grey.set(0);
            icon.draw_all(&mut world, at)?;
            grey.set(grey_all);
            still.set(looking);
        }
        // On the map, what's in chests and who listens for what, the same.
        for npc in &self.npcs {
            let Some(peek) = self.peek(npc) else {
                continue;
            };
            let head = npc.actor.px() + CROWN;
            let looking = still.replace(Some((head - Point::new(0, 12), 24)));
            grey.set(0);
            match peek {
                Peek::Listens(notes) => flute::draw_passage(&mut world, &notes, head)?,
                Peek::Holds(icon) => {
                    let size = icon.size();
                    let over = Point::new(size.width as i32 / 2, size.height as i32 + 2);
                    let top = Point::new(npc.actor.px().x + 8, npc.actor.top());
                    icon.draw_all(&mut world, top - over)?;
                }
            }
            grey.set(grey_all);
            still.set(looking);
        }
        if let Some(fishing) = &self.fishing {
            fishing.draw(&mut world, &self.player)?;
        }
        // Birds in the air and falling leaves, over everything.
        for bird in birds {
            bird.draw(&mut world, true)?;
        }
        self.leaves.draw(&mut world)?;
        crate::wind::draw(&mut world, &view, self.map.winds(), self.tick)?;
        self.weather.draw(&mut world)?;
        for &(at, t) in &self.puffs {
            assets::FX_SMOKE.draw(&mut world, at, t)?;
        }
        if let Some(spark) = &self.spark {
            spark.draw(&mut world)?;
        }
        // Gear held up: rising out of the hands, then blinking.
        if let Some((item, t)) = self.holding
            && (t < HOLD_TICKS - HOLD_BLINK || (t / 4).is_multiple_of(2))
        {
            let icon = assets::ITEMS[item].icon;
            let size = icon.size();
            let rise = i32::from(t.min(HOLD_RISE) / 2);
            let at = self.player.px()
                + Point::new(8 - size.width as i32 / 2, 2 - size.height as i32 - rise);
            icon.draw_all(&mut world, at)?;
        }
        // Notes rising and swaying, two a time.
        for &(at, t) in &self.notes_up {
            let t = i32::from(t);
            let sway = [0, 1, 1, 0, 0, -1, -1, 0][(t / 6 % 8) as usize];
            for (dx, dy) in [(-4, 0), (3, -5)] {
                ui::note(&mut world, at + Point::new(dx + sway, dy - 4 - t / 3))?;
            }
        }
        // Monsters asleep, a sleepy bubble over each.
        let asleep = |n: &&Npc| n.asleep || n.idle == Some(npc::Idle::Doze);
        for npc in self.npcs.iter().filter(asleep).filter(|n| n.present()) {
            let head = npc.actor.px() + CROWN;
            ui::bubble(&mut world, assets::EMOTES[assets::SLEEPY], head)?;
        }
        // Whoever's lost in a song, a note over them, blinking as it ends.
        for npc in self.npcs.iter().filter(|n| n.present()) {
            if let Some((_, left)) = npc.listening
                && (left > crate::stealing::LISTEN_BLINK || (left / 8).is_multiple_of(2))
            {
                ui::bubble(&mut world, &assets::EMOTE_MUSIC, npc.actor.px() + CROWN)?;
            }
        }
        if let Some((who, number, t)) = self.bubble
            && let Some(actor) = self.bubbling(who)
        {
            // It pops up.
            let pop = [3, 1, -1].get(usize::from(t / 3)).copied();
            let tip = actor.px() + CROWN + Point::new(0, pop.unwrap_or(0));
            ui::number_bubble(&mut world, number, tip)?;
        }
        for (who, emote) in self.emoting() {
            if let Some(actor) = self.bubbling(who) {
                let sheet = match npc::shown_key(emote) {
                    Some(key) => LOOK.note(key),
                    None => assets::EMOTES[usize::from(emote)],
                };
                ui::bubble(&mut world, sheet, actor.px() + CROWN)?;
            }
        }
        if let Some((skill, at, t, _)) = self.spell_fx {
            spell_fx(skill).0.draw(&mut world, at, t)?;
        }
        // Sparkles on the party when a script heals it.
        if let Some(t) = self.healing {
            for actor in core::iter::once(&self.player).chain(&self.followers) {
                let at = actor.px() + Point::new(8, 8);
                assets::FX_SPARK.draw(&mut world, at, t / 2)?;
            }
        }
        if let Some(shed) = &self.shed {
            let party = core::iter::once(&self.player).chain(&self.followers);
            shed.draw(&mut world, party.map(|a| a.px() + CROWN))?;
        }
        // Spells keep their colours when they turn the rest to theirs.
        world.wash = None;
        if let Some(battle) = &self.battle {
            battle.draw_world(&mut world, &self.party)?;
        }
        self.draw_label(&mut world, &view)?;
        // What A would start, as in Sea of Stars: a small triangle over
        // it, bobbing, or beside it at the edge of the screen; as bright in
        // the dark.
        if let Some(i) = self.actionable() {
            let body = self.npcs[i].actor.body();
            ui::cursor_by(&mut screen.translated(-view.top_left), &body, ui::WHITE)?;
        }
        if let Some(battle) = &self.battle {
            battle.draw_turns(&mut Scaled::new(screen.inner(), scale), &self.party)?;
            battle.draw_marks(&mut screen.translated(-view.top_left), &self.party)?;
        } else {
            self.draw_poisoned(&mut screen.translated(-view.top_left))?;
        }

        // Everything else at the scale chosen. Battles mix the two, but
        // there are none where it's far.
        let mut screen = Scaled::new(&mut dim, scale);
        let size = screen.size();

        // Black bars close from the top and bottom, then open again; not in
        // a scene that faded out, and fades in there.
        let (light, to) = self.scene_light;
        if let Some((_, ticks)) = self.transition.filter(|_| light > 0 && light == to) {
            let half = u32::from(TRANSITION / 2);
            let closed = half - u32::from(ticks).abs_diff(half);
            let bar = Size::new(size.width, (size.height / 2 + 1) * closed / half);
            screen.fill_solid(&Rectangle::new(Point::zero(), bar), Rgb565::BLACK)?;
            let bottom = Point::new(0, (size.height - bar.height) as i32);
            screen.fill_solid(&Rectangle::new(bottom, bar), Rgb565::BLACK)?;
        }

        // White, however dark the scene.
        if self.flash > 0 {
            screen.inner().light = 8;
            screen.clear(Rgb565::WHITE)?;
        }

        let busy = self.dialogue.is_some()
            || self.menu.is_some()
            || self.under.is_some()
            || self.battle.is_some()
            || self.duel.is_some()
            || self.dice.is_some()
            || self.flute.is_some()
            || self.stealing.is_some()
            || self.choosing.is_some()
            || self.transition.is_some();
        if !busy {
            screen.inner().light = 8;
            self.draw_hints(&mut screen)?;
            self.draw_place(&mut screen)?;
        }
        // An item's script, over the menu: that's dimmed, but not on the way out.
        if let Some((menu, _)) = self.under.as_ref().filter(|_| self.transition.is_none()) {
            screen.inner().light = ui::POPUP_LIGHT;
            self.draw_menu(&mut screen, menu)?;
        }
        if let Some(dialogue) = &self.dialogue {
            // Readable in the dark; dimmed under a menu, like the rest.
            if self.menu.is_none() {
                screen.inner().light = 8;
            }
            let top = self.dialogue_top();
            dialogue.draw(&mut screen, top, self.tick, &LOOK)?;
        }
        self.draw_skip(&mut screen)?;
        if let Some(battle) = &self.battle {
            battle.draw_ui(&mut screen, &self.party, &self.inventory, &self.cards)?;
            battle.draw_buttons(&mut screen, &self.party, !self.dark())?;
            battle.draw_numbers(&mut screen.translated(-view.top_left))?;
            if battle.flashing() {
                screen.clear(Rgb565::WHITE)?;
            }
        }

        if let Some(dice) = &self.dice {
            screen.inner().light = 8;
            return dice.draw(&mut Scaled::new(screen.inner(), table_scale));
        }
        if let Some(flute) = &self.flute {
            screen.inner().light = 8;
            let learnt = |s: usize| self.flags[usize::from(assets::SONGS[s].flag)];
            flute.draw(&mut screen, size, learnt)?;
        }
        if let Some(menu) = &self.menu {
            screen.inner().light = 8;
            self.draw_menu(&mut screen, menu)?;
        }
        if let Some(give) = &self.give {
            screen.inner().light = 8;
            let size = screen.size();
            let area = Rectangle::new(Point::new(2, 2), size.saturating_sub(Size::new(4, 4)));
            give.draw(
                &mut screen,
                &area,
                &self.cards,
                self.inventory[assets::SCALE],
            )?;
        }
        if self.choosing.is_some() {
            screen.inner().light = 8;
            self.draw_choosing(&mut screen, view.top_left)?;
        }
        if let Some(who) = self.who {
            screen.inner().light = 8;
            who.draw(&mut screen, self.dialogue_top(), &self.party)?;
        }
        if let Some(listing) = &self.listing {
            screen.inner().light = 8;
            let size = screen.size();
            let area = Rectangle::new(Point::new(2, 2), size.saturating_sub(Size::new(4, 4)));
            listing.draw(&mut screen, &area, &self.flags)?;
        }
        if let Some(teaching) = &self.teaching {
            screen.inner().light = 8;
            let size = screen.size();
            let area = Rectangle::new(Point::new(2, 2), size.saturating_sub(Size::new(4, 4)));
            let (owned, bag) = (&self.cards, &self.inventory);
            teaching.draw(&mut screen, &area, owned, bag, &self.party[0])?;
        }
        if self.stealing.is_some() {
            screen.inner().light = 8;
            self.draw_stealing(&mut screen, size)?;
        }
        if let Some((member, _, redeem)) = &self.redeem {
            let size = screen.size();
            let area = Rectangle::new(Point::new(2, 2), size.saturating_sub(Size::new(4, 4)));
            let mp = self.along().get(*member).map_or(0, |stats| stats.mp);
            redeem.draw(&mut screen, &area, &self.cards, mp)?;
        }

        // At the top, or the bottom when a dialogue is at the top or a menu
        // is open, over it; out of the way of a battle's windows too.
        let below = (self.dialogue.is_some() || self.stealing.is_some()) && self.dialogue_top()
            || self.menu.is_some()
            || self.battle.as_ref().is_some_and(|b| b.panel_top);
        let y = |height: u32| match below {
            true => size.height as i32 - height as i32 - 4,
            false => 4,
        };
        // A line: as wide as it is, or the screen, scrolling then.
        if let Some(Note::Line(text, ..)) = self.notes.front() {
            let len = rich::width(text);
            let room = len.min(line_room(size.width));
            let row = if rich::has_icons(text) {
                16
            } else {
                ui::CHAR.height
            };
            let height = (ui::CHAR.height + 8).max(row + 6);
            let width = room + 10;
            let x = (size.width.saturating_sub(width) / 2) as i32;
            let area = Rectangle::new(Point::new(x, y(height)), Size::new(width, height));
            ui::window(&mut screen, &area)?;
            let inner = Rectangle::new(
                area.top_left + Point::new(5, (height - row) as i32 / 2),
                Size::new(room, row),
            );
            let offset = ui::marquee_offset(len, room, self.note_ticks);
            let at = inner.top_left - Point::new(offset, 0);
            rich::draw(&mut screen.clipped(&inner), text, at, row)?;
        }
        if let Some(&Note::Got(gain, count)) = self.notes.front() {
            // "Got", the item's icon and its name, how many after it if
            // more than one, as in the item list; or a card and the card's
            // name.
            let got = "Got";
            let mut name = heapless::String::<20>::new();
            let icon = match gain {
                Gain::Item(item) => {
                    let _ = name.push_str(assets::ITEMS[item].name);
                    assets::ITEMS[item].icon
                }
                Gain::Card(card) => {
                    let _ = name.push_str(assets::CARDS[card].name);
                    &assets::CARD_ICON
                }
                Gain::Cards => {
                    let _ = name.push_str("cards");
                    assets::ITEMS[assets::CARD_CASE].icon
                }
            };
            if count > 1 {
                let _ = write!(name, " x{count}");
            }
            // Fitted as in the item list; a tall one makes the box taller.
            let max = Size::new(16, 16);
            let icon_size = icon.fit_size(max);
            let icon_x = 5 + got.len() as i32 * ui::CHAR.width as i32 + 4;
            let name_x = icon_x + icon_size.width as i32 + 2;
            let width = name_x as u32 + name.len() as u32 * ui::CHAR.width + 5;
            let height = (ui::CHAR.height + 8).max(icon_size.height + 6);
            let x = (size.width.saturating_sub(width) / 2) as i32;
            let area = Rectangle::new(Point::new(x, y(height)), Size::new(width, height));
            ui::window(&mut screen, &area)?;
            let middle = |h: u32| (height as i32 - h as i32) / 2;
            let text_at = |x| area.top_left + Point::new(x, middle(ui::CHAR.height));
            ui::text(&mut screen, got, text_at(5), ui::WHITE)?;
            let icon_at = area.top_left + Point::new(icon_x, middle(icon_size.height));
            icon.draw_fit(&mut screen, icon_at, max)?;
            ui::text(&mut screen, &name, text_at(name_x), ui::WHITE)?;
        }

        if self.tick < self.label_until {
            let style = MonoTextStyleBuilder::new()
                .font(&FONT_6X10)
                .text_color(Rgb565::WHITE)
                .background_color(Rgb565::BLACK)
                .build();
            Text::with_baseline(
                SCALE_LABELS[self.scale],
                Point::new(2, 2),
                style,
                Baseline::Top,
            )
            .draw(&mut screen)?;
        }
        Ok(())
    }

    /// Top-left corner of the view: follows the player, stays within the map,
    /// centres the map when it is smaller than the view.
    pub(crate) fn camera(&self, view: Size) -> Point {
        let shake = self.battle.as_ref().map_or(0, battle::Battle::shaking);
        let shift = self.shift + Point::new(shake, 0);
        self.camera_at(self.player.px() + Point::new(8, 8) + shift, view)
            + Point::new(shaken(self.shake), 0)
    }

    /// Top left of a `view` centred on `center`, kept inside the map.
    pub(crate) fn camera_at(&self, center: Point, view: Size) -> Point {
        let map = self.map.size_px();
        let axis = |c: i32, v: u32, m: u32| {
            let (v, m) = (v as i32, m as i32);
            if v >= m {
                (m - v) / 2
            } else {
                (c - v / 2).clamp(0, m - v)
            }
        };
        Point::new(
            axis(center.x, view.width, map.width),
            axis(center.y, view.height, map.height),
        )
    }
}
