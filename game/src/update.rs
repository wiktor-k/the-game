//! One tick of the game: what's up takes the buttons, a battle, the menu,
//! a talk, and else the party walks about.

use embedded_graphics::{prelude::*, primitives::Rectangle};

use crate::{
    Buttons, FADE, Game, HINT_TICKS, HOLD_TICKS, HOP_TICKS, Note, RECENT_TICKS, REPEAT_DELAY,
    REPEAT_EVERY, REVEAL, SCALES, SCAN_RAMP, TICKS_PER_SECOND, TRANSITION, ZOOM_HOLD,
    actor::Dir,
    assets::{self, Sfx, Warp},
    battle::Strike,
    birds, case,
    dialogue::Dialogue,
    duel::Duel,
    flute,
    items::Gain,
    menu::Menu,
    npc::{self, Npc},
    within,
};

/// Ticks music notes rise, see [`npc::Op::Notes`].
const MUSIC_TICKS: u16 = 45;
/// Ticks a script's `(emote …)` bubble shows.
const EMOTE_TICKS: u16 = 90;
/// Ticks between two of the buttons Simon shows, so the same twice reads
/// as two.
const SIGNAL_GAP: u16 = 10;
/// How far the leader stands from the middle of the screen as they steal.
const ASIDE: i32 = 12;
/// How long the party sparkles after a script heals it.
const HEAL_TICKS: u16 = 48;
/// Pixels a tick the camera pans at most, following an NPC for a script.
const PAN: i32 = 3;
/// Walking further than this (in pixels) from someone talking closes the
/// text; for someone further off when it started, this much further.
const TALK_RANGE: i32 = 48;
const TALK_SLACK: i32 = 8;

impl Game {
    /// Advances the game by one tick (1/[`TICKS_PER_SECOND`] s), or by many
    /// of a scene that's skipped.
    pub fn update(&mut self, input: Buttons) {
        self.hold_to_skip(input);
        match self.skip.on {
            true => self.skip_on(input),
            false => self.step(input),
        }
    }

    /// One tick.
    pub(crate) fn step(&mut self, input: Buttons) {
        self.tick = self.tick.wrapping_add(1);
        // A card that came with no room for it: lost. To think about.
        if core::mem::take(&mut self.cards.lost) {
            let _ = self.traps.push("cards: no room for another, it's lost");
        }
        // What the last tick brought; bought or taken off, it's no news.
        let came = self.menu.is_none();
        if came {
            self.unseen.leave();
        }
        (self.unseen).update(&self.inventory, &self.cards.counts(), came);
        self.drift();
        let mut pressed = input.pressed_since(self.prev);
        self.prev = input;
        self.repeat_held(input, &mut pressed);
        self.hold_to_zoom(input);
        self.fade_effects();

        // The load or save screen stops everything else, and so does the
        // start screen.
        if let Some(slots) = &mut self.slots {
            let action = slots.update(pressed, &self.saves);
            self.on_slots(action);
            return;
        }
        if self.title.is_some() {
            self.update_title(pressed);
            return;
        }
        self.play_ticks = self.play_ticks.saturating_add(1);
        self.update_hush();

        // Asleep: nothing else happens, but for words in the dark, read
        // before it goes on.
        if self.sleep.is_some() && self.dialogue.is_none() {
            self.update_sleep();
            return;
        }

        if self.duel.is_some() {
            self.update_duel(pressed);
            return;
        }
        if self.dice.is_some() {
            self.update_dice(pressed);
            return;
        }

        self.update_notes();
        self.pan_camera();

        // The Pan Flute up, in a battle too: nothing else meanwhile.
        if self.flute.is_some() {
            self.update_flute(pressed);
            return;
        }
        if self.battle.is_some() {
            self.update_battle(input, pressed);
            return;
        }

        if let Some((warp, ticks)) = self.transition {
            let ticks = ticks + 1;
            if ticks == TRANSITION / 2 {
                self.enter(warp);
            }
            self.transition = (ticks < TRANSITION).then_some((warp, ticks));
            return;
        }
        // Giving cards away: nothing else until the Cards close.
        if self.give.is_some() {
            self.update_giving(pressed);
            return;
        }
        // Who fights, the same.
        if self.who.is_some() {
            self.update_who(pressed);
            return;
        }
        // Who walks along, the same.
        if self.choosing.is_some() {
            self.update_choosing(pressed);
            return;
        }
        // A list to pick from, the same.
        if self.listing.is_some() {
            self.update_listing(pressed);
            return;
        }
        // Teaching a monster, the same.
        if self.teaching.is_some() {
            self.update_teaching(pressed);
            return;
        }
        // Stealing, the same.
        if self.stealing.is_some() {
            self.update_stealing(pressed);
            return;
        }
        // Redeeming cards, over the menu: back to it after.
        if self.redeem.is_some() {
            self.update_redeeming(pressed);
            return;
        }
        // A song to teach: the flute up, its notes shown.
        if let (Some(song), None) = (self.teach, &self.flute) {
            self.flute_up(flute::Flute::teaching(song.into()));
        }
        // A spell cast on the map plays out; nothing else meanwhile.
        if self.spell_fx.is_some() {
            self.update_spell_fx();
            return;
        }
        if self.menu.is_some() {
            self.update_menu(pressed);
            return;
        }
        self.roam(input, pressed);
    }

    /// A tick out on the map, with nothing over it but a talk.
    fn roam(&mut self, input: Buttons, mut pressed: Buttons) {
        // Some talks keep the player there until they're over. Someone else
        // walking in the party's place has no bag, no spells, nor has the
        // party as it rides something.
        let locked = self.npcs.iter().any(Npc::locks) || self.under.is_some();
        let riding = self.riding().is_some();
        let bare = self.map.played_as().is_some() || riding;
        // More cards than they keep, whatever gave them: once it's been
        // told, and before anything else, some go free.
        if self.cards.too_many()
            && self.dialogue.is_none()
            && self.notes.is_empty()
            && self.fishing.is_none()
            && !locked
            && let Some(last) = self.cards.all.last()
        {
            self.give = Some(case::Giving::free(usize::from(last.card)));
            self.play(Sfx::Open);
            return;
        }
        if pressed.x && self.dialogue.is_none() && !locked && !bare {
            self.open_menu();
            return;
        }
        // Aboard, X does what's aboard.
        if pressed.x
            && self.dialogue.is_none()
            && !locked
            && let Some(ride) = self.riding()
        {
            self.npcs[ride].talk();
        }
        if pressed.y && self.dialogue.is_none() && !locked && !bare {
            self.press_y();
            if self.menu.is_some() {
                return;
            }
        }
        // The keypad takes every button for a code, a note each, but B,
        // which closes it.
        let width = self.view().width;
        if let Some(dialogue) = (self.dialogue.as_mut()).filter(|d| d.entering(width)) {
            if pressed.b {
                self.dialogue = None;
            } else if let Some(key) = flute::note(pressed) {
                dialogue.enter(key);
                self.play(assets::NOTE_SFX[usize::from(key)]);
            }
            pressed = Buttons::default();
        }
        // A first puts away a note like "Got Big Sword", so pressing it
        // again and again to get rid of the note doesn't open the chest
        // again.
        if pressed.a && !self.notes.is_empty() {
            self.notes.pop_front();
            self.note_ticks = 0;
            pressed.a = false;
        }
        let page = self.dialogue.as_ref().map(Dialogue::page_id);
        let (had, had_cards) = (self.inventory, self.cards.counts());
        let asking = self.press_in_talk(&mut pressed);
        // Fishing takes A and B.
        if self.fishing.is_some() && self.dialogue.is_none() {
            self.update_fishing(input.a, pressed);
            (pressed.a, pressed.b) = (false, false);
        }
        if pressed.a {
            self.press_a(locked);
            // Struck first: everyone stays where the battle put them.
            if self.battle.is_some() {
                return;
            }
        }

        let before = self.player.pos;
        self.walk_party(input, asking || locked || riding);
        if !asking && !locked && !riding && self.dialogue.is_none() && self.jump.is_none() {
            self.blow();
        }
        if !asking && !locked {
            self.steer(input);
        }
        let walking = self.player.pos != before;
        if walking {
            self.still = false;
            self.calm_down(self.player.pos - before);
            self.dialogue_top = None;
            // In the snow, not on its ice, nor in the air.
            if self.map.snow() && !self.on_ice() && self.airborne(&self.player).is_none() {
                self.prints.tread(&self.map, &self.player);
            }
        }
        self.update_hints(locked);
        // Up against something.
        let pushing = input.up || input.down || input.left || input.right;
        let leaning = pushing && !walking && !locked && !riding && self.dialogue.is_none();
        self.bump(leaning);
        self.push_blocks(leaning);
        self.leap(leaning && self.leaning.is_none());
        self.update_followers(walking);
        if !locked && !riding && self.dialogue.is_none() {
            self.update_poison();
        }
        if !riding && self.take_exit() {
            return;
        }
        let members = self.party.len();
        self.update_spark();
        self.update_npcs();
        let feet = self.player.feet();
        if birds::update(&mut self.birds, feet, self.map.birds()) {
            self.play(Sfx::Bird);
        }
        self.open_asked();
        if self.duel.is_some()
            || self.dice.is_some()
            || self.battle.is_some()
            || self.slots.is_some()
            || self.choosing.is_some()
        {
            return;
        }
        self.note_gains(had, had_cards, members);
        self.wake_dozers(input.b);
        if self.encounter_cooldown > 0 {
            self.encounter_cooldown -= 1;
        } else if self.battle.is_none()
            && !riding
            && !self.still
            // Not in the middle of a scene, which wouldn't go on after.
            && !self.npcs.iter().any(Npc::locks)
        {
            self.scare();
            if let Some((npc, monster)) = self.monster_near() {
                match self.weak(&self.npcs[npc]) {
                    true => self.strike_first(npc, monster, Strike::Attack),
                    false => self.start_battle(npc, monster),
                }
            }
        }
        self.keep_talking();
        let new_page = self.dialogue.as_ref().map(Dialogue::page_id);
        if new_page.is_some() && new_page != page {
            self.play(Sfx::Talk);
        }
    }

    /// Walking into something with a `touch` section, like a locked door,
    /// runs it once per bump.
    fn bump(&mut self, leaning: bool) {
        let bumped = leaning
            .then(|| self.npc_in_front())
            .flatten()
            .filter(|&i| self.npcs[i].def.touch.is_some());
        if let Some(i) = bumped
            && self.bumped != Some(i)
        {
            self.npcs[i].touch();
        }
        self.bumped = bumped;
    }

    /// Off to another map, if the leader stands on an exit, and didn't just
    /// arrive there.
    fn take_exit(&mut self) -> bool {
        // Out of what Scan★ revealed, it's hidden again.
        let feet = self.player.feet();
        self.reveal = self.reveal.filter(|&at| within(feet, at, REVEAL));
        // Places on an overworld are entered with A.
        if self.map.overworld() {
            return false;
        }
        let warp = self.map.warp_at(feet).filter(|warp| !self.hidden(warp));
        let same = |a: Option<&Warp>, b: Option<&Warp>| match (a, b) {
            (Some(a), Some(b)) => core::ptr::eq(a, b),
            _ => false,
        };
        if !same(warp, self.arrived) {
            self.arrived = None;
        }
        if let Some(warp) = warp.filter(|_| self.arrived.is_none()) {
            self.leave_by(warp);
            return true;
        }
        false
    }

    /// Off to another map by `warp`.
    pub(crate) fn leave_by(&mut self, warp: &'static Warp) {
        self.player.walk = 0;
        self.transition = Some((warp, 0));
        self.play(Sfx::Door);
    }

    /// The weather and falling leaves go on, battles, menus and all.
    fn drift(&mut self) {
        let view = self.world_view();
        let view = Rectangle::new(self.camera(view), view);
        let map = &self.map;
        let bare = |p| !map.is_under_above(&Rectangle::new(p, Size::new(1, 1)));
        self.weather.update(&view, bare);
        self.leaves.update(&view);
        self.prints.update();
    }

    /// A direction held in a list moves on by itself after a moment, until
    /// it's let go or another button is pressed: pressed again, then.
    /// Walking stops it, so a menu opened while walking doesn't start off
    /// scrolling.
    fn repeat_held(&mut self, input: Buttons, pressed: &mut Buttons) {
        let dirs = [
            (Dir::Up, pressed.up, input.up),
            (Dir::Down, pressed.down, input.down),
            (Dir::Left, pressed.left, input.left),
            (Dir::Right, pressed.right, input.right),
        ];
        let others = pressed.center || pressed.a || pressed.b || pressed.x || pressed.y;
        let new = dirs.iter().find(|&&(_, now, _)| now).map(|&(dir, ..)| dir);
        let held = |dir: Dir| dirs.iter().any(|&(d, _, down)| d == dir && down);
        // Left and right only along a kind's copies, or up and down an
        // amount: elsewhere they go round, through tabs, members or targets.
        let width = self.view().width;
        let sideways = self.dialogue.as_ref().is_some_and(|d| d.offering(width))
            || self.menu.as_ref().is_some_and(Menu::browsing_cards)
            || self.give.as_ref().is_some_and(|g| g.which().is_some())
            || self.listing.is_some()
            || self.duel.as_ref().is_some_and(Duel::choosing);
        self.repeat = match (new, self.repeat) {
            (Some(dir), _) if sideways || matches!(dir, Dir::Up | Dir::Down) => Some((dir, 0)),
            (Some(_), _) => None,
            (None, Some((dir, t))) if !others && held(dir) => Some((dir, t.saturating_add(1))),
            _ => None,
        };
        if let Some((dir, t)) = self.repeat
            && t >= REPEAT_DELAY
            && (t - REPEAT_DELAY).is_multiple_of(REPEAT_EVERY)
        {
            match dir {
                Dir::Up => pressed.up = true,
                Dir::Down => pressed.down = true,
                Dir::Left => pressed.left = true,
                Dir::Right => pressed.right = true,
            }
            pressed.repeat = true;
        }
    }

    /// The joystick held down a while, and not to a side, changes the
    /// scale.
    fn hold_to_zoom(&mut self, input: Buttons) {
        let walking = input.up || input.down || input.left || input.right;
        self.zoom_hold = if input.center && !walking {
            self.zoom_hold + 1
        } else {
            0
        };
        if self.zoom_hold == ZOOM_HOLD {
            self.scale = (self.scale + 1) % SCALES.len();
            self.label_until = self.tick + TICKS_PER_SECOND;
        }
    }

    /// What fades, rises or shines for a while on its own goes on, and so
    /// do the dice.
    fn fade_effects(&mut self) {
        self.rng ^= self.rng << 13;
        self.rng ^= self.rng >> 17;
        self.rng ^= self.rng << 5;
        self.shed = self.shed.take().and_then(crate::leaves::Shed::update);
        self.healing = self.healing.map(|t| t + 1).filter(|&t| t < HEAL_TICKS);
        for (_, t) in &mut self.puffs {
            *t += 1;
        }
        self.puffs.retain(|&(_, t)| t < assets::FX_SMOKE.lasts());
        for (_, _, t) in &mut self.emotes {
            *t += 1;
        }
        if let Some((_, _, t)) = &mut self.bubble {
            *t = t.saturating_add(1);
        }
        // A scene's fade: an eighth of the light every few ticks.
        let (light, to) = &mut self.scene_light;
        if self.tick.is_multiple_of(u32::from(FADE / 8)) && light != to {
            *light = if *light < *to { *light + 1 } else { *light - 1 };
        }
        self.flash = self.flash.saturating_sub(1);
        self.shake = self.shake.saturating_sub(1);
        self.sounding = self.sounding.saturating_sub(1);
        for (_, t) in &mut self.hops {
            *t += 1;
        }
        self.hops.retain(|&(_, t)| t < HOP_TICKS);
        self.dawn = self.dawn.saturating_sub(1);
        let was = self.scan.1;
        self.scan = match self.scan_centre() {
            Some(at) => (at, (self.scan.1 + 1).min(2 * SCAN_RAMP)),
            None => (self.scan.0, self.scan.1.saturating_sub(1)),
        };
        let all_in = self.scan.1 == 2 * SCAN_RAMP;
        self.scan_hint = match self.scan_hint {
            _ if all_in && was < self.scan.1 && self.battle.is_some() => Some(0),
            Some(t) if all_in && t + 1 < HINT_TICKS => Some(t + 1),
            _ => None,
        };
        self.holding = (self.holding)
            .map(|(item, t)| (item, t + 1))
            .filter(|&(_, t)| t < HOLD_TICKS);
        self.emotes.retain(|&(_, emote, t)| {
            let most = match npc::shown_key(emote) {
                Some(_) => npc::SIGNAL_TICKS - SIGNAL_GAP,
                None => EMOTE_TICKS,
            };
            t < most
        });
        for (_, t) in &mut self.notes_up {
            *t += 1;
        }
        self.notes_up.retain(|&(_, t)| t < MUSIC_TICKS);
    }

    /// The note that's up, till it's been there long enough, and what X
    /// opens the bag on, see [`Game::recent`].
    fn update_notes(&mut self) {
        self.recent = match (self.notes.front().and_then(Note::opens), self.recent) {
            (Some(opens), _) => Some((opens, RECENT_TICKS)),
            (_, Some((opens, left))) => left.checked_sub(1).map(|left| (opens, left)),
            _ => None,
        };
        if let Some(note) = self.notes.front() {
            self.note_ticks += 1;
            if self.note_ticks >= note.ticks(self.view().width) {
                self.notes.pop_front();
                self.note_ticks = 0;
            }
        }
    }

    /// The camera, eased over: to someone a script follows, while they're
    /// there, or back; or for the leader to stand clear of the window as
    /// they steal.
    fn pan_camera(&mut self) {
        let held = self.camera_on.is_some() || self.stealing.is_some();
        if self.battle.is_none() && (self.panning || held) {
            let followed = self.followed();
            let target = followed.map(|npc| npc.actor.px() - self.player.px());
            let aside = match (&self.stealing, self.dialogue_top()) {
                (None, _) => 0,
                (_, true) => -ASIDE,
                (_, false) => ASIDE,
            };
            self.shift_to = target.unwrap_or(Point::new(0, aside));
            self.panning = held || self.shift != self.shift_to;
        }
        let most = if self.panning { PAN } else { i32::MAX };
        // A quarter of the way each tick, at least a pixel.
        let ease = |d: i32| (d / 4 + d.signum()).clamp(-most, most);
        let d = self.shift_to - self.shift;
        self.shift += Point::new(ease(d.x), ease(d.y));
    }

    /// The buttons in a talk, if one's on: the joystick for a question's
    /// answers, B to back out, Y to move the box; whether it's a question
    /// up. A is [`Game::press_a`]'s.
    fn press_in_talk(&mut self, pressed: &mut Buttons) -> bool {
        let width = self.view().width;
        // While a question waits for an answer, the joystick picks one.
        let asking = self.dialogue.as_ref().is_some_and(|d| d.asking(width));
        if asking
            && (pressed.up || pressed.down)
            && let Some(dialogue) = &mut self.dialogue
            && dialogue.move_choice(pressed.down)
        {
            self.play(Sfx::Cursor);
        }
        if asking
            && let Some(dialogue) = &mut self.dialogue
            && dialogue.move_offer(*pressed)
        {
            self.play(Sfx::Cursor);
        }
        // B reads on too; on a question it backs out with the last choice.
        if pressed.b
            && let Some(dialogue) = &mut self.dialogue
            && dialogue.cancel(width)
        {
            self.dialogue = None;
        }
        // Y moves the box between the top and the bottom.
        if pressed.y && self.dialogue.is_some() {
            self.dialogue_top = Some(!self.dialogue_top());
            self.play(Sfx::Cursor);
        }
        asking
    }

    /// A reads on through a talk, or talks to whoever is in front; with the
    /// rod, facing water, it casts.
    fn press_a(&mut self, locked: bool) {
        let width = self.view().width;
        match &mut self.dialogue {
            Some(dialogue) => {
                if dialogue.advance(width) {
                    self.dialogue = None;
                }
            }
            None if locked => {}
            None => {
                if let Some((npc, monster)) = self.monster_ahead() {
                    // Sneaked up on: the leader strikes first.
                    self.strike_first(npc, monster, Strike::Attack);
                } else if let Some(npc) = self.npc_in_front() {
                    self.npcs[npc].talk();
                } else if let Some(place) = self.place_near() {
                    self.enter_place(place);
                } else if self.has_rod() && self.riding().is_none() {
                    self.cast();
                }
            }
        }
    }

    /// Notes for whatever came in since the bag was `had` and the cards
    /// `had_cards`, like "Got Big Sword", and a sound, as for anyone who
    /// joined a party of `members`.
    fn note_gains(
        &mut self,
        had: [u8; assets::ITEM_COUNT],
        had_cards: [u8; assets::CARD_COUNT],
        members: usize,
    ) {
        let mut gained = false;
        let items = self
            .inventory
            .iter()
            .zip(&had)
            .map(|(&now, &was)| (now, was));
        let cards = self.cards.counts().into_iter().zip(had_cards);
        let mut gains: heapless::Vec<(Gain, u8), { assets::ITEM_COUNT + assets::CARD_COUNT }> =
            (items.enumerate().map(|(i, n)| (Gain::Item(i), n)))
                .chain(cards.enumerate().map(|(c, n)| (Gain::Card(c), n)))
                .filter(|(_, (now, was))| now > was)
                .map(|(gain, (now, was))| (gain, now - was))
                .collect();
        // Cards that come with the Cards item are in it: no note. Several
        // kinds of cards at once get one.
        let is_card = |g: &(Gain, u8)| matches!(g.0, Gain::Card(_));
        if had[assets::CARD_CASE] == 0 {
            gains.retain(|g| !is_card(g));
        }
        if gains.iter().filter(|g| is_card(g)).count() > 1 {
            let count = gains.iter().filter(|g| is_card(g)).map(|g| g.1).sum();
            gains.retain(|g| !is_card(g));
            let _ = gains.push((Gain::Cards, count));
        }
        // The item given last, or the first, held up for all to see.
        let given = self.given.take();
        let got = |i: usize| gains.iter().any(|&(gain, _)| gain == Gain::Item(i));
        let first = gains.iter().find_map(|&(gain, _)| match gain {
            Gain::Item(i) => Some(i),
            _ => None,
        });
        let item = given.filter(|&i| got(i)).or(first);
        if let Some(item) = item
            && self.battle.is_none()
            && self.fishing.is_none()
        {
            // Facing as before once it's put away, to talk on.
            self.holding = Some((item, 0));
        }
        for (gain, n) in gains {
            let _ = self.notes.push_back(Note::Got(gain, n));
            gained = true;
        }
        if gained || self.party.len() > members {
            self.play(Sfx::Item);
        }
    }

    /// The talk goes on, till the player walks away from it.
    fn keep_talking(&mut self) {
        // In a scene someone locked, nobody walks away from it.
        let scene = self.npcs.iter().any(Npc::locks);
        if let Some(dialogue) = &mut self.dialogue {
            dialogue.update();
            if let Some(speaker) = dialogue.speaker.filter(|_| !scene) {
                // Walking away: further than talking range, or than where
                // it started if that was further, like a monster's reach.
                let d = self.npcs[speaker].actor.feet() - self.player.feet();
                let far = (d.x * d.x + d.y * d.y).isqrt();
                let range = *self
                    .talk_range
                    .get_or_insert(TALK_RANGE.max(far + TALK_SLACK));
                if far > range {
                    self.dialogue = None;
                    self.npcs[speaker].stop_talking();
                }
            }
        }
        if self.dialogue.is_none() {
            self.talk_range = None;
        }
    }
}
