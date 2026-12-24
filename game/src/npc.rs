//! NPCs and the interpreter for their scripts, compiled by the `script`
//! crate at build time. Every NPC runs its script a little each tick, so
//! scripts never stop the game.

use embedded_graphics::{prelude::*, primitives::Rectangle};

use crate::{
    actor::{Actor, Dir, SUBPX, Sprite, overlaps},
    assets::{CARD_CASE, CHATTER, SCRIPT_WARPS, SFX_ALL, SPROUT, Sfx, Sheet, WEEDS, Warp},
    battle::Pose,
    dialogue::{Dialogue, MAX_CHOICES},
    duel::Rules,
    items::{self, Party, Poses, SLOTS, Spell, Stats, cursed},
    journal::Journal,
    map::{Map, TILE},
    skills,
};

/// How a scene stands the party, till the player walks: side by side,
/// facing the leader's way; or all turned to a character among them, by
/// number, and they to the leader.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Stage {
    Spread,
    TurnTo(u16),
}

/// Walking speed in sub-pixels per tick, a stroll; and running speed, as
/// fast as the party runs.
const SPEED: i32 = 8;
const RUN_SPEED: i32 = 3 * SUBPX / 2;
/// Ticks the screen stays white after `(flash)`.
pub const FLASH_TICKS: u8 = 6;
/// Ops run per tick at most, so a loop without waiting can't hang the game.
const MAX_OPS_PER_TICK: usize = 64;

/// A number: a constant, the money there is, how many of an item are in
/// the bag, or two worked out.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[allow(dead_code)] // which are made depends on the scripts
pub enum Num {
    Int(u32),
    Money,
    /// How well the last song on the Pan Flute was played, see
    /// [`crate::melody::Grade::points`].
    Grade,
    Count(u16),
    /// A monster's: its turn, from 1.
    Turn,
    /// A monster's, in `(on hit …)`: the damage of the blow that hit it.
    Damage,
    Calc(Calc, &'static Num, &'static Num),
}

impl Num {
    /// What it comes to, `leaf` saying what each number not worked out
    /// is; `None` for a division by 0.
    pub(crate) fn value(self, leaf: &impl Fn(Num) -> u32) -> Option<u32> {
        match self {
            Num::Calc(calc, a, b) => calc.apply(a.value(leaf)?, b.value(leaf)?),
            n => Some(leaf(n)),
        }
    }
}

/// Working two numbers out: never below 0 nor past the most there can be;
/// a division rounds down.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[allow(dead_code)] // which are made depends on the scripts
pub enum Calc {
    Add,
    Sub,
    Mul,
    Div,
    Rem,
}

impl Calc {
    /// `a` and `b` worked out; `None` for a division by 0.
    fn apply(self, a: u32, b: u32) -> Option<u32> {
        match self {
            Calc::Add => Some(a.saturating_add(b)),
            Calc::Sub => Some(a.saturating_sub(b)),
            Calc::Mul => Some(a.saturating_mul(b)),
            Calc::Div => a.checked_div(b),
            Calc::Rem => a.checked_rem(b),
        }
    }
}

/// Whom a monster's action is at, instead of as usual: the last of the
/// party to attack it, the last to give it an item, or anyone.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[allow(dead_code)] // which are made depends on the scripts
pub enum Aim {
    Last,
    Giver,
    Random,
}

/// How a condition compares two numbers.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[allow(dead_code)] // which are made depends on the scripts
pub enum Cmp {
    Lt,
    Le,
    Gt,
    Ge,
    Eq,
}

impl Cmp {
    /// Whether `a` compares so to `b`.
    pub(crate) fn holds(self, a: u32, b: u32) -> bool {
        match self {
            Cmp::Lt => a < b,
            Cmp::Le => a <= b,
            Cmp::Gt => a > b,
            Cmp::Ge => a >= b,
            Cmp::Eq => a == b,
        }
    }
}

/// See `script::Op`.
#[derive(Clone, Copy, Debug)]
#[allow(dead_code)] // which ops are created depends on the scripts
pub enum Op {
    Say(&'static str),
    /// Said in a thought bubble, read by Scan.
    Think(&'static str),
    /// Lines in a big window, `\n` between them.
    Page(&'static str),
    Walk(Dir, u8),
    Run(Dir, u8),
    Face(Dir),
    FacePlayer,
    Wait(u16),
    Set(u16),
    Clear(u16),
    Give(u16, u8),
    /// A card and how many; only with the Cards (`card-case`).
    GiveCard(u16, u8),
    Take(u16, u8),
    JumpIf {
        flag: u16,
        value: bool,
        target: u16,
    },
    JumpIfHas {
        item: u16,
        count: u8,
        value: bool,
        target: u16,
    },
    JumpIfMember {
        member: u16,
        value: bool,
        target: u16,
    },
    /// Jump to `target` if someone in the party wearing `item` equals
    /// `value`.
    JumpIfWorn {
        item: u16,
        value: bool,
        target: u16,
    },
    JumpIfPicked {
        item: u16,
        value: bool,
        target: u16,
    },
    JumpIfWon {
        value: bool,
        target: u16,
    },
    /// Whether the player has the Cards and a hand's worth of cards.
    JumpIfCards {
        value: bool,
        target: u16,
    },
    /// Whether the player has every card there is, or `card` if given.
    JumpIfAllCards {
        card: Option<u16>,
        value: bool,
        target: u16,
    },
    /// Monsters' only, see `Battle`.
    EndBattle,
    /// Every NPC on the map with an `(on event name …)` runs it: from a
    /// map's script once this tick's scripts have run, from a monster's
    /// once the battle's over.
    Trigger(&'static str),
    JumpIfLost {
        value: bool,
        target: u16,
    },
    /// Jump to `target` if the leader standing on it, a place on the map,
    /// equals `value`.
    JumpIfOn {
        value: bool,
        target: u16,
    },
    JumpIfFull {
        value: bool,
        target: u16,
    },
    /// Jump to `target` if anyone in the party wearing something cursed
    /// equals `value`.
    JumpIfCursed {
        value: bool,
        target: u16,
    },
    /// Takes off anything cursed the party wears, into the bag.
    LiftCurse,
    JumpIfChance {
        percent: u8,
        value: bool,
        target: u16,
    },
    /// Monsters' only, like the ones below: see `Battle::decide`.
    JumpIfAlone {
        turns: u8,
        value: bool,
        target: u16,
    },
    JumpIfHpBelow {
        percent: u8,
        value: bool,
        target: u16,
    },
    /// A monster's own flags: set, cleared, or jump to `target` if it
    /// being set equals `value`.
    SetSelf(u8),
    ClearSelf(u8),
    JumpIfSelf {
        flag: u8,
        value: bool,
        target: u16,
    },
    /// A monster does nothing this turn.
    Pass,
    /// Whom a monster's next op, an action, is at.
    Aim(Aim),
    /// A monster turns into another kind, keeping its share of HP unless
    /// `full`.
    Become {
        monster: u16,
        full: bool,
    },
    /// Another monster comes, beside it.
    Summon(u16),
    /// The monster of this kind in the battle, if any, loses so much HP.
    Hurt {
        monster: u16,
        damage: Num,
    },
    /// Another of its kind comes beside it, each with half its HP, or
    /// `full`, the new one with all.
    Split {
        full: bool,
    },
    /// A monster uses an item: food heals its side, a scroll hits the
    /// party.
    UseOwn(u16),
    Attack,
    Drain,
    Steal,
    /// Takes this item for good, from the bag or off whoever wears it.
    Snatch(u16),
    /// A technique, skill `n`, at one of the party, a zone's at those
    /// beside them too.
    Tech(u16),
    /// A Mirror on itself for so many of its turns.
    Mirror(u8),
    /// So much MP from whoever in the party has most.
    Sap(u16),
    Spell(Spell, u16),
    /// Uses up a scroll, item `n`, casting its spell, and shows it.
    Cast(u16),
    HealAlly(u16),
    HealAllies(u16),
    Revive,
    /// A monster runs away, leaving nothing.
    Flee,
    /// A monster leaves in a puff of smoke, beaten as if it had fallen.
    Retreat,
    Drop {
        item: u16,
        chance: u8,
    },
    DropCard {
        card: u16,
        chance: u8,
    },
    /// Goes on with one of the next this many ops, at random.
    OneOf(u16),
    /// A tile's step in a free direction, at random, staying this many
    /// tiles from where the NPC started.
    Wander(u8),
    /// Busy for so many ticks, see [`Idle`].
    Idle(Idle, u16),
    Jump(u16),
    End,
    Ask(&'static str),
    Choice(&'static str, u16),
    /// Asks for a code this long, then goes on at the `Key` after it that's
    /// entered, or past them.
    Code(&'static str, u8),
    /// A code's buttons, see [`crate::flute::note`].
    Key(&'static [u8], u16),
    /// Notes this one of `ERRANDS` in the journal.
    Errand(u8),
    /// This one is done.
    Done(u8),
    Join(u16),
    /// The party side by side, facing the leader's way, see [`Stage`].
    Spread,
    /// The party turns to this character among them, see [`Stage`].
    TurnTo(u16),
    /// Takes a character out of the party, never the leader; their gear goes
    /// in the bag.
    Leave(u16),
    Hide,
    /// Hides in a puff of smoke.
    Vanish,
    /// A bubble, `EMOTES[n]`, over the NPC's head for a moment, or over
    /// this character's in the party.
    Emote(u8, Option<u16>),
    /// Notes rising over the NPC's head, as it plays.
    Notes,
    /// Something that shouldn't happen: told on the console, if any.
    Trap(&'static str),
    /// A note on the console, if any: nothing wrong.
    Log(&'static str),
    Show,
    Heal,
    /// Opens the save screen; waits until it's closed.
    Save,
    /// The screen fades to this many eighths of the light; waits until it
    /// has.
    Fade(u8),
    /// The screen flashes white.
    Flash,
    /// The leader sleeps in this bed; waits until they're up.
    Sleep,
    /// The leader wakes up in this bed, in the dark until the next words
    /// are read; goes on right away.
    Wake,
    /// The leader wakes up in the bed nearest a warp's point, taken there
    /// in the dark, by its index in `SCRIPT_WARPS`; the script ends.
    WakeAt(u16),
    GiveGold(Num),
    /// Takes this much money, or all there is (a trap then).
    TakeGold(Num),
    /// Jump to `target` if `left cmp right` equals `value`.
    JumpIfCompare {
        left: Num,
        cmp: Cmp,
        right: Num,
        value: bool,
        target: u16,
    },
    Sound(u16),
    /// The Pan Flute up to play `SONGS[song]` after its notes shown;
    /// played right, its `flag` is set. Waits till it's put away.
    Teach {
        song: u16,
        flag: u16,
    },
    /// Opens a shop selling these items for gold, at these prices.
    Shop(&'static [(u16, u16)]),
    /// Opens a shop selling these items for Scales, at these prices.
    ScaleShop(&'static [(u16, u16)]),
    /// Opens the Cards to give them away for Scales.
    GiveCards,
    /// The party stands in a pose on the map, `None` as usual.
    Pose(Option<Pose>),
    /// The NPC itself stands in a pose, `None` as usual, see
    /// [`NpcDef::poses`].
    Stance(Option<Pose>),
    /// The camera follows the NPC with this name, panning there; `None`,
    /// the party again.
    Camera(Option<&'static str>),
    /// Plays this track of `TRACKS`, `None` the map's own; the one playing
    /// already goes on.
    Music(Option<u8>),
    /// The map's weather from now till it's left: so many clouds' shadows,
    /// rain or not, so many falling leaves.
    Clouds(u8),
    Rain(bool),
    Leaves(u8),
    /// Asks the player to pick one of these items, with `title` instead of
    /// "Use what?"; goes on if they do, jumps to `otherwise` if they don't,
    /// or stops without one. One in `pairs` needs another to go with it.
    Use {
        items: &'static [u16],
        title: Option<&'static str>,
        otherwise: Option<u16>,
        pairs: &'static [(u16, u16)],
    },
    /// Asks the player to cast one of `spells`, or use one of `scrolls`
    /// for one: as `Use`, the spell what's picked.
    AskCast {
        spells: &'static [u16],
        scrolls: &'static [u16],
        otherwise: Option<u16>,
    },
    /// Whether a scroll for `spell` is in the bag or someone knows it.
    JumpIfCanCast {
        spell: u16,
        value: bool,
        target: u16,
    },
    /// Opens a chest's lid until the talk is over.
    Open,
    /// Keeps the player from walking away until the talk is over.
    Lock,
    /// Takes the player to `SCRIPT_WARPS[n]`.
    Warp(u16),
    /// The leader walks to `SCRIPT_WARPS[n]`'s point on this map; waits
    /// until they're there.
    Lead(u16),
    /// A spark runs along `SCRIPT_LINES[n]`, see [`crate::field::Spark`]; waits
    /// until it's done.
    Spark(u16),
    /// Takes one of what was picked, see [`Op::Use`].
    TakePicked,
    /// A battle against the NPC named `npc` as monster `monster`; waits
    /// until it's over. Losing it isn't the end, unless it's `deadly`.
    Fight {
        npc: &'static str,
        monster: u16,
        deadly: bool,
    },
    /// A game of cards against `who`, see `duel`; waits until it's over.
    Cards {
        who: &'static str,
        deck: &'static [u16],
        /// How well they play at first, and at most, as they grow with
        /// wins against them.
        skill: (u8, u8),
        rules: Rules,
    },
}

/// The ways to wander.
const WANDER: [Dir; 4] = [Dir::Up, Dir::Right, Dir::Down, Dir::Left];

/// Whether someone in the party knows `spell` or the bag holds a scroll
/// of it.
fn castable(world: &World, spell: usize) -> bool {
    can_cast(world.party, world.inventory, spell)
}

/// Whether someone in `party` knows `spell` or a scroll of it is in the bag.
pub fn can_cast(party: &Party, inventory: &[u8], spell: usize) -> bool {
    let scroll = (0..inventory.len()).any(|i| inventory[i] > 0 && skills::taught(i) == Some(spell));
    scroll || party.iter().any(|s| s.learnt[spell] > 0)
}

/// The next of `rng`'s numbers, xorshift.
pub(crate) fn roll(rng: &mut u32) -> u32 {
    *rng ^= *rng << 13;
    *rng ^= *rng >> 17;
    *rng ^= *rng << 5;
    *rng
}

/// A script's battle, see [`Op::Fight`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Fight {
    None,
    /// Waiting for it to start and end; losing a `deadly` one is the end.
    Asking {
        npc: &'static str,
        monster: u16,
        deadly: bool,
    },
    /// A game of cards, waiting for it to start and end.
    Cards {
        who: &'static str,
        deck: &'static [u16],
        /// How well they play at first, and at most, as they grow with
        /// wins against them.
        skill: (u8, u8),
        rules: Rules,
    },
    /// Whether the party won (`Some(true)`) or lost: neither if it ran
    /// away, backed out of cards or drew.
    Fought(Option<bool>),
}

/// A shop a script opened: what it sells and at what prices, for gold or
/// for Scales.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Shop {
    Gold(&'static [(u16, u16)]),
    Scales(&'static [(u16, u16)]),
}

impl Shop {
    /// Its wares and their prices.
    pub fn wares(self) -> &'static [(u16, u16)] {
        match self {
            Shop::Gold(wares) | Shop::Scales(wares) => wares,
        }
    }
}

/// A script asking the player to pick an item from the bag, see
/// [`Op::Use`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Pick {
    None,
    /// Waiting for the player to pick one of these, asked with a title
    /// other than "Use what?", see [`Op::Use`].
    Asking {
        items: &'static [u16],
        title: Option<&'static str>,
        pairs: &'static [(u16, u16)],
    },
    /// Waiting for the player to cast one of these spells, or use one of
    /// these scrolls, at an NPC, see [`Op::AskCast`], or at water.
    Casting {
        spells: &'static [u16],
        scrolls: &'static [u16],
        at: CastAt,
    },
    /// The one they picked, if they did: an item, or after `Casting` a
    /// spell.
    Picked(Option<u16>),
}

/// What a spell on the map is cast at, see [`Pick::Casting`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CastAt {
    /// The NPC with this index, whose script asked.
    Npc(usize),
    /// The water around this tile, to freeze, see `Map::freeze`.
    Water(Point),
    /// Nothing ahead: Scan★ reveals what's hidden around the leader.
    Reveal,
    /// Nothing ahead, revealed: Scan★ again lets it go, for nothing.
    Dispel,
}

/// A garden square, a `plot` object in Tiled; its script plants and
/// harvests, flags say what's on it.
pub struct Plot {
    /// What's on it at first, a tile, until this flag is set.
    pub start: Option<(u16, u16)>,
    /// A flag for each seed, set while it grows here, and its crop's looks.
    pub seeds: &'static [(u16, &'static Sheet)],
    /// Set by a night's sleep when something's planted.
    pub ripe: u16,
    /// Set by a night's sleep after `WEEDS_NIGHTS` bare ones.
    pub weeds: u16,
    /// How many bare nights in a row so far, a bit each.
    pub idle: [u16; 2],
}

/// Bare nights before a cleared plot grows weeds.
pub const WEEDS_NIGHTS: u8 = 3;
/// Ticks of rain on what's planted before it's ripe, as after a night.
pub const RAIN_RIPENS: u16 = 10 * crate::TICKS_PER_SECOND as u16;
// Counted in `Plot::idle`'s two bits.
const _: () = assert!(WEEDS_NIGHTS <= 4);

impl Plot {
    pub fn sprite(&self, flags: &[bool]) -> Sprite {
        let set = |flag: u16| flags[usize::from(flag)];
        if let Some((tile, gone)) = self.start
            && !set(gone)
        {
            return Sprite::Tile(tile);
        }
        match self.seeds.iter().find(|&&(flag, _)| set(flag)) {
            Some(&(_, crop)) if set(self.ripe) => Sprite::Soil(Some(crop)),
            Some(_) => Sprite::Soil(Some(&SPROUT)),
            None if set(self.weeds) => Sprite::Soil(Some(&WEEDS)),
            None => Sprite::Soil(None),
        }
    }

    /// A night passes: what's planted ripens; bare soil left long enough
    /// grows weeds.
    /// Whether something's planted and not ripe yet.
    pub fn growing(&self, flags: &[bool]) -> bool {
        let set = |flag: u16| flags[usize::from(flag)];
        self.seeds.iter().any(|&(flag, _)| set(flag)) && !set(self.ripe)
    }

    pub fn grow(&self, flags: &mut [bool]) {
        let set = |flag: u16| flags[usize::from(flag)];
        let planted = self.seeds.iter().any(|&(flag, _)| set(flag));
        let covered = self.start.is_some_and(|(_, gone)| !set(gone));
        let bare = !planted && !covered && !set(self.weeds);
        let nights = if bare {
            self.idle
                .iter()
                .rev()
                .fold(0, |n, &bit| n << 1 | u8::from(set(bit)))
                + 1
        } else {
            0
        };
        if planted {
            flags[usize::from(self.ripe)] = true;
        }
        if nights >= WEEDS_NIGHTS {
            flags[usize::from(self.weeds)] = true;
        }
        let nights = nights % WEEDS_NIGHTS;
        for (n, &bit) in self.idle.iter().enumerate() {
            flags[usize::from(bit)] = nights >> n & 1 != 0;
        }
    }
}

/// An NPC as placed in Tiled.
pub struct NpcDef {
    /// Name in Tiled, for debugging.
    #[allow(dead_code)]
    pub name: &'static str,
    pub sprite: Sprite,
    /// A character's poses, for `(stance …)`: only if its script has one.
    pub poses: Option<&'static Poses>,
    /// For chests: the flag that says it's open.
    pub chest: Option<u16>,
    /// What a chest-like tile object looks like open; `None` for a chest.
    pub opened: Option<Sprite>,
    pub plot: Option<&'static Plot>,
    /// For monsters: index into `MONSTERS`.
    pub monster: Option<u16>,
    /// In pixels.
    pub feet: Point,
    pub level: u8,
    pub dir: Dir,
    pub ops: &'static [Op],
    /// Where the `start`, `talk` and `touch` sections begin, and each
    /// `(on event name …)`.
    pub start: Option<u16>,
    pub talk: Option<u16>,
    pub touch: Option<u16>,
    pub events: &'static [(&'static str, u16)],
    /// Only there while this flag is set, like a chest that appears.
    pub when: Option<u16>,
    /// Gone while this flag is set, like a prize taken.
    pub unless: Option<u16>,
    /// Gone while this flag is set, until a night's sleep clears it; a
    /// monster's is set when it's beaten.
    pub away: Option<u16>,
    /// For monsters: a flag set when it's beaten; gone for good then,
    /// unless it has `away`.
    pub defeated: Option<u16>,
    /// For monsters: how close (in tiles) the player can come before it
    /// attacks; 0 means touching.
    pub reach: u8,
    /// For monsters: unseen until it attacks.
    pub ambush: bool,
    /// For monsters: somewhere else on the map each time it's entered.
    pub random: bool,
    /// A block the player pushes a tile at a time, by leaning on it, on to
    /// plates (see `MapData::plates`); back where it was when the map's
    /// entered again.
    pub push: bool,
    /// There only while Scan★ reveals it, see `Game::reveal`.
    pub secret: bool,
}

impl NpcDef {
    /// A test's own NPC, see [`crate::scripted`]: nothing drawn, nowhere,
    /// its sections the test's script steps.
    #[cfg(test)]
    pub const PROBE: NpcDef = NpcDef {
        name: ":test",
        sprite: Sprite::Hidden(Size::zero()),
        poses: None,
        chest: None,
        opened: None,
        plot: None,
        monster: None,
        feet: Point::new(-64, -64),
        level: 0,
        dir: Dir::Down,
        ops: &[],
        start: None,
        talk: None,
        touch: None,
        events: &[],
        when: None,
        unless: None,
        away: None,
        defeated: None,
        reach: 0,
        ambush: false,
        random: false,
        push: false,
        secret: false,
    };
}

/// The event an `(on cast …)` section is, named by the script compiler.
pub const CAST_EVENT: &str = ":cast";

/// What a script sees and changes outside its own NPC.
pub struct World<'a> {
    pub map: &'a Map,
    pub flags: &'a mut [bool],
    /// How many of each item the player has.
    pub inventory: &'a mut [u8],
    /// How many of each card the player has.
    pub cards: &'a mut crate::cards::Collection,
    pub gold: &'a mut u32,
    pub dialogue: &'a mut Option<Dialogue>,
    pub party: &'a mut Party,
    /// Those who left the party, as they were, to come back the same.
    pub bench: &'a mut Party,
    /// Sounds the scripts play this tick.
    pub sounds: &'a mut heapless::Vec<Sfx, 4>,
    /// What `(trap …)` and mistakes like joining a full party told.
    pub traps: &'a mut heapless::Vec<&'static str, 4>,
    /// What `(log …)` noted.
    pub logs: &'a mut heapless::Vec<crate::Log, 4>,
    /// A shop a script opened, while it's open.
    pub shop: &'a mut Option<Shop>,
    /// The Cards a script opened to give them away, while they're open.
    pub giving: &'a mut bool,
    /// How the party stands, see [`Op::Pose`].
    pub pose: &'a mut Option<Pose>,
    /// The save screen a script opened, while it's open.
    pub saving: &'a mut bool,
    /// A scene's light, in eighths, and the light it fades to, see
    /// [`Op::Fade`].
    pub light: &'a mut (u8, u8),
    /// Ticks the screen stays white, see [`Op::Flash`].
    pub flash: &'a mut u8,
    /// The leader asleep in a bed, while they are.
    pub sleep: &'a mut Option<Sleep>,
    /// An item a script asks the player to pick.
    pub pick: &'a mut Pick,
    /// Where a script sends the player.
    pub warp: &'a mut Option<&'static Warp>,
    /// Where a script wakes the leader, see [`Op::WakeAt`].
    pub wake: &'a mut Option<&'static Warp>,
    /// Set when a script heals the party, to show it.
    pub healed: &'a mut bool,
    /// The item a script gave last, to hold up.
    pub given: &'a mut Option<usize>,
    /// A battle a script asks for.
    pub fight: &'a mut Fight,
    /// For `(one-of …)`.
    pub rng: &'a mut u32,
    /// Puffs of smoke on the map, see [`Op::Vanish`]: where, and ticks
    /// since.
    pub puffs: &'a mut heapless::Vec<(Point, u16), 4>,
    /// Bubbles scripts put up this tick, see [`Op::Emote`].
    pub emotes: &'a mut heapless::Vec<(Bubbler, u8), 4>,
    /// Where notes start rising this tick, see [`Op::Notes`].
    pub notes: &'a mut heapless::Vec<Point, 4>,
    /// How a scene stands the party, see [`Stage`].
    pub stage: &'a mut Option<Stage>,
    /// Where a script leads the party, see [`Op::Lead`].
    pub lead: &'a mut Option<&'static Warp>,
    /// How well the last song on the Pan Flute was played.
    pub grade: u8,
    /// The journal, and what in it is news, of `ERRANDS`.
    pub journal: &'a mut Journal,
    pub news: &'a mut Option<u8>,
    /// A spark on its way, see [`Op::Spark`].
    pub spark: &'a mut Option<crate::field::Spark>,
    /// A song being taught, see [`Op::Teach`].
    pub teach: &'a mut Option<u16>,
    /// Whether the Pan Flute would do something here, offered when a spell
    /// is asked for too.
    pub flute: bool,
    /// Whether it's raining here: what's planted ripens in a while.
    pub raining: bool,
    /// Where whoever just joined the party comes from, see [`Op::Join`].
    pub joined_at: &'a mut Option<Point>,
    /// Whom the camera follows, see [`Op::Camera`].
    pub camera: &'a mut Option<&'static str>,
    /// The music a script asks for, see [`Op::Music`].
    pub music: &'a mut Option<Option<u8>>,
    /// Events a script triggered this tick, see [`Op::Trigger`].
    pub events: &'a mut heapless::Vec<&'static str, 4>,
    /// The map's clouds, rain and falling leaves.
    pub weather: &'a mut crate::weather::Weather,
    pub leaves: &'a mut crate::leaves::Leaves,
    pub player: &'a Actor,
    /// Hitbox and level of the player (first) and every NPC.
    pub actors: &'a [(Rectangle, u8)],
}

impl World<'_> {
    /// What `n` comes to; a trap and 0 for a division by 0.
    fn num(&mut self, n: Num) -> u32 {
        let leaf = |n: Num| match n {
            Num::Int(n) => n,
            Num::Money => *self.gold,
            Num::Grade => u32::from(self.grade),
            Num::Count(item) => u32::from(self.inventory[usize::from(item)]),
            // A monster's, never in an NPC's script.
            Num::Turn | Num::Damage | Num::Calc(..) => 0,
        };
        n.value(&leaf).unwrap_or_else(|| {
            let _ = self.traps.push("division by 0");
            0
        })
    }
}

/// What a monster is busy with on the map, for a while: `(doze …)`,
/// `(eat …)`, `(dance …)` or `(chat …)`. It changes what it sees, see
/// [`Npc::sight`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Idle {
    /// Asleep, a sleepy bubble over it: sees nothing, nor fights; wakes
    /// when the leader comes within a tile, unless sneaking.
    Doze,
    /// Facing down, nibbling: sees half as far.
    Eat,
    /// Hopping and turning about.
    Dance,
    /// Facing whoever's nearest, bubbles going: sees half as far.
    Chat,
}

/// `dir` turned a quarter, as a dancer turns.
fn turned(dir: Dir) -> Dir {
    match dir {
        Dir::Down => Dir::Left,
        Dir::Left => Dir::Up,
        Dir::Up => Dir::Right,
        Dir::Right => Dir::Down,
    }
}

/// Ticks between a dancer's turns, and a chatter's bubbles.
const DANCE_TURN: u16 = 16;
const CHAT_BUBBLE: u16 = 60;

/// Whose head a bubble is over, see [`Op::Emote`]: an NPC's, by its
/// index on the map, or a party member's, by their character.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Bubbler {
    Npc(usize),
    Member(u16),
}

/// A script's `(sleep)`: the leader lies down in the bed, the screen fades
/// out and back in to a chime, and they get up again.
#[derive(Clone, Copy, Debug)]
pub struct Sleep {
    /// Where the leader lies, their sprite's top-left: see
    /// [`Npc::pillow`].
    pub pillow: Point,
    /// Where the leader got in from, in sub-pixels, facing which way.
    pub from: Point,
    pub dir: Dir,
    /// Ticks since they lay down.
    pub ticks: u16,
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum Wait {
    Ready,
    Ticks(u16),
    /// Direction, sub-pixels left to walk and how many a tick.
    Walk(Dir, i32, i32),
    /// The same, wandering: given up when something's in the way, so
    /// nobody waits on anybody for good.
    Stroll(Dir, i32),
    /// Busy, see [`Idle`], for so many more ticks, or till woken.
    Idle(u16),
    /// Until our text box is closed.
    Say,
    /// Until our question is answered; the `Ask` op's index.
    Ask(u16),
    /// Until a code's entered; the `Code` op's index.
    Code(u16),
    /// Until the shop closes.
    Shop,
    /// Until the Cards close, given away.
    Giving,
    /// Until the save screen closes.
    Save,
    /// Until the leader is up again.
    Sleep,
    /// Until the leader is where a script leads them.
    Lead,
    /// Until a spark has run its course.
    Spark,
    /// Until the song's been played after its notes, or not.
    Teach,
    /// Until the screen has faded.
    Fade,
    /// Until the player picks an item, or doesn't; where to go then.
    Pick(Option<u16>),
    /// Until the battle is over.
    Fight,
    Done,
}

#[derive(Clone, Copy, Debug)]
struct Thread {
    pc: u16,
    wait: Wait,
    /// See [`Op::Open`] and [`Op::Lock`].
    open: bool,
    locked: bool,
}

impl Thread {
    fn new(entry: Option<u16>) -> Self {
        match entry {
            Some(pc) => Thread {
                pc,
                wait: Wait::Ready,
                open: false,
                locked: false,
            },
            None => Thread {
                pc: 0,
                wait: Wait::Done,
                open: false,
                locked: false,
            },
        }
    }
}

#[derive(Clone)]
pub struct Npc {
    /// The monster it is, if any: its kind's, or now and then a rare one,
    /// rolled when the map is entered.
    pub monster: Option<u16>,
    pub def: &'static NpcDef,
    pub actor: Actor,
    /// Gone from the map: not drawn, not in the way, can't be talked to.
    pub hidden: bool,
    /// Beaten in battle: hidden until the map is entered again, whatever
    /// its flags say.
    pub beaten: bool,
    /// An ambush not sprung yet: like hidden, but it attacks.
    pub lurking: bool,
    /// Secret and not revealed by Scan★ now: not there.
    pub veiled: bool,
    /// A monster sung to sleep with the Lullaby: still, and no fight
    /// unless struck, until the map's left.
    pub asleep: bool,
    /// What it's busy with, if anything, see [`Idle`].
    pub idle: Option<Idle>,
    /// A monster set dancing by a song: dancing, seeing nothing, its
    /// script still, until the map's left.
    pub danced: bool,
    start: Thread,
    /// Runs instead of `start` while talking.
    talk: Option<Thread>,
    /// What the player last picked when the script asked, see [`Op::Use`].
    picked: Option<u16>,
    /// Whether the party won the script's last battle or game of cards, or
    /// lost it, see [`Fight::Fought`].
    won: Option<bool>,
    /// Where it started, see [`Op::Wander`].
    home: Point,
    /// A plot: ticks of rain on what's planted in it, see [`RAIN_RIPENS`].
    wet: u16,
}

impl Npc {
    pub fn new(def: &'static NpcDef, map: &Map) -> Self {
        let actor = Actor::new(def.sprite, map, def.feet, def.level, def.dir);
        Self {
            def,
            home: actor.feet(),
            actor,
            hidden: false,
            beaten: false,
            lurking: def.ambush,
            veiled: def.secret,
            asleep: false,
            idle: None,
            danced: false,
            monster: def.monster,
            start: Thread::new(def.start),
            talk: None,
            picked: None,
            won: None,
            wet: 0,
        }
    }

    /// As a bed, where the leader lies in it, their sprite's top-left: in
    /// the middle across, the head at its top (a rectangle over the whole
    /// bed, so A reaches it from any side).
    pub fn pillow(&self) -> Point {
        let bed = self.actor.hitbox();
        let middle = bed.top_left.x + bed.size.width as i32 / 2;
        Point::new(middle - 8, bed.top_left.y + crate::TUCK)
    }

    /// Runs its `start` section again from the top.
    pub fn restart(&mut self) {
        self.start = Thread::new(self.def.start);
        self.idle = None;
    }

    /// How far ahead a monster sees, in pixels: its `reach`, half that
    /// eating or chatting, nothing dozing.
    pub fn sight(&self) -> Option<i32> {
        let reach = i32::from(self.def.reach) * TILE;
        if self.danced {
            return None;
        }
        match self.idle {
            Some(Idle::Doze) => None,
            Some(Idle::Eat | Idle::Chat) => Some(reach / 2),
            _ => Some(reach),
        }
    }

    /// Puts it at `feet` instead, as if it had started there.
    pub fn place(&mut self, feet: Point, map: &Map) {
        let def = self.def;
        let sprite = self.actor.sprite;
        self.actor = Actor::new(def.sprite, map, feet, def.level, def.dir);
        self.actor.sprite = sprite;
        self.home = self.actor.feet();
    }

    /// Drawn, in the way, there to talk to.
    pub fn present(&self) -> bool {
        !self.hidden && !self.lurking && !self.veiled
    }

    /// Whether it's there and in the way: anything but what lies flat.
    pub fn solid(&self) -> bool {
        self.present() && !self.flat()
    }

    /// Whether it's walked over: what lies on the ground, or a place where
    /// something only listens, nothing to see, talk to or bump into.
    pub fn flat(&self) -> bool {
        let place = matches!(self.actor.sprite, Sprite::Hidden(_));
        matches!(self.actor.sprite, Sprite::Flat(_))
            || place && self.def.talk.is_none() && self.def.touch.is_none()
    }

    /// Starts the talk section, if there is one and it isn't running.
    pub fn talk(&mut self) {
        if self.talk.is_none() && self.def.talk.is_some() {
            self.talk = Some(self.section(self.def.talk));
        }
    }

    /// A thread for the section from `entry`: locked already if it starts
    /// with `(lock)`, so the player doesn't get a step away first.
    fn section(&self, entry: Option<u16>) -> Thread {
        let mut thread = Thread::new(entry);
        let first = entry.and_then(|pc| self.def.ops.get(usize::from(pc)));
        thread.locked = matches!(first, Some(Op::Lock));
        thread
    }

    /// The player walked into it: runs its `touch` section, like talking.
    pub fn touch(&mut self) {
        if self.talk.is_none() && self.def.touch.is_some() {
            self.talk = Some(self.section(self.def.touch));
        }
    }

    /// Whether Y at it would do something: it has an `(on cast …)`
    /// section that, its flag checks gone through as the `flags` stand,
    /// does something before it ends (a plot with nothing growing doesn't);
    /// one asking for a spell has an `(on cast else …)`, or one of its
    /// spells is `castable`, or the `flute` is of use. Other checks count
    /// as doing something.
    pub fn takes(&self, flags: &[bool], castable: impl Fn(usize) -> bool, flute: bool) -> bool {
        let Some(&(_, start)) = self.def.events.iter().find(|&&(e, _)| e == CAST_EVENT) else {
            return false;
        };
        let mut at = usize::from(start);
        // Each op once at most: a jump back would go round for ever.
        for _ in 0..self.def.ops.len() {
            match self.def.ops.get(at) {
                Some(&Op::JumpIf {
                    flag,
                    value,
                    target,
                }) if flags.get(usize::from(flag)) == Some(&value) => at = usize::from(target),
                Some(Op::JumpIf { .. }) => at += 1,
                Some(&Op::Jump(target)) => at = usize::from(target),
                Some(Op::End) | None => return false,
                Some(Op::AskCast {
                    spells, otherwise, ..
                }) => {
                    let can = spells.iter().any(|&s| castable(usize::from(s)));
                    return otherwise.is_some() || flute || can;
                }
                Some(_) => return true,
            }
        }
        true
    }

    /// Runs its `(on event name …)` section if it has one, like talking.
    pub fn trigger(&mut self, event: &str) {
        let section = self.def.events.iter().find(|&&(e, _)| e == event);
        if let Some(&(_, start)) = section {
            self.talk = Some(self.section(Some(start)));
        }
    }

    /// Whether it's there and does something on `event`.
    pub fn hears(&self, event: &str) -> bool {
        self.present() && self.def.events.iter().any(|&(e, _)| e == event)
    }

    /// Talking, or handling an event: a monster doesn't attack then.
    pub fn busy(&self) -> bool {
        self.talk.is_some()
    }

    pub fn stop_talking(&mut self) {
        self.talk = None;
    }

    /// Talking, and the player has to stay for it, see [`Op::Lock`].
    pub fn locks(&self) -> bool {
        self.talk.is_some_and(|thread| thread.locked)
    }

    /// Runs the script for one tick. `me` is the index of this NPC.
    pub fn update(&mut self, me: usize, world: &mut World) {
        match self.talk {
            Some(mut thread) => {
                self.run(&mut thread, me, world);
                self.talk = (thread.wait != Wait::Done).then_some(thread);
            }
            None => {
                let mut thread = self.start;
                self.run(&mut thread, me, world);
                self.start = thread;
            }
        }
        if let Some(flag) = self.def.chest {
            let open = world.flags[usize::from(flag)] || self.talk.is_some_and(|t| t.open);
            self.actor.sprite = match (self.def.opened, open) {
                (None, open) => Sprite::Chest { open },
                (Some(opened), true) => opened,
                (Some(_), false) => self.def.sprite,
            };
        }
        if let Some(plot) = self.def.plot {
            // Rained on, what's planted ripens in a while.
            match world.raining && plot.growing(world.flags) {
                true => self.wet += 1,
                false => self.wet = 0,
            }
            if self.wet >= RAIN_RIPENS {
                world.flags[usize::from(plot.ripe)] = true;
            }
            self.actor.sprite = plot.sprite(world.flags);
        }
    }

    /// A tick of dancing to a song, `tick` the game's: see
    /// [`Npc::danced`].
    pub fn dance(&mut self, tick: u32) {
        self.idle = Some(Idle::Dance);
        if tick.is_multiple_of(u32::from(DANCE_TURN)) {
            self.actor.dir = turned(self.actor.dir);
        }
    }

    /// A tick of being busy, `left` ticks to go: a dancer turns now and
    /// then, a chatter's bubbles come and go.
    fn idling(&mut self, left: u16, me: usize, world: &mut World) {
        match self.idle {
            Some(Idle::Dance) if left.is_multiple_of(DANCE_TURN) => {
                self.actor.dir = turned(self.actor.dir);
            }
            Some(Idle::Chat) if left.is_multiple_of(CHAT_BUBBLE) => {
                let said = CHATTER[usize::from(left / CHAT_BUBBLE) % CHATTER.len()];
                let _ = world.emotes.push((Bubbler::Npc(me), said as u8));
            }
            _ => {}
        }
    }

    /// Runs `thread` until it has to wait.
    fn run(&mut self, thread: &mut Thread, me: usize, world: &mut World) {
        let mut moved = 0;
        for _ in 0..MAX_OPS_PER_TICK {
            match thread.wait {
                Wait::Done => break,
                Wait::Ticks(n) if n > 0 => {
                    thread.wait = Wait::Ticks(n - 1);
                    break;
                }
                Wait::Idle(n) if n > 0 && self.idle.is_some() => {
                    thread.wait = Wait::Idle(n - 1);
                    self.idling(n, me, world);
                    break;
                }
                Wait::Idle(_) => self.idle = None,
                Wait::Walk(dir, left, speed) if left > 0 => {
                    moved = self.walk(dir, speed.min(left), me, world);
                    thread.wait = Wait::Walk(dir, left - moved, speed);
                    break;
                }
                Wait::Stroll(dir, left) if left > 0 => {
                    moved = self.walk(dir, SPEED.min(left), me, world);
                    thread.wait = match moved {
                        0 => Wait::Ready,
                        _ => Wait::Stroll(dir, left - moved),
                    };
                    break;
                }
                Wait::Say
                    if world
                        .dialogue
                        .as_ref()
                        .is_some_and(|d| d.speaker == Some(me)) =>
                {
                    break;
                }
                Wait::Shop if world.shop.is_some() => break,
                Wait::Giving if *world.giving => break,
                Wait::Save if *world.saving => break,
                Wait::Sleep if world.sleep.is_some() => break,
                Wait::Lead if world.lead.is_some() => break,
                Wait::Spark if world.spark.is_some() => break,
                Wait::Teach if world.teach.is_some() => break,
                Wait::Fade if world.light.0 != world.light.1 => break,
                Wait::Pick(otherwise) => match *world.pick {
                    Pick::Asking { .. } | Pick::Casting { .. } => break,
                    Pick::Picked(picked) => {
                        *world.pick = Pick::None;
                        self.picked = picked;
                        match (picked, otherwise) {
                            (Some(_), _) => {}
                            (None, Some(target)) => thread.pc = target,
                            (None, None) => {
                                thread.wait = Wait::Done;
                                break;
                            }
                        }
                    }
                    Pick::None => {}
                },
                Wait::Fight => match *world.fight {
                    Fight::Asking { .. } | Fight::Cards { .. } => break,
                    Fight::Fought(won) => {
                        *world.fight = Fight::None;
                        self.won = won;
                    }
                    Fight::None => {}
                },
                Wait::Code(at) => match world.dialogue.as_ref() {
                    Some(d) if d.speaker == Some(me) => {
                        let Some(entered) = d.entered() else { break };
                        let mut keys =
                            (self.def.ops[usize::from(at) + 1..].iter()).map_while(|op| match op {
                                Op::Key(code, target) => Some((*code, *target)),
                                _ => None,
                            });
                        let past = at + 1 + keys.clone().count() as u16;
                        let opened = keys.find(|&(code, _)| code == entered);
                        thread.pc = opened.map_or(past, |(_, target)| target);
                        *world.dialogue = None;
                    }
                    // Closed: nothing's run.
                    _ => {
                        thread.wait = Wait::Done;
                        break;
                    }
                },
                Wait::Ask(at) => match world.dialogue.as_ref() {
                    Some(d) if d.speaker == Some(me) => {
                        let Some(answer) = d.answer() else { break };
                        *world.dialogue = None;
                        if let Op::Choice(_, target) = self.def.ops[usize::from(at) + 1 + answer] {
                            thread.pc = target;
                        }
                    }
                    // Walked away without answering.
                    _ => {
                        thread.wait = Wait::Done;
                        break;
                    }
                },
                _ => {}
            }
            thread.wait = Wait::Ready;
            let op = self.def.ops[usize::from(thread.pc)];
            thread.pc += 1;
            match op {
                Op::Say(text) | Op::Think(text) | Op::Page(text) => {
                    if world.dialogue.is_some() {
                        // Someone else is talking: try again next tick.
                        thread.pc -= 1;
                        break;
                    }
                    let said = Dialogue::new(text, Some(me));
                    *world.dialogue = Some(match op {
                        Op::Think(_) => said.thought(),
                        Op::Page(_) => said.page(),
                        _ => said,
                    });
                    thread.wait = Wait::Say;
                }
                Op::Walk(dir, tiles) | Op::Run(dir, tiles) => {
                    self.actor.dir = dir;
                    let speed = if let Op::Run(..) = op {
                        RUN_SPEED
                    } else {
                        SPEED
                    };
                    thread.wait = Wait::Walk(dir, i32::from(tiles) * TILE * SUBPX, speed);
                }
                Op::Face(dir) => self.actor.dir = dir,
                Op::FacePlayer => {
                    self.actor.dir = Dir::towards(self.actor.feet(), world.player.feet())
                }
                Op::Wait(ticks) => thread.wait = Wait::Ticks(ticks),
                Op::Set(flag) => world.flags[usize::from(flag)] = true,
                Op::Clear(flag) => world.flags[usize::from(flag)] = false,
                Op::Give(item, count) => {
                    if !items::add(world.inventory, item.into(), count) {
                        let _ = world
                            .traps
                            .push("give: no room for all of it, the rest is lost");
                    }
                    *world.given = Some(usize::from(item));
                }
                Op::GiveCard(card, count) if world.inventory[CARD_CASE] > 0 => {
                    for _ in 0..count {
                        let new = crate::cards::Card::new(usize::from(card), world.rng);
                        world.cards.add(new);
                    }
                }
                Op::GiveCard(..) => {}
                Op::Take(item, count) => {
                    let n = &mut world.inventory[usize::from(item)];
                    *n = n.saturating_sub(count);
                }
                Op::JumpIfHas {
                    item,
                    count,
                    value,
                    target,
                } => {
                    if (world.inventory[usize::from(item)] >= count) == value {
                        thread.pc = target;
                    }
                }
                Op::JumpIf {
                    flag,
                    value,
                    target,
                } => {
                    if world.flags[usize::from(flag)] == value {
                        thread.pc = target;
                    }
                }
                Op::JumpIfMember {
                    member,
                    value,
                    target,
                } => {
                    if world.party.iter().any(|s| s.character == member) == value {
                        thread.pc = target;
                    }
                }
                Op::JumpIfWorn {
                    item,
                    value,
                    target,
                } => {
                    let worn = |s: &crate::items::Stats| s.gear.contains(&Some(item));
                    if world.party.iter().any(worn) == value {
                        thread.pc = target;
                    }
                }
                Op::JumpIfPicked {
                    item,
                    value,
                    target,
                } => {
                    if (self.picked == Some(item)) == value {
                        thread.pc = target;
                    }
                }
                Op::JumpIfCards { value, target } => {
                    let cards = world.cards.total();
                    let enough = world.inventory[CARD_CASE] > 0 && cards >= crate::cards::HAND;
                    if enough == value {
                        thread.pc = target;
                    }
                }
                Op::JumpIfAllCards {
                    card,
                    value,
                    target,
                } => {
                    let counts = world.cards.counts();
                    let has = match card {
                        Some(c) => counts[usize::from(c)] > 0,
                        None => counts.iter().all(|&n| n > 0),
                    };
                    if has == value {
                        thread.pc = target;
                    }
                }
                Op::EndBattle => {}
                Op::Trigger(event) => {
                    if world.events.push(event).is_err() {
                        let _ = world.traps.push("trigger: too many events at once");
                    }
                }
                Op::Stance(pose) => {
                    let posed = |sheet, directional| Sprite::Posed(sheet, directional);
                    self.actor.sprite = match (pose, self.def.poses) {
                        (Some(Pose::Attack), Some(p)) => posed(p.attack, true),
                        (Some(Pose::Down), Some(p)) => posed(p.down, false),
                        (Some(Pose::Cheer), Some(p)) => posed(p.cheer, false),
                        _ => self.def.sprite,
                    };
                }
                Op::Camera(npc) => *world.camera = npc,
                Op::Music(track) => *world.music = Some(track),
                Op::Spread => *world.stage = Some(Stage::Spread),
                Op::TurnTo(member) => *world.stage = Some(Stage::TurnTo(member)),
                Op::JumpIfWon { value, target } => {
                    if (self.won == Some(true)) == value {
                        thread.pc = target;
                    }
                }
                Op::JumpIfLost { value, target } => {
                    if (self.won == Some(false)) == value {
                        thread.pc = target;
                    }
                }
                Op::JumpIfOn { value, target } => {
                    let on = self.actor.hitbox().contains(world.player.feet())
                        && world.player.level == self.actor.level;
                    if on == value {
                        thread.pc = target;
                    }
                }
                Op::JumpIfFull { value, target } => {
                    if world.party.is_full() == value {
                        thread.pc = target;
                    }
                }
                Op::JumpIfCursed { value, target } => {
                    let cursed = world
                        .party
                        .iter()
                        .any(|s| s.gear.iter().flatten().any(|&i| cursed(usize::from(i))));
                    if cursed == value {
                        thread.pc = target;
                    }
                }
                Op::LiftCurse => {
                    for stats in world.party.iter_mut() {
                        stats.lift_curse(world.inventory);
                    }
                }
                Op::JumpIfChance {
                    percent,
                    value,
                    target,
                } => {
                    if (roll(world.rng) % 100 < u32::from(percent)) == value {
                        thread.pc = target;
                    }
                }
                // Monsters', never in an NPC's script.
                Op::JumpIfAlone { .. }
                | Op::JumpIfHpBelow { .. }
                | Op::SetSelf(_)
                | Op::ClearSelf(_)
                | Op::JumpIfSelf { .. }
                | Op::Pass
                | Op::Aim(_)
                | Op::Become { .. }
                | Op::Summon(_)
                | Op::Hurt { .. }
                | Op::Split { .. }
                | Op::UseOwn(_)
                | Op::Attack
                | Op::Drain
                | Op::Steal
                | Op::Sap(_)
                | Op::Spell(..)
                | Op::Cast(_)
                | Op::HealAlly(_)
                | Op::HealAllies(_)
                | Op::Revive
                | Op::Flee
                | Op::Retreat
                | Op::Snatch(_)
                | Op::Tech(_)
                | Op::Mirror(_)
                | Op::Drop { .. }
                | Op::DropCard { .. } => {}
                Op::OneOf(n) => thread.pc += (roll(world.rng) % u32::from(n.max(1))) as u16,
                Op::Wander(tiles) => {
                    let reach = i32::from(tiles) * TILE;
                    let first = roll(world.rng) as usize;
                    let level = self.actor.level;
                    // Someone else there, the player first.
                    let taken = |to: &Rectangle| {
                        (world.actors.iter().enumerate()).any(|(i, (hitbox, l))| {
                            i != me + 1 && *l == level && overlaps(hitbox, to)
                        })
                    };
                    let free = (0..4).map(|k| WANDER[(first + k) % 4]).find(|dir| {
                        let step = dir.delta() * TILE;
                        let away = self.actor.feet() + step - self.home;
                        let to = self.actor.hitbox().translate(step);
                        away.x.abs() <= reach
                            && away.y.abs() <= reach
                            && !world.map.is_blocked(&to, level)
                            && !taken(&to)
                    });
                    if let Some(dir) = free {
                        self.actor.dir = dir;
                        thread.wait = Wait::Stroll(dir, TILE * SUBPX);
                    }
                }
                Op::Idle(idle, ticks) => {
                    self.idle = Some(idle);
                    self.actor.walk = 0;
                    match idle {
                        Idle::Eat => self.actor.dir = Dir::Down,
                        Idle::Chat => {
                            let feet = self.actor.feet();
                            let others = (world.actors.iter().enumerate().skip(1))
                                .filter(|&(i, &(_, level))| {
                                    i != me + 1 && level == self.actor.level
                                })
                                .map(|(_, (hitbox, _))| hitbox.center() + Point::new(0, 6) - feet);
                            let near = others
                                .filter(|d| d.x.abs() <= 3 * TILE && d.y.abs() <= 3 * TILE)
                                .min_by_key(|d| d.x * d.x + d.y * d.y);
                            if let Some(d) = near {
                                self.actor.dir = Dir::towards(Point::zero(), d);
                            }
                        }
                        _ => {}
                    }
                    thread.wait = Wait::Idle(ticks);
                }
                Op::Jump(target) => thread.pc = target,
                Op::End => thread.wait = Wait::Done,
                Op::Ask(text) => {
                    if world.dialogue.is_some() {
                        thread.pc -= 1;
                        break;
                    }
                    let at = thread.pc - 1;
                    let choices = self.def.ops[usize::from(thread.pc)..]
                        .iter()
                        .map_while(|op| match op {
                            Op::Choice(text, _) => Some(*text),
                            _ => None,
                        })
                        .take(MAX_CHOICES)
                        .collect();
                    *world.dialogue = Some(Dialogue::ask(text, Some(me), choices));
                    thread.wait = Wait::Ask(at);
                }
                Op::Code(text, length) => {
                    if world.dialogue.is_some() {
                        thread.pc -= 1;
                        break;
                    }
                    *world.dialogue = Some(Dialogue::code(text, Some(me), length.into()));
                    thread.wait = Wait::Code(thread.pc - 1);
                }
                // Only reached through `Ask` and `Code`.
                Op::Choice(..) | Op::Key(..) => {}
                Op::Trap(text) => {
                    let _ = world.traps.push(text);
                }
                Op::Log(text) => {
                    let mut line = crate::Log::new();
                    let _ = line.push_str(text);
                    let _ = world.logs.push(line);
                }
                Op::Join(member) => {
                    if world.party.is_full() {
                        let _ = world.traps.push("join: the party is full");
                    }
                    if !world.party.iter().any(|s| s.character == member) {
                        let back = world.bench.iter().position(|s| s.character == member);
                        let stats = match back {
                            Some(i) => world.bench.remove(i),
                            None => Stats::new(member),
                        };
                        // They step out of the NPC that has them join.
                        if world.party.push(stats).is_ok() && self.present() {
                            *world.joined_at = Some(self.actor.pos);
                        }
                    }
                }
                // Anyone but the last one; the next one leads if the leader
                // goes. Their gear goes in the bag, they go on the bench.
                Op::Leave(member) => {
                    let party = &mut *world.party;
                    if let Some(i) = party.iter().position(|s| s.character == member)
                        && party.len() > 1
                    {
                        for slot in SLOTS {
                            party[i].unequip(world.inventory, slot);
                        }
                        let stats = party.remove(i);
                        if world.bench.is_full() {
                            world.bench.remove(0);
                        }
                        let _ = world.bench.push(stats);
                    }
                }
                Op::Hide => self.hidden = true,
                Op::Vanish => {
                    self.hidden = true;
                    let at = self.actor.feet() - Point::new(0, 8);
                    let _ = world.puffs.push((at, 0));
                }
                Op::Show => self.hidden = false,
                Op::Notes => {
                    let _ = world.notes.push(self.actor.px() + Point::new(8, 0));
                }
                Op::Emote(emote, who) => {
                    let who = who.map_or(Bubbler::Npc(me), Bubbler::Member);
                    let _ = world.emotes.push((who, emote));
                }
                Op::Heal => {
                    for stats in world.party.iter_mut() {
                        (stats.hp, stats.mp) = (stats.most_hp(), stats.most_mp());
                    }
                    *world.healed = true;
                }
                // Away from here: the script's over.
                Op::Warp(n) => {
                    *world.warp = Some(&SCRIPT_WARPS[usize::from(n)]);
                    thread.wait = Wait::Done;
                }
                Op::WakeAt(n) => {
                    *world.wake = Some(&SCRIPT_WARPS[usize::from(n)]);
                    thread.wait = Wait::Done;
                }
                Op::Lead(n) => {
                    *world.lead = Some(&SCRIPT_WARPS[usize::from(n)]);
                    thread.wait = Wait::Lead;
                }
                Op::Spark(n) => {
                    *world.spark = Some(crate::field::Spark::new(
                        crate::assets::SCRIPT_LINES[usize::from(n)],
                    ));
                    thread.wait = Wait::Spark;
                }
                Op::GiveGold(gold) => {
                    let gold = world.num(gold);
                    *world.gold = world.gold.saturating_add(gold);
                    let _ = world.sounds.push(Sfx::Coin);
                }
                Op::TakeGold(gold) => {
                    let gold = world.num(gold);
                    if *world.gold < gold {
                        let _ = world.traps.push("take-money: not that much money");
                    }
                    *world.gold = world.gold.saturating_sub(gold);
                    let _ = world.sounds.push(Sfx::Coin);
                }
                Op::JumpIfCompare {
                    left,
                    cmp,
                    right,
                    value,
                    target,
                } => {
                    if cmp.holds(world.num(left), world.num(right)) == value {
                        thread.pc = target;
                    }
                }
                Op::Wake => {
                    *world.sleep = Some(Sleep {
                        pillow: self.pillow(),
                        from: world.player.pos,
                        dir: world.player.dir,
                        ticks: crate::days::WAKE,
                    });
                }
                Op::TakePicked => {
                    if let Some(item) = self.picked {
                        let n = &mut world.inventory[usize::from(item)];
                        *n = n.saturating_sub(1);
                    }
                }
                Op::Fight {
                    npc,
                    monster,
                    deadly,
                } => {
                    if world.dialogue.is_some() || *world.fight != Fight::None {
                        thread.pc -= 1;
                        break;
                    }
                    *world.fight = Fight::Asking {
                        npc,
                        monster,
                        deadly,
                    };
                    thread.wait = Wait::Fight;
                }
                Op::Cards {
                    who,
                    deck,
                    skill,
                    rules,
                } => {
                    if world.dialogue.is_some() || *world.fight != Fight::None {
                        thread.pc -= 1;
                        break;
                    }
                    let cards = world.cards.total();
                    if world.inventory[CARD_CASE] == 0 || cards < crate::cards::HAND {
                        let _ = world.traps.push("cards: not enough cards to play");
                    }
                    *world.fight = Fight::Cards {
                        who,
                        deck,
                        skill,
                        rules,
                    };
                    thread.wait = Wait::Fight;
                }
                Op::Sound(n) => {
                    let _ = world.sounds.push(SFX_ALL[usize::from(n)]);
                }
                Op::Errand(n) => {
                    if world.journal.note(n) {
                        *world.news = Some(n);
                    }
                }
                Op::Done(n) => world.journal.done(n),
                Op::Teach { song, .. } => {
                    *world.teach = Some(song);
                    thread.wait = Wait::Teach;
                }
                Op::Use {
                    items,
                    title,
                    otherwise,
                    pairs,
                } => {
                    if world.dialogue.is_some() || *world.pick != Pick::None {
                        thread.pc -= 1;
                        break;
                    }
                    *world.pick = Pick::Asking {
                        items,
                        title,
                        pairs,
                    };
                    thread.wait = Wait::Pick(otherwise);
                }
                Op::AskCast {
                    spells,
                    scrolls,
                    otherwise,
                } => {
                    if world.dialogue.is_some() || *world.pick != Pick::None {
                        thread.pc -= 1;
                        break;
                    }
                    // Nobody knows any of them and no scroll of one, nor a
                    // flute to play instead: as if nothing was picked, with
                    // no empty picker.
                    if !spells.iter().any(|&s| castable(world, usize::from(s))) && !world.flute {
                        match otherwise {
                            Some(target) => thread.pc = target,
                            None => thread.wait = Wait::Done,
                        }
                        continue;
                    }
                    *world.pick = Pick::Casting {
                        spells,
                        scrolls,
                        at: CastAt::Npc(me),
                    };
                    thread.wait = Wait::Pick(otherwise);
                }
                Op::JumpIfCanCast {
                    spell,
                    value,
                    target,
                } => {
                    if castable(world, usize::from(spell)) == value {
                        thread.pc = target;
                    }
                }
                Op::Open => thread.open = true,
                Op::Lock => thread.locked = true,
                Op::Shop(_) | Op::ScaleShop(_) => {
                    if world.dialogue.is_some() || world.shop.is_some() {
                        thread.pc -= 1;
                        break;
                    }
                    *world.shop = Some(match op {
                        Op::ScaleShop(wares) => Shop::Scales(wares),
                        Op::Shop(wares) => Shop::Gold(wares),
                        _ => unreachable!(),
                    });
                    thread.wait = Wait::Shop;
                }
                Op::GiveCards => {
                    if world.dialogue.is_some() || *world.giving {
                        thread.pc -= 1;
                        break;
                    }
                    *world.giving = true;
                    thread.wait = Wait::Giving;
                }
                Op::Pose(pose) => *world.pose = pose,
                Op::Clouds(n) => world.weather.set_clouds(n),
                Op::Rain(on) => world.weather.set_rain(on),
                Op::Leaves(n) => world.leaves.set(n),
                Op::Fade(light) => {
                    world.light.1 = light;
                    thread.wait = Wait::Fade;
                }
                Op::Flash => *world.flash = FLASH_TICKS,
                Op::Save => {
                    if world.dialogue.is_some() || *world.saving {
                        thread.pc -= 1;
                        break;
                    }
                    *world.saving = true;
                    thread.wait = Wait::Save;
                }
                Op::Sleep => {
                    if world.dialogue.is_some() || world.sleep.is_some() {
                        thread.pc -= 1;
                        break;
                    }
                    *world.sleep = Some(Sleep {
                        pillow: self.pillow(),
                        from: world.player.pos,
                        dir: world.player.dir,
                        ticks: 0,
                    });
                    thread.wait = Wait::Sleep;
                }
            }
        }
        self.actor.walk = if moved > 0 { self.actor.walk + 1 } else { 0 };
    }

    /// Walks around the map's walls and the other actors on our level.
    fn walk(&mut self, dir: Dir, amount: i32, me: usize, world: &World) -> i32 {
        let (map, level, at) = (world.map, self.actor.level, self.actor.hitbox());
        // Whoever it already overlaps doesn't block it: they walk apart.
        let blocked = |area: &Rectangle| {
            map.is_blocked(area, level)
                || world.actors.iter().enumerate().any(|(i, (hitbox, l))| {
                    i != me + 1 && *l == level && overlaps(hitbox, area) && !overlaps(hitbox, &at)
                })
        };
        self.actor.move_by(map, dir.delta() * amount, blocked)
    }
}
