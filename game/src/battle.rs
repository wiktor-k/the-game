//! Battles. Touching a monster starts one on the spot, like in Chrono
//! Trigger: the monsters stay where they are, the party lines up next to the
//! player. Turns come in an order set by speed, like in Final Fantasy X; a
//! column on the right shows who's next.

pub use defs::{Affinity, Pose, Status};
use defs::{Habit, Ways};

mod call;
mod casts;
mod draw;
mod foes;
mod forage;
mod gauges;
mod itself;
mod lands;
mod limit;
mod looks;
mod mime;
mod orders;
#[cfg(test)]
mod probes;
mod reading;
pub(crate) mod spoils;
mod statuses;
mod timing;
mod turns;

pub use draw::windows;
use itself::{PENDING, Pending};
use mime::Did;
use reading::{Doing, Scroll};
use spoils::overkill_bonus;
#[cfg(test)]
pub(crate) use spoils::steal_practice;
pub use timing::Found;

use core::{fmt::Write, ops::Range};

use embedded_graphics::{pixelcolor::Rgb565, prelude::*, primitives::Rectangle};

use crate::{
    Buttons,
    actor::{Dir, Sprite},
    anim::{Beat, Fx, Part, Play},
    assets::{
        ANIM_APPEAR, ANIM_BELL, ANIM_BLAST, ANIM_BOOST, ANIM_BOUNCE, ANIM_CALL, ANIM_CHARGE,
        ANIM_FIST, ANIM_HEAL, ANIM_LIMIT, ANIM_REFLECT, ANIM_REVIVE, ANIM_RISE, ANIM_SLASH,
        ANIM_STARE, ANIM_STEAL, ANIM_STEP, ANIM_VANISH, BELL, CARD_COUNT, CARDS, CHARACTERS,
        CONSUMABLES, DIZZY, EMOTE_BURN, EMOTE_HEART, EMOTE_POISON, EMOTE_SHOCK, EMOTE_SLOW,
        EMOTE_STUN, EMOTES, FX_SMOKE, ITEM_COUNT, ITEMS, MONSTERS, PAN_FLUTE, SCROLL_ANIMS,
        SFX_ALL, SKILL_COUNT, SLEEPY, SONGS, SPELL_ANIMS, Sfx, Sheet,
    },
    cards, case,
    dialogue::lines,
    flute::{self, SongEffect},
    items::{
        self, Boost, Effect, Gain, MAX_PARTY, Message, Party, Passive, SLOTS, Slot, Spell, Stat,
        Stats, boost_icon,
    },
    menu::{Action, Menu, Scrolled},
    npc::{Aim as Aimed, Npc, Num, Offered, Op},
    skills::{
        self, Duet, Kind, MAX_SLOTS, MOST_OWN, MOST_SPELLS, Name, Price, Progress, Reach, Spread,
        at_all, heals,
    },
    sweep::{self, Course},
    ui::{self, After, CHAR, GREY, WHITE},
    weather::Wash,
};

/// A kind of monster, from `monsters.lisp`.
pub struct MonsterDef {
    pub name: &'static str,
    /// What Scan says of it, if anything.
    pub about: &'static str,
    pub hp: u16,
    /// The most MP it has, for its skills: all of it met; called, as much of
    /// it as its card's level gives.
    pub mp: u16,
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
    /// No running from a boss, striking it first, or taking its card.
    pub boss: bool,
    /// No status sticks to it, nor does a weapon kill it outright, met or
    /// called.
    pub no_status: bool,
    /// What it makes of an element; its opposite does it more harm.
    pub element: Option<(Affinity, Spell)>,
    /// How at home it is in each element called, and leaf magic, as in
    /// `Stats::affinity`, if not by what it casts and its own element.
    pub affinity: Option<[i8; 5]>,
    /// What its strikes leave on whoever they hurt, so many in a hundred.
    pub inflicts: Option<(Status, u8)>,
    /// How often its strikes are on time, in a hundred, landing harder as
    /// the party's do with A, see `battle/timing.rs`.
    pub timed: u8,
    /// How it looks as a rare kind come instead of a usual one.
    pub sprite: Sprite,
    /// A boss's frames of being hit, as tall as its sprite's, played
    /// instead of blinking when it's hit, see [`Look::act`].
    pub flinch: Option<&'static Sheet>,
    /// A boss's frames of raising what it strikes with, the last kept up
    /// while it holds a blow back, and of striking.
    pub raise: Option<&'static Sheet>,
    pub strike: Option<&'static Sheet>,
    /// How it strikes, bites to drain and saps, see `anims.lisp`.
    pub anim: usize,
    pub drain_anim: usize,
    pub sap_anim: usize,
    /// A rare kind (index into `MONSTERS`) one of these on a map is now and
    /// then instead, chance in a hundred.
    pub rare: Option<(u16, u8)>,
    /// The monsters (indices into `MONSTERS`) that come with it into battle as
    /// its points, and whether each is `secret`, see `Enemy::of`.
    pub points: &'static [(u16, bool)],
    /// What it does with items given it, `(on item id …)`: the item and
    /// where its section starts in `ops`.
    pub items: &'static [(u16, u16)],
    /// What can be stolen from it at the start of a battle: items and
    /// chances in a hundred, rarest first.
    pub steals: &'static [(u16, u8)],
    /// Its card, for Card: the one it may drop, an index into `CARDS`.
    pub card: Option<u16>,
    /// The skills its script uses, indices into `SKILLS`: what it knows
    /// called.
    pub skills: &'static [u16],
    /// Its script, and where its sections start: deciding its turn, what
    /// it does when attacked, and as it falls.
    pub ops: &'static [Op],
    pub turn: Option<u16>,
    pub attacked: Option<u16>,
    /// Instead of `attacked`: when a plain strike lands, `(on hit …)`, and
    /// when anything of an element does, `(on element fire …)`, by [`Spell`].
    pub hit: Option<u16>,
    pub elements: [Option<u16>; 4],
    /// At once whenever any blow hurts it, `(on hurt …)`: no actions.
    pub hurt: Option<u16>,
    pub dead: Option<u16>,
}

impl MonsterDef {
    /// Its frames of `act`, if it's a boss with those.
    pub fn frames(&self, act: Act) -> Option<&'static Sheet> {
        match act {
            Act::Flinch => self.flinch,
            Act::Raise => self.raise,
            Act::Strike => self.strike,
        }
    }

    /// Which of its frames of `act` shows `since` it began, the last once
    /// they've played; none if it has none.
    fn act(&self, act: Act, since: u16) -> Option<(Act, u32)> {
        let size = self.frames(act)?.size();
        let last = (size.width / size.height.max(1)).saturating_sub(1);
        Some((act, u32::from(since / ACT_FRAME).min(last)))
    }

    /// The element of its plain attacks, met or called: what it feeds on.
    fn strikes_in(&self) -> Option<Spell> {
        match self.element {
            Some((Affinity::Absorb, spell)) => Some(spell),
            _ => None,
        }
    }

    /// How it uses `skill`: its own way to sap, drain or strike, or
    /// everyone's.
    pub fn skill_anim(&self, skill: usize) -> usize {
        match skills::def(skill).kind {
            Kind::Sap(_) => self.sap_anim,
            Kind::Drain(_) => self.drain_anim,
            Kind::Scan => self.anim,
            Kind::Charge { .. } => skills::def(skill).anim.unwrap_or(self.anim),
            _ => skills::def(skill).anim.unwrap_or(ANIM_SLASH),
        }
    }
}

/// The kind of monster numbered `n`, in `MONSTERS`; tests' own after them.
pub fn kind_of(n: u16) -> &'static MonsterDef {
    #[cfg(test)]
    if let Some(n) = usize::from(n).checked_sub(MONSTERS.len()) {
        return &crate::fixtures::TEST_MONSTERS[n];
    }
    &MONSTERS[usize::from(n)]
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
    /// Turning into a monster, keeping its share of HP unless `full`.
    Become(u16, bool),
    /// Another monster beside it.
    Summon(u16),
    /// Another of its kind beside it, each with half its HP unless `full`.
    Split(bool),
    /// Using an item on its side: food, or a revive.
    Eat(usize),
    /// A strike, so many in a hundred of its attack.
    Attack(u16),
    /// A skill, by number, see [`Battle::use_skill`].
    Skill(usize),
    /// Bracing itself: twice the defense till its next turn.
    Defend,
    /// This item for good, from the bag or off whoever wears it.
    Snatch(u16),
    /// Using a scroll, an item: its spell.
    Cast(usize),
    /// Healing a hurt one of its side by so much, or all of them.
    Heal(u16),
    HealAll(u16),
    /// Running away: gone, leaving nothing.
    Flee,
    /// Leaving in a puff of smoke, beaten as if fallen.
    Retreat,
    /// Ending the battle, nobody winning.
    End,
    /// The party's HP and MP all back, the fallen on their feet.
    Restore,
}

/// A blow held back, of skill `skill`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Held {
    skill: usize,
    /// In a hundred of their attack.
    power: u16,
    /// Whom it's for, by number on the other side; none, anyone.
    at: Option<usize>,
}

/// Most items a monster has to steal, or has stolen.
const MAX_STEALS: usize = 8;

/// Most ops a monster's script runs to decide, against loops that never
/// do.
const MAX_STEPS: usize = 256;

/// Most monsters in one battle.
pub const MAX_ENEMIES: usize = 4;
/// Everyone in it, the party first: see [`Battle::slot`].
const FIGHTERS: usize = MAX_PARTY + MAX_ENEMIES;
/// Monsters this close (in pixels) to the one touched join the battle.
pub const JOIN_DISTANCE: i32 = 48;
/// A turn takes `TURN / speed` of battle time.
const TURN: u32 = 1200;
/// Ranks, as in Final Fantasy X: how long until a fighter's next turn
/// after what they do, in thirds of their usual wait. An attack and most
/// spells are normal, defending and items quick; a spell may say
/// otherwise in `skills.lisp`, up to 8.
const NORMAL_RANK: u32 = defs::NORMAL_RANK as u32;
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
/// Ticks each of a boss's frames of being hit, say, shows, as the pack's
/// preview plays them (a tenth of a second).
const ACT_FRAME: u16 = 6;
/// Someone coming back blinks this long.
pub(crate) const BLINK: u16 = 12;

/// How long a status bubble shows: when it sticks, and on each turn.
const BUBBLE_TICKS: u16 = 60;
/// How long the ring of a status is on, then off.
const RING_BLINK: u16 = 10;
/// The ring around one of the party behind a Mirror.
const MIRROR_RING: Rgb565 = Rgb565::new(31, 63, 31);
/// The ring around the party while a Second Wind blows.
const WIND_RING: Rgb565 = Rgb565::new(18, 54, 12);
/// How often a spell off a Mirror bounces on, at most.
const BOUNCES: u8 = 4;
/// The ring around someone holding a blow back.
const HELD_RING: Rgb565 = Rgb565::new(31, 44, 2);
/// The ring around someone a monster stares at.
const STARED_RING: Rgb565 = Rgb565::new(31, 14, 6);
/// How hard the blow after a monster's stare is, in a hundred of its attack.
const STARE: u16 = 200;
/// What casting a Mirror teaches of it.
const MIRROR_PRACTICE: u16 = 20;
/// How many more of the eater's turns a dish's boost lasts, or a spell's.
pub(crate) const BOOST_TURNS: u8 = 3;
/// How many times nonsense of two spells hits someone.
const WILD: u8 = 4;
/// Added chance in a hundred of a critical hit with Focus.
const FOCUS_CRITICAL: u32 = 30;
/// Ticks between an action's end and the next turn.
const AFTER: u16 = 12;
/// How far before whoever's struck at the one covering them stands, in
/// pixels, and how many ticks it takes to get there.
const STEP_IN: i32 = 16;
const STEP_IN_TICKS: u16 = 6;
/// How long the party runs back the way it came after getting away.
pub(crate) const FLEE_TICKS: u16 = 16;
/// How long a battle a monster ended takes to be over, after what it said.
const ENDING_TICKS: u16 = 60;
/// Skills or items shown at once in the battle's lists, and how tall a
/// skill's row is.
const ROWS: usize = 3;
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

/// Chance in a hundred that a spell hurting someone leaves its status;
/// more if one of the party has mastered it.
pub const STATUS_CHANCE: u32 = 20;
pub const STATUS_CHANCE_MASTERED: u32 = 40;

/// Chance in a hundred that a song puts a monster to sleep, halved for each
/// time it has already dozed off in this battle: no keeping it asleep.
const LULL_CHANCE: u32 = 60;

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
    /// Its MP, out of its kind's.
    mp: u16,
    /// Top-left corner of its sprite on the map.
    at: Point,
    /// Where it walked from when the battle started.
    from: Point,
    /// Sprang from an ambush: appears in a puff of smoke.
    ambush: bool,
    /// How it looks: its NPC's sprite, which may not be its kind's.
    sprite: Sprite,
    /// What that covers, see [`Sprite::body`].
    body: Rectangle,
    /// Its turns since the others fell, for `revive`.
    alone: u8,
    /// What its script has over its head, one of `EMOTES`, till its next
    /// turn.
    emote: Option<u8>,
    /// Ran away: nothing for beating it.
    fled: bool,
    /// Gone in a puff of smoke, beaten as if fallen, see [`Deed::Retreat`].
    retreated: bool,
    /// Its own turns left of a Mirror, the party's spells coming back.
    mirror: u8,
    /// How many times a song has put it to sleep.
    lulled: u8,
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
    flags: u16,
    /// The elements that hit it and that it hasn't answered yet, a bit
    /// each, by [`Spell`], see [`Battle::touch`].
    touched: u8,
    /// The last of the party to attack it, and to give it an item.
    last: Option<u8>,
    giver: Option<u8>,
    /// Turned into its card: no AP, gold or drops.
    captured: bool,
    /// Its turns so far, `(turn)` in its script.
    turns: u16,
    /// A point, `(point id)`: which monster's. Struck like any, but it never
    /// takes a turn, needn't be beaten to win, and goes when that one does.
    of: Option<usize>,
    /// A point there only through Scan★, `(point id secret)`.
    secret: bool,
    /// What it offers the party to do, `(offer …)`: one for each of them, and
    /// one for anyone, at most.
    offers: heapless::Vec<Offer, { MAX_PARTY + 1 }>,
    /// The damage of the last blow that landed on it, `(damage)`.
    hit: u16,
}

/// Something a monster's script has the party able to do for now, by Left, for
/// the turn: `(offer "WORD" who target …)`.
#[derive(Clone, Copy, Debug)]
struct Offer {
    word: &'static str,
    /// Which of the characters can; anyone, if none.
    who: Option<u16>,
    at: Offered,
    /// What it does then, and where that starts: whatever it's turned into
    /// since.
    ops: &'static [Op],
    start: u16,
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
            mp: def.mp,
            at,
            from: at,
            ambush: false,
            alone: 0,
            sprite: body.actor.sprite,
            body: body.actor.sprite.body(),
            emote: None,
            fled: false,
            retreated: false,
            mirror: 0,
            lulled: 0,
            steals: def.steals.iter().copied().take(MAX_STEALS).collect(),
            stolen: heapless::Vec::new(),
            overkilled: false,
            touched: 0,
            down: false,
            flags: 0,
            turns: 0,
            last: None,
            giver: None,
            captured: false,
            of: None,
            secret: false,
            offers: heapless::Vec::new(),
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
    /// A point of whoever's it is: its kind, an index into `MONSTERS`, and
    /// whether it's secret, see [`Enemy::of`].
    pub point: Option<(u16, bool)>,
}

struct Popup {
    /// Above whose head, in map pixels.
    at: Point,
    value: u16,
    kind: Number,
    ticks: u16,
    /// Moved up out of the way of a newer one, in pixels.
    up: i32,
    /// Moved right, beside the one it adds to.
    right: i32,
}

impl Popup {
    /// How far up it is by now.
    fn rise(&self) -> i32 {
        i32::from((POPUP_TICKS - self.ticks) / 3) + self.up
    }

    /// From where to where it is, from the middle of whoever it's over.
    fn span(&self) -> Range<i32> {
        let mp = matches!(self.kind, Number::Mp | Number::MpLost);
        let digits = self.text().len() as i32 * CHAR.width as i32;
        let width = digits + if mp { SMALL_MP_WIDTH } else { 0 };
        let start = match self.right {
            0 => -width / 2,
            right => right + 1,
        };
        start..start + width
    }

    fn text(&self) -> heapless::String<6> {
        let mut text = heapless::String::new();
        let _ = match self.kind {
            Number::Miss => write!(text, "Miss"),
            Number::Death => write!(text, "Death"),
            Number::Card => Ok(()),
            Number::Timed => write!(text, "+{}", self.value),
            Number::Parried => write!(text, "-{}", self.value),
            _ => write!(text, "{}", self.value),
        };
        text
    }
}

/// What a number rising over a head is, by its colour, as in Chrono
/// Trigger: damage white, HP back green, MP back blue; MP with a small
/// "MP" after it, as in Final Fantasy X, white if taken; an overkill's
/// damage with a small "OVERKILL" over it, a first strike's with "SNEAK";
/// what being on time adds, or a parry takes off, golden, beside the rest,
/// over a star.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Number {
    Damage,
    Overkill,
    Sneak,
    /// An element that did nothing to them, less, or twice or three times
    /// over.
    Immune,
    Resist,
    Weak,
    /// What a blow on time adds, and what a parry takes off one.
    Timed,
    Parried,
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
    /// The word for what an element made of `damage`, now `after`, if there
    /// is one.
    fn by_element(damage: u16, after: u16) -> Option<Self> {
        match () {
            _ if damage > 0 && after == 0 => Some(Self::Immune),
            _ if after < damage => Some(Self::Resist),
            _ if after > damage => Some(Self::Weak),
            _ => None,
        }
    }

    /// Whether it's beside another, about the same blow.
    fn beside(self) -> bool {
        matches!(self, Number::Timed | Number::Parried)
    }

    /// The small word over it: what it says, how wide, its colour.
    fn word(self) -> Option<(&'static [&'static str; 5], i32, Rgb565)> {
        match self {
            Number::Overkill => Some((&SMALL_OVERKILL, OVERKILL_WIDTH, OVERKILL_COLOR)),
            Number::Sneak => Some((&SMALL_SNEAK, SNEAK_WIDTH, SNEAK_COLOR)),
            Number::Immune => Some((&SMALL_IMMUNE, IMMUNE_WIDTH, IMMUNE_COLOR)),
            Number::Resist => Some((&SMALL_RESIST, RESIST_WIDTH, IMMUNE_COLOR)),
            Number::Weak => Some((&SMALL_WEAK, WEAK_WIDTH, WEAK_COLOR)),
            _ => None,
        }
    }

    fn color(self) -> Rgb565 {
        match self {
            Number::Damage
            | Number::Overkill
            | Number::Sneak
            | Number::Immune
            | Number::Resist
            | Number::Weak
            | Number::Miss
            | Number::MpLost => WHITE,
            Number::Timed | Number::Parried => Rgb565::new(31, 48, 6),
            Number::Death => ui::VIOLET,
            Number::Card => WHITE,
            Number::Hp => ui::GREEN,
            Number::Mp => Rgb565::new(8, 44, 31),
        }
    }
}

/// What `who` does at `target`, played by an animation: what lands, on
/// whom, and when.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Played {
    /// From `anims.lisp`.
    anim: usize,
    who: Fighter,
    target: Fighter,
    impact: Impact,
    /// Those it's at, a bit each: monsters or party members, whichever
    /// `target` is, that one among them.
    at: u8,
    /// When each of them is cut, a technique's at a line or a zone, 0 for
    /// the rest; how long it all takes.
    cuts: [u16; MAX_ENEMIES],
    end: u16,
    /// A double: who does it with them, and the element they give it.
    partner: Option<Fighter>,
    element: Option<Spell>,
    /// What it does besides to those it hits.
    also: Also,
}

/// What an act does besides, to whoever it hits.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Also {
    Nothing,
    /// A technique's: their next turn comes later, or it leaves a status, see
    /// [`skills::SkillDef`].
    Tech(usize),
    /// They're shocked, but those no status sticks to, and touched by both
    /// its elements, though neither counts for its damage: Steam.
    Steam([Spell; 2]),
    /// Nonsense of two spells, so many times more, not at those `seen`: see
    /// [`Battle::go_wild`].
    Wild {
        skill: usize,
        left: u8,
        seen: u16,
    },
    /// On time, it bounces to the next of them, so many times more: Mirror
    /// Bolt.
    Bounce(u8),
}

/// What lands as an animation plays, see [`Battle::strikes`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Impact {
    /// A strike, with a flash of the screen if it's a critical hit. One
    /// that kills kills outright, whatever the damage. A monster's bite
    /// that drains heals it by the damage. One of the party's Attacks does
    /// what their `weapon` does besides. Its `element` counts, a weapon's or
    /// a monster's own. A plain attack may miss; a skill's is `sure`.
    Strike {
        damage: u16,
        critical: bool,
        kill: bool,
        drain: bool,
        weapon: Option<usize>,
        element: Option<Spell>,
        sure: bool,
    },
    /// A theft; or with `card`, turning it into its card. A monster's may
    /// be of the item `snatch`, for good.
    Steal { card: bool, snatch: Option<u16> },
    /// A spell; a monster using a `scroll` shows it. A sap takes `damage`
    /// MP instead of HP.
    Spell {
        spell: Spell,
        damage: u16,
        scroll: Option<usize>,
        sap: bool,
    },
    /// An item's blast, or a mastered `spell`'s, its element counting.
    Blast { damage: u16, spell: Option<Spell> },
    /// A technique at a line or a zone: a strike `power` in a hundred of a
    /// plain one at each. A double's counts its element.
    Tech { power: u16 },
    /// So much HP for each it's at, and what status they have gone, if it
    /// `cures`.
    Heal { hp: u16, cures: bool },
    /// All HP and MP for each it's at, the fallen too, what status they have
    /// gone.
    Restore,
    /// An item found lying about, in the bag at once; a monster may eat it
    /// next, see `forage.rs`.
    Forage(usize),
    /// Nothing more: what it does is done, its animation showing it, a
    /// dish eaten, a Mirror, a boost.
    Aid,
    /// The same, the fallen back: a monster's blink.
    Revive,
    /// A Mirror on whoever it's at turns `caster`'s spell back: a shield
    /// rises on it, then the spell plays the other way.
    Reflect {
        spell: Spell,
        caster: Fighter,
        damage: u16,
    },
    /// The spell turned back, by the one behind the Mirror.
    Returned { spell: Spell, damage: u16 },
    /// Monsters gone from its `(hit)` on: beaten, blinking till then, or
    /// off in smoke.
    Vanish,
    /// Monsters changed or come, there from its `(hit)` on.
    Appear,
    /// A monster called and whoever called it trade places at its `(hit)`,
    /// see [`Battle::trade_places`].
    Trade,
    /// This card, called for what it does, is up from its `(hit)` on, and
    /// does it after, see [`Battle::does`].
    Card(u8),
}

impl Impact {
    /// A plain strike, no critical hit, of an element or none.
    fn strike(damage: u16, element: Option<Spell>) -> Self {
        Impact::Strike {
            damage,
            critical: false,
            kill: false,
            drain: false,
            weapon: None,
            element,
            sure: false,
        }
    }

    /// The same as a skill, which always lands.
    fn sure(mut self) -> Self {
        if let Impact::Strike { sure, .. } = &mut self {
            *sure = true;
        }
        self
    }

    /// A spell cast.
    fn spell(spell: Spell, damage: u16) -> Self {
        Impact::Spell {
            spell,
            damage,
            scroll: None,
            sap: false,
        }
    }

    /// Ice drawing out `mp` MP.
    fn sap(mp: u16) -> Self {
        Impact::Spell {
            spell: Spell::Ice,
            damage: mp,
            scroll: None,
            sap: true,
        }
    }
}

impl Phase {
    /// The double just staged, done with `partner`, who gives it `element`.
    fn with(mut self, partner: Fighter, element: Option<Spell>) -> Phase {
        if let Phase::Act(played, _) = &mut self {
            (played.partner, played.element) = (Some(partner), element);
        }
        self
    }

    /// What was just staged does `also` besides.
    fn also(mut self, also: Also) -> Phase {
        if let Phase::Act(played, _) = &mut self {
            played.also = also;
        }
        self
    }

    /// Technique `skill` just staged, with what it does besides.
    fn of(self, skill: usize) -> Phase {
        self.also(Also::Tech(skill))
    }
}

impl Played {
    /// Whether it's at `who`.
    fn reaches(&self, who: Fighter) -> bool {
        match (who, self.target) {
            (Fighter::Enemy(n), Fighter::Enemy(_)) | (Fighter::Party(n), Fighter::Party(_)) => {
                self.at & 1 << n != 0
            }
            _ => false,
        }
    }

    /// When what cuts gets to `who`, if anything does.
    fn cut(&self, who: Fighter) -> Option<u16> {
        let (Fighter::Enemy(n) | Fighter::Party(n)) = who;
        let when = self.cuts[n.min(MAX_ENEMIES - 1)];
        (when > 0 && self.reaches(who)).then_some(when)
    }

    /// The scroll a monster is using.
    fn scroll(&self) -> Option<usize> {
        match self.impact {
            Impact::Spell { scroll, .. } => scroll,
            _ => None,
        }
    }
}

/// How to draw a fighter right now.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Look {
    /// From where it stands, in pixels.
    pub offset: Point,
    /// How high off the ground, in a hop.
    pub hop: i32,
    pub visible: bool,
    pub pose: Pose,
    /// Facing, if not the usual.
    pub face: Option<Dir>,
    /// Walking animation, for running away.
    pub walk: u32,
    /// Afterimages, dashing: from where it stands.
    pub trail: [Option<Point>; 2],
    /// What a boss is seen doing, if there are frames of that, and which of
    /// them shows.
    pub act: Option<(Act, u32)>,
}

/// What a boss may have frames of, in place of standing there.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Act {
    /// Being hit, [`MonsterDef::flinch`].
    Flinch,
    /// Raising what it strikes with, [`MonsterDef::raise`].
    Raise,
    /// Striking, [`MonsterDef::strike`].
    Strike,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Phase {
    /// The monsters walking into view, and ticks since the start.
    Gather(u16),
    /// A party member chooses what to do, a button for each, see
    /// [`Battle::buttons`].
    Command,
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
    /// Doing the nth thing monster `.0` offers, pointed at whom it's for, to
    /// confirm.
    Offer(usize, usize),
    /// Choosing whom a limit break's at, or for everyone, to confirm.
    LimitTarget(usize),
    /// A limit break being done, `Battle::limit`, and ticks since it began.
    Limit(u16),
    /// Defending, or a monster called going home, pointed at the one whose
    /// turn it is, to confirm.
    Confirm(Sure),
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
    /// Picking who to call with Call, this skill, with `Battle::calling`.
    Call(usize),
    /// Who gets the item: one of the party, or a monster that does
    /// something with it.
    ItemTarget {
        item: usize,
        who: Fighter,
    },
    /// Showing what happened; then the next turn.
    Show(u16),
    /// An action playing out, and ticks since it started.
    Act(Played, u16),
    /// A monster's turn: a moment before it strikes.
    Windup(u16),
    /// A monster hops, to tell which of them it is, before `Battle::then` what it
    /// does, and ticks since it left the ground.
    Hop(u16),
    /// Won: the party cheering, ticks so far.
    Won(usize),
    Fled(u16),
    /// A monster ended the battle: ticks left.
    Ending(u16),
    Lost,
}

/// What a bot has a party member do, see [`Battle::choose`].
#[cfg(test)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Choice {
    Attack(usize),
    /// A skill at a foe, or one of the party.
    Skill(usize, Fighter),
    /// An item for one of the party, or a foe.
    Item(usize, Fighter),
    /// Call, this skill, whoever the best of these cards brings.
    Call(usize, usize),
    /// The Pan Flute up, to play this song: its notes are the bot's to press.
    Song(usize),
    /// Their limit break, at this foe: what it takes is the bot's to press.
    Limit(usize),
    /// What this foe offers them to do, its so many'th offer.
    Offer(usize, usize),
    Defend,
}

/// What a party member can do on their turn that's asked about first, as
/// there's nobody to choose for it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Sure {
    Defend,
    /// A monster called goes home, whoever called it back.
    Return,
}

/// Those of the party standing, a bit each.
fn standing(party: &Party) -> u8 {
    let up = (0..party.len()).filter(|&m| party[m].hp > 0);
    up.fold(0, |mask, m| mask | 1 << m)
}

/// Those of the party called and fallen, a bit each: whom a recall brings back.
fn fallen(party: &Party) -> u8 {
    let down = (0..party.len()).filter(|&m| party[m].hp == 0 && party[m].called.is_some());
    down.fold(0, |mask, m| mask | 1 << m)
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
) -> heapless::Vec<Listed, { MOST_SPELLS + MORE_DOUBLES }> {
    let mut list: heapless::Vec<Listed, { MOST_SPELLS + MORE_DOUBLES }> =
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

pub struct Battle {
    enemies: heapless::Vec<Enemy, MAX_ENEMIES>,
    /// Battle time until each fighter's turn: party members, then enemies.
    wait: [u32; FIGHTERS],
    /// What each of them has, for how many more of their turns; and the
    /// bubble of it over their head, for how many more ticks.
    statuses: [Option<(Status, u8)>; FIGHTERS],
    bubbles: [Option<(&'static Sheet, u16)>; FIGHTERS],
    turn: Fighter,
    phase: Phase,
    popups: heapless::Vec<Popup, { 2 * MAX_ENEMIES }>,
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
    /// Party members with an Empty Scroll a monster's skill is at, and its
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
    /// The limit break being done.
    limit: Option<limit::Doing>,
    /// What plays beside all else, and when it began, by `tick`, see
    /// [`Battle::aside`].
    asides: heapless::Vec<(Played, u16), 8>,
    /// A sound for it, once there's no other.
    chime: Option<Sfx>,
    rng: u32,
    /// Ticks left of a critical hit's flash.
    flash: u16,
    /// Ticks the screen still shakes, see [`Beat::Shake`].
    shake: u16,
    /// Counts up every tick, for what blinks.
    tick: u16,
    /// Blows held back, to land on the next turn of whoever does, see
    /// [`Battle::release`]; or in a stance, till then, on whoever strikes
    /// them first.
    held: [Option<Held>; FIGHTERS],
    /// Those defending, a bit each by [`Battle::slot`]: twice the defense
    /// until their next turn.
    guarding: u8,
    /// Those tripped, a bit each, till the turn that puts off, see
    /// [`Battle::trip`].
    tripped: u8,
    /// The HP the next of the party to fall gets back up with, once: Second
    /// Wind.
    wind: Option<u16>,
    /// A dish's boost on each, or a spell's, and for how many more of their
    /// turns. Monsters only have Haste.
    boosts: [Option<(Boost, u8)>; FIGHTERS],
    /// Who does the double technique being chosen or done with the one
    /// whose turn it is, as picked from their list; none, the first who
    /// can.
    with: Option<usize>,
    /// Those, a bit each, whose boost is a song's: half as strong.
    sung: u8,
    /// Turns each of the party has left behind a Mirror.
    mirrors: [u8; MAX_PARTY],
    /// Those beside a monster's zone technique's target, cut by it too, and
    /// how hard.
    splash: heapless::Vec<(usize, u16), MAX_PARTY>,
    /// How the blow that's playing is timed.
    timing: timing::Timing,
    /// Ticks the word for that has been up by A.
    worded: u16,
    /// Ticks left of the heart over a party member who ate their favorite.
    hearts: [u16; MAX_PARTY],
    /// The bars under the party.
    gauges: [gauges::Gauge; MAX_PARTY],
    /// Whether the menu and messages are at the top, not the bottom; Y
    /// moves them.
    pub panel_top: bool,
    /// Whether the player's pressed one of the buttons: till then A's shows
    /// it's there to be pressed.
    begun: bool,
    /// The party member using a skill this turn, and which: what it takes
    /// off foes or heals goes towards mastering it.
    practising: Option<(usize, usize)>,
    /// What gear's about to do by itself, see `itself.rs`; and who of the party it
    /// got up again already, a bit each.
    pending: heapless::Vec<Pending, PENDING>,
    rose: u8,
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
    /// For practice: everyone's MP is back each turn.
    pub practice: bool,
    /// Whether the party has the Cards to keep cards in; no cards drop
    /// otherwise.
    pub cards: bool,
    /// Whether the party has the Pan Flute and a song learnt: then it's
    /// first among the items.
    pub flute: bool,
    /// What's to be found here, the map's, and whether one of the party's
    /// has been out for it.
    pub forage: &'static [(Gain, u8)],
    foraged: bool,
    /// The party sneaked up on the first monster: a strike at it, before
    /// the first turn, out of turn; until it's over, no turns shown.
    pub first_strike: Option<Strike>,
    /// Its music, to start with the turns shown, see [`Battle::take_music`].
    pub music: Option<u8>,
    /// The item picker, while choosing an item and who gets it.
    items: Option<Menu>,
    redeeming: Option<case::Redeeming>,
    calling: Option<case::Calling>,
    /// Whoever isn't on the field, and whose place it is: who called a
    /// monster, first, then those whose places others took who came along,
    /// while they're there; or the monsters, till they've come.
    away: heapless::Vec<(usize, Stats), MAX_PARTY>,
    /// What each party member's sprite covers, see [`Sprite::body`]: a
    /// monster called may be bigger than people are.
    bodies: [Rectangle; MAX_PARTY],
    /// Those called who fell, a bit each, not seen again till they're called again.
    gone: u8,
    /// Who's defending the others, a bit each by [`Battle::slot`]: see
    /// [`Battle::step_in`].
    covering: u8,
    /// How far from their spot each of them stands, by [`Battle::slot`]:
    /// before someone they cover, or a big monster they came along with.
    shift: [Point; FIGHTERS],
    /// What each did last that's to be copied, by [`Battle::slot`], and as
    /// the how manyth thing done; see `mime.rs`.
    deeds: [Option<(Did, u16)>; FIGHTERS],
    done: u16,
    /// The Mime skill being done, till what it copies is.
    miming: Option<usize>,
    /// Who stepped in for another, how far from their spot they stood, till
    /// they're back, and when, see `tick`.
    stepped: Option<(Fighter, Point, u16)>,
    /// Monsters to come into the battle, see [`Battle::join`].
    summons: heapless::Vec<Summon, MAX_ENEMIES>,
    /// The first NPC made for one, all of them gone when it's over.
    pub summoned_from: Option<usize>,
    /// The item a monster is using, shown while it plays out.
    using: Option<usize>,
    /// What a monster's doing, named till the next turn; and its act, once it's
    /// hopped, with its sound.
    doing: Option<Doing>,
    then: Option<(Phase, Option<Sfx>)>,
    /// Whether the party has the Runes, to read what monsters do with; and the
    /// scroll that's being read.
    pub has_runes: bool,
    scroll: Option<Scroll>,
    /// Y on a skill in the list: all about it, over it.
    details: Option<Scrolled>,
    /// What the player's found out about timing, before this battle and in it.
    pub found: Found,
}

impl Battle {
    /// A battle against `foes`, NPCs (indices into `npcs`, where they
    /// already stand) and the monsters they are, which walked there `from`;
    /// the party's sprites at `spots`, the player first, from `party_from`.
    /// `seed` is any number, for the dice.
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
            let def = kind_of(monster);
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
            wait: [0; FIGHTERS],
            statuses: [None; FIGHTERS],
            bubbles: [None; FIGHTERS],
            turn: Fighter::Party(0),
            phase: Phase::Gather(0),
            popups: heapless::Vec::new(),
            flash: 0,
            shake: 0,
            tick: 0,
            held: [None; FIGHTERS],
            guarding: 0,
            tripped: 0,
            wind: None,
            boosts: [None; FIGHTERS],
            sung: 0,
            with: None,
            mirrors: [0; MAX_PARTY],
            splash: heapless::Vec::new(),
            timing: timing::Timing::default(),
            worded: 0,
            hearts: [0; MAX_PARTY],
            gauges: [gauges::Gauge::NEW; MAX_PARTY],
            panel_top: false,
            begun: false,
            practising: None,
            pending: heapless::Vec::new(),
            rose: 0,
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
            practice: false,
            cards: false,
            flute: false,
            forage: &[],
            foraged: false,
            first_strike: None,
            music: None,
            items: None,
            redeeming: None,
            calling: None,
            away: heapless::Vec::new(),
            bodies: [Rectangle::new(Point::zero(), Size::new(16, 16)); MAX_PARTY],
            gone: 0,
            covering: 0,
            shift: [Point::zero(); FIGHTERS],
            deeds: [None; FIGHTERS],
            done: 0,
            miming: None,
            stepped: None,
            summons: heapless::Vec::new(),
            summoned_from: None,
            using: None,
            doing: None,
            then: None,
            has_runes: false,
            scroll: None,
            details: None,
            found: Found::default(),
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
            limit: None,
            asides: heapless::Vec::new(),
            chime: None,
            rng: seed | 1,
        };
        // No two quite alike.
        for e in 0..battle.enemies.len() {
            let hp = battle.spread(battle.enemies[e].def.hp);
            (battle.enemies[e].hp, battle.enemies[e].max_hp) = (hp, hp);
        }
        for i in 0..FIGHTERS {
            let fighter = battle.fighter(i);
            battle.wait[i] = battle.delay(fighter, party);
        }
        // What gear does by itself as it starts.
        for (m, stats) in party.iter().enumerate() {
            if stats.does(Habit::First) {
                battle.wait[m] = 0;
            }
            battle.itself(m, Ways::ONCE, None, party);
        }
        // A boost to start with, from a scroll worn.
        for (m, stats) in party.iter().enumerate() {
            for passive in stats.passives() {
                if let Passive::Boost(boost) = passive {
                    battle.give_boost(Fighter::Party(m), boost, false);
                }
            }
        }
        // Its points come with a monster, halfway to the party, if the map
        // doesn't say where.
        let spots = &battle.spots[..party.len().clamp(1, MAX_PARTY)];
        let party_at = spots.iter().fold(Point::zero(), |sum, &p| sum + p) / spots.len() as i32;
        for e in 0..battle.enemies.len() {
            let enemy = &battle.enemies[e];
            for &(kind, secret) in enemy.def.points {
                let def = kind_of(kind);
                let summon = Summon {
                    npc: enemy.npc,
                    def,
                    offset: (party_at - enemy.at) / 2,
                    sprite: def.sprite,
                    hp: def.hp,
                    max_hp: def.hp,
                    point: Some((kind, secret)),
                };
                let _ = battle.summons.push(summon);
            }
        }
        battle
    }

    /// Its music, once, as soon as its turns show: so a monster felled by
    /// a first strike never stops the map's.
    pub fn take_music(&mut self) -> Option<u8> {
        self.music
            .take_if(|_| self.first_strike.is_none() && !matches!(self.phase, Phase::Won(_)))
    }

    /// Foe `e`, as its kind is.
    pub fn foe(&self, e: usize) -> &'static MonsterDef {
        self.enemies[e].def
    }

    /// Won: over now, the cheer cut short.
    pub fn hurry(&mut self) {
        if let Phase::Won(_) = self.phase {
            self.phase = Phase::Won(WIN_POSE);
        }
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

    /// Whether `who`'s boost is a song's, half as strong: what it adds is
    /// divided by this.
    fn sung(&self, who: Fighter) -> bool {
        self.sung & 1 << Self::slot(who) != 0
    }

    /// Whether `who` is defending.
    fn guards(&self, who: Fighter) -> bool {
        self.guarding & 1 << Self::slot(who) != 0
    }

    /// What `who`'s boost adds to `n`, a half of it: a quarter with a
    /// song's.
    fn boosted(&self, who: Fighter, n: u16) -> u16 {
        n.saturating_add(n / if self.sung(who) { 4 } else { 2 })
    }

    /// The boost `who` has, from a dish, a spell or a song.
    pub(crate) fn boost(&self, who: Fighter) -> Option<Boost> {
        self.boosts[Self::slot(who)].map(|(boost, _)| boost)
    }

    /// `who` gets a dish's `boost`, or a spell's, for their next few turns;
    /// or a song's, half as strong, unless they have a dish's: whether
    /// they got it.
    fn give_boost(&mut self, who: Fighter, boost: Boost, song: bool) -> bool {
        let (slot, was) = (Self::slot(who), self.boost(who));
        if song && was.is_some() && !self.sung(who) {
            return false;
        }
        self.sung = (self.sung & !(1 << slot)) | u8::from(song) << slot;
        // Hasted now: what's left of the wait shortens too.
        if boost == Boost::Haste && was != Some(Boost::Haste) {
            self.wait[slot] = self.hasted(who, self.wait[slot]);
        }
        self.boosts[slot] = Some((boost, BOOST_TURNS));
        true
    }

    /// Party member `m`'s attack: half as much again with Power, a quarter
    /// with a song's.
    fn attack(&self, m: usize, party: &Party) -> u16 {
        let attack = party[m].get(Stat::Attack);
        let who = Fighter::Party(m);
        match self.boost(who) {
            Some(Boost::Power) => self.boosted(who, attack),
            _ => attack,
        }
    }

    /// Party member `m`'s defense: half as much again with Guard, a
    /// quarter with a song's; halved while shocked, doubled defending.
    fn party_defense(&self, m: usize, party: &Party) -> u16 {
        let who = Fighter::Party(m);
        let mut defense = party[m].get(Stat::Defense);
        if self.boost(who) == Some(Boost::Guard) {
            defense = self.boosted(who, defense);
        }
        self.defending(who, defense)
    }

    /// `defense` of `who`: halved while shocked, doubled defending.
    fn defending(&self, who: Fighter, defense: u16) -> u16 {
        let defense = match self.status(who) {
            Some(Status::Shock) => defense / 2,
            _ => defense,
        };
        match self.guards(who) {
            true => defense.saturating_mul(2),
            false => defense,
        }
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
        match price {
            Price::Hp(hp) => self.popup(self.at(Fighter::Party(m)), hp, Number::Damage),
            Price::Mp(mp) => self.strive(m, mp, party),
        }
    }

    /// Whether `skill` can be used here, the MP aside: Card only with the
    /// Cards, to keep a card in; Call, one card at a time; a recall with
    /// someone fallen; Forage once a battle; Mime with something done; and Second Wind till it's used up.
    pub(crate) fn allows(&self, skill: usize, party: &Party) -> bool {
        match skills::def(skill).kind {
            Kind::Card | Kind::Redeem { .. } => self.cards,
            Kind::Call | Kind::Wake { .. } => self.cards && self.away.is_empty(),
            Kind::Recall { .. } => fallen(party) != 0,
            Kind::Forage => !self.foraged && !self.forage.is_empty(),
            Kind::Mime { .. } => match self.mimed(self.turn, skill) {
                Some(Did::Skill(skill)) => self.allows(skill, party),
                what => what.is_some(),
            },
            Kind::Double { .. } => self.wind.is_none() || skills::duet(skill) != Some(Duet::Wind),
            _ => true,
        }
    }

    /// Who a spell cast by `caster` at party member `m` lands on: behind a
    /// Mirror, it bounces back to whoever cast it; a monster's now and then
    /// off a scroll they wear, too.
    fn bounce(&mut self, m: usize, caster: Fighter, party: &Party) -> Fighter {
        let mirror = self.mirrors[m] > 0 && caster != Fighter::Party(m);
        let worn = party[m].passives().find_map(|passive| match passive {
            Passive::Mirror(n) => Some(u32::from(n)),
            _ => None,
        });
        let monsters = matches!(caster, Fighter::Enemy(_));
        if mirror || (monsters && worn.is_some_and(|n| self.roll() % 100 < n)) {
            caster
        } else {
            Fighter::Party(m)
        }
    }

    /// Monster `e`'s defense, see [`Battle::defending`].
    fn defense(&self, e: usize) -> u16 {
        self.defending(Fighter::Enemy(e), self.enemies[e].def.defense)
    }

    fn alive(&self, fighter: Fighter, party: &Party) -> bool {
        match fighter {
            Fighter::Party(i) => party.get(i).is_some_and(|s| s.hp > 0),
            Fighter::Enemy(i) => self.enemies.get(i).is_some_and(|e| e.hp > 0),
        }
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

    /// What a blow takes: `attack` and up to half more, less half of
    /// `defense`; an odd point of that counts every other time, or it'd be
    /// worth nothing.
    fn damage(&mut self, attack: u16, defense: u16) -> u16 {
        let extra = (self.roll() % (u32::from(attack) / 2 + 1)) as u16;
        let odd = u16::from(!defense.is_multiple_of(2) && self.roll().is_multiple_of(2));
        (attack + extra).saturating_sub(defense / 2 + odd).max(1)
    }

    fn popup(&mut self, at: Point, value: u16, kind: Number) {
        if self.popups.is_full() {
            self.popups.remove(0);
        }
        // What being on time adds, or a parry takes off, is beside the one
        // it's about, as high, one after another.
        let mut beside = self.popups.iter().rev().filter(|p| p.at == at);
        let (up, right) = match beside.next().filter(|_| kind.beside()) {
            Some(hit) => {
                let width = hit.text().len() as i32 * CHAR.width as i32;
                let end = match hit.right {
                    0 => width / 2,
                    right => right + width,
                };
                (hit.rise(), end)
            }
            None => (0, 0),
        };
        // Blow after blow, the numbers stack up, the newest at the bottom.
        let tall = |kind: Number| match kind.word() {
            Some(_) => CHAR.height as i32 + WORD_HEIGHT,
            None => CHAR.height as i32,
        };
        let mut least = tall(kind);
        let older = self.popups.iter_mut().rev();
        for older in older.filter(|p| p.at == at && !kind.beside()) {
            older.up += (least - older.rise()).max(0);
            if !older.kind.beside() {
                least = older.rise() + tall(older.kind);
            }
        }
        let _ = self.popups.push(Popup {
            at,
            value,
            kind,
            ticks: POPUP_TICKS,
            up,
            right,
        });
    }

    fn say(&mut self, args: core::fmt::Arguments) {
        self.message.clear();
        let _ = self.message.write_fmt(args);
    }

    /// Living enemies' indices: secret points only through Scan★.
    fn targets(&self) -> impl Iterator<Item = usize> + '_ {
        (0..self.enemies.len()).filter(|&i| {
            self.enemies[i].hp > 0 && (!self.enemies[i].secret || self.focus.is_some())
        })
    }

    /// Monster `e`'s points, which go when it does.
    fn gone_with(&self, e: usize) -> impl Iterator<Item = usize> + '_ {
        (0..self.enemies.len()).filter(move |&p| self.enemies[p].of == Some(e))
    }

    /// Whether `who` is a point, see [`Enemy::of`].
    fn point(&self, who: Fighter) -> bool {
        matches!(who, Fighter::Enemy(e) if self.enemies.get(e).is_some_and(|e| e.of.is_some()))
    }

    /// Monster `e`'s point of this `kind`, if it's standing.
    fn point_of(&self, e: usize, kind: u16) -> Option<usize> {
        let kind = kind_of(kind);
        self.gone_with(e).find(|&p| {
            let point = &self.enemies[p];
            point.hp > 0 && core::ptr::eq(point.def, kind)
        })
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
        for bubble in &mut self.bubbles {
            *bubble = bubble.and_then(|(status, ticks)| Some((status, ticks.checked_sub(1)?)));
        }
        for heart in &mut self.hearts {
            *heart = heart.saturating_sub(1);
        }
        self.popups.retain(|p| p.ticks > 0);
        self.flash = self.flash.saturating_sub(1);
        self.shake = self.shake.saturating_sub(1);
        self.tick = self.tick.wrapping_add(1);
        self.worded = match self.timed_word() {
            Some(_) => self.worded.saturating_add(1),
            None => 0,
        };
        let (tick, asides) = (self.tick, core::mem::take(&mut self.asides));
        let goes_on = |(played, since): &(Played, u16)| tick.wrapping_sub(*since) <= played.end;
        self.asides = asides.into_iter().filter(goes_on).collect();
        // Once it's over, what was at an Empty Scroll is in it.
        if !matches!(self.phase, Phase::Hop(_) | Phase::Act(..)) {
            for (m, scroll) in core::mem::take(&mut self.caught) {
                self.soak_up(m, scroll, party);
            }
        }
        let member = match self.turn {
            Fighter::Party(i) => i,
            Fighter::Enemy(_) => 0,
        };
        let (turn, rank) = (self.turn, self.pending_rank(party));
        let result = self.play_phase(pressed, member, party, inventory, cards, gold, npcs);
        if result.0 != Outcome::Fighting {
            self.all_back(party);
        }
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
        self.fill_gauges(party);
        let (outcome, sound) = result;
        (outcome, sound.or_else(|| self.chime.take()))
    }

    /// Got away, and running.
    pub fn fleeing(&self) -> bool {
        matches!(self.phase, Phase::Fled(_))
    }

    /// The battle's monster that is NPC `npc`, if any.
    pub fn enemy_of(&self, npc: usize) -> Option<usize> {
        self.enemies.iter().position(|e| e.npc == npc)
    }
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
/// Room for it, or another such word, over a number.
const WORD_HEIGHT: i32 = 7;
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

/// A small "IMMUNE", over the 0 of an element that does nothing to them.
const SMALL_IMMUNE: [&str; 5] = [
    "#.#...#.#...#.#.#.#..#.###",
    "#.##.##.##.##.#.#.##.#.#..",
    "#.#.#.#.#.#.#.#.#.#.##.##.",
    "#.#...#.#...#.#.#.#..#.#..",
    "#.#...#.#...#.###.#..#.###",
];
const IMMUNE_WIDTH: i32 = 26;
const IMMUNE_COLOR: Rgb565 = Rgb565::new(20, 44, 25);

/// A small "RESIST", over what's left of one halved by what they wear.
const SMALL_RESIST: [&str; 5] = [
    "##..###.###.#.###.###",
    "#.#.#...#...#.#....#.",
    "##..##..###.#.###..#.",
    "#.#.#.....#.#...#..#.",
    "#.#.###.###.#.###..#.",
];
const RESIST_WIDTH: i32 = 21;

/// A small "WEAK", over the damage of one that does more.
const SMALL_WEAK: [&str; 5] = [
    "#...#.###..#..#.#",
    "#...#.#...#.#.#.#",
    "#.#.#.##..###.##.",
    "##.##.#...#.#.#.#",
    "#...#.###.#.#.#.#",
];
const WEAK_WIDTH: i32 = 17;
const WEAK_COLOR: Rgb565 = Rgb565::new(31, 60, 14);

/// What a party member is aiming at: one monster, all of them, or as far
/// as a technique done by party member `.0` reaches.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Aim {
    One,
    All,
    Reach(usize, Reach),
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

/// Whether a plain attack of `attacker`'s fells monster `foe` in one blow,
/// however the dice fall, see [`Battle::damage`]: not if the weapon's element
/// does it no harm.
pub fn fells(attacker: &Stats, foe: &MonsterDef) -> bool {
    let weapon = attacker.worn(Slot::Weapon);
    let element = weapon.and_then(|weapon| ITEMS[weapon].element);
    let shrugs = (foe.element).is_some_and(|(_, own)| element == Some(own));
    let odd = foe.defense % 2;
    let least = attacker
        .get(Stat::Attack)
        .saturating_sub(foe.defense / 2 + odd);
    !shrugs && attacker.hp > 0 && least >= foe.hp
}

/// A line of what winning brought, icons in it as characters, see
/// [`crate::rich`].
pub type Line = heapless::String<80>;

/// Ticks the party cheers once it's won, before it's over.
const WIN_POSE: usize = crate::TICKS_PER_SECOND as usize;
