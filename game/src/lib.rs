//! Platform-independent game logic and rendering.
//!
//! Frontends call [`Game::update`] [`TICKS_PER_SECOND`] times per second and
//! [`Game::draw`] whenever they want a frame. The game draws into any
//! `DrawTarget<Color = Rgb565>` and adapts the visible area to its size.
#![cfg_attr(not(test), no_std)]

mod actor;
mod adpcm;
mod assets;
pub mod audio;
mod battle;
#[cfg(test)]
mod bench;
mod birds;
#[cfg(test)]
mod card_bench;
mod cards;
mod case;
mod cube;
mod dark;
mod dialogue;
mod duel;
mod fishing;
mod flow;
mod flute;
mod items;
mod leaves;
mod map;
mod melody;
mod menu;
mod npc;
mod save;
mod scaled;
#[cfg(test)]
mod scripted;
mod skills;
mod sweep;
mod title;
mod ui;
mod weather;
#[cfg(test)]
mod world;

use core::{cell::Cell, fmt::Write};

use embedded_graphics::{
    mono_font::{MonoTextStyleBuilder, ascii::FONT_6X10},
    pixelcolor::Rgb565,
    prelude::*,
    primitives::Rectangle,
    text::{Baseline, Text},
};

use actor::{Actor, Dir, SUBPX, Sprite, overlaps};
use assets::{NINJA, Sfx, Warp};
use audio::AudioEvent;
use battle::{Battle, Fighter, JOIN_DISTANCE, MAX_ENEMIES, Outcome, Pose, Strike};
use dialogue::Dialogue;
use duel::{Duel, Taken};
use fishing::Fishing;
use flute::OnMap;
use items::{Gain, MAX_PARTY, Party, Slot, Stats};
use map::Map;
use menu::{Action, Menu};
use npc::{CastAt, Fight, Npc, Pick, Sleep, World};
pub use save::{SAVE_SIZE, SLOTS};
use save::{Save, SlotAction, Slots};
pub use scaled::Scaled;
use scaled::{Dim, GRAY_FULL, Gray, SHADOW_SIZE, SWAY_MAX, Shade, Wave};
use title::{Choice, Title, TitleAction};

/// Logic updates per second.
pub const TICKS_PER_SECOND: u32 = 60;

/// Height the slot screen needs, in game pixels.
const SLOTS_HEIGHT: u32 = 120;
/// Pixel scales cycled with the joystick press.
const SCALES: [u32; 3] = [1, 2, 3];
const SCALE_LABELS: [&str; 3] = ["1x", "2x", "3x"];
const DEFAULT_SCALE: usize = 1;
/// Ticks the joystick press must be held, without a direction, to change
/// the scale; easy to press by accident otherwise.
const ZOOM_HOLD: u32 = TICKS_PER_SECOND;
/// Up or down held in a list moves on by itself: after this many ticks,
/// then every few.
const REPEAT_DELAY: u16 = 24;
const REPEAT_EVERY: u16 = 5;

/// Walking speed in sub-pixels per tick (1 px per tick).
const SPEED: i32 = SUBPX;
/// How far ahead of the leader A reaches a monster, to strike first:
/// further than touching it, so there's room to stop short.
const FIRST_STRIKE: u32 = 16;
/// Steps every two ticks running, one and a half a tick, as the party
/// does unless B is held to walk, as in the newer Chrono Trigger: each a
/// step of the trail, so those following keep their distance.
const RUN: [usize; 2] = [1, 2];
/// Pixels a tick on ice.
const SLIDE: usize = 2;
/// How far around Scan★ reveals what's hidden, in pixels.
const REVEAL: i32 = 56;
/// Ticks Scan★ shows in battle what a monster would take, once its look
/// is all in.
const HINT_TICKS: u16 = TICKS_PER_SECOND as u16;

/// Whether `a` is within `r` pixels of `b`.
fn within(a: Point, b: Point, r: i32) -> bool {
    let d = a - b;
    d.x * d.x + d.y * d.y <= r * r
}
/// Ticks leaning on a block before it moves.
const PUSH_LEAN: u16 = 20;
/// Ticks leaning over a gap before jumping it, see [`MapData::gaps`].
const JUMP_LEAN: u16 = 16;
/// The farthest a jump goes, in pixels, and how fast.
const MAX_JUMP: i32 = 48;
const JUMP_SPEED: u8 = 2;
/// How high a jump goes over the middle of a gap, in pixels.
const JUMP_HEIGHT: i32 = 10;
/// How fast a spark runs, in pixels a tick, how far apart the glints it
/// leaves are, in ticks, and how long they last.
const SPARK_SPEED: i32 = 2;
/// How far a song on the Pan Flute is heard, in pixels.
const SONG_REACH: i32 = 64;
/// How many ticks the action buttons' hint takes to fade in or out.
const HINT_FADE: u8 = 8;

/// What Y does here, see [`Game::y_does`].
enum YDoes {
    /// Casts at someone ahead who takes spells.
    Npc(usize),
    /// Ice at water ahead, on this tile.
    Water(Point),
    /// Around the leader: Scan★, if it's known; Fire, on a dark map not
    /// yet lit, if someone can cast it; or the flute.
    Around { reveal: bool, light: bool },
}

/// The action buttons' hint in the corner, see [`Game::draw_hints`].
#[derive(Clone, Copy, Default)]
struct Hints {
    /// Whether A, and Y, would do something here; X, open the bag on what
    /// just came, see [`Game::recent`].
    a: bool,
    y: bool,
    x: bool,
    /// How far it's faded in, to `HINT_FADE`.
    fade: u8,
}

/// The event of `(on song else …)`: a song heard without a section of its
/// own.
const SONG_ELSE: &str = "song:else";
const SPARK_GLINTS: u16 = 2;
const SPARK_FADE: u16 = 7 * SPARK_GLINTS;
/// How long the arc behind a spark is, in ticks of its run, and the
/// colour it glows.
const SPARK_ARC: u16 = 14;
const SPARK_GLOW: Rgb565 = Rgb565::new(31, 56, 6);

/// A spark running along a line on the map ([`npc::Op::Spark`]), leaving
/// glints behind it: its points, ticks since it set off and when it
/// stopped, at a plate with nothing on it or the end.
pub struct Spark {
    line: &'static [Point],
    ticks: u16,
    stopped: Option<u16>,
}

impl Spark {
    pub fn new(line: &'static [Point]) -> Self {
        Self {
            line,
            ticks: 0,
            stopped: None,
        }
    }

    /// Where it is `ticks` after setting off; `None` past the end.
    fn at(&self, ticks: u16) -> Option<Point> {
        let mut left = i32::from(ticks) * SPARK_SPEED;
        for pair in self.line.windows(2) {
            let d = pair[1] - pair[0];
            let len = d.x.abs().max(d.y.abs());
            if left <= len {
                return Some(pair[0] + d * left / len.max(1));
            }
            left -= len;
        }
        None
    }

    /// A crackling arc along the line just behind it, while it runs, and
    /// glints where it's been lately, each through its frames.
    fn draw<D: DrawTarget<Color = Rgb565>>(&self, d: &mut D) -> Result<(), D::Error> {
        use embedded_graphics::primitives::{Line, PrimitiveStyle};
        let head = self.stopped.unwrap_or(self.ticks);
        if self.stopped.is_none() {
            // Kinks every couple of pixels, jumping about every other tick.
            let jitter = |t: u16| {
                let h =
                    u32::from(t).wrapping_mul(2_654_435_761) ^ (u32::from(self.ticks / 2) * 40_503);
                let h = h ^ (h >> 13);
                Point::new((h % 7) as i32 - 3, ((h >> 8) % 7) as i32 - 3)
            };
            let kinks = (head.saturating_sub(SPARK_ARC)..=head).rev();
            let kinks = kinks.filter_map(|t| Some(self.at(t)? + jitter(t) * i32::from(t != head)));
            let mut last = None;
            for at in kinks {
                if let Some(from) = last {
                    for (color, width) in [(SPARK_GLOW, 3), (ui::WHITE, 1)] {
                        let style = PrimitiveStyle::with_stroke(color, width);
                        Line::new(from, at).into_styled(style).draw(d)?;
                    }
                }
                last = Some(at);
            }
        }
        let since = self.ticks.saturating_sub(SPARK_FADE - 1);
        for t in (since..=head).filter(|t| t % SPARK_GLINTS == 0) {
            if let Some(at) = self.at(t) {
                let age = (self.ticks - t) / SPARK_GLINTS * battle::FX_FRAME;
                battle::draw_effect(d, &assets::FX_GLINT, 10, at, age)?;
            }
        }
        Ok(())
    }
}
/// Ticks music notes rise, see [`npc::Op::Notes`].
const MUSIC_TICKS: u16 = 45;
/// Ticks a script's `(emote …)` bubble shows.
const EMOTE_TICKS: u16 = 90;
/// Gear got is held up this many ticks, rising half a pixel a tick for
/// the first of them, blinking for the last.
const HOLD_TICKS: u16 = 72;
const HOLD_RISE: u16 = 12;
const HOLD_BLINK: u16 = 24;
/// Ticks a script's `(lead …)` walks the party at most, in case they
/// never get there.
const LEAD_TICKS: u16 = 10 * TICKS_PER_SECOND as u16;
/// How many pixels off a wall in the way can be to still slip past it.
const SLIP: i32 = 4;
/// Most NPCs on a map, `build.rs` checks it.
const MAX_NPCS: usize = 40;
/// Those on the map to draw, and who each is in a battle.
type Actors<'a> = heapless::Vec<(&'a Actor, Option<Fighter>), { MAX_NPCS + MAX_PARTY }>;
/// Party members walk this many steps (pixels walked) behind each other.
const FOLLOW_GAP: usize = 16;
/// Asleep: a moment in bed, the fade out, dark while the chime plays, the
/// fade in, a moment in bed, getting up, in ticks.
const IN_BED: u16 = 30;
const FADE: u16 = 30;
const DARK: u16 = 120;
const GET_UP: u16 = 16;
const SLEEP_TICKS: u16 = IN_BED + FADE + DARK + FADE + IN_BED + GET_UP;
/// Waking up, a script's `(wake)`: in bed, dark, about to fade in.
pub(crate) const WAKE: u16 = IN_BED + FADE + DARK;
/// How long the music takes to come back after a night's sleep, in ticks.
const MUSIC_BACK: u16 = 2 * TICKS_PER_SECOND as u16;
/// A game loaded starts dark and silent: ticks the screen takes to light
/// up, and the music to come up.
const DAWN: u16 = TICKS_PER_SECOND as u16;
const DAWN_MUSIC: u16 = 2 * TICKS_PER_SECOND as u16;
/// How far down from a bed's top the leader lies, and how much of them
/// shows: the head.
pub(crate) const TUCK: i32 = 3;
const HEAD: u32 = 9;
/// How far the party spreads out for a battle: to the side, and back.
const SPREAD: i32 = 24;
const BACK: i32 = 6;
/// How fast someone out of line catches up, in sub-pixels per tick: twice
/// the walking speed.
const CATCH_UP: i32 = 2 * SPEED;
/// The player's last steps, enough for everyone following.
/// Steps run back after fleeing a battle, two a tick.
const RETREAT: usize = 2 * battle::FLEE_TICKS as usize;
/// How far the camera may move to show a battle, in steps of two pixels,
/// and a monster walk to be seen, in steps of four.
const CAMERA_REACH: i32 = 24;
/// Pixels a tick the camera pans at most, following an NPC for a script.
const PAN: i32 = 3;
const MONSTER_REACH: i32 = 16;
/// How long the party sparkles after a script heals it.
const HEAL_TICKS: u16 = 48;
/// Room a battle's camera leaves above the monster touched if it can: a
/// damage number's height, and a bit.
const HEADROOM: i32 = 14;
/// How long a note like "Got Big Sword" stays up, and one of learning
/// something, which is easy to miss while walking off.
const NOTE_TICKS: u32 = 2 * TICKS_PER_SECOND;
const LONG_NOTE_TICKS: u32 = 4 * TICKS_PER_SECOND;
/// Ticks Scan★'s wave takes to start, and then its grey to come in; the
/// other way round on dispel.
const SCAN_RAMP: u8 = 30;
/// How long after a note like "Got Big Sword" X still opens the bag on it.
const RECENT_TICKS: u16 = 2 * TICKS_PER_SECOND as u16;
/// Room left between fighters, in pixels.
const GAP: i32 = 3;
/// A line for the console, see [`Game::take_logs`].
pub type Log = heapless::String<96>;
/// Size of a character's sprite.
const SPRITE: Size = Size::new(16, 16);
const TRAIL: usize = FOLLOW_GAP * (MAX_PARTY - 1) + 1 + RETREAT;
/// Walking further than this (in pixels) from someone talking closes the
/// text; for someone further off when it started, this much further.
const TALK_RANGE: i32 = 48;
/// How far ahead Y casts on the field, in pixels from the feet: three
/// tiles, like Golden Sun's Psynergy.
const CAST_REACH: i32 = 48;
const TALK_SLACK: i32 = 8;
/// Length of the fade between maps in ticks; the map changes halfway.
const TRANSITION: u8 = 24;
/// It rains one day in so many, after a night's sleep.
const RAINY_DAYS: u32 = 4;
/// Around maps smaller than the screen, the dark of the interior tilesets.
const BACKDROP: Rgb565 = Rgb565::new(20 >> 3, 27 >> 2, 27 >> 3);

/// State of the console buttons.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Buttons {
    pub up: bool,
    pub down: bool,
    pub left: bool,
    pub right: bool,
    /// Joystick press.
    pub center: bool,
    pub a: bool,
    pub b: bool,
    pub x: bool,
    pub y: bool,
    /// Set by the game on a direction it presses again while held: lists
    /// don't go round from one end to the other on those.
    pub repeat: bool,
}

impl Buttons {
    /// Buttons that are down now but weren't in `before`.
    fn pressed_since(self, before: Buttons) -> Buttons {
        Buttons {
            up: self.up && !before.up,
            down: self.down && !before.down,
            left: self.left && !before.left,
            right: self.right && !before.right,
            center: self.center && !before.center,
            a: self.a && !before.a,
            b: self.b && !before.b,
            x: self.x && !before.x,
            y: self.y && !before.y,
            repeat: false,
        }
    }

    /// Whether any button is down.
    fn any(self) -> bool {
        let Buttons {
            up,
            down,
            left,
            right,
            center,
            a,
            b,
            x,
            y,
            repeat: _,
        } = self;
        up || down || left || right || center || a || b || x || y
    }
}

/// A note at the top for a moment, or till A: what was got, as (item or
/// card, how many); or a line, like what a battle won brought, icons in
/// it, scrolling if it doesn't fit, lingering if it's about learning, and
/// what it names got first.
#[derive(Clone, Debug, PartialEq, Eq)]
enum Note {
    Got(Gain, u8),
    Line(battle::Line, bool, Option<Gain>),
}

impl Note {
    /// What X opens the bag on while it's up, or a moment after: what
    /// it's about, see [`Game::recent`].
    fn gain(&self) -> Option<Gain> {
        match self {
            Note::Got(gain, _) => Some(*gain),
            Note::Line(.., gain) => *gain,
        }
    }

    /// How long it stays up on a view `width` wide: a line, long enough
    /// to scroll through once.
    fn ticks(&self, width: u32) -> u32 {
        match self {
            Note::Got(..) => NOTE_TICKS,
            Note::Line(text, long, _) => {
                let base = if *long { LONG_NOTE_TICKS } else { NOTE_TICKS };
                base.max(ui::marquee_ticks(
                    battle::rich_width(text),
                    line_room(width),
                ))
            }
        }
    }
}

/// Room for a line's text in a note on a view `width` wide.
fn line_room(width: u32) -> u32 {
    width.saturating_sub(8 + 10)
}

/// Where the player was at one point, for the party following it.
#[derive(Clone, Copy, Debug)]
struct Step {
    pos: Point,
    dir: Dir,
    level: u8,
}

pub struct Game {
    map: Map,
    player: Actor,
    npcs: heapless::Vec<Npc, MAX_NPCS>,
    birds: heapless::Vec<birds::Bird, { birds::MAX_BIRDS }>,
    leaves: leaves::Leaves,
    weather: weather::Weather,
    flags: [bool; assets::FLAG_COUNT],
    /// How many of each item the player has.
    inventory: [u8; assets::ITEM_COUNT],
    /// The player's cards, once there are the Cards to keep them in.
    cards: cards::Collection,
    /// A game of cards going on, if any; the world waits meanwhile.
    duel: Option<Duel>,
    /// Fishing, while the player does.
    fishing: Option<Fishing>,
    /// The fish in the map's waters.
    pond: fishing::Pond,
    /// The hand last played, to start with next time.
    hand: heapless::Vec<(u8, u8), { cards::HAND }>,
    /// Cards opponents won, to win back.
    taken: Taken,
    /// Games the party has won against each opponent.
    wins: duel::Wins,
    /// Those who left the party, to come back as they were.
    bench: Party,
    party: Party,
    dialogue: Option<Dialogue>,
    /// The start screen, when the game boots; nothing else goes on then.
    title: Option<Title>,
    /// Open menu; the game is paused while it is.
    menu: Option<Menu>,
    /// Warp being taken and ticks since it started; the game is paused.
    transition: Option<(&'static Warp, u8)>,
    /// Where the player has been, newest first, a step per tick it moved:
    /// the rest of the party walks in its footsteps.
    trail: heapless::Deque<Step, TRAIL>,
    /// The party members after the first, following the player.
    followers: heapless::Vec<Actor, { MAX_PARTY - 1 }>,
    /// The fight going on, if any; the world waits meanwhile.
    battle: Option<Battle>,
    /// Ticks until touching a monster starts a battle again, after fleeing.
    encounter_cooldown: u16,
    /// The party's money.
    gold: u32,
    /// Dice: advanced every tick, so outcomes follow the player's timing.
    rng: u32,
    /// What should be heard since the frontend last asked.
    audio: heapless::Vec<AudioEvent, 8>,
    /// What scripts trapped, see [`Game::take_traps`].
    traps: heapless::Vec<&'static str, 4>,
    /// What was noted for the console, see [`Game::take_logs`].
    logs: heapless::Vec<Log, 4>,
    /// Music track playing.
    music: Option<u8>,
    /// Index into [`SCALES`].
    scale: usize,
    /// Ticks the joystick press has been held alone.
    zoom_hold: u32,
    /// A direction pressed in a list and still held: which, and for how
    /// many ticks.
    repeat: Option<(Dir, u16)>,
    /// The save slot loaded or saved in last: saving starts on it.
    slot: Option<usize>,
    prev: Buttons,
    tick: u32,
    /// Show the scale label until this tick.
    label_until: u32,
    /// Size of the last frame in game pixels, to lay out text.
    view: Cell<Size>,
    /// How much of the map the last frame showed, in its pixels: more than
    /// `view` on an overworld, drawn a scale smaller.
    world_view: Cell<Size>,
    /// How far the camera is off the player, in pixels, e.g. to show a
    /// battle clear of its windows; it eases towards `shift_to`.
    shift: Point,
    shift_to: Point,
    /// The NPC a script has the camera follow, see [`npc::Op::Camera`];
    /// and whether it's panning, there or back, at [`PAN`] at most.
    camera_on: Option<&'static str>,
    panning: bool,
    /// Where whoever just joined comes from: the NPC that had them join.
    joined_at: Option<Point>,
    /// Where each follower stands for a scene, and which way they face,
    /// instead of in line, till the player walks: see [`npc::Stage`].
    staged: heapless::Vec<Step, MAX_PARTY>,
    /// Where a script leads the party, see [`npc::Op::Lead`], and ticks
    /// so far.
    lead: Option<(&'static assets::Warp, u16)>,
    /// Notes like "Got Big Sword", shown one after another, and how long
    /// the first one has been up.
    notes: heapless::Deque<Note, 8>,
    note_ticks: u32,
    /// What a note like "Got Big Sword" is about, or the first a battle
    /// won brought, while it's up or a moment after, and ticks left after
    /// it's gone: X opens the bag on the item, or the Cards on a card.
    recent: Option<(Gain, u16)>,
    /// The item a script gave last, held up when it comes in: the last of
    /// several given at once.
    given: Option<usize>,
    /// Fire cast on a dark map: light round the party till it's left.
    lantern: bool,
    /// The wares of a shop a script opened, while it's open.
    shop: Option<npc::Shop>,
    /// A script waits for the Cards opened to give cards away, `give`, to
    /// close.
    giving: bool,
    give: Option<case::Giving>,
    /// Card★ from the menu: who casts it, the skill, the cards.
    redeem: Option<(usize, usize, case::Redeeming)>,
    /// The monster sneaked up on, as (NPC, monster), while a skill to
    /// strike first with is chosen.
    sneaking: Option<(usize, u16)>,
    /// How the party stands on the map, a script's `(pose …)`.
    pose: Option<Pose>,
    /// An item just got held up over the leader's head, as in Lufia II:
    /// which, and ticks since.
    holding: Option<(usize, u16)>,
    /// Which way the leader slides on ice, see [`Game::slide_step`].
    slide: Option<Dir>,
    /// Leaning over a gap: which way, and for how many ticks; and a jump
    /// over one: which way, pixels to go. See [`Game::leap`].
    brink: Option<(Dir, u16)>,
    jump: Option<(Dir, u8)>,
    /// Where Scan★ revealed what's hidden around (the leader's feet then):
    /// it lasts till they step out of `REVEAL` pixels of it.
    reveal: Option<Point>,
    /// Where Scan★ was cast last, and how far its look has come in, to
    /// `2 * SCAN_RAMP`: the wave first, then the grey; back out once
    /// it's dispelled.
    scan: (Point, u8),
    /// Ticks since Scan★'s look came all in, in battle, while it shows
    /// what a monster would take, see [`battle::Battle::hint`].
    scan_hint: Option<u16>,
    /// An item a script asks the player to pick, like a key for a door.
    pick: Pick,
    /// The NPC the player is walking into, to run its `touch` section once
    /// per bump.
    bumped: Option<usize>,
    /// A block the leader leans on, see [`NpcDef::push`], and for how many
    /// ticks; and one sliding: which, which way, pixels to go.
    leaning: Option<(usize, u16)>,
    pushing: Option<(usize, Dir, u8)>,
    /// The exit the player arrived standing on, like stairs that lead both
    /// ways: it waits until they step off it.
    arrived: Option<&'static Warp>,
    /// What the save slots hold, and a save for the frontend to store, see
    /// [`Game::take_save`].
    saves: [Option<Save>; SLOTS],
    to_store: Option<(usize, heapless::Vec<u8, SAVE_SIZE>)>,
    /// The load screen, or the save screen a save point opened.
    slots: Option<Slots>,
    /// A script waits for the save screen to close.
    saving: bool,
    /// Play time, in ticks.
    play_ticks: u32,
    /// The leader asleep in a bed, a script's `(sleep)`.
    sleep: Option<Sleep>,
    /// Ticks since a script healed the party, while it sparkles.
    healing: Option<u16>,
    /// How far the player can go from who's talking before it closes, see
    /// [`TALK_RANGE`], while someone is.
    talk_range: Option<i32>,
    /// A spell cast on the map, see [`Pick::Casting`]: which, where,
    /// ticks since, and by whom in the party, arms up till it's done.
    spell_fx: Option<(usize, Point, u16, usize)>,
    /// Puffs of smoke where NPCs vanished, and ticks since.
    puffs: heapless::Vec<(Point, u16), 4>,
    /// A spark running along a line, see [`Spark`].
    spark: Option<Spark>,
    /// The Pan Flute up, see [`flute`].
    flute: Option<flute::Flute>,
    /// A song a script is teaching, `SONGS[n]`, till the flute's put away.
    teach: Option<u16>,
    hints: Hints,
    /// A scene's light in eighths, and what it fades to, see
    /// [`npc::Op::Fade`]; as usual again on another map.
    scene_light: (u8, u8),
    /// Ticks the screen is white, see [`npc::Op::Flash`].
    flash: u8,
    /// Ticks left of a game loaded lighting up, see [`DAWN`].
    dawn: u16,
    /// Bubbles over heads, see [`npc::Op::Emote`]: whose, which, and ticks
    /// since.
    emotes: heapless::Vec<(npc::Bubbler, u8, u16), 4>,
    /// Notes rising, see [`npc::Op::Notes`]: from where, and ticks since.
    notes_up: heapless::Vec<(Point, u16), 8>,
    /// A battle a script asked for, while it's on, and how it went.
    fight: Fight,
    /// Where Y put the dialogue box: at the top, or not; out of the
    /// player's way until then, and again after walking on.
    dialogue_top: Option<bool>,
}

#[cfg(test)]
impl Default for Game {
    fn default() -> Self {
        Self::new()
    }
}

impl Game {
    /// A new game where it begins, standing there with the hero, without
    /// its scene: for tests.
    #[cfg(test)]
    pub fn new() -> Self {
        let begins = &assets::SCRIPT_WARPS[assets::NEW_GAME];
        Self::with_map(Map::new(assets::MAPS[usize::from(begins.map)]), begins.to)
    }

    /// The start screen, with what the frontend stored in each save slot
    /// (empty or anything unreadable is an empty slot).
    pub fn boot(stored: [&[u8]; SLOTS]) -> Self {
        let mut game = Self::title_screen();
        game.saves = stored.map(Save::decode);
        game.title = Some(Title::new(save::latest(&game.saves).is_some()));
        game
    }

    /// Before anything: on the start screen's map, its script running,
    /// nobody in the party yet.
    fn title_screen() -> Self {
        let mut game = Self::with_map(Map::new(&assets::TITLE), Point::zero());
        game.party.clear();
        game
    }

    /// A new game: the start screen's script's new-game, the start screen
    /// still behind it; it ends taking the leader where the game begins.
    fn begin(&mut self) {
        for npc in &mut self.npcs {
            npc.trigger("new-game");
        }
    }

    /// The start screen: the cube turns; the choices, or the Credits
    /// (`start.lisp`'s script, read on with A or B).
    fn update_title(&mut self, pressed: Buttons) {
        let Some(title) = &mut self.title else {
            return;
        };
        title.turn_on();
        // Its script runs all along: its music, its Credits.
        if self.dialogue.is_some() || self.npcs.iter().any(Npc::busy) {
            let width = self.view.get().width;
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

    /// Zooms in as far as a `screen` that size still shows 120 pixels each
    /// way, as a 240×240 screen does at 2×: 1× on a 128×128 one.
    pub fn fit(&mut self, screen: Size) {
        let side = screen.width.min(screen.height);
        self.scale = SCALES.iter().rposition(|&s| side / s >= 120).unwrap_or(0);
    }

    /// A save for the frontend to store: the slot and its bytes, none if
    /// the save was deleted. Check after every update.
    pub fn take_save(&mut self) -> Option<(usize, heapless::Vec<u8, SAVE_SIZE>)> {
        self.to_store.take()
    }

    /// Saves the game in `slot`, as it stands.
    fn save_to(&mut self, slot: usize) {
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
            bench: self.bench.clone(),
            party: self.party.clone(),
            order: save::latest(&self.saves)
                .and_then(|i| self.saves[i].as_ref())
                .map_or(0, |latest| latest.order + 1),
        };
        self.to_store = Some((slot, save.encode()));
        self.saves[slot] = Some(save);
        self.slot = Some(slot);
        self.play(Sfx::Item);
    }

    fn delete_save(&mut self, slot: usize) {
        self.saves[slot] = None;
        self.to_store = Some((slot, heapless::Vec::new()));
        self.play(Sfx::Close);
    }

    /// Starts over from `save`, or a new game from the start screen; the
    /// saves stay.
    fn start(&mut self, save: Option<Save>) {
        let saves = core::mem::take(&mut self.saves);
        // Buttons still held from choosing don't press anything again.
        let (scale, prev) = (self.scale, self.prev);
        *self = Self::title_screen();
        (self.saves, self.scale, self.prev) = (saves, scale, prev);
        if save.is_none() {
            self.title = Some(Title::new(save::latest(&self.saves).is_some()));
            self.begin();
        }
        if let Some(save) = save {
            (self.flags, self.inventory, self.cards) = (save.flags, save.inventory, save.cards);
            (self.hand, self.taken, self.bench) = (save.hand, save.taken, save.bench);
            self.wins = save.wins;
            (self.gold, self.party, self.play_ticks) = (save.gold, save.party, save.ticks);
            self.enter(&Warp {
                area: Rectangle::zero(),
                map: save.map as u8,
                to: save.feet,
                facing: Some(save.dir),
                secret: false,
            });
            self.player.level = save.level;
            self.reset_trail();
            // Dark and silent, and coming up.
            self.dawn = DAWN;
            self.music_up(DAWN_MUSIC);
        }
        self.play(Sfx::Open);
    }

    /// The music just started silent, and coming up over `ticks`.
    fn music_up(&mut self, ticks: u16) {
        let ms = (u32::from(ticks) * 1000 / TICKS_PER_SECOND) as u16;
        let _ = self
            .audio
            .push(AudioEvent::MusicVolume { volume: 0, ms: 0 });
        let _ = self.audio.push(AudioEvent::MusicVolume { volume: 255, ms });
    }

    /// The leader lies in bed, the screen fades out to the chime and back in,
    /// and they get up and walk back where they got in from.
    fn update_sleep(&mut self) {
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
            for plot in assets::PLOTS {
                plot.grow(&mut self.flags);
            }
            // Some days it rains.
            let raining = npc::roll(&mut self.rng).is_multiple_of(RAINY_DAYS);
            self.flags[usize::from(assets::RAINING)] = raining;
            self.weather = self.weather_here();
            self.leaves = leaves::Leaves::new(self.map.leaves());
            // The map's own script decides the weather again.
            if let Some(init) = self.npcs.iter_mut().find(|n| n.def.name == ":init") {
                init.restart();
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
    fn light(&self) -> u8 {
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
    fn in_bed(&self) -> bool {
        self.sleep.is_some_and(|s| s.ticks < SLEEP_TICKS - GET_UP)
    }

    /// Whether the dialogue box goes at the top: where Y put it, or out of
    /// the player's way.
    fn dialogue_top(&self) -> bool {
        let view = self.world_view.get();
        let player_y = self.player.px().y + 8 - self.camera(view).y;
        self.dialogue_top
            .unwrap_or(player_y > view.height as i32 / 2)
    }

    /// What a choice on the slot screen does.
    fn on_slots(&mut self, action: SlotAction) {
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

    /// A new game with the player's feet at `feet`.
    fn with_map(map: Map, feet: Point) -> Self {
        let mut game = Self {
            player: Actor::new(Sprite::Character(NINJA), &map, feet, 0, Dir::Down),
            npcs: npcs(&map),
            birds: birds::spawn(map.birds()),
            leaves: leaves::Leaves::new(map.leaves()),
            weather: weather::Weather::new(map.clouds(), false),
            map,
            flags: [false; assets::FLAG_COUNT],
            inventory: [0; assets::ITEM_COUNT],
            cards: cards::Collection::default(),
            duel: None,
            fishing: None,
            pond: fishing::Pond::default(),
            hand: heapless::Vec::new(),
            taken: Taken::new(),
            wins: duel::Wins::new(),
            bench: Party::new(),
            party: Party::from_iter([Stats::new(0)]),
            dialogue: None,
            title: None,
            menu: None,
            transition: None,
            trail: heapless::Deque::new(),
            followers: heapless::Vec::new(),
            battle: None,
            encounter_cooldown: 0,
            gold: 0,
            rng: 0x2545_f491,
            audio: heapless::Vec::new(),
            traps: heapless::Vec::new(),
            logs: heapless::Vec::new(),
            music: None,
            scale: DEFAULT_SCALE,
            zoom_hold: 0,
            repeat: None,
            slot: None,
            prev: Buttons::default(),
            tick: 0,
            label_until: 0,
            view: Cell::new(Size::new(120, 120)),
            world_view: Cell::new(Size::new(120, 120)),
            shift: Point::zero(),
            shift_to: Point::zero(),
            camera_on: None,
            panning: false,
            joined_at: None,
            staged: heapless::Vec::new(),
            lead: None,
            notes: heapless::Deque::new(),
            recent: None,
            given: None,
            lantern: false,
            note_ticks: 0,
            shop: None,
            giving: false,
            give: None,
            redeem: None,
            sneaking: None,
            pose: None,
            pick: Pick::None,
            bumped: None,
            leaning: None,
            pushing: None,
            arrived: None,
            saves: Default::default(),
            to_store: None,
            slots: None,
            saving: false,
            play_ticks: 0,
            sleep: None,
            healing: None,
            puffs: heapless::Vec::new(),
            spark: None,
            flute: None,
            teach: None,
            hints: Hints::default(),
            scene_light: (8, 8),
            dawn: 0,
            holding: None,
            slide: None,
            brink: None,
            jump: None,
            reveal: None,
            scan: (Point::zero(), 0),
            scan_hint: None,
            flash: 0,
            emotes: heapless::Vec::new(),
            notes_up: heapless::Vec::new(),
            spell_fx: None,
            talk_range: None,
            fight: Fight::None,
            dialogue_top: None,
        };
        // Started on an exit, as if arrived there.
        game.arrived = game.map.warp_at(game.player.feet());
        game.stock_pond();
        game.start_music();
        game.reset_trail();
        game.settle();
        game
    }

    /// Everyone following gathers on the player, e.g. after a warp.
    fn reset_trail(&mut self) {
        self.trail.clear();
        self.followers.clear();
        self.record_step();
        self.update_followers(false);
    }

    /// After getting away from a battle: everyone runs back the way they
    /// came, two steps a tick, as far as the trail goes.
    fn retreat(&mut self) {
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

    fn record_step(&mut self) {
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
    fn update_followers(&mut self, walking: bool) {
        if let Some(leader) = self.party.first() {
            let sheet = assets::CHARACTERS[usize::from(leader.character)].sprite;
            self.player.sprite = Sprite::Character(sheet);
        }
        // On an overworld the leader walks alone; the others come back,
        // gathered on the leader, with the next map.
        let members = match self.map.overworld() {
            true => 0,
            false => self.party.len().saturating_sub(1),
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
            let character = usize::from(self.party[i + 1].character);
            let sprite = Sprite::Character(assets::CHARACTERS[character].sprite);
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

    /// Stands the party for a scene, see [`npc::Stage`]: side by side,
    /// each where they can walk to from the leader; or turned to one of
    /// them, who turns to the leader.
    fn stage_party(&mut self, stage: npc::Stage) {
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

    /// What scripts trapped since the last call, `(trap "text")` or a
    /// mistake like joining a full party: for a console, where there's one.
    pub fn take_traps(&mut self) -> heapless::Vec<&'static str, 4> {
        core::mem::take(&mut self.traps)
    }

    /// What was noted since the last call, nothing wrong, for the console:
    /// by scripts with `(log …)`, and a song of the player's own's grade.
    pub fn take_logs(&mut self) -> heapless::Vec<Log, 4> {
        core::mem::take(&mut self.logs)
    }

    /// Logs `text`, for the frontend to show where it can.
    fn log(&mut self, text: core::fmt::Arguments) {
        let mut line = Log::new();
        let _ = line.write_fmt(text);
        let _ = self.logs.push(line);
    }

    /// Music and sound effects since the last call, for an [`audio::Mixer`].
    pub fn take_audio(&mut self) -> heapless::Vec<AudioEvent, 8> {
        core::mem::take(&mut self.audio)
    }

    fn play(&mut self, sfx: Sfx) {
        let _ = self.audio.push(AudioEvent::Sfx(sfx));
    }

    /// Starts the map's music, unless it's playing already.
    fn start_music(&mut self) {
        self.play_music(self.map.music());
    }

    /// Starts `track`, unless it's playing already.
    fn play_music(&mut self, track: Option<u8>) {
        if let Some(track) = track
            && self.music != Some(track)
        {
            self.music = Some(track);
            let _ = self.audio.push(AudioEvent::Music(track));
        }
    }

    /// The weather on this map today.
    fn weather_here(&self) -> weather::Weather {
        weather::Weather::new(self.map.clouds(), self.raining_here())
    }

    /// Whether it's raining on this map: a rainy day, and a map where it
    /// rains.
    fn raining_here(&self) -> bool {
        self.map.rain() && self.flags[usize::from(assets::RAINING)]
    }

    pub fn update(&mut self, input: Buttons) {
        self.tick = self.tick.wrapping_add(1);
        // A card that came with no room for it: lost. To think about.
        if core::mem::take(&mut self.cards.1) {
            let _ = self.traps.push("cards: no room for another, it's lost");
        }
        // The weather and falling leaves go on, battles, menus and all.
        let view = self.world_view.get();
        let view = Rectangle::new(self.camera(view), view);
        let map = &self.map;
        let bare = |p| !map.is_under_above(&Rectangle::new(p, Size::new(1, 1)));
        self.weather.update(&view, bare);
        self.leaves.update(&view);
        let mut pressed = input.pressed_since(self.prev);
        self.prev = input;
        // A direction held in a list moves on by itself after a moment,
        // until it's let go or another button is pressed. Walking stops it,
        // so a menu opened while walking doesn't start off scrolling.
        let dirs = [
            (Dir::Up, pressed.up, input.up),
            (Dir::Down, pressed.down, input.down),
            (Dir::Left, pressed.left, input.left),
            (Dir::Right, pressed.right, input.right),
        ];
        let others = pressed.center || pressed.a || pressed.b || pressed.x || pressed.y;
        let new = dirs.iter().find(|&&(_, now, _)| now).map(|&(dir, ..)| dir);
        let held = |dir: Dir| dirs.iter().any(|&(d, _, down)| d == dir && down);
        // Left and right only along a kind's copies: elsewhere they go
        // round, through tabs, members or targets.
        let sideways = self.menu.as_ref().is_some_and(Menu::browsing_cards)
            || self.give.as_ref().is_some_and(|g| g.which().is_some())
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

        self.rng ^= self.rng << 13;
        self.rng ^= self.rng >> 17;
        self.rng ^= self.rng << 5;
        self.healing = self.healing.map(|t| t + 1).filter(|&t| t < HEAL_TICKS);
        for (_, t) in &mut self.puffs {
            *t += 1;
        }
        self.puffs
            .retain(|&(_, t)| t < battle::SMOKE_FRAMES * battle::FX_FRAME);
        for (_, _, t) in &mut self.emotes {
            *t += 1;
        }
        // A scene's fade: an eighth of the light every few ticks.
        let (light, to) = &mut self.scene_light;
        if self.tick.is_multiple_of(u32::from(FADE / 8)) && light != to {
            *light = if *light < *to { *light + 1 } else { *light - 1 };
        }
        self.flash = self.flash.saturating_sub(1);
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
        self.emotes.retain(|&(_, _, t)| t < EMOTE_TICKS);
        for (_, t) in &mut self.notes_up {
            *t += 1;
        }
        self.notes_up.retain(|&(_, t)| t < MUSIC_TICKS);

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

        // Asleep: nothing else happens, but for words in the dark, read
        // before it goes on.
        if self.sleep.is_some() && self.dialogue.is_none() {
            self.update_sleep();
            return;
        }

        if let Some(duel) = &mut self.duel {
            let (outcome, sound) = duel.update(pressed, &self.cards);
            if let Some(sfx) = sound {
                self.play(sfx);
            }
            if outcome != duel::Outcome::Playing {
                self.end_duel(outcome);
            }
            return;
        }

        // A quarter of the way each tick, at least a pixel.
        self.recent = match (self.notes.front().and_then(Note::gain), self.recent) {
            (Some(gain), _) => Some((gain, RECENT_TICKS)),
            (_, Some((gain, left))) => left.checked_sub(1).map(|left| (gain, left)),
            _ => None,
        };
        if let Some(note) = self.notes.front() {
            self.note_ticks += 1;
            if self.note_ticks >= note.ticks(self.view.get().width) {
                self.notes.pop_front();
                self.note_ticks = 0;
            }
        }

        // Following someone for a script (while they're there), or back:
        // a slower pan.
        if self.battle.is_none() && (self.panning || self.camera_on.is_some()) {
            let target = self.camera_on.and_then(|name| {
                let npc = self
                    .npcs
                    .iter()
                    .find(|n| n.def.name == name && n.present())?;
                Some(npc.actor.px() - self.player.px())
            });
            self.shift_to = target.unwrap_or_default();
            self.panning = self.camera_on.is_some() || self.shift != self.shift_to;
        }
        let most = if self.panning { PAN } else { i32::MAX };
        let ease = |d: i32| (d / 4 + d.signum()).clamp(-most, most);
        let d = self.shift_to - self.shift;
        self.shift += Point::new(ease(d.x), ease(d.y));

        // The Pan Flute up, in a battle too: nothing else meanwhile.
        if self.flute.is_some() {
            self.update_flute(pressed);
            return;
        }
        if let Some(battle) = &mut self.battle {
            // Any button cuts the cheer short, so holding a way walks off.
            if input.any() {
                battle.hurry();
            }
            let (outcome, sound) = battle.update(
                pressed,
                &mut self.party,
                &mut self.inventory,
                &mut self.cards,
                &mut self.gold,
                &mut self.npcs,
            );
            // Monsters summoned: NPCs like whoever summoned them, beside
            // them, gone again when it's over.
            for summon in battle.take_summons() {
                let mut npc = self.npcs[summon.npc].clone();
                npc.actor.pos += summon.offset * SUBPX;
                npc.actor.sprite = summon.sprite;
                (npc.hidden, npc.beaten, npc.lurking) = (false, false, false);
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
                    let _ = self.notes.push_back(Note::Line(line, long, gain));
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
                self.battle = None;
                self.shift_to = Point::zero();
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
                        }
                        if let Some(track) = self.music {
                            let _ = self.audio.push(AudioEvent::Music(track));
                        }
                    }
                }
            }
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
        if let Some(give) = &mut self.give {
            let scales = &mut self.inventory[assets::SCALE];
            let (closed, sound) = give.update(pressed, &mut self.cards, scales);
            if let Some(sfx) = sound {
                self.play(sfx);
            }
            if closed {
                (self.give, self.giving) = (None, false);
            }
            return;
        }
        // Redeeming cards, over the menu: back to it after.
        if let Some((member, skill, redeem)) = &mut self.redeem {
            let caster = &mut self.party[*member];
            let price = caster.price(*skill, None);
            let affords = caster.affords(price);
            let (step, sound) =
                redeem.update(pressed, &mut self.cards, &mut self.inventory, affords);
            match step {
                case::Step::Open => {}
                case::Step::Closed => self.redeem = None,
                case::Step::Redeemed(_) => caster.pay(price),
            }
            if let Some(sfx) = sound {
                self.play(sfx);
            }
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
        if let Some(menu) = &mut self.menu {
            // The snake's shop takes Scales, from the bag.
            let scales = matches!(self.shop, Some(npc::Shop::Scales(_)));
            let mut purse = u32::from(self.inventory[assets::SCALE]);
            let gold = if scales { &mut purse } else { &mut self.gold };
            let (inventory, party) = (&mut self.inventory, &mut self.party);
            let action = match menu
                .case_update(pressed, &self.cards)
                .filter(|_| !pressed.x)
            {
                Some(action) => action,
                None => menu.update(pressed, inventory, party, gold, &self.saves),
            };
            if scales {
                self.inventory[assets::SCALE] = purse as u8;
            }
            match action {
                Action::None => {}
                Action::Play(sfx) => self.play(sfx),
                Action::Close => {
                    (self.menu, self.shop) = (None, None);
                    self.play(Sfx::Close);
                }
                // The Pan Flute, from Y where it'd do something: no spell
                // for whoever asked, then.
                Action::Picked(Some(assets::PAN_FLUTE))
                    if matches!(self.pick, Pick::Casting { .. }) =>
                {
                    self.menu = None;
                    self.pick = match self.pick {
                        Pick::Casting {
                            at: CastAt::Water(_) | CastAt::Reveal | CastAt::Dispel,
                            ..
                        } => Pick::None,
                        _ => Pick::Picked(None),
                    };
                    self.flute_up(flute::Flute::new());
                }
                // A scroll, when casting: used up for its spell.
                Action::Picked(Some(item)) if matches!(self.pick, Pick::Casting { .. }) => {
                    self.menu = None;
                    self.inventory[item] -= 1;
                    if let Some(skill) = skills::taught(item) {
                        self.cast_spell(skill, 0);
                    }
                }
                // Sneaking up on a monster: no skill after all, or one to
                // strike first with.
                Action::Picked(None) if self.sneaking.is_some() => {
                    (self.menu, self.sneaking) = (None, None);
                    self.play(Sfx::Close);
                }
                Action::Cast(member, skill) if let Some((npc, monster)) = self.sneaking => {
                    (self.menu, self.sneaking) = (None, None);
                    self.strike_first(npc, monster, Strike::Skill { member, skill });
                }
                Action::Picked(picked) => {
                    self.menu = None;
                    // Nobody waits for one at water, or for Scan★.
                    self.pick = match self.pick {
                        Pick::Casting {
                            at: CastAt::Water(_) | CastAt::Reveal | CastAt::Dispel,
                            ..
                        } => Pick::None,
                        _ => Pick::Picked(picked.map(|item| item as u16)),
                    };
                    if picked.is_none() {
                        self.play(Sfx::Close);
                    }
                }
                // A spell, for its caster's MP.
                Action::Cast(member, skill) => {
                    self.menu = None;
                    let caster = &mut self.party[member];
                    // Scan★ let go is free; Fire for light isn't.
                    let free = matches!(
                        self.pick,
                        Pick::Casting {
                            at: CastAt::Dispel,
                            ..
                        }
                    ) && !assets::LIGHT_SPELLS.contains(&(skill as u16));
                    caster.mp -= if free { 0 } else { caster.cost(skill, None) };
                    caster.lean_with(skill, skills::CAST_STEP);
                    self.cast_spell(skill, member);
                }
                Action::Redeem(member, skill) => {
                    self.redeem = Some((member, skill, case::Redeeming::default()));
                    self.play(Sfx::Open);
                }
                Action::Save(slot) => self.save_to(slot),
                Action::Delete(slot) => self.delete_save(slot),
                Action::Open(item) => self.open(item),
                Action::Flute => {
                    self.menu = None;
                    self.flute_up(flute::Flute::new());
                }
                // In a puff of smoke, out of the dungeon.
                Action::Escape(item) => {
                    if let Some(exit) = self.map.exit() {
                        self.inventory[item] -= 1;
                        self.menu = None;
                        self.play(Sfx::Door);
                        self.transition = Some((exit, 0));
                    }
                }
            }
            return;
        }
        // Some talks keep the player there until they're over.
        let locked = self.npcs.iter().any(Npc::locks);
        if pressed.x && self.dialogue.is_none() && !locked {
            let slots = self.map.safe().then(|| Slots::save(&self.saves, self.slot));
            let mut menu = Menu::new(slots);
            menu.escape = self.map.exit().is_some();
            // Just got something: the bag opens on it, and its note, if
            // still up, goes; the cursor shows what came.
            if let Some((gain, _)) = self.recent.take() {
                let item = match gain {
                    Gain::Item(item) => item,
                    Gain::Card(_) | Gain::Cards => assets::CARD_CASE,
                };
                menu.point_at(item, &self.inventory);
                // Cards: the Cards open, on the card's kind if it's one; B
                // back to the bag, on the Cards.
                menu.case = match gain {
                    Gain::Item(_) => None,
                    Gain::Card(card) => Some(case::Case::at(card)),
                    Gain::Cards => Some(case::Case::default()),
                };
                if self.notes.front().and_then(Note::gain).is_some() {
                    self.notes.pop_front();
                    self.note_ticks = 0;
                }
            }
            self.menu = Some(menu);
            self.play(Sfx::Open);
            return;
        }
        if pressed.y && self.dialogue.is_none() && !locked {
            // Sneaked up on a monster: a skill to strike first with, time
            // stopped while it's chosen; or a spell at what's ahead.
            match self.monster_ahead() {
                Some(monster) if !menu::casts(&self.party, true).is_empty() => {
                    let card = assets::MONSTERS[usize::from(monster.1)].card;
                    let no_card = match () {
                        _ if self.inventory[assets::CARD_CASE] == 0 => Some("Needs the Cards"),
                        _ if card.is_none() => Some("No card for it."),
                        _ => None,
                    };
                    self.menu = Some(Menu::sneak(no_card));
                    self.sneaking = Some(monster);
                    self.play(Sfx::Open);
                    return;
                }
                _ => self.cast_ahead(),
            }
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
        // While a question waits for an answer, the joystick picks one.
        let width = self.view.get().width;
        let choosing = self.dialogue.as_ref().is_some_and(|d| d.choosing(width));
        if choosing
            && (pressed.up || pressed.down)
            && let Some(dialogue) = &mut self.dialogue
            && dialogue.move_choice(pressed.down)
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
        // Fishing takes A and B.
        if self.fishing.is_some() && self.dialogue.is_none() {
            self.update_fishing(input.a, pressed);
            (pressed.a, pressed.b) = (false, false);
        }
        // A reads on through the text, or talks to whoever is in front; with
        // the rod, facing water, it casts.
        if pressed.a {
            match &mut self.dialogue {
                Some(dialogue) => {
                    if dialogue.advance(self.view.get().width) {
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
                    } else if self.has_rod() {
                        self.cast();
                    }
                }
            }
        }

        let before = self.player.pos;
        if let Some((to, ticks)) = self.lead {
            self.lead = (!self.lead_step(to) && ticks < LEAD_TICKS).then_some((to, ticks + 1));
        } else if choosing || locked || self.fishing.is_some() || self.holding.is_some() {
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
        let walking = self.player.pos != before;
        if walking {
            self.dialogue_top = None;
        }
        // The action buttons' hint: lit while they'd do something, faded
        // out while nothing would, or something else is up.
        let free = self.dialogue.is_none()
            && !locked
            && self.menu.is_none()
            && self.pick == Pick::None
            && self.fishing.is_none()
            && self.holding.is_none();
        let (a, y) = match free {
            true => (self.a_does(), self.y_lit()),
            false => (false, false),
        };
        // X as soon as what came is held up, as it works then (above).
        let x = self.recent.is_some() && self.dialogue.is_none() && !locked;
        let fade = self.hints.fade;
        self.hints = Hints {
            a,
            y,
            x,
            fade: match a || y || x {
                true => (fade + 1).min(HINT_FADE),
                false => fade.saturating_sub(1),
            },
        };
        // Walking into something with a `touch` section, like a locked
        // door, runs it once per bump.
        let pushing = input.up || input.down || input.left || input.right;
        let bumped = (pushing && !walking && !locked && self.dialogue.is_none())
            .then(|| self.npc_in_front())
            .flatten()
            .filter(|&i| self.npcs[i].def.touch.is_some());
        if let Some(i) = bumped
            && self.bumped != Some(i)
        {
            self.npcs[i].touch();
        }
        self.bumped = bumped;
        let leaning = pushing && !walking && !locked && self.dialogue.is_none();
        self.push_blocks(leaning);
        self.leap(leaning && self.leaning.is_none());
        self.update_followers(walking);
        // Out of what Scan★ revealed, it's hidden again.
        let feet = self.player.feet();
        self.reveal = self.reveal.filter(|&at| within(feet, at, REVEAL));
        let revealed = |warp: &&Warp| !warp.secret || self.reveal.is_some();
        let warp = self.map.warp_at(feet).filter(revealed);
        let same = |a: Option<&Warp>, b: Option<&Warp>| match (a, b) {
            (Some(a), Some(b)) => core::ptr::eq(a, b),
            _ => false,
        };
        if !same(warp, self.arrived) {
            self.arrived = None;
        }
        if let Some(warp) = warp.filter(|_| self.arrived.is_none()) {
            self.player.walk = 0;
            self.transition = Some((warp, 0));
            self.play(Sfx::Door);
            return;
        }
        let members = self.party.len();
        self.update_spark();
        self.update_npcs();
        let feet = self.player.feet();
        let defs = self.map.birds();
        if self
            .birds
            .iter_mut()
            .fold(false, |off, b| b.update(feet, defs) | off)
        {
            self.play(Sfx::Bird);
        }
        // A script opened a shop; it waits until the shop closes. Or it
        // asks for an item, like a door for its key.
        if let Some(wares) = self.shop
            && self.menu.is_none()
        {
            self.menu = Some(Menu::shop(wares));
            self.play(Sfx::Open);
        }
        // Or opens the Cards, to give them away.
        if self.giving && self.give.is_none() {
            self.give = Some(case::Giving::default());
            self.play(Sfx::Open);
        }
        if let Pick::Asking {
            items,
            title,
            pairs,
        } = self.pick
            && self.menu.is_none()
        {
            self.menu = Some(Menu::pick(items, title, pairs));
            self.play(Sfx::Open);
        }
        if let Pick::Casting {
            spells,
            scrolls,
            at,
        } = self.pick
            && self.menu.is_none()
            && self.spell_fx.is_none()
        {
            let need = match at {
                CastAt::Dispel => menu::Need::Free,
                _ => menu::Need::Mp,
            };
            let mut menu = Menu::cast(spells, scrolls, &self.party, need);
            menu.also = self.flute_useful().then_some(assets::PAN_FLUTE);
            self.menu = Some(menu);
            self.play(Sfx::Open);
        }
        // A script deals cards: the opponent's hand from their deck and
        // what they won before.
        if let Fight::Cards {
            who,
            deck,
            skill,
            friendly,
        } = self.fight
            && self.duel.is_none()
        {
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
                friendly,
                cards,
                hand,
                self.rng,
            );
            self.duel = Some(duel);
            self.play(Sfx::Open);
            let _ = self.audio.push(AudioEvent::Music(assets::CARD_MUSIC));
            return;
        }
        // A script picks a fight: with the NPC it names, if it's there.
        if let Fight::Asking { npc, monster, .. } = self.fight
            && self.battle.is_none()
        {
            match self
                .npcs
                .iter()
                .position(|n| n.def.name == npc && n.present())
            {
                Some(i) => self.start_battle(i, monster),
                None => self.fight = Fight::Fought(None),
            }
            return;
        }
        // A save point.
        if self.saving && self.slots.is_none() {
            self.slots = Some(Slots::save(&self.saves, self.slot));
            self.play(Sfx::Open);
            return;
        }
        // Whatever came in gets a note, e.g. "Got Big Sword".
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
        self.wake_dozers(input.b);
        if self.encounter_cooldown > 0 {
            self.encounter_cooldown -= 1;
        } else if self.battle.is_none()
            && let Some((npc, monster)) = self.monster_near()
        {
            self.start_battle(npc, monster);
        }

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
        let new_page = self.dialogue.as_ref().map(Dialogue::page_id);
        if new_page.is_some() && new_page != page {
            self.play(Sfx::Talk);
        }
    }

    /// Where the shadow under `actor` goes, and on which level: under
    /// everyone who walks, not the leader in bed.
    fn shadow(&self, actor: &Actor, fighter: Option<Fighter>) -> Option<(Point, u8)> {
        // Its middle on the row of the feet.
        let feet = match actor.sprite {
            Sprite::Character(_) => 15,
            Sprite::Animal(_, feet) => i32::from(feet),
            _ => return None,
        };
        if fighter == Some(Fighter::Party(0)) && self.in_bed() {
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

    /// Draws someone on the map; in a battle as the battle says: stepping
    /// in, blinking, in a pose.
    fn draw_actor<D: DrawTarget<Color = Rgb565>>(
        &self,
        d: &mut D,
        actor: &Actor,
        fighter: Option<Fighter>,
    ) -> Result<(), D::Error> {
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
            let column = match actor.dir {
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
            return Self::draw_member(d, actor, pose, &self.party[m]);
        }
        let (Some(battle), Some(fighter)) = (&self.battle, fighter) else {
            // Bosses breathe even standing still.
            if let Sprite::Big(_) = actor.sprite {
                let mut shown = *actor;
                shown.walk = self.tick + 1;
                return shown.draw(d);
            }
            // A monster dancing hops, one eating nibbles.
            let npc = self.npcs.iter().find(|n| core::ptr::eq(&n.actor, actor));
            let lift = match npc.and_then(|n| n.idle) {
                Some(npc::Idle::Dance) if (self.tick / 6).is_multiple_of(2) => 2,
                Some(npc::Idle::Eat) if (self.tick / 10).is_multiple_of(2) => -1,
                _ => 0,
            };
            let mut shown = *actor;
            shown.pos.y -= lift * actor::SUBPX;
            return shown.draw(d);
        };
        let look = battle.look(fighter, &self.party);
        if !look.visible {
            return Ok(());
        }
        let mut shown = *actor;
        shown.pos += look.offset * actor::SUBPX;
        shown.dir = look.face.unwrap_or(actor.dir);
        if look.walk > 0 {
            shown.walk = look.walk;
        }
        let m = match fighter {
            Fighter::Party(m) => m,
            Fighter::Enemy(e) => {
                // Monsters fidget while they wait; a status blinks a ring
                // around them.
                shown.walk = self.tick / 2 + 1;
                // A boss just hit: its frames of being hit, in place of
                // its own, as tall.
                if let (Some(frame), Some(sheet)) = (look.flinch, battle.foe(e).flinch) {
                    (shown.sprite, shown.walk) = (Sprite::Big(sheet), frame * 8);
                }
                if let Some(color) = battle.ring(e) {
                    let area = shown.bounds_at(shown.px()).offset(1);
                    scaled::ring(d, area, color, |mask| shown.draw(mask))?;
                }
                return shown.draw(d);
            }
        };
        // Afterimages, dashing, every other tick.
        if self.tick.is_multiple_of(2) {
            for offset in look.trail.into_iter().flatten() {
                let mut ghost = shown;
                ghost.pos = actor.pos + offset * actor::SUBPX;
                Self::draw_member(d, &ghost, look.pose, &self.party[m])?;
            }
        }
        // A dish's boost blinks a ring around them.
        if let Some(color) = battle.boost_ring(m) {
            let area = shown.bounds_at(shown.px()).offset(1);
            scaled::ring(d, area, color, |mask| {
                Self::draw_member(mask, &shown, look.pose, &self.party[m])
            })?;
        }
        Self::draw_member(d, &shown, look.pose, &self.party[m])
    }

    /// Party member `member` in battle, as `shown`, in `pose`.
    fn draw_member<D: DrawTarget<Color = Rgb565>>(
        d: &mut D,
        shown: &Actor,
        pose: Pose,
        member: &Stats,
    ) -> Result<(), D::Error> {
        let poses = &assets::CHARACTERS[usize::from(member.character)].poses;
        let (column, hand) = match shown.dir {
            Dir::Down => (0, Point::new(13, 12)),
            Dir::Up => (1, Point::new(4, 1)),
            Dir::Left => (2, Point::new(1, 11)),
            Dir::Right => (3, Point::new(14, 11)),
        };
        match pose {
            Pose::Stand => shown.draw(d),
            Pose::Attack => {
                // The weapon out of the hand, behind them when facing away.
                let held = member
                    .worn(Slot::Weapon)
                    .and_then(|w| assets::ITEMS[w].in_hand);
                let draw_held = |d: &mut D| match held {
                    Some(sheet) => {
                        let frame = sheet.size().height as i32;
                        let src = Rectangle::new(
                            Point::new(column * frame, 0),
                            Size::new(frame as u32, frame as u32),
                        );
                        let at = shown.px() + hand - Point::new(frame / 2, frame / 2);
                        sheet.draw(d, src, at)
                    }
                    None => Ok(()),
                };
                if shown.dir == Dir::Up {
                    draw_held(d)?;
                }
                poses.attack.draw_tile(d, (column, 0), shown.px())?;
                if shown.dir != Dir::Up {
                    draw_held(d)?;
                }
                Ok(())
            }
            Pose::Down => poses.down.draw_tile(d, (0, 0), shown.px()),
            Pose::Cheer => poses.cheer.draw_tile(d, (0, 0), shown.px()),
        }
    }

    /// Who goes under what's drawn over them, ordered by level and from the
    /// back, and who stands in front of it all, from the back.
    fn layered<'a>(&self, actors: Actors<'a>) -> (Actors<'a>, Actors<'a>) {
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
        under.sort_unstable_by_key(|(a, _)| (a.level, a.feet().y));
        front.sort_unstable_by_key(|(a, _)| (a.feet().y, a.level));
        (under, front)
    }

    /// Whether `actor` goes under something drawn over it: a higher level,
    /// like a bridge over the road, wherever they overlap, so it doesn't
    /// pop from over the bridge to under it; or a tree top where its feet
    /// are, so whoever stands in front of the tree isn't cut by it.
    fn stands_under(&self, actor: &Actor) -> bool {
        let feet = Rectangle::new(actor.feet(), Size::new(1, 1));
        self.map
            .is_under_level(&actor.bounds_at(actor.px()), actor.level)
            || self.map.is_under_above(&feet)
    }

    /// Whether `actor` (NPC `me`, if it is one) can walk in a straight line
    /// from `from` to `to` (top left corners of its sprite) and stand there
    /// in plain sight: no walls, props or other NPCs in the way, nothing
    /// drawn over it.
    fn can_walk(&self, actor: &Actor, me: Option<usize>, from: Point, to: Point) -> bool {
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

    /// Spreads the party out to fight monsters at `foe`, like in Chrono
    /// Trigger: everyone after the player steps out to a side and a little
    /// back, where there's room and not in the way of `avoid`. Returns where
    /// everyone stood.
    fn spread_out(&mut self, foe: Point, avoid: &[Rectangle]) -> heapless::Vec<Point, MAX_PARTY> {
        let from: heapless::Vec<Point, MAX_PARTY> = core::iter::once(&self.player)
            .chain(&self.followers)
            .map(Actor::px)
            .collect();
        let forward = Dir::towards(self.player.feet(), foe).delta();
        let side = Point::new(-forward.y, forward.x);
        let mut taken: heapless::Vec<Rectangle, { MAX_PARTY + MAX_ENEMIES }> =
            avoid.iter().copied().collect();
        let _ = taken.push(Rectangle::new(from[0], SPRITE));
        for i in 0..self.followers.len() {
            // Right, then left.
            let sign = if i % 2 == 0 { 1 } else { -1 };
            let want = from[0] + side * (sign * SPREAD) - forward * BACK;
            let start = from[i + 1];
            let follower = &self.followers[i];
            let spot = rings(4, 3)
                .map(|d| want + d)
                .find(|&at| {
                    let sprite = Rectangle::new(at, SPRITE);
                    taken.iter().all(|t| !overlaps(t, &sprite))
                        && self.can_walk(follower, None, start, at)
                })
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
    fn monster_near(&self) -> Option<(usize, u16)> {
        let player = self.player.hitbox();
        self.npcs.iter().enumerate().find_map(|(i, npc)| {
            let body = npc.actor.hitbox();
            let reach = 2 + npc.sight()?;
            let touching = overlaps(&body.offset(2), &player);
            let around = npc.def.ambush && overlaps(&body.offset(reach), &player);
            // Centre to centre: its reach from the edges of both.
            let d = player.center() - body.center();
            let ahead = npc.actor.dir.delta();
            let along = d.x * ahead.x + d.y * ahead.y;
            let side = (d.x * ahead.y + d.y * ahead.x).abs();
            let r = reach + (body.size.width + player.size.width) as i32 / 2;
            let seen = along > 0 && side <= along && along * along + side * side <= r * r;
            // Not while busy, like with an event, or asleep.
            let near = !npc.hidden
                && !npc.busy()
                && !npc.asleep
                && npc.actor.level == self.player.level
                && (touching || around || seen);
            npc.monster.filter(|_| near).map(|m| (i, m))
        })
    }

    /// Monsters dozing within a tile of the leader wake, unless the leader
    /// is `sneaking` (B held, walking slowly): an alarm, and they face them.
    fn wake_dozers(&mut self, sneaking: bool) {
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
    fn strike_first(&mut self, npc: usize, monster: u16, strike: Strike) {
        self.start_battle(npc, monster);
        if let Some(battle) = &mut self.battle {
            battle.first_strike = Some(strike);
        }
    }

    /// A monster the leader faces, close enough for A to strike it first:
    /// not a boss, nor one lying in ambush.
    fn monster_ahead(&self) -> Option<(usize, u16)> {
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
                && !assets::MONSTERS[usize::from(m)].boss
                && npc.actor.level == p.level
                && overlaps(&npc.actor.hitbox(), &ahead);
            can.then_some((i, m))
        })
    }

    /// A battle against NPC `first` as `monster`, and the monsters near it.
    fn start_battle(&mut self, first: usize, monster: u16) {
        // The battle moves the camera its own way.
        (self.fishing, self.camera_on, self.panning) = (None, None, false);
        let center = self.npcs[first].actor.feet();
        let mut foes: heapless::Vec<(usize, u16), MAX_ENEMIES> = heapless::Vec::new();
        let _ = foes.push((first, monster));
        for (i, npc) in self.npcs.iter().enumerate() {
            let d = npc.actor.feet() - center;
            if let Some(monster) = npc.monster
                && i != first
                && !npc.hidden
                && !npc.busy()
                && npc.actor.level == self.player.level
                && d.x * d.x + d.y * d.y <= JOIN_DISTANCE * JOIN_DISTANCE
            {
                let _ = foes.push((i, monster));
            }
        }
        let foe = self.npcs[first].actor.feet();
        let monsters: heapless::Vec<Rectangle, MAX_ENEMIES> = foes
            .iter()
            .map(|&(i, _)| self.npcs[i].actor.bounds_at(self.npcs[i].actor.px()))
            .collect();
        let party_from = self.spread_out(foe, &monsters);
        // Everyone in view: the camera moves to show the party clear of
        // the windows, the monsters walk to the nearest spot in view.
        let view = self.world_view.get();
        let party: heapless::Vec<Rectangle, MAX_PARTY> = core::iter::once(&self.player)
            .chain(&self.followers)
            .map(|a| Rectangle::new(a.px(), SPRITE))
            .collect();
        // The menu and messages go at the top or the bottom, away from
        // everyone; Y moves them.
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
        let touched = actor.bounds_at(actor.px());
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
        for &(i, _) in &foes {
            let start = self.npcs[i].actor.px();
            let spot = rings(4, MONSTER_REACH)
                .map(|d| start + d)
                .find(|&at| {
                    let sprite = self.npcs[i].actor.bounds_at(at);
                    shows(&sprite, camera)
                        && taken.iter().all(|t| !overlaps(&t.offset(GAP), &sprite))
                        && self.can_walk(&self.npcs[i].actor, Some(i), start, at)
                })
                .unwrap_or(start);
            let _ = taken.push(self.npcs[i].actor.bounds_at(spot));
            // An ambush springs right where it's seen.
            let _ = from.push(if self.npcs[i].lurking { spot } else { start });
            let npc = &mut self.npcs[i].actor;
            npc.pos = spot * actor::SUBPX;
            npc.dir = Dir::towards(spot, self.player.px());
            npc.walk = 0;
        }
        // Everyone turns the way the player faces the monsters.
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
        battle.cards = self.inventory[assets::CARD_CASE] > 0;
        let learnt = |s: &flute::SongDef| self.flags[usize::from(s.flag)];
        battle.flute = self.inventory[assets::PAN_FLUTE] > 0 && assets::SONGS.iter().any(learnt);
        // A boss brings its own music; it starts with the turns shown.
        let music = foes
            .iter()
            .find_map(|&(_, m)| assets::MONSTERS[usize::from(m)].music)
            .unwrap_or(assets::BATTLE_MUSIC);
        battle.music = Some(music);
        self.battle = Some(battle);
        for &(i, _) in &foes {
            self.npcs[i].lurking = false;
        }
        self.play(Sfx::Encounter);
    }

    /// Opens one of `item`, which turns into one of what it holds, by how
    /// often (a card only with the Cards), with a note: "Got Honey".
    fn open(&mut self, item: usize) {
        let items::Effect::Random(choices) = assets::ITEMS[item].effect else {
            return;
        };
        let Some(gain) = self.pick(choices) else {
            return;
        };
        self.inventory[item] -= 1;
        match gain {
            Gain::Item(got) => {
                items::add(&mut self.inventory[got], 1);
            }
            Gain::Card(card) => self.cards.add(cards::Card::new(card, &mut self.rng)),
            Gain::Cards => return,
        }
        let _ = self.notes.push_back(Note::Got(gain, 1));
        if let Some(menu) = &mut self.menu {
            menu.fit_cursor(&self.inventory);
        }
        self.play(Sfx::Item);
    }

    /// One of `choices` by how often, out of their sum; a card only with
    /// the Cards to keep it in.
    fn pick(&mut self, choices: &[(Gain, u8)]) -> Option<Gain> {
        let case = self.inventory[assets::CARD_CASE] > 0;
        items::pick(choices, case, &mut self.rng)
    }

    /// Fish in the map's waters, each one of their catches.
    fn stock_pond(&mut self) {
        let case = self.inventory[assets::CARD_CASE] > 0;
        // Seeded by the game's dice, not rolling them.
        self.pond = fishing::Pond::stock(&self.map, case, &self.flags, self.rng);
    }

    /// Whether the party has a rod to fish with: in the bag, or worn.
    fn has_rod(&self) -> bool {
        let rod = |item: usize| assets::ITEMS[item].rod;
        menu::owned(&self.inventory).any(rod)
            || (self.party.iter()).any(|s| s.worn(Slot::Accessory).is_some_and(rod))
    }

    /// The bait to fish with: what's in the slot of a rod worn, else worms.
    fn bait(&self) -> usize {
        let worn = |s: &Stats| {
            s.worn(Slot::Accessory)
                .is_some_and(|item| assets::ITEMS[item].rod)
        };
        let slotted = self.party.iter().filter(|s| worn(s)).find_map(|s| s.charm);
        slotted.map_or(assets::BAIT, |bait| usize::from(bait.scroll))
    }

    /// Facing water, A held charges a cast, with the bait to put on; with
    /// none of it left, it says so.
    fn cast(&mut self) {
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
    fn update_fishing(&mut self, held: bool, pressed: Buttons) {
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
            fishing::Step::Caught(what, lying) => {
                match what {
                    Gain::Item(item) => items::add(&mut self.inventory[item], 1),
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

    /// The game of cards is over: a card changes hands, unless it was
    /// friendly, and the script that dealt goes on.
    fn end_duel(&mut self, outcome: duel::Outcome) {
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
            let Some(card) = self.cards.0.get_mut(usize::from(id)) else {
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

    /// Moves the player through `warp` to another map.
    fn enter(&mut self, warp: &Warp) {
        // Off the start screen's map, it's gone.
        self.title = None;
        // What lasts only while the player's there, like ice, is gone.
        for &flag in assets::HERE {
            self.flags[usize::from(flag)] = false;
        }
        self.map = Map::new(assets::MAPS[usize::from(warp.map)]);
        self.npcs = npcs(&self.map);
        self.rare_monsters();
        self.birds = birds::spawn(self.map.birds());
        self.leaves = leaves::Leaves::new(self.map.leaves());
        self.weather = self.weather_here();
        let dir = warp.facing.unwrap_or(self.player.dir);
        self.player = Actor::new(Sprite::Character(NINJA), &self.map, warp.to, 0, dir);
        self.arrived = self.map.warp_at(self.player.feet());
        self.scatter_monsters();
        self.puffs.clear();
        self.spark = None;
        self.emotes.clear();
        self.notes_up.clear();
        self.scene_light = (8, 8);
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
        self.reset_trail();
        self.settle();
    }

    /// Taken to `warp`'s map in the dark, the leader lying in the bed
    /// nearest its point (an NPC whose script has `(sleep)`): the screen
    /// fades in, and they get up to the point. See [`npc::Op::WakeAt`].
    fn wake_at(&mut self, warp: &Warp) {
        self.enter(warp);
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

    /// Runs the NPCs' scripts once on a new map, before it's drawn, so what
    /// they do right away, like Rin hiding when she's in the party, never
    /// shows.
    fn settle(&mut self) {
        self.update_npcs();
    }

    fn move_player(&mut self, input: Buttons) {
        let delta = Point::new(
            input.right as i32 - input.left as i32,
            input.down as i32 - input.up as i32,
        ) * SPEED;
        self.walk_player(delta);
    }

    /// A step towards where a script leads the party, see
    /// [`npc::Op::Lead`]; whether the leader is there, facing the point's
    /// way, or can't get closer.
    fn lead_step(&mut self, to: &assets::Warp) -> bool {
        let from = self.player.pos;
        let d = Actor::pos_for(to.to) - from;
        self.walk_player(Point::new(
            d.x.clamp(-SPEED, SPEED),
            d.y.clamp(-SPEED, SPEED),
        ));
        if self.player.pos != from {
            self.record_step();
            return false;
        }
        self.player.walk = 0;
        self.player.dir = to.facing.unwrap_or(self.player.dir);
        true
    }

    /// Whether the leader stands on ice.
    fn on_ice(&self) -> bool {
        let tile = map::tile_of(self.player.feet());
        self.player.level == 0 && self.map.iced(tile.x, tile.y)
    }

    /// A tick of sliding on ice, `dir` as it started, down the middle of
    /// its tiles: until something's in the way, or off the ice and square
    /// on a tile. Then the leader may walk, or slide another way.
    fn slide_step(&mut self, dir: Dir) {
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

    /// Whether the Pan Flute would do something here: someone near enough
    /// to hear it listening for a tune; or with a song learnt, someone
    /// who'd react to songs, a monster for a song that lulls or sets
    /// dancing, rain for one that clears it, or a dry day where it can
    /// rain for one that brings it.
    fn flute_useful(&self) -> bool {
        let feet = self.player.feet();
        let near = |npc: &&Npc| npc.present() && within(npc.actor.feet(), feet, SONG_REACH);
        let tune = |npc: &Npc| {
            npc.def
                .events
                .iter()
                .any(|&(e, _)| flute::tune(e).is_some())
        };
        if self.inventory[assets::PAN_FLUTE] == 0 {
            return false;
        }
        if self.npcs.iter().filter(near).any(tune) {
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
        let weather =
            (does(OnMap::Clear) && raining) || (does(OnMap::Rain) && !raining && self.map.rain());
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
    fn update_flute(&mut self, pressed: Buttons) {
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
            // Only logged, for now.
            flute::Step::Free(grade) => {
                self.log(format_args!("{grade}"));
                return self.play(Sfx::Cursor);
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
    fn flute_up(&mut self, flute: flute::Flute) {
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
    fn hear(&mut self, played: &[u8]) {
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
    /// and what it does on the map: monsters there asleep, or dancing, the
    /// rain cleared away for the day, or rain for the day where it can.
    fn sing(&mut self, song: usize) {
        let feet = self.player.feet();
        let heard = |npc: &&mut Npc| npc.present() && within(npc.actor.feet(), feet, SONG_REACH);
        let effect = assets::SONGS[song].map;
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
        let raining = usize::from(assets::RAINING);
        let rains = match effect {
            Some(OnMap::Clear) if self.flags[raining] => false,
            Some(OnMap::Rain) if !self.flags[raining] && self.map.rain() => true,
            _ => return,
        };
        self.flags[raining] = rains;
        self.weather = self.weather_here();
        // The clouds part in a flash; rain just starts.
        if !rains {
            self.flash = npc::FLASH_TICKS;
        }
    }

    /// A tick of a spark's run: on along its line, out at a plate with
    /// nothing on it (in a puff), or at the line's end; gone once its
    /// glints have faded.
    fn update_spark(&mut self) {
        let Some(spark) = &mut self.spark else {
            return;
        };
        spark.ticks += 1;
        if let Some(end) = spark.stopped {
            if spark.ticks > end + SPARK_FADE {
                self.spark = None;
            }
            return;
        }
        let Some(at) = spark.at(spark.ticks) else {
            spark.stopped = Some(spark.ticks - 1);
            return;
        };
        let (plates, flags) = (self.map.plates(), &self.flags);
        if (plates.iter()).any(|&(area, flag)| area.contains(at) && !flags[usize::from(flag)]) {
            spark.stopped = Some(spark.ticks);
            let _ = self.puffs.push((at, 0));
            self.play(Sfx::Denied);
        }
    }

    /// Leaning over the edge of a gap (`leaning`, the way the leader
    /// faces) for a moment jumps it, to the nearest spot past it with
    /// room, within `MAX_JUMP` pixels.
    fn leap(&mut self, leaning: bool) {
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
    fn jump_step(&mut self, dir: Dir, left: u8) {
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
    fn airborne(&self, actor: &Actor) -> Option<i32> {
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
    fn walk_player(&mut self, delta: Point) {
        let p = &mut self.player;
        p.dir = match (delta.x.signum(), delta.y.signum()) {
            (-1, _) => Dir::Left,
            (1, _) => Dir::Right,
            (_, -1) => Dir::Up,
            (_, 1) => Dir::Down,
            _ => p.dir,
        };
        p.walk = if delta == Point::zero() {
            0
        } else {
            p.walk + 1
        };
        let (map, npcs, level, at) = (&self.map, &self.npcs, p.level, p.hitbox());
        // Whoever the player already overlaps, changing levels at a
        // bridge's end, doesn't block them: they walk apart.
        let blocked = |area: &Rectangle| {
            map.is_blocked(area, level)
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

    fn update_npcs(&mut self) {
        let case = self.inventory[assets::CARD_CASE] > 0;
        self.pond.swim(&self.map, case, self.fishing.is_some());
        self.hide_by_flags();
        // Hidden NPCs are on a level nobody else is.
        let presence = |npc: &Npc| {
            (
                npc.actor.hitbox(),
                if npc.solid() {
                    npc.actor.level
                } else {
                    u8::MAX
                },
            )
        };
        let mut sounds = heapless::Vec::new();
        let mut actors: heapless::Vec<(Rectangle, u8), { MAX_NPCS + 1 }> = heapless::Vec::new();
        let _ = actors.push((self.player.hitbox(), self.player.level));
        for npc in &self.npcs {
            let _ = actors.push(presence(npc));
        }
        let (mut warp, mut wake, mut healed) = (None, None, false);
        let mut events = heapless::Vec::new();
        let mut camera = self.camera_on;
        let (mut stage, mut music) = (None, None);
        let (mut emotes, mut notes) = (heapless::Vec::new(), heapless::Vec::new());
        let mut lead = self.lead.map(|(to, _)| to);
        let flute = self.flute_useful();
        let raining = self.raining_here();
        for (i, npc) in self.npcs.iter_mut().enumerate() {
            let mut world = World {
                map: &self.map,
                flags: &mut self.flags,
                inventory: &mut self.inventory,
                cards: &mut self.cards,
                gold: &mut self.gold,
                dialogue: &mut self.dialogue,
                party: &mut self.party,
                bench: &mut self.bench,
                sounds: &mut sounds,
                traps: &mut self.traps,
                logs: &mut self.logs,
                shop: &mut self.shop,
                giving: &mut self.giving,
                pose: &mut self.pose,
                saving: &mut self.saving,
                light: &mut self.scene_light,
                flash: &mut self.flash,
                sleep: &mut self.sleep,
                pick: &mut self.pick,
                warp: &mut warp,
                wake: &mut wake,
                healed: &mut healed,
                given: &mut self.given,
                fight: &mut self.fight,
                rng: &mut self.rng,
                weather: &mut self.weather,
                leaves: &mut self.leaves,
                puffs: &mut self.puffs,
                emotes: &mut emotes,
                notes: &mut notes,
                camera: &mut camera,
                music: &mut music,
                events: &mut events,
                joined_at: &mut self.joined_at,
                stage: &mut stage,
                lead: &mut lead,
                spark: &mut self.spark,
                teach: &mut self.teach,
                flute,
                raining,
                player: &self.player,
                actors: &actors,
            };
            if npc.danced {
                npc.dance(self.tick);
            } else if !npc.asleep {
                npc.update(i, &mut world);
            }
            actors[i + 1] = presence(npc);
        }
        if camera != self.camera_on {
            (self.camera_on, self.panning) = (camera, true);
        }
        if let Some(stage) = stage {
            self.stage_party(stage);
        }
        for at in notes {
            let _ = self.notes_up.push((at, 0));
        }
        // A new bubble over a head takes the place of the one there.
        for (who, emote) in emotes {
            self.emotes.retain(|&(w, _, _)| w != who);
            let _ = self.emotes.push((who, emote, 0));
        }
        if let (Some(to), None) = (lead, self.lead) {
            self.lead = Some((to, 0));
        }
        if let Some(track) = music {
            self.play_music(track.or(self.map.music()));
        }
        // What the scripts set off, for whoever's waiting for it.
        for event in events {
            for npc in self.npcs.iter_mut() {
                npc.trigger(event);
            }
        }
        for sfx in sounds {
            self.play(sfx);
        }
        if healed {
            self.healing = Some(0);
        }
        if let Some(warp) = warp {
            self.player.walk = 0;
            self.transition = Some((warp, 0));
        }
        if let Some(warp) = wake {
            self.wake_at(warp);
        }
        // Gone right away when a script sets the flag, not a tick later.
        self.hide_by_flags();
    }

    /// Some NPCs are only there while a flag is set, some gone once it is.
    fn hide_by_flags(&mut self) {
        for npc in &mut self.npcs {
            if let Some(flag) = npc.def.when {
                npc.hidden = !self.flags[usize::from(flag)];
            }
            if let Some(flag) = npc.def.unless {
                npc.hidden = self.flags[usize::from(flag)];
            }
            // Beaten for good, unless back after a night; or for now.
            if let Some(flag) = npc.def.away.or(npc.def.defeated)
                && self.flags[usize::from(flag)]
            {
                npc.hidden = true;
            }
            npc.hidden |= npc.beaten;
            // Secret: there only while revealed.
            let feet = npc.def.feet;
            let revealed = self.reveal.is_some_and(|at| within(feet, at, REVEAL));
            npc.veiled = npc.def.secret && !revealed;
        }
    }

    /// Y on the field: casts at the first thing ahead, up to three tiles
    /// off, with an `(on cast …)` section, if anyone knows a spell or the
    /// bag holds a scroll of one.
    fn cast_ahead(&mut self) {
        match self.y_does() {
            Some(YDoes::Npc(npc)) => {
                if !self.npcs[npc].busy() {
                    self.npcs[npc].trigger(npc::CAST_EVENT);
                }
            }
            Some(YDoes::Water(tile)) => {
                self.pick = Pick::Casting {
                    spells: assets::ICE_SPELLS,
                    scrolls: assets::ICE_SCROLLS,
                    at: CastAt::Water(tile),
                };
            }
            // A look around for what's hidden; once revealed, Scan★ again
            // lets it go, for nothing, in case it's in the way. And the
            // Pan Flute, first of the items, where it'd do something.
            Some(YDoes::Around { reveal, light }) => {
                self.pick = Pick::Casting {
                    spells: match (reveal, light) {
                        (true, true) => assets::REVEAL_LIGHT_SPELLS,
                        (true, false) => assets::REVEAL_SPELLS,
                        (false, true) => assets::LIGHT_SPELLS,
                        (false, false) => &[],
                    },
                    scrolls: if light { assets::LIGHT_SCROLLS } else { &[] },
                    at: match self.reveal {
                        Some(_) => CastAt::Dispel,
                        None => CastAt::Reveal,
                    },
                };
            }
            None => {}
        }
    }

    /// What Y would do here, see [`Game::cast_ahead`]: nothing unless
    /// someone can cast or has a scroll or the flute's of use; at someone
    /// ahead who takes spells; else at water ahead not yet frozen, for
    /// Ice, if anyone can cast it; else around, with Scan★, Fire on a dark
    /// map not yet lit, or the flute.
    fn y_does(&self) -> Option<YDoes> {
        let scroll = |(item, &n): (usize, &u8)| {
            n > 0 && skills::taught(item).is_some_and(|s| assets::SKILLS[s].cast())
        };
        let flute = self.flute_useful();
        if menu::casts(&self.party, false).is_empty()
            && !self.inventory.iter().enumerate().any(scroll)
            && !flute
        {
            return None;
        }
        let p = &self.player;
        let target = (2..=CAST_REACH / 4).find_map(|k| {
            let at = p.feet() + p.dir.delta() * (k * 4);
            let castable = |s| npc::can_cast(&self.party, &self.inventory, s);
            self.npcs.iter().position(|npc| {
                npc.present()
                    && npc.takes(&self.flags, castable, flute)
                    && npc.actor.level == p.level
                    && npc.actor.hitbox().offset(4).contains(at)
            })
        });
        if let Some(npc) = target {
            return Some(YDoes::Npc(npc));
        }
        let ice = |&s: &u16| self.party.iter().any(|m| m.learnt[usize::from(s)] > 0);
        let scroll = |&i: &u16| self.inventory[usize::from(i)] > 0;
        let can = assets::ICE_SPELLS.iter().any(ice) || assets::ICE_SCROLLS.iter().any(scroll);
        let water = (1..=CAST_REACH / map::TILE)
            .map(|k| map::tile_of(p.feet() + p.dir.delta() * (k * map::TILE)))
            .find(|t| self.map.freezable(t.x, t.y) && !self.map.iced(t.x, t.y));
        if let Some(tile) = water
            && can
            && p.level == 0
        {
            return Some(YDoes::Water(tile));
        }
        let knows = |&s: &u16| {
            let s = usize::from(s);
            (self.party.iter()).any(|m| m.spells().iter().any(|&(k, _)| k == s))
        };
        let reveal = assets::REVEAL_SPELLS.iter().any(knows);
        let fire = assets::LIGHT_SPELLS.iter().any(ice) || assets::LIGHT_SCROLLS.iter().any(scroll);
        let light = fire && self.map.dark().is_some() && !self.lantern;
        (reveal || light || flute).then_some(YDoes::Around { reveal, light })
    }

    /// Where Scan★'s look is centred: in a battle, where whoever holds it
    /// there looks; else where it was cast on the map.
    fn scan_centre(&self) -> Option<Point> {
        match &self.battle {
            Some(battle) => battle.scan_at(&self.party),
            None => self.reveal,
        }
    }

    /// Whether the Y hint is lit: Y would do something here, Scan★
    /// around only with a secret thing or way within its reach. A hint,
    /// that; Scan★ still works anywhere.
    fn y_lit(&self) -> bool {
        match self.y_does() {
            Some(YDoes::Around { light: true, .. }) => true,
            Some(YDoes::Around { reveal, .. }) => {
                let feet = self.player.feet();
                let near = |at: Point| within(at, feet, REVEAL);
                let secret =
                    (self.npcs.iter()).any(|n| n.def.secret && !n.hidden && near(n.actor.feet()));
                let way = (self.map.warps().iter()).any(|w| w.secret && near(w.area.center()));
                self.flute_useful() || reveal && (secret || way)
            }
            other => other.is_some(),
        }
    }

    /// Whether A would do something here: strike a monster ahead first,
    /// talk to someone ahead, or fish in water ahead with the rod.
    fn a_does(&self) -> bool {
        let talks = self
            .npc_in_front()
            .is_some_and(|i| self.npcs[i].def.talk.is_some());
        let fish = self.has_rod()
            && Fishing::water(&self.map, self.player.feet(), self.player.dir).is_some();
        self.monster_ahead().is_some() || talks || fish
    }

    /// The action buttons in the corner: A, Y and X lit while they'd do
    /// something here, the rest faded in with them; out of the way while
    /// anything else is up.
    fn draw_hints<D: DrawTarget<Color = Rgb565>>(
        &self,
        d: &mut D,
        view: Size,
    ) -> Result<(), D::Error> {
        use embedded_graphics::primitives::{Circle, PrimitiveStyle};
        if self.hints.fade == 0 {
            return Ok(());
        }
        let mut d = Dim {
            inner: d,
            light: self.hints.fade,
        };
        let middle = Point::new(view.width as i32 - 14, view.height as i32 - 14);
        // As on a pad: X up, Y left, A right, B down: empty rings, but X, Y
        // and A when lit, with their letters, three pixels by five, a row
        // a number.
        let buttons = [
            (0, -7, self.hints.x, Some([5, 5, 2, 5, 5])),
            (-7, 0, self.hints.y, Some([5, 5, 2, 2, 2])),
            (7, 0, self.hints.a, Some([2, 5, 7, 5, 5])),
            (0, 7, false, None),
        ];
        for (x, y, lit, letter) in buttons {
            let centre = middle + Point::new(x, y);
            let Some(letter) = letter.filter(|_| lit) else {
                Circle::with_center(centre, 7)
                    .into_styled(PrimitiveStyle::with_stroke(ui::GREY, 1))
                    .draw(&mut d)?;
                continue;
            };
            Circle::with_center(centre, 7)
                .into_styled(PrimitiveStyle::with_fill(ui::WHITE))
                .draw(&mut d)?;
            let pixels = (0..5).flat_map(|row| {
                (0..3)
                    .filter(move |col| letter[row] & (4 >> col) != 0)
                    .map(move |col| {
                        Pixel(centre + Point::new(col - 1, row as i32 - 2), Rgb565::BLACK)
                    })
            });
            d.draw_iter(pixels)?;
        }
        Ok(())
    }

    /// Leaning on a block (`leaning`) for a moment slides it a tile away,
    /// a pixel a tick, if there's room there; and plates under blocks
    /// have their flags set, the others cleared.
    fn push_blocks(&mut self, leaning: bool) {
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

    /// What A would start now, see [`Game::npc_in_front`]: an NPC with
    /// something to say, not saying it yet, when nothing else is up.
    fn actionable(&self) -> Option<usize> {
        let busy = self.dialogue.is_some()
            || self.menu.is_some()
            || self.battle.is_some()
            || self.fishing.is_some()
            || self.slide.is_some()
            || self.jump.is_some()
            || self.sleep.is_some()
            || self.npcs.iter().any(Npc::locks);
        let i = self.npc_in_front().filter(|_| !busy)?;
        let npc = &self.npcs[i];
        (npc.def.talk.is_some() && !npc.busy()).then_some(i)
    }

    /// NPC the player faces and is close enough to talk to.
    /// Who the player would talk to: right in front, or across something
    /// solid a tile wide, like a shopkeeper behind a counter.
    fn npc_in_front(&self) -> Option<usize> {
        let p = &self.player;
        let ahead = |distance: i32| p.feet() + p.dir.delta() * distance;
        let at = |reach: Point| {
            self.npcs.iter().position(|npc| {
                npc.solid()
                    && npc.actor.level == p.level
                    && npc.actor.hitbox().offset(4).contains(reach)
            })
        };
        at(ahead(8)).or_else(|| {
            let counter = Rectangle::new(ahead(8), Size::new(1, 1));
            self.map
                .is_blocked(&counter, p.level)
                .then(|| at(ahead(8 + map::TILE)))
                .flatten()
        })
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
            self.view.set(screen.size());
            return match &self.dialogue {
                Some(dialogue) => dialogue.draw(&mut screen, false, self.tick),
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
        // An overworld is seen from further away, the text staying as big.
        let world_scale = match self.map.overworld() {
            true => SCALES[self.scale.saturating_sub(1)],
            false => scale,
        };
        let mut dim = Dim {
            inner: target,
            // Darker under the menu, or the Cards.
            light: match self.menu.is_some() || self.give.is_some() {
                true => ui::POPUP_LIGHT.min(self.light()),
                false => self.light(),
            },
        };
        let mut screen = Scaled::new(&mut dim, world_scale);
        let size = screen.size();
        self.world_view.set(size);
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
        let _ = actors.push((&self.player, Some(Fighter::Party(0))));
        // The others wait out of sight while the leader sleeps.
        for (i, follower) in self.followers.iter().enumerate() {
            if self.sleep.is_none() {
                let _ = actors.push((follower, Some(Fighter::Party(i + 1))));
            }
        }
        for (i, npc) in self
            .npcs
            .iter()
            .enumerate()
            .filter(|(_, npc)| npc.present() && !npc.flat())
        {
            let enemy = self
                .battle
                .as_ref()
                .and_then(|b| b.enemy_of(i))
                .map(Fighter::Enemy);
            // A battle clears the stage of everyone else; props stay.
            let scenery = matches!(
                npc.actor.sprite,
                Sprite::Tile(_)
                    | Sprite::Tall(_)
                    | Sprite::Soil(_)
                    | Sprite::Icon(_)
                    | Sprite::Chest { .. }
            );
            if self.battle.is_some() && enemy.is_none() && !scenery {
                continue;
            }
            let _ = actors.push((&npc.actor, enemy));
        }
        let (under, front) = self.layered(actors);
        let shadows: heapless::Vec<(Point, u8), { MAX_NPCS + MAX_PARTY }> = under
            .iter()
            .chain(&front)
            .filter_map(|&(actor, fighter)| self.shadow(actor, fighter))
            .collect();
        // In a battle every fighter glows in the dark, where they stand.
        let glowing: heapless::Vec<(Point, i32), { dark::MAX_LIGHTS }> = (under.iter())
            .chain(&front)
            .filter(|&&(_, fighter)| self.battle.is_some() && fighter.is_some())
            .map(|&(actor, _)| {
                let bounds = actor.bounds_at(actor.px());
                (bounds.center(), bounds.size.width as i32)
            })
            .take(dark::MAX_LIGHTS)
            .collect();
        let mut actors = under.into_iter().peekable();
        let mut moved = screen.translated(-view.top_left);
        // Black away from the lights, in the dark.
        let torches = self.map.dark();
        let lights = dark::lights(
            torches.unwrap_or_default(),
            &view,
            self.player.feet() - Point::new(0, 6),
            self.lantern,
            glowing.into_iter(),
            time_ms,
        );
        let mut moved = dark::Dark {
            inner: &mut moved,
            on: torches.is_some(),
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
        // In colour: what's secret, and a battle's weak points.
        let weak = |i: usize| self.battle.as_ref().is_some_and(|b| b.weak_npc(i));
        let secret = |actor: &Actor| {
            (self.npcs.iter().enumerate())
                .any(|(i, npc)| (npc.def.secret || weak(i)) && core::ptr::eq(&npc.actor, actor))
        };
        let colour = |actor: &Actor| grey.set(if secret(actor) { 0 } else { grey_all });
        // Darker under clouds and in the rain.
        let mut world = weather::Shaded {
            inner: &mut greyed,
            weather: &self.weather,
        };
        let birds = self.birds.iter().filter(|_| self.battle.is_none());
        for level in 0..self.map.level_count() {
            self.map
                .draw_levels(&mut world, level..=level, &view, time_ms)?;
            // What lies flat on it, like ice, is part of the ground.
            let flat = self
                .npcs
                .iter()
                .filter(|npc| npc.present() && npc.flat() && usize::from(npc.actor.level) == level);
            for npc in flat.clone() {
                npc.actor.draw(&mut world)?;
            }
            if level == 0 {
                flow::draw_leaves(&mut world, self.map.flows(), time_ms)?;
                for (n, &at) in torches.unwrap_or_default().iter().enumerate() {
                    dark::draw_torch(&mut world, at, n, time_ms)?;
                }
                // Fish in the water: the water again, darker, through their
                // shapes; under ice, the ice over them.
                for (at, size, shape) in self.pond.shadows() {
                    let mut shade = Shade {
                        inner: &mut world,
                        at,
                        shape: &shape,
                        light: fishing::SHADOW_LIGHT,
                        dark: true,
                    };
                    let area = Rectangle::new(at, size);
                    self.map.draw_shadow(&mut shade, 0..=0, &area, time_ms)?;
                    for npc in flat.clone() {
                        npc.actor.draw(&mut shade)?;
                    }
                }
            }
            // Shadows on it, under everyone: the ground again, darker, and
            // what stands on it over them.
            for &(at, _) in shadows.iter().filter(|&&(_, l)| usize::from(l) == level) {
                let mut shade = Shade {
                    inner: &mut world,
                    at,
                    shape: &scaled::SHADOW,
                    light: scaled::SHADOW_LIGHT,
                    dark: true,
                };
                let area = Rectangle::new(at, SHADOW_SIZE);
                self.map
                    .draw_shadow(&mut shade, 0..=level, &area, time_ms)?;
                for npc in flat.clone() {
                    npc.actor.draw(&mut shade)?;
                }
            }
            // Birds on the ground: under everyone, under tree tops.
            if level == 0 {
                for bird in birds.clone() {
                    bird.draw(&mut world, false)?;
                }
            }
            while let Some((actor, fighter)) =
                actors.next_if(|(a, _)| usize::from(a.level) <= level)
            {
                colour(actor);
                self.draw_actor(&mut world, actor, fighter)?;
            }
            grey.set(grey_all);
        }
        for (actor, fighter) in actors {
            colour(actor);
            self.draw_actor(&mut world, actor, fighter)?;
        }
        grey.set(grey_all);
        self.map.draw_above(&mut world, &view, time_ms)?;
        for (actor, fighter) in front {
            colour(actor);
            self.draw_actor(&mut world, actor, fighter)?;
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
        if let Some(fishing) = &self.fishing {
            fishing.draw(&mut world, &self.player)?;
        }
        // Birds in the air and falling leaves, over everything.
        for bird in birds {
            bird.draw(&mut world, true)?;
        }
        self.leaves.draw(&mut world)?;
        self.weather.draw(&mut world)?;
        for &(at, t) in &self.puffs {
            battle::draw_effect(&mut world, &assets::FX_SMOKE, 32, at, t)?;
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
        // What A would start, as in Sea of Stars: a small triangle over
        // it, bobbing.
        if let Some(i) = self.actionable() {
            let actor = &self.npcs[i].actor;
            ui::cursor(
                &mut world,
                Point::new(actor.px().x + 8, actor.top() - 2),
                true,
            )?;
        }
        // Monsters asleep, a sleepy bubble over each.
        let asleep = |n: &&Npc| n.asleep || n.idle == Some(npc::Idle::Doze);
        for npc in self.npcs.iter().filter(asleep).filter(|n| n.present()) {
            let sheet = assets::EMOTES[assets::SLEEPY];
            let size = sheet.size();
            let at = npc.actor.px() + Point::new(8 - size.width as i32 / 2, -(size.height as i32));
            sheet.draw_all(&mut world, at)?;
        }
        for &(who, emote, _) in &self.emotes {
            let actor = match who {
                npc::Bubbler::Npc(i) => self.npcs.get(i).filter(|n| n.present()).map(|n| &n.actor),
                npc::Bubbler::Member(c) => (self.party.iter())
                    .position(|s| s.character == c)
                    .and_then(|k| core::iter::once(&self.player).chain(&self.followers).nth(k)),
            };
            if let Some(actor) = actor {
                let sheet = assets::EMOTES[usize::from(emote)];
                let size = sheet.size();
                let at = actor.px() + Point::new(8 - size.width as i32 / 2, -(size.height as i32));
                sheet.draw_all(&mut world, at)?;
            }
        }
        if let Some((skill, at, t, _)) = self.spell_fx {
            let (sheet, width, _) = spell_fx(skill);
            battle::draw_effect(&mut world, sheet, width, at, t)?;
        }
        // Sparkles on the party when a script heals it.
        if let Some(t) = self.healing {
            for actor in core::iter::once(&self.player).chain(&self.followers) {
                let at = actor.px() + Point::new(8, 8);
                battle::draw_effect(&mut world, &assets::FX_SPARK, 32, at, t / 2)?;
            }
        }
        if let Some(battle) = &self.battle {
            battle.draw_world(&mut world, &self.party)?;
        }

        // Everything else at the scale chosen. Battles mix the two, but
        // there are none on an overworld.
        let mut screen = Scaled::new(&mut dim, scale);
        let size = screen.size();
        self.view.set(size);

        if let Some((_, ticks)) = self.transition {
            // Black bars close from the top and bottom, then open again.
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
            || self.battle.is_some()
            || self.duel.is_some()
            || self.flute.is_some()
            || self.transition.is_some();
        if !busy {
            screen.inner().light = 8;
            self.draw_hints(&mut screen, size)?;
        }
        if let Some(dialogue) = &self.dialogue {
            // Readable in the dark; dimmed under a menu, like the rest.
            if self.menu.is_none() {
                screen.inner().light = 8;
            }
            dialogue.draw(&mut screen, self.dialogue_top(), self.tick)?;
        }
        if let Some(battle) = &self.battle {
            battle.draw_ui(&mut screen, &self.party, &self.inventory, &self.cards)?;
            battle.draw_numbers(&mut screen.translated(-view.top_left))?;
            if battle.flashing() {
                screen.clear(Rgb565::WHITE)?;
            }
        }

        if let Some(flute) = &self.flute {
            screen.inner().light = 8;
            let learnt = |s: usize| self.flags[usize::from(assets::SONGS[s].flag)];
            flute.draw(&mut screen, size, learnt)?;
        }
        if let Some(menu) = &self.menu {
            screen.inner().light = 8;
            let gold = match self.shop {
                Some(npc::Shop::Scales(_)) => u32::from(self.inventory[assets::SCALE]),
                _ => self.gold,
            };
            menu.draw(
                &mut screen,
                &self.inventory,
                &self.cards,
                &self.party,
                gold,
                &self.saves,
            )?;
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
        if let Some((member, _, redeem)) = &self.redeem {
            let size = screen.size();
            let area = Rectangle::new(Point::new(2, 2), size.saturating_sub(Size::new(4, 4)));
            redeem.draw(&mut screen, &area, &self.cards, self.party[*member].mp)?;
        }

        // At the top, or the bottom when a dialogue is at the top or a menu
        // is open, over it; out of the way of a battle's windows too.
        let below = self.dialogue.is_some() && self.dialogue_top()
            || self.menu.is_some()
            || self.battle.as_ref().is_some_and(|b| b.panel_top);
        let y = |height: u32| match below {
            true => size.height as i32 - height as i32 - 4,
            false => 4,
        };
        // A line: as wide as it is, or the screen, scrolling then.
        if let Some(Note::Line(text, ..)) = self.notes.front() {
            let len = battle::rich_width(text);
            let room = len.min(line_room(size.width));
            let row = if battle::has_icons(text) {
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
            battle::draw_rich(&mut screen.clipped(&inner), text, at, row)?;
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
    fn camera(&self, view: Size) -> Point {
        self.camera_at(self.player.px() + Point::new(8, 8) + self.shift, view)
    }

    /// Top left of a `view` centred on `center`, kept inside the map.
    fn camera_at(&self, center: Point, view: Size) -> Point {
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

impl Game {
    /// Now and then a monster on a map just entered is a rare kind
    /// instead, looking it from afar, at most one a map.
    fn rare_monsters(&mut self) {
        for npc in &mut self.npcs {
            let Some(monster) = npc.monster else {
                continue;
            };
            let Some((rare, chance)) = assets::MONSTERS[usize::from(monster)].rare else {
                continue;
            };
            if npc::roll(&mut self.rng) % 100 < u32::from(chance) {
                npc.monster = Some(rare);
                npc.actor.sprite = assets::MONSTERS[usize::from(rare)].sprite;
                break;
            }
        }
    }
}

impl Game {
    /// Party member `caster` casts `skill` at the NPC that asked for it,
    /// see [`Pick::Casting`]: its look plays there, then the script goes
    /// on.
    fn cast_spell(&mut self, skill: usize, caster: usize) {
        let Pick::Casting { at, .. } = self.pick else {
            return;
        };
        let at = match at {
            CastAt::Npc(npc) => self.npcs[npc].actor.px(),
            CastAt::Water(tile) => tile * map::TILE,
            CastAt::Reveal | CastAt::Dispel => self.player.px(),
        } + Point::new(8, 8);
        self.spell_fx = Some((skill, at, 0, caster));
        self.play(spell_fx(skill).2);
    }

    /// A tick of a spell cast on the map; once it's played, the script
    /// that asked for it has it.
    fn update_spell_fx(&mut self) {
        let Some((skill, at, t, caster)) = self.spell_fx else {
            return;
        };
        let (sheet, width, _) = spell_fx(skill);
        let frames = (sheet.size().width / width) as u16;
        if t + 1 < frames * battle::FX_FRAME {
            self.spell_fx = Some((skill, at, t + 1, caster));
        } else {
            self.spell_fx = None;
            let light = assets::LIGHT_SPELLS.contains(&(skill as u16));
            self.pick = match self.pick {
                // Fire around, in the dark: the lantern.
                Pick::Casting {
                    at: CastAt::Reveal | CastAt::Dispel,
                    ..
                } if light => {
                    self.lantern = true;
                    Pick::None
                }
                Pick::Casting {
                    at: CastAt::Water(tile),
                    ..
                } => {
                    self.map.freeze(tile.x, tile.y);
                    Pick::None
                }
                Pick::Casting {
                    at: CastAt::Reveal, ..
                } => {
                    self.reveal = Some(self.player.feet());
                    Pick::None
                }
                Pick::Casting {
                    at: CastAt::Dispel, ..
                } => {
                    self.reveal = None;
                    self.hide_by_flags();
                    Pick::None
                }
                _ => Pick::Picked(Some(skill as u16)),
            };
        }
    }

    /// Puts `random` monsters on free spots of the map, away from the
    /// player and each other.
    fn scatter_monsters(&mut self) {
        let size = self.map.size_px() / map::TILE as u32;
        let (width, height) = (size.width, size.height);
        for i in 0..self.npcs.len() {
            if !self.npcs[i].def.random {
                continue;
            }
            for _ in 0..SCATTER_TRIES {
                let tx = npc::roll(&mut self.rng) % width;
                let ty = npc::roll(&mut self.rng) % height;
                let feet = Point::new(tx as i32, ty as i32) * map::TILE + Point::new(8, 14);
                let mut moved = Npc::new(self.npcs[i].def, &self.map);
                moved.place(feet, &self.map);
                let area = moved.actor.hitbox();
                let near = (feet - self.player.feet()).abs();
                let free = !self.map.is_blocked(&area, moved.actor.level)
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
}

/// How often to try a spot for a `random` monster, and how far from the
/// player it must be, in pixels.
const SCATTER_TRIES: usize = 64;
const SCATTER_AWAY: i32 = 5 * map::TILE;

/// How a spell looks cast on the map: its effect, frames that wide, and
/// its sound; healing's sparkles.
fn spell_fx(skill: usize) -> (&'static assets::Sheet, u32, Sfx) {
    match assets::SKILLS[skill].element() {
        Some(element) => {
            let look = battle::spell_look(element);
            (look.sheet, look.width, look.sound)
        }
        None => (&assets::FX_SPARK, 32, Sfx::Heal),
    }
}

fn npcs(map: &Map) -> heapless::Vec<Npc, MAX_NPCS> {
    map.npcs().iter().map(|def| Npc::new(def, map)).collect()
}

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

/// A game in the village, outside Ben's house, without the morning at home.
#[cfg(test)]
fn in_the_village() -> Game {
    Game::with_map(Map::new(&assets::VILLAGE), Point::new(72, 110))
}

#[cfg(test)]
mod tests {
    use super::*;

    pub(crate) fn press(game: &mut Game, input: Buttons, ticks: u32) {
        for _ in 0..ticks {
            game.update(input);
        }
    }

    fn collides(game: &Game) -> bool {
        game.map
            .is_blocked(&game.player.hitbox(), game.player.level)
    }

    #[test]
    fn start_position_is_free() {
        assert!(!collides(&Game::new()));
    }

    #[test]
    fn walls_stop_the_player() {
        let mut game = Game::new();
        // Walk left for a long time: the border must stop us.
        press(
            &mut game,
            Buttons {
                left: true,
                ..Default::default()
            },
            1000,
        );
        assert!(game.player.hitbox().top_left.x >= 0, "left the map");
        assert!(!collides(&game));
    }

    #[test]
    fn holding_the_joystick_press_cycles_scale() {
        let mut game = Game::new();
        let center = Buttons {
            center: true,
            ..Default::default()
        };
        // Short presses do nothing.
        for _ in 0..5 {
            press(&mut game, center, ZOOM_HOLD - 1);
            game.update(Buttons::default());
        }
        assert_eq!(SCALES[game.scale], 2);
        // Neither does holding it while walking.
        let walking = Buttons {
            right: true,
            ..center
        };
        press(&mut game, walking, 2 * ZOOM_HOLD);
        assert_eq!(SCALES[game.scale], 2);
        // A long press changes it once, however long it's held.
        game.update(Buttons::default());
        press(&mut game, center, 3 * ZOOM_HOLD);
        assert_eq!(SCALES[game.scale], 3);
    }

    /// Zoomed in as far as still shows 120 pixels each way.
    #[test]
    fn the_zoom_fits_the_screen() {
        let mut game = Game::new();
        for (side, scale) in [(240, 2), (128, 1), (100, 1), (360, 3), (320, 2)] {
            game.fit(Size::new(side + 80, side));
            assert_eq!(SCALES[game.scale], scale, "{side}");
        }
    }

    #[test]
    fn rin_is_gone_from_the_dojo_from_the_first_frame() {
        let mut game = Game::new();
        let _ = game.party.push(Stats::new(1));
        let dojo = assets::MAPS
            .iter()
            .position(|map| core::ptr::eq(*map, &assets::DOJO))
            .expect("the dojo");
        game.enter(&assets::Warp {
            area: Rectangle::zero(),
            map: dojo as u8,
            to: Point::new(7 * 16 + 8, 6 * 16),
            facing: None,
            secret: false,
        });
        // Entered half way through the fade, so it's drawn before the next
        // update runs any script.
        let rin = game
            .npcs
            .iter()
            .find(|npc| npc.def.name == "Rin")
            .expect("Rin");
        assert!(rin.hidden, "Rin is still there with Rin in the party");
    }

    pub(crate) fn tap(game: &mut Game, button: Buttons) {
        game.update(button);
        press(game, Buttons::default(), 2);
    }

    pub(crate) const PRESS_A: Buttons = Buttons {
        a: true,
        up: false,
        down: false,
        left: false,
        right: false,
        center: false,
        b: false,
        x: false,
        y: false,
        repeat: false,
    };

    /// Saving from the menu in the village, then loading that save in a
    /// new game, comes back to the same place and everything.
    #[test]
    fn a_save_comes_back() {
        let (x, right, down) = (
            Buttons {
                x: true,
                ..Default::default()
            },
            Buttons {
                right: true,
                ..Default::default()
            },
            Buttons {
                down: true,
                ..Default::default()
            },
        );
        let mut game = crate::npc_tests::open_ground();
        press(&mut game, down, 20);
        (game.gold, game.inventory[1]) = (77, 3);
        let (feet, party) = (game.player.feet(), game.party.len());
        tap(&mut game, x);
        tap(&mut game, right);
        tap(&mut game, right);
        tap(&mut game, right); // Save
        tap(&mut game, PRESS_A); // the first slot
        let (slot, bytes) = game.take_save().expect("nothing to store");
        assert_eq!(slot, 0);
        assert!(game.menu.is_some(), "menu closed after saving");

        let mut game = Game::boot([&bytes, &[], &[]]);
        assert!(game.title.is_some(), "no start screen");
        tap(&mut game, PRESS_A); // Continue: that save, the latest
        assert!(game.title.is_none() && game.slots.is_none());
        assert_eq!(
            (game.player.feet(), game.gold, game.inventory[1]),
            (feet, 77, 3)
        );
        assert_eq!(game.party.len(), party);
    }

    /// Loading a save plays the music of the map it was made on, from
    /// silence, coming up as the screen lights up from dark.
    #[test]
    fn loading_plays_the_maps_music() {
        let mut game = Game::new();
        let cave2 = assets::MAPS.iter().position(|m| m.id == "cave2").unwrap();
        let frog = assets::CAVE2
            .npcs
            .iter()
            .find(|n| n.name == "frog")
            .unwrap();
        game.map = Map::new(&assets::CAVE2);
        game.player = Actor::new(
            Sprite::Character(NINJA),
            &game.map,
            frog.feet + Point::new(0, 16),
            0,
            Dir::Up,
        );
        game.save_to(0);
        assert_eq!(game.map.index(), cave2);
        game.take_audio();
        game.start(game.saves[0].clone());
        let heard = game.take_audio();
        let music = heard
            .iter()
            .rposition(|e| matches!(e, AudioEvent::Music(_)));
        let music = music.expect("no music");
        assert_eq!(
            heard[music],
            AudioEvent::Music(assets::CAVE2.music.unwrap())
        );
        assert_eq!(assets::CAVE2.music, assets::CAVE.music);
        let volume = |e: &AudioEvent| match *e {
            AudioEvent::MusicVolume { volume, ms } => Some((volume, ms > 0)),
            _ => None,
        };
        let volumes: std::vec::Vec<_> = heard[music..].iter().filter_map(volume).collect();
        assert_eq!(volumes, [(0, false), (255, true)], "not from silence");
        assert_eq!(game.light(), 0, "not dark");
        press(&mut game, Buttons::default(), DAWN.into());
        assert_eq!(game.light(), 8, "still dark");
    }

    #[test]
    fn saving_from_the_menu_only_where_there_are_no_monsters() {
        assert!(Map::new(&assets::VILLAGE).safe());
        assert!(Map::new(&assets::HOUSE_BEN).safe());
        assert!(!Map::new(&assets::CAVE).safe());
        assert!(!Map::new(&assets::CAVE2).safe());
    }

    /// Y deletes a save, after asking; No is the answer at first.
    #[test]
    fn a_save_is_deleted_after_asking() {
        let mut game = Game::new();
        game.save_to(1);
        let (_, bytes) = game.take_save().unwrap();
        let mut game = Game::boot([&[], &bytes, &[]]);
        let (down, y) = (
            Buttons {
                down: true,
                ..Default::default()
            },
            Buttons {
                y: true,
                ..Default::default()
            },
        );
        // Load, from Continue on the start screen; the cursor is on the
        // second slot, the latest save.
        tap(&mut game, down);
        tap(&mut game, PRESS_A);
        tap(&mut game, y);
        tap(&mut game, PRESS_A); // No
        assert!(game.saves[1].is_some() && game.take_save().is_none());
        tap(&mut game, y);
        tap(&mut game, down); // Yes
        tap(&mut game, PRESS_A);
        assert!(game.saves[1].is_none());
        assert_eq!(
            game.take_save().map(|(slot, b)| (slot, b.len())),
            Some((1, 0))
        );
    }

    /// The start screen comes first: New Game under the cursor without a
    /// save, starting where `spawn` is.
    #[test]
    fn a_new_game_from_the_start_screen() {
        let mut game = Game::boot([&[], &[], &[]]);
        assert!(game.title.is_some() && game.slots.is_none());
        tap(&mut game, PRESS_A);
        through_the_start(&mut game);
        assert_eq!(game.player.feet(), Game::new().player.feet());
    }

    /// The start screen plays its script's music, not that of where the
    /// game begins.
    #[test]
    fn the_start_screen_has_music_of_its_own() {
        let mut game = Game::boot([&[], &[], &[]]);
        let played: Vec<u8> = (game.take_audio().into_iter())
            .filter_map(|e| match e {
                AudioEvent::Music(track) => Some(track),
                _ => None,
            })
            .collect();
        let begins = &assets::SCRIPT_WARPS[assets::NEW_GAME];
        let home = Map::new(assets::MAPS[usize::from(begins.map)]).music();
        assert!(!played.is_empty(), "quiet");
        assert!(
            home.is_none_or(|home| !played.contains(&home)),
            "{played:?}"
        );
    }

    /// Load opens the slots without New Game, and B goes back; Credits
    /// shows `start.lisp`'s page, and A goes back.
    #[test]
    fn load_and_credits_go_back_to_the_start_screen() {
        let mut game = Game::new();
        game.save_to(0);
        let (_, bytes) = game.take_save().unwrap();
        let mut game = Game::boot([&bytes, &[], &[]]);
        let (down, b) = (
            Buttons {
                down: true,
                ..Default::default()
            },
            Buttons {
                b: true,
                ..Default::default()
            },
        );
        tap(&mut game, down); // Load
        tap(&mut game, PRESS_A);
        assert!(game.slots.is_some(), "no load screen");
        tap(&mut game, b);
        assert!(game.slots.is_none() && game.title.is_some(), "not back");

        tap(&mut game, down); // Credits
        tap(&mut game, PRESS_A);
        press(&mut game, Buttons::default(), 2);
        let said = game.dialogue.as_ref().map(|d| d.text).unwrap_or_default();
        assert!(said.contains("Ninja Adventure"), "credits: {said:?}");
        tap(&mut game, PRESS_A); // all of it
        tap(&mut game, PRESS_A); // closed
        press(&mut game, Buttons::default(), 2);
        assert!(game.dialogue.is_none() && !game.npcs.iter().any(Npc::busy));
        assert!(game.title.is_some(), "left the start screen");
    }

    /// Up to `n` taps of A until the dialogue offers its choices.
    fn until_choosing(game: &mut Game, n: usize) {
        for _ in 0..n {
            if game
                .dialogue
                .as_ref()
                .is_some_and(|d| d.choosing(game.view.get().width))
            {
                return;
            }
            tap(game, PRESS_A);
        }
        panic!("no choices");
    }

    /// A new game: the start screen fades out, the hero joins, the good
    /// morning's said in the dark; then the Hero wakes in bed where the
    /// game begins, its music silent till then, and gets up beside it; not
    /// again on coming back in.
    #[test]
    fn a_new_game_starts_with_a_good_morning() {
        let mut game = Game::boot([&[], &[], &[]]);
        assert!(game.party.is_empty(), "someone there before the start");
        tap(&mut game, PRESS_A); // New Game
        press(&mut game, Buttons::default(), 120);
        assert_eq!(game.light(), 0, "not dark");
        assert_eq!(game.party.len(), 1);
        assert_eq!(
            game.dialogue.as_ref().map(|d| d.text),
            Some("Good morning, Hero!")
        );
        game.take_audio();
        assert!(said(&mut game, 5).contains("elder is waiting"));
        assert!(game.title.is_none() && game.in_bed(), "not in bed");
        assert_eq!(assets::MAPS[game.map.index()].id, "home");
        let heard = game.take_audio();
        let music = heard.iter().position(|e| matches!(e, AudioEvent::Music(_)));
        let silent = AudioEvent::MusicVolume { volume: 0, ms: 0 };
        assert_eq!(heard.get(music.expect("no music") + 1), Some(&silent));
        press(&mut game, Buttons::default(), SLEEP_TICKS.into());
        assert!(game.sleep.is_none() && game.light() == 8, "still in bed");
        assert_eq!(game.player.pos, Game::new().player.pos);
        game.enter(&assets::SCRIPT_WARPS[assets::NEW_GAME]);
        assert!(
            game.sleep.is_none() && game.dialogue.is_none(),
            "morning again"
        );
    }

    /// Through a new game's scene, reading on, till it's begun.
    pub(crate) fn through_the_start(game: &mut Game) {
        for _ in 0..1000 {
            if game.title.is_none() && game.sleep.is_none() {
                return;
            }
            tap(game, PRESS_A);
        }
        panic!("the game didn't begin");
    }

    /// The Sun Song on a rainy day, where it rains: dry for the day.
    #[test]
    fn sun_song_clears_the_rain() {
        let wet = assets::MAPS
            .iter()
            .find(|m| m.rain)
            .expect("a map with rain");
        let mut game = Game::with_map(Map::new(wet), wet.npcs[0].feet);
        let raining = usize::from(assets::RAINING);
        game.flags[raining] = true;
        game.weather = game.weather_here();
        game.sing(assets::LULLABY);
        assert!(game.flags[raining], "the Lullaby's no Sun Song");
        game.sing(assets::SUN_SONG);
        assert!(!game.flags[raining] && game.flash > 0);
    }

    /// A rain song on a dry day, where it rains: rain for the day; where it
    /// doesn't, nothing.
    #[test]
    fn rain_songs_bring_rain() {
        let rainy: Vec<usize> = (0..assets::SONGS.len())
            .filter(|&s| assets::SONGS[s].map == Some(OnMap::Rain))
            .collect();
        assert!(!rainy.is_empty(), "no rain song");
        let raining = usize::from(assets::RAINING);
        for song in rainy {
            for map in [
                assets::MAPS.iter().find(|m| m.rain),
                assets::MAPS.iter().find(|m| !m.rain),
            ] {
                let map = map.expect("maps with rain and without");
                let mut game = Game::with_map(Map::new(map), map.npcs[0].feet);
                game.flags[raining] = false;
                game.sing(song);
                assert_eq!(
                    game.flags[raining],
                    map.rain,
                    "{} on {}",
                    assets::SONGS[song].name,
                    map.id
                );
                assert_eq!(game.weather.wanted().1, map.rain);
            }
        }
    }

    /// Ice at the still water off the bridge, by the island, freezes the
    /// 3×3 tiles around the one ahead; on it the leader slides till
    /// something's in the way, then may turn, and slides off it square on
    /// a tile. Further along, the river flows and doesn't freeze.
    #[test]
    fn ice_freezes_water_to_slide_on() {
        let go = |dir: fn(&mut Buttons)| {
            let mut b = Buttons::default();
            dir(&mut b);
            b
        };
        let (up, down, y) = (
            go(|b| b.up = true),
            go(|b| b.down = true),
            go(|b| b.y = true),
        );
        let mut game = Game::with_map(Map::new(&assets::BRIDGE), Point::new(168, 94));
        game.player.dir = Dir::Up;
        let water = map::tile_of(game.player.feet()) - Point::new(0, 1);
        assert!(game.map.freezable(water.x, water.y), "no water at {water}");
        tap(&mut game, y);
        assert!(game.menu.is_none(), "cast without Ice");
        let ice = assets::SKILL_IDS.iter().position(|&s| s == "ice").unwrap();
        game.party[0].learnt[ice] = 1;
        tap(&mut game, y);
        assert!(game.menu.is_some(), "no picker");
        tap(&mut game, PRESS_A);
        until_cast(&mut game);
        assert!(game.pick == Pick::None);
        let iced = |game: &Game| {
            (water.y - 2..=water.y + 2)
                .flat_map(|y| (water.x - 2..=water.x + 2).map(move |x| (x, y)))
                .filter(|&(x, y)| game.map.iced(x, y))
                .count()
        };
        // Two rows of water; the deck's row doesn't freeze.
        assert_eq!(iced(&game), 6);
        assert!(
            !game
                .map
                .is_blocked(&game.player.hitbox().translate(Point::new(0, -16)), 0)
        );
        // Up it slides, to the water still open, up held or not.
        press(&mut game, up, 11);
        assert!(game.slide.is_some(), "not sliding");
        press(&mut game, Buttons::default(), 30);
        assert!(game.slide.is_none() && game.on_ice());
        assert_eq!(map::tile_of(game.player.feet()), water - Point::new(0, 1));
        // Down, off it, square on the deck.
        tap(&mut game, down);
        press(&mut game, Buttons::default(), 30);
        assert!(game.slide.is_none() && !game.on_ice());
        assert_eq!(game.player.px(), (water + Point::new(0, 1)) * map::TILE);
        // A new map, no ice.
        game.map = Map::new(&assets::BRIDGE);
        assert_eq!(iced(&game), 0);
        assert!(!game.map.freeze(18, 4), "the river froze");
    }

    /// In the dark mine, Y with nothing ahead offers Fire: cast, it lights
    /// the party's way, for its MP, till the map's left.
    #[test]
    fn fire_lights_the_dark() {
        let mut game = Game::with_map(Map::new(&assets::CAVE), Point::new(264, 340));
        (game.sleep, game.dialogue) = (None, None);
        assert!(game.map.dark().is_some(), "the mine isn't dark");
        let y = Buttons {
            y: true,
            ..Buttons::default()
        };
        tap(&mut game, y);
        assert!(game.menu.is_none(), "cast without Fire");
        let fire = assets::SKILL_IDS.iter().position(|&s| s == "fire").unwrap();
        game.party[0].learnt[fire] = 1;
        assert!(game.y_lit(), "Y not lit for Fire");
        let mp = game.party[0].mp;
        tap(&mut game, y);
        assert!(game.menu.is_some(), "no picker");
        tap(&mut game, PRESS_A);
        until_cast(&mut game);
        assert!(game.lantern, "no light");
        assert_eq!(game.party[0].mp, mp - assets::SKILLS[fire].mp);
        assert!(!game.y_lit(), "Y lit, the light on");
        let stairs = game
            .map
            .warps()
            .iter()
            .find(|w| assets::MAPS[usize::from(w.map)].id == "cave2");
        game.enter(stairs.expect("no stairs down"));
        assert!(!game.lantern, "still lit on another map");
    }

    /// Only whoever stands under the bridge or a tree top goes under it;
    /// beside the bridge, the bridge doesn't cut anyone in half.
    #[test]
    fn only_those_under_a_bridge_go_under_it() {
        let at = |x, y| {
            let game = Game::with_map(Map::new(&assets::VILLAGE), Point::new(x, y));
            game.stands_under(&game.player)
        };
        assert!(at(244, 412), "beside the bridge, its sprite under it");
        assert!(!at(252, 412), "clear of the bridge");
        assert!(at(226, 412), "under the bridge");
        assert!(at(280, 446), "under the trees");
        assert!(!at(280, 430), "in front of the trees");
        // Under it on the road, the top of the head too: the bridge's end
        // over the fence is on its level, not drawn under whoever is below.
        let game = Game::with_map(Map::new(&assets::VILLAGE), Point::new(226, 356));
        assert!(game.stands_under(&game.player));
        let head = Rectangle::new(game.player.px(), Size::new(16, 1));
        assert!(game.map.is_covered(&head, 0), "the head pokes out");
    }

    /// A follower in front of a chest, feet under a bush, goes under the
    /// bush, and the chest behind them with them, drawn first.
    #[test]
    fn whoever_is_behind_someone_under_goes_under_too() {
        let feet = pond_chest().feet;
        let mut game = Game::with_map(Map::new(&assets::VILLAGE), feet + Point::new(-18, 4));
        let chest = game.npcs.iter().position(|n| n.def.feet == feet).unwrap();
        let rin = Actor::new(
            Sprite::Character(NINJA),
            &game.map,
            feet + Point::new(0, 6),
            0,
            Dir::Up,
        );
        assert!(game.stands_under(&rin), "not under the bush");
        game.followers.clear();
        let _ = game.followers.push(rin);
        let actors: Actors = [(&game.followers[0], None), (&game.npcs[chest].actor, None)]
            .into_iter()
            .collect();
        let (under, front) = game.layered(actors);
        assert!(front.is_empty(), "the chest stayed in front");
        assert!(
            core::ptr::eq(under[0].0, &game.npcs[chest].actor),
            "the chest not first"
        );
    }

    /// The village chest by the pond, under a bush.
    fn pond_chest() -> &'static npc::NpcDef {
        let near = |n: &&npc::NpcDef| (n.feet - Point::new(448, 292)).x.abs() < 24;
        let mut chests = assets::VILLAGE.npcs.iter().filter(|n| n.chest.is_some());
        chests.find(near).expect("the chest by the pond")
    }

    /// A golden dish raises a stat for good, shown before like gear.
    #[test]
    fn golden_dishes_raise_stats_for_good() {
        let (tamago, stew) = (item_index("gold-tamago"), item_index("gold-stew"));
        let mut hero = Stats::new(0);
        let (speed, max_hp, hp) = (hero.get(items::Stat::Speed), hero.max_hp, hero.hp);
        assert_eq!(hero.effect_of(tamago), Some(("SPD", speed, speed + 1)));
        let mut inventory = [0; assets::ITEM_COUNT];
        (inventory[tamago], inventory[stew]) = (1, 1);
        let said = hero.use_item(&mut inventory, tamago);
        assert_eq!(said.as_str(), "SPD +1 for good!");
        assert_eq!(
            (hero.get(items::Stat::Speed), inventory[tamago]),
            (speed + 1, 0)
        );
        hero.use_item(&mut inventory, stew);
        assert_eq!((hero.max_hp, hero.hp), (max_hp + 10, hp + 10));
    }

    /// Every card but those one of a kind can be had again and again:
    /// dropped by a monster on a map, won in a game that isn't friendly,
    /// fished, or opened from an item. Chests and gifts are once only.
    #[test]
    fn every_card_comes_again() {
        use crate::{
            items::{Effect, Gain},
            npc::Op,
        };
        let cards = |gains: &'static [(Gain, u8)]| {
            gains.iter().filter_map(|&(gain, _)| match gain {
                Gain::Card(card) => Some(card),
                _ => None,
            })
        };
        let mut again = [false; assets::CARD_COUNT];
        let opened = assets::ITEMS.iter().filter_map(|item| match item.effect {
            Effect::Random(gains) => Some(gains),
            _ => None,
        });
        let fished = assets::MAPS
            .iter()
            .flat_map(|map| map.fishing.iter().map(|w| w.catches));
        for card in opened.chain(fished).flat_map(cards) {
            again[card] = true;
        }
        for npc in assets::MAPS.iter().flat_map(|map| map.npcs) {
            let monster = npc.monster.map(|m| assets::MONSTERS[usize::from(m)].ops);
            for op in npc.ops.iter().chain(monster.unwrap_or_default()) {
                match *op {
                    Op::Cards {
                        deck,
                        friendly: false,
                        ..
                    } => deck
                        .iter()
                        .for_each(|&card| again[usize::from(card)] = true),
                    Op::DropCard { card, .. } => again[usize::from(card)] = true,
                    _ => {}
                }
            }
        }
        let once: Vec<&str> = (assets::CARDS.iter().zip(again))
            .filter(|&(card, again)| !again && !card.unique)
            .map(|(card, _)| card.name)
            .collect();
        assert!(once.is_empty(), "not unique, but only so many of: {once:?}");
    }

    /// It rains one day in about four, a night's sleep deciding.
    #[test]
    fn it_rains_some_days() {
        let mut game = crate::npc_tests::open_ground();
        let mut rainy = 0;
        for _ in 0..100 {
            game.sleep = Some(Sleep {
                pillow: game.player.px(),
                from: game.player.pos,
                dir: Dir::Down,
                ticks: 0,
            });
            press(&mut game, Buttons::default(), u32::from(SLEEP_TICKS) + 1);
            rainy += u32::from(game.flags[usize::from(assets::RAINING)]);
        }
        assert!((10..=45).contains(&rainy), "{rainy} rainy days in 100");
    }

    /// The river and the pond each have something the other hasn't.
    #[test]
    fn each_water_has_its_own_catch() {
        let waters = assets::VILLAGE.fishing;
        assert_eq!(waters.len(), 2);
        for (i, water) in waters.iter().enumerate() {
            let other = waters[1 - i].catches;
            let own = |&&(gain, _): &&(Gain, u8)| !other.iter().any(|&(g, _)| g == gain);
            assert!(water.catches.iter().any(|c| own(&c)), "water {i}");
        }
    }

    /// X while a note like "Got Big Sword" is up, or a moment after, lit
    /// in the action buttons' hint from the start, the item still held
    /// up, opens the bag on that item, the note gone; later, on the
    /// first.
    #[test]
    fn x_after_got_opens_the_bag_on_it() {
        let (apple, sword) = (item_index("apple"), item_index("big-sword"));
        let x = Buttons {
            x: true,
            ..Buttons::default()
        };
        // The bag's cursor after X, `after` ticks after the note's gone,
        // and whether X was lit.
        let open_after = |after: u16| {
            let mut game = Game::with_map(Map::new(battle_tests::arena(0)), Point::new(40, 46));
            (game.inventory[apple], game.inventory[sword]) = (1, 1);
            // As when it comes in: its note, and held up.
            let _ = game.notes.push_back(Note::Got(Gain::Item(sword), 1));
            game.holding = Some((sword, 0));
            tap(&mut game, Buttons::default());
            if after > 0 {
                while !game.notes.is_empty() {
                    tap(&mut game, Buttons::default());
                }
                press(&mut game, Buttons::default(), after.into());
            }
            let lit = game.hints.x;
            tap(&mut game, x);
            assert!(game.notes.is_empty(), "the note's gone");
            let menu = game.menu.as_ref().unwrap();
            let at = menu::owned(&game.inventory).position(|i| i == sword);
            (menu.cursor(), at, lit)
        };
        let (cursor, at, lit) = open_after(0);
        assert!(at > Some(0), "the sword first");
        assert_eq!((Some(cursor), lit), (at, true), "while it's up");
        let (cursor, at, lit) = open_after(RECENT_TICKS - 10);
        assert_eq!((Some(cursor), lit), (at, true), "a moment after");
        let (cursor, _, lit) = open_after(RECENT_TICKS + 10);
        assert_eq!((cursor, lit), (0, false), "long after");
    }

    /// A song of the player's own on the flute, a pause after it: its
    /// grade logged, the flute still up.
    #[test]
    fn a_song_of_ones_own_is_graded() {
        let mut game = Game::with_map(Map::new(battle_tests::arena(0)), Point::new(40, 46));
        game.flute_up(flute::Flute::new());
        let none = Buttons::default();
        // G A B A G.
        for b in [
            Buttons { down: true, ..none },
            Buttons { left: true, ..none },
            Buttons {
                right: true,
                ..none
            },
            Buttons { left: true, ..none },
            Buttons { down: true, ..none },
        ] {
            tap(&mut game, b);
        }
        game.take_logs();
        press(&mut game, none, 3 * TICKS_PER_SECOND);
        let logs = game.take_logs();
        let logs: Vec<&str> = logs.iter().map(|l| l.as_str()).collect();
        assert_eq!(
            logs,
            ["free song G A B A G: shape 3, intervals 3, ending 3 = S"]
        );
        assert!(game.flute.is_some(), "put away");
    }

    /// X on a note like "Got Slime card": the Cards open on its kind, B
    /// back to the bag on the Cards.
    #[test]
    fn x_after_a_card_opens_the_cards_on_it() {
        let mut game = Game::with_map(Map::new(battle_tests::arena(0)), Point::new(40, 46));
        (
            game.inventory[item_index("apple")],
            game.inventory[assets::CARD_CASE],
        ) = (1, 1);
        game.cards.add(cards::Card::plain(3));
        let _ = game.notes.push_back(Note::Got(Gain::Card(3), 1));
        tap(&mut game, Buttons::default());
        assert!(game.hints.x, "X not lit");
        tap(
            &mut game,
            Buttons {
                x: true,
                ..Buttons::default()
            },
        );
        let menu = game.menu.as_ref().expect("no bag");
        assert_eq!(menu.case.as_ref().map(case::Case::card), Some(3));
        let at = menu::owned(&game.inventory).position(|i| i == assets::CARD_CASE);
        assert_eq!(Some(menu.cursor()), at);
        assert!(game.notes.is_empty(), "the note's still up");
    }

    /// Left held along a kind's copies, given away, moves on by itself
    /// after a moment, as up and down do in lists.
    #[test]
    fn left_held_along_the_copies() {
        let mut game = Game::with_map(Map::new(battle_tests::arena(0)), Point::new(40, 46));
        for exp in [0, 16, 48, 96, 0] {
            game.cards.add(cards::Card {
                exp,
                ..cards::Card::plain(1)
            });
        }
        game.giving = true;
        tap(&mut game, Buttons::default());
        game.give.as_mut().unwrap().grid.cursor = 1;
        tap(&mut game, PRESS_A);
        let which = |game: &Game| game.give.as_ref().unwrap().which();
        assert_eq!(which(&game), Some(4), "the worst first");
        let left = Buttons {
            left: true,
            ..Buttons::default()
        };
        press(&mut game, left, (REPEAT_DELAY + REPEAT_EVERY + 1).into());
        assert_eq!(which(&game), Some(1), "pressed, then twice by itself");
    }

    /// Standing below the stone frog of `map`, facing it.
    fn at_the_frog(map: &'static assets::MapData) -> Game {
        let frog = map.npcs.iter().find(|n| n.name == "frog").unwrap();
        let below = Point::new(frog.feet.x, frog.feet.y + 10);
        let mut game = Game::with_map(Map::new(map), below);
        game.player.dir = Dir::Up;
        game
    }

    /// The stone frog by the stairs to the boss saves, after a word.
    #[test]
    fn the_frog_saves() {
        let mut game = at_the_frog(&assets::CAVE2);
        until_choosing(&mut game, 20);
        tap(&mut game, PRESS_A); // Save
        assert!(game.slots.is_some(), "no save screen");
        tap(&mut game, PRESS_A); // the first slot, empty
        assert!(game.slots.is_some(), "closed after saving");
        let (slot, bytes) = game.take_save().expect("nothing to store");
        assert_eq!(slot, 0);
        assert_eq!(Save::decode(&bytes).map(|s| s.map), Some(game.map.index()));
        let b = Buttons {
            b: true,
            ..Default::default()
        };
        tap(&mut game, b);
        assert!(game.slots.is_none(), "didn't close");

        // Loading it, A still held from choosing the slot doesn't talk to
        // the frog again.
        let mut game = Game::boot([&bytes, &[], &[]]);
        for _ in 0..10 {
            game.update(PRESS_A);
        }
        assert!(game.slots.is_none(), "the save screen came up again");
        assert!(game.dialogue.is_none(), "talking to the frog again");
    }

    /// A 240×240 screen, like the console's, that keeps nothing drawn.
    struct Blank;

    impl OriginDimensions for Blank {
        fn size(&self) -> Size {
            Size::new(240, 240)
        }
    }

    impl DrawTarget for Blank {
        type Color = Rgb565;
        type Error = core::convert::Infallible;

        fn draw_iter<I>(&mut self, _: I) -> Result<(), Self::Error>
        where
            I: IntoIterator<Item = Pixel<Self::Color>>,
        {
            Ok(())
        }
    }

    /// On the overworld the leader walks alone, the world drawn a scale
    /// smaller, the text not; back on a map, the others follow again.
    #[test]
    fn the_overworld_is_walked_alone() {
        let map = Box::leak(Box::new(assets::MapData {
            overworld: true,
            ..crate::npc_tests::open_map()
        }));
        let mut game = Game::with_map(Map::new(map), Point::new(64, 70));
        let _ = game.party.push(Stats::new(1));
        game.update(Buttons::default());
        assert!(game.followers.is_empty(), "followed onto the overworld");
        game.draw(&mut Blank).unwrap();
        assert_eq!(game.view.get(), Size::new(120, 120), "text got smaller");
        assert_eq!(game.world_view.get(), Size::new(240, 240));
        let village = assets::MAPS.iter().position(|m| m.id == "village");
        game.enter(&assets::Warp {
            area: Rectangle::zero(),
            map: village.unwrap() as u8,
            to: Point::new(72, 110),
            facing: None,
            secret: false,
        });
        game.update(Buttons::default());
        assert_eq!(game.followers.len(), 1, "left behind");
        game.draw(&mut Blank).unwrap();
        assert_eq!(game.world_view.get(), game.view.get());
    }

    /// A door whooshes, and the music playing keeps on, not started again,
    /// where it's the same; the leader arrives facing the way they went.
    #[test]
    fn doors_whoosh_and_keep_the_music() {
        let house = assets::MAPS.iter().position(|m| m.id == "house-ben");
        let door = assets::Warp {
            area: Rectangle::new(Point::new(32, 16), Size::new(16, 16)),
            map: house.unwrap() as u8,
            to: Point::new(72, 110),
            facing: None,
            secret: false,
        };
        let map = Box::leak(Box::new(assets::MapData {
            music: assets::HOUSE_BEN.music,
            warps: Box::leak(Box::new([door])),
            ..crate::npc_tests::open_map()
        }));
        let mut game = Game::with_map(Map::new(map), Point::new(40, 46));
        assert!(
            matches!(game.take_audio()[..], [AudioEvent::Music(_)]),
            "no music"
        );
        let up = Buttons {
            up: true,
            ..Default::default()
        };
        press(&mut game, up, 30);
        press(&mut game, Buttons::default(), TRANSITION.into());
        assert_eq!(assets::MAPS[game.map.index()].id, "house-ben");
        assert_eq!(game.take_audio()[..], [AudioEvent::Sfx(Sfx::Door)]);
        assert_eq!(game.player.dir, Dir::Up);
    }

    /// Until a spell cast on the map has played out.
    pub(crate) fn until_cast(game: &mut Game) {
        for _ in 0..120 {
            if game.spell_fx.is_none() {
                break;
            }
            game.update(Buttons::default());
        }
        assert!(game.spell_fx.is_none(), "still casting");
        game.update(Buttons::default());
    }

    pub(crate) fn item_index(id: &str) -> usize {
        assets::ITEM_IDS.iter().position(|&i| i == id).unwrap()
    }

    /// Everything said until the dialogue closes, A going on, at most `n`
    /// taps.
    pub(crate) fn said(game: &mut Game, n: usize) -> std::string::String {
        let mut said = std::string::String::new();
        for _ in 0..n {
            let Some(dialogue) = &game.dialogue else {
                break;
            };
            said += dialogue.text;
            tap(game, PRESS_A);
        }
        said
    }

    /// Walking onto the bridge high up or low down, the ambush leads the
    /// party to its middle first, facing the way Hana comes from.
    #[test]
    fn the_ambush_leads_to_the_middle_of_the_bridge() {
        let left = Buttons {
            left: true,
            ..Buttons::default()
        };
        for y in [94, 126, 140] {
            let mut game = Game::with_map(Map::new(&assets::BRIDGE), Point::new(600, y));
            let _ = game.party.push(Stats::new(1));
            for _ in 0..300 {
                if game.dialogue.is_some() {
                    break;
                }
                game.update(left);
            }
            assert!(game.dialogue.is_some(), "no scene from y {y}");
            let spot = Actor::pos_for(Point::new(536, 126));
            assert_eq!(game.player.pos, spot, "from y {y}");
            assert_eq!(game.player.dir, Dir::Left);
            // Rin, alert: `alert` is the 21st bubble.
            let alert = (npc::Bubbler::Member(1), 20);
            assert!(
                game.emotes.iter().any(|&(w, e, _)| (w, e) == alert),
                "{:?}",
                game.emotes
            );
        }
    }

    /// The rubble blocks its whole tile: no slipping past along the top of
    /// it to the stairs (a tester did).
    #[test]
    fn no_sneaking_past_the_rubble() {
        let go = |dir: fn(&mut Buttons)| {
            let mut b = Buttons::default();
            dir(&mut b);
            b
        };
        let (up, left, right) = (
            go(|b| b.up = true),
            go(|b| b.left = true),
            go(|b| b.right = true),
        );
        // Up under the rocks beside the stairs, sideways some, up again.
        for (start, side) in [(26, right), (28, left)] {
            for steps in 0..=24 {
                let mut game = Game::with_map(
                    Map::new(&assets::CAVE),
                    Point::new(start * 16 + 8, 7 * 16 + 14),
                );
                let cave = game.map.size_px();
                press(&mut game, up, 30);
                press(&mut game, side, steps);
                press(&mut game, up, 30);
                press(&mut game, Buttons::default(), TRANSITION.into());
                assert_eq!(
                    game.map.size_px(),
                    cave,
                    "got past the rubble from x {start}, {steps} steps"
                );
            }
        }
    }

    /// Railings keep the player on the village bridge, above the river.
    #[test]
    fn the_village_bridge_has_railings() {
        let map = Map::new(&assets::VILLAGE);
        let start = Point::new(14 * 16, 23 * 16 + 14); // between the planks
        for dx in [-1, 1] {
            let mut player = Actor::new(Sprite::Character(NINJA), &map, start, 1, Dir::Down);
            for _ in 0..64 {
                player.move_by(&map, Point::new(dx, 0) * SPEED, |area| {
                    map.is_blocked(area, 1)
                });
            }
            assert!(
                (13..=14).contains(&(player.feet().x / 16)),
                "walked off the bridge"
            );
        }
    }

    /// Money compared and taken: all there is if there isn't enough, a
    /// trap then.
    #[test]
    fn money_is_compared_and_taken() {
        static OPS: [npc::Op; 4] = [
            npc::Op::JumpIfCompare {
                left: npc::Num::Money,
                cmp: npc::Cmp::Lt,
                right: npc::Num::Int(5),
                value: true,
                target: 2,
            },
            npc::Op::Set(0),
            npc::Op::TakeGold(npc::Num::Int(5)),
            npc::Op::End,
        ];
        let mut game = crate::npc_tests::starting(&OPS);
        (game.gold, game.flags[0]) = (3, false);
        game.take_traps();
        game.npcs[0].restart();
        game.update(Buttons::default());
        assert!(!game.flags[0], "3 < 5 should jump past the set");
        assert_eq!(game.gold, 0);
        assert_eq!(game.take_traps()[..], ["take-money: not that much money"]);
    }

    /// Money worked out: half of it given; a division by 0 is a trap and
    /// 0.
    #[test]
    fn money_worked_out() {
        use npc::{Calc, Num};
        static OPS: [npc::Op; 3] = [
            npc::Op::GiveGold(Num::Calc(Calc::Div, &Num::Money, &Num::Int(2))),
            npc::Op::TakeGold(Num::Calc(Calc::Div, &Num::Money, &Num::Int(0))),
            npc::Op::End,
        ];
        let mut game = crate::npc_tests::starting(&OPS);
        game.gold = 10;
        game.take_traps();
        game.npcs[0].restart();
        game.update(Buttons::default());
        assert_eq!(game.gold, 15);
        assert_eq!(game.take_traps()[..], ["division by 0"]);
    }

    /// `(trap "text")` tells the console, as does joining a full party;
    /// `(log "text")` notes something, apart from them.
    #[test]
    fn traps_tell_the_console() {
        static OPS: [npc::Op; 4] = [
            npc::Op::Trap("here"),
            npc::Op::Log("fine"),
            npc::Op::Join(1),
            npc::Op::End,
        ];
        let mut game = crate::npc_tests::starting(&OPS);
        while !game.party.is_full() {
            let _ = game.party.push(Stats::new(0));
        }
        game.take_traps();
        game.take_logs();
        game.npcs[0].restart();
        game.update(Buttons::default());
        assert_eq!(game.take_traps()[..], ["here", "join: the party is full"]);
        assert_eq!(game.take_logs()[..], ["fine"]);
        assert!(game.take_traps().is_empty() && game.take_logs().is_empty());
    }

    /// Those following keep their distance, walking or running.
    #[test]
    fn the_party_follows_in_the_players_steps() {
        let mut game = in_the_village();
        let _ = game.party.push(Stats::new(1));
        // Nobody wandering into the way.
        for npc in &mut game.npcs {
            npc.hidden = true;
        }
        game.update(Buttons::default());
        assert_eq!(
            game.followers[0].pos, game.player.pos,
            "should start on the player"
        );
        // Down onto the lane, walking with B held, then running along it,
        // half as far again a tick: she keeps her distance.
        press(
            &mut game,
            Buttons {
                down: true,
                b: true,
                ..Default::default()
            },
            16,
        );
        let x = game.player.px().x;
        press(
            &mut game,
            Buttons {
                right: true,
                ..Default::default()
            },
            32,
        );
        let (rin, hiro) = (game.followers[0].px(), game.player.px());
        assert_eq!(hiro.x, x + 48, "ran a pixel a step, one and a half a tick");
        assert_eq!((rin.x, rin.y), (hiro.x - FOLLOW_GAP as i32, hiro.y));
        assert!(game.followers[0].walk > 0);
        // Standing still: so does she.
        press(&mut game, Buttons::default(), 30);
        assert_eq!(game.followers[0].px(), rin);
        assert_eq!(game.followers[0].walk, 0);
        // Back the way they came, then through a door: everyone arrives
        // together.
        press(
            &mut game,
            Buttons {
                left: true,
                b: true,
                ..Default::default()
            },
            48,
        );
        press(
            &mut game,
            Buttons {
                up: true,
                b: true,
                ..Default::default()
            },
            30,
        );
        press(&mut game, Buttons::default(), TRANSITION.into());
        assert_ne!(game.map.size_px(), Map::new(&assets::VILLAGE).size_px());
        assert_eq!(game.followers[0].pos, game.player.pos);
    }

    #[test]
    fn camera_stays_inside_map() {
        let game = Game::new();
        let cam = game.camera(Size::new(120, 120));
        assert!(cam.x >= 0 && cam.y >= 0);
        // A view larger than the map is centred.
        let cam = game.camera(Size::new(1000, 1000));
        assert!(cam.x < 0 && cam.y < 0);
    }
}

#[cfg(test)]
mod battle_tests {
    use super::*;
    use crate::{
        assets::{Level, MapData},
        battle::Fighter,
        items::Stat,
        npc::NpcDef,
        tests::{item_index, said, tap},
    };

    static OPEN: [u8; 64] = [0; 64];
    static LEVELS: [Level; 1] = [Level {
        layers: &[],
        collision: &OPEN,
        ground: 0,
    }];

    /// An open 8×8 room with a monster (`MONSTERS[n]`) at tile (3, 2).
    pub(crate) fn arena(monster: u16) -> &'static MapData {
        arena_under(monster, &[])
    }

    /// The same with up to four monsters, the first where that one is, the
    /// others beside it: near enough to join the fight.
    pub(crate) fn arena_of(monsters: &[u16]) -> &'static MapData {
        let first = arena(monsters[0]);
        let spots = [(56, 46), (72, 46), (56, 62), (72, 62)];
        let npcs: std::vec::Vec<NpcDef> = (monsters.iter().zip(spots))
            .map(|(&m, (x, y))| NpcDef {
                monster: Some(m),
                feet: Point::new(x, y),
                ..first.npcs[0]
            })
            .collect();
        Box::leak(Box::new(MapData {
            npcs: npcs.leak(),
            ..*first
        }))
    }

    /// The same, with `above` layers.
    fn arena_under(monster: u16, above: &'static [&'static [u16]]) -> &'static MapData {
        arena_with(monster, above, (0, false))
    }

    /// The same, the monster with a reach (in tiles), maybe lying in
    /// ambush; facing left.
    fn arena_with(
        monster: u16,
        above: &'static [&'static [u16]],
        (reach, ambush): (u8, bool),
    ) -> &'static MapData {
        let npcs: &'static [NpcDef] = Box::leak(Box::new([NpcDef {
            name: "foe",
            sprite: Sprite::Character(NINJA),
            poses: None,
            chest: None,
            opened: None,
            plot: None,
            monster: Some(monster),
            feet: Point::new(56, 46),
            level: 0,
            dir: Dir::Left,
            ops: &[],
            start: None,
            talk: None,
            touch: None,
            when: None,
            unless: None,
            defeated: None,
            reach,
            ambush,
            random: false,
            push: false,
            secret: false,
            events: &[],
            away: None,
        }]));
        Box::leak(Box::new(MapData {
            width: 8,
            height: 8,
            levels: &LEVELS,
            above,
            zones: &[],
            fishing: &[],
            lying: &[],
            flowing: &[],
            plates: &[],
            gaps: &[],
            warps: &[],
            music: None,
            exit: None,
            id: "test",
            name: "Test",
            npcs,
            birds: &[],
            leaves: 0,
            clouds: 0,
            rain: false,
            overworld: false,
            dark: false,
            torches: &[],
        }))
    }

    const A: Buttons = Buttons {
        a: true,
        up: false,
        down: false,
        left: false,
        right: false,
        center: false,
        b: false,
        x: false,
        y: false,
        repeat: false,
    };

    /// A game standing right next to the monster, the battle started.
    fn fight(monster: u16) -> Game {
        let mut game = Game::with_map(Map::new(arena(monster)), Point::new(46, 46));
        game.update(Buttons::default());
        assert!(
            game.battle.is_some(),
            "touching a monster didn't start a battle"
        );
        gather(&mut game);
        game
    }

    /// Lets the monsters walk into view.
    fn gather(game: &mut Game) {
        for _ in 0..=battle::GATHER_TICKS {
            game.update(Buttons::default());
        }
    }

    /// Kagemaru below 40% takes the Amulet for good, off whoever wears it
    /// or from the bag, said so; beaten, he gets away in smoke without a
    /// blink, the battle won: gold, AP and his Smoke Bomb, nothing stolen
    /// back, and he stays gone.
    #[test]
    fn kagemaru_takes_the_amulet_and_gets_away() {
        let kagemaru = assets::MONSTERS.iter().position(|m| m.name == "Kagemaru");
        let mut game = fight(kagemaru.unwrap() as u16);
        let amulet = item_index("amulet");
        let hero = &mut game.party[0];
        hero.gear[Slot::Accessory as usize] = Some(amulet as u16);
        (hero.max_hp, hero.hp, hero.defense) = (9999, 9999, 999);
        let battle = game.battle.as_mut().unwrap();
        let most = battle.enemy_hp(0);
        battle.set_enemy_hp(0, most * 30 / 100);
        let said = std::cell::RefCell::new(std::string::String::new());
        let hear = |game: &Game| {
            let message = game.battle.as_ref().unwrap().message();
            if !said.borrow().ends_with(message) {
                said.borrow_mut().push_str(message);
            }
        };
        fight_until(&mut game, &DEFEND, |game| {
            hear(game);
            game.party[0].worn(Slot::Accessory).is_none()
        });
        assert_eq!(game.inventory[amulet], 0);
        fight_until(&mut game, &[], |game| {
            hear(game);
            said.borrow().contains("took the Amulet")
        });
        let mut said = said.into_inner();
        let (gold, bomb) = (game.gold, item_index("smoke-bomb"));
        game.battle.as_mut().unwrap().set_enemy_hp(0, 1);
        game.party[0].attack = 999;
        let mut smoke = false;
        for _ in 0..3000 {
            let Some(battle) = &game.battle else { break };
            if !said.ends_with(battle.message()) {
                said += battle.message();
            }
            smoke |= !battle.look(battle::Fighter::Enemy(0), &game.party).visible;
            game.update(A);
            game.update(Buttons::default());
        }
        assert!(said.contains("isn't over") && smoke, "{said}");
        assert_eq!(game.gold, gold + 500);
        assert_eq!((game.inventory[bomb], game.inventory[amulet]), (1, 0));
        assert!(game.npcs.iter().all(|n| n.monster.is_none() || n.hidden));
    }

    /// Kagemaru opens with a Mirror, three of his turns: a spell at him
    /// comes back at whoever cast it, his ring showing it; then two turns
    /// without. His zone techniques hit those beside the target too.
    #[test]
    fn kagemaru_mirrors_and_sweeps() {
        let kagemaru = assets::MONSTERS.iter().position(|m| m.name == "Kagemaru");
        let arena = arena(kagemaru.unwrap() as u16);
        let mut game = Game::with_map(Map::new(arena), Point::new(46, 46));
        let rin = assets::CHARACTER_IDS
            .iter()
            .position(|&c| c == "rin")
            .unwrap();
        let _ = game.party.push(Stats::new(rin as u16));
        game.update(Buttons::default());
        gather(&mut game);
        let fire = skill_index("fire");
        for stats in game.party.iter_mut() {
            (stats.max_hp, stats.hp, stats.defense, stats.mp) = (9999, 9999, 0, 99);
        }
        let seen = std::cell::Cell::new(false);
        fight_until(&mut game, &DEFEND, |game| {
            game.battle.as_ref().unwrap().message().contains("Mirror")
        });
        fight_until(&mut game, &[], |game| {
            let battle = game.battle.as_ref().unwrap();
            seen.set(seen.get() || battle.ring(0).is_some());
            battle.commanding()
        });
        for _ in 0..40 {
            seen.set(seen.get() || game.battle.as_ref().unwrap().ring(0).is_some());
            game.update(Buttons::default());
        }
        assert!(seen.get(), "no ring");
        let battle = game.battle.as_mut().unwrap();
        let (hp, theirs) = (game.party[0].hp, battle.enemy_hp(0));
        game.party[0].learnt[fire] = 1;
        battle.try_cast(&mut game.party, 0, fire, battle::Fighter::Enemy(0));
        game.party[0].learnt[fire] = 0;
        for _ in 0..120 {
            game.update(Buttons::default());
        }
        let battle = game.battle.as_ref().unwrap();
        assert_eq!(battle.enemy_hp(0), theirs, "through the Mirror");
        assert!(game.party[0].hp < hp, "not back at the caster");
        // A zone technique: two hit at once.
        let both = std::cell::Cell::new(false);
        fight_until(&mut game, &DEFEND, |game| {
            let battle = game.battle.as_ref().unwrap();
            let zone = ["Pinwheel", "Petals"]
                .iter()
                .any(|t| battle.message().contains(t));
            both.set(zone && game.party.iter().all(|s| s.hp < 9999));
            both.get()
        });
    }

    /// Now and then a slime is a gold one, worth a lot, which runs away
    /// leaving nothing.
    #[test]
    fn a_gold_slime_now_and_then() {
        // Golden from the start, on the map, and in battle.
        let gold = assets::MONSTERS.iter().position(|m| m.name == "Gold Slime");
        let gold = gold.unwrap() as u16;
        let golden = (0..400u32)
            .filter(|seed| {
                let mut game = Game::with_map(Map::new(arena(0)), Point::new(46, 46));
                game.rng = seed.wrapping_mul(2_654_435_761) | 1;
                game.rare_monsters();
                let golden = game.npcs[0].monster == Some(gold);
                let looks = matches!(game.npcs[0].actor.sprite,
                    Sprite::Character(sheet) if core::ptr::eq(sheet, &assets::SPRITE_MONSTER_GOLDSLIME));
                assert_eq!(golden, looks, "golden, but not to look at");
                game.update(Buttons::default());
                let named = game.battle.as_ref().unwrap().enemy_name(0) == "Gold Slime";
                assert_eq!(golden, named, "golden on the map only");
                golden
            })
            .count();
        assert!((5..50).contains(&golden), "{golden} gold slimes in 400");
        // One that runs: nothing for it.
        let gold = &assets::MONSTERS[usize::from(gold)];
        let mut game = fight(0);
        let hero = &mut game.party[0];
        (hero.max_hp, hero.hp, hero.defense) = (999, 999, 999);
        let purse = game.gold;
        game.battle.as_mut().unwrap().set_def(0, gold);
        let ran = |game: &Game| {
            game.battle
                .as_ref()
                .is_some_and(|b| b.message().contains("ran away"))
        };
        fight_until(&mut game, &DEFEND, ran);
        // Nothing to tell: the battle's over without a word.
        for _ in 0..200 {
            if game.battle.is_none() {
                break;
            }
            game.update(Buttons::default());
        }
        assert!(game.battle.is_none(), "still fighting");
        assert_eq!(game.gold, purse);
    }

    /// A fallen monster leaves one thing at most, cards only with the
    /// Cards; a boss's sure drops, its key and a scroll, come on top.
    #[test]
    fn one_drop_a_monster() {
        let mut game = fight(0);
        let battle = game.battle.as_mut().unwrap();
        let (mut items, mut cards) = (0, 0);
        for _ in 0..1000 {
            let (i, c) = battle.leaves(0);
            assert!(i + c <= 1, "{i} items and {c} cards");
            (items, cards) = (items + i, cards + c);
        }
        assert_eq!(cards, 0, "cards without the Cards");
        assert!((500..900).contains(&items), "{items} drops");
        battle.cards = true;
        let cards: u32 = (0..1000).map(|_| battle.leaves(0).1).sum();
        assert!((20..100).contains(&cards), "{cards} cards");
        let cyclops = assets::MONSTERS.iter().find(|m| m.name == "Cyclops");
        battle.set_def(0, cyclops.unwrap());
        for _ in 0..200 {
            assert!((2..=3).contains(&battle.leaves(0).0));
        }
    }

    /// Steal takes what a monster has, rarest first, each its chance (by
    /// default what it may drop, never what it always does), off its list:
    /// once that's empty there's nothing to steal.
    #[test]
    fn stealing_from_a_monster() {
        for def in assets::MONSTERS {
            assert!(def.steals.iter().all(|&(_, n)| n < 100), "{}", def.name);
            assert!(def.steals.is_sorted_by_key(|&(_, n)| n), "{}", def.name);
        }
        let mut game = fight(0);
        let battle = game.battle.as_mut().unwrap();
        let list = battle.steal_list(0).to_vec();
        assert!(!list.is_empty(), "the slime has drops");
        let (you, it) = (battle::Fighter::Party(0), battle::Fighter::Enemy(0));
        let before: u32 = game.inventory.iter().map(|&n| u32::from(n)).sum();
        for _ in 0..2000 {
            if battle.steal_list(0).is_empty() {
                break;
            }
            battle.try_steal(you, it, &mut game.party, &mut game.inventory);
        }
        let after: u32 = game.inventory.iter().map(|&n| u32::from(n)).sum();
        assert_eq!(after - before, list.len() as u32, "one of each");
        let sound = battle.try_steal(you, it, &mut game.party, &mut game.inventory);
        assert_eq!(
            (sound, battle.message()),
            (audio::Sfx::Denied, "Nothing to steal.")
        );
    }

    /// Steal from the Skill command: what's stolen counts towards
    /// mastering it, more the rarer it is.
    #[test]
    fn steal_is_mastered_by_what_it_takes() {
        let mut game = fight(0);
        let (steal, scroll) = (skill_index("steal"), item_index("thief-scroll"));
        let hero = &mut game.party[0];
        hero.learnt[steal] = 1;
        (hero.mp, hero.max_mp) = (99, 99);
        hero.gear[crate::items::Slot::Weapon as usize] = Some(item_index("bo-staff") as u16);
        game.inventory[scroll] = 1;
        hero.socket(&mut game.inventory, 0, Some(scroll));
        let battle = game.battle.as_mut().unwrap();
        battle.set_enemy_hp(0, 999);
        let list = battle.steal_list(0).to_vec();
        // Skill, Steal, at the slime.
        let steal_it = [DEFEND[0], A, A, A];
        fight_until(&mut game, &steal_it, |game| {
            game.battle.as_ref().unwrap().steal_list(0).len() < list.len()
        });
        let left = game.battle.as_ref().unwrap().steal_list(0).to_vec();
        let (_, chance) = *list.iter().find(|item| !left.contains(item)).unwrap();
        let progress = game.party[0].mastering(0).map(|(_, p)| p.ap);
        assert_eq!(progress, Some(u32::from(battle::steal_practice(chance))));
        assert_eq!([5, 20, 95, 100].map(battle::steal_practice), [10, 8, 1, 1]);
    }

    /// A Mirror, from the Skill command, sends a monster's spells back at
    /// it, for a few of its turns.
    /// Scan at a foe shows it till A; mastered, the same: Scan★, beside
    /// it then, is for the map.
    #[test]
    fn scan_sees_into_foes() {
        let scan = skill_index("scan");
        for learnt in [1, 2] {
            let mut game = Game::with_map(Map::new(arena_of(&[0, 0, 2])), Point::new(46, 46));
            game.update(Buttons::default());
            gather(&mut game);
            let hero = &mut game.party[0];
            hero.learnt[scan] = learnt;
            hero.mp = 99;
            // Scan★, mastered, is in battle too.
            let listed = battle::skill_list(&game.party, 0);
            let star = listed.iter().any(|&(s, ..)| s == skill_index("scan-star"));
            assert_eq!(star, learnt == 2);
            let battle = game.battle.as_mut().unwrap();
            battle.try_cast(&mut game.party, 0, scan, battle::Fighter::Enemy(0));
            let mut shown = std::vec::Vec::new();
            for _ in 0..10 {
                game.update(Buttons::default());
                match game.battle.as_ref().unwrap().scanning() {
                    Some(e) => shown.push(e),
                    None => break,
                }
                game.update(A);
                game.update(Buttons::default());
            }
            assert_eq!(shown, [0], "learnt {learnt}");
        }
    }

    /// The Empty Scroll in the Ink Charm: a monster's spell, or its
    /// technique, hitting the wearer turns it into that one's scroll, in
    /// the bag, the slot empty; the blow lands all the same.
    #[test]
    fn the_empty_scroll_catches_what_hits() {
        let (charm, empty) = (item_index("ink-charm"), item_index("empty-scroll"));
        let dash = assets::SKILL_IDS
            .iter()
            .position(|&s| s == "passing-cut")
            .unwrap();
        let cases = [
            (
                crate::npc::Op::Spell(crate::items::Spell::Rock, 30),
                item_index("rock-scroll"),
            ),
            (
                crate::npc::Op::Tech(dash as u16),
                (0..assets::ITEM_COUNT)
                    .find(|&i| skills::taught(i) == Some(dash))
                    .unwrap(),
            ),
        ];
        for (op, scroll) in cases {
            let mut game = fight(0);
            (game.inventory[charm], game.inventory[empty]) = (1, 1);
            let hero = &mut game.party[0];
            hero.use_item(&mut game.inventory, charm);
            hero.purify(&mut game.inventory, Some(empty));
            (hero.hp, hero.max_hp, hero.defense) = (999, 999, 50);
            assert!(hero.catching());
            let ops: &'static [crate::npc::Op] = Box::leak(Box::new([op, crate::npc::Op::End]));
            let caster = Box::leak(Box::new(crate::battle::MonsterDef {
                ops,
                turn: Some(0),
                dead: None,
                ..assets::MONSTERS[0]
            }));
            let fighting = game.battle.as_mut().unwrap();
            fighting.set_def(0, caster);
            fighting.set_enemy_hp(0, 999);
            let had = game.inventory[scroll];
            fight_until(&mut game, &DEFEND, |game| game.party[0].hp < 999);
            assert_eq!(game.inventory[scroll], had + 1, "{op:?}");
            assert_eq!(game.party[0].charm, None);
            assert_eq!(game.inventory[empty], 0, "used up");
        }
    }

    #[test]
    fn a_mirror_sends_spells_back() {
        let mut game = fight(0);
        let hero = &mut game.party[0];
        hero.learnt[skill_index("mirror")] = 1;
        (hero.mp, hero.max_mp, hero.hp, hero.max_hp) = (99, 99, 999, 999);
        let caster = Box::leak(Box::new(crate::battle::MonsterDef {
            ops: &[
                crate::npc::Op::Spell(crate::items::Spell::Rock, 30),
                crate::npc::Op::End,
            ],
            turn: Some(0),
            dead: None,
            ..assets::MONSTERS[0]
        }));
        let fighting = game.battle.as_mut().unwrap();
        fighting.set_def(0, caster);
        fighting.set_enemy_hp(0, 999);
        let down = Buttons {
            down: true,
            ..PRESS_NONE
        };
        fn battle(game: &Game) -> &battle::Battle {
            game.battle.as_ref().unwrap()
        }
        fight_until(&mut game, &[down, A, A, A], |game| {
            battle(game).mirror(0) > 0
        });
        assert_eq!(battle(&game).mirror(0), 3);
        // Defending from now on.
        let defend = [down, down, A, A];
        fight_until(&mut game, &defend, |game| battle(game).enemy_hp(0) < 999);
        assert_eq!(game.party[0].hp, 999, "not reflected");
        assert_eq!(battle(&game).message(), "", "said");
        fight_until(&mut game, &defend, |game| battle(game).mirror(0) == 0);
        fight_until(&mut game, &defend, |game| game.party[0].hp < 999);
    }

    /// Healing cast at one of the party behind a Mirror heals the caster;
    /// their own goes through.
    /// A monster's Mirror turns the party's spell back: a shield rises on
    /// it first, then the spell plays on the caster, who loses HP then.
    #[test]
    fn a_monsters_mirror_shows_the_spell_coming_back() {
        let mut game = fight(0);
        let fire = skill_index("fire");
        let hero = &mut game.party[0];
        hero.learnt[fire] = 1;
        (hero.mp, hero.hp, hero.max_hp) = (99, 999, 999);
        let battle = game.battle.as_mut().unwrap();
        battle.set_enemy_hp(0, 999);
        battle.set_enemy_mirror(0, 3);
        battle.try_cast(&mut game.party, 0, fire, battle::Fighter::Enemy(0));
        let (mut reflected, mut hit) = (None, None);
        for t in 0..300 {
            let battle = game.battle.as_ref().unwrap();
            if reflected.is_none() && battle.reflecting() {
                reflected = Some(t);
            }
            if game.party[0].hp < 999 {
                hit = Some(t);
                break;
            }
            game.update(Buttons::default());
        }
        let (Some(reflected), Some(hit)) = (reflected, hit) else {
            panic!("{reflected:?} {hit:?}");
        };
        assert!(hit - reflected >= 6 * battle::FX_FRAME, "no shield first");
        assert_eq!(game.battle.as_ref().unwrap().enemy_hp(0), 999);
    }

    #[test]
    fn a_mirror_sends_healing_back() {
        let mut game = Game::with_map(Map::new(arena(0)), Point::new(16, 46));
        let _ = game.party.push(Stats::new(1));
        let right = Buttons {
            right: true,
            ..Buttons::default()
        };
        while game.battle.is_none() {
            game.update(right);
        }
        let (mirror, care) = (skill_index("mirror"), skill_index("heal"));
        for stats in &mut game.party {
            (stats.learnt[mirror], stats.learnt[care]) = (1, 1);
            (stats.hp, stats.mp) = (1, 99);
        }
        let battle = game.battle.as_mut().unwrap();
        let party = &mut game.party;
        let them = battle::Fighter::Party(1);
        battle.try_cast(party, 0, mirror, them);
        battle.try_cast(party, 0, care, them);
        assert_eq!((party[0].hp > 1, party[1].hp), (true, 1));
        battle.try_cast(party, 1, care, them);
        assert!(party[1].hp > 1);
    }

    /// The party's Sap draws MP out of a monster for the caster, no more
    /// than their max, the number white; Haste gives an ally the dish's
    /// boost, or the caster, behind a Mirror.
    #[test]
    fn sap_and_haste() {
        let mut game = Game::with_map(Map::new(arena(0)), Point::new(16, 46));
        let _ = game.party.push(Stats::new(1));
        let right = Buttons {
            right: true,
            ..Buttons::default()
        };
        while game.battle.is_none() {
            game.update(right);
        }
        let (sap, haste, mirror) = (
            skill_index("sap"),
            skill_index("haste"),
            skill_index("mirror"),
        );
        for stats in &mut game.party {
            (stats.learnt[sap], stats.learnt[haste], stats.learnt[mirror]) = (1, 1, 1);
            (stats.hp, stats.max_hp, stats.defense) = (999, 999, 999);
            (stats.mp, stats.max_mp) = (50, 52);
        }
        let battle = game.battle.as_mut().unwrap();
        battle.set_enemy_hp(0, 999);
        let power = game.party[0].power(sap, None);
        assert!(power > 2, "{power}");
        battle.try_cast(&mut game.party, 0, sap, battle::Fighter::Enemy(0));
        assert_eq!(game.party[0].mp, 50, "free");
        for _ in 0..60 {
            if game.party[0].mp > 50 {
                break;
            }
            game.update(PRESS_NONE);
        }
        assert_eq!(game.party[0].mp, 52, "drawn, to the max");
        let battle = game.battle.as_mut().unwrap();
        assert!(battle.numbers()[2].contains(&power));
        assert_eq!(battle.enemy_hp(0), 999, "no damage");
        let party = &mut game.party;
        let them = battle::Fighter::Party(1);
        battle.try_cast(party, 0, haste, them);
        assert_eq!(battle.boost(1), Some(items::Boost::Haste));
        battle.try_cast(party, 1, mirror, battle::Fighter::Party(1));
        battle.try_cast(party, 0, haste, them);
        assert_eq!(battle.boost(0), Some(items::Boost::Haste), "bounced");
    }

    /// Scan★ with nothing ahead reveals what's hidden around: a secret
    /// thing there while the leader stays near, gone once they step away;
    /// a secret warp only while revealed. Its Y hint is lit only with
    /// something secret around.
    #[test]
    fn scan_star_reveals() {
        let base = arena(0);
        let hidden: &'static [NpcDef] = Box::leak(Box::new([NpcDef {
            name: "hidden",
            sprite: Sprite::Tile(1),
            monster: None,
            feet: Point::new(72, 78),
            secret: true,
            ..base.npcs[0]
        }]));
        let data: &'static MapData = Box::leak(Box::new(MapData {
            npcs: hidden,
            ..*base
        }));
        let mut game = Game::with_map(Map::new(data), Point::new(40, 46));
        game.update(Buttons::default());
        assert!(!game.npcs[0].present(), "shown unrevealed");
        let y = Buttons {
            y: true,
            ..Buttons::default()
        };
        let scan = skill_index("scan");
        (game.party[0].learnt[scan], game.party[0].mp) = (1, 99);
        game.update(y);
        game.update(Buttons::default());
        assert!(game.menu.is_none(), "unmastered, nothing to reveal");
        game.party[0].learnt[scan] = 2;
        // Its Y hint only with something secret within reach.
        assert!(game.y_lit(), "the hint's out by a secret");
        game.npcs[0].hidden = true;
        assert!(!game.y_lit(), "the hint's lit with no secret");
        game.npcs[0].hidden = false;
        game.update(y);
        game.update(Buttons::default());
        assert!(game.menu.is_some(), "no picker");
        game.update(A);
        game.update(Buttons::default());
        for _ in 0..200 {
            if game.reveal.is_some() {
                break;
            }
            game.update(Buttons::default());
        }
        assert!(game.reveal.is_some(), "nothing revealed");
        game.update(Buttons::default());
        assert!(game.npcs[0].present(), "not revealed");
        // Its look comes in: the wave, then the grey.
        assert!((1..SCAN_RAMP).contains(&game.scan.1), "not coming in");
        for _ in 0..2 * SCAN_RAMP {
            game.update(Buttons::default());
        }
        assert_eq!(game.scan.1, 2 * SCAN_RAMP, "not all in");
        // Scan★ again, from Y, lets it go, for nothing.
        let mp = game.party[0].mp;
        game.update(y);
        game.update(Buttons::default());
        assert!(game.menu.is_some(), "no picker");
        game.update(A);
        for _ in 0..200 {
            if game.reveal.is_none() {
                break;
            }
            game.update(Buttons::default());
        }
        game.update(Buttons::default());
        assert!(
            game.reveal.is_none() && !game.npcs[0].present(),
            "still revealed"
        );
        assert_eq!(game.party[0].mp, mp, "paid for");
        assert!(
            (SCAN_RAMP..2 * SCAN_RAMP).contains(&game.scan.1),
            "not going out"
        );
        game.reveal = Some(game.player.feet());
        // Out of it, hidden again.
        let right = Buttons {
            right: true,
            ..Buttons::default()
        };
        game.reveal = Some(game.player.feet() - Point::new(REVEAL, 0));
        for _ in 0..4 {
            game.update(right);
        }
        assert!(game.reveal.is_none() && !game.npcs[0].present());
    }

    /// `(think …)`: said, in a thought bubble.
    #[test]
    fn thoughts_in_a_bubble() {
        let base = arena(0);
        let ops: &'static [crate::npc::Op] = Box::leak(Box::new([
            crate::npc::Op::Think("Hm."),
            crate::npc::Op::End,
        ]));
        let thinker: &'static [NpcDef] = Box::leak(Box::new([NpcDef {
            name: "thinker",
            monster: None,
            ops,
            talk: Some(0),
            ..base.npcs[0]
        }]));
        let data: &'static MapData = Box::leak(Box::new(MapData {
            npcs: thinker,
            ..*base
        }));
        let mut game = Game::with_map(Map::new(data), Point::new(40, 24));
        game.npcs[0].talk();
        game.update(Buttons::default());
        let dialogue = game.dialogue.as_ref().expect("nothing said");
        assert!(dialogue.thinking() && dialogue.text == "Hm.");
    }

    /// Leaning on a block a moment pushes it a tile, not into a wall; on a
    /// plate, the plate's flag is set, and cleared once it's off.
    #[test]
    fn blocks_pushed_on_to_plates() {
        let base = arena(0);
        let flag = assets::HERE[0];
        let block: &'static [NpcDef] = Box::leak(Box::new([NpcDef {
            name: "block",
            sprite: Sprite::Tile(1),
            monster: None,
            feet: Point::new(40, 46),
            push: true,
            ..base.npcs[0]
        }]));
        let plate = Rectangle::new(Point::new(48, 32), Size::new(16, 16));
        let plates: &'static [(Rectangle, u16)] = Box::leak(Box::new([(plate, flag)]));
        let data: &'static MapData = Box::leak(Box::new(MapData {
            npcs: block,
            plates,
            ..*base
        }));
        let mut game = Game::with_map(Map::new(data), Point::new(20, 46));
        let at = |game: &Game| game.npcs[0].actor.feet();
        let start = at(&game);
        let press = |game: &mut Game, input: Buttons, ticks: u32| {
            for _ in 0..ticks {
                game.update(input);
            }
        };
        let right = Buttons {
            right: true,
            ..Buttons::default()
        };
        // A tap isn't a push.
        press(&mut game, right, 8);
        assert_eq!(at(&game), start, "moved on a tap");
        press(&mut game, right, 40);
        assert_eq!(at(&game), start + Point::new(16, 0));
        assert!(game.flags[usize::from(flag)], "plate not pressed");
        // On, to the wall at the far side, and no further.
        press(&mut game, right, 400);
        let end = at(&game);
        assert!(!game.flags[usize::from(flag)], "plate still pressed");
        assert!(
            !game.map.is_blocked(&game.npcs[0].actor.hitbox(), 0),
            "into the wall"
        );
        press(&mut game, right, 100);
        assert_eq!(at(&game), end);
    }

    /// Leaning over a gap a moment jumps it, up in the air on the way,
    /// to the spot past it; a tap doesn't, nor does a wall that's no gap.
    #[test]
    fn gaps_jumped() {
        #[rustfmt::skip]
        static CHASM: [u8; 64] = [
            0, 0, 0, 1, 1, 0, 0, 0,
            0, 0, 0, 1, 1, 0, 0, 0,
            0, 0, 0, 1, 1, 0, 0, 0,
            0, 0, 0, 1, 1, 0, 0, 0,
            0, 0, 0, 1, 1, 0, 0, 0,
            0, 0, 0, 1, 1, 0, 0, 0,
            0, 0, 0, 1, 1, 0, 0, 0,
            0, 0, 0, 1, 1, 0, 0, 0,
        ];
        static LEVELS: [Level; 1] = [Level {
            layers: &[],
            collision: &CHASM,
            ground: 0,
        }];
        let gap = Rectangle::new(Point::new(48, 0), Size::new(32, 64));
        let gaps: &'static [Rectangle] = Box::leak(Box::new([gap]));
        let base = arena(0);
        let walled = Box::leak(Box::new(MapData {
            levels: &LEVELS,
            npcs: &[],
            ..*base
        }));
        let gapped = Box::leak(Box::new(MapData { gaps, ..*walled }));
        let right = Buttons {
            right: true,
            ..Buttons::default()
        };
        let feet = Point::new(20, 46);
        // Up to the edge, and a tap: still there.
        let mut game = Game::with_map(Map::new(gapped), feet);
        let mut edge = feet;
        while {
            game.update(right);
            game.player.feet() != core::mem::replace(&mut edge, game.player.feet())
        } {}
        assert!(edge.x < 48, "{edge:?}");
        game.update(Buttons::default());
        for _ in 0..8 {
            game.update(right);
        }
        assert_eq!(game.player.feet(), edge, "jumped on a tap");
        // Held: over, up in the air halfway.
        let mut highest = 0;
        for _ in 0..60 {
            game.update(right);
            highest = highest.max(game.airborne(&game.player).unwrap_or(0));
        }
        let landed = game.player.feet();
        assert!(landed.x > 80, "not over: {landed:?}");
        assert!(!game.map.is_blocked(&game.player.hitbox(), 0));
        assert!(highest >= JUMP_HEIGHT - 1, "{highest}");
        assert_eq!(game.airborne(&game.player), None);
        // The others jump after, landing where the leader did.
        let mut game = Game::with_map(Map::new(gapped), edge);
        let _ = game.party.push(Stats::new(1));
        game.update(Buttons::default());
        while game.jump.is_none() {
            game.update(right);
        }
        for _ in 0..60 {
            game.update(Buttons::default());
        }
        let rin = &game.followers[0];
        assert_eq!(game.airborne(rin), None, "Rin still in the air");
        assert_eq!(rin.pos, game.player.pos, "not where the leader landed");
        // No gap marked: a wall.
        let mut game = Game::with_map(Map::new(walled), feet);
        for _ in 0..100 {
            game.update(right);
        }
        assert_eq!(game.player.feet(), edge);
    }

    /// In a battle, shadows go where the fighters are drawn: the hero
    /// steps into place over theirs, not towards it.
    #[test]
    fn shadows_follow_the_fighters() {
        let mut game = Game::with_map(Map::new(arena(0)), Point::new(16, 46));
        let _ = game.party.push(Stats::new(1));
        let right = Buttons {
            right: true,
            ..Buttons::default()
        };
        while game.battle.is_none() {
            game.update(right);
        }
        let mut stepped = false;
        for _ in 0..60 {
            let battle = game.battle.as_ref().unwrap();
            let actors = (game.followers.iter().enumerate())
                .map(|(m, actor)| (Fighter::Party(m + 1), actor));
            for (fighter, actor) in actors {
                let look = battle.look(fighter, &game.party);
                let (shadow, _) = game.shadow(actor, Some(fighter)).unwrap();
                let (standing, _) = game.shadow(actor, None).unwrap();
                assert_eq!(shadow, standing + look.offset);
                stepped |= look.offset != Point::zero();
            }
            game.update(Buttons::default());
        }
        assert!(stepped, "never stepped in");
    }

    /// The action buttons' hint: A lit facing someone to talk to, faded
    /// in; facing away, faded out.
    #[test]
    fn hints_light_up() {
        let first = arena(0);
        let talker = NpcDef {
            monster: None,
            talk: Some(0),
            ops: &[npc::Op::End],
            ..first.npcs[0]
        };
        let npcs: &'static [NpcDef] = Box::leak(Box::new([talker]));
        let map = Box::leak(Box::new(MapData { npcs, ..*first }));
        let mut game = Game::with_map(Map::new(map), Point::new(40, 46));
        game.player.dir = Dir::Right;
        for _ in 0..HINT_FADE {
            game.update(Buttons::default());
        }
        let hints = game.hints;
        assert!(hints.a && !hints.y && hints.fade == HINT_FADE);
        game.player.dir = Dir::Left;
        for _ in 0..HINT_FADE {
            game.update(Buttons::default());
        }
        assert_eq!((game.hints.a, game.hints.fade), (false, 0));
    }

    /// Y lights up only at what casting would do something at: an
    /// `(on cast …)` asking for a spell only while a flag's set, as the
    /// village's empty plot once something's planted in it.
    #[test]
    fn y_only_where_casting_does_something() {
        let first = arena(0);
        static OPS: [npc::Op; 3] = [
            npc::Op::JumpIf {
                flag: 0,
                value: false,
                target: 2,
            },
            npc::Op::AskCast {
                spells: &[],
                scrolls: &[],
                otherwise: Some(2),
            },
            npc::Op::End,
        ];
        let plot = NpcDef {
            monster: None,
            events: &[(npc::CAST_EVENT, 0)],
            ops: &OPS,
            ..first.npcs[0]
        };
        let npcs: &'static [NpcDef] = Box::leak(Box::new([plot]));
        let map = Box::leak(Box::new(MapData { npcs, ..*first }));
        let mut game = Game::with_map(Map::new(map), Point::new(40, 46));
        game.player.dir = Dir::Right;
        game.inventory[usize::from(assets::ICE_SCROLLS[0])] = 1;
        assert!(game.y_does().is_none(), "nothing growing");
        game.flags[0] = true;
        assert!(matches!(game.y_does(), Some(YDoes::Npc(0))));
        // The village's empty plot, then a seed planted in it.
        let mut game = Game::with_map(Map::new(&assets::VILLAGE), Point::new(200, 94));
        game.player.dir = Dir::Up;
        game.inventory[usize::from(assets::ICE_SCROLLS[0])] = 1;
        assert!(game.y_does().is_none(), "nothing planted");
        let planted = (assets::FLAG_NAMES.iter())
            .position(|n| {
                n.strip_prefix("plot:village:49:")
                    .is_some_and(|s| s.contains("seed"))
            })
            .expect("no seed for the plot");
        game.flags[planted] = true;
        assert!(matches!(game.y_does(), Some(YDoes::Npc(_))));
    }

    /// A Leak Scroll worn: one turn in three or so, 1 MP drips away, the
    /// number white with "MP"; never below none.
    #[test]
    fn leak_drips_mp() {
        let mut game = Game::with_map(Map::new(arena(0)), Point::new(16, 46));
        let band = item_index("brawl-band");
        game.inventory[band] = 1;
        game.party[0].use_item(&mut game.inventory, band);
        let hero = &mut game.party[0];
        (hero.max_hp, hero.hp, hero.defense) = (999, 999, 999);
        (hero.mp, hero.max_mp) = (30, 30);
        let right = Buttons {
            right: true,
            ..Buttons::default()
        };
        while game.battle.is_none() {
            game.update(right);
        }
        game.battle.as_mut().unwrap().set_enemy_hp(0, 999);
        let commanding = |game: &Game| game.battle.as_ref().unwrap().commanding();
        let turns = |game: &mut Game, n| {
            for _ in 0..n {
                fight_until(game, &[], commanding);
                fight_until(game, &DEFEND, |game| !commanding(game));
            }
        };
        turns(&mut game, 30);
        let lost = 30 - game.party[0].mp;
        assert!((4..=18).contains(&lost), "{lost} in 30 turns");
        game.party[0].mp = 0;
        turns(&mut game, 10);
        assert_eq!(game.party[0].mp, 0);
    }

    /// The Sprout Band's Regen Scroll and the Dew Ring's Dew Scroll: a
    /// tenth of the most HP or MP back at each turn in battle; never more
    /// than the most, nor on the map.
    #[test]
    fn passive_scrolls_give_back_in_battle() {
        for (gear, mp) in [("sprout-band", false), ("dew-ring", true)] {
            let mut game = Game::with_map(Map::new(arena(0)), Point::new(16, 46));
            let worn = item_index(gear);
            game.inventory[worn] = 1;
            game.party[0].use_item(&mut game.inventory, worn);
            let hero = &mut game.party[0];
            (hero.max_hp, hero.hp, hero.defense) = (500, 300, 999);
            (hero.max_mp, hero.mp) = (50, 10);
            let left = |game: &Game| match mp {
                false => game.party[0].hp,
                true => game.party[0].mp,
            };
            game.update(Buttons::default());
            assert_eq!(left(&game), if mp { 10 } else { 300 }, "{gear} on the map");
            let right = Buttons {
                right: true,
                ..Buttons::default()
            };
            while game.battle.is_none() {
                game.update(right);
            }
            game.battle.as_mut().unwrap().set_enemy_hp(0, 999);
            let commanding = |game: &Game| game.battle.as_ref().unwrap().commanding();
            fight_until(&mut game, &[], commanding);
            let before = left(&game);
            fight_until(&mut game, &DEFEND, |game| !commanding(game));
            fight_until(&mut game, &[], commanding);
            assert_eq!(left(&game) - before, if mp { 5 } else { 50 }, "{gear}");
            for _ in 0..10 {
                fight_until(&mut game, &DEFEND, |game| !commanding(game));
                fight_until(&mut game, &[], commanding);
            }
            assert_eq!(left(&game), if mp { 50 } else { 500 }, "{gear}");
        }
    }

    /// A golem: on its first turn it gathers its strength, its own flag
    /// set, doing nothing; next, a rock spell; ice in between breaks it.
    /// Struck, it says so; anything else falls to `(on attacked …)`.
    fn golem() -> &'static crate::battle::MonsterDef {
        use crate::{
            items::Spell,
            npc::{Cmp, Num, Op},
        };
        static OPS: [Op; 17] = [
            // (on turn
            Op::JumpIfSelf {
                flag: 0,
                value: false,
                target: 3,
            },
            Op::ClearSelf(0),
            Op::Spell(Spell::Rock, 50),
            Op::JumpIfCompare {
                left: Num::Turn,
                cmp: Cmp::Eq,
                right: Num::Int(1),
                value: false,
                target: 7,
            },
            Op::SetSelf(0),
            Op::Say("Gathering..."),
            Op::Pass,
            Op::Attack,
            Op::End,
            // (on cast ice
            Op::JumpIfSelf {
                flag: 0,
                value: false,
                target: 12,
            },
            Op::ClearSelf(0),
            Op::Say("Broken!"),
            Op::End,
            // (on hit
            Op::Say("Ouch!"),
            Op::End,
            // (on attacked
            Op::Say("Attacked"),
            Op::End,
        ];
        Box::leak(Box::new(crate::battle::MonsterDef {
            ops: &OPS,
            turn: Some(0),
            casts: [None, Some(9), None, None],
            hit: Some(13),
            attacked: Some(15),
            dead: None,
            attack: 1,
            ..assets::MONSTERS[0]
        }))
    }

    /// A monster's own flag and turns: it charges, then the blow lands.
    #[test]
    fn a_monster_charges() {
        let mut game = fight(0);
        let hero = &mut game.party[0];
        (hero.hp, hero.max_hp, hero.defense) = (999, 999, 999);
        let fighting = game.battle.as_mut().unwrap();
        fighting.set_def(0, golem());
        fighting.set_enemy_hp(0, 999);
        fn battle(game: &Game) -> &battle::Battle {
            game.battle.as_ref().unwrap()
        }
        fight_until(&mut game, &DEFEND, |game| {
            battle(game).message() == "Gathering..."
        });
        assert_eq!(game.party[0].hp, 999, "it did something");
        fight_until(&mut game, &DEFEND, |game| game.party[0].hp < 999);
        assert_eq!(game.party[0].hp, 949);
    }

    /// Ice breaks the charge; a strike landing has its own answer, a spell
    /// of an element without one the usual.
    #[test]
    fn a_monster_answers_what_hit_it() {
        let mut game = fight(0);
        let hero = &mut game.party[0];
        (hero.hp, hero.max_hp, hero.defense, hero.mp) = (999, 999, 999, 99);
        let (ice, fire) = (skill_index("ice"), skill_index("fire"));
        (hero.learnt[ice], hero.learnt[fire]) = (1, 1);
        let fighting = game.battle.as_mut().unwrap();
        fighting.set_def(0, golem());
        fighting.set_enemy_hp(0, 999);
        fn battle(game: &Game) -> &battle::Battle {
            game.battle.as_ref().unwrap()
        }
        let said = |game: &mut Game, inputs: &[Buttons], what: &str| {
            fight_until(game, inputs, |game| battle(game).message() == what);
        };
        let down = Buttons {
            down: true,
            ..PRESS_NONE
        };
        // Fire costs less, so it's first: Skill, Fire; Skill, down, Ice.
        let (fire_it, ice_it) = ([down, A, A, A], [down, A, down, A, A]);
        let defend = [down, down, A, A];
        said(&mut game, &defend, "Gathering...");
        said(&mut game, &ice_it, "Broken!");
        fight_until(&mut game, &defend, |game| battle(game).enemy_turns(0) >= 3);
        assert!(game.party[0].hp > 949, "the blow landed");
        said(&mut game, &[A, A], "Ouch!");
        said(&mut game, &fire_it, "Attacked");
    }

    /// A monster's actions aimed: at the last to attack it, and healing
    /// whoever gave it something.
    #[test]
    fn a_monster_aims() {
        use crate::npc::{Aim, Op};
        let mut game = Game::with_map(Map::new(arena(0)), Point::new(16, 46));
        let _ = game.party.push(Stats::new(1));
        for stats in &mut game.party {
            (stats.hp, stats.max_hp, stats.defense) = (100, 999, 0);
        }
        let right = Buttons {
            right: true,
            ..Buttons::default()
        };
        while game.battle.is_none() {
            game.update(right);
        }
        static OPS: [Op; 6] = [
            Op::Aim(Aim::Last),
            Op::Attack,
            Op::End,
            Op::Aim(Aim::Giver),
            Op::HealAlly(20),
            Op::End,
        ];
        let cookie = item_index("cookie");
        let racoon = Box::leak(Box::new(crate::battle::MonsterDef {
            ops: &OPS,
            turn: Some(0),
            items: Box::leak(Box::new([(cookie as u16, 3)])),
            dead: None,
            ..assets::MONSTERS[0]
        }));
        let fighting = game.battle.as_mut().unwrap();
        fighting.set_def(0, racoon);
        fighting.set_enemy_hp(0, 999);
        // The second of the party attacks, the first defends.
        for _ in 0..3000 {
            let battle = game.battle.as_ref().unwrap();
            if battle.enemy_turns(0) >= 4 {
                break;
            }
            if battle.commanding() {
                let first = battle.turn_and_wait(0).0 == battle::Fighter::Party(0);
                for &input in if first { &DEFEND[..] } else { &[A, A][..] } {
                    game.update(input);
                    game.update(Buttons::default());
                }
            }
            game.update(Buttons::default());
        }
        assert_eq!(
            game.party[0].hp, 100,
            "the first, who never attacked, was hit"
        );
        assert!(game.party[1].hp < 100);
        // Given a cookie by the first, it heals them.
        let Game {
            battle,
            party,
            inventory,
            npcs,
            ..
        } = &mut game;
        inventory[cookie] = 1;
        battle
            .as_mut()
            .unwrap()
            .try_give((0, cookie, 0), party, inventory, npcs);
        for _ in 0..10 {
            game.update(Buttons::default());
        }
        assert_eq!(game.party[0].hp, 120);
    }

    /// A monster whose turn is only `ops`.
    fn doing(ops: Vec<crate::npc::Op>) -> &'static crate::battle::MonsterDef {
        Box::leak(Box::new(crate::battle::MonsterDef {
            ops: ops.leak(),
            turn: Some(0),
            dead: None,
            ..assets::MONSTERS[0]
        }))
    }

    fn monster_index(name: &str) -> u16 {
        assets::MONSTERS
            .iter()
            .position(|m| m.name == name)
            .unwrap() as u16
    }

    /// Right next to a monster that's awake and standing still, not yet
    /// fought: no sneaking up on it.
    fn awake(monster: u16) -> Game {
        let base = arena(monster);
        let npcs = Box::leak(Box::new([NpcDef {
            ops: &[crate::npc::Op::Wait(60), crate::npc::Op::Jump(0)],
            start: Some(0),
            ..base.npcs[0]
        }]));
        let map = Box::leak(Box::new(MapData { npcs, ..*base }));
        Game::with_map(Map::new(map), Point::new(46, 46))
    }

    /// The Cyclops and its two Flams, placed as in its hall: the Cyclops
    /// seeing two tiles ahead, down the room, the player some way below.
    fn cyclops_hall() -> Game {
        let base = arena(monster_index("Cyclops"));
        // All gone once it's beaten, as there.
        let beaten = assets::FLAG_NAMES
            .iter()
            .position(|&f| f == "cyclops-beaten");
        let foe = |name: &str, (x, y): (i32, i32), reach: u8| NpcDef {
            monster: Some(monster_index(name)),
            feet: Point::new(x, y),
            reach,
            dir: Dir::Down,
            defeated: beaten.map(|f| f as u16),
            ..base.npcs[0]
        };
        // The Flams staying put beside it, where they'd come to in the
        // fight there.
        let still = |npc: NpcDef| NpcDef {
            ops: &[crate::npc::Op::Wait(60), crate::npc::Op::Jump(0)],
            start: Some(0),
            ..npc
        };
        let npcs = vec![
            foe("Cyclops", (184, 126), 2),
            still(foe("Flam", (184, 146), 0)),
            still(foe("Flam", (204, 146), 0)),
        ];
        // Room enough around them for the fight, the hall's size.
        let (width, height) = (23, 21);
        let open = vec![0; width * height].leak();
        let map = Box::leak(Box::new(MapData {
            npcs: npcs.leak(),
            width: width as u32,
            height: height as u32,
            levels: Box::leak(Box::new([Level {
                layers: &[],
                collision: open,
                ground: 0,
            }])),
            ..*base
        }));
        Game::with_map(Map::new(map), Point::new(184, 186))
    }

    /// A monster that changes into another kind keeps its share of HP.
    #[test]
    fn a_monster_becomes_another() {
        use crate::npc::Op;
        let mut game = fight(0);
        let bat = monster_index("Bat");
        let changer = doing(vec![
            Op::Become {
                monster: bat,
                full: false,
            },
            Op::End,
        ]);
        let fighting = game.battle.as_mut().unwrap();
        fighting.set_def(0, changer);
        fighting.set_enemy_hp(0, 15);
        fight_until(&mut game, &DEFEND, |game| {
            game.battle.as_ref().unwrap().enemy_name(0) == "Bat"
        });
        // Half a slime's 30, half a bat's 22.
        assert_eq!(game.battle.as_ref().unwrap().enemy_hp(0), 11);
    }

    /// A monster summons others beside it, NPCs while the battle lasts, as
    /// many as there's room for.
    #[test]
    fn a_monster_summons() {
        use crate::npc::Op;
        let mut game = fight(0);
        let before = game.npcs.len();
        let summoner = doing(vec![Op::Summon(monster_index("Bat")), Op::End]);
        game.battle.as_mut().unwrap().set_def(0, summoner);
        let count = |game: &Game| game.battle.as_ref().unwrap().enemy_count();
        let start = count(&game);
        fight_until(&mut game, &DEFEND, |game| count(game) == start + 1);
        assert_eq!(game.npcs.len(), before + 1);
        assert_eq!(game.battle.as_ref().unwrap().enemy_name(start), "Bat");
        fight_until(&mut game, &DEFEND, |game| count(game) == MAX_ENEMIES);
        for _ in 0..600 {
            game.update(Buttons::default());
        }
        assert_eq!(count(&game), MAX_ENEMIES);
        // Won, they're gone from the map.
        for e in 0..MAX_ENEMIES {
            game.battle.as_mut().unwrap().set_enemy_hp(e, 1);
        }
        for _ in 0..5000 {
            if game.battle.is_none() {
                break;
            }
            game.update(A);
            game.update(Buttons::default());
        }
        assert!(game.battle.is_none());
        assert_eq!(game.npcs.len(), before);
    }

    /// A monster splits: another of its kind beside it, each with half its
    /// HP.
    #[test]
    fn a_monster_splits() {
        use crate::npc::Op;
        let mut game = fight(0);
        let splitter = doing(vec![Op::Split { full: false }, Op::End]);
        let fighting = game.battle.as_mut().unwrap();
        fighting.set_def(0, splitter);
        fighting.set_enemy_hp(0, 15);
        let start = fighting.enemy_count();
        fight_until(&mut game, &DEFEND, |game| {
            game.battle.as_ref().unwrap().enemy_count() == start + 1
        });
        let battle = game.battle.as_ref().unwrap();
        assert_eq!((battle.enemy_hp(0), battle.enemy_hp(start)), (8, 7));
        assert_eq!(battle.enemy_name(start), battle.enemy_name(0));
    }

    /// A monster eats, as the party would: shown while it heals.
    #[test]
    fn a_monster_uses_food() {
        use crate::npc::Op;
        let mut game = fight(0);
        let cookie = item_index("cookie");
        let eater = doing(vec![Op::UseOwn(cookie as u16), Op::End]);
        let fighting = game.battle.as_mut().unwrap();
        fighting.set_def(0, eater);
        fighting.set_enemy_hp(0, 5);
        fight_until(&mut game, &DEFEND, |game| {
            game.battle.as_ref().unwrap().using() == Some(cookie)
        });
        assert_eq!(game.battle.as_ref().unwrap().enemy_hp(0), 25);
        // Once whole, it does what comes next: it attacks, as with nothing.
        let hp = game.party[0].hp;
        fight_until(&mut game, &DEFEND, |game| game.party[0].hp < hp);
    }

    /// A Bane Scroll worn: an eighth of a blow, rounded up, comes back,
    /// never the last HP.
    #[test]
    fn recoil_bites_back() {
        let mut game = fight(0);
        let blade = item_index("thorn-blade");
        game.inventory[blade] = 1;
        game.party[0].use_item(&mut game.inventory, blade);
        game.party[0].hp = 999;
        // A bat: it doesn't split, nor answer.
        let bat = &assets::MONSTERS[usize::from(monster_index("Bat"))];
        game.battle.as_mut().unwrap().set_def(0, bat);
        game.battle.as_mut().unwrap().set_enemy_hp(0, 999);
        fight_until(&mut game, &[A, A], |game| {
            game.battle.as_ref().unwrap().enemy_hp(0) < 999
        });
        let dealt = 999 - game.battle.as_ref().unwrap().enemy_hp(0);
        assert_eq!(game.party[0].hp, 999 - dealt.div_ceil(8));
    }

    /// A Blood Scroll worn: a technique takes twice its MP in HP, shown,
    /// and no MP.
    #[test]
    fn blood_for_techniques() {
        let mut game = fight(0);
        let fang = item_index("night-fang");
        game.inventory[fang] = 1;
        let hero = &mut game.party[0];
        hero.use_item(&mut game.inventory, fang);
        let cut = skill_index("quick-draw");
        hero.learnt[cut] = 1;
        (hero.hp, hero.max_hp, hero.mp) = (500, 500, 20);
        let Game { battle, party, .. } = &mut game;
        battle
            .as_mut()
            .unwrap()
            .try_cast(party, 0, cut, battle::Fighter::Enemy(0));
        let mp = assets::SKILLS[cut].mp;
        assert_eq!((game.party[0].hp, game.party[0].mp), (500 - 2 * mp, 20));
    }

    /// `(lift-curse)` takes off what's cursed, into the bag; `(cursed)`
    /// says whether anything is.
    #[test]
    fn lifting_a_curse() {
        use npc::Op;
        static OPS: [Op; 3] = [
            Op::JumpIfCursed {
                value: false,
                target: 2,
            },
            Op::LiftCurse,
            Op::End,
        ];
        let mut game = crate::npc_tests::starting(&OPS);
        let fang = item_index("night-fang");
        game.inventory[fang] = 1;
        game.party[0].use_item(&mut game.inventory, fang);
        game.npcs[0].restart();
        game.update(Buttons::default());
        assert_eq!(
            (game.party[0].worn(Slot::Weapon), game.inventory[fang]),
            (None, 1)
        );
    }

    /// Presses `inputs` in turn, a tick apart.
    fn press_all(game: &mut Game, inputs: &[Buttons]) {
        for &input in inputs {
            game.update(input);
            game.update(Buttons::default());
        }
    }

    const DOWN: Buttons = Buttons {
        down: true,
        ..PRESS_NONE
    };
    const B: Buttons = Buttons {
        b: true,
        ..PRESS_NONE
    };

    /// A battle with the slime where the hero knows Card, `learnt` so far,
    /// and has the Cards, waiting for the hero's command.
    fn card_fight(learnt: u8) -> Game {
        let mut game = fight(0);
        let hero = &mut game.party[0];
        (hero.learnt[skill_index("card")], hero.mp) = (learnt, 20);
        let battle = game.battle.as_mut().unwrap();
        battle.cards = true;
        fight_until(&mut game, &[], |game| {
            game.battle.as_ref().unwrap().commanding()
        });
        game
    }

    /// The next thing the battle says.
    fn battle_says(game: &mut Game) -> String {
        for _ in 0..200 {
            let message = game.battle.as_ref().unwrap().message();
            if !message.is_empty() {
                return message.to_string();
            }
            game.update(Buttons::default());
        }
        panic!("nothing said");
    }

    fn slime_card() -> usize {
        assets::CARD_IDS
            .iter()
            .position(|&c| c == "slime-card")
            .unwrap()
    }

    /// Card turns a monster into its card: "Got Slime card!" there and
    /// then, beaten and off the map but leaving no gold.
    #[test]
    fn card_takes_a_monster() {
        let mut game = card_fight(1);
        let gold = game.gold;
        game.cards.set(slime_card(), 0);
        game.battle.as_mut().unwrap().set_capture_chance(100);
        press_all(&mut game, &[DOWN, A, A, A]);
        assert_eq!(game.party[0].mp, 20 - 4);
        assert_eq!(battle_says(&mut game), "Got Slime card!");
        for _ in 0..3000 {
            if game.battle.is_none() {
                break;
            }
            press_all(&mut game, &[A]);
        }
        assert!(game.battle.is_none());
        assert_eq!(game.cards.count(slime_card()), 1);
        assert_eq!(game.gold, gold);
        assert!(game.npcs.iter().any(|npc| npc.beaten));
    }

    /// A miss: "It slips free!", and the turn's gone. Without the Cards,
    /// Card can't be chosen; at a boss, "No card for it.", still aiming.
    #[test]
    fn card_misses_or_cant() {
        let mut game = card_fight(1);
        game.battle.as_mut().unwrap().set_capture_chance(0);
        press_all(&mut game, &[DOWN, A, A, A]);
        assert_eq!(battle_says(&mut game), "It slips free!");
        let battle = game.battle.as_ref().unwrap();
        assert!(!battle.commanding() && battle.enemy_hp(0) > 0);

        let mut game = card_fight(1);
        game.battle.as_mut().unwrap().cards = false;
        press_all(&mut game, &[DOWN, A, A]);
        assert!(game.battle.as_ref().unwrap().choosing_skill());
        assert_eq!(game.party[0].mp, 20);

        let mut game = card_fight(1);
        let cyclops = assets::MONSTERS.iter().find(|m| m.boss).unwrap();
        game.battle.as_mut().unwrap().set_def(0, cyclops);
        press_all(&mut game, &[DOWN, A, A, A]);
        let battle = game.battle.as_ref().unwrap();
        assert_eq!(battle.message(), "No card for it.");
        assert_eq!(battle.aimed_now(&game.party), 1);
        assert_eq!(game.party[0].mp, 20);
    }

    /// Card★ in battle: a card for its two items, for 1 MP, and the turn's
    /// gone; B goes back to the skills.
    #[test]
    fn card_star_in_battle() {
        let mut game = card_fight(2);
        let star = skill_index("card-star");
        let row = battle::skill_list(&game.party, 0)
            .iter()
            .position(|&(s, ..)| s == star)
            .unwrap();
        let slime = slime_card();
        let (onigiri, apple) = (item_index("onigiri"), item_index("apple"));
        game.cards.set(slime, 1);
        game.inventory[onigiri] = 0;
        let apples = game.inventory[apple];
        let to_star: Vec<Buttons> = [DOWN, A].into_iter().chain([DOWN].repeat(row)).collect();
        press_all(&mut game, &to_star);
        press_all(&mut game, &[A, B]);
        assert!(game.battle.as_ref().unwrap().choosing_skill());
        // On the slime's card, next to the mouse's: asked, Yes.
        let right = Buttons {
            right: true,
            ..PRESS_NONE
        };
        press_all(&mut game, &[A, right, A, A]);
        assert_eq!(game.cards.count(slime), 0);
        assert_eq!(
            (game.inventory[onigiri], game.inventory[apple]),
            (1, apples + 1)
        );
        assert_eq!(game.party[0].mp, 19);
        let battle = game.battle.as_ref().unwrap();
        assert_eq!(battle.message(), "Got Onigiri and Apple.");
        assert!(!battle.commanding() && !battle.choosing_skill());
    }

    /// Card★ from the menu: the cards over it, a card for its items and
    /// 1 MP each time; B back to the menu.
    #[test]
    fn card_star_from_the_menu() {
        let mut game = Game::new();
        game.party[0].learnt[skill_index("card")] = 2;
        game.party[0].mp = 5;
        let star = skill_index("card-star");
        let slime = slime_card();
        game.cards.set(slime, 2);
        game.menu = Some(Menu::new(None));
        game.redeem = Some((0, star, case::Redeeming::default()));
        game.redeem.as_mut().unwrap().2.grid.cursor = slime;
        press_all(&mut game, &[A, A, A, A]);
        assert_eq!((game.cards.count(slime), game.party[0].mp), (0, 3));
        press_all(&mut game, &[B]);
        assert!(game.redeem.is_none() && game.menu.is_some());
    }

    /// A monster that steals takes something from the bag, never a key
    /// item; beaten, it gives it back.
    #[test]
    fn a_monster_steals_and_gives_back() {
        let mut game = fight(0);
        game.inventory = [0; assets::ITEM_COUNT];
        let (apple, key) = (item_index("apple"), item_index("small-key"));
        (game.inventory[apple], game.inventory[key]) = (1, 1);
        let thief = Box::leak(Box::new(crate::battle::MonsterDef {
            ops: &[crate::npc::Op::Steal, crate::npc::Op::End],
            turn: Some(0),
            dead: None,
            ..assets::MONSTERS[0]
        }));
        game.battle.as_mut().unwrap().set_def(0, thief);
        fight_until(&mut game, &DEFEND, |game| game.inventory[apple] == 0);
        assert_eq!(game.inventory[key], 1);
        game.party[0].attack = 999;
        for _ in 0..3000 {
            if game.battle.is_none() {
                break;
            }
            game.update(A);
            game.update(Buttons::default());
        }
        assert_eq!(game.inventory[apple], 1, "not given back");
    }

    /// A weapon may kill outright: "Death" over the monster, not a number,
    /// and no overkill; never a boss.
    #[test]
    fn weapons_may_kill_outright() {
        let mut game = fight(0);
        let battle = game.battle.as_mut().unwrap();
        battle.set_kill_chance(100);
        battle.set_enemy_hp(0, 999);
        let attack = [A, A];
        fight_until(&mut game, &attack, |game| {
            game.battle.as_ref().is_none_or(|b| b.enemy_hp(0) < 999)
        });
        let battle = game.battle.as_ref().unwrap();
        assert_eq!(battle.enemy_hp(0), 0);
        assert_eq!(battle.popup_texts(), ["Death"]);
        assert!(!battle.overkilled(0));
        // A boss takes a normal hit.
        let mut game = fight(0);
        let cyclops = assets::MONSTERS.iter().find(|m| m.boss).unwrap();
        let battle = game.battle.as_mut().unwrap();
        battle.set_def(0, cyclops);
        battle.set_kill_chance(100);
        battle.set_enemy_hp(0, 999);
        fight_until(&mut game, &attack, |game| {
            game.battle.as_ref().unwrap().enemy_hp(0) < 999
        });
        assert!(game.battle.as_ref().unwrap().enemy_hp(0) > 0);
    }

    /// A big enough blow that fells a monster is an overkill, as in Final
    /// Fantasy X: its AP count more, and its drop has two goes, so as if
    /// the rarer of two were left; a card it leaves comes a level up.
    #[test]
    fn overkills() {
        let mut game = fight(0);
        let hero = &mut game.party[0];
        hero.gear[Slot::Weapon as usize] = Some(item_index("bo-staff") as u16);
        let scroll = item_index("fury-scroll");
        let mut bag = [0; assets::ITEM_COUNT];
        bag[scroll] = 1;
        hero.socket(&mut bag, 0, Some(scroll));
        hero.attack = 999;
        let mut said = std::string::String::new();
        for _ in 0..2000 {
            let Some(battle) = &game.battle else {
                break;
            };
            said += &battle.result().unwrap_or_default();
            game.update(A);
            game.update(Buttons::default());
        }
        let ap = u32::from(assets::MONSTERS[0].ap) * battle::OVERKILL_BONUS / 100;
        assert!(said.contains(&format!("{ap} AP")), "{said}");
        // Most of the time something, rather than two times in three.
        let mut game = fight(0);
        let battle = game.battle.as_mut().unwrap();
        battle.set_overkilled(0);
        let items: u32 = (0..1000).map(|_| battle.leaves(0).0).sum();
        assert!((850..950).contains(&items), "{items} drops");
        // A card it leaves comes a level up.
        battle.cards = true;
        while battle.leaves(0).1 == 0 {}
        let (mut bag, mut cards) = ([0; assets::ITEM_COUNT], cards::Collection::default());
        battle.take_drops(&mut bag, &mut cards);
        assert_eq!(
            cards
                .0
                .iter()
                .map(|c| c.level())
                .collect::<std::vec::Vec<_>>(),
            [1]
        );
    }

    /// In a locked scene, what's said stays up however far the player is
    /// taken from the one saying it.
    #[test]
    fn a_locked_scene_is_heard_from_afar() {
        let base = arena(0);
        let npcs: &'static [NpcDef] = Box::leak(Box::new([NpcDef {
            name: "crier",
            sprite: Sprite::Hidden(Size::new(8, 8)),
            poses: None,
            chest: None,
            opened: None,
            plot: None,
            monster: None,
            feet: Point::new(24, 24),
            level: 0,
            dir: Dir::Down,
            ops: &[npc::Op::Lock, npc::Op::Say("Stay a while."), npc::Op::End],
            start: None,
            talk: Some(0),
            touch: None,
            when: None,
            unless: None,
            defeated: None,
            reach: 0,
            ambush: false,
            random: false,
            push: false,
            secret: false,
            events: &[],
            away: None,
        }]));
        let data: &'static MapData = Box::leak(Box::new(MapData { npcs, ..*base }));
        let mut game = Game::with_map(Map::new(data), Point::new(40, 24));
        game.npcs[0].talk();
        game.update(Buttons::default());
        let far = Point::new(120, 120);
        game.player = Actor::new(Sprite::Character(NINJA), &game.map, far, 0, Dir::Down);
        for _ in 0..30 {
            game.update(Buttons::default());
        }
        assert_eq!(
            game.dialogue.as_ref().map(|d| d.text),
            Some("Stay a while.")
        );
    }

    /// A map's `init` script sets the weather before the map is shown,
    /// and again after a night's sleep; any script can change it.
    #[test]
    fn a_map_script_sets_the_weather() {
        let base = arena(0);
        let npcs: &'static [NpcDef] = Box::leak(Box::new([NpcDef {
            name: ":init",
            sprite: Sprite::Hidden(Size::zero()),
            poses: None,
            chest: None,
            opened: None,
            plot: None,
            monster: None,
            feet: Point::new(-64, -64),
            level: 0,
            dir: Dir::Down,
            ops: &[
                npc::Op::Clouds(3),
                npc::Op::Rain(true),
                npc::Op::Leaves(5),
                npc::Op::End,
            ],
            start: Some(0),
            talk: None,
            touch: None,
            when: None,
            unless: None,
            defeated: None,
            reach: 0,
            ambush: false,
            random: false,
            push: false,
            secret: false,
            events: &[],
            away: None,
        }]));
        let data: &'static MapData = Box::leak(Box::new(MapData { npcs, ..*base }));
        // Set up as the map is entered.
        let mut game = Game::with_map(Map::new(data), Point::new(24, 24));
        assert_eq!(
            (game.weather.wanted(), game.leaves.wanted()),
            ((3, true), 5)
        );
        game.weather.set_rain(false);
        assert_eq!(game.weather.wanted(), (3, false));
    }

    /// A boss hit plays its frames of being hit, one after another, and
    /// doesn't blink; a monster without them blinks.
    #[test]
    fn a_boss_hit_flinches() {
        let flinches = |name: &str| {
            let mut game = fight(0);
            let def = assets::MONSTERS.iter().find(|m| m.name == name).unwrap();
            let battle = game.battle.as_mut().unwrap();
            battle.set_def(0, def);
            battle.set_enemy_hp(0, 999);
            let (mut frames, mut blinked) = (Vec::new(), false);
            for _ in 0..300 {
                let Some(battle) = &game.battle else {
                    break;
                };
                let look = battle.look(Fighter::Enemy(0), &game.party);
                if look.flinch.is_some() && frames.last() != Some(&look.flinch) {
                    frames.push(look.flinch);
                }
                blinked |= !look.visible;
                game.update(A);
                game.update(Buttons::default());
            }
            (frames, blinked)
        };
        let (frames, blinked) = flinches("Cyclops");
        assert!(
            frames.starts_with(&[Some(0), Some(1), Some(2)]),
            "{frames:?}"
        );
        assert!(!blinked, "blinked");
        let (frames, blinked) = flinches("Slime");
        assert!(frames.is_empty() && blinked);
    }

    /// What a monster leaves behind is in the bag as soon as it's gone,
    /// while the battle goes on; winning names it all in one line, with
    /// the AP and the gold, and no note; X, lit then, opens the bag on
    /// what it names first, as on a note of its own.
    #[test]
    fn drops_go_in_the_bag_as_monsters_fall() {
        let mut game = fight(0);
        let eye = item_index("cyclops-eye");
        let cyclops = assets::MONSTERS.iter().find(|m| m.name == "Cyclops");
        let battle = game.battle.as_mut().unwrap();
        battle.set_def(0, cyclops.unwrap());
        battle.set_enemy_hp(0, 1);
        let mut line = None;
        for _ in 0..500 {
            let Some(battle) = &game.battle else {
                break;
            };
            if line.is_none() {
                line = battle.result();
                if line.is_some() {
                    assert_eq!(game.inventory[eye], 1, "not in the bag yet");
                }
            }
            game.update(A);
            game.update(Buttons::default());
        }
        // Its sure drops: a scroll and its eye, each with its icon, a
        // character of its own.
        let gold = cyclops.unwrap().gold;
        let line = line.unwrap();
        let icon = |c: &char| ('\u{E000}'..='\u{F8FF}').contains(c);
        let text: std::string::String = line.chars().filter(|c| !icon(c)).collect();
        assert_eq!(text, format!("Got Fury Scroll, Cyclops Eye and ${gold}"));
        assert_eq!(line.chars().filter(icon).count(), 2, "{line:?}");
        // Said in a note as they walk off, not a note for each.
        let noted: Vec<&str> = (game.notes.iter())
            .map(|n| match n {
                Note::Line(text, ..) => text.as_str(),
                Note::Got(..) => "a note of its own",
            })
            .collect();
        assert_eq!(noted, [line.as_str()]);
        tap(&mut game, Buttons::default());
        assert!(game.hints.x, "X not lit");
        tap(
            &mut game,
            Buttons {
                x: true,
                ..Buttons::default()
            },
        );
        let menu = game.menu.as_ref().expect("no bag");
        let scroll = item_index("fury-scroll");
        let at = menu::owned(&game.inventory).position(|i| i == scroll);
        assert_eq!(Some(menu.cursor()), at);
        assert!(game.notes.is_empty(), "the note's still up");
    }

    /// A monster under a tree top walks out into plain view when the battle
    /// starts, and nobody stands under a window.
    #[test]
    fn monsters_walk_into_view() {
        // Tree tops over the monster's tile, (3, 2), and the one below.
        static TOPS: [u16; 64] = {
            let mut tops = [0; 64];
            (tops[2 * 8 + 3], tops[3 * 8 + 3]) = (1, 1);
            tops
        };
        static ABOVE: [&[u16]; 1] = [&TOPS];
        let map = arena_under(0, &ABOVE);
        let mut game = Game::with_map(Map::new(map), Point::new(30, 46));
        let _ = game.party.push(Stats::new(1));
        game.reset_trail();
        let right = Buttons {
            right: true,
            ..Buttons::default()
        };
        let start = game.npcs[0].actor.px();
        for _ in 0..60 {
            if game.battle.is_some() {
                break;
            }
            game.update(right);
        }
        assert!(game.battle.is_some(), "no battle");
        game.update(Buttons::default());
        let walking = game
            .battle
            .as_ref()
            .unwrap()
            .look(Fighter::Enemy(0), &game.party);
        assert_ne!(walking.offset, Point::zero(), "jumped there");
        gather(&mut game);
        assert!(game.battle.as_ref().unwrap().commanding());
        let at = game.npcs[0].actor.px();
        assert_ne!(at, start);
        let sprite = |at: Point| Rectangle::new(at, SPRITE);
        assert!(
            !game.map.is_covered(&sprite(at), 0),
            "still under the trees"
        );
        let view = game.view.get();
        let camera = game.camera(view);
        let windows = battle::windows(view, game.battle.as_ref().unwrap().panel_top);
        let fighters = [game.player.px(), game.followers[0].px(), at];
        for at in fighters {
            let on_screen = sprite(at).translate(-camera);
            assert!(
                windows.iter().all(|w| !overlaps(w, &on_screen)),
                "{at:?} is under a window"
            );
        }
    }

    /// Y moves the menu and messages to the other edge of the screen.
    #[test]
    fn y_moves_the_battle_menu() {
        let mut game = fight(0);
        gather(&mut game);
        let top = game.battle.as_ref().unwrap().panel_top;
        game.update(Buttons {
            y: true,
            ..Buttons::default()
        });
        assert_eq!(game.battle.as_ref().unwrap().panel_top, !top);
    }

    #[test]
    fn critical_hits_flash_and_hit_twice_as_hard() {
        let attack = Stats::new(0).get(Stat::Attack);
        let defense = assets::MONSTERS[0].defense;
        let most = attack + attack / 2 - defense / 2;
        let least_critical = 2 * (attack - defense / 2);
        assert!(least_critical > most, "can't tell them apart");
        fn battle(game: &Game) -> &Battle {
            game.battle.as_ref().expect("in battle")
        }
        let (mut critical, mut normal) = (0, 0);
        // A slime that doesn't split when struck.
        let plain = Box::leak(Box::new(crate::battle::MonsterDef {
            hit: None,
            ..assets::MONSTERS[0]
        }));
        for seed in 1..100 {
            let mut game = fight(0);
            game.battle.as_mut().unwrap().reseed(seed);
            game.battle.as_mut().unwrap().set_def(0, plain);
            for _ in 0..200 {
                if battle(&game).commanding() {
                    break;
                }
                game.update(Buttons::default());
            }
            let hp = battle(&game).enemy_hp(0);
            // Attack, then the target.
            game.update(A);
            game.update(Buttons::default());
            game.update(A);
            let mut flashed = false;
            for _ in 0..battle::STRIKE_TICKS {
                game.update(Buttons::default());
                flashed |= battle(&game).flashing();
            }
            let dealt = hp - battle(&game).enemy_hp(0);
            if flashed {
                critical += 1;
                assert!(dealt >= least_critical.min(hp), "critical {dealt}");
            } else {
                normal += 1;
                assert!(dealt <= most, "normal {dealt}");
            }
        }
        assert!(critical > 0 && normal > critical, "{critical} of 99");
    }

    #[test]
    fn attacking_wins_and_the_monster_is_gone() {
        let mut game = fight(0);
        let audio = game.take_audio();
        assert!(audio.contains(&AudioEvent::Sfx(Sfx::Encounter)));
        assert!(audio.contains(&AudioEvent::Music(assets::BATTLE_MUSIC)));
        // Attack whenever it's our turn, read on through the results.
        for _ in 0..2000 {
            if game.battle.is_none() {
                break;
            }
            game.update(A);
            game.update(Buttons::default());
        }
        assert!(game.battle.is_none(), "battle didn't end");
        assert!(game.npcs[0].hidden, "beaten monster still there");
        assert_eq!(game.gold, u32::from(assets::MONSTERS[0].gold));
        // Doesn't start again: the monster is gone.
        game.update(Buttons::default());
        assert!(game.battle.is_none());
    }

    /// Once the Cyclops is beaten, Flams roam its room: each time it's
    /// entered somewhere else, away from the door, and beaten ones stay
    /// gone till the next time.
    #[test]
    fn flams_roam_the_cyclops_room() {
        let cave3 = assets::MAPS.iter().position(|m| m.id == "cave3").unwrap();
        let mut game = Game::new();
        let beaten = assets::FLAG_NAMES
            .iter()
            .position(|&f| f == "cyclops-beaten");
        game.flags[beaten.unwrap()] = true;
        let warp = |game: &mut Game| {
            let door = Point::new(184, 286);
            game.enter(&Warp {
                area: Rectangle::zero(),
                map: cave3 as u8,
                to: door,
                facing: None,
                secret: false,
            });
        };
        warp(&mut game);
        let roaming = |game: &Game| -> std::vec::Vec<usize> {
            (0..game.npcs.len())
                .filter(|&i| game.npcs[i].def.random)
                .collect()
        };
        let flams = roaming(&game);
        assert_eq!(flams.len(), 3);
        let spots = |game: &Game| -> std::vec::Vec<Point> {
            flams.iter().map(|&i| game.npcs[i].actor.feet()).collect()
        };
        let first = spots(&game);
        for (&i, &at) in flams.iter().zip(&first) {
            let npc = &game.npcs[i];
            assert!(!game.map.is_blocked(&npc.actor.hitbox(), 0), "{at:?}");
            let away = (at - game.player.feet()).abs();
            assert!(away.x.max(away.y) >= SCATTER_AWAY, "{at:?} by the door");
        }
        warp(&mut game);
        assert_ne!(spots(&game), first, "the same spots again");
        // Beaten: gone, though its flag says it's there.
        game.npcs[flams[0]].beaten = true;
        game.update(Buttons::default());
        assert!(game.npcs[flams[0]].hidden);
        warp(&mut game);
        assert!(!game.npcs[flams[0]].hidden, "back next time");
    }

    /// The Cyclops plays its own music and can't be fled from with a
    /// smoke bomb. Beaten, it always leaves its eye.
    #[test]
    fn the_cyclops_cant_be_fled_and_leaves_its_eye() {
        let cyclops = 0;
        let mut game = cyclops_hall();
        let hero = &mut game.party[0];
        (hero.attack, hero.max_hp, hero.hp) = (200, 9999, 9999);
        let up = Buttons {
            up: true,
            ..Buttons::default()
        };
        for _ in 0..60 {
            if game.battle.is_some() {
                break;
            }
            game.update(up);
        }
        assert!(game.battle.is_some(), "no battle");
        let music = assets::MONSTERS[usize::from(game.npcs[cyclops].def.monster.unwrap())].music;
        let music = AudioEvent::Music(music.expect("boss music"));
        game.update(Buttons::default());
        assert!(game.take_audio().contains(&music));

        // Use, the smoke bomb, confirmed: never works, and isn't used up.
        let bomb = assets::ITEM_IDS
            .iter()
            .position(|&id| id == "smoke-bomb")
            .unwrap();
        game.inventory[bomb] = 1;
        let mut tries = 0;
        while tries < 5 {
            if game.battle.as_ref().is_some_and(|b| b.commanding()) {
                for input in [
                    up,
                    Buttons::default(),
                    A,
                    Buttons::default(),
                    A,
                    Buttons::default(),
                    A,
                ] {
                    game.update(input);
                }
                tries += 1;
            }
            game.update(Buttons::default());
            assert!(game.battle.is_some(), "fled from the boss");
        }
        assert_eq!(game.inventory[bomb], 1, "the smoke bomb was used up");
        let eye = item_index("cyclops-eye");
        let mut said = std::string::String::new();
        for _ in 0..2000 {
            let Some(battle) = &game.battle else {
                break;
            };
            said += &battle.result().unwrap_or_default();
            game.update(A);
            game.update(Buttons::default());
        }
        assert!(game.battle.is_none(), "battle didn't end");
        // It always leaves its eye behind, named in the end.
        assert_eq!(game.inventory[eye], 1);
        assert!(said.contains("Cyclops Eye"), "{said}");
    }

    /// While its Flams stand, every hit on the Cyclops brings a Fire back
    /// at the attacker; hits on the Flams don't. On its fifth turn after
    /// they fell, it revives them.
    /// In battle, Item opens the item picker: food on top, picked with A;
    /// then A on who gets it.
    #[test]
    fn food_in_battle() {
        let bat = monster_index("Bat");
        let mut game = awake(bat);
        let onigiri = assets::ITEM_IDS
            .iter()
            .position(|&i| i == "onigiri")
            .unwrap();
        let key = assets::ITEM_IDS
            .iter()
            .position(|&i| i == "small-key")
            .unwrap();
        (game.inventory[onigiri], game.inventory[key]) = (2, 1);
        let hero = &mut game.party[0];
        (hero.max_hp, hero.hp, hero.defense) = (999, 100, 999);
        game.update(Buttons::default());
        let down = Buttons {
            down: true,
            ..Buttons::default()
        };
        for _ in 0..2000 {
            if game.battle.as_ref().unwrap().commanding() {
                break;
            }
            game.update(Buttons::default());
        }
        let up = Buttons {
            up: true,
            ..Buttons::default()
        };
        // Use (up from Attack), then back; the same with an item picked.
        let b = Buttons {
            b: true,
            ..Buttons::default()
        };
        for input in [up, A, b, A, A, b, b] {
            game.update(input);
            game.update(Buttons::default());
        }
        assert!(game.battle.as_ref().unwrap().commanding(), "can't go back");
        // Use; the key, greyed out: nothing; the onigiri; the hero.
        for input in [A, down, A, up, A, A] {
            game.update(input);
            game.update(Buttons::default());
        }
        assert_eq!(game.inventory[onigiri], 1);
        assert_eq!(game.inventory[key], 1);
        assert!(game.party[0].hp > 100);
    }

    /// Now and then a bat's bite drains: the hero loses what the bat gets
    /// back.
    #[test]
    fn bats_drain() {
        let bat = monster_index("Bat");
        let mut game = awake(bat);
        let hero = &mut game.party[0];
        (hero.attack, hero.max_hp, hero.hp) = (1, 9999, 9999);
        game.update(Buttons::default());
        fn battle(game: &Game) -> &crate::battle::Battle {
            game.battle.as_ref().expect("no battle")
        }
        // Hurt, so a drain shows, but outlasting the fight however the
        // rolls go: it's kept at 20 HP.
        for _ in 0..5000 {
            if battle(&game).message() == "Drain!" {
                break;
            }
            if battle(&game).commanding() {
                game.battle.as_mut().unwrap().set_enemy_hp(0, 20);
                // Attack the first monster, the bat.
                game.update(A);
                game.update(Buttons::default());
                game.update(A);
            }
            game.update(Buttons::default());
        }
        assert_eq!(battle(&game).message(), "Drain!");
        let (hp, bat_hp) = (game.party[0].hp, battle(&game).enemy_hp(0));
        for _ in 0..crate::battle::STRIKE_TICKS {
            game.update(Buttons::default());
        }
        let lost = hp - game.party[0].hp;
        assert!(lost > 0);
        let max = assets::MONSTERS[usize::from(bat)].hp;
        assert_eq!(battle(&game).enemy_hp(0), (bat_hp + lost).min(max));
    }

    /// The Star Qube hits every monster for 999: the Cyclops and both its
    /// Flams fall at once, each in turn going up in smoke and leaving what
    /// it leaves, and the battle's won.
    #[test]
    fn the_star_qube_fells_them_all() {
        let mut game = cyclops_hall();
        let qube = item_index("star-qube");
        game.inventory[qube] = 1;
        let (hero, up) = (
            &mut game.party[0],
            Buttons {
                up: true,
                ..Buttons::default()
            },
        );
        (hero.max_hp, hero.hp) = (9999, 9999);
        for _ in 0..200 {
            if game.battle.is_some() {
                break;
            }
            game.update(up);
        }
        let foes: Vec<usize> = (0..game.npcs.len())
            .filter(|&i| game.npcs[i].def.monster.is_some() && game.npcs[i].present())
            .collect();
        assert!(foes.len() >= 3, "{foes:?}");
        let down = Buttons {
            down: true,
            ..Buttons::default()
        };
        let mut said = std::string::String::new();
        let mut used = false;
        for _ in 0..3000 {
            let Some(battle) = &game.battle else {
                break;
            };
            said += &battle.result().unwrap_or_default();
            if battle.commanding() && !used {
                // Use, the Qube, at them all.
                for button in [down, down, A, A, A] {
                    game.update(button);
                    game.update(Buttons::default());
                }
                used = true;
            } else {
                game.update(A);
            }
            game.update(Buttons::default());
        }
        assert!(game.battle.is_none(), "the battle went on");
        assert_eq!(game.inventory[qube], 0, "not used up");
        // The flams go with the Cyclops a moment later, by its flag.
        game.update(Buttons::default());
        assert!(foes.iter().all(|&i| game.npcs[i].hidden), "one still there");
        assert!(said.contains("Cyclops Eye"), "{said}");
    }

    #[test]
    fn the_cyclops_counters_and_revives_its_flams() {
        let mut game = cyclops_hall();
        let hero = &mut game.party[0];
        (hero.attack, hero.max_hp, hero.hp) = (30, 9999, 9999);
        for _ in 0..200 {
            if game.battle.is_some() {
                break;
            }
            game.update(Buttons {
                up: true,
                ..Buttons::default()
            });
        }
        assert!(game.battle.is_some(), "no battle");
        let down = Buttons {
            down: true,
            ..Buttons::default()
        };
        let none = Buttons::default();
        fn battle(game: &Game) -> &crate::battle::Battle {
            game.battle.as_ref().unwrap()
        }
        /// Plays the hero's turns with `inputs` until `done`; returns how
        /// many turns that took.
        fn play(game: &mut Game, inputs: &[Buttons], done: impl Fn(&Game) -> bool) -> usize {
            let mut turns = 0;
            for _ in 0..5000 {
                if done(game) {
                    return turns;
                }
                if battle(game).commanding() {
                    turns += 1;
                    for &input in inputs {
                        game.update(input);
                        game.update(Buttons::default());
                    }
                }
                game.update(Buttons::default());
            }
            panic!("never done");
        }
        // The Cyclops is the first monster, the Flams the next.
        fn flams_alive(game: &Game) -> usize {
            (1..3).filter(|&e| battle(game).enemy_hp(e) > 0).count()
        }
        let hp = game.party[0].hp;
        play(&mut game, &[A, A], |game| {
            battle(game).message() == "Counter: Fire!"
        });
        for _ in 0..crate::battle::STRIKE_TICKS * 2 {
            game.update(none);
        }
        assert!(game.party[0].hp < hp, "the Fire didn't burn");

        // Strong enough to fell a Flam at a blow: no Fire back.
        game.party[0].attack = 200;
        play(&mut game, &[A, down, A], |game| flams_alive(game) == 0);
        assert_ne!(battle(&game).message(), "Counter: Fire!");

        // Defend until they're back, wearing the Cyclops Eye: now and then
        // it strikes back.
        let eye = assets::ITEM_IDS
            .iter()
            .position(|&id| id == "cyclops-eye")
            .unwrap();
        game.party[0].gear[Slot::Accessory as usize] = Some(eye as u16);
        game.party[0].attack = 1;
        let countered = core::cell::Cell::new(false);
        let said = core::cell::RefCell::new(Vec::new());
        let turns = play(&mut game, &[down, A, A], |game| {
            let message = battle(game).message();
            countered.set(countered.get() || battle(game).countering());
            let mut said = said.borrow_mut();
            if !message.is_empty() && said.last().is_none_or(|last: &String| last != message) {
                said.push(message.into());
            }
            flams_alive(game) == 2
        });
        assert_eq!(battle(&game).message(), "Rise, my Flams!");
        // It counts down first, one a turn.
        let said = said.into_inner();
        let count: Vec<&str> = said
            .iter()
            .map(String::as_str)
            .filter(|m| m.ends_with("..."))
            .collect();
        assert_eq!(count, ["Four...", "Three...", "Two...", "One..."]);
        assert!(turns >= 2, "back after {turns} turns");
        // A chance in four each time: if not yet, then soon.
        if !countered.get() {
            play(&mut game, &[down, A, A], |game| battle(game).countering());
        }
        // Nobody vanished but what waits for the Cyclops to be beaten.
        assert!(game.npcs.iter().all(|n| !n.hidden || n.def.when.is_some()));
    }

    /// Sneaking up and pressing A, the leader strikes first, before any
    /// turn, "SNEAK" over the damage, nothing else shown; from too far, or
    /// at a boss, A does nothing.
    #[test]
    fn a_first_strike() {
        // It's at (56, 46), facing left: behind it, facing it, `gap`
        // pixels between them.
        let behind = |monster: u16, gap: i32| {
            let feet = Point::new(56 + 10 + gap, 46);
            let mut game = Game::with_map(Map::new(arena(monster)), feet);
            game.player.dir = Dir::Left;
            game.update(Buttons::default());
            assert!(game.battle.is_none(), "touched it");
            game.update(A);
            game.update(Buttons::default());
            game
        };
        let mut game = behind(0, 12);
        let battle = game.battle.as_mut().expect("no battle");
        battle.set_steady(true);
        let full = battle.enemy_hp(0);
        for _ in 0..300 {
            let battle = game.battle.as_ref().unwrap();
            if battle.commanding() || battle.enemy_hp(0) < full {
                break;
            }
            assert!(!battle.shows_turns(), "the turns before it struck");
            assert_eq!(battle.message(), "", "a message box");
            game.update(Buttons::default());
        }
        let battle = game.battle.as_ref().unwrap();
        assert!(battle.enemy_hp(0) < full, "no first strike");
        assert_eq!(battle.popup_words(), ["SNEAK"]);
        // The turns show once it's over, and the battle's music starts.
        let mut music = false;
        for _ in 0..300 {
            if game.battle.as_ref().unwrap().commanding() {
                break;
            }
            game.update(Buttons::default());
            music |= (game.take_audio()).contains(&AudioEvent::Music(assets::BATTLE_MUSIC));
        }
        assert!(game.battle.as_ref().unwrap().shows_turns() && music);
        // Felled by it, or by an overkill (which says so instead): the
        // turns never show, only what it left.
        for overkill in [false, true] {
            let mut game = behind(0, 12);
            if overkill {
                game.party[0].attack = 999;
            }
            let battle = game.battle.as_mut().unwrap();
            battle.set_steady(true);
            battle.set_enemy_hp(0, 1);
            let mut words = Vec::new();
            let battle_music = AudioEvent::Music(assets::BATTLE_MUSIC);
            while let Some(battle) = &game.battle {
                assert!(!battle.shows_turns() && !battle.commanding());
                words.extend(battle.popup_words());
                game.update(A);
                game.update(Buttons::default());
                assert!(
                    !game.take_audio().contains(&battle_music),
                    "the music changed"
                );
            }
            words.dedup();
            assert_eq!(words, [if overkill { "OVERKILL" } else { "SNEAK" }]);
        }
        assert!(behind(0, 20).battle.is_none(), "too far");
        let boss = assets::MONSTERS.iter().position(|m| m.boss).unwrap() as u16;
        assert!(behind(boss, 12).battle.is_none(), "a boss");
    }

    /// Sneaking up and pressing Y, a skill of anyone's strikes first,
    /// chosen as casting is, time stopped meanwhile: Fire, paid for, before
    /// any turn. Card is grey without the Cards, saying so; B gives up.
    #[test]
    fn a_skill_strikes_first() {
        let y = Buttons {
            y: true,
            ..PRESS_NONE
        };
        // It's at (56, 46), facing left: behind it, facing it.
        let sneak_up = |game: &mut Game| {
            game.player.dir = Dir::Left;
            game.update(Buttons::default());
            game.update(y);
            game.update(Buttons::default());
        };
        let new = || {
            let mut game = Game::with_map(Map::new(arena(0)), Point::new(78, 46));
            let hero = &mut game.party[0];
            (
                hero.learnt[skill_index("fire")],
                hero.learnt[skill_index("heal")],
            ) = (1, 1);
            hero.learnt[skill_index("card")] = 1;
            (hero.mp, hero.max_mp) = (30, 30);
            game
        };
        // Only what goes at a monster: Fire and Card, not Care.
        let mut game = new();
        let casts = crate::menu::casts(&game.party, true);
        let names: Vec<&str> = casts.iter().map(|&(_, s)| assets::SKILLS[s].name).collect();
        assert_eq!(names, ["Fire", "Card"]);
        // Card, without the Cards: grey, and why.
        game.inventory[assets::CARD_CASE] = 0;
        sneak_up(&mut game);
        assert!(game.menu.is_some() && game.sneaking.is_some(), "no skills");
        let down = Buttons {
            down: true,
            ..PRESS_NONE
        };
        for input in [down, A] {
            game.update(input);
            game.update(Buttons::default());
        }
        assert!(game.battle.is_none());
        assert_eq!(game.menu.as_ref().unwrap().message(), "Needs the Cards");
        // B: nothing after all, and time went on.
        game.update(Buttons {
            b: true,
            ..PRESS_NONE
        });
        game.update(Buttons::default());
        assert!(game.menu.is_none() && game.sneaking.is_none() && game.battle.is_none());
        // Fire: its MP, and it lands before any turn.
        let mut game = new();
        sneak_up(&mut game);
        game.update(A);
        game.update(Buttons::default());
        let battle = game.battle.as_mut().expect("no battle");
        battle.set_steady(true);
        battle.set_enemy_hp(0, 999);
        let full = battle.enemy_hp(0);
        assert_eq!(game.party[0].mp, 30, "paid before it's cast");
        for _ in 0..300 {
            let battle = game.battle.as_ref().unwrap();
            if battle.commanding() || battle.enemy_hp(0) < full {
                break;
            }
            assert!(!battle.shows_turns());
            game.update(Buttons::default());
        }
        let battle = game.battle.as_ref().unwrap();
        assert!(battle.enemy_hp(0) < full, "no first strike");
        assert_eq!(battle.popup_words(), ["SNEAK"]);
        let fire = skill_index("fire");
        assert_eq!(game.party[0].mp, 30 - game.party[0].cost(fire, None));
    }

    /// A monster sees ahead of it: within its reach, in the quarter of a
    /// circle it faces, the battle starts; beside or behind it, only
    /// touching it does.
    #[test]
    fn monsters_see_ahead() {
        let starts = |feet: Point| {
            let map = arena_with(0, &[], (2, false));
            let mut game = Game::with_map(Map::new(map), feet);
            game.update(Buttons::default());
            game.battle.is_some()
        };
        // It's at (56, 46), facing left.
        assert!(starts(Point::new(26, 46)), "ahead");
        assert!(starts(Point::new(30, 30)), "ahead, a little aside");
        assert!(!starts(Point::new(10, 46)), "out of reach");
        assert!(!starts(Point::new(86, 46)), "behind");
        assert!(!starts(Point::new(56, 16)), "beside");
        assert!(starts(Point::new(66, 46)), "touching it from behind");
    }

    /// A monster busy with something sees less: eating, half as far;
    /// dozing, nothing, not even touched by someone sneaking (B held),
    /// while anyone else within a tile wakes it, and it fights. `(doze …)`
    /// is over after its ticks.
    #[test]
    fn busy_monsters_see_less() {
        let game_with = |feet: Point, idle: npc::Idle| {
            let mut game = Game::with_map(Map::new(arena_with(0, &[], (2, false))), feet);
            game.npcs[0].idle = Some(idle);
            game
        };
        // It's at (56, 46), facing left: 30 pixels ahead is in its sight.
        let mut game = game_with(Point::new(26, 46), npc::Idle::Eat);
        game.update(Buttons::default());
        assert!(game.battle.is_none(), "seen eating");
        game.npcs[0].idle = None;
        game.update(Buttons::default());
        assert!(game.battle.is_some(), "not seen");
        let sneak = Buttons {
            b: true,
            ..Buttons::default()
        };
        let mut game = game_with(Point::new(66, 46), npc::Idle::Doze);
        for _ in 0..10 {
            game.update(sneak);
        }
        assert!(game.battle.is_none(), "touched dozing");
        assert_eq!(
            game.npcs[0].idle,
            Some(npc::Idle::Doze),
            "woken by sneaking"
        );
        game.update(Buttons::default());
        assert!(game.battle.is_some(), "slept on");
        // A script's doze, for so long.
        let map = arena_with(0, &[], (2, false));
        let ops = [npc::Op::Idle(npc::Idle::Doze, 5), npc::Op::Wait(u16::MAX)];
        let def = NpcDef {
            ops: std::vec::Vec::from(ops).leak(),
            start: Some(0),
            ..map.npcs[0]
        };
        let npcs = std::vec![def].leak();
        let map = Box::leak(Box::new(MapData { npcs, ..*map }));
        let mut game = Game::with_map(Map::new(map), Point::new(10, 10));
        game.update(Buttons::default());
        assert_eq!(game.npcs[0].idle, Some(npc::Idle::Doze));
        for _ in 0..6 {
            game.update(Buttons::default());
        }
        assert_eq!(game.npcs[0].idle, None, "still dozing");
    }

    /// A song that sets monsters dancing: those within earshot dance,
    /// seeing nothing, not even touched; in battle, it slows them.
    #[test]
    fn a_song_sets_monsters_dancing() {
        let dance = assets::SONGS
            .iter()
            .position(|s| s.map == Some(OnMap::Dance));
        let dance = dance.expect("no song sets monsters dancing");
        let mut game = Game::with_map(Map::new(arena_with(0, &[], (2, false))), Point::new(66, 46));
        game.sing(dance);
        for _ in 0..30 {
            game.update(Buttons::default());
        }
        assert!(game.battle.is_none(), "touched dancing");
        assert!(game.npcs[0].danced && game.npcs[0].idle == Some(npc::Idle::Dance));
        let mut game = fight(0);
        let battle = game.battle.as_mut().unwrap();
        battle.played(&flute::Step::Away(Some(dance)), &game.party);
        assert_eq!(battle.status_of(0), Some(battle::Status::Slow));
    }

    /// A monster in ambush is nowhere to be seen until the player comes
    /// within its reach; then it jumps out.
    #[test]
    fn an_ambush_springs_when_passing_by() {
        let map = arena_with(0, &[], (1, true));
        let mut game = Game::with_map(Map::new(map), Point::new(14, 46));
        for _ in 0..30 {
            game.update(Buttons::default());
        }
        assert!(game.battle.is_none(), "sprang from afar");
        assert!(!game.npcs[0].present(), "seen before it sprang");
        for _ in 0..60 {
            if game.battle.is_some() {
                break;
            }
            game.update(Buttons {
                right: true,
                ..Buttons::default()
            });
        }
        assert!(game.battle.is_some(), "never sprang");
        assert!(game.player.feet().x < 40, "sprang only when touched");
        assert!(game.npcs[0].present());
    }

    /// Rin walks behind the player into the monster: when the battle starts
    /// she steps out beside him, a little back, and turns to it.
    /// A skull's script: now and then, falling, it bites one last time,
    /// then goes up in smoke.
    #[test]
    fn a_falling_skull_may_bite_once_more() {
        let skull = assets::MONSTERS
            .iter()
            .position(|m| m.name == "Skull")
            .unwrap() as u16;
        let mut bitten = false;
        for seed in 0..40 {
            let mut game = fight(skull);
            game.battle.as_mut().unwrap().reseed(seed);
            let hero = &mut game.party[0];
            (hero.attack, hero.max_hp, hero.hp) = (999, 9999, 9999);
            for _ in 0..600 {
                let Some(battle) = &game.battle else { break };
                if battle.message() == "One last bite!" {
                    let hp = game.party[0].hp;
                    for _ in 0..battle::STRIKE_TICKS {
                        game.update(Buttons::default());
                    }
                    assert!(game.party[0].hp < hp, "the last bite missed");
                    bitten = true;
                    break;
                }
                game.update(A);
                game.update(Buttons::default());
            }
            if bitten {
                // It's gone after all.
                for _ in 0..600 {
                    if game.npcs[0].hidden {
                        break;
                    }
                    game.update(Buttons::default());
                }
                assert!(game.npcs[0].hidden, "still standing after its last bite");
                return;
            }
        }
        panic!("never bit as it fell");
    }

    #[test]
    fn the_party_spreads_out_to_fight() {
        let mut game = Game::with_map(Map::new(arena(0)), Point::new(14, 46));
        let _ = game.party.push(Stats::new(1));
        let right = Buttons {
            right: true,
            ..Buttons::default()
        };
        for _ in 0..60 {
            game.update(right);
            if game.battle.is_some() {
                break;
            }
        }
        let battle = game.battle.as_ref().expect("no battle");
        let (rin, hiro) = (&game.followers[0], game.player.px());
        assert_eq!(battle.spot(1), rin.px());
        assert_eq!(rin.px() - hiro, Point::new(-BACK, SPREAD), "not beside him");
        assert_eq!(rin.dir, Dir::Right);
        // She walks there from a step behind him.
        let look = battle.look(Fighter::Party(1), &game.party);
        assert_eq!(
            rin.px() + look.offset,
            hiro - Point::new(FOLLOW_GAP as i32, 0)
        );

        // Back in line after the battle, walking.
        gather(&mut game);
        for _ in 0..2000 {
            if game.battle.is_none() {
                break;
            }
            game.update(A);
            game.update(Buttons::default());
        }
        let out = game.followers[0].px();
        game.update(Buttons::default());
        assert!(game.followers[0].px() != out && game.followers[0].walk > 0);
        for _ in 0..40 {
            game.update(Buttons::default());
        }
        let rin = game.followers[0].px();
        assert!(
            (rin - game.player.px()).x.abs() <= FOLLOW_GAP as i32 && rin.y == game.player.px().y
        );
    }

    /// Hiro steps in, the hit lands, he steps back.
    #[test]
    fn a_strike_lands_when_it_connects() {
        let mut game = fight(0);
        let hp = game.battle.as_ref().unwrap().enemy_hp(0);
        game.update(A); // Attack
        game.update(Buttons::default());
        game.update(A); // that monster
        for _ in 1..battle::STEP_IN {
            game.update(Buttons::default());
        }
        let battle = game.battle.as_ref().unwrap();
        assert_eq!(battle.enemy_hp(0), hp, "hit before connecting");
        let look = battle.look(Fighter::Party(0), &game.party);
        assert!(look.offset.x > 0, "not stepping in: {look:?}");
        assert_eq!(look.pose, Pose::Attack);
        game.update(Buttons::default());
        assert!(
            game.battle.as_ref().unwrap().enemy_hp(0) < hp,
            "didn't land"
        );
        for _ in battle::STEP_IN..battle::STRIKE_TICKS {
            game.update(Buttons::default());
        }
        let look = game
            .battle
            .as_ref()
            .unwrap()
            .look(Fighter::Party(0), &game.party);
        assert_eq!(look.offset, Point::zero(), "not back");
    }

    /// The beaten monster blinks before it's gone; a fallen member lies down.
    #[test]
    fn the_beaten_vanish_and_the_fallen_lie_down() {
        let mut game = fight(0);
        let _ = game.party.push(Stats::new(1));
        game.party[1].hp = 0;
        let look = game
            .battle
            .as_ref()
            .unwrap()
            .look(Fighter::Party(1), &game.party);
        assert_eq!(look.pose, Pose::Down);
        game.party[0].attack = 999;
        game.update(A);
        game.update(Buttons::default());
        game.update(A);
        for _ in 0..battle::STRIKE_TICKS + 2 {
            game.update(Buttons::default());
        }
        assert!(!game.npcs[0].hidden, "gone without blinking");
        for _ in 0..battle::BLINK {
            game.update(Buttons::default());
        }
        assert!(game.npcs[0].hidden, "still there");
        // The fallen get up after the win, the rest cheer a moment.
        for _ in 0..200 {
            if game.battle.as_ref().is_some_and(|b| b.result().is_some()) {
                break;
            }
            game.update(Buttons::default());
        }
        let battle = game.battle.as_ref().expect("ended without a cheer");
        assert_eq!(
            battle.look(Fighter::Party(0), &game.party).pose,
            Pose::Cheer
        );
        assert_eq!(game.party[1].hp, 1);
    }

    /// Quick Draw, the master's technique: a strike at half again a plain
    /// one's damage, its defense counting, for 3 MP, with rank 2; for
    /// battles only, not cast on the field.
    #[test]
    fn quick_draw_strikes_harder_and_sooner() {
        let mut game = fight(0);
        let draw = skill_index("quick-draw");
        game.party[0].learnt[draw] = 1;
        game.party[0].mp = 10;
        assert!(
            crate::menu::casts(&game.party, false).is_empty(),
            "cast on the field"
        );
        game.battle.as_mut().unwrap().set_enemy_hp(0, 999);
        for _ in 0..200 {
            if game.battle.as_ref().unwrap().commanding() {
                break;
            }
            game.update(Buttons::default());
        }
        let press = |game: &mut Game, button: Buttons| {
            game.update(button);
            game.update(Buttons::default());
        };
        let down = Buttons {
            down: true,
            ..Buttons::default()
        };
        // Skill, Quick Draw, at the monster.
        for button in [down, A, A] {
            press(&mut game, button);
        }
        let battle = game.battle.as_ref().unwrap();
        let order = battle.turn_order(&game.party);
        let next = order.iter().skip(1).find(|&&(f, _)| f == Fighter::Party(0));
        let (attack, defense) = (
            game.party[0].get(crate::items::Stat::Attack),
            assets::MONSTERS[0].defense,
        );
        press(&mut game, A);
        for _ in 0..100 {
            game.update(Buttons::default());
        }
        let lost = 999 - game.battle.as_ref().unwrap().enemy_hp(0);
        let low = attack.saturating_sub(defense / 2).max(1) * 3 / 2;
        let high = (attack + attack / 2).saturating_sub(defense / 2) * 3 / 2;
        assert!((low..=high).contains(&lost), "{lost} not in {low}..={high}");
        assert_eq!(game.party[0].mp, 7);
        // Rank 2: two thirds of the usual wait, as the column showed.
        let plain = game.battle.as_ref().unwrap().delay_of(0, &game.party);
        assert_eq!(next.unwrap().1, plain * 2 / 3);
    }

    /// A technique done in a line or a zone hits every monster there, in
    /// turn, and only them; aiming, the cursors show them all.
    #[test]
    fn area_techs_hit_all_they_reach() {
        let right = Buttons {
            right: true,
            ..Buttons::default()
        };
        let down = Buttons {
            down: true,
            ..Buttons::default()
        };
        let press = |game: &mut Game, button: Buttons| {
            game.update(button);
            game.update(Buttons::default());
        };
        for id in ["passing-cut", "stone-skip", "pinwheel", "falling-petals"] {
            let mut game = cyclops_hall();
            let hero = &mut game.party[0];
            (hero.max_hp, hero.hp, hero.mp) = (9999, 9999, 99);
            hero.learnt[skill_index(id)] = 1;
            for _ in 0..400 {
                if game.battle.as_ref().is_some_and(|b| b.commanding()) {
                    break;
                }
                game.update(Buttons {
                    up: game.battle.is_none(),
                    ..Buttons::default()
                });
            }
            let foes = game.battle.as_ref().unwrap().enemy_count();
            for e in 0..foes {
                game.battle.as_mut().unwrap().set_enemy_hp(e, 999);
            }
            // Skill, the technique, then whichever monster it reaches most.
            for button in [down, A, A] {
                press(&mut game, button);
            }
            let aimed = |game: &Game| game.battle.as_ref().unwrap().aimed_now(&game.party);
            let most = (0..foes).map(|_| {
                let now = aimed(&game);
                press(&mut game, right);
                now
            });
            let most = most.max_by_key(|m| m.count_ones()).unwrap();
            assert!(most.count_ones() >= 2, "{id} reaches one at most");
            while aimed(&game) != most {
                press(&mut game, right);
            }
            press(&mut game, A);
            for _ in 0..150 {
                game.update(Buttons::default());
            }
            let battle = game.battle.as_ref().unwrap();
            for e in 0..foes {
                let hurt = battle.enemy_hp(e) < 999;
                assert_eq!(hurt, most & 1 << e != 0, "{id}: monster {e}");
            }
        }
    }

    /// A double technique: in the Skill list of either while one knows the
    /// technique and the other the spell; both pay their MP, the other's
    /// next turn waits too, and the element counts on each foe hit.
    #[test]
    fn double_techs_take_both() {
        let mut game = cyclops_hall();
        let _ = game.party.push(crate::items::Stats::new(1));
        let (skip, ice, frost) = (
            skill_index("stone-skip"),
            skill_index("ice"),
            skill_index("frost-skip"),
        );
        for stats in game.party.iter_mut() {
            (stats.max_hp, stats.hp, stats.max_mp, stats.mp) = (9999, 9999, 50, 50);
        }
        let list = |game: &Game, m: usize| -> Vec<usize> {
            battle::skill_list(&game.party, m)
                .iter()
                .map(|&(s, ..)| s)
                .collect()
        };
        game.party[0].learnt[skip] = 1;
        assert!(!list(&game, 0).contains(&frost), "without the spell");
        game.party[1].learnt[ice] = 1;
        assert!(list(&game, 0).contains(&frost) && list(&game, 1).contains(&frost));
        game.party[1].mp = 1;
        assert!(
            !battle::affordable(&game.party, 0, (frost, None, None)),
            "Rin short"
        );
        game.party[1].mp = 50;
        for _ in 0..400 {
            if game.battle.as_ref().is_some_and(|b| b.commanding()) {
                break;
            }
            let up = game.battle.is_none();
            game.update(Buttons {
                up,
                ..Buttons::default()
            });
        }
        game.battle.as_mut().unwrap().set_sure_statuses(true);
        let foes = game.battle.as_ref().unwrap().enemy_count();
        for e in 0..foes {
            game.battle.as_mut().unwrap().set_enemy_hp(e, 999);
        }
        let Fighter::Party(m) = game.battle.as_ref().unwrap().turn_and_wait(0).0 else {
            panic!("a monster's turn");
        };
        let other = 1 - m;
        let press = |game: &mut Game, button: Buttons| {
            game.update(button);
            game.update(Buttons::default());
        };
        let (down, right) = (
            Buttons {
                down: true,
                ..Buttons::default()
            },
            Buttons {
                right: true,
                ..Buttons::default()
            },
        );
        // Skill, Frost Skip, then whichever monster it reaches most.
        press(&mut game, down);
        press(&mut game, A);
        let at = list(&game, m).iter().position(|&s| s == frost).unwrap();
        for _ in 0..at {
            press(&mut game, down);
        }
        press(&mut game, A);
        let aimed = |game: &Game| game.battle.as_ref().unwrap().aimed_now(&game.party);
        let most = (0..foes)
            .map(|_| {
                let now = aimed(&game);
                press(&mut game, right);
                now
            })
            .max_by_key(|m| m.count_ones())
            .unwrap();
        assert!(most.count_ones() >= 2, "reaches one at most");
        while aimed(&game) != most {
            press(&mut game, right);
        }
        let waited = game.battle.as_ref().unwrap().turn_and_wait(other).1;
        press(&mut game, A);
        let battle = game.battle.as_ref().unwrap();
        let held = battle.delay_of(other, &game.party) * u32::from(assets::SKILLS[frost].rank) / 3;
        assert_eq!(
            battle.turn_and_wait(other).1,
            waited + held,
            "the other's turn"
        );
        let ice_mp = assets::SKILLS[ice].mp;
        let skip_mp = assets::SKILLS[skip].mp;
        assert_eq!(
            (game.party[0].mp, game.party[1].mp),
            (50 - skip_mp, 50 - ice_mp)
        );
        for _ in 0..150 {
            game.update(Buttons::default());
        }
        let battle = game.battle.as_ref().unwrap();
        for e in 0..foes {
            let reached = most & 1 << e != 0;
            assert_eq!(battle.enemy_hp(e) < 999, reached, "monster {e}");
            let slowed = battle.status_of(e) == Some(crate::battle::Status::Slow);
            assert_eq!(slowed, reached && !battle.is_boss(e), "monster {e} slowed");
        }
    }

    /// A healing double, Leaf Wheel: aimed at the party, both pay, and
    /// after the shuriken's whirl round them everyone standing heals by
    /// its share of the partner's Care.
    #[test]
    fn leaf_wheel_heals_everyone() {
        let mut game = fight(0);
        let _ = game.party.push(crate::items::Stats::new(1));
        let (pinwheel, care, wheel) = (
            skill_index("pinwheel"),
            skill_index("heal"),
            skill_index("leaf-wheel"),
        );
        game.party[0].learnt[pinwheel] = 1;
        game.party[1].learnt[care] = 1;
        for stats in game.party.iter_mut() {
            (stats.max_hp, stats.hp, stats.max_mp, stats.mp) = (999, 100, 50, 50);
        }
        for _ in 0..200 {
            if game.battle.as_ref().unwrap().commanding() {
                break;
            }
            game.update(Buttons::default());
        }
        let Fighter::Party(m) = game.battle.as_ref().unwrap().turn_and_wait(0).0 else {
            panic!("a monster's turn");
        };
        let hp = skills::mend_hp(&game.party, m, wheel, None).unwrap();
        assert!(hp > 30, "{hp}");
        let list = battle::skill_list(&game.party, m);
        let at = list.iter().position(|&(s, ..)| s == wheel).expect("listed");
        let press = |game: &mut Game, button: Buttons| {
            game.update(button);
            game.update(Buttons::default());
        };
        let down = Buttons {
            down: true,
            ..Buttons::default()
        };
        press(&mut game, down);
        press(&mut game, A);
        for _ in 0..at {
            press(&mut game, down);
        }
        // Into the party, all of them at once.
        press(&mut game, A);
        press(&mut game, A);
        let mp = |s: &str| assets::SKILLS[skill_index(s)].mp;
        assert_eq!(
            (game.party[0].mp, game.party[1].mp),
            (50 - mp("pinwheel"), 50 - mp("heal"))
        );
        for _ in 0..80 {
            game.update(Buttons::default());
        }
        for stats in &game.party {
            assert!(stats.hp >= 100 + hp - 30, "{}: {}", stats.name, stats.hp);
        }
    }

    /// Ranks, as in Final Fantasy X: defending brings the next turn sooner
    /// than attacking; the turn column shows it while choosing, and it
    /// holds once chosen.
    #[test]
    fn ranks_set_the_next_turn() {
        let mut game = fight(0);
        for _ in 0..200 {
            if game.battle.as_ref().unwrap().commanding() {
                break;
            }
            game.update(Buttons::default());
        }
        let next = |game: &Game| {
            let order = game.battle.as_ref().unwrap().turn_order(&game.party);
            let mut hiro = order
                .iter()
                .skip(1)
                .filter(|&&(f, _)| f == Fighter::Party(0));
            hiro.next().map(|&(_, at)| at).unwrap()
        };
        let press = |game: &mut Game, button: Buttons| {
            game.update(button);
            game.update(Buttons::default());
        };
        let attack = next(&game);
        // Without spells: Attack, Defend, Use.
        press(
            &mut game,
            Buttons {
                down: true,
                ..Buttons::default()
            },
        );
        let defend = next(&game);
        assert!(defend < attack, "defending {defend}, attacking {attack}");
        assert_eq!(defend * 3, attack * 2, "not two thirds");
        // Confirming it, the same; B goes back to the commands.
        press(&mut game, A);
        assert_eq!(next(&game), defend, "not shown while confirming");
        press(&mut game, B);
        assert!(
            game.battle.as_ref().unwrap().commanding(),
            "B didn't go back"
        );
        press(&mut game, A);
        assert!(!game.battle.as_ref().unwrap().commanding());
        press(&mut game, A);
        assert_eq!(game.battle.as_ref().unwrap().message(), "", "said");
        assert_eq!(next(&game), defend, "not as shown");
    }

    #[test]
    fn faster_fighters_get_more_turns() {
        let mut game = Game::with_map(Map::new(arena(0)), Point::new(46, 46));
        let _ = game.party.push(Stats::new(1));
        game.update(Buttons::default());
        gather(&mut game);
        let order = game.battle.as_ref().unwrap().turn_order(&game.party);
        let count = |f: Fighter| order.iter().filter(|&&(o, _)| o == f).count();
        let (rin, hiro, slime) = (
            count(Fighter::Party(1)),
            count(Fighter::Party(0)),
            count(Fighter::Enemy(0)),
        );
        assert!(
            rin >= hiro && hiro > slime,
            "Rin {rin}, Hiro {hiro}, slime {slime}"
        );
        // Each with how long from now it comes, in order.
        assert_eq!(order[0].1, 0);
        assert!(order.windows(2).all(|pair| pair[0].1 <= pair[1].1));
    }

    /// Losing brings up the load screen; New Game starts over.
    #[test]
    fn losing_brings_up_the_load_screen() {
        let mut game = fight(3);
        game.party[0].hp = 1;
        for _ in 0..2000 {
            if game.battle.is_none() {
                break;
            }
            game.update(A);
            game.update(Buttons::default());
        }
        assert!(game.battle.is_none(), "battle didn't end");
        assert!(game.slots.is_some(), "no load screen");
        game.update(Buttons::default());
        game.update(A); // New Game
        assert!(game.slots.is_none());
        crate::tests::through_the_start(&mut game);
        assert_eq!(game.player.feet(), Game::new().player.feet());
        assert_eq!(game.party[0].hp, Stats::new(0).hp);
    }

    /// Plays turns with `inputs` on the party's, until `done`.
    fn fight_until(game: &mut Game, inputs: &[Buttons], done: impl Fn(&Game) -> bool) {
        for _ in 0..5000 {
            if done(game) {
                return;
            }
            if game.battle.as_ref().unwrap().commanding() {
                for &input in inputs {
                    game.update(input);
                    game.update(Buttons::default());
                }
            }
            game.update(Buttons::default());
        }
        panic!("never done");
    }

    /// Into battle with the bear, honey in the bag, and `cards` cards.
    fn bear_with_honey(cards: u8) -> Game {
        bear_with_honey_from(cards, Dir::Right)
    }

    /// The same, coming to it from its `side`.
    fn bear_with_honey_from(cards: u8, side: Dir) -> Game {
        let (from, walk) = match side {
            // From the bottom right, as far off as it reaches.
            Dir::Down => (
                Point::new(104, 120),
                Buttons {
                    up: true,
                    left: true,
                    ..Buttons::default()
                },
            ),
            _ => (
                Point::new(136, 76),
                Buttons {
                    left: true,
                    ..Buttons::default()
                },
            ),
        };
        let mut game = Game::with_map(Map::new(&assets::FOREST), from);
        let honey = item_index("honey");
        (game.inventory[honey], game.inventory[assets::CARD_CASE]) = (2, 1);
        game.cards.set(0, cards);
        game.party[0].hp = game.party[0].max_hp / 2;
        for _ in 0..100 {
            if game.battle.is_some() {
                break;
            }
            game.update(walk);
        }
        assert!(game.battle.is_some(), "the bear didn't come");
        game
    }

    /// Gives the bear the honey: down past the party to it.
    fn give_the_bear_honey(game: &mut Game) {
        let down = Buttons {
            down: true,
            ..Buttons::default()
        };
        let honey = item_index("honey");
        let had = game.inventory[honey];
        fight_until(game, &[UP, A, A, down, A], |game| game.battle.is_none());
        assert_eq!(game.inventory[honey], had - 1);
    }

    /// Honey for the bear in battle: for the party at first, as ever, but
    /// it can go to the bear: it takes it, the battle's over, and its
    /// card-game event has it sit down to a game of cards, then go in a
    /// puff of smoke; it doesn't attack meanwhile, nor as it goes.
    #[test]
    fn honey_for_the_bear() {
        let mut game = bear_with_honey(5);
        let honey = item_index("honey");
        // Use, the honey: the hero eats it.
        fight_until(&mut game, &[UP, A, A, A], |game| game.inventory[honey] == 1);
        assert!(game.battle.is_some());
        give_the_bear_honey(&mut game);
        // Long past the moment after a battle when nobody attacks, trying
        // to walk away: the player stays for it.
        let stood = game.player.feet();
        let away = Buttons {
            right: true,
            ..Buttons::default()
        };
        for _ in 0..4 * TICKS_PER_SECOND {
            game.update(away);
        }
        assert!(game.battle.is_none(), "it attacked");
        assert_eq!(game.player.feet(), stood, "walked away");
        assert!(said(&mut game, 30).contains("licks the honey"));
        assert!(game.duel.is_some(), "no game of cards");
        // The game over, the bear goes in a puff of smoke, without a fight.
        game.end_duel(duel::Outcome::Won(None));
        let mut puffed = false;
        for i in 0..4 * TICKS_PER_SECOND {
            if game.dialogue.is_some() && i % 20 == 0 {
                game.update(A);
            }
            game.update(Buttons::default());
            puffed |= !game.puffs.is_empty();
            assert!(game.battle.is_none(), "it attacked");
        }
        let bear = game.npcs.iter().find(|n| n.def.name == "bear").unwrap();
        assert!(bear.hidden && puffed, "didn't go");
    }

    /// Coming to the bear from below, a bit further off, it plays all the
    /// same.
    #[test]
    fn honey_for_the_bear_from_below() {
        let mut game = bear_with_honey_from(5, Dir::Down);
        give_the_bear_honey(&mut game);
        for _ in 0..5 {
            game.update(Buttons::default());
        }
        assert!(said(&mut game, 30).contains("licks the honey"));
        assert!(game.duel.is_some(), "no game of cards");
    }

    /// Without enough cards to play, the bear eats the honey and goes.
    #[test]
    fn honey_for_the_bear_without_cards() {
        let mut game = bear_with_honey(4);
        give_the_bear_honey(&mut game);
        for _ in 0..5 {
            game.update(Buttons::default());
        }
        assert!(said(&mut game, 30).contains("happy"));
        assert!(game.duel.is_none());
        let bear = game.npcs.iter().find(|n| n.def.name == "bear").unwrap();
        assert!(bear.hidden, "still there");
    }

    /// A scroll casts its spell at the monster chosen: its damage, whatever
    /// the defense. Backing out of choosing keeps it.
    #[test]
    fn scrolls_cast_spells() {
        let snake = assets::MONSTERS.iter().position(|m| m.name == "Snake");
        let mut game = Game::with_map(Map::new(arena(snake.unwrap() as u16)), Point::new(16, 46));
        let scroll = assets::ITEM_IDS
            .iter()
            .position(|&id| id == "fire-scroll")
            .unwrap();
        game.inventory[scroll] = 1;
        game.party[0].defense = 999;
        let right = Buttons {
            right: true,
            ..Buttons::default()
        };
        let up = Buttons {
            up: true,
            ..Buttons::default()
        };
        let b = Buttons {
            b: true,
            ..Buttons::default()
        };
        while game.battle.is_none() {
            game.update(right);
        }
        game.battle.as_mut().unwrap().set_enemy_hp(0, 200);
        let hp = game.battle.as_ref().unwrap().enemy_hp(0);
        // Use, the scroll, back out, the scroll again, at the snake.
        fight_until(&mut game, &[up, A, A, b, A, A], |game| {
            game.battle.as_ref().unwrap().enemy_hp(0) < hp
        });
        let crate::items::Effect::Spell(_, damage) = assets::ITEMS[scroll].effect else {
            panic!("not a spell");
        };
        assert_eq!(game.battle.as_ref().unwrap().enemy_hp(0), hp - damage);
        assert_eq!(game.inventory[scroll], 0, "the scroll wasn't used up");
    }

    /// In a battle in the arena with `monster`, the party hard to hurt,
    /// holding `scroll`, the monster sturdy enough to take it.
    fn scroll_fight(monster: &str, scroll: &str) -> (Game, usize) {
        let kind = assets::MONSTERS.iter().position(|m| m.name == monster);
        let mut game = Game::with_map(Map::new(arena(kind.unwrap() as u16)), Point::new(16, 46));
        let scroll = assets::ITEM_IDS.iter().position(|&i| i == scroll).unwrap();
        game.inventory[scroll] = 1;
        game.party[0].defense = 999;
        let right = Buttons {
            right: true,
            ..Buttons::default()
        };
        while game.battle.is_none() {
            game.update(right);
        }
        let battle = game.battle.as_mut().unwrap();
        battle.set_enemy_hp(0, 200);
        battle.set_sure_statuses(true);
        (game, scroll)
    }

    const UP: Buttons = Buttons {
        up: true,
        ..PRESS_NONE
    };
    pub(crate) const PRESS_NONE: Buttons = Buttons {
        up: false,
        down: false,
        left: false,
        right: false,
        center: false,
        a: false,
        b: false,
        x: false,
        y: false,
        repeat: false,
    };
    /// Down to Defend, then confirm it.
    const DEFEND: [Buttons; 3] = [
        Buttons {
            down: true,
            ..PRESS_NONE
        },
        A,
        A,
    ];

    fn skill_index(id: &str) -> usize {
        assets::SKILL_IDS.iter().position(|&s| s == id).unwrap()
    }

    /// The Pan Flute in battle, first of the items once a song's learnt.
    /// A song played right boosts everyone standing, half as much as a
    /// dish: a quarter more attack. B puts it away, back to the items. A
    /// note that begins no song loses the turn. The Lullaby puts the
    /// monster to sleep for its next turn.
    #[test]
    fn songs_in_battle() {
        let mut game = fight(monster_index("Slime"));
        let hero = &mut game.party[0];
        (hero.max_hp, hero.hp, hero.defense) = (9999, 9999, 999);
        game.inventory[assets::PAN_FLUTE] = 1;
        let song = |id: &str| (assets::SONGS.iter().position(|s| s.event.ends_with(id))).unwrap();
        let (joy, lullaby) = (song(":joy"), song(":lullaby"));
        game.flags[usize::from(assets::SONGS[joy].flag)] = true;
        let battle = game.battle.as_mut().unwrap();
        battle.flute = true;
        battle.set_enemy_hp(0, 9999);
        let up = Buttons {
            up: true,
            ..PRESS_NONE
        };
        // Use, the last command; the flute, first of the items.
        let flute = |game: &mut Game| {
            fight_until(game, &[], |game| game.battle.as_ref().unwrap().commanding());
            press_all(game, &[up]);
            press_all(game, &[A]);
            press_all(game, &[A]);
            assert!(game.flute.is_some(), "no flute");
        };
        let note = |n: u8| {
            let mut b = PRESS_NONE;
            *[
                &mut b.down,
                &mut b.left,
                &mut b.right,
                &mut b.up,
                &mut b.a,
                &mut b.x,
                &mut b.y,
            ][usize::from(n)] = true;
            b
        };
        let play = |game: &mut Game, notes: &[u8]| {
            for &n in notes {
                press_all(game, &[note(n)]);
            }
            for _ in 0..2000 {
                if game.flute.is_none() {
                    return;
                }
                game.update(PRESS_NONE);
            }
            panic!("the flute's still up");
        };
        let attack = game.battle.as_ref().unwrap().attack_now(0, &game.party);
        flute(&mut game);
        play(&mut game, assets::SONGS[joy].notes);
        let battle = game.battle.as_ref().unwrap();
        assert_eq!(battle.boost(0), Some(items::Boost::Power));
        assert_eq!(battle.attack_now(0, &game.party), attack + attack / 4);
        // Put away unplayed: back to the items, the turn still theirs.
        flute(&mut game);
        press_all(&mut game, &[B]);
        assert!(game.flute.is_none() && game.battle.as_ref().unwrap().in_items());
        // A wrong note: the turn's gone.
        press_all(&mut game, &[A]);
        assert!(game.flute.is_some(), "no flute");
        play(&mut game, &[0]);
        let battle = game.battle.as_ref().unwrap();
        assert!(
            !battle.in_items() && !battle.commanding(),
            "the turn's still theirs"
        );
        // The Lullaby, first of the two songs: the slime asleep, its turn
        // lost.
        game.flags[usize::from(assets::SONGS[lullaby].flag)] = true;
        flute(&mut game);
        press_all(&mut game, &[A]);
        play(&mut game, assets::SONGS[lullaby].notes);
        let asleep = Some(battle::Status::Sleep);
        assert_eq!(game.battle.as_ref().unwrap().status_of(0), asleep);
        let hp = game.party[0].hp;
        fight_until(&mut game, &DEFEND, |game| {
            game.battle.as_ref().unwrap().status_of(0).is_none()
        });
        fight_until(&mut game, &[], |game| {
            game.battle.as_ref().unwrap().commanding()
        });
        assert_eq!(game.party[0].hp, hp, "struck in its sleep");
    }

    /// Once Scan★'s look is all in, for a second, it shows what a monster
    /// would take: one of them, the same each time in the fight; none
    /// for monsters that take nothing.
    #[test]
    fn scan_star_shows_what_a_monster_would_take() {
        let star = skill_index("scan-star");
        let hint = |monster: &str| {
            let mut game = fight(monster_index(monster));
            let hero = &mut game.party[0];
            (hero.learnt[skill_index("scan")], hero.mp, hero.max_mp) = (2, 50, 50);
            (hero.hp, hero.max_hp) = (9999, 9999);
            let at = battle::skill_list(&game.party, 0)
                .iter()
                .position(|&(s, ..)| s == star);
            let down = Buttons {
                down: true,
                ..PRESS_NONE
            };
            let mut choose: std::vec::Vec<Buttons> = vec![down, A];
            choose.extend(std::iter::repeat_n(down, at.unwrap()));
            choose.push(A);
            fight_until(&mut game, &choose, |game| game.scan_hint.is_some());
            let shown = game.battle.as_ref().and_then(|b| b.hint());
            for _ in 0..HINT_TICKS {
                game.update(PRESS_NONE);
            }
            assert!(game.scan_hint.is_none(), "shown for more than a second");
            shown
        };
        let racoon = &assets::MONSTERS[usize::from(monster_index("Racoon"))];
        let (npc, item) = hint("Racoon").expect("nothing shown");
        assert_eq!(npc, 0);
        assert!(racoon.items.iter().any(|&(i, _)| usize::from(i) == item));
        assert_eq!(hint("Slime"), None);
    }

    /// Kagemaru's weak point is there unseen till Scan★: held, it shows,
    /// in colour, to be struck, a blow to it hurting him five times over;
    /// it takes MP each of its holder's turns, and chosen again lets go.
    #[test]
    fn scan_star_shows_a_weak_point() {
        let mut game = fight(monster_index("Kagemaru"));
        let (scan, star, fire) = (
            skill_index("scan"),
            skill_index("scan-star"),
            skill_index("fire"),
        );
        let hero = &mut game.party[0];
        (hero.learnt[scan], hero.learnt[fire], hero.mp, hero.max_mp) = (2, 1, 50, 50);
        (hero.hp, hero.max_hp, hero.attack) = (9999, 9999, 30);
        fn battle(game: &Game) -> &battle::Battle {
            game.battle.as_ref().unwrap()
        }
        let seen = |game: &Game| battle(game).look(Fighter::Enemy(1), &game.party).visible;
        let held = |game: &Game| game.scan_centre().is_some();
        assert_eq!(game.npcs.len(), 2, "no weak point came");
        assert!(!seen(&game), "the weak point seen without Scan★");
        let down = Buttons {
            down: true,
            ..PRESS_NONE
        };
        let right = Buttons {
            right: true,
            ..PRESS_NONE
        };
        let at = battle::skill_list(&game.party, 0)
            .iter()
            .position(|&(s, ..)| s == star);
        let mut choose: std::vec::Vec<Buttons> = vec![down, A];
        choose.extend(std::iter::repeat_n(down, at.expect("no Scan★ in battle")));
        choose.push(A);
        fight_until(&mut game, &choose, |game| game.party[0].mp < 50);
        assert!(seen(&game), "not seen with Scan★");
        assert!(game.scan_centre().is_some(), "no Scan★ look");
        // Struck: Kagemaru hurt five times what it took.
        let boss = battle(&game).enemy_hp(0);
        fight_until(&mut game, &[A, right, A], |game| {
            game.battle.as_ref().is_some_and(|b| b.enemy_hp(0) < boss)
        });
        let hit = boss - battle(&game).enemy_hp(0);
        assert!(hit >= 5 && hit.is_multiple_of(5), "{hit}");
        assert_eq!(
            battle(&game).enemy_hp(1),
            assets::MONSTERS[usize::from(monster_index("Weak Point"))].hp - hit / 5
        );
        // A spell passes on too.
        let (boss, weak) = (battle(&game).enemy_hp(0), battle(&game).enemy_hp(1));
        let at = battle::skill_list(&game.party, 0)
            .iter()
            .position(|&(s, ..)| s == fire);
        let mut cast: std::vec::Vec<Buttons> = vec![down, A];
        cast.extend(std::iter::repeat_n(down, at.expect("no Fire")));
        cast.extend([A, right, A]);
        fight_until(&mut game, &cast, |game| battle(game).enemy_hp(1) < weak);
        let taken = weak - battle(&game).enemy_hp(1);
        assert!(
            battle(&game).enemy_hp(0) <= boss - 5 * taken,
            "the spell not passed on"
        );
        // Chosen again, let go.
        fight_until(&mut game, &choose, |game| !held(game));
        assert!(!seen(&game), "seen, let go");
        // MP each of the holder's turns: out of it, it fades, unless a
        // blow made them let go first.
        game.party[0].mp = 50;
        fight_until(&mut game, &choose, held);
        game.party[0].mp = 1;
        fight_until(&mut game, &[], |game| !held(game));
        let lost = battle(&game).message().contains("loses focus");
        assert!(game.party[0].mp == 0 || lost, "no MP for holding it");
        // Kagemaru gone, his weak point goes with him.
        game.battle.as_mut().unwrap().set_enemy_hp(0, 1);
        fight_until(&mut game, &[A, A], |game| {
            game.battle
                .as_ref()
                .is_none_or(|b| b.enemy_hp(0) == 0 && b.enemy_hp(1) == 0)
        });
        assert!(game.battle.is_some(), "over before his weak point went");
        assert!(game.npcs[1].hidden, "his weak point still there");
    }

    /// A learnt spell from the Skill command, second of four: its MP, its
    /// damage, no scroll used up, the caster's arms up till it's done; it
    /// leans them towards its element.
    #[test]
    fn casting_a_learnt_spell() {
        let mut game = fight(0);
        let fire = skill_index("fire");
        game.party[0].learnt[fire] = 1;
        let mp = game.party[0].mp;
        let down = Buttons {
            down: true,
            ..PRESS_NONE
        };
        let hp = |game: &Game| game.battle.as_ref().map_or(0, |b| b.enemy_hp(0));
        let before = hp(&game);
        fight_until(&mut game, &[down, A, A, A], |game| game.party[0].mp < mp);
        // Arms up till it's done.
        let pose = |game: &Game| {
            (game.battle.as_ref().unwrap())
                .look(Fighter::Party(0), &game.party)
                .pose
        };
        assert_eq!(pose(&game), Pose::Cheer);
        for _ in 0..60 {
            game.update(Buttons::default());
        }
        assert_eq!(pose(&game), Pose::Stand, "still casting");
        assert_eq!(game.party[0].mp, mp - assets::SKILLS[fire].mp);
        assert!(hp(&game) < before, "the spell didn't land");
        // A little more at home in fire, a little less in ice.
        assert_eq!(game.party[0].affinity[..2], [11, -11]);
    }

    /// Won, the party cheers a moment and walks off; what it brought comes
    /// in notes at the top, learning in one that lingers, the scroll
    /// crumbling said with it.
    #[test]
    fn winning_ends_in_notes() {
        let mut game = fight(0);
        let (fury, scroll) = (skill_index("fury"), item_index("fury-scroll"));
        let hero = &mut game.party[0];
        hero.gear[Slot::Weapon as usize] = Some(item_index("bo-staff") as u16);
        let mut bag = [0; assets::ITEM_COUNT];
        bag[scroll] = 1;
        hero.socket(&mut bag, 0, Some(scroll));
        hero.scrolls[0].as_mut().unwrap().ap = (hero.needed(fury) - 1) as u16;
        hero.attack = 999;
        game.battle.as_mut().unwrap().set_steady(true);
        fight_until(&mut game, &[A, A], |game| {
            game.battle.as_ref().is_none_or(|b| b.result().is_some())
        });
        // Nothing pressed: the cheer's over in a moment.
        for _ in 0..TICKS_PER_SECOND + 2 {
            game.update(Buttons::default());
        }
        assert!(game.battle.is_none(), "still in the battle");
        // Holding a way cuts it short, walking off right away.
        let mut walked = fight(0);
        walked.party[0].attack = 999;
        walked.battle.as_mut().unwrap().set_steady(true);
        fight_until(&mut walked, &[A, A], |game| {
            game.battle.as_ref().is_none_or(|b| b.result().is_some())
        });
        let up = Buttons {
            up: true,
            ..PRESS_NONE
        };
        walked.update(up);
        assert!(walked.battle.is_none(), "cheering on");
        let at = walked.player.pos;
        walked.update(up);
        assert_ne!(walked.player.pos, at, "not walking off");
        let lines: Vec<(&str, bool)> = (game.notes.iter())
            .map(|n| match n {
                Note::Line(text, long, _) => (text.as_str(), *long),
                Note::Got(..) => ("a note of its own", false),
            })
            .collect();
        assert_eq!(lines.len(), 2, "{lines:?}");
        assert!(lines[0].0.starts_with("Got ") && !lines[0].1);
        let learnt = "Hero learnt Fury! ATK +3 The scroll crumbles away.";
        assert_eq!(lines[1], (learnt, true));
        // The spoils go first, the learning lingers.
        let width = game.view.get().width;
        for _ in 0..game.notes.front().unwrap().ticks(width) {
            game.update(Buttons::default());
        }
        assert!(matches!(game.notes.front(), Some(Note::Line(_, true, _))));
        assert!(game.notes.front().unwrap().ticks(width) >= LONG_NOTE_TICKS);
    }

    /// Winning teaches the scrolls in the party's weapons the monsters'
    /// AP; one that's had enough is learnt, and crumbles.
    #[test]
    fn battles_teach_scrolls() {
        let mut game = fight(0);
        let (fury, scroll) = (skill_index("fury"), item_index("fury-scroll"));
        let hero = &mut game.party[0];
        hero.gear[Slot::Weapon as usize] = Some(item_index("bo-staff") as u16);
        let mut bag = [0; assets::ITEM_COUNT];
        bag[scroll] = 1;
        hero.socket(&mut bag, 0, Some(scroll));
        let ap = assets::MONSTERS[0].ap;
        hero.scrolls[0].as_mut().unwrap().ap = (hero.needed(fury) - 1) as u16;
        let attack = hero.attack;
        let mut said = std::string::String::new();
        for _ in 0..2000 {
            let Some(battle) = &game.battle else {
                break;
            };
            said += battle.message();
            said += &battle.result().unwrap_or_default();
            game.update(A);
            game.update(Buttons::default());
        }
        assert!(ap > 0 && said.contains(&format!("{ap} AP")), "{said}");
        assert!(said.contains("Hero learnt Fury! ATK +3"), "{said}");
        assert!(said.contains("crumbles"), "{said}");
        let hero = &game.party[0];
        assert_eq!((hero.learnt[fury], hero.scrolls[0]), (1, None));
        assert!(hero.attack > attack);
    }

    /// A bad scroll in the Lotus Charm is purified by all of a battle's AP
    /// (no share with the weapon's): once it's had enough, the clean
    /// scroll's in the bag, said so, and the charm's empty, its penalty
    /// gone.
    #[test]
    fn battles_purify_the_charm() {
        let mut game = fight(0);
        let (charm, sloth, haste) = (
            item_index("lotus-charm"),
            item_index("sloth-scroll"),
            item_index("haste-scroll"),
        );
        let scroll = item_index("fury-scroll");
        let hero = &mut game.party[0];
        hero.gear[Slot::Weapon as usize] = Some(item_index("bo-staff") as u16);
        hero.gear[Slot::Accessory as usize] = Some(charm as u16);
        let speed = hero.get(Stat::Speed);
        let mut bag = [0; assets::ITEM_COUNT];
        (bag[sloth], bag[scroll]) = (1, 1);
        hero.socket(&mut bag, 0, Some(scroll));
        hero.purify(&mut bag, Some(sloth));
        assert_eq!(hero.get(Stat::Speed), speed - 3, "its penalty meanwhile");
        let ap = u32::from(assets::MONSTERS[0].ap);
        let needed = skills::purify_needed(sloth);
        hero.charm.as_mut().unwrap().ap = (needed - ap) as u16;
        let fury_ap = hero.scrolls[0].unwrap().ap;
        let mut said = std::string::String::new();
        for _ in 0..2000 {
            let Some(battle) = &game.battle else {
                break;
            };
            said += &battle.result().unwrap_or_default();
            game.update(A);
            game.update(Buttons::default());
        }
        assert!(
            said.contains("Sloth Scroll purified into Haste Scroll!"),
            "{said}"
        );
        let hero = &game.party[0];
        assert_eq!((hero.charm, game.inventory[haste]), (None, 1));
        assert_eq!(hero.get(Stat::Speed), speed);
        // The weapon's scroll had its share as if alone.
        assert_eq!(u32::from(hero.scrolls[0].unwrap().ap - fury_ap), ap);
    }

    /// Casts the scroll at the monster, then waits for it to land.
    fn cast(game: &mut Game, scroll: usize) {
        fight_until(game, &[UP, A, A, A], |game| game.inventory[scroll] == 0);
        fight_until(game, &DEFEND, |game| {
            game.battle.as_ref().unwrap().casting().is_none()
        });
        for _ in 0..30 {
            game.update(Buttons::default());
        }
    }

    /// A scroll of a spell known already, in the weapon, masters it: what
    /// its casts take off foes counts, no more than they had (more for an
    /// overkill); once it's enough, after the battle, it's mastered and the
    /// scroll crumbles.
    #[test]
    fn casting_masters_a_spell() {
        let fire = skill_index("fire");
        let fight = |ap: u16, slots: usize| {
            let (mut game, scroll) = scroll_fight("Snake", "fire-scroll");
            game.inventory[scroll] = slots as u8;
            let hero = &mut game.party[0];
            hero.learnt[fire] = 1;
            (hero.mp, hero.max_mp) = (99, 99);
            hero.gear[crate::items::Slot::Weapon as usize] = Some(item_index("bo-staff") as u16);
            for n in 0..slots {
                hero.socket(&mut game.inventory, n, Some(scroll));
                hero.scrolls[n].as_mut().unwrap().ap = ap;
            }
            game.battle.as_mut().unwrap().set_enemy_hp(0, 10);
            let (mut said, mut overkill) = (std::string::String::new(), false);
            // Skill, Fire, at the snake.
            let fire_at_it = [DEFEND[0], A, A, A];
            for _ in 0..3000 {
                let Some(battle) = &game.battle else {
                    break;
                };
                said += &battle.result().unwrap_or_default();
                overkill |= battle.overkilled(0);
                if battle.commanding() {
                    for &input in &fire_at_it {
                        game.update(input);
                        game.update(Buttons::default());
                    }
                } else {
                    game.update(A);
                }
                game.update(Buttons::default());
            }
            (game, said, overkill)
        };
        let (game, said, overkill) = fight(0, 1);
        let hero = &game.party[0];
        // The snake's 10 HP left, more if Fire did enough of its max HP.
        let hp = if overkill {
            10 * battle::OVERKILL_BONUS / 100
        } else {
            10
        };
        assert_eq!(hero.mastering(0).map(|(_, p)| p.ap), Some(hp), "{said}");
        assert!(!said.contains("mastered"), "{said}");
        let needed = assets::SKILLS[fire].master.unwrap().points();
        let (game, said, _) = fight(needed - 5, 1);
        let hero = &game.party[0];
        assert!(said.contains("Hero mastered Fire!"), "{said}");
        assert!(said.contains("The scroll crumbles away."), "{said}");
        assert_eq!((hero.learnt[fire], hero.scrolls[0]), (2, None));
        // Two of them, together: both used up.
        let (game, said, _) = fight(needed / 2 - 3, 2);
        assert!(said.contains("Both scrolls crumble away."), "{said}");
        assert_eq!(game.party[0].scrolls, [None; crate::skills::MAX_SLOTS]);
    }

    /// Mastered beside its plain one: Fire round the foe aimed at, every
    /// one there hit; Care healing everyone.
    #[test]
    fn mastered_spells_reach_more() {
        let mut game = cyclops_hall();
        let _ = game.party.push(Stats::new(1));
        let (fire, care) = (skill_index("fire"), skill_index("heal"));
        for stats in game.party.iter_mut() {
            (stats.max_hp, stats.hp, stats.max_mp, stats.mp) = (9999, 9999, 99, 99);
        }
        game.party[0].learnt[fire] = 2;
        game.party[1].learnt[care] = 2;
        for _ in 0..400 {
            if game.battle.as_ref().is_some_and(|b| b.commanding()) {
                break;
            }
            let up = game.battle.is_none();
            game.update(Buttons {
                up,
                ..Buttons::default()
            });
        }
        let foes = game.battle.as_ref().unwrap().enemy_count();
        for e in 0..foes {
            game.battle.as_mut().unwrap().set_enemy_hp(e, 999);
        }
        let press = |game: &mut Game, button: Buttons| {
            game.update(button);
            game.update(Buttons::default());
        };
        let down = Buttons {
            down: true,
            ..Buttons::default()
        };
        let right = Buttons {
            right: true,
            ..Buttons::default()
        };
        let mut done = [false; 2];
        for _ in 0..6 {
            if done == [true; 2] {
                break;
            }
            let battle = game.battle.as_ref().unwrap();
            let Fighter::Party(m) = battle.turn_and_wait(0).0 else {
                panic!("a monster's turn");
            };
            done[m] = true;
            let star = skill_index(if m == 0 { "fire*" } else { "heal*" });
            let list: Vec<usize> = battle::skill_list(&game.party, m)
                .iter()
                .map(|&(s, ..)| s)
                .collect();
            let at = list
                .iter()
                .position(|&s| s == star)
                .expect("no starred one");
            press(&mut game, down);
            press(&mut game, A);
            for _ in 0..at {
                press(&mut game, down);
            }
            if m == 1 {
                // Everyone, hurt.
                game.party[0].hp = 100;
                game.party[1].hp = 200;
                press(&mut game, A);
                press(&mut game, A);
                for _ in 0..60 {
                    game.update(Buttons::default());
                }
                assert!(
                    game.party[0].hp > 100 && game.party[1].hp > 200,
                    "not everyone healed"
                );
            } else {
                press(&mut game, A);
                let aimed = |game: &Game| game.battle.as_ref().unwrap().aimed_now(&game.party);
                let most = (0..foes)
                    .map(|_| {
                        let now = aimed(&game);
                        press(&mut game, right);
                        now
                    })
                    .max_by_key(|m| m.count_ones())
                    .unwrap();
                assert!(most.count_ones() >= 2, "reaches one at most");
                while aimed(&game) != most {
                    press(&mut game, right);
                }
                press(&mut game, A);
                for _ in 0..80 {
                    game.update(Buttons::default());
                }
                // The Cyclops is immune to fire: no telling if it was hit.
                let battle = game.battle.as_ref().unwrap();
                for e in (0..foes).filter(|&e| battle.enemy_name(e) != "Cyclops") {
                    assert_eq!(battle.enemy_hp(e) < 999, most & 1 << e != 0, "monster {e}");
                }
            }
            for _ in 0..400 {
                if game.battle.as_ref().unwrap().commanding() {
                    break;
                }
                game.update(Buttons::default());
            }
        }
        assert_eq!(done, [true; 2], "both didn't get a turn");
    }

    /// A strike lands as often as the striker's luck in a hundred of the
    /// target's, within MIN_HIT and MAX_HIT.
    #[test]
    fn luck_decides_what_lands() {
        let (mut game, _) = scroll_fight("Snake", "rock-scroll");
        let battle = game.battle.as_mut().unwrap();
        battle.set_steady(false);
        let (you, it) = (battle::Fighter::Party(0), battle::Fighter::Enemy(0));
        let lands = |battle: &mut battle::Battle, who, target| {
            (0..1000)
                .filter(|_| battle.lands(who, target, &game.party))
                .count()
        };
        let near = |n: usize, chance: u32| n.abs_diff(chance as usize * 10) < 50;
        // As lucky: as likely as can be.
        assert!(near(lands(battle, you, it), battle::MAX_HIT));
        let lucky = Box::leak(Box::new(crate::battle::MonsterDef {
            luck: 40,
            ..assets::MONSTERS[0]
        }));
        battle.set_def(0, lucky);
        // Four times luckier: hard to hit, and it hardly misses.
        assert!(near(lands(battle, you, it), battle::MIN_HIT));
        assert!(near(lands(battle, it, you), battle::MAX_HIT));
    }

    /// Monsters' HP at the start and spells' damage vary by SPREAD in a
    /// hundred, either way.
    #[test]
    fn hp_and_damage_vary_a_little() {
        let (mut game, _) = scroll_fight("Snake", "rock-scroll");
        let battle = game.battle.as_mut().unwrap();
        battle.set_steady(false);
        let spread: Vec<u16> = (0..1000).map(|_| battle.spread(100)).collect();
        let (low, high) = (100 - battle::SPREAD as u16, 100 + battle::SPREAD as u16);
        assert!(spread.iter().all(|n| (low..=high).contains(n)));
        assert!(spread.contains(&low) && spread.contains(&high));
        assert_eq!(battle.spread(1), 1, "at least 1");
    }

    /// A spell's status sticks only now and then, more often when its
    /// caster has mastered it.
    #[test]
    fn statuses_stick_now_and_then() {
        let (mut game, _) = scroll_fight("Snake", "rock-scroll");
        let battle = game.battle.as_mut().unwrap();
        // The sure statuses of a scroll fight aside.
        battle.set_sure_statuses(false);
        let mut sticks = |mastered| (0..1000).filter(|_| battle.status_sticks(mastered)).count();
        let (plain, mastered) = (sticks(false), sticks(true));
        let near = |n: usize, chance: u32| n.abs_diff(chance as usize * 10) < 60;
        assert!(near(plain, battle::STATUS_CHANCE), "{plain} in 1000");
        assert!(
            near(mastered, battle::STATUS_CHANCE_MASTERED),
            "{mastered} in 1000"
        );
    }

    /// A rock scroll stuns: the monster loses its next turn, then it's
    /// over.
    #[test]
    fn a_rock_scroll_stuns() {
        let (mut game, scroll) = scroll_fight("Snake", "rock-scroll");
        cast(&mut game, scroll);
        let status = |game: &Game| game.battle.as_ref().unwrap().status_of(0);
        assert_eq!(status(&game), Some(battle::Status::Stun));
        let hp = game.party[0].hp;
        fight_until(&mut game, &DEFEND, |game| status(game).is_none());
        assert_eq!(game.party[0].hp, hp, "hit while stunned");
    }

    /// Elements: what a monster is immune to does nothing, what it absorbs
    /// heals it, and no status sticks then, nor to a boss.
    #[test]
    fn elements_and_statuses() {
        // The Flam absorbs fire.
        let (mut game, scroll) = scroll_fight("Flam", "fire-scroll");
        game.battle.as_mut().unwrap().set_enemy_hp(0, 10);
        cast(&mut game, scroll);
        let battle = game.battle.as_ref().unwrap();
        assert!(battle.enemy_hp(0) > 10, "not healed");
        assert_eq!(battle.status_of(0), None);
        // The Skull is immune to ice, so fire does it twice the damage.
        let (mut game, scroll) = scroll_fight("Skull", "ice-scroll");
        let hp = game.battle.as_ref().unwrap().enemy_hp(0);
        cast(&mut game, scroll);
        assert_eq!(game.battle.as_ref().unwrap().enemy_hp(0), hp);
        let (mut game, scroll) = scroll_fight("Skull", "fire-scroll");
        game.battle.as_mut().unwrap().set_enemy_hp(0, 200);
        cast(&mut game, scroll);
        let battle = game.battle.as_ref().unwrap();
        assert_eq!(battle.enemy_hp(0), 200 - 100);
        assert_eq!(battle.status_of(0), Some(battle::Status::Burn));
        // Burning, a tenth of its HP at each of its turns.
        let hp = |game: &Game| game.battle.as_ref().unwrap().enemy_hp(0);
        fight_until(&mut game, &DEFEND, |game| hp(game) < 100);
        assert_eq!(hp(&game), 100 - 6);
        // Slime3 absorbs ice: fire, three times. A boss: no status.
        let (mut game, scroll) = scroll_fight("Slime3", "fire-scroll");
        let hp = game.battle.as_ref().unwrap().enemy_hp(0);
        cast(&mut game, scroll);
        let battle = game.battle.as_ref().unwrap();
        assert_eq!(battle.enemy_hp(0), hp - 150);
        assert_eq!(battle.status_of(0), None, "a status on a boss");
    }

    /// A monster can use a scroll on the party: its spell, and which it
    /// is, shown.
    #[test]
    fn monsters_cast_scrolls() {
        let (mut game, _) = scroll_fight("Snake", "rock-scroll");
        let rock = assets::ITEM_IDS
            .iter()
            .position(|&i| i == "rock-scroll")
            .unwrap() as u16;
        let ops: &'static [crate::npc::Op] =
            Box::leak(Box::new([crate::npc::Op::Cast(rock), crate::npc::Op::End]));
        let caster = Box::leak(Box::new(crate::battle::MonsterDef {
            ops,
            turn: Some(0),
            ..assets::MONSTERS[0]
        }));
        game.battle.as_mut().unwrap().set_def(0, caster);
        let hp = game.party[0].hp;
        fight_until(&mut game, &DEFEND, |game| {
            game.battle.as_ref().unwrap().casting().is_some()
        });
        assert_eq!(
            game.battle.as_ref().unwrap().casting(),
            Some(usize::from(rock))
        );
        fight_until(&mut game, &DEFEND, |game| game.party[0].hp < hp);
        assert_eq!(game.party[0].hp, hp.saturating_sub(55));
    }

    /// Something that heals all, in battle: no one to choose, everyone
    /// gets it.
    #[test]
    fn heal_all_in_battle() {
        let mut game = Game::with_map(Map::new(arena(0)), Point::new(16, 46));
        let _ = game.party.push(Stats::new(1));
        let medipack = assets::ITEMS
            .iter()
            .position(|item| matches!(item.effect, crate::items::Effect::HealAll(_)))
            .unwrap();
        game.inventory[medipack] = 1;
        for stats in &mut game.party {
            (stats.hp, stats.defense) = (1, 999);
        }
        let right = Buttons {
            right: true,
            ..Buttons::default()
        };
        let up = Buttons {
            up: true,
            ..Buttons::default()
        };
        while game.battle.is_none() {
            game.update(right);
        }
        // Use, the roast meat: everyone pointed at, nothing yet; back to
        // the picker; the roast meat again, confirmed.
        let b = Buttons {
            b: true,
            ..Buttons::default()
        };
        fight_until(&mut game, &[up, A, A], |game| {
            game.battle.as_ref().unwrap().choosing_item()
        });
        let hp = |game: &Game| game.party.iter().map(|s| s.hp).collect::<Vec<_>>();
        let before = hp(&game);
        for _ in 0..30 {
            game.update(Buttons::default());
        }
        assert_eq!(hp(&game), before, "healed unconfirmed");
        for input in [b, A, A] {
            game.update(input);
            game.update(Buttons::default());
        }
        fight_until(&mut game, &[up, A, A, A], |game| {
            game.party.iter().all(|s| s.hp > 1)
        });
        assert_eq!(game.inventory[medipack], 0);
    }

    /// MP back in battle rises over the head in blue, as in Chrono
    /// Trigger: a number of its own, not healing's green.
    #[test]
    fn mp_back_in_battle_shows_blue() {
        let water = item_index("spring-water");
        let mut game = Game::with_map(Map::new(arena(0)), Point::new(16, 46));
        let hero = &mut game.party[0];
        (hero.max_hp, hero.hp, hero.defense) = (999, 999, 999);
        (hero.max_mp, hero.mp) = (50, 1);
        game.inventory[water] = 1;
        while game.battle.is_none() {
            game.update(Buttons {
                right: true,
                ..Buttons::default()
            });
        }
        fight_until(&mut game, &[UP, A, A, A], |game| game.inventory[water] == 0);
        let [hp, _, mp, _] = game.battle.as_ref().unwrap().numbers();
        assert_eq!((hp, mp), (vec![], vec![10]));
        assert_eq!(game.party[0].mp, 11);
    }

    /// Sap, an ice spell, takes MP from whoever in the party has most, no
    /// more than they have, the number white with "MP".
    #[test]
    fn sap_takes_mp() {
        let (mut game, _) = scroll_fight("Snake", "rock-scroll");
        let _ = game.party.push(Stats::new(1));
        let ops: &'static [crate::npc::Op] =
            Box::leak(Box::new([crate::npc::Op::Sap(3), crate::npc::Op::End]));
        let sapper = Box::leak(Box::new(crate::battle::MonsterDef {
            ops,
            turn: Some(0),
            ..assets::MONSTERS[0]
        }));
        game.battle.as_mut().unwrap().set_def(0, sapper);
        for stats in game.party.iter_mut() {
            (stats.max_hp, stats.hp, stats.defense) = (999, 999, 999);
        }
        (game.party[0].mp, game.party[1].mp) = (2, 10);
        fight_until(&mut game, &DEFEND, |game| game.party[1].mp < 10);
        assert_eq!((game.party[0].mp, game.party[1].mp), (2, 7));
        (game.party[0].mp, game.party[1].mp) = (2, 1);
        fight_until(&mut game, &DEFEND, |game| game.party[0].mp < 2);
        assert_eq!((game.party[0].mp, game.party[1].mp), (0, 1));
        let [hp, _, _, lost] = game.battle.as_ref().unwrap().numbers();
        assert!(hp.is_empty() && lost.ends_with(&[2]), "{lost:?}");
    }

    /// A dish only heals outside battle; in battle it's eaten for its
    /// boost even at full HP. Haste brings turns twice as often, Regen
    /// heals at each turn, and a boost wears off after a few turns.
    #[test]
    fn dishes_boost_in_battle() {
        let item = |id: &str| assets::ITEM_IDS.iter().position(|&i| i == id).unwrap();
        let (sushi, stew) = (item("sushi"), item("veggie-stew"));
        let mut game = crate::npc_tests::open_ground();
        game.inventory[sushi] = 1;
        game.party[0].hp = game.party[0].max_hp;
        let said = game.party[0].use_item(&mut game.inventory, sushi);
        assert_eq!((said.as_str(), game.inventory[sushi]), ("HP is full.", 1));

        let mut game = Game::with_map(Map::new(arena(0)), Point::new(16, 46));
        let hero = &mut game.party[0];
        (hero.max_hp, hero.hp, hero.defense) = (999, 999, 999);
        game.inventory[sushi] = 1;
        let right = Buttons {
            right: true,
            ..Buttons::default()
        };
        let up = Buttons {
            up: true,
            ..Buttons::default()
        };
        while game.battle.is_none() {
            game.update(right);
        }
        let delay = game.battle.as_ref().unwrap().delay_of(0, &game.party);
        let boost = |game: &Game| game.battle.as_ref().unwrap().boost(0);
        fight_until(&mut game, &[up, A, A, A], |game| boost(game).is_some());
        assert_eq!(boost(&game), Some(items::Boost::Haste));
        assert_eq!(game.inventory[sushi], 0, "not eaten");
        // At full HP, the 80 it gives still shows.
        assert!(game.battle.as_ref().unwrap().numbers()[0].contains(&80));
        let battle = game.battle.as_ref().unwrap();
        assert_eq!(battle.delay_of(0, &game.party), delay / 2);
        assert!(battle.message().contains("Haste"), "{}", battle.message());
        fight_until(&mut game, &DEFEND, |game| boost(game).is_none());
        // Regen: a tenth back at the next turn.
        game.inventory[stew] = 1;
        game.party[0].hp = 500;
        fight_until(&mut game, &[up, A, A, A], |game| boost(game).is_some());
        let fed = game.party[0].hp;
        assert!(fed >= 590, "{fed}");
        fight_until(&mut game, &[], |game| {
            !game.battle.as_ref().unwrap().commanding()
        });
        fight_until(&mut game, &[], |game| {
            game.battle.as_ref().unwrap().commanding()
        });
        assert!(
            game.party[0].hp >= fed + 90,
            "{} after {fed}",
            game.party[0].hp
        );
    }

    /// A golden dish eaten in battle: the stat for good, and the turn.
    #[test]
    fn golden_dishes_in_battle() {
        let sushi = assets::ITEM_IDS
            .iter()
            .position(|&i| i == "gold-sushi")
            .unwrap();
        let mut game = Game::with_map(Map::new(arena(0)), Point::new(16, 46));
        let hero = &mut game.party[0];
        (hero.max_hp, hero.hp, hero.defense) = (999, 999, 999);
        let attack = hero.attack;
        game.inventory[sushi] = 1;
        let right = Buttons {
            right: true,
            ..Buttons::default()
        };
        let up = Buttons {
            up: true,
            ..Buttons::default()
        };
        while game.battle.is_none() {
            game.update(right);
        }
        fight_until(&mut game, &[up, A, A, A], |game| game.inventory[sushi] == 0);
        assert_eq!(game.party[0].attack, attack + 1);
        let battle = game.battle.as_ref().unwrap();
        assert!(battle.message().contains("ATK +1"), "{}", battle.message());
        assert!(!battle.commanding(), "the turn's still on");
    }

    /// A favorite food heals half as much again.
    #[test]
    fn favorite_food_heals_more() {
        let mut game = crate::npc_tests::open_ground();
        let okonomiyaki = assets::ITEM_IDS.iter().position(|&i| i == "okonomiyaki");
        let okonomiyaki = okonomiyaki.unwrap();
        let hero = &mut game.party[0];
        (hero.max_hp, hero.hp) = (200, 10);
        assert!(hero.loves(okonomiyaki));
        assert_eq!(hero.effect_of(okonomiyaki), Some(("HP", 10, 70)));
        game.inventory[okonomiyaki] = 1;
        let said = game.party[0].use_item(&mut game.inventory, okonomiyaki);
        assert_eq!(said.as_str(), "Loves it! +60 HP");
    }

    /// Defending, twice the defense until the next turn: a slime's bites
    /// go from a few HP to one each.
    #[test]
    fn defending_halves_the_bites() {
        let mut game = Game::with_map(Map::new(arena(0)), Point::new(16, 46));
        let hero = &mut game.party[0];
        // A slime bites for 8 to 12, less half the defense: 2 to 6 HP, 1
        // when defending.
        (hero.max_hp, hero.hp, hero.defense) = (999, 999, 12);
        let right = Buttons {
            right: true,
            ..Buttons::default()
        };
        let down = Buttons {
            down: true,
            ..Buttons::default()
        };
        while game.battle.is_none() {
            game.update(right);
        }
        fight_until(&mut game, &[down, A, A], |game| game.party[0].hp <= 996);
        assert_eq!(game.party[0].hp, 996, "bitten hard while defending");
    }

    /// Cards monsters leave come in only with the Cards item.
    #[test]
    fn monsters_leave_cards_for_the_case() {
        static OPS: [crate::npc::Op; 2] = [
            crate::npc::Op::DropCard {
                card: 0,
                chance: 100,
            },
            crate::npc::Op::End,
        ];
        for case in [0, 1] {
            let mut game = Game::with_map(Map::new(arena(0)), Point::new(16, 46));
            game.inventory[assets::CARD_CASE] = case;
            (game.party[0].attack, game.party[0].defense) = (999, 999);
            let right = Buttons {
                right: true,
                ..Buttons::default()
            };
            while game.battle.is_none() {
                game.update(right);
            }
            let dropper = Box::leak(Box::new(crate::battle::MonsterDef {
                ops: &OPS,
                dead: Some(0),
                ..assets::MONSTERS[0]
            }));
            game.battle.as_mut().unwrap().set_def(0, dropper);
            for _ in 0..2000 {
                if game.battle.is_none() {
                    break;
                }
                game.update(A);
                game.update(Buttons::default());
            }
            assert!(game.battle.is_none(), "still fighting");
            assert_eq!(game.cards.count(0), case, "with {case} cases");
        }
    }

    /// A monster can heal everyone hurt on its side at once.
    #[test]
    fn monsters_heal_all() {
        let mut game = cyclops_hall();
        game.party[0].defense = 999;
        let up = Buttons {
            up: true,
            ..Buttons::default()
        };
        let down = Buttons {
            down: true,
            ..Buttons::default()
        };
        for _ in 0..200 {
            if game.battle.is_some() {
                break;
            }
            game.update(up);
        }
        // The Cyclops heals all, its two Flams hurt.
        static OPS: [crate::npc::Op; 2] = [crate::npc::Op::HealAllies(10), crate::npc::Op::Attack];
        let cyclops = assets::MONSTERS.iter().position(|m| m.name == "Cyclops");
        let healer = Box::leak(Box::new(crate::battle::MonsterDef {
            ops: &OPS,
            turn: Some(0),
            attacked: None,
            ..assets::MONSTERS[cyclops.unwrap()]
        }));
        let battle = game.battle.as_mut().unwrap();
        battle.set_def(0, healer);
        battle.set_enemy_hp(1, 1);
        battle.set_enemy_hp(2, 1);
        let hp = |game: &Game, e| game.battle.as_ref().unwrap().enemy_hp(e);
        // Defend until it does.
        fight_until(&mut game, &[down, A, A], |game| hp(game, 1) > 1);
        assert_eq!((hp(&game, 1), hp(&game, 2)), (11, 11));
    }

    /// A monster heals a hurt one of its side, itself too.
    #[test]
    fn monsters_heal() {
        let mut game = Game::with_map(Map::new(arena(0)), Point::new(16, 46));
        game.party[0].defense = 999;
        game.party[0].attack = 1;
        let right = Buttons {
            right: true,
            ..Buttons::default()
        };
        while game.battle.is_none() {
            game.update(right);
        }
        static OPS: [crate::npc::Op; 2] = [crate::npc::Op::HealAlly(10), crate::npc::Op::Attack];
        let healer = Box::leak(Box::new(crate::battle::MonsterDef {
            ops: &OPS,
            turn: Some(0),
            ..assets::MONSTERS[0]
        }));
        game.battle.as_mut().unwrap().set_def(0, healer);
        let full = assets::MONSTERS[0].hp;
        let hp = |game: &Game| game.battle.as_ref().unwrap().enemy_hp(0);
        // Struck for 1, it heals itself back to full.
        fight_until(&mut game, &[A, A], |game| hp(game) < full);
        fight_until(&mut game, &[], |game| hp(game) == full);
    }

    #[test]
    fn a_smoke_bomb_gives_a_moment_to_leave() {
        let up = Buttons {
            up: true,
            ..Buttons::default()
        };
        let right = Buttons {
            right: true,
            ..Buttons::default()
        };
        let none = Buttons::default();
        // Walk into the monster from the left.
        let mut game = Game::with_map(Map::new(arena(0)), Point::new(16, 46));
        let bomb = assets::ITEM_IDS
            .iter()
            .position(|&id| id == "smoke-bomb")
            .unwrap();
        game.inventory[bomb] = 1;
        for _ in 0..100 {
            if game.battle.is_some() {
                break;
            }
            game.update(right);
        }
        let start = game.player.feet();
        // Use, the smoke bomb, confirmed: always works.
        for _ in 0..200 {
            if game.battle.as_ref().unwrap().commanding() {
                for input in [up, none, A, none, A, none, A] {
                    game.update(input);
                }
            }
            game.update(none);
            if game.battle.is_none() {
                break;
            }
        }
        assert!(game.battle.is_none(), "never got away");
        assert_eq!(game.inventory[bomb], 0, "the smoke bomb wasn't used up");
        // Ran back the way they came, and no new battle for now even when
        // walking right back.
        assert!(game.player.feet().x < start.x - 16);
        assert_eq!(game.player.dir, Dir::Left);
        for _ in 0..20 {
            game.update(right);
        }
        assert!(game.battle.is_none());
        assert!(!game.npcs[0].hidden);
    }
}

#[cfg(test)]
mod level_tests {
    use super::*;
    use crate::assets::{Level, MapData, Zone};

    // 5×5 tiles: a wall across row 2 on level 0, a bridge over it in column 2
    // on level 1 with railings in columns 1 and 3, zones at the bridge ends.
    #[rustfmt::skip]
    static GROUND: [u8; 25] = [
        0, 0, 0, 0, 0,
        0, 0, 0, 0, 0,
        1, 1, 1, 1, 1,
        0, 0, 0, 0, 0,
        0, 0, 0, 0, 0,
    ];
    #[rustfmt::skip]
    static BRIDGE: [u8; 25] = [
        0, 0, 0, 0, 0,
        0, 1, 0, 1, 0,
        0, 1, 0, 1, 0,
        0, 1, 0, 1, 0,
        0, 0, 0, 0, 0,
    ];

    const fn zone(row: i32, level: u8) -> Zone {
        let area = Rectangle::new(Point::new(32, row * 16), Size::new(16, 16));
        Zone { area, level }
    }

    static BRIDGE_MAP: MapData = MapData {
        width: 5,
        height: 5,
        levels: &[
            Level {
                layers: &[],
                collision: &GROUND,
                ground: 0,
            },
            Level {
                layers: &[],
                collision: &BRIDGE,
                ground: 0,
            },
        ],
        above: &[],
        zones: &[zone(0, 0), zone(1, 1), zone(3, 1), zone(4, 0)],
        fishing: &[],
        lying: &[],
        flowing: &[],
        plates: &[],
        gaps: &[],
        warps: &[],
        music: None,
        exit: None,
        id: "test",
        name: "Test",
        npcs: &[],
        birds: &[],
        leaves: 0,
        clouds: 0,
        rain: false,
        overworld: false,
        dark: false,
        torches: &[],
    };

    fn walk(actor: &mut Actor, map: &Map, delta: Point, ticks: u32) {
        for _ in 0..ticks {
            let level = actor.level;
            actor.move_by(map, delta * SPEED, |area| map.is_blocked(area, level));
        }
    }

    fn player(map: &Map, feet: Point) -> Actor {
        Actor::new(Sprite::Character(NINJA), map, feet, 0, Dir::Down)
    }

    #[test]
    fn bridge_can_be_crossed_on_top() {
        let map = Map::new(&BRIDGE_MAP);
        let mut player = player(&map, Point::new(40, 14));
        assert_eq!(player.level, 0);
        walk(&mut player, &map, Point::new(0, 1), 64);
        assert_eq!(player.feet().y / 16, 4, "didn't cross the bridge");
        assert_eq!(player.level, 0);
    }

    #[test]
    fn wall_blocks_next_to_the_bridge() {
        let map = Map::new(&BRIDGE_MAP);
        let mut player = player(&map, Point::new(8, 14));
        walk(&mut player, &map, Point::new(0, 1), 64);
        assert!(player.feet().y < 32, "walked through the wall");
    }

    #[test]
    fn entering_the_bridge_from_the_side_does_not_get_stuck() {
        // Walk left into the end of the bridge from beside it, where the
        // railing is on level 1.
        let map = Map::new(&BRIDGE_MAP);
        let mut player = player(&map, Point::new(56, 22));
        walk(&mut player, &map, Point::new(-1, 0), 20);
        assert!(player.feet().x <= 42, "stuck at x = {}", player.feet().x);
        assert_eq!(player.level, 1);
        let y = player.feet().y;
        walk(&mut player, &map, Point::new(0, 1), 20);
        assert!(player.feet().y > y, "can't walk onto the bridge");
    }

    #[test]
    fn railings_block_on_the_bridge() {
        let map = Map::new(&BRIDGE_MAP);
        let mut player = player(&map, Point::new(40, 14));
        walk(&mut player, &map, Point::new(0, 1), 24);
        assert_eq!(player.level, 1);
        walk(&mut player, &map, Point::new(-1, 0), 32);
        assert_eq!(player.feet().x / 16, 2, "fell off the bridge");
    }
}

#[cfg(test)]
mod npc_tests {
    use super::*;
    use crate::{
        assets::{Level, MapData},
        npc::{NpcDef, Op},
    };

    static OPEN: [u8; 64] = [0; 64];

    static NPC_MAP: MapData = MapData {
        birds: &[],
        leaves: 0,
        clouds: 0,
        rain: false,
        overworld: false,
        dark: false,
        torches: &[],
        width: 8,
        height: 8,
        levels: &[Level {
            layers: &[],
            collision: &OPEN,
            ground: 0,
        }],
        above: &[],
        zones: &[],
        fishing: &[],
        lying: &[],
        flowing: &[],
        plates: &[],
        gaps: &[],
        warps: &[],
        music: None,
        exit: None,
        id: "test",
        name: "Test",
        npcs: &[
            NpcDef {
                name: "talker",
                sprite: Sprite::Character(NINJA),
                poses: None,
                chest: None,
                opened: None,
                plot: None,
                monster: None,
                feet: Point::new(40, 30),
                level: 0,
                dir: Dir::Left,
                ops: &[Op::FacePlayer, Op::Say("Hello there, traveller!"), Op::End],
                start: None,
                talk: Some(0),
                touch: None,
                when: None,
                unless: None,
                defeated: None,
                reach: 0,
                ambush: false,
                random: false,
                push: false,
                secret: false,
                events: &[],
                away: None,
            },
            NpcDef {
                name: "walker",
                sprite: Sprite::Character(NINJA),
                poses: None,
                chest: None,
                opened: None,
                plot: None,
                monster: None,
                feet: Point::new(8, 14),
                level: 0,
                dir: Dir::Down,
                ops: &[Op::Walk(Dir::Down, 4), Op::End],
                start: Some(0),
                talk: None,
                touch: None,
                when: None,
                unless: None,
                defeated: None,
                reach: 0,
                ambush: false,
                random: false,
                push: false,
                secret: false,
                events: &[],
                away: None,
            },
        ],
        // Right below the talker, facing up.
    };

    const NONE: Buttons = Buttons {
        up: false,
        down: false,
        left: false,
        right: false,
        center: false,
        a: false,
        b: false,
        x: false,
        y: false,
        repeat: false,
    };
    const A: Buttons = Buttons { a: true, ..NONE };

    fn game() -> Game {
        let mut game = Game::with_map(Map::new(&NPC_MAP), Point::new(40, 38));
        game.player.dir = Dir::Up;
        game
    }

    /// The test map with the talker doing `ops` instead, the player below
    /// facing them.
    fn talking(ops: &'static [Op]) -> Game {
        alone_with(NpcDef {
            ops,
            ..NPC_MAP.npcs[0]
        })
    }

    /// The test map with only someone running `ops` from the start on it;
    /// `restart` them once the test's set.
    pub(crate) fn starting(ops: &'static [Op]) -> Game {
        alone_with(NpcDef {
            ops,
            start: Some(0),
            talk: None,
            ..NPC_MAP.npcs[0]
        })
    }

    /// An open map `size` tiles square with only `npc` on it, the player
    /// at `feet`.
    fn roomy(size: u32, npc: NpcDef, feet: Point) -> Game {
        let cells = (size * size) as usize;
        let map: &'static MapData = Box::leak(Box::new(MapData {
            width: size,
            height: size,
            levels: Box::leak(Box::new([Level {
                layers: &[],
                collision: vec![0; cells].leak(),
                ground: 0,
            }])),
            npcs: Box::leak(Box::new([npc])),
            ..NPC_MAP
        }));
        Game::with_map(Map::new(map), feet)
    }

    /// Someone wandering, `(wander 4)` and waits, in the middle of a
    /// roomy map, the player in a corner.
    fn wanderer() -> Game {
        static OPS: [Op; 5] = [
            Op::Wander(4),
            Op::Wait(15),
            Op::Wander(4),
            Op::Wait(40),
            Op::Jump(0),
        ];
        let npc = NpcDef {
            ops: &OPS,
            start: Some(0),
            talk: None,
            feet: Point::new(128, 128),
            ..NPC_MAP.npcs[0]
        };
        roomy(16, npc, Point::new(8, 14))
    }

    /// A wanderer never goes more than its tiles from where it started,
    /// but it does get about.
    #[test]
    fn wanderers_stay_near_home() {
        let mut game = wanderer();
        let home = game.npcs[0].actor.feet();
        let mut seen = std::collections::HashSet::new();
        for _ in 0..3000 {
            game.update(NONE);
            let away = game.npcs[0].actor.feet() - home;
            assert!(away.x.abs() <= 4 * map::TILE && away.y.abs() <= 4 * map::TILE);
            seen.insert((away.x / map::TILE, away.y / map::TILE));
        }
        assert!(seen.len() > 4, "hardly moved: {seen:?}");
    }

    /// Someone in a wanderer's way doesn't hold it up for good: it gives
    /// way and wanders elsewhere, so neither waits on the other.
    #[test]
    fn wanderers_give_way() {
        use crate::tests::press;
        let mut game = wanderer();
        // Once it sets off, the player steps right in front of it.
        for _ in 0..3000 {
            game.update(NONE);
            if game.npcs[0].actor.walk > 0 {
                break;
            }
        }
        let actor = game.npcs[0].actor;
        assert!(actor.walk > 0, "it never set off");
        game.player.pos = actor.pos + actor.dir.delta() * (12 * actor::SUBPX);
        game.player.dir = actor.dir;
        // Bumped into the player by now.
        press(&mut game, NONE, 40);
        let stopped = game.npcs[0].actor.pos;
        let mut moved = false;
        for _ in 0..600 {
            game.update(NONE);
            moved |= game.npcs[0].actor.pos != stopped;
        }
        assert!(moved, "it waits for the player for good");
    }

    /// Overlapping someone, as after changing levels at a bridge's end,
    /// isn't stuck: they walk apart, the player from something that never
    /// moves, and someone walking from the player.
    #[test]
    fn overlapping_isnt_stuck() {
        let chest = NpcDef {
            sprite: Sprite::Chest { open: false },
            ops: &[Op::End],
            ..NPC_MAP.npcs[0]
        };
        let feet = chest.feet;
        let mut game = alone_with(chest);
        game.player.pos = Actor::pos_for(feet + Point::new(0, 6));
        assert!(overlaps(
            &game.player.hitbox(),
            &game.npcs[0].actor.hitbox()
        ));
        let at = game.player.pos;
        for _ in 0..10 {
            game.update(Buttons { down: true, ..NONE });
        }
        assert_ne!(game.player.pos, at, "stuck");
        // Someone on top of the player, walking off.
        let mut game = wanderer();
        game.npcs[0].actor.pos = game.player.pos + Point::new(3, 4) * actor::SUBPX;
        for _ in 0..200 {
            game.update(NONE);
        }
        let (them, player) = (game.npcs[0].actor.hitbox(), game.player.hitbox());
        assert!(!overlaps(&them, &player), "they didn't walk off");
    }

    /// Facing someone with something to say, a marker over them, as in
    /// Sea of Stars; not facing away, nor while they talk.
    #[test]
    fn a_marker_over_what_a_starts() {
        use crate::tests::tap;
        let mut game = talking(&[Op::Say("Hi."), Op::End]);
        assert_eq!(game.actionable(), Some(0));
        game.player.dir = Dir::Down;
        assert_eq!(game.actionable(), None, "facing away");
        game.player.dir = Dir::Up;
        tap(&mut game, A);
        assert!(game.dialogue.is_some());
        assert_eq!(game.actionable(), None, "while talking");
    }

    /// Walking into a doorway a few pixels off slips the player in: a
    /// tile-wide door, six pixels right of it (three into the wall
    /// beside it), not nine.
    #[test]
    fn slipping_into_a_doorway() {
        use crate::tests::press;
        let house = assets::MAPS.iter().position(|m| m.id == "house-ben");
        let door = assets::Warp {
            area: Rectangle::new(Point::new(32, 16), Size::new(16, 16)),
            map: house.unwrap() as u8,
            to: Point::new(72, 110),
            facing: None,
            secret: false,
        };
        // A wall but for the door.
        let wall: Vec<u8> = (0..64)
            .map(|i| u8::from(i / 8 == 1 && i % 8 != 2))
            .collect();
        let map: &'static MapData = Box::leak(Box::new(MapData {
            levels: Box::leak(Box::new([Level {
                layers: &[],
                collision: wall.leak(),
                ground: 0,
            }])),
            warps: Box::leak(Box::new([door])),
            ..open_map()
        }));
        for (dx, enters) in [(6, true), (9, false)] {
            let mut game = Game::with_map(Map::new(map), Point::new(40 + dx, 62));
            press(&mut game, Buttons { up: true, ..NONE }, 40);
            press(&mut game, NONE, TRANSITION.into());
            let inside = assets::MAPS[game.map.index()].id == "house-ben";
            assert_eq!(inside, enters, "{dx} px off");
        }
    }

    /// Arriving on an exit, like stairs that lead both ways, doesn't take
    /// the player straight back: only stepping off and on again does.
    #[test]
    fn arriving_on_an_exit_waits_until_stepped_off() {
        use crate::tests::press;
        let house = assets::MAPS.iter().position(|m| m.id == "house-ben");
        let stairs = assets::Warp {
            area: Rectangle::new(Point::new(32, 32), Size::new(16, 16)),
            map: house.unwrap() as u8,
            to: Point::new(72, 110),
            facing: None,
            secret: false,
        };
        let map: &'static MapData = Box::leak(Box::new(MapData {
            warps: Box::leak(Box::new([stairs])),
            ..open_map()
        }));
        let on = stairs.area.center();
        let mut game = Game::with_map(Map::new(map), on);
        press(&mut game, NONE, 20);
        assert!(game.transition.is_none(), "taken straight back");
        let place = |game: &mut Game, feet| {
            game.player = Actor::new(Sprite::Character(NINJA), &game.map, feet, 0, Dir::Down);
            press(game, NONE, 2);
        };
        place(&mut game, on + Point::new(0, 64));
        place(&mut game, on);
        assert!(game.transition.is_some(), "stepping on again does nothing");
    }

    /// The test map with no one on it, to change and leak.
    pub(crate) fn open_map() -> MapData {
        MapData {
            npcs: &[],
            ..NPC_MAP
        }
    }

    /// The test map with no one on it, the player in the middle: for what's
    /// not about any map.
    pub(crate) fn open_ground() -> Game {
        let map: &'static MapData = Box::leak(Box::new(MapData {
            npcs: &[],
            ..NPC_MAP
        }));
        Game::with_map(Map::new(map), Point::new(64, 70))
    }

    /// The test map with only `npc` on it, the player right below where the
    /// talker stands, facing up.
    fn alone_with(npc: NpcDef) -> Game {
        let map: &'static MapData = Box::leak(Box::new(MapData {
            npcs: Box::leak(Box::new([npc])),
            ..NPC_MAP
        }));
        let mut game = Game::with_map(Map::new(map), Point::new(40, 38));
        game.player.dir = Dir::Up;
        game
    }

    /// Rained on for a while, what's planted ripens; dry, it waits for the
    /// night.
    #[test]
    fn rain_ripens_what_is_planted() {
        use crate::tests::press;
        let plot = assets::PLOTS[0];
        let ripe = |rain: bool| {
            let map: &'static MapData = Box::leak(Box::new(MapData {
                npcs: Box::leak(Box::new([NpcDef {
                    plot: Some(plot),
                    ops: &[Op::End],
                    start: None,
                    talk: None,
                    ..NPC_MAP.npcs[0]
                }])),
                rain,
                ..NPC_MAP
            }));
            let mut game = Game::with_map(Map::new(map), Point::new(40, 38));
            game.flags[usize::from(assets::RAINING)] = true;
            // Whatever was there cleared, and a seed planted.
            if let Some((_, gone)) = plot.start {
                game.flags[usize::from(gone)] = true;
            }
            game.flags[usize::from(plot.seeds[0].0)] = true;
            press(&mut game, NONE, u32::from(npc::RAIN_RIPENS) - 2);
            let early = game.flags[usize::from(plot.ripe)];
            press(&mut game, NONE, 4);
            (early, game.flags[usize::from(plot.ripe)])
        };
        assert_eq!(ripe(true), (false, true), "rained on");
        assert_eq!(ripe(false), (false, false), "dry");
    }

    /// A song is heard by those within `SONG_REACH` of the player: their
    /// `(on song …)` runs. Not by those farther off.
    #[test]
    fn songs_heard_nearby() {
        use crate::tests::press;
        let event = assets::SONGS[assets::LULLABY].event;
        let heard = |off: i32| {
            let mut game = alone_with(NpcDef {
                ops: &[Op::Say("Zzz..."), Op::End],
                talk: None,
                events: Box::leak(Box::new([(event, 0)])),
                ..NPC_MAP.npcs[0]
            });
            game.player.pos += Point::new(0, off) * SUBPX;
            game.sing(assets::LULLABY);
            press(&mut game, NONE, 5);
            game.dialogue.is_some()
        };
        assert!(heard(0), "not heard nearby");
        assert!(!heard(SONG_REACH), "heard from afar");
    }

    /// A tune someone nearby listens for, `(on song (notes …))`: with no
    /// song learnt the flute's of use there; played, the last notes the
    /// tune, it's heard, the flute put away and their section run. Other
    /// notes, nothing.
    #[test]
    fn a_tune_heard_nearby() {
        use crate::tests::{press, tap};
        let mut game = alone_with(NpcDef {
            ops: &[Op::Say("Open!"), Op::End],
            talk: None,
            events: &[("song:133", 0)],
            ..NPC_MAP.npcs[0]
        });
        game.inventory[assets::PAN_FLUTE] = 1;
        assert!(game.flute_useful(), "of no use");
        let note = |n: usize| {
            let mut b = NONE;
            *[&mut b.down, &mut b.left, &mut b.right, &mut b.up][n] = true;
            b
        };
        game.flute_up(flute::Flute::new());
        for n in [0, 1, 3] {
            tap(&mut game, note(n));
        }
        press(&mut game, NONE, 60);
        assert!(game.dialogue.is_none() && game.flute.is_some(), "heard");
        for n in [1, 3, 3] {
            tap(&mut game, note(n));
        }
        assert!(game.flute.is_some(), "put away at once");
        press(&mut game, NONE, 60);
        assert!(game.flute.is_none(), "still up");
        assert_eq!(game.dialogue.as_ref().map(|d| d.text), Some("Open!"));
    }

    /// The Pan Flute from the bag: the menu closed, the Lullaby, the one
    /// song learnt, there to play at once, its notes on the buttons; played
    /// to the end it puts the monster nearby to sleep: still, and no fight
    /// on touching it.
    #[test]
    fn lullaby_puts_monsters_to_sleep() {
        use crate::tests::{press, tap};
        let mut game = alone_with(NpcDef {
            monster: Some(0),
            ops: &[
                Op::Walk(Dir::Left, 1),
                Op::Wait(20),
                Op::Walk(Dir::Right, 1),
                Op::Wait(20),
                Op::Jump(0),
            ],
            start: Some(0),
            talk: None,
            ..NPC_MAP.npcs[0]
        });
        // Out of its reach.
        game.player.pos += Point::new(0, 3 * map::TILE) * SUBPX;
        game.inventory[assets::PAN_FLUTE] = 1;
        game.flags[usize::from(assets::SONGS[assets::LULLABY].flag)] = true;
        game.menu = Some(Menu::new(None));
        let at = (0..assets::ITEM_COUNT).filter(|&i| game.inventory[i] > 0);
        let flute = at.clone().position(|i| i == assets::PAN_FLUTE).unwrap();
        for _ in 0..flute {
            tap(&mut game, Buttons { down: true, ..NONE });
        }
        tap(&mut game, A);
        assert!(game.menu.is_none() && game.flute.is_some(), "no flute");
        for &n in assets::SONGS[assets::LULLABY].notes {
            let mut b = NONE;
            *[
                &mut b.down,
                &mut b.left,
                &mut b.right,
                &mut b.up,
                &mut b.a,
                &mut b.x,
                &mut b.y,
            ][usize::from(n)] = true;
            tap(&mut game, b);
        }
        for _ in 0..1000 {
            if game.flute.is_none() {
                break;
            }
            game.update(NONE);
        }
        assert!(game.flute.is_none(), "still playing");
        assert!(game.npcs[0].asleep, "awake");
        let at = game.npcs[0].actor.pos;
        press(&mut game, Buttons { up: true, ..NONE }, 60);
        assert_eq!(game.npcs[0].actor.pos, at, "moved in its sleep");
        assert!(game.battle.is_none(), "a fight with a sleeping one");
    }

    /// A `(lock)`ed talk keeps the player there, no walking off nor menu,
    /// till it's done.
    #[test]
    fn a_locked_talk_keeps_the_player_there() {
        use crate::tests::{press, tap};
        static OPS: [Op; 4] = [Op::Lock, Op::Say("One"), Op::Say("Two"), Op::End];
        let mut game = talking(&OPS);
        let start = game.player.pos;
        let down = Buttons { down: true, ..NONE };
        tap(&mut game, A);
        press(&mut game, down, 30);
        assert_eq!(game.player.pos, start, "walked away");
        assert!(game.dialogue.is_some(), "stopped talking");
        tap(&mut game, Buttons { x: true, ..NONE });
        assert!(game.menu.is_none(), "opened the menu");
        for _ in 0..20 {
            if game.dialogue.is_some() {
                tap(&mut game, A);
            }
        }
        assert!(game.dialogue.is_none());
        press(&mut game, down, 30);
        assert_ne!(game.player.pos, start, "still held");
    }

    /// `(sleep)` in a bed, a rectangle over it, talked to from its side:
    /// the leader sleeps in it, alone, the head at its top, while the
    /// screen and the music fade out and back in, a chime in between, then
    /// gets up where they stood; a `(heal)` after, all well. No marker
    /// over the bed meanwhile.
    #[test]
    fn sleeping_in_a_bed() {
        use crate::tests::press;
        let tap = |game: &mut Game, b: Buttons| {
            game.update(b);
            press(game, Buttons::default(), 2);
        };
        let a = Buttons {
            a: true,
            ..Default::default()
        };
        static OPS: [Op; 4] = [Op::Sleep, Op::Heal, Op::Say("Rested."), Op::End];
        // A bed a tile wide and two long, its top-left at (48, 32); the
        // player beside its foot, facing it.
        let bed = NpcDef {
            sprite: Sprite::Hidden(Size::new(16, 32)),
            feet: Point::new(56, 62),
            ops: &OPS,
            ..NPC_MAP.npcs[0]
        };
        let mut game = roomy(8, bed, Point::new(40, 56));
        game.player.dir = Dir::Right;
        assert_eq!(game.actionable(), Some(0), "the bed's out of reach");
        let _ = game.party.push(Stats::new(1));
        for stats in game.party.iter_mut() {
            (stats.hp, stats.mp) = (1, 0);
        }
        let stood = game.player.pos;
        game.take_audio();
        tap(&mut game, a);
        assert!(game.in_bed(), "not in bed");
        assert_eq!(game.player.px(), Point::new(48, 32 + TUCK));
        assert_eq!(game.actionable(), None, "a marker over the bed");
        let mut darkest = 8;
        let mut heard = std::vec::Vec::new();
        for _ in 0..SLEEP_TICKS {
            darkest = darkest.min(game.light());
            heard.extend(game.take_audio().into_iter().filter(|e| match e {
                AudioEvent::Sfx(sfx) => *sfx == Sfx::Rest,
                _ => matches!(e, AudioEvent::MusicVolume { .. }),
            }));
            game.update(Buttons::default());
        }
        assert_eq!(darkest, 0, "never dark");
        // The music fades out, the chime, the music fades back in.
        let volume = |e: &AudioEvent| match e {
            AudioEvent::MusicVolume { volume, .. } => Some(*volume),
            _ => None,
        };
        let heard: std::vec::Vec<_> = heard.iter().map(volume).collect();
        assert_eq!(heard, [Some(0), None, Some(255)]);
        assert!(game.sleep.is_none() && game.light() == 8, "still asleep");
        assert_eq!(game.player.pos, stood);
        assert!(
            game.party
                .iter()
                .all(|s| s.hp == s.max_hp && s.mp == s.max_mp)
        );
    }

    /// Cards given with the Cards are in them: one note, for the Cards,
    /// held up.
    #[test]
    fn cards_come_in_the_cards() {
        use crate::tests::tap;
        static OPS: [Op; 4] = [
            Op::Give(assets::CARD_CASE as u16, 1),
            Op::GiveCard(0, 1),
            Op::GiveCard(1, 2),
            Op::End,
        ];
        let mut game = talking(&OPS);
        tap(&mut game, A);
        assert_eq!(game.cards.total(), 3);
        let notes: Vec<_> = (game.notes.iter())
            .filter_map(|n| match n {
                Note::Got(gain, _) => Some(*gain),
                Note::Line(..) => None,
            })
            .collect();
        assert_eq!(notes, [Gain::Item(assets::CARD_CASE)]);
        assert_eq!(game.holding.map(|(item, _)| item), Some(assets::CARD_CASE));
    }

    /// The test map with water along its top two rows to fish in, the
    /// player below it facing it, with 10 worms; `flowing` water flows.
    /// In the rain, fish notice the float twice as soon.
    #[test]
    fn fish_notice_sooner_in_the_rain() {
        let noticing = |rain: bool| {
            let mut game = by_water(false, rain);
            game.flags[usize::from(assets::RAINING)] = true;
            (1..60u32)
                .map(|seed| {
                    game.pond = fishing::Pond::stock(&game.map, false, &game.flags, seed);
                    game.pond.clear();
                    let (_, float) = cast_for(&mut game, 0);
                    game.pond
                        .put(float + Point::new(4, 0), 0, Gain::Item(0), false);
                    (0..1000)
                        .position(|_| {
                            game.update(NONE);
                            game.fishing.as_ref().is_some_and(Fishing::noticed)
                        })
                        .unwrap()
                })
                .sum::<usize>()
        };
        let (wet, dry) = (noticing(true), noticing(false));
        assert!(wet * 3 < dry * 2, "in the rain {wet}, dry {dry}");
    }

    fn by_the_water(flowing: bool) -> Game {
        by_water(flowing, false)
    }

    /// By the water, on a map where it rains or not.
    fn by_water(flowing: bool, rain: bool) -> Game {
        static CATCHES: [(Gain, u8); 2] = [(Gain::Item(0), 9), (Gain::Card(0), 1)];
        let water = (1..u16::MAX)
            .find(|&t| assets::frozen(t).is_some())
            .unwrap();
        let layer: Vec<u16> = (0..64).map(|i| if i < 16 { water } else { 0 }).collect();
        let collision: Vec<u8> = (0..64).map(|i| u8::from(i < 16)).collect();
        let top = Rectangle::new(Point::zero(), Size::new(128, 32));
        let map: &'static MapData = Box::leak(Box::new(MapData {
            npcs: &[],
            levels: Box::leak(Box::new([Level {
                layers: Box::leak(Box::new([&*Box::leak(layer.into_boxed_slice())])),
                collision: Box::leak(collision.into_boxed_slice()),
                ground: 1,
            }])),
            fishing: Box::leak(Box::new([assets::Water {
                area: top,
                catches: &CATCHES,
            }])),
            flowing: if flowing {
                Box::leak(Box::new([(top, Dir::Down)]))
            } else {
                &[]
            },
            rain,
            ..NPC_MAP
        }));
        let mut game = Game::with_map(Map::new(map), Point::new(40, 46));
        game.player.dir = Dir::Up;
        game.inventory[crate::tests::item_index("worms")] = 10;
        game
    }

    /// Casts, A held `ticks` ticks first, till the float's in the water:
    /// how far out it is and where.
    fn cast_for(game: &mut Game, ticks: u32) -> (i32, Point) {
        game.fishing = None;
        game.inventory[assets::FISHING_ROD] = 1;
        crate::tests::press(game, A, ticks + 1);
        game.update(NONE);
        while game.fishing.as_ref().is_some_and(|f| !f.waiting()) {
            game.update(NONE);
        }
        game.fishing.as_ref().map(Fishing::out).expect("no cast")
    }

    /// Waits for a bite, at most as long as one can take.
    fn wait_for_a_bite(game: &mut Game) {
        for _ in 0..1000 {
            if game.fishing.as_ref().is_some_and(|f| f.biting()) {
                return;
            }
            game.update(NONE);
        }
        panic!("nothing bit");
    }

    /// Held longer, the cast goes farther, as far as the bar was full;
    /// past full, it comes back.
    #[test]
    fn casting_farther_the_longer_a_is_held() {
        let mut game = by_the_water(false);
        let (short, _) = cast_for(&mut game, 10);
        let (long, _) = cast_for(&mut game, 45);
        let (back, _) = cast_for(&mut game, 90);
        assert!(short < long && back < long, "{short} {long} {back}");
    }

    /// The bait's taken only by a fish biting: reeled in before, it's
    /// kept; without any, there's no casting.
    #[test]
    fn a_worm_a_bite() {
        use crate::tests::{item_index, said, tap};
        let mut game = by_the_water(false);
        let worms = item_index("worms");
        game.inventory[worms] = 1;
        cast_for(&mut game, 10);
        tap(&mut game, Buttons { b: true, ..NONE });
        assert!(game.fishing.is_none());
        assert_eq!(game.inventory[worms], 1, "reeled in, the worm gone");
        cast_for(&mut game, 10);
        wait_for_a_bite(&mut game);
        assert_eq!(game.inventory[worms], 0, "a bite, the worm kept");
        game.fishing = None;
        tap(&mut game, A);
        assert!(game.fishing.is_none(), "cast without bait");
        assert!(said(&mut game, 3).contains("sells worms"));
        // They can be eaten, just about.
        game.inventory[worms] = 1;
        game.party[0].hp = 1;
        let said = items::use_on(&mut game.party, 0, &mut game.inventory, worms);
        assert_eq!((said.as_str(), game.party[0].hp), ("Yuck! +1 HP", 2));
    }

    /// The Silver Cup lies in the village's river by the fisher, the only
    /// thing to catch there: cast short of it, nothing comes; cast onto it,
    /// the hook catches on it, the worm kept, and reeled in all the way the
    /// line doesn't snap. Held up with a note, saying so; gone for good.
    #[test]
    fn fishing_up_the_silver_cup() {
        use crate::tests::{item_index, press, said, tap};
        let lying = &assets::VILLAGE.lying[0];
        let (cup, worms) = (item_index("silver-cup"), item_index("worms"));
        assert_eq!(lying.catch, Gain::Item(cup));
        // On the bank above it.
        let mut game = Game::with_map(Map::new(&assets::VILLAGE), Point::new(lying.at.x, 364));
        game.inventory[worms] = 10;
        tap(&mut game, A);
        assert!(game.fishing.is_none(), "fished without a rod");
        game.inventory[assets::FISHING_ROD] = 1;
        game.player.dir = Dir::Up;
        tap(&mut game, A);
        assert!(game.fishing.is_none(), "fished in the grass");
        game.player.dir = Dir::Down;
        cast_for(&mut game, 0);
        press(&mut game, NONE, 300);
        assert!(
            game.fishing.as_ref().is_some_and(|f| !f.noticed()),
            "a fish came"
        );
        let (_, float) = cast_for(&mut game, 24);
        assert!((float - lying.at).y.abs() <= 3, "cast to {float}");
        let feet = game.player.feet();
        wait_for_a_bite(&mut game);
        assert_eq!(game.inventory[worms], 10, "the worm taken");
        game.update(A);
        assert!(game.fishing.as_ref().is_some_and(Fishing::fighting));
        for _ in 0..1000 {
            if game.fishing.as_ref().is_none_or(Fishing::holding_up) {
                break;
            }
            game.update(A);
        }
        assert!(game.fishing.as_ref().is_some_and(Fishing::holding_up));
        assert_eq!(game.inventory[cup], 1);
        assert_eq!(game.notes.front(), Some(&Note::Got(Gain::Item(cup), 1)));
        assert_eq!(game.player.feet(), feet, "walked off fishing");
        // Held up while saying so, A let go first.
        game.update(NONE);
        assert!(said(&mut game, 3).contains("that's where it is"));
        assert!(game.fishing.is_some(), "put away before reading");
        press(&mut game, NONE, 70);
        assert!(game.fishing.is_none(), "still holding it up");
        game.stock_pond();
        assert!(game.pond.fish().all(|(at, _)| at != lying.at), "back");
    }

    /// A fish hooked and reeled in while calm, let go while it thrashes or
    /// the line's strained, is landed: what it is, gone from the water,
    /// another coming later. Reeled in all along, the line snaps.
    #[test]
    fn reeling_in_a_fish() {
        let land = |game: &mut Game, steady: bool| {
            game.pond.clear();
            let (_, float) = cast_for(game, 30);
            game.pond
                .put(float + Point::new(2, 0), 0, Gain::Item(0), true);
            wait_for_a_bite(game);
            game.update(A);
            for _ in 0..3000 {
                let Some(fishing) = &game.fishing else {
                    break;
                };
                if fishing.holding_up() {
                    break;
                }
                let reel = !steady || fishing.calm();
                game.update(if reel { A } else { NONE });
            }
        };
        let mut game = by_the_water(false);
        land(&mut game, true);
        assert!(
            game.fishing.as_ref().is_some_and(Fishing::holding_up),
            "not landed"
        );
        assert_eq!(game.inventory[0], 1);
        assert_eq!(game.pond.fish().count(), 0, "still in the water");
        crate::tests::press(&mut game, NONE, 700);
        assert_eq!(game.pond.fish().count(), 1, "none came back");
        let mut game = by_the_water(false);
        land(&mut game, false);
        assert!(game.fishing.is_none());
        let text = game.dialogue.as_ref().map(|d| d.text);
        assert_eq!(text, Some("The line snapped!"));
    }

    /// The rod worn by the Hero, bait in its slot: fishing with it, from
    /// the bag, shrimp bringing only big fish; none of it left, it says
    /// so. Worms unused.
    #[test]
    fn fishing_with_bait_in_the_rod() {
        use crate::tests::{item_index, said};
        let mut game = by_the_water(false);
        let (rod, worms, shrimp) = (
            item_index("fishing-rod"),
            item_index("worms"),
            item_index("shrimp"),
        );
        (game.inventory[rod], game.inventory[shrimp]) = (1, 2);
        game.party[0].use_item(&mut game.inventory, rod);
        game.party[0].purify(&mut game.inventory, Some(shrimp));
        assert_eq!((game.inventory[rod], game.inventory[shrimp]), (0, 1));
        game.pond.clear();
        let (_, float) = cast_for(&mut game, 30);
        assert!(game.fishing.is_some(), "no fishing with the rod worn");
        game.pond
            .put(float + Point::new(3, 0), 0, Gain::Item(0), false);
        game.pond
            .put(float + Point::new(-20, 0), 0, Gain::Item(1), true);
        wait_for_a_bite(&mut game);
        let at: Vec<Point> = game.pond.fish().map(|(at, _)| at).collect();
        assert_eq!(
            at,
            [float + Point::new(3, 0), float + Point::new(0, 2)],
            "not the big one"
        );
        assert_eq!((game.inventory[shrimp], game.inventory[worms]), (0, 10));
        game.update(A);
        assert!(game.fishing.as_ref().is_some_and(Fishing::fighting));
        game.fishing = None;
        game.update(NONE);
        game.update(A);
        assert!(game.fishing.is_none(), "cast without the bait");
        assert!(said(&mut game, 3).contains("rod's bait"));
    }

    /// Fish far from the float don't come.
    #[test]
    fn far_fish_dont_come() {
        let mut game = by_the_water(false);
        game.pond.clear();
        let (_, float) = cast_for(&mut game, 0);
        game.pond
            .put(float + Point::new(60, 0), 0, Gain::Item(0), true);
        crate::tests::press(&mut game, NONE, 1000);
        assert!(game.fishing.as_ref().is_some_and(|f| !f.noticed()));
    }

    /// A bite left too long gets away, and says so.
    #[test]
    fn a_slow_hand_loses_the_fish() {
        let mut game = by_the_water(false);
        cast_for(&mut game, 10);
        wait_for_a_bite(&mut game);
        for _ in 0..40 {
            game.update(NONE);
        }
        assert!(game.fishing.is_none());
        let text = game.dialogue.as_ref().map(|d| d.text);
        assert_eq!(text, Some("It got away..."));
    }

    /// Fish swim about their own waters, the village's, and stay in them,
    /// away from the Silver Cup lying in the river.
    #[test]
    fn fish_stay_in_their_water() {
        let mut game = Game::with_map(Map::new(&assets::VILLAGE), Point::new(350, 256));
        let waters = assets::VILLAGE.fishing;
        let cup = assets::VILLAGE.lying[0].at;
        assert!(game.pond.fish().count() >= waters.len(), "no fish");
        for _ in 0..1000 {
            game.update(NONE);
            for (at, water) in game.pond.fish() {
                let area = waters[usize::from(water)].area;
                assert!(area.contains(at), "{at} out of {area:?}");
                let d = at - cup;
                let far = d.x.abs().max(d.y.abs()) >= fishing::KEEP;
                assert!(at == cup || far, "{at} by the cup");
            }
        }
    }

    /// No casting on ice: the water ahead frozen over, A doesn't cast.
    /// Flowing water doesn't freeze.
    #[test]
    fn no_fishing_on_ice() {
        use crate::tests::tap;
        let mut game = by_the_water(false);
        game.inventory[assets::FISHING_ROD] = 1;
        let near = Fishing::water(&game.map, game.player.feet(), Dir::Up).unwrap();
        let at = map::tile_of(game.player.feet() + Point::new(10, -near));
        assert!(game.map.freeze(at.x, at.y), "no water to freeze at {at}");
        assert!(Fishing::water(&game.map, game.player.feet(), Dir::Up).is_none());
        tap(&mut game, A);
        assert!(game.fishing.is_none());
        let mut game = by_the_water(true);
        assert!(!game.map.freeze(at.x, at.y), "flowing water froze at {at}");
    }

    /// A scene's commands: the camera on someone and back to the party,
    /// the screen dimmed and lit again, a flash; the party side by side,
    /// then turned to one of them, who faces the leader.
    #[test]
    fn scene_commands() {
        use crate::tests::tap;
        static OPS: [Op; 11] = [
            Op::Camera(Some("talker")),
            Op::Fade(6),
            Op::Flash,
            Op::Say("Look!"),
            Op::Camera(None),
            Op::Fade(8),
            Op::Spread,
            Op::TurnTo(2),
            Op::Say("Hi."),
            Op::End,
            Op::End,
        ];
        let mut game = talking(&OPS);
        let _ = game.party.push(Stats::new(1));
        let _ = game.party.push(Stats::new(2));
        game.update(A);
        let mut flashed = false;
        for _ in 0..100 {
            flashed |= game.flash > 0;
            if game.dialogue.is_some() {
                break;
            }
            game.update(NONE);
        }
        assert!(game.dialogue.as_ref().is_some_and(|d| d.text == "Look!"));
        assert_eq!((game.camera_on, game.light()), (Some("talker"), 6));
        assert!(flashed, "no flash");
        let text = |game: &Game| game.dialogue.as_ref().map(|d| d.text);
        for _ in 0..100 {
            match text(&game) {
                Some("Hi.") => break,
                Some(_) => tap(&mut game, A),
                None => game.update(NONE),
            }
        }
        assert_eq!(text(&game), Some("Hi."));
        assert_eq!((game.camera_on, game.light()), (None, 8));
        let to = |from: Point| Dir::towards(from, game.followers[1].pos);
        assert_eq!(game.player.dir, to(game.player.pos));
        assert_eq!(game.followers[0].dir, to(game.followers[0].pos));
        let back = Dir::towards(game.followers[1].pos, game.player.pos);
        assert_eq!(game.followers[1].dir, back);
    }

    /// A smoke bomb from the menu, asked first, takes the party out to
    /// the map's exit; where there's none, it does nothing.
    #[test]
    fn smoke_bombs_leave_dungeons() {
        use crate::tests::tap;
        let bomb = (assets::ITEMS.iter())
            .position(|item| item.effect == items::Effect::Flee)
            .unwrap();
        let x = Buttons { x: true, ..NONE };
        let mut game = talking(&[Op::End]);
        game.inventory[bomb] = 2;
        tap(&mut game, x);
        tap(&mut game, A);
        assert!(game.transition.is_none(), "escaped from no dungeon");
        assert_eq!(game.inventory[bomb], 2);
        tap(&mut game, x);
        tap(&mut game, x);
        let village = assets::MAPS.iter().position(|m| m.id == "village").unwrap();
        let map: &'static MapData = Box::leak(Box::new(MapData {
            exit: Some(assets::Warp {
                area: Rectangle::zero(),
                map: village as u8,
                to: Point::new(72, 110),
                facing: None,
                secret: false,
            }),
            ..NPC_MAP
        }));
        let mut game = Game::with_map(Map::new(map), Point::new(40, 70));
        game.inventory[bomb] = 2;
        tap(&mut game, x);
        tap(&mut game, A);
        assert!(game.transition.is_none(), "escaped unconfirmed");
        tap(&mut game, A);
        for _ in 0..TRANSITION {
            game.update(NONE);
        }
        assert_eq!(assets::MAPS[game.map.index()].id, "village");
        assert_eq!(game.inventory[bomb], 1);
    }

    /// `(give-cards)`: a kind's copies, the worst chosen, asked first, given
    /// for its strength in Scales and a point for each level; the last
    /// one's kept. B closes the Cards and the talk goes on.
    #[test]
    fn cards_for_scales() {
        use crate::tests::tap;
        static OPS: [Op; 3] = [Op::GiveCards, Op::Say("Thanks."), Op::End];
        let mut game = talking(&OPS);
        game.inventory[assets::CARD_CASE] = 1;
        let bear = assets::CARD_IDS.iter().position(|&c| c == "bear-card");
        let bear = bear.unwrap();
        game.cards.set(bear, 2);
        tap(&mut game, A);
        assert!(game.give.is_some(), "the Cards didn't open");
        // To the bear, its copies, the worst chosen; asked: no, then yes.
        game.give.as_mut().unwrap().grid.cursor = bear;
        for _ in 0..3 {
            tap(&mut game, A);
        }
        assert_eq!(game.cards.count(bear), 2, "given on no");
        tap(&mut game, A);
        tap(&mut game, Buttons { down: true, ..NONE });
        tap(&mut game, A);
        let scales = game.inventory[assets::SCALE];
        assert_eq!((game.cards.count(bear), scales), (1, 7));
        // The last one is kept.
        tap(&mut game, A);
        assert_eq!(game.cards.count(bear), 1, "gave the last one");
        // A card's worth its kind's strength and a point for each level.
        game.cards.add(cards::Card {
            exp: cards::LEVELS[1],
            ..cards::Card::plain(bear)
        });
        let best = game.cards.of(bear)[0];
        assert_eq!(case::worth(&game.cards, best), 7 + 2);
        tap(&mut game, Buttons { b: true, ..NONE });
        assert!(game.give.is_none());
        let text = game.dialogue.as_ref().map(|d| d.text);
        assert_eq!(text, Some("Thanks."));
    }

    /// `(leave …)` takes anyone but the last one out of the party, gear
    /// into the bag; the next one leads. `(join …)` brings them back as
    /// they were.
    #[test]
    fn leaving_the_party_and_coming_back() {
        static OPS: [Op; 6] = [
            Op::Leave(0),
            Op::Leave(1),
            Op::Wait(10),
            Op::Join(0),
            Op::Join(1),
            Op::End,
        ];
        let map: &'static MapData = Box::leak(Box::new(MapData {
            npcs: Box::leak(Box::new([NpcDef {
                ops: &OPS,
                ..NPC_MAP.npcs[0]
            }])),
            ..NPC_MAP
        }));
        let mut game = Game::with_map(Map::new(map), Point::new(40, 38));
        game.player.dir = Dir::Up;
        game.party[0].attack = 99;
        let _ = game.party.push(Stats::new(1));
        let gear = game.party[0]
            .worn(Slot::Weapon)
            .expect("the hero comes armed");
        let had = game.inventory[gear];
        game.update(NONE);
        assert_eq!(game.followers.len(), 1);
        game.update(A);
        game.update(NONE);
        assert_eq!(game.party.len(), 1, "the hero didn't leave, or Rin did");
        assert_eq!(game.party[0].character, 1);
        let rin = assets::CHARACTERS[1].sprite;
        let leads = matches!(game.player.sprite, Sprite::Character(s) if core::ptr::eq(s, rin));
        assert!(leads, "Rin leads");
        assert_eq!(game.inventory[gear], had + 1, "his gear's gone");
        assert!(game.followers.is_empty(), "still following");
        for _ in 0..12 {
            game.update(NONE);
        }
        let party: Vec<_> = game.party.iter().map(|s| (s.character, s.attack)).collect();
        let rin = assets::CHARACTERS[1].attack;
        assert_eq!(
            party,
            [(1, rin), (0, 99)],
            "back as he was, Rin still leading"
        );
        assert_eq!(
            game.party[1].worn(Slot::Weapon),
            None,
            "his gear's in the bag"
        );
        assert!(game.bench.is_empty());
    }

    #[test]
    fn a_talks_and_closes_the_text() {
        let mut game = game();
        game.update(A);
        assert_eq!(
            game.dialogue.as_ref().map(|d| d.text),
            Some("Hello there, traveller!")
        );
        assert_eq!(game.npcs[0].actor.dir, Dir::Down, "should face the player");
        game.update(NONE);
        game.update(A); // shows the whole text
        game.update(NONE);
        game.update(A); // closes it
        assert!(game.dialogue.is_none());
    }

    #[test]
    fn walking_away_closes_the_text() {
        let mut game = game();
        game.update(A);
        assert!(game.dialogue.is_some());
        let start = game.player.feet();
        for _ in 0..60 {
            game.update(Buttons { down: true, ..NONE });
        }
        assert!(
            game.player.feet().y > start.y + 40,
            "the player should keep walking"
        );
        assert!(game.dialogue.is_none());
    }

    #[test]
    fn npcs_stop_for_the_player() {
        let mut game = game();
        let start = game.npcs[1].actor.feet();
        // Stand in the walker's way.
        game.player.pos = (Point::new(8, 54) - Point::new(8, 14)) * SUBPX;
        for _ in 0..600 {
            game.update(NONE);
        }
        let walker = &game.npcs[1].actor;
        assert!(walker.feet().y > start.y, "should have walked");
        assert!(
            !overlaps(&walker.hitbox(), &game.player.hitbox()),
            "walked into the player"
        );
    }
}

#[cfg(test)]
mod item_tests {
    use super::*;
    use crate::{
        assets::{ITEMS, Level, MapData},
        items::{Effect, Stat},
        npc::{NpcDef, Op},
        tests::item_index,
    };

    static OPEN: [u8; 64] = [0; 64];

    /// A chest with two of item 0 that flag 0 remembers as open, like the
    /// ones `build.rs` makes.
    static CHEST_MAP: MapData = MapData {
        birds: &[],
        leaves: 0,
        clouds: 0,
        rain: false,
        overworld: false,
        dark: false,
        torches: &[],
        width: 8,
        height: 8,
        levels: &[Level {
            layers: &[],
            collision: &OPEN,
            ground: 0,
        }],
        above: &[],
        zones: &[],
        fishing: &[],
        lying: &[],
        flowing: &[],
        plates: &[],
        gaps: &[],
        warps: &[],
        music: None,
        exit: None,
        id: "test",
        name: "Test",
        npcs: &[NpcDef {
            name: "chest",
            sprite: Sprite::Chest { open: false },
            poses: None,
            chest: Some(0),
            opened: None,
            plot: None,
            monster: None,
            feet: Point::new(40, 30),
            level: 0,
            dir: Dir::Down,
            ops: &[
                Op::JumpIf {
                    flag: 0,
                    value: true,
                    target: 5,
                },
                Op::Set(0),
                Op::Give(0, 2),
                Op::Say("Got it!"),
                Op::End,
                Op::Say("It's empty."),
                Op::End,
            ],
            start: None,
            talk: Some(0),
            touch: None,
            when: None,
            unless: None,
            defeated: None,
            reach: 0,
            ambush: false,
            random: false,
            push: false,
            secret: false,
            events: &[],
            away: None,
        }],
    };

    /// Someone who hands over a card.
    static CARD_GIVER: MapData = MapData {
        npcs: &[NpcDef {
            name: "giver",
            sprite: Sprite::Hidden(Size::new(16, 16)),
            chest: None,
            opened: None,
            plot: None,
            ops: &[Op::GiveCard(0, 2), Op::End],
            ..CHEST_MAP.npcs[0]
        }],
        ..CHEST_MAP
    };

    /// Without the Cards item no card comes in; with it, they do, with a
    /// note.
    #[test]
    fn cards_need_the_case() {
        let mut game = Game::with_map(Map::new(&CARD_GIVER), Point::new(40, 38));
        game.player.dir = Dir::Up;
        tap(&mut game, A);
        assert_eq!(game.cards.count(0), 0, "got a card without the case");
        assert!(game.notes.is_empty());
        game.inventory[assets::CARD_CASE] = 1;
        tap(&mut game, A);
        assert_eq!(game.cards.count(0), 2);
        assert_eq!(game.notes.front(), Some(&Note::Got(Gain::Card(0), 2)));
    }

    static CARD_PLAYER: MapData = MapData {
        npcs: &[NpcDef {
            name: "mira",
            sprite: Sprite::Hidden(Size::new(16, 16)),
            chest: None,
            opened: None,
            plot: None,
            ops: &[
                Op::Cards {
                    who: "mira",
                    deck: &[1, 2, 3],
                    skill: (0, 0),
                    friendly: false,
                },
                Op::End,
            ],
            ..CHEST_MAP.npcs[0]
        }],
        ..CHEST_MAP
    };

    /// A script deals: the music changes, the game plays out, a card
    /// changes hands, and the script goes on. A card they win they keep for
    /// next time; the game is counted.
    #[test]
    fn a_game_of_cards_from_a_script() {
        let mut game = Game::with_map(Map::new(&CARD_PLAYER), Point::new(40, 38));
        game.player.dir = Dir::Up;
        game.inventory[assets::CARD_CASE] = 1;
        game.cards.set(0, 5);
        // A point short of a level each.
        for card in &mut game.cards.0 {
            card.exp = cards::LEVELS[0] - 1;
        }
        tap(&mut game, A);
        assert!(game.duel.is_some());
        assert!(
            game.take_audio()
                .contains(&AudioEvent::Music(assets::CARD_MUSIC))
        );
        for _ in 0..10_000 {
            if game.duel.is_none() {
                break;
            }
            tap(&mut game, A);
        }
        assert!(game.duel.is_none(), "never ended");
        tap(&mut game, NONE);
        assert_eq!(game.fight, Fight::None, "the script went on");
        assert!(game.hand.iter().all(|&(c, _)| c == 0));
        let mira = save::hash(b"mira");
        let total = game.cards.total();
        match total {
            4 => assert!(
                game.taken.len() == 1 && game.taken[0].0 == mira && game.taken[0].1.card == 0
            ),
            6 => {
                assert!(game.taken.is_empty() && game.cards.counts()[1..4].iter().sum::<u8>() == 1)
            }
            _ => assert_eq!(total, 5, "a draw"),
        }
        // Each played a game: a point each, more for each card it turned;
        // up a level, each with a note.
        let played = game.cards.0.iter().chain(game.taken.iter().map(|t| &t.1));
        assert!(played.filter(|c| c.card == 0).all(|c| c.level() == 1));
        let level =
            |n: &Note| matches!(n, Note::Line(text, ..) if text.contains("level 1, strength"));
        assert!(game.notes.iter().any(level), "{:?}", game.notes);
        // A win against them counted, and nothing else.
        let won = usize::from(total == 6);
        assert_eq!(
            game.wins.iter().map(|w| usize::from(w.1)).sum::<usize>(),
            won
        );
    }

    /// A card with no room for it is lost: a trap says so.
    #[test]
    fn no_room_for_a_card_traps() {
        let mut game = Game::with_map(Map::new(&CARD_PLAYER), Point::new(40, 38));
        for _ in 0..cards::MAX_CARDS {
            game.cards.add(cards::Card::plain(0));
        }
        game.update(Buttons::default());
        assert!(game.take_traps().is_empty());
        game.cards.add(cards::Card::plain(1));
        game.update(Buttons::default());
        assert_eq!(
            game.take_traps()[..],
            ["cards: no room for another, it's lost"]
        );
        assert_eq!(game.cards.count(1), 0);
    }

    /// Cards they win go on a list, oldest dropped when it's full, and
    /// come off it when won back.
    #[test]
    fn cards_change_hands() {
        let mut game = Game::with_map(Map::new(&CARD_PLAYER), Point::new(40, 38));
        let mira = save::hash(b"mira");
        let end = |game: &mut Game, outcome| {
            game.duel = Some(Duel::new(&[1], &[], (0, 0, 0), false, &game.cards, &[], 1));
            game.fight = Fight::Cards {
                who: "mira",
                deck: &[1],
                skill: (0, 0),
                friendly: false,
            };
            game.end_duel(outcome);
        };
        use cards::{Card, Side};
        // The player's at `i`, lost; theirs, `card`, won.
        let lost = |game: &Game, i: usize| {
            let p = game.cards.0[i].placed(Side::You, i as u8);
            duel::Outcome::Lost(Some(p))
        };
        let won =
            |card: Card| duel::Outcome::Won(Some(card.placed(Side::Them, cards::Placed::NONE)));
        let (plain, levelled) = (
            Card::plain(0),
            Card {
                exp: 13,
                arrows: 0x11,
                card: 0,
            },
        );
        game.cards.set(0, 2);
        game.cards.add(levelled);
        let outcome = lost(&game, 2);
        end(&mut game, outcome);
        assert_eq!(
            (game.cards.count(0), &game.taken[..]),
            (2, &[(mira, levelled)][..])
        );
        assert_eq!(game.fight, Fight::Fought(Some(false)));
        // Won back as it was; one of the same kind but not that one isn't.
        end(&mut game, won(plain));
        assert_eq!(game.taken.len(), 1, "won back what wasn't theirs");
        end(&mut game, won(levelled));
        assert_eq!(game.cards.0.last(), Some(&levelled));
        assert!(game.taken.is_empty(), "won back");
        assert_eq!(game.notes.back(), Some(&Note::Got(Gain::Card(0), 1)));
        // Full: the oldest one the player still has goes, not the oldest.
        let (one, two) = (Card::plain(1), Card::plain(2));
        game.taken = core::iter::repeat_n((7, one), duel::TAKEN).collect();
        game.taken[0] = (7, two);
        game.cards.set(1, 1);
        game.cards.set(2, 0);
        let outcome = lost(&game, 0);
        end(&mut game, outcome);
        assert_eq!(game.taken.len(), duel::TAKEN);
        assert_eq!(game.taken[..2], [(7, two), (7, one)], "the only 2 stays");
        assert_eq!(game.taken.last(), Some(&(mira, plain)));
        // None the player has: the oldest.
        game.cards.set(1, 0);
        game.cards.set(0, 2);
        game.taken = core::iter::repeat_n((7, one), duel::TAKEN).collect();
        game.taken[0] = (7, two);
        let outcome = lost(&game, 0);
        end(&mut game, outcome);
        assert_eq!(game.taken[0], (7, one));
        // Backing out isn't losing.
        let cards = game.cards.clone();
        end(&mut game, duel::Outcome::Quit);
        assert_eq!((game.fight, game.cards), (Fight::Fought(None), cards));
    }

    /// Chests with a card on any map stay shut until there's a case to
    /// keep it in: their scripts check for it before giving.
    #[test]
    fn card_chests_wait_for_the_case() {
        let chests = assets::MAPS
            .iter()
            .flat_map(|m| m.npcs)
            .filter(|n| n.chest.is_some() && n.ops.iter().any(|op| matches!(op, Op::GiveCard(..))));
        for chest in chests {
            let checks = chest.ops.iter().any(|op| {
                matches!(op, Op::JumpIfHas { item, .. } if usize::from(*item) == assets::CARD_CASE)
            });
            assert!(checks, "a card chest opens without the case");
        }
    }

    pub(crate) fn tap(game: &mut Game, button: Buttons) {
        game.update(button);
        game.update(Buttons::default());
    }

    const A: Buttons = Buttons { a: true, ..NONE };
    const X: Buttons = Buttons { x: true, ..NONE };
    const NONE: Buttons = Buttons {
        up: false,
        down: false,
        left: false,
        right: false,
        center: false,
        a: false,
        b: false,
        x: false,
        y: false,
        repeat: false,
    };

    #[test]
    fn chest_gives_its_item_once() {
        const {
            assert!(
                assets::ITEM_COUNT > 0 && assets::FLAG_COUNT > 0,
                "needs an item and a flag"
            )
        };
        let mut game = Game::with_map(Map::new(&CHEST_MAP), Point::new(40, 38));
        game.player.dir = Dir::Up;
        tap(&mut game, A);
        let audio = game.take_audio();
        assert!(
            audio.contains(&AudioEvent::Sfx(Sfx::Item))
                && audio.contains(&AudioEvent::Sfx(Sfx::Talk))
        );
        assert_eq!(game.notes.front(), Some(&Note::Got(Gain::Item(0), 2)));
        assert_eq!(game.dialogue.as_ref().map(|d| d.text), Some("Got it!"));
        assert_eq!(game.inventory[0], 2);
        // Held up, gear or not.
        assert!(!matches!(assets::ITEMS[0].effect, items::Effect::Equip(..)));
        assert_eq!(game.holding.map(|(item, _)| item), Some(0));
        assert!(matches!(
            game.npcs[0].actor.sprite,
            Sprite::Chest { open: true }
        ));
        // A puts the note away first, and nothing else.
        let page = game.dialogue.as_ref().map(Dialogue::page_id);
        tap(&mut game, A);
        assert!(game.notes.is_empty());
        assert_eq!(game.dialogue.as_ref().map(Dialogue::page_id), page);
        tap(&mut game, A); // shows the rest
        tap(&mut game, A); // closes
        assert!(game.dialogue.is_none());
        while game.holding.is_some() {
            game.update(Buttons::default());
        }
        tap(&mut game, A);
        assert_eq!(game.dialogue.as_ref().map(|d| d.text), Some("It's empty."));
        assert_eq!(game.inventory[0], 2);
        // Left alone, a note goes away by itself.
        let _ = game.notes.push_back(Note::Got(Gain::Item(0), 1));
        for _ in 0..NOTE_TICKS {
            game.update(Buttons::default());
        }
        assert!(game.notes.is_empty(), "the note stays up");
    }

    /// A shopkeeper selling the first item, with something to say before
    /// and after.
    static SHOP_MAP: MapData = MapData {
        birds: &[],
        leaves: 0,
        clouds: 0,
        rain: false,
        overworld: false,
        dark: false,
        torches: &[],
        npcs: &[NpcDef {
            name: "shopkeeper",
            sprite: Sprite::Character(assets::NINJA),
            chest: None,
            opened: None,
            plot: None,
            ops: &[
                Op::Say("Welcome!"),
                Op::Shop(&[(0, SHOP_PRICE)]),
                Op::Say("Come again!"),
                Op::End,
            ],
            ..CHEST_MAP.npcs[0]
        }],
        ..CHEST_MAP
    };

    /// A door that wants the first key item: walking into it asks for it.
    static DOOR_MAP: MapData = MapData {
        birds: &[],
        leaves: 0,
        clouds: 0,
        rain: false,
        overworld: false,
        dark: false,
        torches: &[],
        npcs: &[NpcDef {
            name: "door",
            sprite: Sprite::Tile(1),
            chest: None,
            opened: None,
            plot: None,
            ops: &[
                Op::Use {
                    items: &[KEY as u16],
                    title: None,
                    otherwise: None,
                    pairs: &[],
                },
                Op::Take(KEY as u16, 1),
                Op::Hide,
                Op::End,
            ],
            talk: None,
            touch: Some(0),
            ..CHEST_MAP.npcs[0]
        }],
        ..CHEST_MAP
    };
    /// The first key item.
    const KEY: usize = {
        let mut i = 0;
        while !matches!(ITEMS[i].effect, Effect::Key) {
            i += 1;
        }
        i
    };

    #[test]
    fn a_locked_door_asks_for_its_key() {
        let up = Buttons { up: true, ..NONE };
        let walk_into = |game: &mut Game| {
            for _ in 0..20 {
                game.update(up);
            }
        };
        // Without the key: everything's greyed out, A does nothing, B leaves.
        let mut game = Game::with_map(Map::new(&DOOR_MAP), Point::new(40, 46));
        game.inventory[0] = 1;
        walk_into(&mut game);
        assert!(game.menu.is_some(), "no item picker");
        tap(&mut game, A);
        assert!(game.menu.is_some());
        // B while still pushing up: no new picker until the next bump.
        game.update(Buttons { b: true, ..up });
        assert!(game.menu.is_none());
        assert!(!game.npcs[0].hidden);
        walk_into(&mut game);
        assert!(game.menu.is_none(), "the picker came back by itself");
        // With the key, after stepping back: A opens the door.
        game.inventory[KEY] = 1;
        for _ in 0..10 {
            game.update(Buttons { down: true, ..NONE });
        }
        walk_into(&mut game);
        assert!(game.menu.is_some());
        tap(&mut game, A);
        tap(&mut game, NONE);
        assert!(game.menu.is_none());
        assert!(game.npcs[0].hidden, "the door is still there");
        assert_eq!(game.inventory[KEY], 0);
    }

    /// What the shop on [`SHOP_MAP`] asks for the first item, not its own
    /// price.
    const SHOP_PRICE: u16 = 7;

    /// A shop sells at its prices; it buys back at half the item's own.
    #[test]
    fn shops_buy_and_sell() {
        let own = ITEMS[0].price.expect("the first item has a price");
        assert_ne!(own, SHOP_PRICE);
        let price = u32::from(SHOP_PRICE);
        let mut game = Game::with_map(Map::new(&SHOP_MAP), Point::new(40, 38));
        game.player.dir = Dir::Up;
        game.gold = 3 * price + 1;
        tap(&mut game, A);
        assert_eq!(game.dialogue.as_ref().map(|d| d.text), Some("Welcome!"));
        while game.dialogue.is_some() {
            tap(&mut game, A);
        }
        let (left, right) = (
            Buttons { left: true, ..NONE },
            Buttons {
                right: true,
                ..NONE
            },
        );
        // The shop opens on Buy: A asks how many, from one up to what the
        // gold pays for, and A again buys them.
        tap(&mut game, NONE);
        assert!(game.menu.is_some(), "no shop");
        tap(&mut game, A);
        for _ in 0..4 {
            tap(&mut game, right);
        }
        tap(&mut game, left);
        tap(&mut game, A);
        assert_eq!((game.gold, game.inventory[0]), (price + 1, 2));
        assert!(game.take_audio().contains(&AudioEvent::Sfx(Sfx::Coin)));
        // B backs out of it.
        tap(&mut game, A);
        tap(&mut game, Buttons { b: true, ..NONE });
        assert!(game.menu.is_some(), "left the shop");
        assert_eq!(game.inventory[0], 2);
        tap(&mut game, A);
        tap(&mut game, A);
        // Not enough for another.
        tap(&mut game, A);
        tap(&mut game, A);
        assert_eq!((game.gold, game.inventory[0]), (1, 3));
        // Sell them back for half their own price.
        tap(&mut game, right);
        tap(&mut game, A);
        tap(&mut game, Buttons { up: true, ..NONE });
        tap(&mut game, A);
        assert_eq!(game.inventory[0], 0);
        assert_eq!(game.gold, 1 + 3 * u32::from((own / 2).max(1)));
        // Leaving lets the shopkeeper finish.
        tap(&mut game, Buttons { b: true, ..NONE });
        assert!(game.menu.is_none());
        tap(&mut game, NONE);
        assert_eq!(game.dialogue.as_ref().map(|d| d.text), Some("Come again!"));
    }

    #[test]
    fn the_party_window_shows_what_an_item_would_do() {
        let (potion, heal) = ITEMS
            .iter()
            .enumerate()
            .find_map(|(i, item)| match item.effect {
                Effect::Heal(hp) => Some((i, hp)),
                _ => None,
            })
            .expect("a healing item");
        let mut stats = Stats::new(0);
        stats.hp = 1;
        assert_eq!(stats.effect_of(potion), Some(("HP", 1, 1 + heal)));
        stats.hp = stats.max_hp - 1;
        let full = stats.max_hp;
        assert_eq!(stats.effect_of(potion), Some(("HP", full - 1, full)));
    }

    #[test]
    fn potions_heal_in_the_menu() {
        let potion = ITEMS
            .iter()
            .position(|item| matches!(item.effect, Effect::Heal(_)))
            .expect("a healing item");
        let mut game = crate::npc_tests::open_ground();
        game.inventory[potion] = 1;
        game.party[0].hp = 1;
        tap(&mut game, X);
        assert!(game.menu.is_some());
        // A picks the potion and asks who gets it, A again uses it.
        tap(&mut game, A);
        assert_eq!(game.party[0].hp, 1, "used without choosing who gets it");
        tap(&mut game, A);
        assert!(game.party[0].hp > 1, "should heal");
        assert_eq!(game.inventory[potion], 0);

        // At full HP the potion stays, and so does the party window.
        game.inventory[potion] = 1;
        game.party[0].hp = game.party[0].max_hp;
        tap(&mut game, A);
        tap(&mut game, A);
        assert_eq!(game.inventory[potion], 1);
        assert!(game.take_audio().contains(&AudioEvent::Sfx(Sfx::Denied)));
    }

    /// Holding down in a list moves once, then after a moment on and on,
    /// up to its end; not in a menu opened while walking, until pressed
    /// again.
    #[test]
    fn holding_down_scrolls_lists() {
        let mut game = crate::npc_tests::open_ground();
        game.inventory[..10].fill(1);
        let down = Buttons {
            down: true,
            ..Default::default()
        };
        let moves = |game: &mut Game, input: Buttons, ticks: u16| {
            let mut n = 0;
            for _ in 0..ticks {
                game.update(input);
                let cursor = AudioEvent::Sfx(Sfx::Cursor);
                n += game.take_audio().iter().filter(|&&e| e == cursor).count();
            }
            n
        };
        tap(&mut game, X);
        assert_eq!(moves(&mut game, down, REPEAT_DELAY), 1, "before the repeat");
        assert_eq!(moves(&mut game, down, 3 * REPEAT_EVERY), 3);
        // Held, it stops at the end; pressed again, it goes round.
        let items = game.inventory.iter().filter(|&&n| n > 0).count();
        moves(&mut game, down, 20 * REPEAT_EVERY);
        assert_eq!(game.menu.as_ref().unwrap().cursor(), items - 1);
        game.update(Buttons::default());
        assert_eq!(moves(&mut game, down, 1), 1);
        assert_eq!(game.menu.as_ref().unwrap().cursor(), 0, "didn't go round");
        tap(&mut game, Buttons { b: true, ..NONE });
        assert!(game.menu.is_none());
        // Walking down, then the menu opens.
        moves(&mut game, down, 40);
        moves(&mut game, Buttons { x: true, ..down }, 1);
        assert!(game.menu.is_some());
        assert_eq!(
            moves(&mut game, down, 3 * REPEAT_DELAY),
            0,
            "scrolled by itself"
        );
    }

    /// Something that heals all, from the menu: everyone gets it, whoever
    /// has the cursor; at full HP it stays.
    #[test]
    fn heal_all_in_the_menu() {
        let medipack = ITEMS
            .iter()
            .position(|item| matches!(item.effect, Effect::HealAll(_)))
            .expect("an item that heals all");
        let Effect::HealAll(heal) = ITEMS[medipack].effect else {
            unreachable!()
        };
        let mut game = crate::npc_tests::open_ground();
        let _ = game.party.push(Stats::new(1));
        game.inventory[medipack] = 2;
        game.party[0].hp = 1;
        game.party[1].hp = game.party[1].max_hp - 1;
        tap(&mut game, X);
        tap(&mut game, A);
        tap(&mut game, A);
        assert_eq!(game.party[0].hp, 1 + heal);
        assert_eq!(game.party[1].hp, game.party[1].max_hp);
        assert_eq!(game.inventory[medipack], 1);
        for stats in &mut game.party {
            stats.hp = stats.max_hp;
        }
        tap(&mut game, A);
        assert_eq!(game.inventory[medipack], 1, "used at full HP");
    }

    /// Food doesn't reach the fallen; ginseng does, and only them.
    #[test]
    fn reviving_the_fallen() {
        let id = |id| assets::ITEM_IDS.iter().position(|&i| i == id).unwrap();
        let (onigiri, herb) = (id("onigiri"), id("ginseng"));
        let Effect::Revive(hp) = ITEMS[herb].effect else {
            panic!("the herb doesn't revive");
        };
        let mut inventory = [0; assets::ITEM_COUNT];
        (inventory[onigiri], inventory[herb]) = (1, 2);
        let mut rin = Stats::new(1);
        rin.hp = 0;
        assert_eq!(
            rin.use_item(&mut inventory, onigiri),
            "Needs reviving first."
        );
        assert_eq!((rin.hp, inventory[onigiri]), (0, 1));
        rin.use_item(&mut inventory, herb);
        assert_eq!((rin.hp, inventory[herb]), (hp, 1));
        assert_eq!(rin.use_item(&mut inventory, herb), "Still standing.");
        assert_eq!(inventory[herb], 1);
    }

    /// Spring Water gives MP back, up to the most, not to the fallen.
    #[test]
    fn spring_water_gives_mp() {
        let water = item_index("spring-water");
        let Effect::Mp(mp) = ITEMS[water].effect else {
            panic!("it gives no MP");
        };
        let mut inventory = [0; assets::ITEM_COUNT];
        inventory[water] = 3;
        let mut rin = Stats::new(1);
        rin.mp = 1;
        assert_eq!(
            rin.use_item(&mut inventory, water),
            format!("+{mp} MP").as_str()
        );
        assert_eq!((rin.mp, inventory[water]), (1 + mp, 2));
        rin.mp = rin.max_mp;
        assert_eq!(rin.use_item(&mut inventory, water), "MP is full.");
        (rin.hp, rin.mp) = (0, 0);
        assert_eq!(rin.use_item(&mut inventory, water), "Needs reviving first.");
        assert_eq!((rin.mp, inventory[water]), (0, 2));
    }

    /// The items that are worn in `slot`, with what they add.
    fn gear(slot: Slot) -> Vec<(usize, u16)> {
        ITEMS
            .iter()
            .enumerate()
            .filter_map(|(i, item)| match item.effect {
                Effect::Equip(s, Stat::Attack, n) if s == slot => Some((i, n)),
                _ => None,
            })
            .collect()
    }

    #[test]
    fn gear_raises_a_stat_and_swaps_with_whats_on() {
        let weapons = gear(Slot::Weapon);
        let [(first, a), (second, b), ..] = weapons[..] else {
            panic!("needs two weapons that raise attack");
        };
        let mut inventory = [0; assets::ITEM_COUNT];
        (inventory[first], inventory[second]) = (1, 1);
        let mut stats = Stats::new(0);
        stats.unequip(&mut inventory, Slot::Weapon);
        inventory[first] = 1;
        let base = stats.get(Stat::Attack);
        assert_eq!(stats.effect_of(first), Some(("ATK", base, base + a)));
        stats.use_item(&mut inventory, first);
        assert_eq!(stats.get(Stat::Attack), base + a);
        assert_eq!(inventory[first], 0);
        // The second weapon replaces the first, which goes back in the bag.
        stats.use_item(&mut inventory, second);
        assert_eq!(stats.get(Stat::Attack), base + b);
        assert_eq!((inventory[first], inventory[second]), (1, 0));
        assert!(stats.unequip(&mut inventory, Slot::Weapon));
        assert_eq!(stats.get(Stat::Attack), base);
        assert_eq!(inventory[second], 1);
        assert!(!stats.unequip(&mut inventory, Slot::Weapon));
        assert!(
            !assets::CONSUMABLES.contains(&(first as u16)),
            "gear in battle"
        );
    }

    /// Besides the stat it raises, gear lists every other one that
    /// changes, with the piece it comes from: its own trade-off, or what
    /// comes off.
    #[test]
    fn swapping_gear_shows_what_else_changes() {
        let (boots, ring, mail) = (
            item_index("swift-boots"),
            item_index("guard-ring"),
            item_index("chain-mail"),
        );
        let mut inventory = [1; assets::ITEM_COUNT];
        let mut stats = Stats::new(0);
        let (def, spd) = (stats.get(Stat::Defense), stats.get(Stat::Speed));
        // Chain mail: DEF up, SPD down, its own.
        let mut others = stats.side_effects(Slot::Armor, Some(mail));
        assert_eq!(others.pop(), Some((mail, "SPD", spd, spd - 1)));
        assert!(others.is_empty());
        // Boots, then a ring over them: SPD goes with the boots, and their
        // DEF down too, not listed, DEF is the ring's line.
        stats.use_item(&mut inventory, boots);
        assert_eq!(stats.get(Stat::Defense), def - 1);
        let mut others = stats.side_effects(Slot::Accessory, Some(ring));
        assert_eq!(others.pop(), Some((boots, "SPD", spd + 3, spd)));
        assert!(others.is_empty());
        assert_eq!(stats.effect_of(ring), Some(("DEF", def - 1, def + 6)));
        // Taking them off: DEF back up too.
        let mut others = stats.side_effects(Slot::Accessory, None);
        assert_eq!(others.pop(), Some((boots, "DEF", def - 1, def)));
        // The same again changes nothing.
        assert!(stats.side_effects(Slot::Accessory, Some(boots)).is_empty());
        let mut effect = heapless::String::<24>::new();
        ITEMS[boots].write_effect(&mut effect);
        assert_eq!(effect, "SPD +3, DEF -1");
    }

    #[test]
    fn gear_goes_on_from_items_and_off_from_status() {
        let (weapon, _) = gear(Slot::Weapon)[0];
        let mut game = crate::npc_tests::open_ground();
        game.party[0].unequip(&mut [0; assets::ITEM_COUNT], Slot::Weapon);
        game.inventory[weapon] = 1;
        tap(&mut game, X);
        // The weapon is the only item: A picks it, A again puts it on.
        tap(&mut game, A);
        tap(&mut game, A);
        assert_eq!(game.party[0].worn(Slot::Weapon), Some(weapon));
        assert_eq!(game.inventory[weapon], 0);
        assert!(game.take_audio().contains(&AudioEvent::Sfx(Sfx::Equip)));
        // Status: A moves to the gear, A on the weapon (first) lists what
        // fits; nothing's in the bag, so the cursor is on Remove: A.
        let right = Buttons {
            right: true,
            ..NONE
        };
        tap(&mut game, right);
        tap(&mut game, A);
        tap(&mut game, A);
        tap(&mut game, A);
        assert_eq!(game.party[0].worn(Slot::Weapon), None);
        assert_eq!(game.inventory[weapon], 1);
        // Now it's in the bag: the cursor starts on it, A puts it back on.
        tap(&mut game, A);
        tap(&mut game, A);
        assert_eq!(game.party[0].worn(Slot::Weapon), Some(weapon));
        assert_eq!(game.inventory[weapon], 0);
        // Remove on an empty slot does nothing; B leaves the list.
        let (b, down, up) = (
            Buttons { b: true, ..NONE },
            Buttons { down: true, ..NONE },
            Buttons { up: true, ..NONE },
        );
        tap(&mut game, down);
        tap(&mut game, A);
        tap(&mut game, up);
        game.take_audio();
        tap(&mut game, A);
        assert!(game.take_audio().contains(&AudioEvent::Sfx(Sfx::Denied)));
        assert_eq!(game.party[0].worn(Slot::Armor), None);
        tap(&mut game, b);
        // B goes back to paging the party, another B closes.
        tap(&mut game, b);
        assert!(game.menu.is_some());
        tap(&mut game, b);
        assert!(game.menu.is_none());
    }

    #[test]
    fn b_backs_out_of_the_party_window() {
        let mut game = crate::npc_tests::open_ground();
        game.inventory[0] = 1;
        game.party[0].hp = 1;
        tap(&mut game, X);
        tap(&mut game, A);
        let b = Buttons { b: true, ..NONE };
        tap(&mut game, b);
        assert!(game.menu.is_some(), "B should only close the party window");
        assert_eq!(
            (game.inventory[0], game.party[0].hp),
            (1, 1),
            "used the item"
        );
        tap(&mut game, b);
        assert!(game.menu.is_none());
    }

    #[test]
    fn menu_pauses_the_game() {
        let mut game = crate::npc_tests::open_ground();
        tap(&mut game, X);
        let before = game.player.pos;
        for _ in 0..30 {
            game.update(Buttons { down: true, ..NONE });
        }
        assert_eq!(game.player.pos, before);
        tap(&mut game, Buttons { b: true, ..NONE });
        assert!(game.menu.is_none());
    }
    /// A Gold Turnip opens from the menu into honey, a scroll or its card,
    /// the card only with the Cards.
    #[test]
    fn a_gold_turnip_opens_into_something() {
        use crate::tests::{PRESS_A, tap};
        let mut game = Game::with_map(Map::new(&CHEST_MAP), Point::new(40, 70));
        let turnip = item_index("gold-turnip");
        let card = assets::CARD_IDS
            .iter()
            .position(|&c| c == "gold-turnip-card")
            .unwrap();
        let items::Effect::Random(choices) = assets::ITEMS[turnip].effect else {
            panic!("not something to open");
        };
        let what: std::vec::Vec<Gain> = choices.iter().map(|&(g, _)| g).collect();
        game.inventory[turnip] = 200;
        for _ in 0..100 {
            game.open(turnip);
        }
        assert_eq!(game.inventory[turnip], 100);
        assert_eq!(game.cards.count(card), 0, "a card without the Cards");
        game.inventory[assets::CARD_CASE] = 1;
        for _ in 0..100 {
            game.open(turnip);
        }
        assert!(game.cards.count(card) > 0, "never the card");
        let got: u32 = (0..assets::ITEM_COUNT)
            .filter(|&i| i != turnip && i != assets::CARD_CASE)
            .map(|i| u32::from(game.inventory[i]))
            .sum();
        assert_eq!(got + u32::from(game.cards.count(card)), 200);
        assert!(what.contains(&Gain::Item(item_index("honey"))));
        // From the menu: A on it.
        game.inventory[turnip] = 2;
        game.menu = Some(Menu::new(None));
        let left = game.inventory[turnip];
        let at = (0..assets::ITEM_COUNT)
            .filter(|&i| game.inventory[i] > 0)
            .position(|i| i == turnip);
        for _ in 0..at.unwrap() {
            tap(
                &mut game,
                Buttons {
                    down: true,
                    ..Buttons::default()
                },
            );
        }
        game.notes.clear();
        // Asked first, no to begin with: that leaves it; yes opens it.
        tap(&mut game, PRESS_A);
        tap(&mut game, PRESS_A);
        assert_eq!(game.inventory[turnip], left, "opened without asking");
        assert!(game.menu.is_some(), "the menu closed");
        tap(&mut game, PRESS_A);
        tap(
            &mut game,
            Buttons {
                up: true,
                ..Buttons::default()
            },
        );
        tap(&mut game, PRESS_A);
        assert_eq!(game.inventory[turnip], left - 1);
        assert_eq!(game.notes.len(), 1, "no note of what came out");
        assert!(game.menu.is_some(), "the menu closed");
    }
}
