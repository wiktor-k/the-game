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
mod card_bench;
mod cards;
mod case;
mod cube;
mod dark;
mod days;
mod dialogue;
mod duel;
mod field;
mod fights;
mod fishing;
#[cfg(test)]
mod fixtures;
mod flow;
mod flute;
#[cfg(test)]
mod item_tests;
mod items;
mod journal;
mod leaves;
#[cfg(test)]
mod level_tests;
mod loading;
mod map;
mod melody;
mod menu;
mod npc;
#[cfg(test)]
mod npc_tests;
mod pastimes;
mod save;
mod scaled;
mod scene;
#[cfg(test)]
mod scripted;
#[cfg(test)]
mod shots;
mod skills;
mod sweep;
#[cfg(test)]
mod tests;
mod title;
mod ui;
mod walking;
mod weather;
#[cfg(test)]
mod world;

use core::fmt::Write;

use embedded_graphics::{prelude::*, primitives::Rectangle};

use actor::{Actor, Dir, SUBPX, Sprite};
use assets::{NINJA, Sfx, Warp};
use audio::AudioEvent;
use battle::{Battle, Outcome, Pose, Strike};
use dialogue::Dialogue;
use duel::{Duel, Taken};
use field::{Hints, Spark};
use fishing::Fishing;
use items::{Gain, MAX_PARTY, Party, Stats};
use journal::Journal;
use map::Map;
use menu::{Action, Menu};
use npc::{CastAt, Fight, Npc, Pick, Sleep, World};
pub use save::{SAVE_SIZE, SLOTS};
use save::{Save, Slots};
pub use scaled::Scaled;
use title::Title;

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

/// Steps every two ticks running, one and a half a tick, as the party
/// does unless B is held to walk, as in the newer Chrono Trigger: each a
/// step of the trail, so those following keep their distance.
const RUN: [usize; 2] = [1, 2];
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

/// How many ticks the action buttons' hint takes to fade in or out.
const HINT_FADE: u8 = 8;

/// Ticks music notes rise, see [`npc::Op::Notes`].
const MUSIC_TICKS: u16 = 45;
/// Ticks a script's `(emote …)` bubble shows.
const EMOTE_TICKS: u16 = 90;
/// Gear got is held up this many ticks, rising half a pixel a tick for
/// the first of them, blinking for the last.
const HOLD_TICKS: u16 = 72;
/// Ticks a script's `(lead …)` walks the party at most, in case they
/// never get there.
const LEAD_TICKS: u16 = 10 * TICKS_PER_SECOND as u16;
/// Most NPCs on a map, `build.rs` checks it.
const MAX_NPCS: usize = 80;
/// Party members walk this many steps (pixels walked) behind each other.
const FOLLOW_GAP: usize = 16;
/// Asleep, ticks the screen takes to fade out, and back in.
const FADE: u16 = 30;
/// A game loaded starts dark and silent: ticks the screen takes to light
/// up, and the music to come up.
const DAWN: u16 = TICKS_PER_SECOND as u16;
/// How far down from a bed's top the leader lies, and how much of them
/// shows: the head.
pub(crate) const TUCK: i32 = 3;
/// Steps run back after fleeing a battle, two a tick.
const RETREAT: usize = 2 * battle::FLEE_TICKS as usize;
/// Pixels a tick the camera pans at most, following an NPC for a script.
const PAN: i32 = 3;
/// How long the party sparkles after a script heals it.
const HEAL_TICKS: u16 = 48;
/// How long a note like "Got Big Sword" stays up, and one of learning
/// something, which is easy to miss while walking off.
const NOTE_TICKS: u32 = 2 * TICKS_PER_SECOND;
const LONG_NOTE_TICKS: u32 = 4 * TICKS_PER_SECOND;
/// Ticks Scan★'s wave takes to start, and then its grey to come in; the
/// other way round on dispel.
const SCAN_RAMP: u8 = 30;
/// How long after a note like "Got Big Sword" X still opens the bag on it.
const RECENT_TICKS: u16 = 2 * TICKS_PER_SECOND as u16;
/// A line for the console, see [`Game::take_logs`].
pub type Log = heapless::String<96>;
/// The player's last steps kept, enough for everyone following.
const TRAIL: usize = FOLLOW_GAP * (MAX_PARTY - 1) + 1 + RETREAT;
/// Walking further than this (in pixels) from someone talking closes the
/// text; for someone further off when it started, this much further.
const TALK_RANGE: i32 = 48;
const TALK_SLACK: i32 = 8;
/// Length of the fade between maps in ticks; the map changes halfway.
const TRANSITION: u8 = 24;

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
    /// Favours asked and the main goal.
    journal: Journal,
    /// How well the last song on the Pan Flute was played, see
    /// [`melody::Grade::points`].
    grade: u8,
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
    /// `view` on an overworld.
    fn world_view(&self) -> Size {
        self.screen / self.world_scale()
    }

    /// The scale the map's drawn at: an overworld is seen from further
    /// away, the text staying as big.
    fn world_scale(&self) -> u32 {
        match self.map.overworld() {
            true => SCALES[self.scale.saturating_sub(1)],
            false => SCALES[self.scale],
        }
    }

    /// Whether the dialogue box goes at the top: where Y put it, or out of
    /// the player's way.
    fn dialogue_top(&self) -> bool {
        let view = self.world_view();
        let player_y = self.player.px().y + 8 - self.camera(view).y;
        self.dialogue_top
            .unwrap_or(player_y > view.height as i32 / 2)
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
            journal: Journal::default(),
            grade: 0,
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
            screen: Size::new(240, 240),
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

    pub fn update(&mut self, input: Buttons) {
        self.tick = self.tick.wrapping_add(1);
        // A card that came with no room for it: lost. To think about.
        if core::mem::take(&mut self.cards.1) {
            let _ = self.traps.push("cards: no room for another, it's lost");
        }
        // The weather and falling leaves go on, battles, menus and all.
        let view = self.world_view();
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
            menu.dice = self.rng;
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
            menu.journal = journal::Page::new(self.journal.clone());
            // Just got something: the bag opens on it, and its note, if
            // still up, goes; the cursor shows what came.
            if let Some((opens, _)) = self.recent.take() {
                match opens {
                    Opens::Gain(gain) => {
                        // Cards: the Cards open, on the card's kind if it's
                        // one; B back to the bag, on the Cards.
                        let (item, case) = match gain {
                            Gain::Item(item) => (item, None),
                            Gain::Card(card) => (assets::CARD_CASE, Some(case::Case::at(card))),
                            Gain::Cards => (assets::CARD_CASE, Some(case::Case::default())),
                        };
                        menu.point_at(item, &self.inventory);
                        menu.case = case;
                    }
                    Opens::Errand(n) => menu.show_errand(n),
                }
                if self.notes.front().and_then(Note::opens).is_some() {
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
        // The keypad takes every button for a code, but B, which closes it.
        let width = self.view().width;
        if let Some(dialogue) = (self.dialogue.as_mut()).filter(|d| d.entering(width)) {
            if pressed.b {
                self.dialogue = None;
            } else if let Some(key) = flute::note(pressed) {
                dialogue.enter(key);
                self.play(Sfx::Cursor);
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
        // While a question waits for an answer, the joystick picks one.
        let asking = self.dialogue.as_ref().is_some_and(|d| d.asking(width));
        if asking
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
                    } else if self.has_rod() {
                        self.cast();
                    }
                }
            }
        }

        let before = self.player.pos;
        if let Some((to, ticks)) = self.lead {
            self.lead = (!self.lead_step(to) && ticks < LEAD_TICKS).then_some((to, ticks + 1));
        } else if asking || locked || self.fishing.is_some() || self.holding.is_some() {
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
            rules,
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
                rules,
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
        let (mut warp, mut wake, mut healed, mut news) = (None, None, false, None);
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
                journal: &mut self.journal,
                grade: self.grade,
                news: &mut news,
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
        if let Some(n) = news {
            let mut line = battle::Line::new();
            let _ = line.push_str("New in the journal");
            let _ = (self.notes).push_back(Note::Line(line, false, Some(Opens::Errand(n))));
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
}

/// How a spell looks cast on the map, and its sound: its animation's first
/// effect and sound, or healing's.
fn spell_fx(skill: usize) -> (&'static anim::Fx, Sfx) {
    let own = assets::SKILLS[skill].anim.unwrap_or(assets::ANIM_HEAL);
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
