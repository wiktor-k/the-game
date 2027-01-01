//! Fishing and the Pan Flute, on the map.

use crate::{
    Buttons, Game,
    assets::{self, Sfx},
    audio::AudioEvent,
    cards,
    dialogue::Dialogue,
    fishing::{self, Fishing},
    flute::{self, OnMap},
    items::{self, Gain, Slot, Stats},
    melody, menu,
    npc::{self, Npc},
    within,
};

/// How far a song on the Pan Flute is heard, in pixels.
pub(crate) const SONG_REACH: i32 = 64;
/// The event of `(on song else …)`: a song heard without a section of its
/// own.
pub(crate) const SONG_ELSE: &str = "song:else";

impl Game {
    /// Fish in the map's waters, each one of their catches.
    pub(crate) fn stock_pond(&mut self) {
        let case = self.inventory[assets::CARD_CASE] > 0;
        // Seeded by the game's dice, not rolling them.
        self.pond = fishing::Pond::stock(&self.map, case, &self.flags, self.rng);
    }

    /// Whether the party has a rod to fish with: in the bag, or worn.
    pub(crate) fn has_rod(&self) -> bool {
        let rod = |item: usize| assets::ITEMS[item].rod;
        menu::owned(&self.inventory).any(rod)
            || (self.party.iter()).any(|s| s.worn(Slot::Accessory).is_some_and(rod))
    }

    /// The bait to fish with: what's in the slot of a rod worn, else worms.
    pub(crate) fn bait(&self) -> usize {
        let worn = |s: &Stats| {
            s.worn(Slot::Accessory)
                .is_some_and(|item| assets::ITEMS[item].rod)
        };
        let slotted = self.party.iter().filter(|s| worn(s)).find_map(|s| s.charm);
        slotted.map_or(assets::BAIT, |bait| usize::from(bait.scroll))
    }

    /// Facing water, A held charges a cast, with the bait to put on; with
    /// none of it left, it says so.
    pub(crate) fn cast(&mut self) {
        let (feet, dir) = (self.player.feet(), self.player.dir);
        let bait = self.bait();
        let Some(fishing) = Fishing::charge(&self.map, feet, dir, bait) else {
            return;
        };
        match self.inventory[bait] {
            0 if bait == assets::BAIT => {
                self.dialogue = Some(Dialogue::new(assets::NO_BAIT_SAY, None))
            }
            0 => self.dialogue = Some(Dialogue::new(assets::NO_SLOTTED_BAIT_SAY, None)),
            _ => self.fishing = Some(fishing),
        }
    }

    /// A tick of fishing, A `held` or not: a fish that bites takes the
    /// bait; a catch goes in the bag (or the Cards) and is held up; one
    /// that got away, or a line that snapped, says so.
    pub(crate) fn update_fishing(&mut self, held: bool, pressed: Buttons) {
        let Some(fishing) = &mut self.fishing else {
            return;
        };
        let eager = self.map.rain() && self.flags[usize::from(assets::RAINING)];
        match fishing.update(&mut self.pond, &self.map, held, pressed, eager) {
            fishing::Step::Nothing => {}
            fishing::Step::Sound(sfx) => self.play(sfx),
            fishing::Step::Bite => {
                let bait = &mut self.inventory[fishing.bait];
                *bait = bait.saturating_sub(1);
                self.play(Sfx::Hit);
            }
            fishing::Step::Snag => self.play(Sfx::Hit),
            fishing::Step::Caught(fishing::Catch {
                what,
                lying,
                water,
                size,
            }) => {
                match what {
                    Gain::Item(item) => {
                        items::add(&mut self.inventory, item, 1);
                        // Something new in the Log: it has a star in the bag.
                        let new = lying.is_none() && self.log.caught(water, item as u16, size);
                        if new && self.inventory[assets::FISHING_LOG] > 0 {
                            self.unseen.mark(Gain::Item(assets::FISHING_LOG));
                        }
                    }
                    Gain::Card(card) => self.cards.add(cards::Card::new(card, &mut self.rng)),
                    Gain::Cards => {}
                }
                if let Some(lying) = lying {
                    self.flags[usize::from(lying.flag)] = true;
                    if let Some(say) = lying.say {
                        self.dialogue = Some(Dialogue::new(say, None));
                    }
                }
            }
            fishing::Step::GotAway => {
                self.fishing = None;
                self.dialogue = Some(Dialogue::new("It got away...", None));
            }
            fishing::Step::Snapped => {
                self.fishing = None;
                self.dialogue = Some(Dialogue::new("The line snapped!", None));
                self.play(Sfx::Denied);
            }
            fishing::Step::Done => self.fishing = None,
        }
    }

    /// Whether the Pan Flute would do something here: someone near enough
    /// to hear it listening for a tune, or any song, the player's own too,
    /// or with pockets to take their mind off; or with a song learnt, someone
    /// who'd react to songs, a monster for a song that lulls or sets
    /// dancing, rain for one that clears it, or a dry day where it can
    /// rain for one that brings it.
    pub(crate) fn flute_useful(&self) -> bool {
        let feet = self.player.feet();
        let near = |npc: &&Npc| npc.present() && within(npc.actor.feet(), feet, SONG_REACH);
        let any = |&(e, _): &(&str, _)| e == SONG_ELSE || flute::tune(e).is_some();
        let tune = |npc: &Npc| npc.def.events.iter().any(any);
        if self.inventory[assets::PAN_FLUTE] == 0 {
            return false;
        }
        if self.npcs.iter().filter(near).any(tune) || self.pockets_near().next().is_some() {
            return true;
        }
        let learnt = |s: usize| self.flags[usize::from(assets::SONGS[s].flag)];
        if !(0..assets::SONGS.len()).any(learnt) {
            return false;
        }
        let does = |effect: OnMap| {
            (0..assets::SONGS.len()).any(|s| learnt(s) && assets::SONGS[s].map == Some(effect))
        };
        let listens = |npc: &Npc| npc.def.events.iter().any(|&(e, _)| e.starts_with("song:"));
        let lulls = does(OnMap::Sleep) || does(OnMap::Dance);
        let sleepy = |npc: &Npc| npc.monster.is_some() && !npc.asleep && !npc.danced && lulls;
        let raining = self.flags[usize::from(assets::RAINING)];
        let falls = self.map.rain() || self.map.snow();
        let weather = (does(OnMap::Clear) && raining) || (does(OnMap::Rain) && !raining && falls);
        weather
            || self
                .npcs
                .iter()
                .filter(near)
                .any(|n| listens(n) || sleepy(n))
    }

    /// A tick of the Pan Flute, up: its notes, and a song played back then
    /// heard, or in a battle doing what it does there; or one taught,
    /// learnt if played right; or a tune someone near listens for heard.
    pub(crate) fn update_flute(&mut self, pressed: Buttons) {
        let Some(flute) = &mut self.flute else {
            return;
        };
        let flags = &self.flags;
        let step = flute.update(pressed, |s| flags[usize::from(assets::SONGS[s].flag)]);
        let feet = self.player.feet();
        let listening = |played: &[u8]| {
            let near = |npc: &&Npc| npc.present() && within(npc.actor.feet(), feet, SONG_REACH);
            let tune = |npc: &Npc| {
                npc.def
                    .events
                    .iter()
                    .any(|&(e, _)| flute::ends_tune(e, played))
            };
            self.npcs.iter().filter(near).any(tune)
        };
        match step {
            flute::Step::Nothing => return,
            flute::Step::Note(n) => {
                if flute.own().is_some_and(listening) {
                    flute.heard();
                }
                return self.play(assets::NOTE_SFX[usize::from(n)]);
            }
            flute::Step::Cursor => return self.play(Sfx::Cursor),
            flute::Step::Turn => return self.play(Sfx::Page),
            // Nobody to hear it: another, if they like.
            flute::Step::Free(ref grade) => {
                let near = |npc: &&Npc| within(npc.actor.feet(), feet, SONG_REACH);
                let heard = (self.npcs.iter().filter(near)).any(|npc| npc.hears(SONG_ELSE))
                    || self.pockets_near().next().is_some();
                self.log(format_args!("{grade}"));
                if !heard {
                    return self.play(Sfx::Cursor);
                }
            }
            _ => {}
        }
        // Put away: the music back up.
        self.flute = None;
        let loud = AudioEvent::MusicVolume {
            volume: 255,
            ms: 600,
        };
        let _ = self.audio.push(loud);
        if let Some(battle) = &mut self.battle {
            if let Some(sfx) = battle.played(&step, &self.party) {
                self.play(sfx);
            }
            return;
        }
        match step {
            flute::Step::Away(Some(song)) => self.sing(song),
            flute::Step::Heard(played) => self.hear(&played),
            flute::Step::Free(grade) => {
                self.grade = grade.points();
                let near = |npc: &&mut Npc| within(npc.actor.feet(), feet, SONG_REACH);
                for npc in self.npcs.iter_mut().filter(near) {
                    if npc.hears(SONG_ELSE) {
                        npc.trigger(SONG_ELSE);
                    }
                }
                self.distract();
            }
            flute::Step::Taught(right) => {
                let song = self.teach.take().map(usize::from);
                match song.filter(|_| right) {
                    Some(song) => {
                        self.flags[usize::from(assets::SONGS[song].flag)] = true;
                        self.play(Sfx::Item);
                    }
                    None => self.play(Sfx::Denied),
                }
            }
            _ => self.play(Sfx::Close),
        }
    }

    /// The Pan Flute up, played with the music down.
    pub(crate) fn flute_up(&mut self, flute: flute::Flute) {
        self.flute = Some(flute);
        let quiet = AudioEvent::MusicVolume {
            volume: 64,
            ms: 400,
        };
        let _ = self.audio.push(quiet);
        self.play(Sfx::Open);
    }

    /// A tune of the player's own played on the Pan Flute, the notes
    /// `played`: those within `SONG_REACH` listening for it hear it, their
    /// `(on song (notes …))` running. Nobody else minds.
    pub(crate) fn hear(&mut self, played: &[u8]) {
        let feet = self.player.feet();
        let near = |npc: &&mut Npc| npc.present() && within(npc.actor.feet(), feet, SONG_REACH);
        for npc in self.npcs.iter_mut().filter(near) {
            let tune = npc
                .def
                .events
                .iter()
                .find(|&&(e, _)| flute::ends_tune(e, played));
            if let Some(&(event, _)) = tune {
                npc.trigger(event);
            }
        }
    }

    /// A song played on the Pan Flute: those within `SONG_REACH` hear it,
    /// their `(on song …)`, or `(on song else …)` for a song without one;
    /// those with pockets mind them less; and what it does on the map: monsters there asleep, or dancing, the
    /// rain cleared away for the day, or rain for the day where it can.
    pub(crate) fn sing(&mut self, song: usize) {
        let feet = self.player.feet();
        let heard = |npc: &&mut Npc| npc.present() && within(npc.actor.feet(), feet, SONG_REACH);
        let effect = assets::SONGS[song].map;
        self.grade = melody::grade(assets::SONGS[song].notes).points();
        for npc in self.npcs.iter_mut().filter(heard) {
            if npc.monster.is_some() {
                match effect {
                    Some(OnMap::Sleep) => (npc.asleep, npc.danced) = (true, false),
                    Some(OnMap::Dance) => (npc.asleep, npc.danced) = (false, true),
                    _ => {}
                }
            }
            let event = assets::SONGS[song].event;
            let own = npc.def.events.iter().any(|&(e, _)| e == event);
            npc.trigger(if own { event } else { SONG_ELSE });
        }
        self.distract();
        if let Some(OnMap::Visit { map, who }) = effect {
            self.visit(map, who);
        }
        let raining = usize::from(assets::RAINING);
        let falls = self.map.rain() || self.map.snow();
        let rains = match effect {
            Some(OnMap::Clear) if self.flags[raining] => false,
            Some(OnMap::Rain) if !self.flags[raining] && falls => true,
            _ => return,
        };
        self.flags[raining] = rains;
        self.weather = self.weather_here();
        // The clouds part in a flash; rain, or hard snow, just starts.
        if !rains {
            self.flash = npc::FLASH_TICKS;
        }
    }
}
