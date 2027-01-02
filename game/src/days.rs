//! From map to map and from day to day: entering, sleeping, waking, the
//! light, the weather and the music.

use defs::MAX_NPCS;
use embedded_graphics::prelude::*;

use crate::{
    DAWN, FADE, Game, TICKS_PER_SECOND,
    actor::{self, Actor, Dir, Sprite},
    assets::{self, NINJA, Sfx, Warp},
    audio::AudioEvent,
    birds, grown, leaves,
    map::{Map, feet_on},
    npc::{self, Pick},
    npcs, prints, weather,
};

/// Asleep: a moment in bed, the fade out, dark while the chime plays, the
/// fade in, a moment in bed, getting up, in ticks.
const IN_BED: u16 = 30;
const DARK: u16 = 120;
const GET_UP: u16 = 16;
pub(crate) const SLEEP_TICKS: u16 = IN_BED + FADE + DARK + FADE + IN_BED + GET_UP;
/// Waking up, a script's `(wake)`: in bed, dark, about to fade in.
pub(crate) const WAKE: u16 = IN_BED + FADE + DARK;
/// How long the music takes to come back after a night's sleep, in ticks.
const MUSIC_BACK: u16 = 2 * TICKS_PER_SECOND as u16;
/// How many maps back those beaten stay beaten, till a night's sleep.
pub(crate) const LEFT: usize = 3;
const _: () = assert!(MAX_NPCS <= u128::BITS as usize);
/// It rains one day in so many, after a night's sleep.
const RAINY_DAYS: u32 = 4;

impl Game {
    /// The music just started silent, and coming up over `ticks`.
    pub(crate) fn music_up(&mut self, ticks: u16) {
        let ms = (u32::from(ticks) * 1000 / TICKS_PER_SECOND) as u16;
        let _ = self
            .audio
            .push(AudioEvent::MusicVolume { volume: 0, ms: 0 });
        let _ = self.audio.push(AudioEvent::MusicVolume { volume: 255, ms });
    }

    /// The leader lies in bed, the screen fades out to the chime and back in,
    /// and they get up and walk back where they got in from.
    pub(crate) fn update_sleep(&mut self) {
        let Some(sleep) = &mut self.sleep else {
            return;
        };
        sleep.ticks += 1;
        let (t, from, dir) = (sleep.ticks, sleep.from, sleep.dir);
        // Tucked in, the head on the pillow above the foot of the bed.
        let pillow = sleep.pillow * actor::SUBPX;
        let up = SLEEP_TICKS - GET_UP;
        (self.player.pos, self.player.dir, self.player.walk) = if t < up {
            (pillow, Dir::Down, 0)
        } else {
            let walked = i32::from(t - up);
            let pos = pillow + (from - pillow) * walked / i32::from(GET_UP);
            (pos, Dir::towards(pillow, from), u32::from(t - up) + 1)
        };
        // The music fades out to the chime, and back in after it.
        let ms = |ticks: u16| (u32::from(ticks) * 1000 / TICKS_PER_SECOND) as u16;
        if t == 1 {
            let fade = AudioEvent::MusicVolume {
                volume: 0,
                ms: ms(IN_BED + FADE),
            };
            let _ = self.audio.push(fade);
        }
        if t == WAKE + 1 {
            let fade = AudioEvent::MusicVolume {
                volume: 255,
                ms: ms(MUSIC_BACK),
            };
            let _ = self.audio.push(fade);
        }
        if t == IN_BED + FADE {
            self.play(Sfx::Rest);
            // Some days it rains.
            let raining = npc::roll(&mut self.rng).is_multiple_of(RAINY_DAYS);
            self.flags[usize::from(assets::RAINING)] = raining;
            self.weather = self.weather_here();
            self.leaves = leaves::Leaves::new(self.map.leaves());
            // The map's own script decides the weather again.
            if let Some(init) = self.npcs.iter_mut().find(|n| n.def.name == ":init") {
                init.restart();
            }
            self.nights = self.nights.wrapping_add(1);
            // Calm again: their limit breaks' gauges are empty.
            for stats in (self.party.iter_mut())
                .chain(&mut self.waiting)
                .chain(&mut self.bench)
            {
                stats.limit = stats.limit.map(|_| 0);
            }
            // Who Call★ woke is rested.
            self.cards.resting.clear();
            // So are all those beaten, wherever; here, next time.
            self.left.clear();
            for npc in &mut self.npcs {
                npc.gone |= core::mem::take(&mut npc.beaten);
            }
            // Who's away is back.
            for &flag in assets::AWAY {
                self.flags[usize::from(flag)] = false;
            }
            // What a script left for tomorrow, like an egg.
            for &(tonight, tomorrow) in assets::TOMORROW {
                if core::mem::take(&mut self.flags[usize::from(tonight)]) {
                    self.flags[usize::from(tomorrow)] = true;
                }
            }
        }
        if t >= SLEEP_TICKS {
            (self.player.pos, self.player.dir, self.player.walk) = (from, dir, 0);
            self.sleep = None;
        }
    }

    /// How light the screen is, in eighths: darker while asleep, or a
    /// game loaded lighting up.
    pub(crate) fn light(&self) -> u8 {
        let dawn = 8 - (8 * self.dawn / DAWN) as u8;
        let Some(sleep) = &self.sleep else {
            return self.scene_light.0.min(dawn);
        };
        // In bed, fading out, dark, fading in, in bed again.
        let t = sleep.ticks.saturating_sub(IN_BED);
        let dark = if t < FADE {
            t
        } else if t < FADE + DARK {
            FADE
        } else {
            (2 * FADE + DARK).saturating_sub(t)
        };
        (8 - 8 * dark / FADE) as u8
    }

    /// Whether the leader lies in bed, tucked in.
    pub(crate) fn in_bed(&self) -> bool {
        self.sleep.is_some_and(|s| s.ticks < SLEEP_TICKS - GET_UP)
    }

    /// Starts the map's music, unless it's playing already.
    pub(crate) fn start_music(&mut self) {
        self.play_music(self.map.music());
    }

    /// Starts `track`, unless it's playing already.
    pub(crate) fn play_music(&mut self, track: Option<u8>) {
        if let Some(track) = track
            && self.music != Some(track)
        {
            self.music = Some(track);
            let _ = self.audio.push(AudioEvent::Music(track));
        }
    }

    /// The weather on this map today.
    pub(crate) fn weather_here(&self) -> weather::Weather {
        let wet = self.flags[usize::from(assets::RAINING)];
        let map = &self.map;
        let wet = wet && (map.rain() || map.snow());
        let mut weather = weather::Weather::new(map.clouds(), wet, map.snow());
        weather.faded = map.faded();
        weather
    }

    /// Whether it's raining on this map: a rainy day, and a map where it
    /// rains.
    pub(crate) fn raining_here(&self) -> bool {
        self.map.rain() && self.flags[usize::from(assets::RAINING)]
    }

    /// As rain starts here, by itself or by a song, or the party comes to
    /// where it's raining: tells everyone, `(on event rain …)`.
    pub(crate) fn update_rain(&mut self) {
        let raining = self.raining_here();
        if !core::mem::replace(&mut self.wet, raining) && raining {
            for npc in self.npcs.iter_mut() {
                npc.trigger(defs::RAIN);
            }
        }
    }

    /// Moves the player through `warp` to another map.
    pub(crate) fn enter(&mut self, warp: &Warp) {
        self.arrive(Map::new(assets::MAPS[usize::from(warp.map)]), warp);
    }

    /// The player on `map`, `warp`'s, where it leads.
    pub(crate) fn arrive(&mut self, map: Map, warp: &Warp) {
        // Off the start screen's map, it's gone.
        self.title = None;
        // What lasts only while the player's there, like ice, is gone.
        for &flag in assets::HERE {
            self.flags[usize::from(flag)] = false;
        }
        for &name in assets::HELD_HERE {
            self.held[usize::from(name)] = 0;
        }
        self.wet = false;
        self.leave_ride();
        let beaten = self.leave_for(&map);
        self.map = map;
        self.map.grow(&mut self.rng);
        (self.npcs, self.guest, self.under) = (npcs(&self.map), false, None);
        for (i, npc) in self.npcs.iter_mut().enumerate() {
            npc.beaten = beaten & 1 << i != 0;
            npc.hidden |= npc.beaten;
        }
        let to = self.furnish().unwrap_or(warp.to);
        self.rare_monsters();
        self.birds = birds::spawn(self.map.birds());
        self.leaves = leaves::Leaves::new(self.map.leaves());
        self.weather = self.weather_here();
        self.prints = prints::Prints::default();
        self.announce(warp.map);
        let ways = assets::MAPS.iter().flat_map(|map| map.warps);
        for flag in ways.filter(|w| w.map == warp.map).filter_map(|w| w.visited) {
            self.flags[usize::from(flag)] = true;
        }
        let dir = warp.facing.unwrap_or(self.player.dir);
        self.player = Actor::new(Sprite::Character(NINJA), &self.map, to, 0, dir);
        self.arrived = self.map.warp_at(self.player.feet());
        self.still = true;
        self.scatter_monsters();
        self.puffs.clear();
        self.spark = None;
        self.emotes.clear();
        self.bubble = None;
        self.notes_up.clear();
        // Left in the dark, `(fade out)`: it gets light again here.
        self.scene_light.0 = if self.scene_light.0 == 0 { 0 } else { 8 };
        self.scene_light.1 = 8;
        (self.slide, self.reveal, self.scan.1, self.lantern) = (None, None, 0, false);
        (self.leaning, self.pushing) = (None, None);
        (self.brink, self.jump) = (None, None);
        self.pose = None;
        // A new game's morning in bed doesn't come along to a save.
        (self.dialogue, self.sleep) = (None, None);
        (self.shift, self.shift_to) = (Point::zero(), Point::zero());
        (self.camera_on, self.panning) = (None, false);
        self.staged.clear();
        (self.pick, self.bumped, self.fishing) = (Pick::None, None, None);
        self.stock_pond();
        self.start_music();
        self.rejoin_ride();
        self.reset_trail();
        self.settle();
    }

    /// Leaves for `map`, keeping in mind who was beaten here. Returns who was
    /// beaten there, a bit an NPC, if it's this one or one of those left
    /// last; nobody on one that's grown anew, with others on it.
    fn leave_for(&mut self, map: &Map) -> u128 {
        let (here, there) = (self.map.data(), map.data());
        let beaten_here = (self.npcs.iter().enumerate())
            .filter(|(_, npc)| npc.beaten)
            .fold(0, |beaten, (i, _)| beaten | 1 << i);
        let beaten = if core::ptr::eq(here, there) {
            beaten_here
        } else {
            let back = (self.left.iter()).position(|&(left, _)| core::ptr::eq(left, there));
            let beaten = back.map_or(0, |i| self.left.remove(i).1);
            if self.left.is_full() {
                self.left.pop();
            }
            let _ = self.left.insert(0, (here, beaten_here));
            beaten
        };
        if there.grown { 0 } else { beaten }
    }

    /// On a floor just grown: what's on the map goes to its place there, the
    /// ways in and on where they are, monsters anywhere, see
    /// [`Game::scatter_monsters`], and the rest, chests above all, out of
    /// the way; more than fit aren't there this time. The chests are shut
    /// again. Returns where the party comes in, if it's such a floor.
    fn furnish(&mut self) -> Option<Point> {
        let floor = self.map.floor()?;
        let mut nooks = floor.nooks.iter();
        for npc in &mut self.npcs {
            let (at, level) = match npc.def.name {
                grown::WAY_IN => (floor.start, 0),
                grown::WAY_ON => (floor.end, 0),
                name if npc.def.random || name.starts_with(':') => continue,
                _ => match nooks.next() {
                    Some(&nook) => nook,
                    None => {
                        npc.gone = true;
                        continue;
                    }
                },
            };
            npc.place(feet_on(at), &self.map);
            npc.actor.level = level;
            if let Some(open) = npc.def.chest {
                self.flags[usize::from(open)] = false;
            }
        }
        Some(feet_on(floor.start + Point::new(0, 1)))
    }

    /// Taken to `warp`'s map in the dark, the leader lying in a bed there,
    /// see [`Game::wake_here`] and [`npc::Op::WakeAt`].
    pub(crate) fn wake_at(&mut self, warp: &Warp) {
        self.enter(warp);
        self.wake_here();
    }

    /// The leader wakes in the bed nearest (an NPC whose script has
    /// `(sleep)`): the screen fades in from dark, and they get up to where
    /// they stood.
    pub(crate) fn wake_here(&mut self) {
        // Its music silent till the screen fades in, see [`Game::update_sleep`].
        let _ = self
            .audio
            .push(AudioEvent::MusicVolume { volume: 0, ms: 0 });
        let (feet, from, dir) = (self.player.feet(), self.player.pos, self.player.dir);
        let bed = (self.npcs.iter())
            .filter(|n| n.def.ops.iter().any(|op| matches!(op, npc::Op::Sleep)))
            .min_by_key(|n| {
                let d = n.actor.feet() - feet;
                d.x * d.x + d.y * d.y
            });
        match bed {
            Some(bed) => {
                self.sleep = Some(npc::Sleep {
                    pillow: bed.pillow(),
                    from,
                    dir,
                    ticks: WAKE,
                })
            }
            None => {
                let _ = self.traps.push("wake: no bed there, nothing with (sleep)");
            }
        }
    }
}
