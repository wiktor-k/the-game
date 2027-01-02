//! The start screen, and saving and loading.

use embedded_graphics::{prelude::*, primitives::Rectangle};

use crate::{
    Buttons, DAWN, Game, TICKS_PER_SECOND,
    actor::HITBOX,
    assets::{self, Sfx, Warp},
    map::Map,
    npc::Npc,
    save::{self, SAVE_SIZE, Save, SlotAction, Slots},
    title::{Choice, Title, TitleAction},
};

const DAWN_MUSIC: u16 = 2 * TICKS_PER_SECOND as u16;

impl Game {
    /// Before anything: on the start screen's map, its script running,
    /// nobody in the party yet.
    pub(crate) fn title_screen() -> Self {
        let mut game = Self::with_map(Map::new(&assets::TITLE), Point::zero());
        game.party.clear();
        game
    }

    /// A new game: the start screen's script's new-game, the start screen
    /// still behind it; it ends taking the leader where the game begins.
    pub(crate) fn begin(&mut self) {
        for npc in &mut self.npcs {
            npc.trigger("new-game");
        }
    }

    /// The start screen: the cube turns; the choices, or the Credits
    /// (`start.lisp`'s script, read on with A or B).
    pub(crate) fn update_title(&mut self, pressed: Buttons) {
        let Some(title) = &mut self.title else {
            return;
        };
        title.turn_on();
        // Its script runs all along: its music, its Credits.
        if self.dialogue.is_some() || self.npcs.iter().any(Npc::busy) {
            let width = self.view().width;
            if let Some(dialogue) = &mut self.dialogue
                && ((pressed.a && dialogue.advance(width)) || (pressed.b && dialogue.cancel(width)))
            {
                self.dialogue = None;
                self.play(Sfx::Close);
            }
            if let Some(dialogue) = &mut self.dialogue {
                dialogue.update();
            }
            self.update_npcs();
            return;
        }
        self.update_npcs();
        let Some(title) = &mut self.title else {
            return;
        };
        match title.update(pressed) {
            TitleAction::None => {}
            TitleAction::Play(sfx) => self.play(sfx),
            TitleAction::Pick(Choice::NewGame) => self.begin(),
            TitleAction::Pick(Choice::Continue) => {
                if let Some(slot) = save::latest(&self.saves) {
                    self.start(self.saves[slot].clone());
                    self.slot = Some(slot);
                }
            }
            TitleAction::Pick(Choice::Load) => {
                self.slots = Some(Slots::pick(&self.saves));
                self.play(Sfx::Open);
            }
            TitleAction::Pick(Choice::Credits) => {
                for npc in &mut self.npcs {
                    npc.trigger("credits");
                }
                self.play(Sfx::Open);
            }
        }
    }

    /// A save for the frontend to store: the slot and its bytes, none if
    /// the save was deleted. Check after every update.
    pub fn take_save(&mut self) -> Option<(usize, heapless::Vec<u8, SAVE_SIZE>)> {
        self.to_store.take()
    }

    /// Saves the game in `slot`, as it stands.
    pub(crate) fn save_to(&mut self, slot: usize) {
        let save = Save {
            ticks: self.play_ticks,
            map: self.map.index(),
            // As `Actor::new` takes it.
            feet: self.player.px() + Point::new(8, 14),
            level: self.player.level,
            dir: self.player.dir,
            gold: self.gold,
            flags: self.flags,
            inventory: self.inventory,
            cards: self.cards.clone(),
            hand: self.hand.clone(),
            taken: self.taken.clone(),
            wins: self.wins.clone(),
            journal: self.journal.clone(),
            bench: self.bench.iter().chain(&self.waiting).copied().collect(),
            waiting: self.waiting.len() as u8,
            party: self.party.clone(),
            unseen: self.unseen,
            dice_level: self.dice_level,
            nights: self.nights,
            found: self.found,
            robbed: self.robbed.clone(),
            log: self.log.clone(),
            spots: self.spots,
            held: self.held,
            moored: self.moored(),
            order: save::latest(&self.saves)
                .and_then(|i| self.saves[i].as_ref())
                .map_or(0, |latest| latest.order + 1),
        };
        self.to_store = Some((slot, save.encode()));
        self.saves[slot] = Some(save);
        self.slot = Some(slot);
        self.play(Sfx::Item);
    }

    pub(crate) fn delete_save(&mut self, slot: usize) {
        self.saves[slot] = None;
        self.to_store = Some((slot, heapless::Vec::new()));
        self.play(Sfx::Close);
    }

    /// The game going on from a save a frontend stored, at once, without the
    /// start screen; `None` if it can't be read.
    pub fn resume(stored: &[u8]) -> Option<Self> {
        let save = Save::decode(stored)?;
        let mut game = Self::title_screen();
        game.start(Some(save));
        Some(game)
    }

    /// Starts over from `save`, or a new game from the start screen; the
    /// saves stay.
    pub(crate) fn start(&mut self, save: Option<Save>) {
        let saves = core::mem::take(&mut self.saves);
        // Buttons still held from choosing don't press anything again.
        let (scale, prev) = (self.scale, self.prev);
        // The mixer goes on as it was told.
        let around = self.around;
        *self = Self::title_screen();
        (self.saves, self.scale, self.prev) = (saves, scale, prev);
        self.around = around;
        if save.is_none() {
            self.title = Some(Title::new(save::latest(&self.saves).is_some()));
            self.begin();
        }
        if let Some(save) = save {
            (self.flags, self.inventory, self.cards) = (save.flags, save.inventory, save.cards);
            (self.hand, self.taken, self.bench) = (save.hand, save.taken, save.bench);
            let left = self.bench.len() - usize::from(save.waiting).min(self.bench.len());
            self.waiting = self.bench[left..].iter().copied().collect();
            self.bench.truncate(left);
            self.wins = save.wins;
            self.dice_level = save.dice_level;
            self.nights = save.nights;
            self.found = save.found;
            self.robbed = save.robbed;
            self.log = save.log;
            (self.spots, self.held) = (save.spots, save.held);
            self.journal = save.journal;
            // No news what was there when it was saved.
            self.unseen = save.unseen;
            (self.unseen).update(&self.inventory, &self.cards.counts(), false);
            (self.gold, self.party, self.play_ticks) = (save.gold, save.party, save.ticks);
            // The map gone or painted anew since, and no standing there any
            // more: where one comes in.
            let body = HITBOX.translate(save.feet - Point::new(8, 14));
            let map = Map::new(assets::MAPS[save.map]);
            let mut ways = assets::MAPS.iter().flat_map(|map| map.warps);
            match ways.find(|warp| usize::from(warp.map) == save.map) {
                Some(way_in) if map.is_blocked(&body, save.level) => self.enter(way_in),
                _ => {
                    self.enter(&Warp {
                        area: Rectangle::zero(),
                        map: save.map as u8,
                        to: save.feet,
                        facing: Some(save.dir),
                        secret: false,
                        visited: None,
                    });
                    self.player.level = save.level;
                }
            }
            self.moor(save.moored);
            self.reset_trail();
            // Dark and silent, and coming up.
            self.dawn = DAWN;
            self.music_up(DAWN_MUSIC);
        }
        self.play(Sfx::Open);
    }

    /// What a choice on the slot screen does.
    pub(crate) fn on_slots(&mut self, action: SlotAction) {
        match action {
            SlotAction::None => {}
            SlotAction::Play(sfx) => self.play(sfx),
            SlotAction::NewGame => self.start(None),
            SlotAction::Load(slot) => {
                self.start(self.saves[slot].clone());
                self.slot = Some(slot);
            }
            SlotAction::Delete(slot) => self.delete_save(slot),
            SlotAction::Save(slot) => self.save_to(slot),
            SlotAction::Close => {
                (self.slots, self.saving) = (None, false);
                self.play(Sfx::Close);
            }
        }
    }
}
