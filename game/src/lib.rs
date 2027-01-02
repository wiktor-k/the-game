//! Platform-independent game logic and rendering.
//!
//! Frontends call [`Game::update`] [`TICKS_PER_SECOND`] times per second and
//! [`Game::draw`] whenever they want a frame. The game draws into any
//! `DrawTarget<Color = Rgb565>` and adapts the visible area to its size.
#![cfg_attr(not(test), no_std)]

mod actor;
mod adpcm;
mod anim;
mod assets;
pub mod audio;
mod battle;
#[cfg(test)]
mod battle_tests;
#[cfg(test)]
mod bench;
mod birds;
#[cfg(test)]
mod call_tests;
#[cfg(test)]
mod card_bench;
mod cards;
mod case;
mod choosing;
mod cube;
mod dark;
mod days;
mod dialogue;
mod dice;
mod duel;
mod field;
#[cfg(test)]
mod field_tests;
mod fights;
mod fishing;
#[cfg(test)]
mod fixtures;
mod flow;
mod flute;
mod grown;
mod habits;
#[cfg(test)]
mod item_tests;
mod items;
mod journal;
mod leaves;
#[cfg(test)]
mod level_tests;
mod listing;
mod loading;
#[cfg(test)]
mod loose;
mod map;
mod melody;
mod menu;
mod menus;
mod mirror;
mod npc;
#[cfg(test)]
mod npc_tests;
mod pastimes;
mod poison;
mod prints;
mod rich;
mod runes;
mod save;
mod scene;
#[cfg(test)]
mod scripted;
#[cfg(test)]
mod shots;
mod single;
mod skills;
mod skip;
mod stealing;
mod sweep;
#[cfg(test)]
mod tests;
mod title;
#[cfg(debug_assertions)]
pub mod trace;
mod unseen;
mod update;
mod walking;
mod way;
mod weather;
mod wind;
#[cfg(test)]
mod world;

use core::fmt::Write;

use defs::MAX_NPCS;
use embedded_graphics::{prelude::*, primitives::Rectangle};

use actor::{Actor, Dir, Sprite};
use assets::{NINJA, Sfx, Warp};
use audio::{Around, AudioEvent};
use battle::{Battle, Pose};
use dialogue::Dialogue;
use dice::Dice;
use duel::{Duel, Taken};
use field::{Hints, Spark};
use fishing::Fishing;
use items::{Gain, MAX_PARTY, Party, Stats};
use journal::Journal;
use map::Map;
use menu::Menu;
use npc::{Fight, Npc, Pick, Sleep, World};
pub use save::{SAVE_SIZE, SLOTS};
use save::{Save, Slots};
use title::Title;
pub(crate) use ui::{self, scaled};
pub use ui::{Buttons, scaled::Scaled};

/// Logic updates per second.
pub const TICKS_PER_SECOND: u32 = 60;

/// Pixel scales cycled with the joystick press.
const SCALES: [u32; 3] = [1, 2, 3];
const DEFAULT_SCALE: usize = 1;
/// Ticks the joystick press must be held, without a direction, to change
/// the scale; easy to press by accident otherwise.
const ZOOM_HOLD: u32 = TICKS_PER_SECOND;
/// Up or down held in a list moves on by itself: after this many ticks,
/// then every few.
const REPEAT_DELAY: u16 = 24;
const REPEAT_EVERY: u16 = 5;

/// How far around Scan★ reveals what's hidden, in pixels.
const REVEAL: i32 = 56;
/// Ticks Scan★ shows in battle what a monster would take, once its look
/// is all in.
const HINT_TICKS: u16 = TICKS_PER_SECOND as u16;
/// What Scan★ shows on the map blinks: for how many ticks it's there, of how
/// many; what's in a chest, and how a song begins, long enough to read.
const PEEK_ITEM: (u32, u32) = (TICKS_PER_SECOND, TICKS_PER_SECOND * 3 / 2);
const PEEK_SONG: (u32, u32) = (TICKS_PER_SECOND * 5 / 2, TICKS_PER_SECOND * 3);

/// Whether `a` is within `r` pixels of `b`.
fn within(a: Point, b: Point, r: i32) -> bool {
    let d = a - b;
    d.x * d.x + d.y * d.y <= r * r
}

/// How many ticks the action buttons' hint takes to fade in or out.
const HINT_FADE: u8 = 8;

/// Gear got is held up this many ticks, rising half a pixel a tick for
/// the first of them, blinking for the last.
const HOLD_TICKS: u16 = 72;
/// Party members walk this many steps (pixels walked) behind each other.
const FOLLOW_GAP: usize = 16;
/// Asleep, ticks the screen takes to fade out, and back in.
const FADE: u16 = 30;
/// Ticks a hop takes, and how high it goes: see [`npc::Op::Hop`], and
/// monsters casting.
const HOP_TICKS: u8 = 16;
const HOP: i32 = 6;
/// A game loaded starts dark and silent: ticks the screen takes to light
/// up, and the music to come up.
const DAWN: u16 = TICKS_PER_SECOND as u16;
/// How far down from a bed's top the leader lies, and how much of them
/// shows: the head.
pub(crate) const TUCK: i32 = 3;
/// Steps run back after fleeing a battle, two a tick.
const RETREAT: usize = 2 * battle::FLEE_TICKS as usize;
/// How long a note like "Got Big Sword" stays up, and one of learning
/// something, which is easy to miss while walking off.
const NOTE_TICKS: u32 = 2 * TICKS_PER_SECOND;
const LONG_NOTE_TICKS: u32 = 4 * TICKS_PER_SECOND;
/// Ticks Scan★'s wave takes to start, and then its grey to come in; the
/// other way round on dispel.
const SCAN_RAMP: u8 = 30;
/// How long after a note like "Got Big Sword" X still opens the bag on it.
const RECENT_TICKS: u16 = 4 * TICKS_PER_SECOND as u16;
/// A line for the console, see [`Game::take_logs`].
pub type Log = heapless::String<96>;
/// The player's last steps kept, enough for everyone following.
const TRAIL: usize = FOLLOW_GAP * (MAX_PARTY - 1) + 1 + RETREAT;
/// Length of the fade between maps in ticks; the map changes halfway.
const TRANSITION: u8 = 24;

/// A note at the top for a moment, or till A: what was got, as (item or
/// card, how many); or a line, like what a battle won brought, icons in
/// it, scrolling if it doesn't fit, lingering if it's about learning, and
/// what it names got first.
#[derive(Clone, Debug, PartialEq, Eq)]
enum Note {
    Got(Gain, u8),
    Line(battle::Line, bool, Option<Opens>),
}

/// What X opens the menu on, just after it came: what was got, or this
/// entry of the journal, one of `ERRANDS`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Opens {
    Gain(Gain),
    Errand(u8),
}

impl Note {
    /// What X opens the menu on while it's up, or a moment after: what
    /// it's about, see [`Game::recent`].
    fn opens(&self) -> Option<Opens> {
        match self {
            Note::Got(gain, _) => Some(Opens::Gain(*gain)),
            Note::Line(.., opens) => *opens,
        }
    }

    /// How long it stays up on a view `width` wide: a line, long enough
    /// to scroll through once.
    fn ticks(&self, width: u32) -> u32 {
        match self {
            Note::Got(..) => NOTE_TICKS,
            Note::Line(text, long, _) => {
                let base = if *long { LONG_NOTE_TICKS } else { NOTE_TICKS };
                base.max(ui::marquee_ticks(rich::width(text), line_room(width)))
            }
        }
    }
}

/// How high someone hopping is, `t` ticks in.
fn hop(t: u16) -> i32 {
    let (t, all) = (i32::from(t), i32::from(HOP_TICKS));
    (4 * HOP * t * (all - t) / (all * all)).max(0)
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
    /// Whether the last of them isn't the map's own, see [`Game::bring`].
    guest: bool,
    birds: heapless::Vec<birds::Bird, { birds::MAX_BIRDS }>,
    leaves: leaves::Leaves,
    weather: weather::Weather,
    prints: prints::Prints,
    poison: poison::Poison,
    flags: [bool; assets::FLAG_COUNT],
    /// What `here:` names hold, see [`npc::Num::Held`]; none on entering a
    /// map.
    held: save::Held,
    /// It was raining here already, see [`Game::update_rain`].
    wet: bool,
    /// The places `spot:` names hold, see [`save::Spots`].
    spots: save::Spots,
    /// How many of each item the player has.
    inventory: [u8; assets::ITEM_COUNT],
    /// What in it hasn't been looked at yet.
    unseen: unseen::Unseen,
    /// The player's cards, once there are the Cards to keep them in.
    cards: cards::Collection,
    /// A game of cards going on, if any; the world waits meanwhile.
    duel: Option<Duel>,
    /// A game of liar's dice, if any; the world waits meanwhile.
    dice: Option<Dice>,
    /// How good the player's got their opponent at it to be, from 0: a win
    /// makes them one better, a loss one worse.
    dice_level: u8,
    /// How many nights the party's slept: what some shops sell goes by it.
    nights: u16,
    /// What the player's found out about timing blows.
    found: battle::Found,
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
    /// Favours asked and the main goal.
    journal: Journal,
    /// How well the last song on the Pan Flute was played, see
    /// [`melody::Grade::points`].
    grade: u8,
    /// The amount picked last, as a script's `(ask-money …)` or
    /// `(ask-item …)` asked.
    offered: u32,
    party: Party,
    /// Those along who aren't walking with it, nor fighting.
    waiting: items::Others,
    /// Those who left the party, to come back as they were.
    bench: items::Others,
    /// Who of those along walks being chosen.
    choosing: Option<choosing::Choosing>,
    dialogue: Option<Dialogue>,
    /// The start screen, when the game boots; nothing else goes on then.
    title: Option<Title>,
    /// Open menu; the game is paused while it is.
    menu: Option<Menu>,
    /// The menu an item's script runs over, and the bag as it was then, see
    /// [`Game::back_to_menu`].
    under: Option<(Menu, [u8; assets::ITEM_COUNT])>,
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
    /// What it sounds like around the player, as the frontend was told.
    around: Around,
    /// What scripts trapped, see [`Game::take_traps`].
    traps: heapless::Vec<&'static str, 4>,
    /// The scripts followed, see [`Game::trace`].
    #[cfg(debug_assertions)]
    trace: trace::Trace,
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
    /// The screen's size, see [`Game::fit`].
    screen: Size,
    /// How far the camera is off the player, in pixels, e.g. to show a
    /// battle clear of its windows; it eases towards `shift_to`.
    shift: Point,
    shift_to: Point,
    /// The NPC a script has the camera follow, see [`npc::Op::Camera`];
    /// and whether it's panning, there or back, at [`PAN`] at most.
    camera_on: Option<&'static str>,
    panning: bool,
    /// What the party rides, see [`npc::Op::Ride`].
    ride: Option<walking::Ride>,
    /// Where whoever just joined comes from: the NPC that had them join.
    joined_at: Option<Point>,
    /// Where each follower stands for a scene, and which way they face,
    /// instead of in line, till the player walks: see [`npc::Stage`].
    staged: heapless::Vec<Step, MAX_PARTY>,
    /// Where a script leads the party, see [`npc::Op::Lead`].
    lead: Option<walking::Lead>,
    /// Notes like "Got Big Sword", shown one after another, and how long
    /// the first one has been up.
    notes: heapless::Deque<Note, 8>,
    note_ticks: u32,
    /// What a note like "Got Big Sword" is about, or the first a battle
    /// won brought, while it's up or a moment after, and ticks left after
    /// it's gone: X opens the bag on the item, or the Cards on a card.
    recent: Option<(Opens, u16)>,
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
    /// The Cards up to teach a monster by, for a script that waits on
    /// [`Pick::Teaching`](npc::Pick::Teaching).
    teaching: Option<case::Teaching>,
    /// Someone's pockets being picked, for a script,
    /// [`Pick::Stealing`](npc::Pick::Stealing).
    stealing: Option<stealing::Stealing>,
    /// How far the screen has darkened for it, in ticks, up to
    /// [`stealing::HUSH`].
    hush: u16,
    /// Who's been stolen from.
    robbed: stealing::Robbed,
    /// What's been caught in each water.
    log: fishing::log::Log,
    /// Who cast the last spell on the map, by place in the party.
    caster: usize,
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
    /// Just come to the map, not a step taken: no monster attacks yet, there's
    /// time for the menu.
    still: bool,
    /// How far the party's walked since their limit breaks' gauges last
    /// dropped, in sub-pixels, see [`Game::calm_down`].
    calm: i32,
    /// The maps left last, the latest first, and who was beaten on each, a
    /// bit an NPC: they stay so for who's soon back.
    left: heapless::Vec<(&'static assets::MapData, u128), { days::LEFT }>,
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
    /// A scene being skipped.
    skip: skip::Skip,
    /// The box that asks who fights, and who doesn't, while one does.
    who: Option<single::Who>,
    aside: single::Aside,
    /// A list over the map a script opened, to pick from.
    listing: Option<listing::Listing>,
    /// Play time, in ticks.
    play_ticks: u32,
    /// The leader asleep in a bed, a script's `(sleep)`.
    sleep: Option<Sleep>,
    /// Ticks since a script healed the party, while it sparkles.
    healing: Option<u16>,
    /// Leaves the party lets go of, further from leaf magic.
    shed: Option<leaves::Shed>,
    /// How far the player can go from who's talking before it closes, see
    /// [`TALK_RANGE`], while someone is.
    talk_range: Option<i32>,
    /// Chosen in the Skills tab, to cast at what's ahead as soon as it asks
    /// which: whose, and which.
    precast: Option<(usize, usize)>,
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
    /// The place last arrived at, its map, and for how many ticks its name's
    /// been up; see [`Game::announce`].
    place: Option<(u8, u16)>,
    /// A scene's light in eighths, and what it fades to, see
    /// [`npc::Op::Fade`]; as usual again on another map, fading in if it was
    /// dark.
    scene_light: (u8, u8),
    /// Ticks the screen is white, see [`npc::Op::Flash`].
    flash: u8,
    /// Ticks it still shakes, see [`npc::Op::Shake`].
    shake: u16,
    /// Who's hopping, see [`npc::Op::Hop`], and for how many ticks.
    hops: heapless::Vec<(npc::Bubbler, u8), 4>,
    /// Ticks till every sound started is over.
    sounding: u16,
    /// Ticks left of a game loaded lighting up, see [`DAWN`].
    dawn: u16,
    /// Bubbles over heads, see [`npc::Op::Emote`]: whose, which, and ticks
    /// since.
    emotes: heapless::Vec<(npc::Bubbler, u8, u16), 4>,
    /// The number in a bubble, see [`npc::Op::Bubble`]: over whom, which,
    /// and ticks since.
    bubble: Option<(npc::Bubbler, u32, u16)>,
    /// Notes rising, see [`npc::Op::Notes`]: from where, and ticks since.
    notes_up: heapless::Vec<(Point, u16), 8>,
    /// A battle a script asked for, while it's on, and how it went.
    fight: Fight,
    /// Who's fighting for practice, as they were before, and the bag.
    before: Option<(Party, [u8; assets::ITEM_COUNT])>,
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

    /// The game's to be drawn on a `screen` that size (240×240 unless
    /// said): zooms in as far as it still shows 120 pixels each way, 2× on
    /// 240×240, 1× on 128×128.
    pub fn fit(&mut self, screen: Size) {
        self.screen = screen;
        let side = screen.width.min(screen.height);
        self.scale = SCALES.iter().rposition(|&s| side / s >= 120).unwrap_or(0);
    }

    /// The screen's size in game pixels, to lay out text.
    fn view(&self) -> Size {
        self.screen / SCALES[self.scale]
    }

    /// How much of the map the screen shows, in its pixels: more than
    /// `view` where it's far.
    fn world_view(&self) -> Size {
        self.screen / self.world_scale()
    }

    /// The scale the map's drawn at: smaller seen from further away, the
    /// text staying as big.
    fn world_scale(&self) -> u32 {
        match self.map.far() {
            true => SCALES[self.scale.saturating_sub(1)],
            false => SCALES[self.scale],
        }
    }

    /// Whether the dialogue box goes at the top: where Y put it, or out of
    /// the way of whom the camera's on, the player or someone in a scene; under
    /// the bag's list, for an item's script over that.
    fn dialogue_top(&self) -> bool {
        let view = self.world_view();
        let seen = self.followed().map_or(&self.player, |npc| &npc.actor);
        let y = seen.px().y + 8 - self.camera(view).y;
        let top = self.under.is_none() && y > view.height as i32 / 2;
        self.dialogue_top.unwrap_or(top)
    }

    /// Whom a script has the camera follow, while they're there.
    fn followed(&self) -> Option<&Npc> {
        let name = self.camera_on?;
        (self.npcs.iter()).find(|n| n.def.name == name && n.present())
    }

    /// A new game with the player's feet at `feet`.
    fn with_map(map: Map, feet: Point) -> Self {
        let mut game = Self {
            player: Actor::new(Sprite::Character(NINJA), &map, feet, 0, Dir::Down),
            npcs: npcs(&map),
            guest: false,
            birds: birds::spawn(map.birds()),
            leaves: leaves::Leaves::new(map.leaves()),
            weather: weather::Weather::new(map.clouds(), false, map.snow()),
            prints: prints::Prints::default(),
            poison: poison::Poison::default(),
            map,
            flags: [false; assets::FLAG_COUNT],
            held: assets::HELD_START,
            wet: false,
            spots: [None; assets::SPOT_NAMES.len()],
            inventory: [0; assets::ITEM_COUNT],
            unseen: unseen::Unseen::default(),
            cards: cards::Collection::default(),
            duel: None,
            dice: None,
            dice_level: 0,
            nights: 0,
            found: battle::Found::default(),
            fishing: None,
            pond: fishing::Pond::default(),
            hand: heapless::Vec::new(),
            taken: Taken::new(),
            wins: duel::Wins::new(),
            journal: Journal::default(),
            grade: 0,
            offered: 0,
            party: Party::from_iter([Stats::new(0)]),
            waiting: items::Others::new(),
            bench: items::Others::new(),
            choosing: None,
            dialogue: None,
            title: None,
            menu: None,
            under: None,
            transition: None,
            trail: heapless::Deque::new(),
            followers: heapless::Vec::new(),
            battle: None,
            encounter_cooldown: 0,
            gold: 0,
            rng: 0x2545_f491,
            audio: heapless::Vec::new(),
            around: Around::MUSIC,
            traps: heapless::Vec::new(),
            #[cfg(debug_assertions)]
            trace: trace::Trace::OFF,
            logs: heapless::Vec::new(),
            music: None,
            scale: DEFAULT_SCALE,
            zoom_hold: 0,
            repeat: None,
            slot: None,
            prev: Buttons::default(),
            tick: 0,
            label_until: 0,
            screen: Size::new(240, 240),
            shift: Point::zero(),
            shift_to: Point::zero(),
            camera_on: None,
            ride: None,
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
            teaching: None,
            stealing: None,
            hush: 0,
            robbed: stealing::Robbed::new(),
            log: fishing::log::Log::default(),
            caster: 0,
            redeem: None,
            sneaking: None,
            pose: None,
            pick: Pick::None,
            bumped: None,
            leaning: None,
            pushing: None,
            still: false,
            calm: 0,
            left: heapless::Vec::new(),
            arrived: None,
            saves: Default::default(),
            to_store: None,
            slots: None,
            saving: false,
            skip: skip::Skip::default(),
            who: None,
            aside: single::Aside::default(),
            listing: None,
            play_ticks: 0,
            sleep: None,
            healing: None,
            shed: None,
            puffs: heapless::Vec::new(),
            spark: None,
            flute: None,
            teach: None,
            hints: Hints::default(),
            place: None,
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
            shake: 0,
            hops: heapless::Vec::new(),
            sounding: 0,
            emotes: heapless::Vec::new(),
            bubble: None,
            notes_up: heapless::Vec::new(),
            precast: None,
            spell_fx: None,
            talk_range: None,
            fight: Fight::None,
            before: None,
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
        let around = self.around();
        // Told of when it changes, before the music it's for starts; with
        // no room for it, next time.
        if around != self.around && (self.audio.insert(0, AudioEvent::Around(around))).is_ok() {
            self.around = around;
        }
        core::mem::take(&mut self.audio)
    }

    /// What it sounds like around the player now: a battle and a game of
    /// cards have music of their own, and nothing else is heard.
    fn around(&self) -> Around {
        if self.battle.is_some() || self.duel.is_some() {
            return Around::MUSIC;
        }
        let (sound, volume) = (self.map.ambient(self.player.feet())).unwrap_or((0, 0));
        // Nearly none, while someone's pockets are picked.
        let hushed = if self.stealing.is_some() { 5 } else { 1 };
        Around {
            music: self.map.music_volume() / hushed,
            sound,
            volume,
        }
    }

    fn play(&mut self, sfx: Sfx) {
        let ticks = assets::SFX[sfx as usize].samples * TICKS_PER_SECOND / audio::SAMPLE_RATE;
        self.sounding = self.sounding.max(ticks as u16);
        let _ = self.audio.push(AudioEvent::Sfx(sfx));
    }

    fn update_npcs(&mut self) {
        self.update_rain();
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
        let (mut warp, mut wake, mut healed, mut news) = (None, None, false, None);
        let mut learner = None;
        let mut events = heapless::Vec::new();
        let acting: heapless::Vec<&'static str, MAX_NPCS> =
            self.npcs.iter().filter_map(Npc::acting).collect();
        let mut with = heapless::Vec::new();
        let helping = self.npcs.iter().filter(|npc| npc.helping());
        let helping: heapless::Vec<&'static str, MAX_NPCS> =
            helping.map(|npc| npc.def.name).collect();
        #[cfg(debug_assertions)]
        self.trace.update();
        let calm = self.calm();
        let mut camera = self.camera_on;
        let rode = (self.riding()).map(|i| (self.npcs[i].def.name, self.steering()));
        let mut ride = rode;
        let (mut stage, mut music) = (heapless::Vec::new(), None);
        let (mut emotes, mut notes) = (heapless::Vec::new(), heapless::Vec::new());
        let mut lead = self.lead.as_ref().map(|lead| lead.to);
        let quiet = self.sounding == 0;
        let mut hops = heapless::Vec::new();
        let had = self.bubble.map(|(who, number, _)| (who, number));
        let mut bubble = had;
        let flute = self.flute_useful();
        let locked = self.npcs.iter().any(Npc::locks);
        for (i, npc) in self.npcs.iter_mut().enumerate() {
            let mut world = World {
                map: &self.map,
                flags: &mut self.flags,
                held: &mut self.held,
                picked: None,
                spots: &mut self.spots,
                inventory: &mut self.inventory,
                cards: &mut self.cards,
                log: &self.log,
                gold: &mut self.gold,
                dialogue: &mut self.dialogue,
                party: &mut self.party,
                waiting: &mut self.waiting,
                bench: &mut self.bench,
                choosing: &mut self.choosing,
                sounds: &mut sounds,
                traps: &mut self.traps,
                #[cfg(debug_assertions)]
                trace: &mut self.trace,
                logs: &mut self.logs,
                shop: &mut self.shop,
                giving: &mut self.giving,
                pose: &mut self.pose,
                saving: &mut self.saving,
                listing: &mut self.listing,
                light: &mut self.scene_light,
                flash: &mut self.flash,
                shake: &mut self.shake,
                hops: &mut hops,
                quiet,
                sleep: &mut self.sleep,
                pick: &mut self.pick,
                warp: &mut warp,
                wake: &mut wake,
                caster: self.caster,
                shed: &mut self.shed,
                healed: &mut healed,
                given: &mut self.given,
                fight: &mut self.fight,
                rng: &mut self.rng,
                weather: &mut self.weather,
                leaves: &mut self.leaves,
                puffs: &mut self.puffs,
                emotes: &mut emotes,
                bubble: &mut bubble,
                notes: &mut notes,
                camera: &mut camera,
                ride: &mut ride,
                music: &mut music,
                events: &mut events,
                acting: &acting,
                with: &mut with,
                helping: &helping,
                calm,
                joined_at: &mut self.joined_at,
                stage: &mut stage,
                lead: &mut lead,
                spark: &mut self.spark,
                teach: &mut self.teach,
                journal: &mut self.journal,
                grade: self.grade,
                offered: &mut self.offered,
                dice_level: self.dice_level,
                nights: self.nights,
                news: &mut news,
                learner: &mut learner,
                flute,
                locked,
                player: &self.player,
                actors: &actors,
            };
            if npc.danced {
                npc.dance(self.tick);
            } else if npc.scared > 0 && !npc.asleep {
                npc.run_off(i, &world);
            } else if !npc.asleep {
                npc.update(i, &mut world);
            }
            npc.listen();
            actors[i + 1] = presence(npc);
        }
        if camera != self.camera_on {
            (self.camera_on, self.panning) = (camera, true);
        }
        match (&mut self.ride, ride) {
            _ if ride == rode => self.go_along(),
            // Out of it, but only where they're off to: till that's there
            // they're still seen in it.
            (Some(riding), None) if warp.is_some() => riding.over = true,
            _ => self.board(ride),
        }
        for stage in stage {
            self.stage_party(stage);
        }
        for at in notes {
            let _ = self.notes_up.push((at, 0));
        }
        for who in hops {
            self.hops.retain(|&(w, _)| w != who);
            let _ = self.hops.push((who, 0));
        }
        // A new bubble over a head takes the place of the one there.
        for (who, emote) in emotes {
            self.emotes.retain(|&(w, _, _)| w != who);
            let _ = self.emotes.push((who, emote, 0));
        }
        if bubble != had {
            self.bubble = bubble.map(|(who, number)| (who, number, 0));
        }
        if let (Some(to), None) = (lead, &self.lead) {
            self.lead = Some(walking::Lead::new(to));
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
        // Or have someone do; there, if there are more so called.
        for (name, def, pc) in with {
            let named = |npc: &Npc| npc.def.name == name;
            let there = self.npcs.iter().position(|n| named(n) && n.present());
            match there.or_else(|| self.npcs.iter().position(named)) {
                Some(i) => self.npcs[i].help(def, pc),
                None => {
                    let _ = self.traps.push("with: nobody there by that name");
                }
            }
        }
        for sfx in sounds {
            self.play(sfx);
        }
        if healed {
            self.healing = Some(0);
        }
        if let Some(n) = news {
            let mut line = battle::Line::new();
            let title = assets::ERRANDS[usize::from(n)].title;
            let _ = write!(line, "{}{title}", rich::JOURNAL_GLYPH);
            let _ = (self.notes).push_back(Note::Line(line, false, Some(Opens::Errand(n))));
        }
        if let Some(stats) = learner
            && let Some(limit) = stats.limit_break()
        {
            let mut line = battle::Line::new();
            let _ = write!(line, "{} learnt {}!", stats.name, limit.name);
            let _ = self.notes.push_back(Note::Line(line, true, None));
            self.play(Sfx::LevelUp);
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
        if self.guest && self.npcs.last().is_none_or(|npc| !npc.busy()) {
            self.npcs.pop();
            self.guest = false;
        }
        self.back_to_menu();
    }

    /// Has someone who's on no map do what `def` says, as if talked to, here
    /// where the leader stands; then they're gone: an item's script, nobody
    /// to be seen.
    pub(crate) fn bring(&mut self, def: &'static npc::NpcDef) {
        if self.guest {
            return;
        }
        let mut guest = Npc::new(def, &self.map);
        guest.place(self.player.feet(), &self.map);
        guest.talk();
        self.guest = self.npcs.push(guest).is_ok();
    }

    /// `who` of `map` comes, beside the leader where there's room, in a puff of
    /// smoke, does their `(on event visit …)`, and is gone.
    pub(crate) fn visit(&mut self, map: &str, who: &str) {
        let at = assets::MAPS.iter().find(|m| m.id == map);
        let def = at.and_then(|m| m.npcs.iter().find(|npc| npc.name == who));
        let Some(def) = def.filter(|_| !self.guest) else {
            return;
        };
        let (leader, dir) = (self.player.hitbox(), self.player.dir);
        let free = |way: &Point| {
            let there = leader.translate(*way);
            let taken = |npc: &Npc| npc.present() && actor::overlaps(&npc.actor.hitbox(), &there);
            !self.map.is_blocked(&there, self.player.level) && !self.npcs.iter().any(taken)
        };
        let ahead = dir.delta() * map::TILE;
        let beside = Point::new(ahead.y, ahead.x);
        let ways = [ahead, beside, -beside, -ahead];
        let way = ways.into_iter().find(free).unwrap_or(ahead);
        let mut guest = Npc::new(def, &self.map);
        guest.place(self.player.feet() + way, &self.map);
        // Right where it's free, to the pixel.
        let off = leader.top_left + way - guest.actor.hitbox().top_left;
        guest.actor.pos += off * actor::SUBPX;
        guest.actor.level = self.player.level;
        guest.trigger(defs::VISIT);
        let _ = self.puffs.push((guest.actor.feet() - Point::new(0, 8), 0));
        self.play(Sfx::Door);
        self.guest = self.npcs.push(guest).is_ok();
    }

    /// Whether nothing's on its way or fading on the map, for `(calm)`: the
    /// camera's there, the light as it should be, no flash, sparkles,
    /// notes, smoke or spark, no block sliding. Bubbles don't count, nor
    /// do people walking.
    fn calm(&self) -> bool {
        self.shift == self.shift_to
            && self.scene_light.0 == self.scene_light.1
            && self.flash == 0
            && self.shake == 0
            && self.hops.is_empty()
            && !self.weather.tinting()
            && self.healing.is_none()
            && self.notes_up.is_empty()
            && self.puffs.is_empty()
            && self.spark.is_none()
            && self.pushing.is_none()
            && self.spell_fx.is_none()
            && self.transition.is_none()
    }

    /// Some NPCs are only there while a flag is set, some gone once it is,
    /// but never with the party in them.
    pub(crate) fn hide_by_flags(&mut self) {
        let ride = self.riding();
        for (i, npc) in self.npcs.iter_mut().enumerate() {
            if Some(i) == ride {
                continue;
            }
            let set = |flag: u16| self.flags[usize::from(flag)];
            let (when, unless) = (npc.def.when, npc.def.unless);
            let gone = when.is_some_and(|f| !set(f)) || unless.is_some_and(set);
            if when.or(unless).is_some() {
                npc.hidden = gone;
            }
            // Beaten for good, unless back after a night; or for now.
            if let Some(flag) = npc.def.away.or(npc.def.defeated)
                && self.flags[usize::from(flag)]
            {
                npc.hidden = true;
            }
            npc.hidden |= npc.gone || npc.beaten;
            // An item held by name, whichever that is now.
            if let Some(name) = npc.def.shows {
                let item = (self.held[usize::from(name)] as usize).checked_sub(1);
                npc.hidden = gone || item.is_none();
                if let Some(item) = item {
                    npc.actor.sprite = Sprite::Icon(assets::ITEMS[item].icon);
                }
            }
            // Secret: there only while revealed.
            let feet = npc.def.feet;
            let revealed = self.reveal.is_some_and(|at| within(feet, at, REVEAL));
            npc.veiled = npc.def.secret && !revealed;
        }
        if self.map.open_gates(&self.flags) {
            self.stock_pond();
        }
    }
}

/// How a spell looks cast on the map, and its sound: its animation's first
/// effect and sound, or healing's.
fn spell_fx(skill: usize) -> (&'static anim::Fx, Sfx) {
    let own = skills::def(skill).anim.unwrap_or(assets::ANIM_HEAL);
    let beats = || assets::ANIMS[own].iter();
    let effect = beats().find_map(|beat| match *beat {
        anim::Beat::Effect { effect, .. } => Some(assets::EFFECTS[effect]),
        _ => None,
    });
    let sound = beats().find_map(|beat| match *beat {
        anim::Beat::Sound(sound) => Some(sound),
        _ => None,
    });
    (
        effect.unwrap_or(&assets::FX_SPARK),
        sound.map_or(Sfx::Heal, |n| assets::SFX_ALL[usize::from(n)]),
    )
}

fn npcs(map: &Map) -> heapless::Vec<Npc, MAX_NPCS> {
    map.npcs().iter().map(|def| Npc::new(def, map)).collect()
}
