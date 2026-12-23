//! Battles. Touching a monster starts one on the spot, like in Chrono
//! Trigger: the monsters stay where they are, the party lines up next to the
//! player. Turns come in an order set by speed, like in Final Fantasy X; a
//! column on the right shows who's next.

use core::fmt::Write;

use embedded_graphics::{pixelcolor::Rgb565, prelude::*, primitives::Rectangle};

use crate::{
    Buttons,
    actor::{Dir, Sprite},
    assets::{
        CARD_COUNT, CARDS, CHARACTERS, CONSUMABLES, EMOTE_BURN, EMOTE_HEART, EMOTE_SHOCK,
        EMOTE_SLOW, EMOTE_STUN, EMOTES, FX_CLAW, FX_EMBER, FX_FIRE, FX_GLINT, FX_ICE, FX_PEBBLE,
        FX_PETAL, FX_RING, FX_ROCK, FX_SHARD, FX_SHIELD, FX_SHURIKEN, FX_SLASH, FX_SMOKE, FX_SPARK,
        FX_STAR, FX_THUNDER, GOLD, ITEM_COUNT, ITEMS, MONSTERS, PAN_FLUTE, SKILL_COUNT, SKILLS,
        SLEEPY, SONGS, Sfx, Sheet,
    },
    cards, case,
    dialogue::lines,
    flute::{self, SongEffect},
    items::{self, Boost, Effect, Gain, MAX_PARTY, Message, Party, Slot, Spell, Stat},
    menu::{Action, Menu},
    npc::{Aim as Aimed, Npc, Num, Op},
    skills::{self, Kind, MAX_SLOTS, Price, Progress, Reach, Spread, heals, heals_all},
    sweep::{self, Course},
    ui::{self, CHAR, GREY, WHITE},
};

/// A kind of monster, from `monsters.lisp`.
pub struct MonsterDef {
    pub name: &'static str,
    /// What Scan says of it, if anything.
    pub about: &'static str,
    pub hp: u16,
    pub attack: u16,
    pub defense: u16,
    pub speed: u16,
    /// Against a foe's, how likely its strikes land.
    pub luck: u16,
    /// What beating it teaches the scrolls in the party's weapons.
    pub ap: u16,
    pub gold: u16,
    /// A track for its battles instead of the usual one.
    pub music: Option<u8>,
    /// No running from a boss, and no status sticks to it.
    pub boss: bool,
    /// What it makes of an element; its opposite does it more harm.
    pub element: Option<(Affinity, Spell)>,
    /// How it looks as a rare kind come instead of a usual one.
    pub sprite: Sprite,
    /// A boss's frames of being hit, as tall as its sprite's, played
    /// instead of blinking when it's hit, see [`Look::flinch`].
    pub flinch: Option<&'static Sheet>,
    /// A rare kind (index into `MONSTERS`) one of these on a map is now and
    /// then instead, chance in a hundred.
    pub rare: Option<(u16, u8)>,
    /// The monster (index into `MONSTERS`) that comes with it into battle
    /// as its weak point, see `Enemy::weak`.
    pub weak_point: Option<u16>,
    /// What it does with items given it, `(on item id …)`: the item and
    /// where its section starts in `ops`.
    pub items: &'static [(u16, u16)],
    /// What can be stolen from it at the start of a battle: items and
    /// chances in a hundred, rarest first.
    pub steals: &'static [(u16, u8)],
    /// Its card, for Card: the one it may drop, an index into `CARDS`.
    pub card: Option<u16>,
    /// Its script, and where its sections start: deciding its turn, what
    /// it does when attacked, and as it falls.
    pub ops: &'static [Op],
    pub turn: Option<u16>,
    pub attacked: Option<u16>,
    /// Instead of `attacked`: when a plain strike lands, `(on hit …)`, and
    /// when each element's spell does, `(on cast fire …)`, by [`Spell`].
    pub hit: Option<u16>,
    pub casts: [Option<u16>; 4],
    /// At once whenever any blow hurts it, `(on hurt …)`: no actions.
    pub hurt: Option<u16>,
    pub dead: Option<u16>,
}

/// What a monster makes of an element: nothing, or HP. The opposite element
/// does twice the damage to one immune, three times to one that absorbs.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Affinity {
    Immune,
    Absorb,
}

/// What a scroll leaves on a monster it hurt, for some of its turns: it
/// loses its turn, burns away at the start of them, they come half as
/// often, or its defense is halved. Or the Lullaby: asleep, it loses its
/// turn.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Status {
    Stun,
    Burn,
    Slow,
    Shock,
    Sleep,
}

impl Status {
    /// What `spell` leaves, and for how many of its turns.
    fn of(spell: Spell) -> (Status, u8) {
        match spell {
            Spell::Rock => (Status::Stun, 1),
            Spell::Fire => (Status::Burn, 3),
            Spell::Ice => (Status::Slow, 3),
            Spell::Thunder => (Status::Shock, 3),
        }
    }

    /// The colour of the ring blinking around it, and its bubble.
    fn look(self) -> (Rgb565, &'static Sheet) {
        match self {
            Status::Stun => (WHITE, &EMOTE_STUN),
            Status::Burn => (Rgb565::new(31, 28, 5), &EMOTE_BURN),
            Status::Slow => (Rgb565::new(12, 51, 31), &EMOTE_SLOW),
            Status::Shock => (Rgb565::new(31, 56, 6), &EMOTE_SHOCK),
            Status::Sleep => (Rgb565::new(20, 40, 31), EMOTES[SLEEPY]),
        }
    }
}

/// `damage` of `spell` on a monster of `def`: times its element, and
/// whether it heals it instead.
pub(crate) fn elemental(def: &MonsterDef, spell: Spell, damage: u16) -> (u16, bool) {
    match def.element {
        Some((Affinity::Immune, e)) if e == spell => (0, false),
        Some((Affinity::Absorb, e)) if e == spell => (damage, true),
        Some((Affinity::Immune, e)) if e.opposite() == spell => (damage.saturating_mul(2), false),
        Some((Affinity::Absorb, e)) if e.opposite() == spell => (damage.saturating_mul(3), false),
        _ => (damage, false),
    }
}

/// What a monster's script decided to do.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Deed {
    /// Nothing this turn: what it said shows.
    Pass,
    /// Healing one of the party by so much.
    Mend(u16),
    /// Turning into a monster, keeping its share of HP unless `full`.
    Become(u16, bool),
    /// Another monster beside it.
    Summon(u16),
    /// Another of its kind beside it, each with half its HP unless `full`.
    Split(bool),
    /// Using an item on its side: food, or a revive.
    Eat(usize),
    Attack,
    Drain,
    /// An item from the party's bag.
    Steal,
    /// This item for good, from the bag or off whoever wears it.
    Snatch(u16),
    /// A technique, skill `n`: a harder strike, a zone's at those beside
    /// too.
    Tech(u16),
    /// A Mirror on itself, for so many of its turns.
    Mirror(u8),
    /// So much MP from whoever in the party has most: an ice spell.
    Sap(u16),
    Spell(Spell, u16),
    /// Using up a scroll, an item: its spell.
    Cast(usize),
    /// Healing a hurt one of its side by so much, or all of them.
    Heal(u16),
    HealAll(u16),
    Revive,
    /// Running away: gone, leaving nothing.
    Flee,
    /// Leaving in a puff of smoke, beaten as if fallen.
    Retreat,
    /// Ending the battle, nobody winning.
    End,
}

/// Most items a monster has to steal, or has stolen.
const MAX_STEALS: usize = 8;

/// Most ops a monster's script runs to decide, against loops that never
/// do.
const MAX_STEPS: usize = 256;

/// Most monsters in one battle.
pub const MAX_ENEMIES: usize = 4;
/// Monsters this close (in pixels) to the one touched join the battle.
pub const JOIN_DISTANCE: i32 = 48;
/// A turn takes `TURN / speed` of battle time.
const TURN: u32 = 1200;
/// Ranks, as in Final Fantasy X: how long until a fighter's next turn
/// after what they do, in thirds of their usual wait. An attack and most
/// spells are normal, defending and items quick; a spell may say
/// otherwise in `skills.lisp`, up to 8.
const NORMAL_RANK: u32 = 3;
const QUICK_RANK: u32 = 2;
/// Ticks to show what an action did before the next turn.
const SHOW_TICKS: u16 = 40;
/// Ticks a damage or healing number floats.
const POPUP_TICKS: u16 = 40;
/// Turns shown in the turn order column: enough to see who's fast, few
/// enough to leave the field in view.
const PREVIEW: usize = 5;
/// Ticks per frame of an effect (32×32 frames side by side).
pub(crate) const FX_FRAME: u16 = 4;
/// A strike: the attacker steps in, the hit lands, a pause, back.
pub(crate) const STEP_IN: u16 = 8;
/// Ticks each of a boss's frames of being hit shows, as the pack's
/// preview plays them (a tenth of a second).
const HIT_FRAME: u16 = 6;
const HOLD: u16 = 10;
pub(crate) const STRIKE_TICKS: u16 = STEP_IN + HOLD + 8;
/// How far the attacker steps in, in pixels.
const LUNGE: i32 = 8;
/// A beaten monster blinks, then goes up in smoke.
pub(crate) const BLINK: u16 = 12;
const VANISH_TICKS: u16 = BLINK + SMOKE_FRAMES * FX_FRAME;
/// The colour of a boost's ring around a party member.
fn boost_color(boost: Boost) -> Rgb565 {
    match boost {
        Boost::Haste => Rgb565::new(6, 60, 31),
        Boost::Guard => Rgb565::new(10, 28, 31),
        Boost::Power => Rgb565::new(31, 12, 6),
        Boost::Regen => Rgb565::new(8, 58, 8),
        Boost::Focus => Rgb565::new(31, 20, 31),
    }
}

/// How long a status bubble shows: when it sticks, and on each turn.
const BUBBLE_TICKS: u16 = 60;
/// How long the ring of a status is on, then off.
const RING_BLINK: u16 = 10;
/// The ring around one of the party behind a Mirror.
const MIRROR_RING: Rgb565 = Rgb565::new(31, 63, 31);
/// What casting a Mirror teaches of it.
const MIRROR_PRACTICE: u16 = 20;
/// How many more of the eater's turns a dish's boost lasts, or a spell's.
pub(crate) const BOOST_TURNS: u8 = 3;
/// Added chance in a hundred of a critical hit with Focus.
const FOCUS_CRITICAL: u32 = 30;
/// Frames in the puff of smoke.
pub(crate) const SMOKE_FRAMES: u16 = 6;
const HEAL_TICKS: u16 = 6 * FX_FRAME;
/// A spell plays on its target; the damage lands this far in.
const SPELL_LAND: u16 = 3 * FX_FRAME;
/// How long a monster's scroll shows before its spell plays, slower.
const SCROLL_SHOW: u16 = 50;

/// How a spell's act goes: ticks before its effect starts, and ticks a
/// frame of it takes. A monster's scroll shows first, and plays slower.
fn spell_pace(scroll: Option<usize>) -> (u16, u16) {
    match scroll {
        Some(_) => (SCROLL_SHOW, FX_FRAME * 3 / 2),
        None => (0, FX_FRAME),
    }
}

/// When a spell's damage lands, see [`spell_pace`].
fn spell_land(scroll: Option<usize>) -> u16 {
    let (lead, frame) = spell_pace(scroll);
    lead + SPELL_LAND / FX_FRAME * frame
}
/// The fallen come back in a ring of light.
const REVIVE_TICKS: u16 = 6 * FX_FRAME;
/// A healing double's whirl round the party, and the leaves after it.
const WHEEL_TICKS: u16 = 40;
const WHEEL_LEAVES: i32 = 4;
/// A Mirror's shield rising, six frames, before a spell comes back.
const SHIELD_TICKS: u16 = 6 * FX_FRAME;
/// A blast's stars over every monster, five frames, landing on the third.
const BLAST_TICKS: u16 = 5 * FX_FRAME;
const BLAST_LAND: u16 = 2 * FX_FRAME;
/// Ticks between an action's end and the next turn.
const AFTER: u16 = 12;
/// How long the party runs back the way it came after getting away.
pub(crate) const FLEE_TICKS: u16 = 16;
/// How long a battle a monster ended takes to be over, after what it said.
const ENDING_TICKS: u16 = 60;
const COMMANDS_WIDTH: u32 = 52;
/// Skills shown at once in the battle's picker, a row each this tall.
/// Skills shown at once: fewer at the bottom, where the window is the
/// whole width, so it clears the turn order column.
const SKILL_ROWS: usize = 4;
const SKILL_ROWS_WIDE: usize = 3;
const SKILL_ROW: i32 = 13;
/// An overkill, as in Final Fantasy X: a blow felling a monster that does
/// at least this many in a hundred of its max HP...
pub const OVERKILL: u32 = 110;
/// In a hundred, how often a blow makes Scan★'s holder let it go.
const FOCUS_LOST: u32 = 20;
/// ...and its AP, and the HP it took towards mastering, count this many
/// in a hundred.
pub const OVERKILL_BONUS: u32 = 200;

/// How far monsters' HP at the start of a battle, and spells' damage, are
/// off their usual, either way, in a hundred. Hits already vary with
/// attack.
pub const SPREAD: u32 = 10;

/// A strike lands this many times in a hundred: the striker's luck in a
/// hundred of the target's, kept within these.
pub const MIN_HIT: u32 = 25;
pub const MAX_HIT: u32 = 95;

/// Chance in a hundred that a spell hurting a monster leaves its status;
/// more if the caster has mastered it.
pub const STATUS_CHANCE: u32 = 20;
pub const STATUS_CHANCE_MASTERED: u32 = 40;

/// Chance in a hundred of a critical hit, before the weapon's.
const BASE_CRITICAL: u32 = 5;
/// How long a critical hit flashes the screen white.
const FLASH_TICKS: u16 = 4;
/// How long the monsters take to walk into view when a battle starts.
pub(crate) const GATHER_TICKS: u16 = 20;
/// An ambush appears this far into its puff of smoke.
const AMBUSH_SHOWS: u16 = 2 * FX_FRAME;
/// Card's chance in a hundred of taking a monster at full HP, and near
/// none; and what each capture counts towards mastering it.
const CAPTURE_LEAST: u32 = 5;
const CAPTURE_MOST: u32 = 90;
const CAPTURE_PRACTICE: u16 = 1;

/// What stealing an item there was `chance` in a hundred of counts towards
/// mastering Steal: the rarer, the more, from 1 to 10.
pub(crate) fn steal_practice(chance: u8) -> u16 {
    u16::from(100 - chance.min(100)).div_ceil(10).max(1)
}
/// A puff of smoke, for a monster changed or come.
const PUFF_TICKS: u16 = SMOKE_FRAMES * FX_FRAME;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Fighter {
    Party(usize),
    Enemy(usize),
}

/// How the battle stands after a tick.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Outcome {
    Fighting,
    Won,
    Fled,
    Lost,
    /// A monster ended it, see [`Deed::End`]: nobody won.
    Ended,
}

struct Enemy {
    npc: usize,
    def: &'static MonsterDef,
    hp: u16,
    /// Its own max HP: its kind's, give or take [`SPREAD`].
    max_hp: u16,
    /// Top-left corner of its sprite on the map.
    at: Point,
    /// Where it walked from when the battle started.
    from: Point,
    /// Sprang from an ambush: appears in a puff of smoke.
    ambush: bool,
    /// How it looks: its NPC's sprite, which may not be its kind's.
    sprite: Sprite,
    /// Its turns since the others fell, for `revive`.
    alone: u8,
    /// What a scroll left on it, for so many more of its turns.
    status: Option<(Status, u8)>,
    /// Ticks left of the status bubble.
    bubble: u16,
    /// Ran away: nothing for beating it.
    fled: bool,
    /// Gone in a puff of smoke, beaten as if fallen, see [`Deed::Retreat`].
    retreated: bool,
    /// Its own turns left of a Mirror, the party's spells coming back.
    mirror: u8,
    /// What can still be stolen from it, rarest first.
    steals: heapless::Vec<(u16, u8), MAX_STEALS>,
    /// What it stole from the party: back if it's beaten, lost if it flees.
    stolen: heapless::Vec<u16, MAX_STEALS>,
    /// Felled by an overkill: its AP count more, and its drop has two
    /// goes.
    overkilled: bool,
    /// Its fall was seen to: its last act, and gone. One of several a
    /// blast felled waits its turn for that.
    down: bool,
    /// Its own flags, `self:name` in its script, a bit each.
    flags: u8,
    /// The last of the party to attack it, and to give it an item.
    last: Option<u8>,
    giver: Option<u8>,
    /// Turned into its card: no AP, gold or drops.
    captured: bool,
    /// Its turns so far, `(turn)` in its script.
    turns: u16,
    /// A boss's weak point, `(weak-point id)`: seen and struck only
    /// through Scan★, never taking a turn, not to be beaten to win.
    weak: bool,
    /// The damage of the last blow that landed on it, `(damage)`.
    hit: u16,
}

impl Enemy {
    /// A `def` that is NPC `npc`, standing where it is, with `max_hp`.
    fn new(npc: usize, def: &'static MonsterDef, body: &Npc, max_hp: u16) -> Self {
        let at = body.actor.px();
        Self {
            npc,
            def,
            hp: max_hp,
            max_hp,
            at,
            from: at,
            ambush: false,
            alone: 0,
            sprite: body.actor.sprite,
            status: None,
            bubble: 0,
            fled: false,
            retreated: false,
            mirror: 0,
            steals: def.steals.iter().copied().take(MAX_STEALS).collect(),
            stolen: heapless::Vec::new(),
            overkilled: false,
            down: false,
            flags: 0,
            turns: 0,
            last: None,
            giver: None,
            captured: false,
            weak: false,
            hit: 0,
        }
    }
}

/// A monster summoned, or split off, to come into the battle: an NPC to
/// make, see [`Battle::join`].
#[derive(Clone, Copy)]
pub struct Summon {
    /// The NPC of whoever summoned it, to copy.
    pub npc: usize,
    def: &'static MonsterDef,
    /// Where it stands, from whoever summoned it, in pixels.
    pub offset: Point,
    pub sprite: Sprite,
    hp: u16,
    max_hp: u16,
}

/// How someone was hit, for what comes after.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Blow {
    /// A strike that landed.
    Landed,
    Spell(Spell),
    Other,
}

struct Popup {
    /// Above whose head, in map pixels.
    at: Point,
    value: u16,
    kind: Number,
    ticks: u16,
}

impl Popup {
    fn text(&self) -> heapless::String<6> {
        let mut text = heapless::String::new();
        let _ = match self.kind {
            Number::Miss => write!(text, "Miss"),
            Number::Death => write!(text, "Death"),
            Number::Card => Ok(()),
            _ => write!(text, "{}", self.value),
        };
        text
    }
}

/// What a number rising over a head is, by its colour, as in Chrono
/// Trigger: damage white, HP back green, MP back blue; MP with a small
/// "MP" after it, as in Final Fantasy X, white if taken; an overkill's
/// damage with a small "OVERKILL" over it, a first strike's with "SNEAK".
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Number {
    Damage,
    Overkill,
    Sneak,
    /// A strike that missed: "Miss", no number.
    Miss,
    /// A strike that killed outright: "Death", as in Final Fantasy.
    Death,
    /// A card taken, rising: the card, `value` an index into `CARDS`.
    Card,
    Hp,
    Mp,
    MpLost,
}

impl Number {
    fn color(self) -> Rgb565 {
        match self {
            Number::Damage | Number::Overkill | Number::Sneak | Number::Miss | Number::MpLost => {
                WHITE
            }
            Number::Death => ui::VIOLET,
            Number::Card => WHITE,
            Number::Hp => ui::GREEN,
            Number::Mp => Rgb565::new(8, 44, 31),
        }
    }
}

/// Something happening, animated.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Act {
    /// `who` strikes `target`; the damage lands `STEP_IN` ticks in, with a
    /// flash of the screen if it's a critical hit. One that kills kills
    /// outright, whatever the damage. A monster's bite that drains heals it
    /// by the damage.
    Strike {
        who: Fighter,
        target: Fighter,
        damage: u16,
        critical: bool,
        kill: bool,
        drain: bool,
    },
    /// `who` steps up to `target` and tries to steal from it, `STEP_IN`
    /// ticks in; or with `card`, to turn it into its card.
    Steal {
        who: Fighter,
        target: Fighter,
        card: bool,
        /// A monster's theft of this item, for good.
        snatch: Option<u16>,
    },
    /// A monster heals party member `member` by `hp`: then sparkles, as
    /// `Heal`.
    Mend { member: usize, hp: u16 },
    /// A healing double: party member `doer`'s shuriken whirls round the
    /// party trailing leaves, `WHEEL_TICKS`, then all standing heal `hp`
    /// and sparkle, as `Heal`.
    Wheel { doer: usize, hp: u16 },
    /// A puff of smoke over the monsters in the mask: they show from
    /// [`AMBUSH_SHOWS`] on, new or changed.
    Puff(u8),
    /// Those healed, a bit each in the party and among the monsters:
    /// sparkles.
    Heal { party: u8, enemies: u8 },
    /// Monster `i` was beaten: it blinks, then goes up in smoke.
    Vanish(usize),
    /// `who` casts `spell` at `target`, without stepping in; a monster
    /// using a `scroll` shows it. A sap takes `damage` MP instead of HP.
    Spell {
        spell: Spell,
        who: Fighter,
        target: Fighter,
        damage: u16,
        scroll: Option<usize>,
        sap: bool,
    },
    /// A Mirror on `mirror` turns `caster`'s `spell` back: a shield rises
    /// on it, then the spell plays on the caster, `damage` landing.
    Reflect {
        spell: Spell,
        caster: Fighter,
        mirror: Fighter,
        damage: u16,
    },
    /// The monsters in the bit mask `revived` are back.
    Revive { revived: u8 },
    /// `damage` to each monster in the bit mask `hit`, from `who`'s item:
    /// stars over them all; or a mastered `spell`'s, its element counting,
    /// its effect on each.
    Blast {
        who: Fighter,
        damage: u16,
        hit: u8,
        spell: Option<Spell>,
    },
    /// Party member `who`'s technique done `reach`'s way at monster
    /// `target`: a strike `power` in a hundred of a plain one at each
    /// monster it reaches, landing as many ticks in as `hits` says for
    /// them (0 for the rest), over by `end`; see [`Course`]. A double
    /// is `with` an element another gives it first, see [`lead`].
    Sweep {
        who: usize,
        reach: Reach,
        target: usize,
        power: u16,
        hits: [u16; MAX_ENEMIES],
        end: u16,
        with: Option<(Spell, usize)>,
    },
}

/// How to draw a fighter right now.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Look {
    /// From where it stands, in pixels.
    pub offset: Point,
    pub visible: bool,
    pub pose: Pose,
    /// Facing, if not the usual.
    pub face: Option<Dir>,
    /// Walking animation, for running away.
    pub walk: u32,
    /// Afterimages, dashing: from where it stands.
    pub trail: [Option<Point>; 2],
    /// A boss just hit: which of its [`MonsterDef::flinch`] frames shows.
    pub flinch: Option<u32>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Pose {
    Stand,
    Attack,
    Down,
    /// Arms up: cheering, casting, or holding something up.
    Cheer,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Phase {
    /// The monsters walking into view, and ticks since the start.
    Gather(u16),
    /// A party member chooses one of their [`commands`].
    Command(usize),
    /// Scan: what's seen in this monster; A or B closes it.
    Scan(usize),
    /// Choosing whom to attack, or to cast the spell `item` or `skill` at.
    Target {
        enemy: usize,
        item: Option<usize>,
        skill: Option<usize>,
    },
    /// Choosing a skill of theirs, the cursor on the nth of their spells.
    Skill(usize),
    /// Defending, pointed at the one whose turn it is, to confirm.
    Defend,
    /// Choosing who of the party a skill heals.
    SkillTarget {
        skill: usize,
        member: usize,
    },
    /// Choosing an item, with `Battle::items`.
    Item,
    /// The Pan Flute up, picked from the items: the game plays it, then
    /// [`Battle::played`].
    Flute,
    /// Redeeming a card with Card★, this skill, with `Battle::redeeming`.
    Redeem(usize),
    /// Who gets the item: one of the party, or a monster that does
    /// something with it.
    ItemTarget {
        item: usize,
        who: Fighter,
    },
    /// Showing what happened; then the next turn.
    Show(u16),
    /// An action playing out, and ticks since it started.
    Act(Act, u16),
    /// A monster's turn: a moment before it strikes.
    Windup(u16),
    /// Won: the party cheering, ticks so far.
    Won(usize),
    Fled(u16),
    /// A monster ended the battle: ticks left.
    Ending(u16),
    Lost,
}

/// What a bot has a party member do, see [`Battle::choose`].
#[cfg(test)]
#[derive(Clone, Copy, Debug)]
pub enum Choice {
    Attack(usize),
    /// A skill at a foe, or one of the party.
    Skill(usize, Fighter),
    /// An item for one of the party, or a foe.
    Item(usize, Fighter),
    Defend,
}

/// What a party member can do on their turn.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Command {
    Attack,
    Skill,
    Defend,
    Use,
}

impl Command {
    fn name(self) -> &'static str {
        match self {
            Command::Attack => "Attack",
            Command::Skill => "Skill",
            Command::Defend => "Defend",
            Command::Use => "Use",
        }
    }
}

const ALL_COMMANDS: [Command; 4] = [
    Command::Attack,
    Command::Skill,
    Command::Defend,
    Command::Use,
];
const NO_SKILL: [Command; 3] = [Command::Attack, Command::Defend, Command::Use];

/// What party member `m` can do: Skill only with a spell to cast.
fn commands(party: &Party, m: usize) -> &'static [Command] {
    match skill_list(party, m).is_empty() {
        true => &NO_SKILL,
        false => &ALL_COMMANDS,
    }
}

/// A skill in party member's list: which, how far it's learnt, and for a
/// double, who does it with them.
pub(crate) type Listed = (usize, Option<Progress>, Option<usize>);

/// How many more doubles there may be than skills: the same done with
/// different partners.
const MORE_DOUBLES: usize = 16;

/// What party member `m` can do with Skill: their spells, then the double
/// techniques they can do with someone, each cheapest first, once for
/// each partner.
pub(crate) fn skill_list(
    party: &Party,
    m: usize,
) -> heapless::Vec<Listed, { SKILL_COUNT + MAX_SLOTS + MORE_DOUBLES }> {
    let mut list: heapless::Vec<Listed, { SKILL_COUNT + MAX_SLOTS + MORE_DOUBLES }> =
        (party[m].spells().into_iter())
            .map(|(s, p)| (s, p, None))
            .collect();
    let mut doubles: heapless::Vec<(usize, usize), { SKILL_COUNT + MORE_DOUBLES }> = (0
        ..SKILL_COUNT)
        .flat_map(|s| skills::partners(party, m, s).map(move |p| (s, p)))
        .collect();
    doubles.sort_unstable_by_key(|&(s, p)| (skills::by_mp(s), p));
    for (double, partner) in doubles {
        let _ = list.push((double, None, Some(partner)));
    }
    list
}

/// Whether party member `m` can pay for `skill`, `progress` along; for a
/// double, whoever does it with them (`with`) too.
pub(crate) fn affordable(party: &Party, m: usize, (skill, progress, with): Listed) -> bool {
    match skills::shares(party, m, skill, with) {
        Some((mine, p, theirs)) => party[m].affords(mine) && party[p].affords(theirs),
        None => party[m].affords(party[m].price(skill, progress)),
    }
}

/// How long the element of a double is given before the technique: its
/// effect, played twice as fast.
fn lead(element: Spell) -> u16 {
    spell_look(element).frames * FX_FRAME / 2
}

pub struct Battle {
    enemies: heapless::Vec<Enemy, MAX_ENEMIES>,
    /// Battle time until each fighter's turn: party members, then enemies.
    wait: [u32; MAX_PARTY + MAX_ENEMIES],
    turn: Fighter,
    phase: Phase,
    popups: heapless::Vec<Popup, 6>,
    message: Message,
    /// Where each party member stands, and where they stepped there from.
    spots: [Point; MAX_PARTY],
    party_from: [Point; MAX_PARTY],
    /// What winning brought, for notes after it: lines, whether each
    /// lingers, as learning does, and what the "Got" one names first.
    results: heapless::Vec<(Line, bool, Option<Gain>), 8>,
    /// What a monster falling left behind, until it's gone and it goes in
    /// the bag, see [`Battle::collect`].
    dropped: [u8; ITEM_COUNT],
    /// Party members whose Empty Scroll caught a monster's skill, and its
    /// scroll, see [`Battle::catch`].
    caught: heapless::Vec<(usize, usize), MAX_PARTY>,
    /// What went in the bag: named in the "Got" line when it's won, or
    /// "Got" notes otherwise, once the game takes them.
    pub drops: heapless::Vec<(Gain, u8), 8>,
    dropped_cards: [u8; CARD_COUNT],
    /// Of those, how many an overkilled monster left: a level up.
    levelled_cards: [u8; CARD_COUNT],
    /// Events monsters' scripts triggered, see [`Battle::events`].
    events: heapless::Vec<&'static str, 4>,
    /// A fallen monster doing one last thing, to vanish after.
    dying: Option<usize>,
    /// Who in the party holds Scan★: the battle grey but for weak points,
    /// seen now; MP for each of their turns.
    focus: Option<usize>,
    /// What Scan★ shows a monster would take, `(on item …)`: one for the
    /// fight, the monster (an index into `enemies`) and the item, picked
    /// when it's first held.
    hint: Option<(usize, u16)>,
    rng: u32,
    /// Ticks left of a critical hit's flash.
    flash: u16,
    /// Counts up every tick, for what blinks.
    tick: u16,
    /// Party members defending, a bit each: twice the defense until their
    /// next turn.
    guarding: u8,
    /// A dish's boost on each party member, and for how many more of their
    /// turns.
    boosts: [Option<(Boost, u8)>; MAX_PARTY],
    /// Who does the double technique being chosen or done with the one
    /// whose turn it is, as picked from their list; none, the first who
    /// can.
    with: Option<usize>,
    /// Party members, a bit each, whose boost is a song's: half as strong.
    sung: u8,
    /// Turns each of the party has left behind a Mirror.
    mirrors: [u8; MAX_PARTY],
    /// Those beside a monster's zone technique's target, hit with it, and
    /// how hard: when it lands.
    splash: heapless::Vec<(usize, u16), MAX_PARTY>,
    /// Ticks left of the heart over a party member who ate their favorite.
    hearts: [u16; MAX_PARTY],
    /// Whether the menu and messages are at the top, not the bottom; Y
    /// moves them.
    pub panel_top: bool,
    /// The party member using a skill this turn, and which: what it takes
    /// off foes or heals goes towards mastering it.
    practising: Option<(usize, usize)>,
    /// Statuses always stick, for tests.
    #[cfg(test)]
    sure_statuses: bool,
    /// Every weapon kills outright this often, for tests.
    #[cfg(test)]
    kill_chance: Option<u32>,
    /// Card takes a monster this often, for tests.
    #[cfg(test)]
    capture_chance: Option<u32>,
    /// No [`SPREAD`] and no misses, so tests know what to expect, unless
    /// they say.
    #[cfg(test)]
    steady: bool,
    /// The strike playing out missed.
    missed: bool,
    /// A script's fight: losing it isn't game over.
    pub sparring: bool,
    /// Whether the party has the Cards to keep cards in; no cards drop
    /// otherwise.
    pub cards: bool,
    /// Whether the party has the Pan Flute and a song learnt: then it's
    /// first among the items.
    pub flute: bool,
    /// The party sneaked up on the first monster: a strike at it, before
    /// the first turn, out of turn; until it's over, no turns shown.
    pub first_strike: Option<Strike>,
    /// Its music, to start with the turns shown, see [`Battle::take_music`].
    pub music: Option<u8>,
    /// The item picker, while choosing an item and who gets it.
    items: Option<Menu>,
    redeeming: Option<case::Redeeming>,
    /// Monsters to come into the battle, see [`Battle::join`].
    summons: heapless::Vec<Summon, MAX_ENEMIES>,
    /// The first NPC made for one, all of them gone when it's over.
    pub summoned_from: Option<usize>,
    /// The item a monster is using, shown while it plays out.
    using: Option<usize>,
}

impl Battle {
    /// A battle against the monster NPCs `foes`, the party's sprites at
    /// `spots` (the player first), where they stand when it starts. `seed` is
    /// any number, for the dice.
    /// A battle with the monsters `foes` (indices into `npcs`, where they
    /// already stand), which walked there `from`, and the party at `spots`.
    /// A battle against `foes`: NPCs and the monsters they are.
    pub fn new(
        foes: &[(usize, u16)],
        from: &[Point],
        npcs: &[Npc],
        party: &Party,
        spots: &[Point],
        party_from: &[Point],
        seed: u32,
    ) -> Self {
        let mut enemies = heapless::Vec::new();
        for (&(npc, monster), &from) in foes.iter().zip(from).take(MAX_ENEMIES) {
            let def = &MONSTERS[usize::from(monster)];
            let mut enemy = Enemy::new(npc, def, &npcs[npc], def.hp);
            (enemy.from, enemy.ambush) = (from, npcs[npc].lurking);
            let _ = enemies.push(enemy);
        }
        let mut at = [Point::zero(); MAX_PARTY];
        for (spot, &given) in at.iter_mut().zip(spots) {
            *spot = given;
        }
        let mut from = at;
        for (from, &given) in from.iter_mut().zip(party_from) {
            *from = given;
        }
        let mut battle = Self {
            enemies,
            wait: [0; MAX_PARTY + MAX_ENEMIES],
            turn: Fighter::Party(0),
            phase: Phase::Gather(0),
            popups: heapless::Vec::new(),
            flash: 0,
            tick: 0,
            guarding: 0,
            boosts: [None; MAX_PARTY],
            sung: 0,
            with: None,
            mirrors: [0; MAX_PARTY],
            splash: heapless::Vec::new(),
            hearts: [0; MAX_PARTY],
            panel_top: false,
            practising: None,
            #[cfg(test)]
            sure_statuses: false,
            #[cfg(test)]
            kill_chance: None,
            #[cfg(test)]
            capture_chance: None,
            #[cfg(test)]
            steady: true,
            missed: false,
            sparring: false,
            cards: false,
            flute: false,
            first_strike: None,
            music: None,
            items: None,
            redeeming: None,
            summons: heapless::Vec::new(),
            summoned_from: None,
            using: None,
            message: Message::new(),
            spots: at,
            party_from: from,
            results: heapless::Vec::new(),
            dropped: [0; ITEM_COUNT],
            caught: heapless::Vec::new(),
            dropped_cards: [0; CARD_COUNT],
            levelled_cards: [0; CARD_COUNT],
            events: heapless::Vec::new(),
            drops: heapless::Vec::new(),
            dying: None,
            focus: None,
            hint: None,
            rng: seed | 1,
        };
        // No two quite alike.
        for e in 0..battle.enemies.len() {
            let hp = battle.spread(battle.enemies[e].def.hp);
            (battle.enemies[e].hp, battle.enemies[e].max_hp) = (hp, hp);
        }
        for i in 0..MAX_PARTY + MAX_ENEMIES {
            let fighter = battle.fighter(i);
            battle.wait[i] = battle.delay(fighter, party);
        }
        // A boss's weak point comes with it, halfway to the party.
        let spots = &battle.spots[..party.len().clamp(1, MAX_PARTY)];
        let party_at = spots.iter().fold(Point::zero(), |sum, &p| sum + p) / spots.len() as i32;
        for e in 0..battle.enemies.len() {
            let enemy = &battle.enemies[e];
            if let Some(kind) = enemy.def.weak_point {
                let def = &MONSTERS[usize::from(kind)];
                let summon = Summon {
                    npc: enemy.npc,
                    def,
                    offset: (party_at - enemy.at) / 2,
                    sprite: def.sprite,
                    hp: def.hp,
                    max_hp: def.hp,
                };
                let _ = battle.summons.push(summon);
            }
        }
        battle
    }

    /// Monster `i`'s HP.
    #[cfg(test)]
    pub fn reseed(&mut self, seed: u32) {
        self.rng = seed | 1;
    }

    #[cfg(test)]
    pub fn enemy_hp(&self, i: usize) -> u16 {
        self.enemies[i].hp
    }

    /// Whether a monster's Mirror is turning a spell back now.
    #[cfg(test)]
    pub fn reflecting(&self) -> bool {
        matches!(self.phase, Phase::Act(Act::Reflect { .. }, _))
    }

    /// Whether one of the party strikes back on a monster's turn.
    #[cfg(test)]
    pub fn countering(&self) -> bool {
        matches!(
            (self.turn, self.phase),
            (
                Fighter::Enemy(_),
                Phase::Act(
                    Act::Strike {
                        who: Fighter::Party(_),
                        ..
                    },
                    _
                )
            )
        )
    }

    /// The monster Scan shows now, if it does.
    #[cfg(test)]
    pub fn scanning(&self) -> Option<usize> {
        match self.phase {
            Phase::Scan(e) => Some(e),
            _ => None,
        }
    }

    /// Puts a Mirror on monster `i` for so many of its turns.
    #[cfg(test)]
    pub fn set_enemy_mirror(&mut self, i: usize, turns: u8) {
        self.enemies[i].mirror = turns;
    }

    #[cfg(test)]
    pub fn choosing_skill(&self) -> bool {
        matches!(self.phase, Phase::Skill(_))
    }

    /// Whether someone is choosing an item.
    #[cfg(test)]
    pub fn in_items(&self) -> bool {
        self.phase == Phase::Item
    }

    /// Party member `m`'s attack now, a boost counted.
    #[cfg(test)]
    pub fn attack_now(&self, m: usize, party: &Party) -> u16 {
        self.attack(m, party)
    }

    /// Whether someone is choosing who gets an item, or confirming one
    /// for everyone.
    #[cfg(test)]
    pub fn choosing_item(&self) -> bool {
        matches!(self.phase, Phase::ItemTarget { .. })
    }

    /// The monsters (a bit mask) being aimed at.
    #[cfg(test)]
    pub fn aimed_now(&self, party: &Party) -> u8 {
        self.aimed(party)
    }

    #[cfg(test)]
    pub fn is_boss(&self, e: usize) -> bool {
        self.enemies[e].def.boss
    }

    /// Whose turn it is, and how long until party member `m`'s next.
    #[cfg(test)]
    pub fn turn_and_wait(&self, m: usize) -> (Fighter, u32) {
        (self.turn, self.wait[m])
    }

    #[cfg(test)]
    pub fn set_enemy_hp(&mut self, i: usize, hp: u16) {
        self.enemies[i].hp = hp;
    }

    /// What monster `e` still has to steal.
    #[cfg(test)]
    pub fn steal_list(&self, e: usize) -> &[(u16, u8)] {
        &self.enemies[e].steals
    }

    /// `who` tries to steal from `target` there and then.
    #[cfg(test)]
    pub fn try_steal(
        &mut self,
        who: Fighter,
        target: Fighter,
        party: &mut Party,
        inventory: &mut [u8],
    ) -> Sfx {
        self.steal(who, target, party, inventory)
    }

    /// Party member `member` gives monster `e` `item` there and then.
    #[cfg(test)]
    pub fn try_give(
        &mut self,
        (e, item, member): (usize, usize, usize),
        party: &Party,
        inventory: &mut [u8],
        npcs: &mut [Npc],
    ) {
        self.phase = self.give(e, item, member, (party, inventory, npcs)).0;
    }

    /// Monster `e`'s turns so far.
    #[cfg(test)]
    pub fn enemy_turns(&self, e: usize) -> u16 {
        self.enemies[e].turns
    }

    /// Turns party member `m` has left behind a Mirror.
    #[cfg(test)]
    pub fn mirror(&self, m: usize) -> u8 {
        self.mirrors[m]
    }

    /// Party member `member` casts `skill` at `target` there and then.
    #[cfg(test)]
    pub fn try_cast(
        &mut self,
        party: &mut Party,
        member: usize,
        skill: usize,
        target: Fighter,
    ) -> Option<Sfx> {
        self.cast(party, member, skill, target)
    }

    /// Marks monster `i` as felled by an overkill.
    #[cfg(test)]
    pub fn set_overkilled(&mut self, i: usize) {
        self.enemies[i].overkilled = true;
    }

    /// Whether monster `i` was felled by an overkill.
    #[cfg(test)]
    pub fn overkilled(&self, i: usize) -> bool {
        self.enemies[i].overkilled
    }

    /// Makes monster `i` another kind, for trying out scripts.
    #[cfg(test)]
    pub fn set_def(&mut self, i: usize, def: &'static MonsterDef) {
        self.enemies[i].def = def;
    }

    /// What a scroll left on monster `e`.
    #[cfg(test)]
    pub fn status_of(&self, e: usize) -> Option<Status> {
        self.status(e)
    }

    /// The scroll a monster is casting, while it plays.
    #[cfg(test)]
    pub fn casting(&self) -> Option<usize> {
        match self.phase {
            Phase::Act(Act::Spell { scroll, .. }, _) => scroll,
            _ => None,
        }
    }

    /// The item a monster is using on its side, while it plays.
    #[cfg(test)]
    pub fn using(&self) -> Option<usize> {
        self.using
    }

    /// What was left goes in the bag and the Cards.
    #[cfg(test)]
    pub fn take_drops(&mut self, inventory: &mut [u8], cards: &mut cards::Collection) {
        self.collect(inventory, cards);
    }

    /// What monster `e` leaves behind as it falls, alone: items, cards.
    #[cfg(test)]
    pub fn leaves(&mut self, e: usize) -> (u32, u32) {
        (self.dropped, self.dropped_cards) = ([0; ITEM_COUNT], [0; CARD_COUNT]);
        self.levelled_cards = [0; CARD_COUNT];
        self.decide(e, self.enemies[e].def.dead);
        let sum = |counts: &[u8]| counts.iter().map(|&n| u32::from(n)).sum();
        (sum(&self.dropped), sum(&self.dropped_cards))
    }

    /// The skill picker, where the commands go: whose MP on top, their
    /// spells, a few at a time (as wide as the screen at the bottom, beside
    /// the turn order at the top); what the one with the `cursor` does in a
    /// note at the other edge.
    fn draw_skills<D: DrawTarget<Color = Rgb565>>(
        &self,
        d: &mut D,
        party: &Party,
        cursor: usize,
    ) -> Result<(), D::Error> {
        let Fighter::Party(member) = self.turn else {
            return Ok(());
        };
        let size = d.bounding_box().size;
        let (top, stats) = (self.panel_top, &party[member]);
        let spells = skill_list(party, member);
        let line = CHAR.height as i32;
        let (rows, width) = match top {
            true => (SKILL_ROWS, size.width.saturating_sub(COLUMN_MAX + 6)),
            false => (SKILL_ROWS_WIDE, size.width.saturating_sub(4)),
        };
        let height = 4 + line + 3 + rows as i32 * SKILL_ROW + 2;
        let area = Rectangle::new(
            Point::new(2, edge(size, height as u32, top)),
            Size::new(width, height as u32),
        );
        ui::window(d, &area)?;
        let (left, right) = (area.top_left.x + 6, area.top_left.x + width as i32 - 8);
        let y = area.top_left.y + 4;
        ui::text(d, stats.name, Point::new(left, y), WHITE)?;
        let mut s = heapless::String::<12>::new();
        let _ = write!(s, "{}/{}", stats.mp, stats.max_mp);
        ui::text_right(d, &s, Point::new(right, y), WHITE)?;
        let label = right - (s.len() as i32 + 1) * CHAR.width as i32;
        ui::text_right(d, "MP", Point::new(label, y), GREY)?;
        let divider = Rectangle::new(
            Point::new(area.top_left.x + 3, y + line + 1),
            Size::new(width - 6, 1),
        );
        d.fill_solid(&divider, GREY)?;
        let list_top = y + line + 4;
        let first = cursor.saturating_sub(rows - 1);
        for (row, &(skill, progress, with)) in spells.iter().enumerate().skip(first).take(rows) {
            let y = list_top + (row - first) as i32 * SKILL_ROW;
            // A double's MP is theirs and their partner's.
            s.clear();
            let _ = match skills::shares(party, member, skill, with) {
                Some((mine, _, theirs)) => write!(s, "{mine}+{theirs}"),
                None => write!(s, "{}", stats.price(skill, progress)),
            };
            // Grey without the MP for it.
            let usable = affordable(party, member, (skill, progress, with)) && self.allows(skill);
            let color = if usable { WHITE } else { GREY };
            // No "MP" after it, as it's on top: room for the name.
            let after = [(s.as_str(), color), ("", GREY)];
            let entry = (skill, progress, stats.starred(skill));
            skills::draw_row(d, entry, color, (left + 4, right, y), after)?;
            if row == cursor {
                ui::cursor(d, Point::new(left + 2, y + 6), false)?;
            }
        }
        let shown = (rows * SKILL_ROW as usize) as u32;
        ui::scrollbar(d, right + 4, list_top, shown, (first, rows, spells.len()))?;
        // What it does, in a note on the other side: the whole width at the
        // bottom, beside the turns at the top.
        let Some(&(skill, progress, with)) = spells.get(cursor) else {
            return Ok(());
        };
        let note = message_window(size, 2, !top);
        ui::window(d, &note)?;
        let at = note.top_left + Point::new(5, 4);
        let width = note.size.width - 10;
        let ticks = u32::from(self.tick);
        ui::marquee(d, SKILLS[skill].about, at, width, ticks, WHITE)?;
        let mut second = heapless::String::<32>::new();
        let partner = skills::shares(party, member, skill, with);
        let color = match (affordable(party, member, (skill, progress, with)), progress) {
            _ if !self.allows(skill) => {
                let _ = second.push_str("Needs the Cards");
                GREY
            }
            (false, _) => {
                let mine = match partner {
                    Some((mine, ..)) => mine,
                    None => stats.price(skill, progress),
                };
                let _ = match partner {
                    Some((_, p, theirs)) if stats.affords(mine) => {
                        write!(second, "{} lacks {}", party[p].name, theirs.unit())
                    }
                    _ => write!(second, "Not enough {}", mine.unit()),
                };
                GREY
            }
            (_, Some(_)) => {
                let _ = second.push_str("Still learning");
                GREY
            }
            _ => {
                let power = stats.power(skill, progress);
                let _ = match (SKILLS[skill].kind, partner) {
                    (Kind::Spell(..), _) => write!(second, "{power} damage"),
                    (Kind::Tech(..), _) => write!(second, "{power}% of a hit"),
                    (Kind::Star { .. }, _) if heals(skill) => {
                        write!(second, "Heals {power} HP each")
                    }
                    (Kind::Star { .. }, _) => write!(second, "{power} damage each"),
                    (Kind::Mirror(_), _) => write!(second, "Reflects for {power} turns"),
                    (Kind::Sap(_), _) => write!(second, "Draws {power} MP"),
                    (Kind::Boost(boost), _) => {
                        write!(second, "{} for {BOOST_TURNS} turns", boost.name())
                    }
                    (Kind::Double { .. }, Some((_, p, _))) if skills::mends(skill) => {
                        let hp = skills::mend_hp(party, member, skill, with).unwrap_or(power);
                        write!(second, "Heals {hp} each, with {}", party[p].name)
                    }
                    (Kind::Double { spell, .. }, Some((_, p, _))) => {
                        let element = SKILLS[spell].element().map_or("", Spell::name);
                        write!(second, "{power}% {element}, with {}", party[p].name)
                    }
                    (Kind::Steal, _) => second.write_str("Takes an item a foe has"),
                    (Kind::Card, _) => second.write_str("Its card, likelier weak"),
                    (Kind::Redeem { .. }, _) => second.write_str("A card for two items"),
                    _ => write!(second, "Heals {power} HP"),
                };
                WHITE
            }
        };
        ui::marquee(d, &second, at + Point::new(0, line), width, ticks, color)
    }

    /// The numbers rising over heads: HP back, damage, MP back and taken.
    #[cfg(test)]
    pub fn numbers(&self) -> [std::vec::Vec<u16>; 4] {
        // An overkill's is damage too.
        let of = |kind: Number| {
            let as_damage = |n| {
                if matches!(n, Number::Overkill | Number::Sneak) {
                    Number::Damage
                } else {
                    n
                }
            };
            let numbers = self
                .popups
                .iter()
                .filter(move |p| as_damage(p.kind) == kind);
            numbers.map(|p| p.value).collect()
        };
        [
            of(Number::Hp),
            of(Number::Damage),
            of(Number::Mp),
            of(Number::MpLost),
        ]
    }

    #[cfg(test)]
    pub fn enemy_name(&self, i: usize) -> &str {
        self.enemies[i].def.name
    }

    /// Battle time between party member `m`'s turns.
    #[cfg(test)]
    pub fn delay_of(&self, m: usize, party: &Party) -> u32 {
        self.delay(Fighter::Party(m), party)
    }

    #[cfg(test)]
    pub fn enemy_count(&self) -> usize {
        self.enemies.len()
    }

    #[cfg(test)]
    pub fn message(&self) -> &str {
        &self.message
    }

    /// What winning brought, once it's won, a line after another.
    #[cfg(test)]
    pub fn result(&self) -> Option<std::string::String> {
        let lines = self.results.iter().map(|(line, ..)| line.as_str());
        let lines: Vec<&str> = lines.collect();
        matches!(self.phase, Phase::Won(_)).then(|| lines.join(" "))
    }

    /// Its music, once, as soon as its turns show: so a monster felled by
    /// a first strike never stops the map's.
    pub fn take_music(&mut self) -> Option<u8> {
        self.music
            .take_if(|_| self.first_strike.is_none() && !matches!(self.phase, Phase::Won(_)))
    }

    /// The NPCs of the monsters that got away in smoke, to stay gone.
    pub fn retreated(&self) -> impl Iterator<Item = usize> + '_ {
        self.enemies.iter().filter(|e| e.retreated).map(|e| e.npc)
    }

    /// The party member choosing what to do: a bot's cue, see
    /// [`Battle::choose`].
    #[cfg(test)]
    pub fn choosing(&self) -> Option<usize> {
        match (self.phase, self.turn) {
            (Phase::Command(_), Fighter::Party(m)) => Some(m),
            _ => None,
        }
    }

    /// The foes standing: which, their HP and most HP, and whether a
    /// mirror would turn a spell back.
    #[cfg(test)]
    pub fn foes(&self) -> impl Iterator<Item = (usize, u16, u16, bool)> + '_ {
        self.targets().map(|e| {
            let enemy = &self.enemies[e];
            (e, enemy.hp, enemy.max_hp, enemy.mirror > 0)
        })
    }

    /// Foe `e`, as its kind is.
    pub fn foe(&self, e: usize) -> &'static MonsterDef {
        self.enemies[e].def
    }

    /// Puts the menus on `choice`, for a bot: the next A does it, as a
    /// player's would.
    #[cfg(test)]
    pub fn choose(&mut self, choice: Choice) {
        if !matches!(self.turn, Fighter::Party(_)) {
            return;
        }
        self.with = None;
        self.phase = match choice {
            Choice::Attack(enemy) => Phase::Target {
                enemy,
                item: None,
                skill: None,
            },
            Choice::Skill(skill, Fighter::Enemy(enemy)) => Phase::Target {
                enemy,
                item: None,
                skill: Some(skill),
            },
            Choice::Skill(skill, Fighter::Party(member)) => Phase::SkillTarget { skill, member },
            Choice::Item(item, who) => Phase::ItemTarget { item, who },
            Choice::Defend => Phase::Defend,
        };
    }

    /// Won: over now, the cheer cut short.
    pub fn hurry(&mut self) {
        if let Phase::Won(_) = self.phase {
            self.phase = Phase::Won(WIN_POSE);
        }
    }

    /// What winning brought, as lines for notes, whether each lingers, and
    /// what the "Got" one names first.
    pub fn take_results(&mut self) -> heapless::Vec<(Line, bool, Option<Gain>), 8> {
        core::mem::take(&mut self.results)
    }

    /// Where party member `i` stands.
    #[cfg(test)]
    pub fn spot(&self, i: usize) -> Point {
        self.spots[i]
    }

    /// Whether a party member is choosing what to do.
    #[cfg(test)]
    pub fn commanding(&self) -> bool {
        matches!(self.phase, Phase::Command(_))
    }

    fn fighter(&self, i: usize) -> Fighter {
        if i < MAX_PARTY {
            Fighter::Party(i)
        } else {
            Fighter::Enemy(i - MAX_PARTY)
        }
    }

    fn slot(fighter: Fighter) -> usize {
        match fighter {
            Fighter::Party(i) => i,
            Fighter::Enemy(i) => MAX_PARTY + i,
        }
    }

    fn speed(&self, fighter: Fighter, party: &Party) -> u16 {
        match fighter {
            Fighter::Party(i) => party.get(i).map_or(1, |s| s.get(Stat::Speed)),
            Fighter::Enemy(i) => self.enemies.get(i).map_or(1, |e| e.def.speed),
        }
    }

    /// Battle time between `fighter`'s turns: twice as long slowed, half
    /// as long with Haste, two thirds with a song's.
    fn delay(&self, fighter: Fighter, party: &Party) -> u32 {
        let delay = TURN / u32::from(self.speed(fighter, party).max(1));
        match fighter {
            Fighter::Enemy(e) if self.status(e) == Some(Status::Slow) => delay * 2,
            Fighter::Party(m) if self.boost(m) == Some(Boost::Haste) => self.hasted(m, delay),
            _ => delay,
        }
    }

    /// `wait` with party member `m`'s Haste: half of it, two thirds with a
    /// song's.
    fn hasted(&self, m: usize, wait: u32) -> u32 {
        match self.sung(m) {
            true => wait * 2 / 3,
            false => wait / 2,
        }
    }

    /// Whether party member `m`'s boost is a song's, half as strong: what
    /// it adds is divided by this.
    fn sung(&self, m: usize) -> bool {
        self.sung & 1 << m != 0
    }

    /// What party member `m`'s boost adds to `n`, a half of it: a quarter
    /// with a song's.
    fn boosted(&self, m: usize, n: u16) -> u16 {
        n.saturating_add(n / if self.sung(m) { 4 } else { 2 })
    }

    /// The boost party member `m` has from a dish.
    pub(crate) fn boost(&self, m: usize) -> Option<Boost> {
        self.boosts[m].map(|(boost, _)| boost)
    }

    /// Party member `m` gets a dish's `boost`, for their next few turns;
    /// or a song's, half as strong, unless they have a dish's: whether
    /// they got it.
    fn give_boost(&mut self, m: usize, boost: Boost, song: bool) -> bool {
        if song && self.boosts[m].is_some() && !self.sung(m) {
            return false;
        }
        // Hasted now: what's left of the wait shortens too.
        let was = self.boost(m);
        self.sung = (self.sung & !(1 << m)) | u8::from(song) << m;
        if boost == Boost::Haste && was != Some(Boost::Haste) {
            self.wait[m] = self.hasted(m, self.wait[m]);
        }
        self.boosts[m] = Some((boost, BOOST_TURNS));
        true
    }

    /// Party member `m`'s attack: half as much again with Power, a quarter
    /// with a song's.
    fn attack(&self, m: usize, party: &Party) -> u16 {
        let attack = party[m].get(Stat::Attack);
        match self.boost(m) {
            Some(Boost::Power) => self.boosted(m, attack),
            _ => attack,
        }
    }

    /// Party member `m`'s defense: half as much again with Guard, a
    /// quarter with a song's.
    fn party_defense(&self, m: usize, party: &Party) -> u16 {
        let defense = party[m].get(Stat::Defense);
        match self.boost(m) {
            Some(Boost::Guard) => self.boosted(m, defense),
            _ => defense,
        }
    }

    /// The colour of the ring around party member `m` with a boost, while
    /// it blinks on.
    /// With a Mirror too, the two take turns.
    pub fn boost_ring(&self, m: usize) -> Option<Rgb565> {
        let blink = self.tick / RING_BLINK;
        let boost = self.boost(m).map(boost_color);
        let mirror = (self.mirrors[m] > 0).then_some(MIRROR_RING);
        let ring = if blink.is_multiple_of(4) {
            boost.or(mirror)
        } else {
            mirror.or(boost)
        };
        ring.filter(|_| blink.is_multiple_of(2))
    }

    /// The fallen monsters in `revived` (a mask) back on their feet, with
    /// `hp` or all of theirs; the mask.
    fn revive(&mut self, revived: u8, hp: Option<u16>, party: &Party, npcs: &mut [Npc]) -> u8 {
        for o in (0..self.enemies.len()).filter(|&o| revived & 1 << o != 0) {
            let enemy = &mut self.enemies[o];
            enemy.hp = hp.map_or(enemy.max_hp, |hp| hp.min(enemy.max_hp));
            (enemy.down, enemy.overkilled) = (false, false);
            npcs[enemy.npc].hidden = false;
            let fighter = Fighter::Enemy(o);
            self.wait[Self::slot(fighter)] = self.delay(fighter, party);
        }
        revived
    }

    /// Party member `m` pays `price`: HP lost shows.
    fn pay(&mut self, party: &mut Party, m: usize, price: Price) {
        party[m].pay(price);
        if let Price::Hp(hp) = price {
            self.popup(self.spots[m], hp, Number::Damage);
        }
    }

    /// Party member `m` tries to turn monster `e` into its card: the
    /// likelier the more of its HP it's lost. Taken, it's beaten, but
    /// leaves only the card.
    fn capture(&mut self, e: usize, party: &mut Party) -> Sfx {
        let Some(card) = self.card_of(e) else {
            return Sfx::Denied;
        };
        let enemy = &self.enemies[e];
        let lost = u32::from(enemy.max_hp - enemy.hp.min(enemy.max_hp));
        let chance =
            CAPTURE_LEAST + (CAPTURE_MOST - CAPTURE_LEAST) * lost / u32::from(enemy.max_hp.max(1));
        #[cfg(test)]
        let chance = self.capture_chance.unwrap_or(chance);
        if self.roll() % 100 >= chance {
            self.say(format_args!("It slips free!"));
            return Sfx::Denied;
        }
        let enemy = &mut self.enemies[e];
        (enemy.hp, enemy.captured) = (0, true);
        self.dropped_cards[usize::from(card)] += 1;
        self.say(format_args!("Got {} card!", CARDS[usize::from(card)].name));
        self.popup(self.over(Fighter::Enemy(e)), card, Number::Card);
        // Mastered by captures.
        self.practise(party, CAPTURE_PRACTICE);
        Sfx::Item
    }

    /// Monster `e`'s card, for Card: none for a boss.
    fn card_of(&self, e: usize) -> Option<u16> {
        let def = self.enemies[e].def;
        def.card.filter(|_| !def.boss)
    }

    /// Whether `skill` can be used here, the MP aside: Card only with the
    /// Cards, to keep a card in.
    fn allows(&self, skill: usize) -> bool {
        let card = matches!(SKILLS[skill].kind, Kind::Card | Kind::Redeem { .. });
        !card || self.cards
    }

    /// Whether there's room for another monster.
    fn room(&self) -> bool {
        self.enemies.len() + self.summons.len() < MAX_ENEMIES
    }

    /// Monster `e` turns into `def`, keeping its share of HP unless `full`;
    /// as new to its script, with its looks.
    fn change(&mut self, e: usize, def: &'static MonsterDef, full: bool, npcs: &mut [Npc]) {
        let enemy = &mut self.enemies[e];
        let share = u32::from(enemy.hp) * u32::from(def.hp) / u32::from(enemy.max_hp.max(1));
        enemy.hp = if full { def.hp } else { (share as u16).max(1) };
        (enemy.def, enemy.max_hp, enemy.sprite) = (def, def.hp, def.sprite);
        (enemy.flags, enemy.turns, enemy.status) = (0, 0, None);
        enemy.steals = def.steals.iter().copied().take(MAX_STEALS).collect();
        npcs[enemy.npc].actor.sprite = def.sprite;
    }

    /// Monster `e` summons another, or splits, beside it where there's
    /// room; it comes once the game has made its NPC.
    fn summon(&mut self, e: usize, deed: Deed) {
        let enemy = &self.enemies[e];
        let (def, sprite, hp, max_hp) = match deed {
            Deed::Summon(kind) => {
                let def = &MONSTERS[usize::from(kind)];
                (def, def.sprite, def.hp, def.hp)
            }
            Deed::Split(true) => (enemy.def, enemy.sprite, enemy.max_hp, enemy.max_hp),
            _ => (enemy.def, enemy.sprite, enemy.hp / 2, enemy.max_hp),
        };
        if deed == Deed::Split(false) {
            self.enemies[e].hp -= hp;
        }
        // The first spot beside it clear of everyone.
        let taken: heapless::Vec<Point, { MAX_PARTY + 2 * MAX_ENEMIES }> = (self.enemies.iter())
            .map(|other| other.at)
            .chain(self.summons.iter().map(|s| self.enemies[e].at + s.offset))
            .chain(self.spots.iter().copied())
            .collect();
        let at = self.enemies[e].at;
        let offset = [
            (-24, 0),
            (24, 0),
            (0, -24),
            (0, 24),
            (-24, -24),
            (24, -24),
            (-24, 24),
            (24, 24),
        ]
        .map(|(x, y)| Point::new(x, y))
        .into_iter()
        .find(|&d| {
            taken
                .iter()
                .all(|&p| (at + d - p).x.abs() >= 16 || (at + d - p).y.abs() >= 16)
        })
        .unwrap_or(Point::new(-24, 0));
        let npc = self.enemies[e].npc;
        let _ = self.summons.push(Summon {
            npc,
            def,
            offset,
            sprite,
            hp,
            max_hp,
        });
    }

    /// The monsters summoned, for the game to make their NPCs.
    pub fn take_summons(&mut self) -> heapless::Vec<Summon, MAX_ENEMIES> {
        core::mem::take(&mut self.summons)
    }

    /// `summon` comes into the battle as NPC `npc`, in the puff of smoke
    /// that's playing.
    pub fn join(&mut self, npc: usize, summon: &Summon, npcs: &[Npc], party: &Party) {
        let mut enemy = Enemy::new(npc, summon.def, &npcs[npc], summon.max_hp);
        enemy.hp = summon.hp;
        let weak_point = |b: &Enemy| b.def.weak_point.map(|k| &MONSTERS[usize::from(k)]);
        enemy.weak = (self.enemies.iter())
            .any(|b| weak_point(b).is_some_and(|w| core::ptr::eq(w, summon.def)));
        let e = self.enemies.len();
        if self.enemies.push(enemy).is_err() {
            return;
        }
        self.summoned_from.get_or_insert(npc);
        self.wait[Self::slot(Fighter::Enemy(e))] = self.delay(Fighter::Enemy(e), party);
        if let Phase::Act(Act::Puff(mask), t) = self.phase {
            self.phase = Phase::Act(Act::Puff(mask | 1 << e), t);
        }
    }

    /// Who a spell cast by `caster` at party member `m` lands on: behind a
    /// Mirror, it bounces back to whoever cast it.
    fn bounce(&mut self, m: usize, caster: Fighter) -> Fighter {
        if self.mirrors[m] == 0 || caster == Fighter::Party(m) {
            return Fighter::Party(m);
        }
        caster
    }

    /// What a scroll left on monster `e`.
    fn status(&self, e: usize) -> Option<Status> {
        self.enemies.get(e)?.status.map(|(status, _)| status)
    }

    /// Monster `e`'s defense: halved while shocked.
    fn defense(&self, e: usize) -> u16 {
        let defense = self.enemies[e].def.defense;
        match self.status(e) {
            Some(Status::Shock) => defense / 2,
            _ => defense,
        }
    }

    /// The colour of the ring around monster `e`, while it blinks on.
    /// With a Mirror too, the two take turns.
    pub fn ring(&self, e: usize) -> Option<Rgb565> {
        let blink = self.tick / RING_BLINK;
        let status = self.status(e).map(|status| status.look().0);
        let mirror = (self.enemies.get(e)?.mirror > 0).then_some(MIRROR_RING);
        let ring = if blink.is_multiple_of(4) {
            status.or(mirror)
        } else {
            mirror.or(status)
        };
        ring.filter(|_| blink.is_multiple_of(2))
    }

    fn alive(&self, fighter: Fighter, party: &Party) -> bool {
        match fighter {
            Fighter::Party(i) => party.get(i).is_some_and(|s| s.hp > 0),
            Fighter::Enemy(i) => self.enemies.get(i).is_some_and(|e| e.hp > 0),
        }
    }

    /// Whoever's turn comes first after `wait`.
    fn first(&self, wait: &[u32], party: &Party) -> Option<Fighter> {
        (0..wait.len())
            .map(|i| self.fighter(i))
            .filter(|&f| self.alive(f, party) && !self.weak(f))
            .min_by_key(|&f| wait[Self::slot(f)])
    }

    /// The next turns, starting with the current one, with how long from
    /// now each comes; while a party member chooses, as if they'd done
    /// what's under the cursor, by its rank.
    pub fn turn_order(&self, party: &Party) -> heapless::Vec<(Fighter, u32), PREVIEW> {
        let mut order = heapless::Vec::new();
        let _ = order.push((self.turn, 0));
        let mut wait = self.wait;
        if let Some(rank) = self.pending_rank(party) {
            wait[Self::slot(self.turn)] = self.delay(self.turn, party) * rank / NORMAL_RANK;
            // A double holds back whoever does it with them too.
            if let Some(p) = self.pending_partner(party) {
                let other = Fighter::Party(p);
                wait[p] += self.delay(other, party) * rank / NORMAL_RANK;
            }
        }
        while !order.is_full() {
            let Some(next) = self.first(&wait, party) else {
                break;
            };
            let _ = order.push((next, wait[Self::slot(next)]));
            wait[Self::slot(next)] += self.delay(next, party);
        }
        // Choosing a double, whoever does it with them shows, last if
        // that's later.
        if let Some(p) = self.pending_partner(party)
            && !order.iter().skip(1).any(|&(f, _)| f == Fighter::Party(p))
        {
            for _ in 0..PREVIEW * 8 {
                let Some(next) = self.first(&wait, party) else {
                    break;
                };
                if next == Fighter::Party(p) {
                    if let Some(last) = order.last_mut() {
                        *last = (next, wait[Self::slot(next)]);
                    }
                    break;
                }
                wait[Self::slot(next)] += self.delay(next, party);
            }
        }
        order
    }

    fn next_turn(&mut self, party: &mut Party) {
        (self.practising, self.first_strike) = (None, None);
        let Some(next) = self.first(&self.wait, party) else {
            return;
        };
        let elapsed = self.wait[Self::slot(next)];
        for w in &mut self.wait {
            *w = w.saturating_sub(elapsed);
        }
        // A boost counts down with its turns, as a Mirror does; Regen heals
        // at each.
        match next {
            Fighter::Party(m) => self.mirrors[m] = self.mirrors[m].saturating_sub(1),
            Fighter::Enemy(e) => {
                let enemy = &mut self.enemies[e];
                enemy.mirror = enemy.mirror.saturating_sub(1);
            }
        }
        if let Fighter::Party(m) = next
            && let Some((boost, turns)) = self.boosts[m]
        {
            self.boosts[m] = turns.checked_sub(1).map(|turns| (boost, turns));
            // As RPGs do, the number is what it gives, not what fits.
            let stats = &mut party[m];
            if self.boosts[m].is_some() && boost == Boost::Regen && stats.hp > 0 {
                let tenth = if self.sung(m) { 20 } else { 10 };
                let regen = (stats.max_hp / tenth).max(1);
                stats.hp = stats.hp.saturating_add(regen).min(stats.max_hp);
                self.popup(self.spots[m], regen, Number::Hp);
            }
        }
        // Passive scrolls worn: HP and MP back.
        if let Fighter::Party(m) = next
            && party[m].hp > 0
        {
            let (hp, mp) = party[m].passive();
            let stats = &mut party[m];
            let hp = (u32::from(stats.max_hp) * u32::from(hp) / 100) as u16;
            let mp = (u32::from(stats.max_mp) * u32::from(mp) / 100) as u16;
            if hp > 0 {
                stats.hp = stats.hp.saturating_add(hp).min(stats.max_hp);
                self.popup(self.spots[m], hp, Number::Hp);
            }
            if mp > 0 {
                stats.mp = stats.mp.saturating_add(mp).min(stats.max_mp);
                self.popup(self.spots[m], mp, Number::Mp);
            }
        }
        // A Leak Scroll worn: now and then, a drop of MP.
        if let Fighter::Party(m) = next
            && let Some(n) = party[m].leak()
            && party[m].mp > 0
            && self.roll().is_multiple_of(u32::from(n))
        {
            party[m].mp -= 1;
            self.popup(self.spots[m], 1, Number::MpLost);
        }
        // Scan★ held: MP each of the holder's turns, let go without.
        if let Fighter::Party(m) = next
            && self.focus == Some(m)
        {
            party[m].mp = party[m].mp.saturating_sub(1);
            self.popup(self.spots[m], 1, Number::MpLost);
            if party[m].mp == 0 {
                self.focus = None;
                self.say(format_args!("The scan fades."));
            }
        }
        self.wait[Self::slot(next)] = self.delay(next, party);
        self.turn = next;
        match next {
            Fighter::Party(m) => self.guarding &= !(1 << m),
            // A status shows on each of its turns.
            Fighter::Enemy(e) if self.enemies[e].status.is_some() => {
                self.enemies[e].bubble = BUBBLE_TICKS;
            }
            Fighter::Enemy(_) => {}
        }
        self.message.clear();
        self.phase = match next {
            Fighter::Party(_) => Phase::Command(0),
            // The strike itself shows who attacks whom.
            Fighter::Enemy(_) => Phase::Windup(SHOW_TICKS / 2),
        };
    }

    /// Party member `member`'s Attack at monster `target`: now and then a
    /// critical hit, more often with a sharp weapon or Focus, twice the
    /// damage; or with a weapon that may, a kill outright, not a boss.
    fn plain_attack(&mut self, member: usize, target: usize, party: &Party) -> Act {
        let attack = self.attack(member, party);
        let damage = self.damage(attack, self.defense(target));
        let weapon = party[member].worn(Slot::Weapon);
        let focus = match self.boost(member) {
            Some(Boost::Focus) if self.sung(member) => FOCUS_CRITICAL / 2,
            Some(Boost::Focus) => FOCUS_CRITICAL,
            _ => 0,
        };
        let chance = BASE_CRITICAL + weapon.map_or(0, |w| u32::from(ITEMS[w].critical)) + focus;
        let critical = self.roll() % 100 < chance;
        let kill = weapon.map_or(0, |w| u32::from(ITEMS[w].kill));
        #[cfg(test)]
        let kill = self.kill_chance.unwrap_or(kill);
        let kill = kill > 0 && !self.enemies[target].def.boss && self.roll() % 100 < kill;
        Act::Strike {
            who: Fighter::Party(member),
            target: Fighter::Enemy(target),
            damage: if critical {
                damage.saturating_mul(2)
            } else {
                damage
            },
            critical: critical && !kill,
            kill,
            drain: false,
        }
    }

    /// Whether the column of turns shows: not while a first strike plays
    /// out, so a monster felled by it never sees it, nor once it's won.
    pub(crate) fn shows_turns(&self) -> bool {
        self.first_strike.is_none() && !matches!(self.phase, Phase::Won(_))
    }

    fn roll(&mut self) -> u32 {
        // xorshift32
        self.rng ^= self.rng << 13;
        self.rng ^= self.rng >> 17;
        self.rng ^= self.rng << 5;
        self.rng
    }

    /// `n`, give or take [`SPREAD`] in a hundred, at least 1.
    pub(crate) fn spread(&mut self, n: u16) -> u16 {
        #[cfg(test)]
        if self.steady {
            return n;
        }
        let percent = 100 - SPREAD + self.roll() % (2 * SPREAD + 1);
        (u32::from(n) * percent / 100).clamp(1, u16::MAX.into()) as u16
    }

    /// A fighter's luck.
    fn luck(&self, who: Fighter, party: &Party) -> u16 {
        match who {
            Fighter::Party(m) => party[m].get(Stat::Luck),
            Fighter::Enemy(e) => self.enemies[e].def.luck,
        }
    }

    /// Whether `who`'s strike lands on `target`: their luck in a hundred
    /// of its, within [`MIN_HIT`] and [`MAX_HIT`].
    pub(crate) fn lands(&mut self, who: Fighter, target: Fighter, party: &Party) -> bool {
        #[cfg(test)]
        if self.steady {
            return true;
        }
        let (luck, against) = (self.luck(who, party), self.luck(target, party).max(1));
        let chance = (u32::from(luck) * 100 / u32::from(against)).clamp(MIN_HIT, MAX_HIT);
        self.roll() % 100 < chance
    }

    fn damage(&mut self, attack: u16, defense: u16) -> u16 {
        let extra = (self.roll() % (u32::from(attack) / 2 + 1)) as u16;
        (attack + extra).saturating_sub(defense / 2).max(1)
    }

    fn popup(&mut self, at: Point, value: u16, kind: Number) {
        if self.popups.is_full() {
            self.popups.remove(0);
        }
        let _ = self.popups.push(Popup {
            at,
            value,
            kind,
            ticks: POPUP_TICKS,
        });
    }

    fn say(&mut self, args: core::fmt::Arguments) {
        self.message.clear();
        let _ = self.message.write_fmt(args);
    }

    /// Where `skill` is among `member`'s spells, for the cursor.
    fn skill_cursor(&self, party: &Party, member: usize, skill: usize) -> usize {
        let spells = skill_list(party, member);
        let listed = |&(s, _, with): &Listed| s == skill && (with.is_none() || with == self.with);
        spells.iter().position(listed).unwrap_or(0)
    }

    /// `member` casts `skill` at `target`: its MP used, and if it doesn't
    /// fizzle (while it's being learnt it may), the spell or the healing.
    fn cast(
        &mut self,
        party: &mut Party,
        member: usize,
        skill: usize,
        target: Fighter,
    ) -> Option<Sfx> {
        match (SKILLS[skill].kind, target) {
            (Kind::Double { .. }, Fighter::Enemy(e)) => {
                return self.double(party, member, skill, e);
            }
            (Kind::Double { .. }, Fighter::Party(_)) => return self.wheel(party, member, skill),
            _ => {}
        }
        let spells = party[member].spells();
        let (_, progress) = *spells.iter().find(|&&(s, _)| s == skill)?;
        let stats = &mut party[member];
        let (price, power) = (stats.price(skill, progress), stats.power(skill, progress));
        self.pay(party, member, price);
        if self.roll() % 100 >= skills::success(progress) {
            match SKILLS[skill].kind {
                Kind::Tech(..) => self.say(format_args!("{} misses!", SKILLS[skill].name)),
                _ => self.say(format_args!("The spell fizzles!")),
            }
            self.phase = Phase::Show(SHOW_TICKS);
            return Some(Sfx::Denied);
        }
        self.practising = Some((member, skill));
        match (SKILLS[skill].kind, target) {
            (Kind::Spell(spell, _), Fighter::Enemy(_)) => {
                // Each cast a little more at home in its element.
                party[member].lean(spell, skills::CAST_STEP);
                let cast = Act::Spell {
                    spell,
                    who: Fighter::Party(member),
                    target,
                    damage: power,
                    scroll: None,
                    sap: false,
                };
                self.phase = Phase::Act(cast, 0);
                Some(spell_look(spell).sound)
            }
            // Ice drawing MP out of the foe, as monsters sap the party's.
            (Kind::Sap(_), Fighter::Enemy(_)) => {
                party[member].lean(Spell::Ice, skills::CAST_STEP);
                let sap = Act::Spell {
                    spell: Spell::Ice,
                    who: Fighter::Party(member),
                    target,
                    damage: power,
                    scroll: None,
                    sap: true,
                };
                self.phase = Phase::Act(sap, 0);
                Some(spell_look(Spell::Ice).sound)
            }
            // Seeing into it; mastered it's the same in battle, Scan★ is
            // for the map.
            (Kind::Scan, Fighter::Enemy(e)) => {
                party[member].practise(skill, MIRROR_PRACTICE);
                self.phase = Phase::Scan(e);
                Some(Sfx::Open)
            }
            (kind @ (Kind::Steal | Kind::Card), Fighter::Enemy(_)) => {
                let steal = Act::Steal {
                    who: Fighter::Party(member),
                    target,
                    card: kind == Kind::Card,
                    snatch: None,
                };
                self.phase = Phase::Act(steal, 0);
                None
            }
            // A technique: a strike, `power` in a hundred of a plain one.
            (Kind::Tech(_, Reach::One), Fighter::Enemy(e)) => {
                let strike = Act::Strike {
                    who: Fighter::Party(member),
                    target,
                    damage: self.tech_damage(member, e, power, party),
                    critical: false,
                    kill: false,
                    drain: false,
                };
                self.phase = Phase::Act(strike, 0);
                None
            }
            // At a line or a zone of them, one after another.
            (Kind::Tech(_, reach), Fighter::Enemy(e)) => {
                self.phase = Phase::Act(self.sweep(member, reach, e, power, None), 0);
                None
            }
            // Mastered beside its plain one: a spell at a zone, a line or
            // every monster, its element counting; healing for everyone.
            (Kind::Star { of, spread, .. }, Fighter::Enemy(e)) => {
                let Kind::Spell(spell, _) = SKILLS[of].kind else {
                    return None;
                };
                party[member].lean(spell, skills::CAST_STEP);
                let hit = match spread {
                    Spread::Zone => self.reached(member, Reach::Spin, e),
                    Spread::Line => self.reached(member, Reach::Dash, e),
                    Spread::All => self.targets().fold(0, |mask, e| mask | 1 << e),
                };
                let blast = Act::Blast {
                    who: Fighter::Party(member),
                    damage: power,
                    hit,
                    spell: Some(spell),
                };
                self.phase = Phase::Act(blast, 0);
                Some(spell_look(spell).sound)
            }
            (Kind::Star { .. }, Fighter::Party(_)) => {
                party[member].lean_with(skill, skills::CAST_STEP);
                let mut healed = 0;
                for (m, stats) in party.iter_mut().enumerate().filter(|(_, s)| s.hp > 0) {
                    stats.hp = stats.hp.saturating_add(power).min(stats.max_hp);
                    self.popup(self.spots[m], power, Number::Hp);
                    healed |= 1 << m;
                }
                let heal = Act::Heal {
                    party: healed,
                    enemies: 0,
                };
                self.phase = Phase::Act(heal, 0);
                Some(Sfx::Heal)
            }
            (Kind::Mirror(_), Fighter::Party(m)) => {
                party[member].lean_with(skill, skills::CAST_STEP);
                party[member].practise(skill, MIRROR_PRACTICE);
                self.mirrors[m] = power.min(u8::MAX.into()) as u8;
                let heal = Act::Heal {
                    party: 1 << m,
                    enemies: 0,
                };
                self.phase = Phase::Act(heal, 0);
                Some(spell_look(Spell::Ice).sound)
            }
            // A dish's boost, bounced as healing is.
            (Kind::Boost(boost), Fighter::Party(m)) => {
                party[member].lean_with(skill, skills::CAST_STEP);
                party[member].practise(skill, MIRROR_PRACTICE);
                let Fighter::Party(m) = self.bounce(m, Fighter::Party(member)) else {
                    return None;
                };
                self.give_boost(m, boost, false);
                let heal = Act::Heal {
                    party: 1 << m,
                    enemies: 0,
                };
                self.phase = Phase::Act(heal, 0);
                Some(Sfx::Heal)
            }
            (Kind::Heal(_), Fighter::Party(m)) => {
                let Fighter::Party(m) = self.bounce(m, Fighter::Party(member)) else {
                    return None;
                };
                party[member].lean_with(skill, skills::CAST_STEP);
                let healed = &mut party[m];
                let hp = healed.hp;
                healed.hp = healed.hp.saturating_add(power).min(healed.max_hp);
                let gave = party[m].hp - hp;
                self.practise(party, gave);
                // What it gives, even past their max.
                self.popup(self.spots[m], power, Number::Hp);
                let heal = Act::Heal {
                    party: 1 << m,
                    enemies: 0,
                };
                self.phase = Phase::Act(heal, 0);
                Some(Sfx::Heal)
            }
            _ => None,
        }
    }

    /// Party member `member` does double technique `skill` at monster
    /// `target` with whoever does it with them: both pay their MP, and the
    /// other's next turn waits as if they'd done it alone.
    fn double(
        &mut self,
        party: &mut Party,
        member: usize,
        skill: usize,
        target: usize,
    ) -> Option<Sfx> {
        let Kind::Double { hit, tech, spell } = SKILLS[skill].kind else {
            return None;
        };
        let (Kind::Tech(_, reach), Kind::Spell(element, _)) =
            (SKILLS[tech].kind, SKILLS[spell].kind)
        else {
            return None;
        };
        let (doer, giver) = skills::pair(party, member, skill, self.with)?;
        let (theirs, own) = (
            party[doer].price(tech, None),
            party[giver].price(spell, None),
        );
        self.pay(party, doer, theirs);
        self.pay(party, giver, own);
        party[giver].lean(element, skills::CAST_STEP);
        let other = Fighter::Party(if doer == member { giver } else { doer });
        let rank = u32::from(SKILLS[skill].rank);
        self.wait[Self::slot(other)] += self.delay(other, party) * rank / NORMAL_RANK;
        let sweep = self.sweep(doer, reach, target, hit, Some((element, giver)));
        self.phase = Phase::Act(sweep, 0);
        Some(spell_look(element).sound)
    }

    /// Party member `member` does healing double `skill` with whoever
    /// does it with them, for the party: both pay their MP, the other
    /// waits, as for [`Self::double`].
    fn wheel(&mut self, party: &mut Party, member: usize, skill: usize) -> Option<Sfx> {
        let Kind::Double { tech, spell, .. } = SKILLS[skill].kind else {
            return None;
        };
        let hp = skills::mend_hp(party, member, skill, self.with)?;
        let (doer, giver) = skills::pair(party, member, skill, self.with)?;
        let (theirs, own) = (
            party[doer].price(tech, None),
            party[giver].price(spell, None),
        );
        self.pay(party, doer, theirs);
        self.pay(party, giver, own);
        party[giver].lean_with(spell, skills::CAST_STEP);
        let other = Fighter::Party(if doer == member { giver } else { doer });
        let rank = u32::from(SKILLS[skill].rank);
        self.wait[Self::slot(other)] += self.delay(other, party) * rank / NORMAL_RANK;
        self.phase = Phase::Act(Act::Wheel { doer, hp }, 0);
        Some(Sfx::Slash)
    }

    /// Where a healing double's shuriken is `t` ticks into its whirl
    /// round the party, from `doer`, a little over once round; `None`
    /// before and after.
    fn wheel_at(&self, doer: usize, t: i32, party: &Party) -> Option<Point> {
        if !(0..=i32::from(WHEEL_TICKS)).contains(&t) {
            return None;
        }
        let standing = (0..party.len()).filter(|&m| party[m].hp > 0);
        let centres = standing.map(|m| self.body(Fighter::Party(m)).center());
        let (low, high) = centres.fold(None, |around: Option<(Point, Point)>, p| match around {
            None => Some((p, p)),
            Some((a, b)) => Some((a.component_min(p), b.component_max(p))),
        })?;
        let (middle, half) = ((low + high) / 2, (high - low) / 2 + Point::new(14, 12));
        let from = self.body(Fighter::Party(doer)).center() - middle;
        let round = &sweep::ROUND;
        let start = (0..round.len())
            .max_by_key(|&i| round[i].0 * from.x.signum() + round[i].1 * from.y.signum())
            .unwrap_or(0) as i32;
        let steps = round.len() as i32 * 5 / 4;
        let step = (start + t * steps / i32::from(WHEEL_TICKS)).rem_euclid(round.len() as i32);
        let (x, y) = round[step as usize];
        Some(middle + Point::new(x * half.x, y * half.y) / 64)
    }

    /// Party member `who`'s technique done `reach`'s way at monster
    /// `target`, `power` in a hundred of a strike; `with` an element
    /// someone gives it first, for a double.
    fn sweep(
        &self,
        who: usize,
        reach: Reach,
        target: usize,
        power: u16,
        with: Option<(Spell, usize)>,
    ) -> Act {
        let hit = self.reached(who, reach, target);
        let course = self.course(who, reach, target, hit);
        let lead = with.map_or(0, |(element, _)| lead(element));
        let mut hits = course.hits(&self.middles(hit));
        for when in hits.iter_mut().filter(|when| **when > 0) {
            *when += lead;
        }
        let end = lead + course.end();
        Act::Sweep {
            who,
            reach,
            target,
            power,
            hits,
            end,
            with,
        }
    }

    /// Living enemies' indices: weak points only through Scan★.
    fn targets(&self) -> impl Iterator<Item = usize> + '_ {
        (0..self.enemies.len())
            .filter(|&i| self.enemies[i].hp > 0 && (!self.enemies[i].weak || self.focus.is_some()))
    }

    /// What numbers in monster `e`'s script come to: its turn, the
    /// damage of the blow that hit it; battles see no money or items.
    fn leaf(&self, e: usize) -> impl Fn(Num) -> u32 + use<> {
        let (turns, hit) = (self.enemies[e].turns, self.enemies[e].hit);
        move |n: Num| match n {
            Num::Int(n) => n,
            Num::Turn => u32::from(turns),
            Num::Damage => u32::from(hit),
            _ => 0,
        }
    }

    /// Scan★ from party member `member`'s skills: held, its look and the
    /// weak points it shows, for its MP now and one each of their turns;
    /// chosen again, let go for nothing.
    fn scan_star(
        &mut self,
        party: &mut Party,
        member: usize,
        (skill, progress): (usize, Option<Progress>),
    ) {
        // No words: its look coming in, or going, says it.
        if self.focus == Some(member) {
            self.focus = None;
        } else {
            let price = party[member].price(skill, progress);
            self.pay(party, member, price);
            self.focus = Some(member);
            if self.hint.is_none() {
                self.hint = self.pick_hint();
            }
        }
        self.message.clear();
        self.phase = Phase::Show(SHOW_TICKS);
    }

    /// A monster that would take something, at random, and one of the
    /// items it would.
    fn pick_hint(&mut self) -> Option<(usize, u16)> {
        let takers = (0..self.enemies.len())
            .filter(|&e| self.enemies[e].hp > 0 && !self.enemies[e].def.items.is_empty());
        let takers: heapless::Vec<usize, MAX_ENEMIES> = takers.collect();
        if takers.is_empty() {
            return None;
        }
        let e = takers[self.roll() as usize % takers.len()];
        let items = self.enemies[e].def.items;
        let (item, _) = items[self.roll() as usize % items.len()];
        Some((e, item))
    }

    /// The NPC that Scan★ shows would take an item, and the item, while
    /// it's still in the fight.
    pub fn hint(&self) -> Option<(usize, usize)> {
        let (e, item) = self.hint?;
        let enemy = &self.enemies[e];
        (enemy.hp > 0).then_some((enemy.npc, usize::from(item)))
    }

    /// Monster `e`'s weak points, which go when it does.
    fn gone_with(&self, e: usize) -> impl Iterator<Item = usize> + '_ {
        let kind = self.enemies[e]
            .def
            .weak_point
            .map(|k| &MONSTERS[usize::from(k)]);
        (0..self.enemies.len()).filter(move |&w| {
            let enemy = &self.enemies[w];
            enemy.weak && kind.is_some_and(|k| core::ptr::eq(k, enemy.def))
        })
    }

    /// Whether `who` is a weak point, see [`Enemy::weak`].
    fn weak(&self, who: Fighter) -> bool {
        matches!(who, Fighter::Enemy(e) if self.enemies.get(e).is_some_and(|e| e.weak))
    }

    /// Whether NPC `npc` is a weak point in this battle: in colour under
    /// Scan★.
    pub fn weak_npc(&self, npc: usize) -> bool {
        self.enemies.iter().any(|e| e.weak && e.npc == npc)
    }

    /// Where Scan★'s look is centred while someone holds it: halfway from
    /// the party to the weak point, or to the monsters if there's none.
    pub fn scan_at(&self, party: &Party) -> Option<Point> {
        self.focus?;
        let middle = |points: &mut dyn Iterator<Item = Point>| {
            let (sum, n) = points.fold((Point::zero(), 0), |(sum, n), p| (sum + p, n + 1));
            (n > 0).then(|| sum / n)
        };
        let party_at = middle(&mut (0..party.len()).map(|m| self.spots[m]))?;
        let alive = |e: &&Enemy| e.hp > 0;
        let weak = middle(
            &mut (self.enemies.iter())
                .filter(alive)
                .filter(|e| e.weak)
                .map(|e| e.at),
        );
        let foes = middle(&mut (self.enemies.iter()).filter(alive).map(|e| e.at));
        let foes = weak.or(foes)?;
        Some((party_at + foes) / 2 + Point::new(8, 8))
    }

    /// Party member `m`'s technique's damage to monster `e`: `power` in a
    /// hundred of a plain strike's.
    fn tech_damage(&mut self, m: usize, e: usize, power: u16, party: &Party) -> u16 {
        let attack = self.attack(m, party);
        let damage = u32::from(self.damage(attack, self.defense(e))) * u32::from(power) / 100;
        (damage as u16).max(1)
    }

    /// The middle of a fighter's sprite.
    fn middle(&self, who: Fighter) -> Point {
        self.body(who).center()
    }

    /// The monsters in the bit mask `hit`, and their middles.
    fn middles(&self, hit: u8) -> heapless::Vec<(usize, Point), MAX_ENEMIES> {
        (0..self.enemies.len())
            .filter(|&e| hit & 1 << e != 0)
            .map(|e| (e, self.middle(Fighter::Enemy(e))))
            .collect()
    }

    /// The living monsters (a bit mask) party member `m`'s technique done
    /// `reach`'s way at monster `target` reaches.
    fn reached(&self, m: usize, reach: Reach, target: usize) -> u8 {
        let (from, to) = (
            self.middle(Fighter::Party(m)),
            self.middle(Fighter::Enemy(target)),
        );
        self.targets()
            .filter(|&e| {
                e == target || sweep::reaches(reach, from, to, self.middle(Fighter::Enemy(e)))
            })
            .fold(0, |mask, e| mask | 1 << e)
    }

    /// How such a technique reaching the monsters in `hit` plays out.
    fn course(&self, m: usize, reach: Reach, target: usize, hit: u8) -> Course {
        let (from, to) = (
            self.middle(Fighter::Party(m)),
            self.middle(Fighter::Enemy(target)),
        );
        Course::new(reach, from, to, &self.middles(hit))
    }

    /// The monsters (a bit mask) the party member choosing whom to strike
    /// is aiming at, see [`Aim`].
    fn aimed(&self, party: &Party) -> u8 {
        let Phase::Target { enemy, .. } = self.phase else {
            return 0;
        };
        match self.aim(party) {
            Aim::One => 1 << enemy,
            Aim::All => self.targets().fold(0, |mask, e| mask | 1 << e),
            Aim::Reach(doer, reach) => self.reached(doer, reach, enemy),
        }
    }

    /// What the party member choosing whom to strike is aiming: a
    /// technique, a double (whoever does its technique), or a spell
    /// mastered to a zone or a line, as far as it reaches; a blast or a
    /// spell mastered to all, every monster.
    fn aim(&self, party: &Party) -> Aim {
        let (Phase::Target { item, skill, .. }, Fighter::Party(m)) = (self.phase, self.turn) else {
            return Aim::One;
        };
        if blasts(item) {
            return Aim::All;
        }
        let Some(s) = skill else {
            return Aim::One;
        };
        match SKILLS[s].kind {
            Kind::Tech(_, reach) => Aim::Reach(m, reach),
            Kind::Double { tech, .. } => {
                match (SKILLS[tech].kind, skills::pair(party, m, s, self.with)) {
                    (Kind::Tech(_, reach), Some((doer, _))) => Aim::Reach(doer, reach),
                    _ => Aim::One,
                }
            }
            Kind::Star { spread, .. } => match spread {
                Spread::Zone => Aim::Reach(m, Reach::Spin),
                Spread::Line => Aim::Reach(m, Reach::Dash),
                Spread::All => Aim::All,
            },
            _ => Aim::One,
        }
    }

    /// Who `item` can go to: the party, then any monster that does
    /// something with it.
    fn takers(
        &self,
        item: usize,
        party: &Party,
    ) -> heapless::Vec<Fighter, { MAX_PARTY + MAX_ENEMIES }> {
        let takers = self.targets().filter(|&e| self.handler(e, item).is_some());
        (0..party.len())
            .map(Fighter::Party)
            .chain(takers.map(Fighter::Enemy))
            .collect()
    }

    /// Where monster `e`'s `(on item …)` for `item` starts, if it has one.
    fn handler(&self, e: usize, item: usize) -> Option<u16> {
        let items = self.enemies[e].def.items;
        let found = items.iter().find(|&&(i, _)| usize::from(i) == item);
        found.map(|&(_, start)| start)
    }

    /// The party gives monster `e` `item`: it takes it and does what its
    /// `(on item …)` says, answering like when it's attacked, maybe ending
    /// the battle.
    fn give(
        &mut self,
        e: usize,
        item: usize,
        member: usize,
        (party, inventory, npcs): (&Party, &mut [u8], &mut [Npc]),
    ) -> (Phase, Option<Sfx>) {
        self.items = None;
        inventory[item] -= 1;
        self.message.clear();
        self.enemies[e].giver = Some(member as u8);
        let deed = self.decide(e, self.handler(e, item));
        if self.message.is_empty() {
            let name = self.enemies[e].def.name;
            self.say(format_args!("The {name} takes the {}!", ITEMS[item].name));
        }
        match deed {
            Some(deed) => {
                let (phase, sound) = self.deed(e, deed, Some(member), party, npcs);
                (phase, sound.or(Some(Sfx::Item)))
            }
            None => (Phase::Show(SHOW_TICKS), Some(Sfx::Item)),
        }
    }

    /// Events monsters' scripts triggered, for the NPCs once the battle's
    /// over, see [`Npc::trigger`].
    pub fn events(&self) -> &[&'static str] {
        &self.events
    }

    /// A tick with buttons newly `pressed`. Defeated monsters are hidden
    /// from the map right away; gold is the party's purse.
    pub fn update(
        &mut self,
        pressed: Buttons,
        party: &mut Party,
        inventory: &mut [u8],
        cards: &mut cards::Collection,
        gold: &mut u32,
        npcs: &mut [Npc],
    ) -> (Outcome, Option<Sfx>) {
        for popup in &mut self.popups {
            popup.ticks = popup.ticks.saturating_sub(1);
        }
        for enemy in &mut self.enemies {
            enemy.bubble = enemy.bubble.saturating_sub(1);
        }
        for heart in &mut self.hearts {
            *heart = heart.saturating_sub(1);
        }
        self.popups.retain(|p| p.ticks > 0);
        self.flash = self.flash.saturating_sub(1);
        self.tick = self.tick.wrapping_add(1);
        // Caught by an Empty Scroll: the scroll of it in the bag, noted
        // after the battle; the slot empty.
        for (m, scroll) in core::mem::take(&mut self.caught) {
            party[m].charm = None;
            self.dropped[scroll] = self.dropped[scroll].saturating_add(1);
            self.collect(inventory, cards);
        }
        // Y moves the menu and messages between the top and the bottom.
        if pressed.y {
            self.panel_top = !self.panel_top;
            return (Outcome::Fighting, Some(Sfx::Cursor));
        }

        let member = match self.turn {
            Fighter::Party(i) => i,
            Fighter::Enemy(_) => 0,
        };
        let (turn, rank) = (self.turn, self.pending_rank(party));
        let result = self.play_phase(pressed, member, party, inventory, cards, gold, npcs);
        // Chosen: their next turn comes after what it was, by its rank.
        if let Some(rank) = rank
            && self.turn == turn
            && self.pending_rank(party).is_none()
            && !matches!(
                self.phase,
                Phase::Won(_) | Phase::Fled(_) | Phase::Ending(_)
            )
        {
            self.wait[Self::slot(turn)] = self.delay(turn, party) * rank / NORMAL_RANK;
        }
        result
    }

    /// The rank of what the party member whose turn it is would do, while
    /// they choose it, see [`NORMAL_RANK`]: the command under the cursor, the
    /// skill, or what they aim.
    fn pending_rank(&self, party: &Party) -> Option<u32> {
        let Fighter::Party(m) = self.turn else {
            return None;
        };
        let skill = |s: usize| u32::from(party[m].rank(s));
        match self.phase {
            Phase::Command(cursor) => Some(match commands(party, m).get(cursor)? {
                Command::Attack | Command::Skill => NORMAL_RANK,
                Command::Defend | Command::Use => QUICK_RANK,
            }),
            Phase::Skill(cursor) => skill_list(party, m).get(cursor).map(|&(s, ..)| skill(s)),
            Phase::SkillTarget { skill: s, .. } | Phase::Target { skill: Some(s), .. } => {
                Some(skill(s))
            }
            Phase::Item
            | Phase::ItemTarget { .. }
            | Phase::Target { item: Some(_), .. }
            | Phase::Redeem(_)
            | Phase::Defend => Some(QUICK_RANK),
            Phase::Target { .. } => Some(NORMAL_RANK),
            _ => None,
        }
    }

    /// Who'd do the double technique a party member is choosing with them.
    fn pending_partner(&self, party: &Party) -> Option<usize> {
        let Fighter::Party(m) = self.turn else {
            return None;
        };
        let (skill, with) = match self.phase {
            Phase::Skill(cursor) => {
                let &(s, _, with) = skill_list(party, m).get(cursor)?;
                (s, with)
            }
            Phase::Target { skill: Some(s), .. } => (s, self.with),
            _ => return None,
        };
        skills::shares(party, m, skill, with).map(|(_, p, _)| p)
    }

    /// The phase's part of [`Battle::update`].
    #[allow(clippy::too_many_arguments)]
    fn play_phase(
        &mut self,
        pressed: Buttons,
        member: usize,
        party: &mut Party,
        inventory: &mut [u8],
        cards: &mut cards::Collection,
        gold: &mut u32,
        npcs: &mut [Npc],
    ) -> (Outcome, Option<Sfx>) {
        let mut sound = None;
        match self.phase {
            Phase::Command(before) => {
                let commands = commands(party, member);
                let cursor = ui::step(before, pressed, commands.len());
                self.phase = Phase::Command(cursor);
                if cursor != before {
                    sound = Some(Sfx::Cursor);
                }
                if pressed.a {
                    sound = Some(Sfx::Cursor);
                    self.phase = match commands[cursor] {
                        Command::Attack => Phase::Target {
                            enemy: self.targets().next().unwrap_or(0),
                            item: None,
                            skill: None,
                        },
                        Command::Skill => Phase::Skill(0),
                        Command::Defend => Phase::Defend,
                        Command::Use => {
                            self.items = Some(self.item_menu());
                            Phase::Item
                        }
                    };
                }
            }
            Phase::Skill(before) => {
                let spells = skill_list(party, member);
                let cursor = ui::step(before, pressed, spells.len());
                self.phase = Phase::Skill(cursor);
                if cursor != before {
                    sound = Some(Sfx::Cursor);
                }
                if pressed.b {
                    self.phase = Phase::Command(1);
                } else if pressed.a
                    && let Some(&(skill, progress, with)) = spells.get(cursor)
                {
                    sound = Some(Sfx::Cursor);
                    self.with = with;
                    if !affordable(party, member, (skill, progress, with)) || !self.allows(skill) {
                        sound = Some(Sfx::Denied);
                    } else if let Kind::Redeem { .. } = SKILLS[skill].kind {
                        self.redeeming = Some(case::Redeeming::default());
                        self.phase = Phase::Redeem(skill);
                    } else if let Kind::Reveal { .. } = SKILLS[skill].kind {
                        self.scan_star(party, member, (skill, progress));
                    } else if skills::on_party(skill) {
                        self.phase = Phase::SkillTarget { skill, member };
                    } else {
                        let enemy = self.targets().next().unwrap_or(0);
                        self.phase = Phase::Target {
                            enemy,
                            item: None,
                            skill: Some(skill),
                        };
                    }
                }
            }
            Phase::Defend if pressed.b => {
                let at = commands(party, member)
                    .iter()
                    .position(|&c| c == Command::Defend);
                self.phase = Phase::Command(at.unwrap_or(0));
            }
            Phase::Defend if pressed.a => {
                sound = Some(Sfx::Cursor);
                // Guarding needs no words, just a beat before the next turn.
                self.guarding |= 1 << member;
                self.phase = Phase::Show(SHOW_TICKS / 4);
            }
            Phase::Defend => {}
            Phase::SkillTarget {
                skill,
                member: before,
            } => {
                let who = ui::step(before, pressed, party.len());
                if who != before {
                    sound = Some(Sfx::Cursor);
                }
                self.phase = Phase::SkillTarget { skill, member: who };
                if pressed.b {
                    self.phase = Phase::Skill(self.skill_cursor(party, member, skill));
                } else if pressed.a && party[who].hp == 0 && !heals_all(skill) {
                    // Healing doesn't reach the fallen.
                    sound = Some(Sfx::Denied);
                } else if pressed.a {
                    sound = self.cast(party, member, skill, Fighter::Party(who));
                }
            }
            Phase::Target {
                enemy: target,
                item,
                skill,
            } => {
                let targets: heapless::Vec<usize, MAX_ENEMIES> = self.targets().collect();
                let at = targets.iter().position(|&t| t == target).unwrap_or(0);
                let moved = pressed.up || pressed.down || pressed.left || pressed.right;
                let forward = pressed.down || pressed.right;
                let at = if moved && !targets.is_empty() {
                    (at + if forward { 1 } else { targets.len() - 1 }) % targets.len()
                } else {
                    at
                };
                let target = targets.get(at).copied().unwrap_or(0);
                self.phase = Phase::Target {
                    enemy: target,
                    item,
                    skill,
                };
                if moved {
                    sound = Some(Sfx::Cursor);
                }
                if pressed.b {
                    self.phase = match (item, skill) {
                        (Some(_), _) => Phase::Item,
                        (_, Some(skill)) => Phase::Skill(self.skill_cursor(party, member, skill)),
                        _ => Phase::Command(0),
                    };
                } else if let (true, Some(skill)) = (pressed.a, skill)
                    && SKILLS[skill].kind == Kind::Card
                    && self.card_of(target).is_none()
                {
                    // Card at a boss, or one without a card: no.
                    self.say(format_args!("No card for it."));
                    sound = Some(Sfx::Denied);
                } else if let (true, Some(skill)) = (pressed.a, skill) {
                    sound = self.cast(party, member, skill, Fighter::Enemy(target));
                } else if let (true, Some(item)) = (pressed.a, item)
                    && self.handler(target, item).is_some()
                {
                    // A scroll it does something with: that, not the spell.
                    let (phase, sfx) = self.give(target, item, member, (party, inventory, npcs));
                    (self.phase, sound) = (phase, sfx);
                } else if let (true, Some(item)) = (pressed.a, item)
                    && let Effect::Blast(damage) = ITEMS[item].effect
                {
                    self.items = None;
                    inventory[item] -= 1;
                    let hit = self.targets().fold(0, |mask, e| mask | 1 << e);
                    let who = Fighter::Party(member);
                    let blast = Act::Blast {
                        who,
                        damage,
                        hit,
                        spell: None,
                    };
                    self.phase = Phase::Act(blast, 0);
                    sound = Some(Sfx::Thunder);
                } else if let (true, Some(item)) = (pressed.a, item)
                    && let Effect::Spell(spell, damage) = ITEMS[item].effect
                {
                    self.items = None;
                    inventory[item] -= 1;
                    let cast = Act::Spell {
                        spell,
                        who: Fighter::Party(member),
                        target: Fighter::Enemy(target),
                        damage,
                        scroll: None,
                        sap: false,
                    };
                    self.phase = Phase::Act(cast, 0);
                    sound = Some(spell_look(spell).sound);
                } else if pressed.a {
                    let strike = self.plain_attack(member, target, party);
                    self.phase = Phase::Act(strike, 0);
                }
            }
            // A card for its two items, in the bag at once; the turn's
            // used. B goes back to the skills.
            Phase::Redeem(skill) => {
                let caster = &mut party[member];
                let price = caster.price(skill, None);
                let redeeming = self.redeeming.get_or_insert_with(Default::default);
                let affords = caster.affords(price);
                let (step, sfx) = redeeming.update(pressed, cards, inventory, affords);
                sound = sfx;
                match step {
                    case::Step::Open => {}
                    case::Step::Closed => {
                        self.redeeming = None;
                        self.phase = Phase::Skill(self.skill_cursor(party, member, skill));
                    }
                    case::Step::Redeemed(card) => {
                        self.redeeming = None;
                        caster.pay(price);
                        self.say(format_args!("Got {}.", case::yields(card)));
                        self.phase = Phase::Show(SHOW_TICKS);
                    }
                }
            }
            Phase::Item => {
                if self.items.is_none() {
                    self.items = Some(self.item_menu());
                }
                let menu = self.items.as_mut().unwrap();
                let no_saves = core::array::from_fn(|_| None);
                match menu.update(pressed, inventory, party, gold, &no_saves) {
                    Action::Picked(Some(PAN_FLUTE)) => self.phase = Phase::Flute,
                    Action::Picked(Some(item)) => {
                        sound = Some(Sfx::Cursor);
                        self.phase = if let Effect::Spell(..) = ITEMS[item].effect {
                            Phase::Target {
                                enemy: self.targets().next().unwrap_or(0),
                                item: Some(item),
                                skill: None,
                            }
                        } else if let Effect::Blast(_) = ITEMS[item].effect {
                            // Every monster at once: pointed at, to confirm.
                            Phase::Target {
                                enemy: self.targets().next().unwrap_or(0),
                                item: Some(item),
                                skill: None,
                            }
                        } else {
                            Phase::ItemTarget {
                                item,
                                who: Fighter::Party(member),
                            }
                        };
                    }
                    Action::Picked(None) => {
                        self.items = None;
                        let commands = commands(party, member);
                        let used = commands.iter().position(|&c| c == Command::Use);
                        self.phase = Phase::Command(used.unwrap_or(0));
                    }
                    Action::Play(sfx) => sound = Some(sfx),
                    _ => {}
                }
            }
            // The game plays the flute meanwhile.
            Phase::Flute => {}
            // Who gets it, or everyone, to confirm. The party first, then
            // any monster that likes it, left and right too: they're over
            // there.
            Phase::ItemTarget { item, who: before } => {
                let all = ITEMS[item].for_all();
                let who = if all {
                    before
                } else {
                    let takers = self.takers(item, party);
                    let at = takers.iter().position(|&t| t == before).unwrap_or(0);
                    let arrows = Buttons {
                        up: pressed.up || pressed.left,
                        down: pressed.down || pressed.right,
                        ..Buttons::default()
                    };
                    let at = ui::step(at, arrows, takers.len());
                    takers.get(at).copied().unwrap_or(before)
                };
                if who != before {
                    sound = Some(Sfx::Cursor);
                }
                self.phase = Phase::ItemTarget { item, who };
                if pressed.b {
                    self.phase = Phase::Item;
                } else if pressed.a && all {
                    self.items = None;
                    sound = Some(self.use_on_all(item, party, inventory));
                } else if let (true, Fighter::Enemy(e)) = (pressed.a, who) {
                    let (phase, sfx) = self.give(e, item, member, (party, inventory, npcs));
                    (self.phase, sound) = (phase, sfx);
                } else if let (true, Fighter::Party(who)) = (pressed.a, who) {
                    self.items = None;
                    let (before, had, mp) = (party[who].hp, inventory[item], party[who].mp);
                    let message = party[who].use_item(inventory, item);
                    let healed = party[who].hp - before;
                    let restored = party[who].mp - mp;
                    if restored > 0 {
                        self.popup(self.spots[who], restored, Number::Mp);
                    }
                    // A golden dish: what it raised, for good.
                    let grown = match ITEMS[item].effect {
                        Effect::Grow(growth, n) if inventory[item] < had => Some((growth, n)),
                        _ => None,
                    };
                    if let Some((growth, n)) = grown {
                        let name = party[who].name;
                        self.say(format_args!("{name}: {} +{n}!", growth.label()));
                    }
                    // Back on their feet: their turns come again.
                    if before == 0 && healed > 0 {
                        let fighter = Fighter::Party(who);
                        self.wait[Self::slot(fighter)] = self.delay(fighter, party);
                    }
                    // A dish boosts even at full HP, then eaten all the same.
                    let boost = ITEMS[item].boost.filter(|_| party[who].hp > 0);
                    if let Some(boost) = boost {
                        if healed == 0 {
                            inventory[item] -= 1;
                        }
                        self.give_boost(who, boost, false);
                        self.say(format_args!("{}: {}!", party[who].name, boost.name()));
                    }
                    if party[who].loves(item) && (healed > 0 || boost.is_some()) {
                        self.hearts[who] = BUBBLE_TICKS;
                    }
                    if healed > 0 || restored > 0 || boost.is_some() || grown.is_some() {
                        // What it gives, even past their max.
                        if let Some(heal) = party[who].heal_of(item) {
                            self.popup(self.spots[who], heal, Number::Hp);
                        }
                        sound = Some(Sfx::Heal);
                        let heal = Act::Heal {
                            party: 1 << who,
                            enemies: 0,
                        };
                        self.phase = Phase::Act(heal, 0);
                    } else {
                        self.message = message;
                        sound = Some(Sfx::Denied);
                    }
                }
            }
            Phase::Gather(ticks) if ticks < GATHER_TICKS => self.phase = Phase::Gather(ticks + 1),
            // Struck first: then the turns as they'd have been.
            Phase::Gather(_) if let Some(strike) = self.first_strike => match strike {
                Strike::Attack if party[0].hp > 0 => {
                    let attack = self.plain_attack(0, 0, party);
                    self.phase = Phase::Act(attack, 0);
                }
                Strike::Skill { member, skill } if party[member].hp > 0 => {
                    sound = self.cast(party, member, skill, Fighter::Enemy(0));
                }
                _ => self.next_turn(party),
            },
            Phase::Gather(_) => self.next_turn(party),
            Phase::Scan(_) if pressed.a || pressed.b => {
                self.phase = self.after_act();
                sound = Some(Sfx::Cursor);
            }
            Phase::Scan(_) => {}
            Phase::Show(ticks) if ticks > 0 => self.phase = Phase::Show(ticks - 1),
            Phase::Show(_) => {
                // Weak points needn't be beaten.
                if !self.enemies.iter().any(|e| e.hp > 0 && !e.weak) {
                    sound = Some(self.win(party, gold, inventory));
                } else if party.iter().all(|s| s.hp == 0) {
                    self.say(format_args!("The party has fallen..."));
                    self.phase = Phase::Lost;
                    sound = (!self.sparring).then_some(Sfx::GameOver);
                } else {
                    self.next_turn(party);
                }
            }
            Phase::Windup(ticks) if ticks > 0 => self.phase = Phase::Windup(ticks - 1),
            Phase::Windup(_) => {
                if let Fighter::Enemy(i) = self.turn {
                    sound = self.enemy_turn(i, party, npcs);
                }
            }
            Phase::Act(act, ticks) => {
                let ticks = ticks + 1;
                self.phase = Phase::Act(act, ticks);
                match act {
                    Act::Strike {
                        who,
                        target,
                        damage,
                        critical,
                        kill,
                        drain,
                    } => {
                        if ticks == STEP_IN {
                            self.missed = !self.lands(who, target, party);
                            if self.missed {
                                self.splash.clear();
                            }
                        }
                        if ticks == STEP_IN && self.missed {
                            self.popup(self.over(target), 0, Number::Miss);
                        } else if let (STEP_IN, true, Fighter::Enemy(e)) = (ticks, kill, target) {
                            self.enemies[e].hp = 0;
                            self.popup(self.over(target), 0, Number::Death);
                            sound = Some(Sfx::Slash);
                        } else if ticks == STEP_IN {
                            sound = Some(self.land(who, target, damage, party));
                            if critical {
                                self.flash = FLASH_TICKS;
                            }
                            // A zone technique's: those beside, too.
                            for (m, hurt) in core::mem::take(&mut self.splash) {
                                self.land(who, Fighter::Party(m), hurt, party);
                            }
                            if let (true, Fighter::Enemy(e)) = (drain, who) {
                                let enemy = &mut self.enemies[e];
                                enemy.hp = (enemy.hp + damage).min(enemy.max_hp);
                                self.popup(self.over(who), damage, Number::Hp);
                            }
                        }
                        if ticks >= STRIKE_TICKS {
                            let blow = if self.missed {
                                Blow::Other
                            } else {
                                Blow::Landed
                            };
                            let (phase, after) = self.after_hit(who, target, blow, party, npcs);
                            self.phase = phase;
                            sound = after;
                        }
                    }
                    Act::Steal {
                        who: Fighter::Party(m),
                        target: Fighter::Enemy(e),
                        card: true,
                        ..
                    } => {
                        if ticks == STEP_IN {
                            sound = Some(self.capture(e, party));
                        }
                        // Taken, it's gone as if beaten: nothing else.
                        if ticks >= STRIKE_TICKS && self.enemies[e].captured {
                            self.phase = self.fell(e);
                        } else if ticks >= STRIKE_TICKS {
                            let who = Fighter::Party(m);
                            let target = Fighter::Enemy(e);
                            let (phase, after) =
                                self.after_hit(who, target, Blow::Other, party, npcs);
                            self.phase = phase;
                            sound = after;
                        }
                    }
                    Act::Steal {
                        who,
                        target,
                        snatch: Some(item),
                        ..
                    } => {
                        if ticks == STEP_IN {
                            sound = Some(self.snatch(who, usize::from(item), party, inventory));
                        }
                        if ticks >= STRIKE_TICKS {
                            let (phase, after) =
                                self.after_hit(who, target, Blow::Other, party, npcs);
                            self.phase = phase;
                            sound = after;
                        }
                    }
                    Act::Steal { who, target, .. } => {
                        if ticks == STEP_IN {
                            sound = Some(self.steal(who, target, party, inventory));
                        }
                        if ticks >= STRIKE_TICKS {
                            let (phase, after) =
                                self.after_hit(who, target, Blow::Other, party, npcs);
                            self.phase = phase;
                            sound = after;
                        }
                    }
                    Act::Spell {
                        spell,
                        who,
                        target,
                        damage,
                        scroll,
                        sap,
                    } => {
                        let (lead, frame) = spell_pace(scroll);
                        if scroll.is_some() && ticks == lead {
                            sound = Some(spell_look(spell).sound);
                        }
                        if ticks == spell_land(scroll) {
                            match (sap, who, target) {
                                (true, _, Fighter::Party(m)) => {
                                    let taken = damage.min(party[m].mp);
                                    party[m].mp -= taken;
                                    self.popup(self.spots[m], taken, Number::MpLost);
                                }
                                // A Mirror on it: nothing.
                                (true, Fighter::Party(_), Fighter::Enemy(e))
                                    if self.enemies[e].mirror > 0 => {}
                                // The party's Sap: the caster gets it.
                                (true, Fighter::Party(m), Fighter::Enemy(_)) => {
                                    let had = party[m].mp;
                                    party[m].mp = had.saturating_add(damage).min(party[m].max_mp);
                                    let drawn = party[m].mp - had;
                                    self.practise(party, drawn);
                                    self.popup(self.spots[m], damage, Number::Mp);
                                }
                                // Bounced back to a monster, it has none.
                                (true, _, Fighter::Enemy(_)) => {}
                                // A Mirror on it: back at the caster.
                                (false, Fighter::Party(_), Fighter::Enemy(e))
                                    if self.enemies[e].mirror > 0 =>
                                {
                                    let reflect = Act::Reflect {
                                        spell,
                                        caster: who,
                                        mirror: target,
                                        damage: self.spread(damage),
                                    };
                                    self.phase = Phase::Act(reflect, 0);
                                    return (Outcome::Fighting, Some(Sfx::Ice));
                                }
                                _ => self.spell_lands(spell, who, target, damage, party),
                            }
                            sound = Some(Sfx::Hit);
                        }
                        if ticks >= lead + spell_look(spell).frames * frame {
                            let (phase, after) =
                                self.after_hit(who, target, Blow::Spell(spell), party, npcs);
                            self.phase = phase;
                            sound = after;
                        }
                    }
                    Act::Reflect {
                        spell,
                        caster,
                        mirror,
                        damage,
                    } => {
                        if ticks == SHIELD_TICKS {
                            sound = Some(spell_look(spell).sound);
                        }
                        if ticks == SHIELD_TICKS + SPELL_LAND {
                            self.land(mirror, caster, damage, party);
                            sound = Some(Sfx::Hit);
                        }
                        if ticks >= SHIELD_TICKS + spell_look(spell).frames * FX_FRAME {
                            let (phase, after) =
                                self.after_hit(caster, mirror, Blow::Spell(spell), party, npcs);
                            self.phase = phase;
                            sound = after;
                        }
                    }
                    Act::Blast {
                        who,
                        damage,
                        hit,
                        spell,
                    } => {
                        let (land, end) = match spell {
                            Some(spell) => (SPELL_LAND, spell_look(spell).frames * FX_FRAME),
                            None => (BLAST_LAND, BLAST_TICKS),
                        };
                        if ticks == land {
                            for e in (0..self.enemies.len()).filter(|&e| hit & 1 << e != 0) {
                                let foe = Fighter::Enemy(e);
                                match spell {
                                    Some(spell) => self.spell_lands(spell, who, foe, damage, party),
                                    None => _ = self.land(who, foe, damage, party),
                                }
                            }
                            sound = Some(Sfx::Hit);
                        }
                        if ticks >= end {
                            (self.phase, sound) = self.next_fall(who, party, npcs);
                        }
                    }
                    Act::Sweep {
                        who,
                        power,
                        hits,
                        end,
                        with,
                        ..
                    } => {
                        for e in (0..self.enemies.len()).filter(|&e| hits[e] == ticks) {
                            let (damage, foe) =
                                (self.tech_damage(who, e, power, party), Fighter::Enemy(e));
                            // A double's element counts, as a spell's.
                            match with {
                                Some((element, _)) => self.spell_lands(
                                    element,
                                    Fighter::Party(who),
                                    foe,
                                    damage,
                                    party,
                                ),
                                None => _ = self.land(Fighter::Party(who), foe, damage, party),
                            }
                            sound = Some(Sfx::Slash);
                        }
                        if ticks >= end {
                            (self.phase, sound) = self.next_fall(Fighter::Party(who), party, npcs);
                        }
                    }
                    Act::Revive { .. } if ticks >= REVIVE_TICKS => self.phase = self.after_act(),
                    Act::Revive { .. } => {}
                    Act::Mend { member, hp } => {
                        let stats = &mut party[member];
                        stats.hp = stats.hp.saturating_add(hp).min(stats.max_hp);
                        self.popup(self.spots[member], hp, Number::Hp);
                        let heal = Act::Heal {
                            party: 1 << member,
                            enemies: 0,
                        };
                        self.phase = Phase::Act(heal, ticks);
                    }
                    Act::Puff(_) if ticks >= PUFF_TICKS => self.phase = self.after_act(),
                    Act::Puff(_) => {}
                    // Round the party, then everyone standing healed.
                    Act::Wheel { hp, .. } if ticks >= WHEEL_TICKS => {
                        let mut healed = 0;
                        for (m, stats) in party.iter_mut().enumerate().filter(|(_, s)| s.hp > 0) {
                            stats.hp = stats.hp.saturating_add(hp).min(stats.max_hp);
                            self.popup(self.spots[m], hp, Number::Hp);
                            healed |= 1 << m;
                        }
                        let heal = Act::Heal {
                            party: healed,
                            enemies: 0,
                        };
                        self.phase = Phase::Act(heal, 0);
                        sound = Some(Sfx::Heal);
                    }
                    Act::Wheel { .. } => {}
                    Act::Heal { .. } if ticks >= HEAL_TICKS => self.phase = self.after_act(),
                    Act::Heal { .. } => {}
                    Act::Vanish(e) => {
                        // Its weak points go with it.
                        if ticks == BLINK {
                            let gone: heapless::Vec<usize, MAX_ENEMIES> =
                                self.gone_with(e).chain([e]).collect();
                            for w in gone {
                                self.enemies[w].hp = 0;
                                let npc = &mut npcs[self.enemies[w].npc];
                                (npc.hidden, npc.beaten) = (true, true);
                            }
                        }
                        // What it left behind, in the bag right away.
                        if ticks >= VANISH_TICKS {
                            if self.collect(inventory, cards) {
                                sound = Some(Sfx::Item);
                            }
                            self.phase = Phase::Show(AFTER);
                        }
                    }
                }
            }
            // A moment's cheer, then off they go: what it brought comes in
            // notes.
            Phase::Won(ticks) if ticks < WIN_POSE => self.phase = Phase::Won(ticks + 1),
            Phase::Won(_) => return (Outcome::Won, None),
            Phase::Fled(ticks) if ticks > 0 => self.phase = Phase::Fled(ticks - 1),
            Phase::Fled(_) => return (Outcome::Fled, None),
            Phase::Ending(ticks) if ticks > 0 => self.phase = Phase::Ending(ticks - 1),
            Phase::Ending(_) => return (Outcome::Ended, None),
            Phase::Lost => {
                if pressed.a {
                    return (Outcome::Lost, None);
                }
            }
        }
        (Outcome::Fighting, sound)
    }

    /// Whether monster `e` is alone: there were others, and they've all
    /// fallen.
    fn alone(&self, e: usize) -> bool {
        let count = self.enemies.len();
        count > 1 && (0..count).all(|o| o == e || self.enemies[o].hp == 0)
    }

    /// The others that have fallen beside monster `e`, a bit each.
    fn fallen_others(&self, e: usize) -> u8 {
        (0..self.enemies.len())
            .filter(|&o| o != e && self.enemies[o].hp == 0 && !self.enemies[o].fled)
            .fold(0, |mask, o| mask | 1 << o)
    }

    /// Monster `i`'s turn, as its script decides; it attacks if there's no
    /// script. Stunned, it loses the turn; burning, it loses HP first.
    fn enemy_turn(&mut self, i: usize, party: &Party, npcs: &mut [Npc]) -> Option<Sfx> {
        let alone = self.alone(i);
        let enemy = &mut self.enemies[i];
        enemy.turns = enemy.turns.saturating_add(1);
        enemy.alone = if alone {
            enemy.alone.saturating_add(1)
        } else {
            0
        };
        // A status counts down with its turns.
        let status = enemy.status;
        if let Some((what, turns)) = status {
            enemy.status = (turns > 1).then_some((what, turns - 1));
        }
        match status.map(|(what, _)| what) {
            Some(Status::Stun | Status::Sleep) => {
                self.phase = self.after_act();
                return None;
            }
            Some(Status::Burn) => {
                let burn = (enemy.max_hp / 10).max(1);
                enemy.hp = enemy.hp.saturating_sub(burn);
                let (who, gone) = (Fighter::Enemy(i), enemy.hp == 0);
                self.popup(self.over(who), burn, Number::Damage);
                if gone {
                    let (phase, sound) = self.after_hit(who, who, Blow::Other, party, npcs);
                    self.phase = phase;
                    return sound.or(Some(Sfx::Fire));
                }
            }
            _ => {}
        }
        let deed = self
            .decide(i, self.enemies[i].def.turn)
            .unwrap_or((Deed::Attack, None));
        let (phase, sound) = self.deed(i, deed, None, party, npcs);
        self.phase = phase;
        sound
    }

    /// Puts what fallen monsters left behind in the bag, and in
    /// [`Battle::drops`]: whether there was anything.
    fn collect(&mut self, inventory: &mut [u8], cards: &mut cards::Collection) -> bool {
        let items = core::mem::replace(&mut self.dropped, [0; ITEM_COUNT]);
        let cards_left = core::mem::replace(&mut self.dropped_cards, [0; CARD_COUNT]);
        let mut levelled = core::mem::replace(&mut self.levelled_cards, [0; CARD_COUNT]);
        let mut any = false;
        let gains = (items.into_iter().enumerate())
            .map(|(item, n)| (Gain::Item(item), n))
            .chain((cards_left.into_iter().enumerate()).map(|(card, n)| (Gain::Card(card), n)))
            .filter(|&(_, n)| n > 0);
        for (gain, n) in gains {
            match gain {
                Gain::Item(item) => items::add(&mut inventory[item], n),
                Gain::Card(card) => {
                    for _ in 0..n {
                        let mut new = cards::Card::new(card, &mut self.rng);
                        if levelled[card] > 0 {
                            levelled[card] -= 1;
                            new.exp = cards::LEVELS[0];
                        }
                        cards.add(new);
                    }
                }
                Gain::Cards => {}
            }
            // The same from two monsters: once, how many in all.
            match self.drops.iter_mut().find(|(g, _)| *g == gain) {
                Some((_, count)) => *count = count.saturating_add(n),
                None => drop(self.drops.push((gain, n))),
            }
            any = true;
        }
        any
    }

    /// Whether a drop of `chance` in a hundred comes up, if none has yet;
    /// `twice`, with two goes, so as if the rarer of two lots were left.
    fn drop(&mut self, dropped: &mut bool, chance: u8, twice: bool) -> bool {
        let mut roll = || self.roll() % 100 < u32::from(chance);
        let hit = !*dropped && (roll() || twice && roll());
        *dropped |= hit;
        hit
    }

    /// Runs monster `e`'s script from `start`: saying things, leaving
    /// things behind, until it decides what to do, if anything.
    fn decide(&mut self, e: usize, start: Option<u16>) -> Option<(Deed, Option<Aimed>)> {
        let (def, twice) = (self.enemies[e].def, self.enemies[e].overkilled);
        let mut pc = usize::from(start?);
        let (mut dropped, mut ending) = (false, false);
        let mut aim = None;
        for _ in 0..MAX_STEPS {
            let op = *def.ops.get(pc)?;
            pc += 1;
            // An aim is for the action right after it.
            let aimed = aim.take();
            let jump = |pc: &mut usize, yes: bool, value: bool, target: u16| {
                if yes == value {
                    *pc = usize::from(target);
                }
            };
            // Ending the battle, the rest still says and triggers things,
            // but does nothing else.
            let action = matches!(
                op,
                Op::Attack
                    | Op::Pass
                    | Op::Flee
                    | Op::Drain
                    | Op::Steal
                    | Op::Snatch(_)
                    | Op::Retreat
                    | Op::Tech(_)
                    | Op::Mirror(_)
                    | Op::Sap(_)
                    | Op::Spell(..)
                    | Op::Cast(_)
                    | Op::HealAlly(_)
                    | Op::HealAllies(_)
                    | Op::Revive
            );
            if ending && action {
                continue;
            }
            let deed = match op {
                Op::Attack => Some(Deed::Attack),
                Op::Pass => Some(Deed::Pass),
                Op::Flee => Some(Deed::Flee),
                Op::Retreat => Some(Deed::Retreat),
                Op::Drain => Some(Deed::Drain),
                Op::Steal => Some(Deed::Steal),
                Op::Snatch(item) => Some(Deed::Snatch(item)),
                Op::Tech(skill) => Some(Deed::Tech(skill)),
                Op::Mirror(turns) => Some(Deed::Mirror(turns)),
                Op::Sap(mp) => Some(Deed::Sap(mp)),
                Op::Spell(spell, damage) => Some(Deed::Spell(spell, damage)),
                Op::Cast(item) => Some(Deed::Cast(usize::from(item))),
                // Aimed at one of the party, healing them; else only with
                // someone to heal or bring back.
                Op::HealAlly(hp) if aimed.is_some() => Some(Deed::Mend(hp)),
                Op::HealAlly(hp) if self.hurt().next().is_some() => Some(Deed::Heal(hp)),
                Op::HealAllies(hp) if self.hurt().next().is_some() => Some(Deed::HealAll(hp)),
                Op::Revive if self.fallen_others(e) != 0 => Some(Deed::Revive),
                // An item, as the party would; food and revives only with
                // someone for them.
                Op::UseOwn(item) => match ITEMS[usize::from(item)].effect {
                    Effect::Spell(..) => Some(Deed::Cast(usize::from(item))),
                    Effect::Revive(_) if self.fallen_others(e) != 0 => {
                        Some(Deed::Eat(usize::from(item)))
                    }
                    Effect::Heal(_) | Effect::HealFull | Effect::HealAll(_)
                        if self.hurt().next().is_some() =>
                    {
                        Some(Deed::Eat(usize::from(item)))
                    }
                    _ => None,
                },
                Op::Become { monster, full } => Some(Deed::Become(monster, full)),
                // Only with room for another, and HP to share.
                Op::Summon(monster) if self.room() => Some(Deed::Summon(monster)),
                Op::Split { full } if self.room() && (full || self.enemies[e].hp > 1) => {
                    Some(Deed::Split(full))
                }
                _ => None,
            };
            if deed.is_some() {
                return deed.map(|deed| (deed, aimed));
            }
            match op {
                Op::Aim(to) => aim = Some(to),
                Op::SetSelf(flag) => self.enemies[e].flags |= 1 << flag,
                Op::ClearSelf(flag) => self.enemies[e].flags &= !(1 << flag),
                Op::JumpIfSelf {
                    flag,
                    value,
                    target,
                } => jump(
                    &mut pc,
                    self.enemies[e].flags & 1 << flag != 0,
                    value,
                    target,
                ),
                Op::JumpIfCompare {
                    left,
                    cmp,
                    right,
                    value,
                    target,
                } => {
                    // Battles see no money or items, nor divide by 0.
                    let leaf = self.leaf(e);
                    let (a, b) = (left.value(&leaf), right.value(&leaf));
                    let yes = cmp.holds(a.unwrap_or(0), b.unwrap_or(0));
                    jump(&mut pc, yes, value, target);
                }
                Op::EndBattle => ending = true,
                // A weak point passes a blow on to its boss.
                Op::Hurt { monster, damage } => {
                    let damage = damage.value(&self.leaf(e)).unwrap_or(0);
                    let damage = damage.min(u32::from(u16::MAX)) as u16;
                    let kind = &MONSTERS[usize::from(monster)];
                    let hurt = (0..self.enemies.len()).find(|&b| {
                        b != e && self.enemies[b].hp > 0 && core::ptr::eq(self.enemies[b].def, kind)
                    });
                    if let Some(b) = hurt {
                        let boss = &mut self.enemies[b];
                        boss.hp = boss.hp.saturating_sub(damage);
                        self.popup(self.over(Fighter::Enemy(b)), damage, Number::Damage);
                    }
                }
                Op::Trigger(event) => {
                    let _ = self.events.push(event);
                }
                Op::Say(text) => self.say(format_args!("{text}")),
                // One thing left behind, the first that comes up (the
                // rarest), and anything sure on top; cards only with the
                // Cards to keep them in.
                Op::Drop { item, chance }
                    if chance >= 100 || self.drop(&mut dropped, chance, twice) =>
                {
                    let n = &mut self.dropped[usize::from(item)];
                    *n = n.saturating_add(1);
                }
                Op::DropCard { card, chance }
                    if self.cards && (chance >= 100 || self.drop(&mut dropped, chance, twice)) =>
                {
                    let n = &mut self.dropped_cards[usize::from(card)];
                    *n = n.saturating_add(1);
                    // An overkill's comes a level up.
                    if twice {
                        let n = &mut self.levelled_cards[usize::from(card)];
                        *n = n.saturating_add(1);
                    }
                }
                Op::Jump(target) => pc = usize::from(target),
                // One of the jumps after it, at random.
                Op::OneOf(n) => pc += (self.roll() % u32::from(n.max(1))) as usize,
                Op::JumpIfChance {
                    percent,
                    value,
                    target,
                } => {
                    let yes = self.roll() % 100 < u32::from(percent);
                    jump(&mut pc, yes, value, target);
                }
                Op::JumpIfAlone {
                    turns,
                    value,
                    target,
                } => {
                    let enemy = &self.enemies[e];
                    let yes = self.alone(e) && (turns == 0 || enemy.alone == turns);
                    jump(&mut pc, yes, value, target);
                }
                Op::JumpIfHpBelow {
                    percent,
                    value,
                    target,
                } => {
                    let hp = u32::from(self.enemies[e].hp) * 100;
                    jump(
                        &mut pc,
                        hp < u32::from(self.enemies[e].max_hp) * u32::from(percent),
                        value,
                        target,
                    );
                }
                Op::End => return ending.then_some((Deed::End, None)),
                _ => {}
            }
        }
        None
    }

    /// What monster `e` doing `deed` to party member `target` (or anyone
    /// still standing) takes: the act and its sound.
    fn deed(
        &mut self,
        e: usize,
        (deed, aim): (Deed, Option<Aimed>),
        target: Option<usize>,
        party: &Party,
        npcs: &mut [Npc],
    ) -> (Phase, Option<Sfx>) {
        let (phase, sound) = self.do_deed(e, (deed, aim), target, party, npcs);
        self.catch(deed, phase, party);
        (phase, sound)
    }

    /// A monster's spell or technique at one of the party with the Empty
    /// Scroll in their accessory's slot: the scroll of it, theirs now,
    /// the slot empty (in [`Battle::update`]).
    fn catch(&mut self, deed: Deed, phase: Phase, party: &Party) {
        let teaching = |skill: usize| (0..ITEM_COUNT).find(|&i| skills::taught(i) == Some(skill));
        let (m, scroll) = match (phase, deed) {
            (
                Phase::Act(
                    Act::Spell {
                        who: Fighter::Enemy(_),
                        target: Fighter::Party(m),
                        spell,
                        scroll,
                        sap,
                        ..
                    },
                    _,
                ),
                _,
            ) => {
                let spell_scroll = |i: usize| {
                    ITEMS[i].teaches.is_some()
                        && matches!(ITEMS[i].effect, Effect::Spell(s, _) if s == spell)
                };
                let sap_scroll = |i: usize| {
                    skills::taught(i).is_some_and(|s| matches!(SKILLS[s].kind, Kind::Sap(_)))
                };
                let found = match (scroll, sap) {
                    (Some(item), _) if ITEMS[item].teaches.is_some() => Some(item),
                    (_, true) => (0..ITEM_COUNT).find(|&i| sap_scroll(i)),
                    _ => (0..ITEM_COUNT).find(|&i| spell_scroll(i)),
                };
                (m, found)
            }
            (
                Phase::Act(
                    Act::Strike {
                        target: Fighter::Party(m),
                        ..
                    },
                    _,
                ),
                Deed::Tech(skill),
            ) => (m, teaching(usize::from(skill))),
            _ => return,
        };
        let taken = self.caught.iter().any(|&(c, _)| c == m);
        if let Some(scroll) = scroll
            && party[m].catching()
            && !taken
        {
            let _ = self.caught.push((m, scroll));
        }
    }

    fn do_deed(
        &mut self,
        e: usize,
        (deed, aim): (Deed, Option<Aimed>),
        target: Option<usize>,
        party: &Party,
        npcs: &mut [Npc],
    ) -> (Phase, Option<Sfx>) {
        // Whom its script aimed it at, if it did: `Some(None)` for anyone.
        let aimed = aim.map(|aim| match aim {
            Aimed::Last => self.enemies[e].last.map(usize::from),
            Aimed::Giver => self.enemies[e].giver.map(usize::from),
            Aimed::Random => None,
        });
        let target = aimed.unwrap_or(target);
        if deed == Deed::End {
            return (Phase::Ending(ENDING_TICKS), None);
        }
        if deed == Deed::Pass {
            return (Phase::Show(SHOW_TICKS), None);
        }
        // Another kind, or another monster, in a puff of smoke.
        if let Deed::Become(..) | Deed::Summon(_) | Deed::Split(_) = deed {
            let puff = match deed {
                Deed::Become(kind, full) => {
                    self.change(e, &MONSTERS[usize::from(kind)], full, npcs);
                    1 << e
                }
                _ => {
                    self.summon(e, deed);
                    0
                }
            };
            return (Phase::Act(Act::Puff(puff), 0), Some(Sfx::Door));
        }
        if deed == Deed::Flee {
            let enemy = &mut self.enemies[e];
            (enemy.hp, enemy.fled) = (0, true);
            let name = enemy.def.name;
            self.say(format_args!("The {name} ran away!"));
            return (self.fell(e), Some(Sfx::Door));
        }
        // Gone as if fallen, what it said still showing: its drops, and
        // what it stole goes with it.
        if deed == Deed::Retreat {
            let dying = self.dying == Some(e);
            let enemy = &mut self.enemies[e];
            (enemy.hp, enemy.down, enemy.retreated) = (0, true, true);
            enemy.stolen.clear();
            if !dying {
                let message = self.message.clone();
                let _ = self.decide(e, self.enemies[e].def.dead);
                self.message = message;
            }
            // Even from a script's fight, where the beaten stay.
            return (Phase::Act(Act::Vanish(e), 0), Some(Sfx::Door));
        }
        // Food, shown while it heals as (heal …) does; a revive brings back
        // one with so much HP.
        if let Deed::Eat(item) = deed {
            self.using = Some(item);
            let deed = match ITEMS[item].effect {
                Effect::Heal(hp) => Deed::Heal(hp),
                Effect::HealFull => Deed::Heal(u16::MAX),
                Effect::HealAll(hp) => Deed::HealAll(hp),
                Effect::Revive(hp) => {
                    let fallen = self.fallen_others(e);
                    let one = fallen.isolate_lowest_one();
                    let revived = self.revive(one, Some(hp), party, npcs);
                    return (Phase::Act(Act::Revive { revived }, 0), Some(Sfx::Revive));
                }
                _ => return (self.after_act(), None),
            };
            return self.do_deed(e, (deed, None), Some(0), party, npcs);
        }
        if deed == Deed::Revive {
            let revived = self.fallen_others(e);
            self.enemies[e].alone = 0;
            self.revive(revived, None, party, npcs);
            return (Phase::Act(Act::Revive { revived }, 0), Some(Sfx::Revive));
        }
        if let Deed::Heal(hp) | Deed::HealAll(hp) = deed {
            let mut hurt: heapless::Vec<usize, MAX_ENEMIES> = self.hurt().collect();
            if hurt.is_empty() {
                return (self.after_act(), None);
            }
            if let Deed::Heal(_) = deed {
                let one = hurt[self.roll() as usize % hurt.len()];
                hurt.retain(|&o| o == one);
            }
            let mut healed = 0;
            for o in hurt {
                let enemy = &mut self.enemies[o];
                enemy.hp = enemy.hp.saturating_add(hp).min(enemy.max_hp);
                let shown = hp.min(enemy.max_hp);
                self.popup(self.over(Fighter::Enemy(o)), shown, Number::Hp);
                healed |= 1 << o;
            }
            let heal = Act::Heal {
                party: 0,
                enemies: healed,
            };
            return (Phase::Act(heal, 0), Some(Sfx::Heal));
        }
        let alive: heapless::Vec<usize, MAX_PARTY> =
            (0..party.len()).filter(|&m| party[m].hp > 0).collect();
        let target = match target.filter(|&m| party[m].hp > 0) {
            Some(m) => m,
            None if alive.is_empty() => return (self.after_act(), None),
            None => alive[(self.roll() as usize) % alive.len()],
        };
        // Sapping: whoever has the most MP, unless aimed, an ice spell
        // taking it.
        if let Deed::Sap(mp) = deed {
            let most = alive
                .iter()
                .copied()
                .max_by_key(|&m| (party[m].mp, core::cmp::Reverse(m)));
            let target = match aimed {
                Some(_) => target,
                None => most.unwrap_or(target),
            };
            let sap = Act::Spell {
                spell: Spell::Ice,
                who: Fighter::Enemy(e),
                target: self.bounce(target, Fighter::Enemy(e)),
                damage: mp,
                scroll: None,
                sap: true,
            };
            return (Phase::Act(sap, 0), Some(spell_look(Spell::Ice).sound));
        }
        if let Deed::Mend(hp) = deed {
            let mend = Act::Mend { member: target, hp };
            return (Phase::Act(mend, 0), Some(Sfx::Heal));
        }
        // A Mirror on itself, sparkling as healing does.
        if let Deed::Mirror(turns) = deed {
            self.enemies[e].mirror = turns;
            let heal = Act::Heal {
                party: 0,
                enemies: 1 << e,
            };
            return (Phase::Act(heal, 0), Some(spell_look(Spell::Ice).sound));
        }
        let attack = self.enemies[e].def.attack;
        let guard = if self.guarding & 1 << target != 0 {
            2
        } else {
            1
        };
        let defense = self.party_defense(target, party).saturating_mul(guard);
        let scroll = match deed {
            Deed::Cast(item) => match ITEMS[item].effect {
                Effect::Spell(spell, damage) => Some((item, spell, damage)),
                _ => None,
            },
            _ => None,
        };
        match deed {
            Deed::Steal | Deed::Snatch(_) => {
                // A theft goes for whoever wears it, if anyone does.
                let snatch = match deed {
                    Deed::Snatch(item) => Some(item),
                    _ => None,
                };
                let wearer = snatch.and_then(|item| {
                    let worn = |s: &items::Stats| s.gear.contains(&Some(item));
                    (0..party.len()).find(|&m| party[m].hp > 0 && worn(&party[m]))
                });
                let steal = Act::Steal {
                    who: Fighter::Enemy(e),
                    target: Fighter::Party(wearer.unwrap_or(target)),
                    card: false,
                    snatch,
                };
                (Phase::Act(steal, 0), None)
            }
            Deed::Spell(..) | Deed::Cast(_) => {
                let (scroll, spell, damage) = match (deed, scroll) {
                    (Deed::Spell(spell, damage), _) => (None, spell, damage),
                    (_, Some((item, spell, damage))) => (Some(item), spell, damage),
                    _ => return (self.after_act(), None),
                };
                // A scroll, an item, goes through a Mirror.
                let target = match scroll {
                    Some(_) => Fighter::Party(target),
                    None => self.bounce(target, Fighter::Enemy(e)),
                };
                let cast = Act::Spell {
                    spell,
                    who: Fighter::Enemy(e),
                    target,
                    damage,
                    scroll,
                    sap: false,
                };
                // A scroll's spell sounds once it plays.
                let sound = scroll.is_none().then_some(spell_look(spell).sound);
                (Phase::Act(cast, 0), sound)
            }
            // A technique: a strike so much harder, named; a zone's at
            // those beside the target too.
            Deed::Tech(skill) => {
                let skill = usize::from(skill);
                let (hit, reach) = match SKILLS[skill].kind {
                    Kind::Tech(hit, reach) => (hit, reach),
                    _ => (100, Reach::One),
                };
                let zone = matches!(reach, Reach::Shuriken | Reach::Spin);
                let attack = (u32::from(attack) * u32::from(hit) / 100).min(u16::MAX.into()) as u16;
                self.say(format_args!(
                    "{} uses {}!",
                    self.enemies[e].def.name, SKILLS[skill].name
                ));
                self.splash.clear();
                let (from, to) = (
                    self.middle(Fighter::Enemy(e)),
                    self.middle(Fighter::Party(target)),
                );
                for m in (0..party.len()).filter(|&m| m != target && party[m].hp > 0) {
                    let at = self.middle(Fighter::Party(m));
                    if zone && sweep::reaches(reach, from, to, at) {
                        let guard = if self.guarding & 1 << m != 0 { 2 } else { 1 };
                        let defense = self.party_defense(m, party).saturating_mul(guard);
                        let hurt = self.damage(attack, defense);
                        let _ = self.splash.push((m, hurt));
                    }
                }
                let strike = Act::Strike {
                    who: Fighter::Enemy(e),
                    target: Fighter::Party(target),
                    damage: self.damage(attack, defense),
                    critical: false,
                    kill: false,
                    drain: false,
                };
                (Phase::Act(strike, 0), None)
            }
            _ => {
                // Draining: half the damage, back to it.
                let drain = deed == Deed::Drain;
                let damage = self.damage(attack, defense);
                let strike = Act::Strike {
                    who: Fighter::Enemy(e),
                    target: Fighter::Party(target),
                    damage: if drain { damage.div_ceil(2) } else { damage },
                    critical: false,
                    kill: false,
                    drain,
                };
                (Phase::Act(strike, 0), None)
            }
        }
    }

    /// Uses `item`, one for the whole party, and the sound of it: a smoke
    /// bomb gets everyone away, but not from a boss; food for everyone
    /// heals those it can.
    /// The items to choose from: what's of use in battle, the Pan Flute
    /// first if a song's learnt.
    fn item_menu(&self) -> Menu {
        let mut menu = Menu::pick(CONSUMABLES, None, &[]);
        menu.also = self.flute.then_some(PAN_FLUTE);
        menu
    }

    /// Whether the Pan Flute is up, picked from the items: the game plays
    /// it, then [`Battle::played`].
    pub fn fluting(&self) -> bool {
        self.phase == Phase::Flute
    }

    /// The Pan Flute put away, after `step`: a song played, or a note
    /// missed, which loses the turn; or unplayed, back to the items. A
    /// song's boost goes on everyone standing, half as strong as a dish's;
    /// a sleep, on every monster but a boss, for its next turn; a slow, as
    /// an ice scroll's.
    pub(crate) fn played(&mut self, step: &flute::Step, party: &Party) -> Option<Sfx> {
        let song = match *step {
            flute::Step::Away(Some(song)) => song,
            flute::Step::Missed => {
                self.items = None;
                self.phase = Phase::Show(SHOW_TICKS / 4);
                return Some(Sfx::Denied);
            }
            _ => {
                self.phase = Phase::Item;
                return Some(Sfx::Close);
            }
        };
        self.items = None;
        self.phase = Phase::Show(SHOW_TICKS / 4);
        match SONGS[song].battle {
            Some(SongEffect::Boost(boost)) => {
                let standing = (0..party.len()).filter(|&m| party[m].hp > 0);
                let boosted = standing
                    .filter(|&m| self.give_boost(m, boost, true))
                    .fold(0, |mask, m| mask | 1 << m);
                if boosted == 0 {
                    return None;
                }
                self.say(format_args!("All: {}!", boost.name()));
                let heal = Act::Heal {
                    party: boosted,
                    enemies: 0,
                };
                self.phase = Phase::Act(heal, 0);
                Some(Sfx::Heal)
            }
            Some(effect @ (SongEffect::Sleep | SongEffect::Slow)) => {
                let (status, turns) = match effect {
                    SongEffect::Sleep => (Status::Sleep, 1),
                    _ => Status::of(Spell::Ice),
                };
                for e in 0..self.enemies.len() {
                    let enemy = &self.enemies[e];
                    if enemy.hp == 0 || enemy.def.boss {
                        continue;
                    }
                    // Slowed now: what's left of its wait doubles too.
                    if status == Status::Slow && self.status(e) != Some(Status::Slow) {
                        self.wait[Self::slot(Fighter::Enemy(e))] *= 2;
                    }
                    let enemy = &mut self.enemies[e];
                    (enemy.status, enemy.bubble) = (Some((status, turns)), BUBBLE_TICKS);
                }
                self.phase = Phase::Show(SHOW_TICKS / 2);
                None
            }
            None => None,
        }
    }

    fn use_on_all(&mut self, item: usize, party: &mut Party, inventory: &mut [u8]) -> Sfx {
        if ITEMS[item].effect == Effect::Flee {
            if self.enemies.iter().any(|e| e.def.boss) {
                self.say(format_args!("Can't get away!"));
                self.phase = Phase::Show(SHOW_TICKS);
                return Sfx::Denied;
            }
            inventory[item] -= 1;
            self.phase = Phase::Fled(FLEE_TICKS);
            return Sfx::Door;
        }
        let before: heapless::Vec<u16, MAX_PARTY> = party.iter().map(|s| s.hp).collect();
        items::use_on(party, 0, inventory, item);
        let healed = before.iter().zip(party.iter()).any(|(&hp, s)| s.hp > hp);
        // A dish boosts everyone standing, eaten even if nobody was hurt.
        let boost = ITEMS[item].boost;
        if !healed && boost.is_none() {
            return Sfx::Denied;
        }
        if !healed {
            inventory[item] -= 1;
        }
        // Everyone standing gets it, what it gives shown even past their max.
        let mut fed = 0;
        for m in (0..party.len()).filter(|&m| party[m].hp > 0) {
            if let Some(heal) = party[m].heal_of(item) {
                self.popup(self.spots[m], heal, Number::Hp);
            }
            if let Some(boost) = boost {
                self.give_boost(m, boost, false);
            }
            if party[m].loves(item) {
                self.hearts[m] = BUBBLE_TICKS;
            }
            fed |= 1 << m;
        }
        if let Some(boost) = boost {
            self.say(format_args!("All: {}!", boost.name()));
        }
        let heal = Act::Heal {
            party: fed,
            enemies: 0,
        };
        self.phase = Phase::Act(heal, 0);
        Sfx::Heal
    }

    /// Living monsters short of their HP.
    fn hurt(&self) -> impl Iterator<Item = usize> + '_ {
        self.targets()
            .filter(|&o| self.enemies[o].hp < self.enemies[o].max_hp)
    }

    /// What comes after `who` hits `target` with `blow`, and its sound: a
    /// monster beaten may do one last thing, then falls; gear may strike
    /// back at a monster's strike that landed; a monster hit by the party
    /// may answer.
    fn after_hit(
        &mut self,
        who: Fighter,
        target: Fighter,
        blow: Blow,
        party: &Party,
        npcs: &mut [Npc],
    ) -> (Phase, Option<Sfx>) {
        match (who, target) {
            (_, Fighter::Enemy(e)) if self.enemies[e].hp == 0 => {
                self.enemies[e].down = true;
                let killer = match who {
                    Fighter::Party(m) => Some(m),
                    Fighter::Enemy(_) => None,
                };
                // What it stole, back.
                for item in core::mem::take(&mut self.enemies[e].stolen) {
                    self.dropped[usize::from(item)] += 1;
                }
                match self.decide(e, self.enemies[e].def.dead) {
                    Some(deed) => {
                        self.dying = Some(e);
                        let (phase, sound) = self.deed(e, deed, killer, party, npcs);
                        (phase, sound.or(Some(Sfx::Defeat)))
                    }
                    None => (self.fell(e), Some(Sfx::Defeat)),
                }
            }
            (Fighter::Enemy(e), Fighter::Party(m))
                if blow == Blow::Landed
                    && party[m].hp > 0
                    && self.enemies[e].hp > 0
                    && self.roll() % 100 < u32::from(party[m].counter()) =>
            {
                let attack = self.attack(m, party);
                let damage = self.damage(attack, self.defense(e));
                let strike = Act::Strike {
                    who: Fighter::Party(m),
                    target: Fighter::Enemy(e),
                    damage,
                    critical: false,
                    kill: false,
                    drain: false,
                };
                (Phase::Act(strike, 0), None)
            }
            // What it answers with: for a strike landing or a spell of an
            // element, its own section if it has one.
            (Fighter::Party(m), Fighter::Enemy(e)) => {
                self.enemies[e].last = Some(m as u8);
                let def = self.enemies[e].def;
                let section = match blow {
                    Blow::Landed => def.hit,
                    Blow::Spell(spell) => def.casts[spell as usize],
                    Blow::Other => None,
                };
                // With no answer, any its script felled falls.
                match self.decide(e, section.or(def.attacked)) {
                    Some(deed) => self.deed(e, deed, Some(m), party, npcs),
                    None => self.next_fall(who, party, npcs),
                }
            }
            _ => (self.after_act(), None),
        }
    }

    /// After a blast, the next monster it felled whose fall wasn't seen to
    /// yet falls, as if `who` had struck it; when there's none, on.
    fn next_fall(&mut self, who: Fighter, party: &Party, npcs: &mut [Npc]) -> (Phase, Option<Sfx>) {
        let fallen = (0..self.enemies.len()).find(|&e| {
            let enemy = &self.enemies[e];
            enemy.hp == 0 && !enemy.down && !enemy.fled
        });
        match fallen {
            Some(e) => self.after_hit(who, Fighter::Enemy(e), Blow::Other, party, npcs),
            None => (self.after_act(), None),
        }
    }

    /// What comes after an act: a monster that did one last thing falls.
    fn after_act(&mut self) -> Phase {
        self.using = None;
        match self.dying.take() {
            Some(e) => self.fell(e),
            None => Phase::Show(AFTER),
        }
    }

    /// Monster `e` falls: it goes up in smoke, but a sparring partner
    /// stays put.
    fn fell(&self, e: usize) -> Phase {
        if self.sparring {
            Phase::Show(AFTER)
        } else {
            Phase::Act(Act::Vanish(e), 0)
        }
    }

    /// A spell lands. On a monster, its element counts, and if it hurt, it
    /// may leave a status ([`STATUS_CHANCE`]), but not on a boss.
    fn spell_lands(
        &mut self,
        spell: Spell,
        who: Fighter,
        target: Fighter,
        damage: u16,
        party: &mut Party,
    ) {
        let damage = self.spread(damage);
        // A monster's own, bounced back, counts its element too.
        let Fighter::Enemy(e) = target else {
            self.land(who, target, damage, party);
            return;
        };
        // Its Mirror sends the party's back at whoever cast it.
        if self.enemies[e].mirror > 0
            && let Fighter::Party(_) = who
        {
            self.land(target, who, damage, party);
            return;
        }
        let (damage, heals) = elemental(self.enemies[e].def, spell, damage);
        if heals {
            let enemy = &mut self.enemies[e];
            enemy.hp = enemy.hp.saturating_add(damage).min(enemy.max_hp);
            self.popup(self.over(target), damage, Number::Hp);
            return;
        }
        self.land(who, target, damage, party);
        let enemy = &self.enemies[e];
        if damage == 0 || enemy.hp == 0 || enemy.def.boss {
            return;
        }
        let mastered = self
            .practising
            .is_some_and(|(m, skill)| party[m].mastered(skill) || party[m].starred(skill));
        if !self.status_sticks(mastered) {
            return;
        }
        let (status, turns) = Status::of(spell);
        // Slowed now: what's left of its wait doubles too.
        if status == Status::Slow && self.status(e) != Some(Status::Slow) {
            self.wait[Self::slot(target)] *= 2;
        }
        let enemy = &mut self.enemies[e];
        (enemy.status, enemy.bubble) = (Some((status, turns)), BUBBLE_TICKS);
    }

    /// Whether a spell's status sticks this time, its caster having
    /// `mastered` it or not.
    pub(crate) fn status_sticks(&mut self, mastered: bool) -> bool {
        #[cfg(test)]
        if self.sure_statuses {
            return true;
        }
        let chance = if mastered {
            STATUS_CHANCE_MASTERED
        } else {
            STATUS_CHANCE
        };
        self.roll() % 100 < chance
    }

    /// Whether HP and damage vary by [`SPREAD`] from now on.
    #[cfg(test)]
    pub fn set_steady(&mut self, steady: bool) {
        self.steady = steady;
    }

    /// The small words over numbers rising over heads.
    #[cfg(test)]
    pub fn popup_words(&self) -> Vec<&'static str> {
        let word = |p: &Popup| match p.kind {
            Number::Overkill => Some("OVERKILL"),
            Number::Sneak => Some("SNEAK"),
            _ => None,
        };
        self.popups.iter().filter_map(word).collect()
    }

    /// What the numbers rising over heads say.
    #[cfg(test)]
    pub fn popup_texts(&self) -> Vec<String> {
        self.popups
            .iter()
            .map(|p| p.text().as_str().into())
            .collect()
    }

    /// How often Card takes a monster from now on.
    #[cfg(test)]
    pub fn set_capture_chance(&mut self, chance: u32) {
        self.capture_chance = Some(chance);
    }

    /// How often every weapon kills outright from now on.
    #[cfg(test)]
    pub fn set_kill_chance(&mut self, chance: u32) {
        self.kill_chance = Some(chance);
    }

    /// Whether statuses always stick from now on.
    #[cfg(test)]
    pub fn set_sure_statuses(&mut self, sure: bool) {
        self.sure_statuses = sure;
    }

    /// What a skill being used took off a foe or healed, `hp`, towards its
    /// user mastering it.
    /// `who` tries to steal from `target`: the party from a monster, what's
    /// on its list, rarest first, each its chance (two goes each with Steal
    /// mastered), the rarer the more towards mastering it; or a monster
    /// from the party's bag, anything but key items, if its luck lets it.
    /// What happened is said; its sound.
    /// Monster `who` takes `item` for good: from the bag, or off whoever
    /// wears it, said so.
    fn snatch(
        &mut self,
        who: Fighter,
        item: usize,
        party: &mut Party,
        inventory: &mut [u8],
    ) -> Sfx {
        let Fighter::Enemy(e) = who else {
            return Sfx::Denied;
        };
        let name = self.enemies[e].def.name;
        let wearer = party
            .iter_mut()
            .find(|s| s.gear.contains(&Some(item as u16)));
        match (inventory[item], wearer) {
            (1.., _) => inventory[item] -= 1,
            (0, Some(stats)) => {
                if let Some(slot) = stats.gear.iter_mut().find(|g| **g == Some(item as u16)) {
                    *slot = None;
                }
            }
            (0, None) => {
                self.say(format_args!("{name} found nothing."));
                return Sfx::Denied;
            }
        }
        self.say(format_args!("{name} took the {}!", ITEMS[item].name));
        Sfx::Item
    }

    fn steal(
        &mut self,
        who: Fighter,
        target: Fighter,
        party: &mut Party,
        inventory: &mut [u8],
    ) -> Sfx {
        match (who, target) {
            (Fighter::Party(m), Fighter::Enemy(e)) => {
                if self.enemies[e].steals.is_empty() {
                    self.say(format_args!("Nothing to steal."));
                    return Sfx::Denied;
                }
                let twice = self.practising.is_some_and(|(_, s)| party[m].mastered(s));
                let list = self.enemies[e].steals.clone();
                for (n, &(item, chance)) in list.iter().enumerate() {
                    let mut roll = || self.roll() % 100 < u32::from(chance);
                    if !(roll() || twice && roll()) {
                        continue;
                    }
                    self.enemies[e].steals.remove(n);
                    let item = usize::from(item);
                    inventory[item] = inventory[item].saturating_add(1).min(items::MAX_COUNT);
                    self.say(format_args!("Stole {}!", ITEMS[item].name));
                    self.practise(party, steal_practice(chance));
                    return Sfx::Item;
                }
                self.say(format_args!("Couldn't steal."));
                Sfx::Denied
            }
            (Fighter::Enemy(e), Fighter::Party(_)) => {
                let name = self.enemies[e].def.name;
                let stealable =
                    |i: &usize| inventory[*i] > 0 && !matches!(ITEMS[*i].effect, Effect::Key);
                let count = (0..ITEM_COUNT).filter(stealable).count();
                if count == 0 || self.enemies[e].stolen.is_full() || !self.lands(who, target, party)
                {
                    self.say(format_args!("{name} couldn't steal."));
                    return Sfx::Denied;
                }
                let pick = self.roll() as usize % count;
                let Some(item) = (0..ITEM_COUNT).filter(stealable).nth(pick) else {
                    return Sfx::Denied;
                };
                inventory[item] -= 1;
                let _ = self.enemies[e].stolen.push(item as u16);
                self.say(format_args!("{name} stole {}!", ITEMS[item].name));
                Sfx::Item
            }
            _ => Sfx::Denied,
        }
    }

    fn practise(&self, party: &mut Party, hp: u16) {
        if let Some((m, skill)) = self.practising {
            party[m].practise(skill, hp);
        }
    }

    /// A strike lands: the damage, its number, its sound.
    fn land(&mut self, who: Fighter, target: Fighter, damage: u16, party: &mut Party) -> Sfx {
        // A Bane Scroll worn: some of a blow at a monster comes back.
        if let (Fighter::Party(m), Fighter::Enemy(_)) = (who, target)
            && let Some(n) = party[m].recoil()
        {
            let back = damage.div_ceil(n).min(party[m].hp.saturating_sub(1));
            if back > 0 {
                party[m].hp -= back;
                self.popup(self.spots[m], back, Number::Damage);
            }
        }
        match target {
            Fighter::Enemy(e) => {
                let enemy = &self.enemies[e];
                let taken = damage.min(enemy.hp);
                let big = u32::from(damage) * 100 >= u32::from(enemy.max_hp) * OVERKILL;
                let overkill = enemy.hp > 0 && taken == enemy.hp && big;
                let counted = if overkill {
                    overkill_bonus(taken.into())
                } else {
                    taken.into()
                };
                self.practise(party, counted.min(u16::MAX.into()) as u16);
                let enemy = &mut self.enemies[e];
                enemy.hp = enemy.hp.saturating_sub(damage);
                (enemy.overkilled, enemy.hit) = (enemy.overkilled | overkill, damage);
                // Any blow: its (on hurt …) at once, a weak point's passing
                // it on; what it'd do in answer is for its other sections.
                if let Some(hurt) = enemy.def.hurt.filter(|_| damage > 0) {
                    let _ = self.decide(e, Some(hurt));
                }
                // An overkill says so over a first strike.
                let kind = match () {
                    _ if overkill => Number::Overkill,
                    _ if self.first_strike.is_some() => Number::Sneak,
                    _ => Number::Damage,
                };
                self.popup(self.over(target), damage, kind);
                Sfx::Slash
            }
            Fighter::Party(m) => {
                party[m].hp = party[m].hp.saturating_sub(damage);
                self.popup(self.spots[m], damage, Number::Damage);
                // Struck, Scan★'s holder may lose hold of it.
                if self.focus == Some(m) && self.roll() % 100 < FOCUS_LOST {
                    self.focus = None;
                    self.say(format_args!("{} loses focus!", party[m].name));
                }
                Sfx::Hit
            }
        }
    }

    /// Where a fighter's sprite stands.
    fn at(&self, who: Fighter) -> Point {
        match who {
            Fighter::Party(m) => self.spots[m],
            Fighter::Enemy(e) => self.enemies[e].at,
        }
    }

    /// What a fighter's sprite covers: 16×16 at [`Battle::at`], or a boss
    /// standing on that square.
    fn body(&self, who: Fighter) -> Rectangle {
        let size = match who {
            Fighter::Party(_) => 16,
            Fighter::Enemy(e) => self.enemies[e].sprite.size() as i32,
        };
        Rectangle::new(
            self.at(who) + Point::new(8 - size / 2, 16 - size),
            Size::new(size as u32, size as u32),
        )
    }

    /// Where numbers and cursors go over a fighter's head: the top left of
    /// a 16-wide square centred on top of its sprite.
    fn over(&self, who: Fighter) -> Point {
        let body = self.body(who);
        Point::new(body.center().x - 8, body.top_left.y)
    }

    /// Whether a critical hit is flashing the screen.
    pub fn flashing(&self) -> bool {
        self.flash > 0
    }

    /// Got away, and running.
    pub fn fleeing(&self) -> bool {
        matches!(self.phase, Phase::Fled(_))
    }

    /// The battle's monster that is NPC `npc`, if any.
    pub fn enemy_of(&self, npc: usize) -> Option<usize> {
        self.enemies.iter().position(|e| e.npc == npc)
    }

    /// How to draw a fighter now: stepping in to strike, arms up casting,
    /// blinking from a hit, down, cheering.
    pub fn look(&self, who: Fighter, party: &Party) -> Look {
        let mut look = Look {
            offset: Point::zero(),
            visible: true,
            pose: Pose::Stand,
            face: None,
            walk: 0,
            trail: [None; 2],
            flinch: None,
        };
        // `amount` of `LUNGE` from `from` towards `to`.
        let towards = |from: Point, to: Point, amount: i32, of: i32| {
            let d = to - from;
            let len = d.x.abs().max(d.y.abs()).max(1);
            Point::new(
                d.x * LUNGE * amount / (len * of),
                d.y * LUNGE * amount / (len * of),
            )
        };
        // A weak point shows only through Scan★.
        if self.weak(who) && self.focus.is_none() {
            look.visible = false;
        }
        if let Fighter::Party(m) = who {
            let down = party.get(m).is_some_and(|s| s.hp == 0);
            if down {
                look.pose = Pose::Down;
            } else if matches!(self.phase, Phase::Won(_)) {
                look.pose = Pose::Cheer;
            }
        }
        if let (Phase::Act(Act::Puff(mask), t), Fighter::Enemy(e)) = (self.phase, who)
            && mask & 1 << e != 0
        {
            look.visible = t >= AMBUSH_SHOWS;
        }
        // Everyone walks to where they fight; an ambush appears there.
        if let Phase::Gather(t) = self.phase {
            let (from, at) = match who {
                Fighter::Enemy(e) if self.enemies[e].ambush => {
                    look.visible = t >= AMBUSH_SHOWS;
                    (self.enemies[e].at, self.enemies[e].at)
                }
                Fighter::Enemy(e) => (self.enemies[e].from, self.enemies[e].at),
                Fighter::Party(m) => (self.party_from[m], self.spots[m]),
            };
            if from != at {
                let left = i32::from(GATHER_TICKS - t);
                look.offset = (from - at) * left / i32::from(GATHER_TICKS);
                look.face = Some(Dir::towards(from, at));
                look.walk = u32::from(t) + 1;
            }
        }
        if let Phase::Act(act, t) = self.phase {
            match act {
                Act::Strike {
                    who: attacker,
                    target,
                    ..
                }
                | Act::Steal {
                    who: attacker,
                    target,
                    ..
                } => {
                    if attacker == who {
                        let progress = if t < STEP_IN {
                            t
                        } else if t < STEP_IN + HOLD {
                            STEP_IN
                        } else {
                            STRIKE_TICKS - t
                        };
                        let (from, to) = (self.at(attacker), self.at(target));
                        look.offset = towards(from, to, progress.into(), STEP_IN.into());
                        look.face = Some(Dir::towards(from, to));
                        if matches!(who, Fighter::Party(_)) {
                            look.pose = Pose::Attack;
                        }
                    }
                    if target == who {
                        self.flinch(&mut look, who, t, STEP_IN);
                    }
                }
                Act::Vanish(e)
                    if who == Fighter::Enemy(e)
                        || matches!(who, Fighter::Enemy(w) if self.gone_with(e).any(|g| g == w)) =>
                {
                    // Gone in smoke without a blink when it got away.
                    let blink = (t / 2).is_multiple_of(2) || self.enemies[e].retreated;
                    look.visible &= t < BLINK && blink;
                }
                Act::Spell {
                    who: caster,
                    target,
                    scroll,
                    ..
                } => {
                    // The party's casters hold their arms up till it's
                    // done; the target flinches.
                    if caster == who && matches!(who, Fighter::Party(_)) {
                        look.pose = Pose::Cheer;
                    }
                    if target == who {
                        self.flinch(&mut look, who, t, spell_land(scroll));
                    }
                }
                // The caster flinches as their own spell lands, arms up
                // still.
                Act::Reflect { caster, .. } if caster == who => {
                    if matches!(who, Fighter::Party(_)) {
                        look.pose = Pose::Cheer;
                    }
                    self.flinch(&mut look, who, t, SHIELD_TICKS + SPELL_LAND);
                }
                Act::Revive { revived } => {
                    if let Fighter::Enemy(e) = who
                        && revived & 1 << e != 0
                    {
                        look.visible = t >= BLINK || (t / 2).is_multiple_of(2);
                    }
                }
                Act::Sweep {
                    who: user,
                    reach,
                    target,
                    hits,
                    with,
                    ..
                } => {
                    // A double: first the other gives the element, at them.
                    let lead = with.map_or(0, |(element, _)| lead(element));
                    if let Some((_, giver)) = with
                        && who == Fighter::Party(giver)
                        && t < lead
                    {
                        look.pose = Pose::Cheer;
                    }
                    if who == Fighter::Party(user)
                        && let Some(t) = t.checked_sub(lead)
                    {
                        let course = self.course(user, reach, target, mask(&hits));
                        let (offset, face, striking) = course.user(t);
                        (look.offset, look.face) = (offset, Some(face));
                        if striking {
                            look.pose = Pose::Attack;
                        }
                        look.trail = course.trail(t);
                    }
                    if let Fighter::Enemy(e) = who
                        && hits[e] > 0
                    {
                        self.flinch(&mut look, who, t, hits[e]);
                    }
                }
                // A mastered spell's blast, arms up till it's done.
                Act::Blast {
                    who: caster,
                    spell: Some(_),
                    ..
                } if caster == who && matches!(who, Fighter::Party(_)) => {
                    look.pose = Pose::Cheer;
                }
                _ => {}
            }
        }
        look
    }

    /// Hit at tick `at` of what's happening, now `t`: it blinks and
    /// shakes a moment; a boss with frames of being hit plays them
    /// instead of blinking, [`HIT_FRAME`] ticks each.
    fn flinch(&self, look: &mut Look, who: Fighter, t: u16, at: u16) {
        let Some(since) = t.checked_sub(at) else {
            return;
        };
        let sheet = match who {
            Fighter::Enemy(e) => self.enemies[e].def.flinch,
            Fighter::Party(_) => None,
        };
        match sheet {
            Some(sheet) => {
                let frames = sheet.size().width / sheet.size().height.max(1);
                let frame = u32::from(since / HIT_FRAME);
                look.flinch = (frame < frames).then_some(frame);
            }
            None if since < 8 => look.visible = (t / 2).is_multiple_of(2),
            None => {}
        }
        if since < 8 {
            look.offset.x += if (t / 4).is_multiple_of(2) { 1 } else { -1 };
        }
    }

    fn win(&mut self, party: &mut Party, gold: &mut u32, inventory: &mut [u8]) -> Sfx {
        // Nothing for one that ran away, or was turned into its card.
        let beaten = || self.enemies.iter().filter(|e| !e.fled && !e.captured);
        let found: u32 = beaten().map(|e| u32::from(e.def.gold)).sum();
        let ap = |e: &Enemy| match e.overkilled {
            true => overkill_bonus(e.def.ap.into()),
            false => e.def.ap.into(),
        };
        let ap: u32 = beaten().map(ap).sum();
        *gold += found;
        // What was gained, if anything: no line for nothing, nor for AP
        // with no scroll to learn from.
        let learning = party.iter().any(|s| {
            s.hp > 0 && ((0..MAX_SLOTS).any(|n| s.learning(n).is_some()) || s.charm.is_some())
        });
        let ap = if learning { ap } else { 0 };
        // One line for it all, "Got Apple, 3 AP and $100" (a coin for $,
        // the apple's icon before it), and no note for what's in it.
        let mut parts: heapless::Vec<heapless::String<24>, 10> = heapless::Vec::new();
        let first = self.drops.first().map(|&(gain, _)| gain);
        for (gain, n) in core::mem::take(&mut self.drops) {
            let mut part = heapless::String::new();
            let _ = part.push(icon_char(gain));
            let _ = match gain {
                Gain::Item(item) => write!(part, "{}", ITEMS[item].name),
                Gain::Card(card) => write!(part, "{} card", crate::assets::CARDS[card].name),
                Gain::Cards => write!(part, "cards"),
            };
            if n > 1 {
                let _ = write!(part, " x{n}");
            }
            let _ = parts.push(part);
        }
        if ap > 0 {
            let mut part = heapless::String::new();
            let _ = write!(part, "{ap} AP");
            let _ = parts.push(part);
        }
        if found > 0 {
            let mut part = heapless::String::new();
            let _ = write!(part, "${found}");
            let _ = parts.push(part);
        }
        if let Some((last, rest)) = parts.split_last() {
            let mut line = heapless::String::new();
            let _ = line.push_str("Got ");
            for (i, part) in rest.iter().enumerate() {
                let _ = write!(line, "{}{part}", if i > 0 { ", " } else { "" });
            }
            let _ = match rest.is_empty() {
                true => write!(line, "{last}"),
                false => write!(line, " and {last}"),
            };
            let _ = self.results.push((line, false, first));
        }
        // The standing learn from their scrolls.
        let mut sound = Sfx::Win;
        // Two scrolls of a spell or technique learn and master it together,
        // and crumble together; a gain's, each its own.
        let crumble = |skill: usize, scrolls: &[Option<skills::Socketed>]| {
            let of = |s: &&Option<skills::Socketed>| {
                s.and_then(|s| skills::taught(usize::from(s.scroll))) == Some(skill)
            };
            match scrolls.iter().filter(of).count() {
                2.. if !matches!(SKILLS[skill].kind, Kind::Gain(..)) => {
                    "Both scrolls crumble away."
                }
                _ => "The scroll crumbles away.",
            }
        };
        for stats in party.iter_mut().filter(|s| s.hp > 0) {
            let had = stats.scrolls;
            for skill in stats.teach(ap) {
                let def = &SKILLS[skill];
                let mut line = heapless::String::new();
                let _ = write!(line, "{} learnt {}!", stats.name, def.name);
                if let Kind::Gain(growth, n) = def.kind {
                    let _ = write!(line, " {} +{n}", growth.short());
                }
                let _ = write!(line, " {}", crumble(skill, &had));
                let _ = self.results.push((line, true, None));
                sound = Sfx::LevelUp;
            }
        }
        // A bad scroll in a charm, purified by all of the AP.
        for stats in party.iter_mut().filter(|s| s.hp > 0) {
            let Some(bad) = stats.charm.map(|c| usize::from(c.scroll)) else {
                continue;
            };
            if let Some(clean) = stats.cleanse(ap) {
                items::add(&mut inventory[clean], 1);
                let mut line = heapless::String::new();
                let _ = write!(
                    line,
                    "{} purified into {}!",
                    ITEMS[bad].name, ITEMS[clean].name
                );
                let _ = self.results.push((line, true, None));
                sound = Sfx::LevelUp;
            }
        }
        // And master what they've used enough.
        for stats in party.iter_mut() {
            let had = stats.scrolls;
            for skill in stats.master() {
                let mut line = heapless::String::new();
                let _ = write!(line, "{} mastered {}!", stats.name, SKILLS[skill].name);
                let _ = write!(line, " {}", crumble(skill, &had));
                let _ = self.results.push((line, true, None));
                sound = Sfx::LevelUp;
            }
        }
        for stats in party.iter_mut().filter(|s| s.hp == 0) {
            // Back on their feet, barely.
            stats.hp = 1;
        }
        self.message.clear();
        self.phase = Phase::Won(0);
        sound
    }

    /// Cursors, the party's health bars and numbers floating over heads,
    /// in map coordinates.
    pub fn draw_world<D: DrawTarget<Color = Rgb565>>(
        &self,
        d: &mut D,
        party: &Party,
    ) -> Result<(), D::Error> {
        // A bar under each of the party: green, yellow below half, red
        // below a quarter. Not while running off.
        if !matches!(self.phase, Phase::Fled(_)) {
            for (m, stats) in party.iter().enumerate() {
                let at = self.spots[m] + self.look(Fighter::Party(m), party).offset;
                // A pixel below the sprite, a pixel in from its sides so
                // neighbours' bars don't touch.
                let frame = Rectangle::new(at + Point::new(1, 17), Size::new(14, 4));
                d.fill_solid(&frame, Rgb565::BLACK)?;
                let max = u32::from(stats.max_hp.max(1));
                let hp = u32::from(stats.hp);
                let color = match hp * 4 / max {
                    0 => ui::RED,
                    1 => YELLOW,
                    _ => ui::GREEN,
                };
                let full = (hp * 12).div_ceil(max);
                let bar = Rectangle::new(frame.top_left + Point::new(1, 1), Size::new(full, 2));
                d.fill_solid(&bar, color)?;
            }
        }
        let above = |at: Point| at + Point::new(8, -3);
        // A technique's line or zone, dotted.
        if let (Phase::Target { enemy, .. }, Aim::Reach(doer, reach)) =
            (self.phase, self.aim(party))
        {
            for dot in self.course(doer, reach, enemy, self.aimed(party)).guide() {
                Pixel(dot, WHITE).draw(d)?;
            }
        }
        match self.phase {
            // Every monster reached: faint but for the one pointed at, as
            // in Chrono Trigger; at all of them, all blinking.
            Phase::Target { enemy, .. } => {
                let (blink, aimed) = (
                    (self.tick / ui::BLINK_ARROWS).is_multiple_of(2),
                    self.aimed(party),
                );
                let all = self.aim(party) == Aim::All;
                for e in self.targets().filter(|&e| aimed & 1 << e != 0) {
                    let tip = above(self.over(Fighter::Enemy(e)));
                    match (all, e == enemy) {
                        (true, _) if blink => ui::cursor(d, tip, true)?,
                        (false, true) => ui::cursor(d, tip, true)?,
                        (false, false) => ui::cursor_in(d, tip, true, GREY)?,
                        _ => {}
                    }
                }
            }
            // Everyone at once, blinking, or one.
            Phase::ItemTarget { item, .. } if ITEMS[item].for_all() => {
                if (self.tick / ui::BLINK_ARROWS).is_multiple_of(2) {
                    for m in pointed_at(item, party) {
                        ui::cursor(d, above(self.spots[m]), true)?;
                    }
                }
            }
            Phase::ItemTarget {
                who: Fighter::Party(member),
                ..
            } => ui::cursor(d, above(self.spots[member]), true)?,
            Phase::ItemTarget { who, .. } => ui::cursor(d, above(self.over(who)), true)?,
            // Healing everyone: everyone standing, blinking.
            Phase::SkillTarget { skill, .. } if heals_all(skill) => {
                if (self.tick / ui::BLINK_ARROWS).is_multiple_of(2) {
                    for m in (0..party.len()).filter(|&m| party[m].hp > 0) {
                        ui::cursor(d, above(self.spots[m]), true)?;
                    }
                }
            }
            Phase::SkillTarget { member, .. } => ui::cursor(d, above(self.spots[member]), true)?,
            Phase::Defend => {
                if let Fighter::Party(m) = self.turn {
                    ui::cursor(d, above(self.spots[m]), true)?;
                }
            }
            // Whose turn it is: corners round them and their HP bar.
            Phase::Command(_) | Phase::Item | Phase::Skill(_) => {
                if let Fighter::Party(i) = self.turn {
                    let at = self.spots[i] + self.look(Fighter::Party(i), party).offset;
                    let around = Rectangle::new(at - Point::new(2, 2), Size::new(20, 25));
                    ui::corners(d, &around, 4)?;
                }
            }
            _ => {}
        }
        // The effects playing: frame `n` of a sheet of frames this wide,
        // centred on a sprite's middle.
        let mut effects: heapless::Vec<(&Sheet, u32, Point, u16), MAX_ENEMIES> =
            heapless::Vec::new();
        let enemies = 0..self.enemies.len();
        match self.phase {
            Phase::Act(Act::Strike { who, target, .. }, t) if t >= STEP_IN => {
                let sheet = if matches!(who, Fighter::Party(_)) {
                    &FX_SLASH
                } else {
                    &FX_CLAW
                };
                let _ = effects.push((sheet, 32, self.body(target).center(), t - STEP_IN));
            }
            Phase::Act(
                Act::Heal {
                    party: in_party,
                    enemies: among_enemies,
                },
                t,
            ) => {
                let healed = (0..MAX_PARTY)
                    .filter(|&m| in_party & 1 << m != 0)
                    .map(Fighter::Party)
                    .chain(
                        enemies
                            .filter(|&e| among_enemies & 1 << e != 0)
                            .map(Fighter::Enemy),
                    );
                for who in healed {
                    let _ = effects.push((&FX_SPARK, 32, self.body(who).center(), t));
                }
            }
            Phase::Act(Act::Vanish(e), t) if t >= BLINK => {
                for e in self.gone_with(e).chain([e]) {
                    let at = self.body(Fighter::Enemy(e)).center();
                    let _ = effects.push((&FX_SMOKE, 32, at, t - BLINK));
                }
            }
            Phase::Act(
                Act::Spell {
                    spell,
                    target,
                    scroll,
                    ..
                },
                t,
            ) => {
                let (look, (lead, frame)) = (spell_look(spell), spell_pace(scroll));
                if let Some(t) = t.checked_sub(lead) {
                    let at = self.body(target).center();
                    let _ = effects.push((look.sheet, look.width, at, t * FX_FRAME / frame));
                }
            }
            Phase::Act(
                Act::Reflect {
                    spell,
                    caster,
                    mirror,
                    ..
                },
                t,
            ) => {
                let _ = match t.checked_sub(SHIELD_TICKS) {
                    None => effects.push((&FX_SHIELD, 24, self.body(mirror).center(), t)),
                    Some(t) => {
                        let look = spell_look(spell);
                        effects.push((look.sheet, look.width, self.body(caster).center(), t))
                    }
                };
            }
            Phase::Act(Act::Revive { revived }, t) => {
                for e in enemies.filter(|&e| revived & 1 << e != 0) {
                    let at = self.body(Fighter::Enemy(e)).center();
                    let _ = effects.push((&FX_RING, 32, at, t));
                }
            }
            Phase::Act(Act::Blast { hit, spell, .. }, t) => {
                let (sheet, width) = match spell {
                    Some(spell) => (spell_look(spell).sheet, spell_look(spell).width),
                    None => (&FX_STAR, 32),
                };
                for e in enemies.filter(|&e| hit & 1 << e != 0) {
                    let at = self.body(Fighter::Enemy(e)).center();
                    let _ = effects.push((sheet, width, at, t));
                }
            }
            // Blades cut each as they pass, the stone just hits; a double's
            // element bursts on each, and first on whoever is given it.
            Phase::Act(
                Act::Sweep {
                    who,
                    reach,
                    hits,
                    with,
                    ..
                },
                t,
            ) => {
                let (sheet, width) = match with {
                    Some((element, _)) => (spell_look(element).sheet, spell_look(element).width),
                    None => (&FX_SLASH, 32),
                };
                if let Some((element, _)) = with
                    && t < lead(element)
                {
                    let _ = effects.push((sheet, width, self.middle(Fighter::Party(who)), t * 2));
                }
                for e in enemies.filter(|&e| hits[e] > 0 && t >= hits[e]) {
                    if with.is_some() || reach != Reach::Stone {
                        let at = self.middle(Fighter::Enemy(e));
                        let _ = effects.push((sheet, width, at, t - hits[e]));
                    }
                }
            }
            // The smoke bomb's puff where the party stood, sped up to
            // clear before they're gone.
            Phase::Fled(left) => {
                let t = (FLEE_TICKS - left) * SMOKE_FRAMES * FX_FRAME / FLEE_TICKS;
                for m in 0..party.len() {
                    let at = self.body(Fighter::Party(m)).center();
                    let _ = effects.push((&FX_SMOKE, 32, at, t));
                }
            }
            Phase::Act(Act::Puff(mask), t) => {
                for e in enemies.filter(|&e| mask & 1 << e != 0) {
                    let at = self.body(Fighter::Enemy(e)).center();
                    let _ = effects.push((&FX_SMOKE, 32, at, t));
                }
            }
            Phase::Gather(t) => {
                for e in enemies.filter(|&e| self.enemies[e].ambush) {
                    let at = self.body(Fighter::Enemy(e)).center();
                    let _ = effects.push((&FX_SMOKE, 32, at, t));
                }
            }
            _ => {}
        }
        for (sheet, width, at, t) in effects {
            draw_effect(d, sheet, width, at, t)?;
        }
        // The stone, the shuriken spinning, the petals; a double's trail
        // of embers or glints.
        if let Phase::Act(
            Act::Sweep {
                who,
                reach,
                target,
                hits,
                with,
                ..
            },
            t,
        ) = self.phase
            && let Some(t) = t.checked_sub(with.map_or(0, |(element, _)| lead(element)))
        {
            let course = self.course(who, reach, target, mask(&hits));
            let element = with.map(|(element, _)| element);
            if element.is_some() && reach.line() {
                let (sheet, width, frames) = match element {
                    Some(Spell::Fire) => (&FX_EMBER, 8, 12),
                    _ => (&FX_GLINT, 10, 7),
                };
                for spawned in (1..=t.min(course.cutting())).step_by(2) {
                    let (Some(at), frame) = (course.mover(spawned), (t - spawned) / 2) else {
                        continue;
                    };
                    if frame < frames {
                        draw_effect(d, sheet, width, at + Point::new(0, 4), frame * FX_FRAME)?;
                    }
                }
            }
            let (sheet, width, frame) = match (reach, element) {
                (Reach::Stone, Some(Spell::Ice)) => (&FX_SHARD, 18, t / 2 % 8),
                (Reach::Stone, _) => (&FX_PEBBLE, 16, 1),
                (Reach::Shuriken, _) => (&FX_SHURIKEN, 23, t / 2 % 2),
                _ => (&FX_PETAL, 12, t / 3 % 6),
            };
            let thrown = match reach {
                Reach::Stone | Reach::Shuriken => course.mover(t),
                _ => None,
            };
            for at in thrown.into_iter().chain(course.petals(t)) {
                draw_effect(d, sheet, width, at, frame * FX_FRAME)?;
            }
        }
        // A healing double's shuriken round the party, leaves behind it.
        if let Phase::Act(Act::Wheel { doer, .. }, t) = self.phase {
            let t = i32::from(t);
            for k in (0..=WHEEL_LEAVES).rev() {
                let Some(at) = self.wheel_at(doer, t - 2 * k, party) else {
                    continue;
                };
                let (sheet, width, frame) = match k {
                    0 => (&FX_SHURIKEN, 23, t / 2 % 2),
                    _ => (&FX_PETAL, 12, (t / 3 + k) % 6),
                };
                draw_effect(d, sheet, width, at, frame as u16 * FX_FRAME)?;
            }
        }
        // A status's bubble, up and to the right of the head, out of the
        // numbers' way.
        for (e, enemy) in self.enemies.iter().enumerate() {
            if let (Some(status), true) = (self.status(e), enemy.bubble > 0 && enemy.hp > 0) {
                let at = self.over(Fighter::Enemy(e)) + Point::new(9, -11);
                status.look().1.draw_all(d, at)?;
            }
        }
        // A heart by whoever ate their favorite: beside the head, as
        // whoever stands above would have it over theirs.
        for (m, _) in self.hearts.iter().enumerate().filter(|(_, t)| **t > 0) {
            let at = self.over(Fighter::Party(m)) + Point::new(13, -2);
            EMOTE_HEART.draw_all(d, at)?;
        }
        Ok(())
    }

    /// Damage and healing numbers rising over heads, over everything else
    /// and always on screen: `d` as for [`Battle::draw_world`].
    pub fn draw_numbers<D: DrawTarget<Color = Rgb565>>(&self, d: &mut D) -> Result<(), D::Error> {
        let screen = d.bounding_box();
        for popup in &self.popups {
            let text = popup.text();
            let rise = i32::from((POPUP_TICKS - popup.ticks) / 3);
            let digits = (text.len() as u32 * CHAR.width) as i32;
            let mp = matches!(popup.kind, Number::Mp | Number::MpLost);
            // Room for "OVERKILL" or "SNEAK" over it.
            let word = match popup.kind {
                Number::Overkill => Some((&SMALL_OVERKILL, OVERKILL_WIDTH, OVERKILL_COLOR)),
                Number::Sneak => Some((&SMALL_SNEAK, SNEAK_WIDTH, SNEAK_COLOR)),
                _ => None,
            };
            let over = if word.is_some() { 7 } else { 0 };
            let width = digits + if mp { SMALL_MP_WIDTH } else { 0 };
            let at = popup.at + Point::new(8 - width / 2, -8 - rise);
            // A pixel in from the edges, the shadow a pixel more.
            let (min, max) = (screen.top_left, screen.bottom_right().unwrap_or_default());
            let at = Point::new(
                at.x.clamp(min.x + 1, (max.x - width - 1).max(min.x + 1)),
                at.y.clamp(
                    min.y + 1 + over,
                    (max.y - CHAR.height as i32 - 1).max(min.y + 1),
                ),
            );
            if popup.kind == Number::Card {
                let card = cards::Placed::of(usize::from(popup.value), cards::Side::You);
                cards::draw_face(d, card, popup.at + Point::new(2, -14 - rise), 12)?;
                continue;
            }
            ui::text(d, &text, at + Point::new(1, 1), Rgb565::BLACK)?;
            ui::text(d, &text, at, popup.kind.color())?;
            if mp {
                small(d, at + Point::new(digits + 1, 4), &SMALL_MP, WHITE)?;
            }
            // Over the number, as far in from the edges.
            if let Some((letters, width, color)) = word {
                let x = at.x + digits / 2 - width / 2;
                let x = x.clamp(min.x + 1, (max.x - width - 1).max(min.x + 1));
                small(d, Point::new(x, at.y - over), letters, color)?;
            }
        }
        Ok(())
    }

    /// Windows: turn order, commands and messages.
    pub fn draw_ui<D: DrawTarget<Color = Rgb565>>(
        &self,
        d: &mut D,
        party: &Party,
        inventory: &[u8],
        cards: &cards::Collection,
    ) -> Result<(), D::Error> {
        let size = d.bounding_box().size;
        let line = CHAR.height as i32;

        // Who's next, as a column of tags on the right: the top of each
        // fighter's sprite on blue for the party, red for monsters. The
        // current turn has the cursor; the rest are set in more the longer
        // they come after the one before. Whoever is being chosen as a target
        // lights up, to see when they act.
        // Not once it's won, nor before a first strike is over.
        if self.shows_turns() {
            let order = self.turn_order(party);
            let shown = order.len();
            // Each turn a pixel or more right of the one before: the longer it
            // comes after it, the more. The column grows with them.
            let mut offsets = heapless::Vec::<u32, PREVIEW>::new();
            let mut before = order.first().map_or(0, |&(_, at)| at);
            // Choosing a double: both doing it, at their next turns, a ▶
            // on the left of each, with room for it.
            let partner = self.pending_partner(party);
            let mut x = if partner.is_some() { POINTER } else { 0 };
            for (i, &(_, at)) in order.iter().enumerate() {
                if i > 0 {
                    x += 1 + ((at - before) * (MAX_STEP - 1) / FULL_STEP).min(MAX_STEP - 1);
                }
                before = at;
                let _ = offsets.push(x);
            }
            let column = column_window(size, (x + TAG.width).max(COLUMN_MIN), shown);
            ui::backdrop(d, &column)?;
            // The rest a technique reaches lit less than the one aimed at.
            let (aimed, all) = (self.aimed(party), self.aim(party) == Aim::All);
            let chosen = |fighter: Fighter| match (self.phase, fighter) {
                (Phase::Target { enemy, .. }, Fighter::Enemy(e)) if aimed & 1 << e != 0 => {
                    Some(match e == enemy || all {
                        true => CHOSEN_TAG,
                        false => REACHED_TAG,
                    })
                }
                (Phase::ItemTarget { item, .. }, Fighter::Party(m)) if ITEMS[item].for_all() => {
                    pointed_at(item, party).contains(&m).then_some(CHOSEN_TAG)
                }
                (Phase::ItemTarget { who, .. }, _) => (fighter == who).then_some(CHOSEN_TAG),
                (Phase::SkillTarget { skill, .. }, Fighter::Party(m)) if heals_all(skill) => {
                    (party[m].hp > 0).then_some(CHOSEN_TAG)
                }
                (Phase::SkillTarget { member, .. }, _) => {
                    (fighter == Fighter::Party(member)).then_some(CHOSEN_TAG)
                }
                (Phase::Defend, _) => (fighter == self.turn).then_some(CHOSEN_TAG),
                _ => None,
            };
            let mut marked = 0u8;
            for (i, (&(fighter, _), &indent)) in order.iter().zip(&offsets).enumerate() {
                let y = i as i32 * TAG.height as i32;
                let (sprite, color) = match fighter {
                    Fighter::Party(m) => (
                        Sprite::Character(CHARACTERS[usize::from(party[m].character)].sprite),
                        PARTY_TAG,
                    ),
                    Fighter::Enemy(e) => (self.enemies[e].sprite, ENEMY_TAG),
                };
                let doing = matches!(fighter, Fighter::Party(m) if partner.is_some()
                    && (fighter == self.turn || partner == Some(m)) && i > 0 && marked & 1 << m == 0);
                if let (true, Fighter::Party(m)) = (doing, fighter) {
                    marked |= 1 << m;
                }
                let color = match chosen(fighter) {
                    Some(chosen) => chosen,
                    None if doing => DOING_TAG,
                    None => color,
                };
                let tag = Rectangle::new(column.top_left + Point::new(indent as i32, y), TAG);
                d.fill_solid(&tag, color)?;
                draw_face(d, sprite, tag.top_left)?;
                if i == 0 {
                    // ◀, pointing at the tag.
                    let tip = tag.top_left + Point::new(TAG.width as i32 + 1, 4);
                    for x in 0..3 {
                        let line =
                            Rectangle::new(tip + Point::new(x, -x), Size::new(1, 2 * x as u32 + 1));
                        d.fill_solid(&line, WHITE)?;
                    }
                } else if doing {
                    // ▶ on the left, in the tag's colour, for those doing
                    // the double.
                    let tip = tag.top_left + Point::new(-2, 4);
                    for x in 0..3 {
                        let line = Rectangle::new(
                            tip + Point::new(-x, -x),
                            Size::new(1, 2 * x as u32 + 1),
                        );
                        d.fill_solid(&line, DOING_TAG)?;
                    }
                }
            }
        }

        // Commands or items, or a message, at the bottom left or the top.
        let top = self.panel_top;
        let menu = |entries: usize, width: u32| menu_window(size, entries, width, top);
        match self.phase {
            Phase::Command(cursor) => {
                let member = match self.turn {
                    Fighter::Party(m) => m,
                    Fighter::Enemy(_) => 0,
                };
                let commands = commands(party, member);
                let area = menu(commands.len(), COMMANDS_WIDTH);
                ui::window(d, &area)?;
                for (i, command) in commands.iter().enumerate() {
                    let at = area.top_left + Point::new(10, 4 + i as i32 * line);
                    ui::text(d, command.name(), at, WHITE)?;
                    if i == cursor {
                        ui::cursor(d, at + Point::new(-3, 4), false)?;
                    }
                }
            }
            Phase::Skill(cursor) => self.draw_skills(d, party, cursor)?,
            Phase::SkillTarget { skill, .. } if heals_all(skill) => {
                self.message_box(d, "Everyone", false)?
            }
            Phase::SkillTarget { skill, member } => {
                // Who gets it, and their HP before and after.
                let area = message_window(size, 2, top);
                ui::window(d, &area)?;
                let at = area.top_left + Point::new(5, 4);
                let stats = &party[member];
                ui::text(d, stats.name, at, WHITE)?;
                let caster = match self.turn {
                    Fighter::Party(m) => &party[m],
                    Fighter::Enemy(_) => stats,
                };
                let spells = caster.spells();
                let progress = spells
                    .iter()
                    .find(|&&(s, _)| s == skill)
                    .and_then(|&(_, p)| p);
                let after = match stats.hp {
                    0 => 0,
                    hp => hp
                        .saturating_add(caster.power(skill, progress))
                        .min(stats.max_hp),
                };
                ui::change(d, at + Point::new(0, line), "HP", stats.hp, Some(after))?;
            }
            Phase::Target { .. } if self.aim(party) == Aim::All => {
                self.message_box(d, "All foes", false)?
            }
            Phase::Defend => {
                if let Fighter::Party(m) = self.turn {
                    self.message_box(d, party[m].name, false)?;
                }
            }
            Phase::Scan(e) => self.scan_box(d, e)?,
            // The one pointed at, and how many more are reached.
            Phase::Target { enemy, .. } => {
                let mut text = heapless::String::<24>::new();
                let _ = write!(text, "{}", self.enemies[enemy].def.name);
                if let more @ 1.. = self.aimed(party).count_ones() - 1 {
                    let _ = write!(text, " +{more}");
                }
                self.message_box(d, &text, false)?;
            }
            // The item picker over everything; it's out of the way while
            // choosing who gets the item.
            Phase::Item => {
                if let Some(items) = &self.items {
                    let no_saves = core::array::from_fn(|_| None);
                    let no_cards = cards::Collection::default();
                    items.draw(d, inventory, &no_cards, party, 0, &no_saves)?;
                }
            }
            // Over everything, as from the menu.
            Phase::Redeem(_) => {
                if let (Some(redeeming), Fighter::Party(m)) = (&self.redeeming, self.turn) {
                    let area =
                        Rectangle::new(Point::new(2, 2), size.saturating_sub(Size::new(4, 4)));
                    redeeming.draw(d, &area, cards, party[m].mp)?;
                }
            }
            _ => {}
        }
        // A monster that does something with the item: its name.
        if let Phase::ItemTarget {
            who: Fighter::Enemy(e),
            ..
        } = self.phase
        {
            self.message_box(d, self.enemies[e].def.name, false)?;
        }
        // Who gets the item, and what it would do for them; or for
        // everyone, a line each, or what it does.
        if let Phase::ItemTarget {
            item,
            who: Fighter::Party(member),
        } = self.phase
        {
            let def = &ITEMS[item];
            let rows = match def.effect {
                Effect::Flee => 1,
                _ if def.for_all() => party.len(),
                _ => 2,
            } + usize::from(def.boost.is_some());
            // Where the commands go.
            let area = message_window(size, rows, top);
            ui::window(d, &area)?;
            let at = area.top_left + Point::new(5, 4);
            if def.effect == Effect::Flee {
                ui::text(d, def.name, at, WHITE)?;
            } else if def.for_all() {
                // A face and the HP before and after, a line each.
                for (i, stats) in party.iter().enumerate() {
                    let at = at + Point::new(0, i as i32 * line);
                    let sprite = CHARACTERS[usize::from(stats.character)].sprite;
                    draw_face(d, Sprite::Character(sprite), at)?;
                    if let Some((_, now, after)) = stats.effect_of(item) {
                        let change = at + Point::new(TAG.width as i32 + 4, 0);
                        ui::change(d, change, "", now, Some(after))?;
                    }
                }
            } else if let Some(stats) = party.get(member) {
                ui::text(d, stats.name, at, WHITE)?;
                if let Some((label, now, after)) = stats.effect_of(item) {
                    ui::change(d, at + Point::new(0, line), label, now, Some(after))?;
                }
            }
            // And the boost: its icon and name, in its ring's colour, on the
            // last line.
            if let Some(boost) = def.boost {
                let last = at + Point::new(0, (rows as i32 - 1) * line);
                boost
                    .icon()
                    .draw_fit(d, last + Point::new(0, -1), Size::new(12, 12))?;
                ui::text(
                    d,
                    boost.name(),
                    last + Point::new(15, 0),
                    boost_color(boost),
                )?;
            }
        }
        let game_over = self.phase == Phase::Lost && !self.sparring;
        if game_over {
            let area = Rectangle::new(
                Point::new(10, size.height as i32 / 2 - 16),
                Size::new(size.width.saturating_sub(20), 2 * line as u32 + 12),
            );
            ui::window(d, &area)?;
            let center = |text: &str, y: i32| {
                let width = (text.len() as u32 * CHAR.width) as i32;
                Point::new(area.top_left.x + (area.size.width as i32 - width) / 2, y)
            };
            ui::text(
                d,
                "GAME OVER",
                center("GAME OVER", area.top_left.y + 5),
                WHITE,
            )?;
            ui::text(
                d,
                "A: try again",
                center("A: try again", area.top_left.y + 5 + line + 2),
                GREY,
            )?;
        }
        if !self.message.is_empty() && !game_over && !matches!(self.phase, Phase::Won(_)) {
            self.message_box(d, &self.message, false)?;
        }
        // A monster using an item: its icon and name, centred where
        // messages go; whose turn it is shows in the column.
        let using = match self.phase {
            Phase::Act(
                Act::Spell {
                    who: Fighter::Enemy(_),
                    scroll: Some(item),
                    ..
                },
                _,
            ) => Some(item),
            Phase::Act(..) => self.using,
            _ => None,
        };
        if let Some(item) = using {
            let area = message_window(size, 1, self.panel_top);
            ui::window(d, &area)?;
            let (icon, max) = (ITEMS[item].icon, Size::new(12, 12));
            let fit = icon.fit_size(max);
            let name = ITEMS[item].name;
            let width = 14 + name.len() as i32 * CHAR.width as i32;
            let at = Point::new(area.center().x - width / 2, area.top_left.y + 4);
            let middle = Point::new((12 - fit.width as i32) / 2, (line - fit.height as i32) / 2);
            icon.draw_fit(d, at + middle, max)?;
            ui::text(d, name, at + Point::new(14, 0), WHITE)?;
        }
        Ok(())
    }

    /// A message where the menu goes, in up to two lines; `wide` as wide
    /// as the screen, without the turns beside it.
    fn message_box<D: DrawTarget<Color = Rgb565>>(
        &self,
        d: &mut D,
        text: &str,
        wide: bool,
    ) -> Result<(), D::Error> {
        let size = d.bounding_box().size;
        let top = self.panel_top;
        let window = |rows, height| {
            let mut area = message_window(size, rows, top);
            area.size.height = rows as u32 * height + 8;
            area.top_left.y = edge(size, area.size.height, top);
            if wide {
                area.size.width = size.width - 2 * area.top_left.x as u32;
            }
            area
        };
        let width = window(1, CHAR.height).size.width.saturating_sub(10);
        // With icons, rows as tall as they are, broken where it fits.
        let (lines, height) = if text.chars().any(|c| icon_of(c).is_some()) {
            let fits = text
                .match_indices(' ')
                .map(|(i, _)| i)
                .take_while(|&i| rich_width(&text[..i]) <= width)
                .last();
            match fits.filter(|_| rich_width(text) > width) {
                Some(i) => ([Some(&text[..i]), Some(&text[i + 1..])], ICON.height),
                None => ([Some(text), None], ICON.height),
            }
        } else {
            let columns = (width / CHAR.width).max(1) as usize;
            let mut wrapped = lines(text, columns);
            let (first, second, more) = (wrapped.next(), wrapped.next(), wrapped.next().is_some());
            // What doesn't fit in two lines scrolls by on the second.
            let second = second.map(|line| match more {
                true => &text[line.as_ptr() as usize - text.as_ptr() as usize..],
                false => line,
            });
            ([first, second], CHAR.height)
        };
        let area = window(lines.iter().flatten().count().max(1), height);
        ui::window(d, &area)?;
        for (i, line) in lines.into_iter().flatten().enumerate() {
            let start = area.top_left + Point::new(5, 4 + i as i32 * height as i32);
            let offset = ui::marquee_offset(rich_width(line), width, self.tick.into());
            let mut row = d.clipped(&Rectangle::new(start, Size::new(width, height)));
            draw_rich(&mut row, line, start - Point::new(offset, 0), height)?;
        }
        Ok(())
    }
}

impl Battle {
    /// What Scan sees in monster `e`: its HP, its element, what it has,
    /// and what's said of it, in a window as wide as the screen.
    fn scan_box<D: DrawTarget<Color = Rgb565>>(&self, d: &mut D, e: usize) -> Result<(), D::Error> {
        let enemy = &self.enemies[e];
        let def = enemy.def;
        let mut text: heapless::Vec<heapless::String<96>, 6> = heapless::Vec::new();
        let mut line = heapless::String::new();
        let _ = write!(line, "{} HP {}/{}", def.name, enemy.hp, enemy.max_hp);
        let _ = text.push(line);
        if let Some((affinity, spell)) = def.element {
            let mut line = heapless::String::new();
            let _ = match affinity {
                Affinity::Immune => write!(line, "Immune to {}", spell.name()),
                Affinity::Absorb => write!(line, "Absorbs {}", spell.name()),
            };
            let _ = text.push(line);
        }
        // What it has to steal, or else what it drops.
        let mut has = heapless::String::<96>::new();
        let drops = def.ops.iter().filter_map(|op| match *op {
            Op::Drop { item, .. } => Some(item),
            _ => None,
        });
        let items: heapless::Vec<u16, 8> = match enemy.steals.is_empty() {
            false => enemy.steals.iter().map(|&(item, _)| item).collect(),
            true => drops.take(8).collect(),
        };
        for (n, &item) in items.iter().enumerate() {
            let _ = write!(
                has,
                "{}{}",
                if n > 0 { ", " } else { "Has: " },
                ITEMS[usize::from(item)].name
            );
        }
        if !has.is_empty() {
            let _ = text.push(has);
        }
        let size = d.bounding_box().size;
        let mut area = message_window(size, 4, self.panel_top);
        area.size.width = size.width - 2 * area.top_left.x as u32;
        let columns = ((area.size.width - 10) / CHAR.width).max(1) as usize;
        for about in lines(def.about, columns) {
            let mut line = heapless::String::new();
            let _ = line.push_str(about);
            let _ = text.push(line);
        }
        area.size.height = text.len() as u32 * CHAR.height + 8;
        area.top_left.y = edge(size, area.size.height, self.panel_top);
        ui::window(d, &area)?;
        // What doesn't fit scrolls by.
        let width = area.size.width - 10;
        for (i, line) in text.iter().enumerate() {
            let start = area.top_left + Point::new(5, 4 + i as i32 * CHAR.height as i32);
            let offset = ui::marquee_offset(rich_width(line), width, self.tick.into());
            let mut row = d.clipped(&Rectangle::new(start, Size::new(width, CHAR.height)));
            draw_rich(&mut row, line, start - Point::new(offset, 0), CHAR.height)?;
        }
        Ok(())
    }
}

/// How a spell plays: its effect, `frames` frames `width` wide, and its
/// sound.
pub(crate) struct SpellLook {
    pub sheet: &'static Sheet,
    pub width: u32,
    frames: u16,
    pub sound: Sfx,
}

pub(crate) fn spell_look(spell: Spell) -> SpellLook {
    let (sheet, width, frames, sound) = match spell {
        Spell::Fire => (&FX_FIRE, 25, 8, Sfx::Fire),
        Spell::Ice => (&FX_ICE, 32, 9, Sfx::Ice),
        Spell::Thunder => (&FX_THUNDER, 20, 8, Sfx::Thunder),
        Spell::Rock => (&FX_ROCK, 45, 12, Sfx::Rock),
    };
    SpellLook {
        sheet,
        width,
        frames,
        sound,
    }
}

/// Frame `t / FX_FRAME` of an effect `sheet` of `width`-wide frames,
/// centred on `at`; nothing once it's over.
pub fn draw_effect<D: DrawTarget<Color = Rgb565>>(
    d: &mut D,
    sheet: &Sheet,
    width: u32,
    at: Point,
    t: u16,
) -> Result<(), D::Error> {
    let frame = i32::from(t / FX_FRAME);
    let size = Size::new(width, sheet.size().height);
    if frame < (sheet.size().width / width) as i32 {
        let src = Rectangle::new(Point::new(frame * width as i32, 0), size);
        let half = Point::new(size.width as i32 / 2, size.height as i32 / 2);
        sheet.draw(d, src, at - half)?;
    }
    Ok(())
}

/// Where the windows are on a screen of `size`: fighters standing there
/// would be hidden. Of messages, which come and go
/// at the top, only the first line counts.
pub fn windows(size: Size, top: bool) -> [Rectangle; 3] {
    [
        column_window(size, COLUMN_MAX, PREVIEW),
        menu_window(size, ALL_COMMANDS.len(), COMMANDS_WIDTH, top),
        message_window(size, 1, top),
    ]
}

/// The turn order column, `width` wide with `shown` turns, at the top right.
fn column_window(size: Size, width: u32, shown: usize) -> Rectangle {
    Rectangle::new(
        Point::new(size.width as i32 - width as i32 - 2, 2),
        Size::new(width, TAG.height * shown.max(1) as u32),
    )
}

/// The turn order column's width: at least a tag, a pixel, the cursor (3
/// pixels) and a pixel after it; at most with every later turn `MAX_STEP`
/// right of the one before.
const COLUMN_MIN: u32 = TAG.width + 5;
const COLUMN_MAX: u32 = TAG.width + (PREVIEW as u32 - 1) * MAX_STEP;
/// A fighter's tag in the turn order: a face.
const TAG: Size = Size::new(16, 10);
/// How far right of the one before a turn is at most, in pixels, and how
/// long after it it comes for that: as long as a turn takes at speed 6.
const MAX_STEP: u32 = 3;
const FULL_STEP: u32 = TURN / 6;
const PARTY_TAG: Rgb565 = Rgb565::new(8, 26, 28);
const ENEMY_TAG: Rgb565 = Rgb565::new(20, 10, 6);
const CHOSEN_TAG: Rgb565 = Rgb565::new(28, 52, 8);
const REACHED_TAG: Rgb565 = Rgb565::new(16, 30, 4);
/// Room on the left of the turns for a ▶ by those doing a double.
const POINTER: u32 = 4;
const DOING_TAG: Rgb565 = Rgb565::new(10, 46, 31);
/// A health bar between a half and a quarter full.
const YELLOW: Rgb565 = Rgb565::new(31, 52, 0);

/// Commands or items, `entries` lines, at the bottom left, or the top.
fn menu_window(size: Size, entries: usize, width: u32, top: bool) -> Rectangle {
    let height = entries as u32 * CHAR.height + 8;
    Rectangle::new(
        Point::new(2, edge(size, height, top)),
        Size::new(width, height),
    )
}

/// Where a window `height` tall starts, against the top or the bottom.
fn edge(size: Size, height: u32, top: bool) -> i32 {
    if top {
        2
    } else {
        size.height as i32 - height as i32 - 2
    }
}

/// Small letters, 5 high, `#` for a pixel, with their top left at `at`, in
/// `color` with a shadow.
fn small<D: DrawTarget<Color = Rgb565>>(
    d: &mut D,
    at: Point,
    letters: &[&str; 5],
    color: Rgb565,
) -> Result<(), D::Error> {
    for (shadow, color) in [(Point::new(1, 1), Rgb565::BLACK), (Point::zero(), color)] {
        for (y, row) in letters.iter().enumerate() {
            for (x, _) in row.bytes().enumerate().filter(|&(_, c)| c == b'#') {
                Pixel(at + shadow + Point::new(x as i32, y as i32), color).draw(d)?;
            }
        }
    }
    Ok(())
}

/// A small "MP", after a number of MP.
const SMALL_MP: [&str; 5] = [
    "#...#.###",
    "##.##.#.#",
    "#.#.#.###",
    "#...#.#..",
    "#...#.#..",
];

/// Room for [`SMALL_MP`] after a number, a pixel apart.
const SMALL_MP_WIDTH: i32 = 10;

/// A small "OVERKILL", over an overkill's damage, [`OVERKILL_WIDTH`] wide.
const SMALL_OVERKILL: [&str; 5] = [
    "###.#.#.###.##..#.#.###.#...#..",
    "#.#.#.#.#...#.#.#.#..#..#...#..",
    "#.#.#.#.##..##..##...#..#...#..",
    "#.#.#.#.#...#.#.#.#..#..#...#..",
    "###..#..###.#.#.#.#.###.###.###",
];
const OVERKILL_WIDTH: i32 = 31;
const OVERKILL_COLOR: Rgb565 = Rgb565::new(31, 40, 4);

/// A small "SNEAK", over a first strike's damage, [`SNEAK_WIDTH`] wide.
const SMALL_SNEAK: [&str; 5] = [
    "###.#..#.###..#..#.#",
    "#...##.#.#...#.#.#.#",
    "###.#.##.##..###.##.",
    "..#.#..#.#...#.#.#.#",
    "###.#..#.###.#.#.#.#",
];
const SNEAK_WIDTH: i32 = 20;
const SNEAK_COLOR: Rgb565 = Rgb565::new(12, 52, 31);

/// What an overkill counts for, AP or HP towards mastering.
fn overkill_bonus(n: u32) -> u32 {
    n * OVERKILL_BONUS / 100
}

/// What a party member is aiming at: one monster, all of them, or as far
/// as a technique done by party member `.0` reaches.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Aim {
    One,
    All,
    Reach(usize, Reach),
}

/// The monsters (a bit mask) a sweep's `hits` reach.
fn mask(hits: &[u16; MAX_ENEMIES]) -> u8 {
    (0..MAX_ENEMIES)
        .filter(|&e| hits[e] > 0)
        .fold(0, |mask, e| mask | 1 << e)
}

/// Whether `item` is one that hits every monster at once.
fn blasts(item: Option<usize>) -> bool {
    item.is_some_and(|item| matches!(ITEMS[item].effect, Effect::Blast(_)))
}

/// How the party strikes first, having sneaked up on a monster: the
/// leader's Attack, or a skill of anyone's.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Strike {
    Attack,
    Skill { member: usize, skill: usize },
}

/// A line of what winning brought, icons in it as characters, see
/// [`icon_char`].
pub type Line = heapless::String<80>;

/// Ticks the party cheers once it's won, before it's over.
const WIN_POSE: usize = crate::TICKS_PER_SECOND as usize;

/// The most an icon takes in a message: in the item list's size.
const ICON: Size = Size::new(16, 16);
/// Where icons' characters start in a message, see [`icon_char`]: an
/// item's, then the card's.
const ITEM_GLYPHS: u32 = 0xE000;
const CARD_GLYPH: char = '\u{F000}';

/// A character standing for `gain`'s icon in a message.
fn icon_char(gain: Gain) -> char {
    match gain {
        Gain::Item(item) => char::from_u32(ITEM_GLYPHS + item as u32).unwrap_or(' '),
        Gain::Card(_) | Gain::Cards => CARD_GLYPH,
    }
}

/// The icon a character in a message stands for, see [`icon_char`].
fn icon_of(c: char) -> Option<&'static Sheet> {
    match c {
        CARD_GLYPH => Some(&crate::assets::CARD_ICON),
        _ => ITEMS
            .get((c as u32).checked_sub(ITEM_GLYPHS)? as usize)
            .map(|item| item.icon),
    }
}

/// How wide a message's character is drawn: a $ as a coin, an icon's
/// character as the icon and a gap.
fn glyph_width(c: char) -> u32 {
    match (c, icon_of(c)) {
        ('$', _) => GOLD.size().width + 1,
        (_, Some(icon)) => icon.fit_size(ICON).width + 2,
        _ => CHAR.width,
    }
}

/// Whether a message has icons in it, so rows as tall as them.
pub(crate) fn has_icons(text: &str) -> bool {
    text.chars().any(|c| icon_of(c).is_some())
}

pub(crate) fn rich_width(text: &str) -> u32 {
    text.chars().map(glyph_width).sum()
}

/// Draws a message's `text` from `at`, in a row `height` high, everything
/// in its middle: a $ as a coin, an icon's character as the icon.
pub(crate) fn draw_rich<D: DrawTarget<Color = Rgb565>>(
    d: &mut D,
    text: &str,
    at: Point,
    height: u32,
) -> Result<(), D::Error> {
    let middle = |h: u32| (height as i32 - h as i32) / 2;
    let mut x = at.x;
    let mut rest = text;
    while !rest.is_empty() {
        let special = rest.find(|c| c == '$' || icon_of(c).is_some());
        let (plain, after) = rest.split_at(special.unwrap_or(rest.len()));
        ui::text(d, plain, Point::new(x, at.y + middle(CHAR.height)), WHITE)?;
        x += plain.len() as i32 * CHAR.width as i32;
        let Some(c) = after.chars().next() else {
            break;
        };
        match icon_of(c) {
            Some(icon) => {
                let fit = icon.fit_size(ICON);
                icon.draw_fit(d, Point::new(x, at.y + middle(fit.height)), ICON)?;
            }
            // A coin, on the text's baseline.
            None => GOLD.draw_all(d, Point::new(x, at.y + middle(CHAR.height) + 2))?,
        }
        x += glyph_width(c) as i32;
        rest = &after[c.len_utf8()..];
    }
    Ok(())
}

/// A message of `rows` lines at the bottom, or at the top left of the turn
/// order.
fn message_window(size: Size, rows: usize, top: bool) -> Rectangle {
    let height = rows as u32 * CHAR.height + 8;
    // At the top, beside the turn order column; at the bottom, out of its
    // way, the whole width.
    let width = match top {
        true => size.width.saturating_sub(COLUMN_MAX + 6),
        false => size.width.saturating_sub(4),
    };
    Rectangle::new(
        Point::new(2, edge(size, height, top)),
        Size::new(width, height),
    )
}

/// Party members an item for everyone points at, those standing; none for
/// an item for one.
fn pointed_at(item: usize, party: &Party) -> heapless::Vec<usize, MAX_PARTY> {
    let all = ITEMS[item].for_all();
    (0..party.len())
        .filter(|&m| all && party[m].hp > 0)
        .collect()
}

/// The face of `sprite`, `TAG` big at `at`: the middle of its first frame,
/// from a quarter of the way down what's drawn in it, edge to edge.
fn draw_face<D: DrawTarget<Color = Rgb565>>(
    d: &mut D,
    sprite: Sprite,
    at: Point,
) -> Result<(), D::Error> {
    if let Sprite::Character(sheet) | Sprite::Big(sheet) = sprite {
        let size = sprite.size() as i32;
        let frame = Rectangle::new(Point::zero(), Size::new(size as u32, size as u32));
        let top = sheet.top(frame);
        let face = Point::new(size / 2 - 8, top + (size - top) / 4);
        sheet.draw(d, Rectangle::new(face, TAG), at)?;
    }
    Ok(())
}
