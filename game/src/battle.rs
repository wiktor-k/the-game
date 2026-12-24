//! Battles. Touching a monster starts one on the spot, like in Chrono
//! Trigger: the monsters stay where they are, the party lines up next to the
//! player. Turns come in an order set by speed, like in Final Fantasy X; a
//! column on the right shows who's next.

pub use defs::{Affinity, Pose};

mod call;
mod draw;
mod foes;
mod looks;
#[cfg(test)]
mod probes;
mod spoils;

pub use draw::windows;
use spoils::overkill_bonus;
#[cfg(test)]
pub(crate) use spoils::steal_practice;

use core::fmt::Write;

use embedded_graphics::{pixelcolor::Rgb565, prelude::*, primitives::Rectangle};

use crate::{
    Buttons,
    actor::{Dir, Sprite},
    anim::{Beat, Fx, Part, Play},
    assets::{
        ANIM_APPEAR, ANIM_BLAST, ANIM_BOOST, ANIM_CALL, ANIM_HEAL, ANIM_MIRROR, ANIM_REFLECT,
        ANIM_REVIVE, ANIM_SLASH, ANIM_STEAL, ANIM_VANISH, CARD_COUNT, CARDS, CHARACTERS,
        CONSUMABLES, EMOTE_BURN, EMOTE_HEART, EMOTE_SHOCK, EMOTE_SLOW, EMOTE_STUN, EMOTES,
        FX_SMOKE, ITEM_COUNT, ITEMS, MONSTERS, PAN_FLUTE, SCROLL_ANIMS, SFX_ALL, SKILL_COUNT,
        SKILLS, SLEEPY, SONGS, SPELL_ANIMS, Sfx, Sheet,
    },
    cards, case,
    dialogue::lines,
    flute::{self, SongEffect},
    items::{
        self, Boost, Effect, Gain, MAX_PARTY, Message, Party, Passive, SLOTS, Slot, Spell, Stat,
        Stats, boost_icon,
    },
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
    /// How it strikes, bites to drain and saps, see `anims.lisp`.
    pub anim: usize,
    pub drain_anim: usize,
    pub sap_anim: usize,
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

/// The kind of monster numbered `n`, in `MONSTERS`; tests' own after them.
pub fn kind_of(n: u16) -> &'static MonsterDef {
    #[cfg(test)]
    if let Some(n) = usize::from(n).checked_sub(MONSTERS.len()) {
        return &crate::fixtures::TEST_MONSTERS[n];
    }
    &MONSTERS[usize::from(n)]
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
/// Ticks each of a boss's frames of being hit shows, as the pack's
/// preview plays them (a tenth of a second).
const HIT_FRAME: u16 = 6;
/// Someone coming back blinks this long.
pub(crate) const BLINK: u16 = 12;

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
    /// Moved up out of the way of a newer one, in pixels.
    up: i32,
}

impl Popup {
    /// How far up it is by now.
    fn rise(&self) -> i32 {
        i32::from((POPUP_TICKS - self.ticks) / 3) + self.up
    }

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
    partner: Option<usize>,
    element: Option<Spell>,
}

/// What lands as an animation plays, see [`Battle::strikes`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Impact {
    /// A strike, with a flash of the screen if it's a critical hit. One
    /// that kills kills outright, whatever the damage. A monster's bite
    /// that drains heals it by the damage.
    Strike {
        damage: u16,
        critical: bool,
        kill: bool,
        drain: bool,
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
    /// So much HP for each it's at.
    Heal { hp: u16 },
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
}

impl Impact {
    /// A plain strike, no critical hit.
    fn strike(damage: u16) -> Self {
        Impact::Strike {
            damage,
            critical: false,
            kill: false,
            drain: false,
        }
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
    /// The double just staged, done with party member `partner`, who gives
    /// it `element`.
    fn with(mut self, partner: usize, element: Option<Spell>) -> Phase {
        if let Phase::Act(played, _) = &mut self {
            (played.partner, played.element) = (Some(partner), element);
        }
        self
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
    /// A monster called goes home, whoever called it back.
    Return,
}

impl Command {
    fn name(self) -> &'static str {
        match self {
            Command::Attack => "Attack",
            Command::Skill => "Skill",
            Command::Defend => "Defend",
            Command::Use => "Use",
            Command::Return => "Return",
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
/// A monster called's: it doesn't use the bag.
const CALLED: [Command; 4] = [
    Command::Attack,
    Command::Skill,
    Command::Defend,
    Command::Return,
];
const CALLED_NO_SKILL: [Command; 3] = [Command::Attack, Command::Defend, Command::Return];

/// Those of the party standing, a bit each.
fn standing(party: &Party) -> u8 {
    let up = (0..party.len()).filter(|&m| party[m].hp > 0);
    up.fold(0, |mask, m| mask | 1 << m)
}

/// What party member `m` can do: Skill only with a spell to cast.
fn commands(party: &Party, m: usize) -> &'static [Command] {
    let called = party[m].called.is_some();
    match (skill_list(party, m).is_empty(), called) {
        (true, false) => &NO_SKILL,
        (false, false) => &ALL_COMMANDS,
        (true, true) => &CALLED_NO_SKILL,
        (false, true) => &CALLED,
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
    /// Ticks the screen still shakes, see [`Beat::Shake`].
    shake: u16,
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
    /// Those beside a monster's zone technique's target, cut by it too, and
    /// how hard.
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
    calling: Option<case::Calling>,
    /// Whoever isn't on the field, and whose place it is: who called a
    /// monster, while it's there; or the monster, till it's come.
    away: Option<(usize, Stats)>,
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
            wait: [0; MAX_PARTY + MAX_ENEMIES],
            turn: Fighter::Party(0),
            phase: Phase::Gather(0),
            popups: heapless::Vec::new(),
            flash: 0,
            shake: 0,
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
            calling: None,
            away: None,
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
        // A boost to start with, from a scroll worn.
        for (m, stats) in party.iter().enumerate() {
            for passive in stats.passives() {
                if let Passive::Boost(boost) = passive {
                    battle.give_boost(m, boost, false);
                }
            }
        }
        // A boss's weak point comes with it, halfway to the party.
        let spots = &battle.spots[..party.len().clamp(1, MAX_PARTY)];
        let party_at = spots.iter().fold(Point::zero(), |sum, &p| sum + p) / spots.len() as i32;
        for e in 0..battle.enemies.len() {
            let enemy = &battle.enemies[e];
            if let Some(kind) = enemy.def.weak_point {
                let def = kind_of(kind);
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

    /// Whether `skill` can be used here, the MP aside: Card only with the
    /// Cards, to keep a card in; and Call, one monster at a time.
    fn allows(&self, skill: usize) -> bool {
        match SKILLS[skill].kind {
            Kind::Card | Kind::Redeem { .. } => self.cards,
            Kind::Call => self.cards && self.away.is_none(),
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
                let regen = (stats.most_hp() / tenth).max(1);
                stats.hp = stats.hp.saturating_add(regen).min(stats.most_hp());
                self.popup(self.spots[m], regen, Number::Hp);
            }
        }
        // Scrolls worn in an accessory: HP and MP back.
        if let Fighter::Party(m) = next
            && party[m].hp > 0
        {
            let (hp, mp) = party[m].trickle();
            let stats = &mut party[m];
            let hp = (u32::from(stats.most_hp()) * u32::from(hp) / 100) as u16;
            let mp = (u32::from(stats.most_mp()) * u32::from(mp) / 100) as u16;
            if hp > 0 {
                stats.hp = stats.hp.saturating_add(hp).min(stats.most_hp());
                self.popup(self.spots[m], hp, Number::Hp);
            }
            if mp > 0 {
                stats.mp = stats.mp.saturating_add(mp).min(stats.most_mp());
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
        // Blow after blow, the numbers stack up, the newest at the bottom.
        let mut least = CHAR.height as i32;
        for older in self.popups.iter_mut().rev().filter(|p| p.at == at) {
            older.up += (least - older.rise()).max(0);
            least = older.rise() + CHAR.height as i32;
        }
        let _ = self.popups.push(Popup {
            at,
            value,
            kind,
            ticks: POPUP_TICKS,
            up: 0,
        });
    }

    fn say(&mut self, args: core::fmt::Arguments) {
        self.message.clear();
        let _ = self.message.write_fmt(args);
    }

    /// Whether `skill`, `progress` along being learnt, fizzles this time:
    /// that says so, the turn gone.
    fn fizzles(&mut self, skill: usize, progress: Option<Progress>) -> bool {
        if self.roll() % 100 < skills::success(progress) {
            return false;
        }
        match SKILLS[skill].kind {
            Kind::Tech(..) => self.say(format_args!("{} misses!", SKILLS[skill].name)),
            _ => self.say(format_args!("The spell fizzles!")),
        }
        self.phase = Phase::Show(SHOW_TICKS);
        true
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
        if self.fizzles(skill, progress) {
            return Some(Sfx::Denied);
        }
        self.practising = Some((member, skill));
        let anim = SKILLS[skill].anim.unwrap_or(ANIM_SLASH);
        match (SKILLS[skill].kind, target) {
            (Kind::Spell(spell, _), Fighter::Enemy(_)) => {
                // Each cast a little more at home in its element.
                party[member].lean(spell, skills::CAST_STEP);
                self.begin(
                    anim,
                    Fighter::Party(member),
                    target,
                    Impact::spell(spell, power),
                )
            }
            // Ice drawing MP out of the foe, as monsters sap the party's.
            (Kind::Sap(_), Fighter::Enemy(_)) => {
                party[member].lean(Spell::Ice, skills::CAST_STEP);
                self.begin(anim, Fighter::Party(member), target, Impact::sap(power))
            }
            // Seeing into it; mastered it's the same in battle, Scan★ is
            // for the map.
            (Kind::Scan, Fighter::Enemy(e)) => {
                party[member].practise(skill, MIRROR_PRACTICE);
                self.phase = Phase::Scan(e);
                Some(Sfx::Open)
            }
            (kind @ (Kind::Steal | Kind::Card), Fighter::Enemy(_)) => {
                let steal = Impact::Steal {
                    card: kind == Kind::Card,
                    snatch: None,
                };
                self.begin(anim, Fighter::Party(member), target, steal)
            }
            // A technique: a strike, `power` in a hundred of a plain one.
            (Kind::Tech(_, Reach::One), Fighter::Enemy(e)) => {
                let strike = Impact::strike(self.tech_damage(member, e, power, party));
                self.begin(anim, Fighter::Party(member), target, strike)
            }
            // At a line or a zone of them, one after another.
            (Kind::Tech(_, reach), Fighter::Enemy(e)) => {
                let at = self.reached(member, reach, e);
                let who = Fighter::Party(member);
                let (phase, sound) = self.stage_at(anim, (who, target), at, Impact::Tech { power });
                self.phase = phase;
                sound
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
                let blast = Impact::Blast {
                    damage: power,
                    spell: Some(spell),
                };
                let who = Fighter::Party(member);
                let (phase, sound) = self.stage_at(anim, (who, target), hit, blast);
                self.phase = phase;
                sound
            }
            (Kind::Star { .. }, Fighter::Party(_)) => {
                party[member].lean_with(skill, skills::CAST_STEP);
                self.help(
                    anim,
                    Fighter::Party(member),
                    standing(party),
                    Impact::Heal { hp: power },
                )
            }
            (Kind::Mirror(_), Fighter::Party(m)) => {
                party[member].lean_with(skill, skills::CAST_STEP);
                party[member].practise(skill, MIRROR_PRACTICE);
                self.mirrors[m] = power.min(u8::MAX.into()) as u8;
                self.help(anim, Fighter::Party(member), 1 << m, Impact::Aid)
            }
            // A dish's boost, bounced as healing is.
            (Kind::Boost(boost), Fighter::Party(m)) => {
                party[member].lean_with(skill, skills::CAST_STEP);
                party[member].practise(skill, MIRROR_PRACTICE);
                let Fighter::Party(m) = self.bounce(m, Fighter::Party(member), party) else {
                    return None;
                };
                self.give_boost(m, boost, false);
                self.help(anim, Fighter::Party(member), 1 << m, Impact::Aid)
            }
            (Kind::Heal(_), Fighter::Party(m)) => {
                let Fighter::Party(m) = self.bounce(m, Fighter::Party(member), party) else {
                    return None;
                };
                party[member].lean_with(skill, skills::CAST_STEP);
                self.help(
                    anim,
                    Fighter::Party(member),
                    1 << m,
                    Impact::Heal { hp: power },
                )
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
        let at = self.reached(doer, reach, target);
        let (phase, sound) = self.stage_at(
            SKILLS[skill].anim.unwrap_or(ANIM_SLASH),
            (Fighter::Party(doer), Fighter::Enemy(target)),
            at,
            Impact::Tech { power: hit },
        );
        self.phase = phase.with(giver, Some(element));
        sound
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
        let (phase, sound) = self.stage_at(
            SKILLS[skill].anim.unwrap_or(ANIM_HEAL),
            (Fighter::Party(doer), Fighter::Party(doer)),
            standing(party),
            Impact::Heal { hp },
        );
        self.phase = phase.with(giver, None);
        sound
    }

    /// `who` helps those of the party in the bit mask `at`, as animation
    /// `anim` plays it; the sound it starts with.
    fn help(&mut self, anim: usize, who: Fighter, at: u8, impact: Impact) -> Option<Sfx> {
        let first = Fighter::Party(at.trailing_zeros() as usize);
        let (phase, sound) = self.stage_at(anim, (who, first), at, impact);
        self.phase = phase;
        sound
    }

    /// `impact` from `who` at `target`, as animation `anim` plays it, and
    /// the sound it starts with.
    fn stage(
        &self,
        anim: usize,
        who: Fighter,
        target: Fighter,
        impact: Impact,
    ) -> (Phase, Option<Sfx>) {
        let (Fighter::Enemy(n) | Fighter::Party(n)) = target;
        self.stage_at(anim, (who, target), 1 << n, impact)
    }

    /// The same at those in the bit mask `at`, `target` aimed at.
    fn stage_at(
        &self,
        anim: usize,
        (who, target): (Fighter, Fighter),
        at: u8,
        impact: Impact,
    ) -> (Phase, Option<Sfx>) {
        let mut played = Played {
            anim,
            who,
            target,
            impact,
            at,
            cuts: [0; MAX_ENEMIES],
            end: 0,
            partner: None,
            element: None,
        };
        let play = self.play(&played);
        (played.cuts, played.end) = (play.cuts(), play.end());
        let sound = play.cues(0).find_map(|beat| match beat {
            Beat::Sound(n) => Some(SFX_ALL[usize::from(n)]),
            _ => None,
        });
        (Phase::Act(played, 0), sound)
    }

    /// [`Self::stage`], from now.
    fn begin(&mut self, anim: usize, who: Fighter, target: Fighter, impact: Impact) -> Option<Sfx> {
        let (phase, sound) = self.stage(anim, who, target, impact);
        self.phase = phase;
        sound
    }

    /// The animation `played` plays, between where everyone stands.
    fn play(&self, played: &Played) -> Play {
        let to = self.middle(played.target);
        let foes = match played.target {
            Fighter::Party(_) => (0..MAX_PARTY)
                .filter(|&m| played.at & 1 << m != 0)
                .map(|m| (m, self.middle(Fighter::Party(m))))
                .collect(),
            Fighter::Enemy(_) => self.middles(played.at),
        };
        Play::new(played.anim, (self.middle(played.who), to), foes)
    }

    /// Living enemies' indices: weak points only through Scan★.
    fn targets(&self) -> impl Iterator<Item = usize> + '_ {
        (0..self.enemies.len())
            .filter(|&i| self.enemies[i].hp > 0 && (!self.enemies[i].weak || self.focus.is_some()))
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
        let kind = self.enemies[e].def.weak_point.map(kind_of);
        (0..self.enemies.len()).filter(move |&w| {
            let enemy = &self.enemies[w];
            enemy.weak && kind.is_some_and(|k| core::ptr::eq(k, enemy.def))
        })
    }

    /// Whether `who` is a weak point, see [`Enemy::weak`].
    fn weak(&self, who: Fighter) -> bool {
        matches!(who, Fighter::Enemy(e) if self.enemies.get(e).is_some_and(|e| e.weak))
    }

    /// Party member `m`'s technique's damage to monster `e`: `power` in a
    /// hundred of a plain strike's.
    fn tech_damage(&mut self, m: usize, e: usize, power: u16, party: &Party) -> u16 {
        let attack = self.attack(m, party);
        let damage = u32::from(self.damage(attack, self.defense(e))) * u32::from(power) / 100;
        (damage as u16).max(1)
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
        self.shake = self.shake.saturating_sub(1);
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
                Command::Defend | Command::Use | Command::Return => QUICK_RANK,
            }),
            Phase::Skill(cursor) => skill_list(party, m).get(cursor).map(|&(s, ..)| skill(s)),
            Phase::Call(s) => Some(skill(s)),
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
                if pressed.a && commands[cursor] == Command::Return {
                    sound = Some(self.send_home(member));
                } else if pressed.a {
                    sound = Some(Sfx::Cursor);
                    self.phase = match commands[cursor] {
                        Command::Return => self.phase,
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
                    } else if SKILLS[skill].kind == Kind::Call {
                        self.calling = Some(case::Calling::default());
                        self.phase = Phase::Call(skill);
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
                    let blast = Impact::Blast {
                        damage,
                        spell: None,
                    };
                    let foe = Fighter::Enemy(target);
                    (self.phase, sound) = self.stage_at(ANIM_BLAST, (who, foe), hit, blast);
                } else if let (true, Some(item)) = (pressed.a, item)
                    && let Effect::Spell(spell, damage) = ITEMS[item].effect
                {
                    self.items = None;
                    inventory[item] -= 1;
                    sound = self.begin(
                        SPELL_ANIMS[spell as usize],
                        Fighter::Party(member),
                        Fighter::Enemy(target),
                        Impact::spell(spell, damage),
                    );
                } else if pressed.a {
                    (self.phase, sound) = self.plain_attack(member, target, party);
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
            // A monster by its card; B goes back to the skills.
            Phase::Call(skill) => {
                let calling = self.calling.get_or_insert_with(Default::default);
                let (pick, sfx) = calling.update(pressed, cards);
                sound = sfx;
                if pick != case::Pick::Open {
                    self.calling = None;
                    self.phase = Phase::Skill(self.skill_cursor(party, member, skill));
                }
                if let case::Pick::Card(card) = pick {
                    let spells = party[member].spells();
                    let known = spells.iter().find(|&&(s, _)| s == skill);
                    let known = known.copied().unwrap_or((skill, None));
                    sound = self.call(party, member, known, (cards, card));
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
                        let anim = match before {
                            0 => ANIM_REVIVE,
                            _ => ANIM_HEAL,
                        };
                        sound = self.help(anim, self.turn, 1 << who, Impact::Aid);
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
                    (self.phase, sound) = self.plain_attack(0, 0, party);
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
            Phase::Show(_) if let Some(m) = self.leaving(party) => {
                sound = Some(self.send_home(m));
            }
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
            Phase::Act(played, ticks) => {
                let ticks = ticks + 1;
                self.phase = Phase::Act(played, ticks);
                sound = self.play_on(played, ticks, party, (inventory, cards), npcs);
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

    /// `played` goes on, `ticks` in: its sounds, what lands, and once it's
    /// over, what comes of it.
    fn play_on(
        &mut self,
        played: Played,
        ticks: u16,
        party: &mut Party,
        (inventory, cards): (&mut [u8], &mut cards::Collection),
        npcs: &mut [Npc],
    ) -> Option<Sfx> {
        let play = self.play(&played);
        let mut sound = None;
        for cue in play.cues(ticks) {
            match cue {
                Beat::Sound(n) => sound = Some(SFX_ALL[usize::from(n)]),
                Beat::Shake(ticks) => self.shake = ticks.into(),
                Beat::Flash => self.flash = FLASH_TICKS,
                _ => {}
            }
        }
        let (who, target) = (played.who, played.target);
        let everyone = (0..self.enemies.len())
            .map(Fighter::Enemy)
            .chain((0..party.len()).map(Fighter::Party));
        for (_, part) in play.hits().filter(|&(when, _)| when == ticks) {
            sound = match played.impact {
                Impact::Blast { .. } | Impact::Heal { .. } => {
                    let mut all = None;
                    for who in everyone.clone().filter(|&who| played.reaches(who)) {
                        let one = self.strikes(&played, who, part, party, inventory);
                        all = one.or(all);
                    }
                    all.or(sound)
                }
                Impact::Vanish => {
                    for e in (0..self.enemies.len()).filter(|&e| played.reaches(Fighter::Enemy(e)))
                    {
                        self.enemies[e].hp = 0;
                        let npc = &mut npcs[self.enemies[e].npc];
                        (npc.hidden, npc.beaten) = (true, true);
                    }
                    sound
                }
                Impact::Trade => {
                    self.trade_places(party);
                    sound
                }
                _ => self.strikes(&played, target, part, party, inventory),
            };
            // A Mirror turned it back: that plays now.
            if self.phase != Phase::Act(played, ticks) {
                return sound;
            }
        }
        for cut in everyone.filter(|&who| played.cut(who) == Some(ticks)) {
            sound = self.strikes(&played, cut, Part::WHOLE, party, inventory);
            // A Mirror turned it back: that plays now.
            if self.phase != Phase::Act(played, ticks) {
                return sound;
            }
        }
        if ticks < played.end {
            return sound;
        }
        let blow = match played.impact {
            Impact::Heal { .. } | Impact::Aid | Impact::Revive | Impact::Appear | Impact::Trade => {
                self.phase = self.after_act();
                return sound;
            }
            // What it left behind, in the bag right away.
            Impact::Vanish => {
                self.phase = Phase::Show(AFTER);
                return self.collect(inventory, cards).then_some(Sfx::Item);
            }
            Impact::Reflect {
                spell,
                caster,
                damage,
            } => {
                let back = Impact::Returned { spell, damage };
                return self.begin(SPELL_ANIMS[spell as usize], target, caster, back);
            }
            // To the one behind the Mirror, it was cast at them all the same.
            Impact::Returned { spell, .. } => {
                let (phase, sound) = self.after_hit(target, who, Blow::Spell(spell), party, npcs);
                self.phase = phase;
                return sound;
            }
            Impact::Blast { .. } | Impact::Tech { .. } => {
                let (phase, sound) = self.next_fall(who, party, npcs);
                self.phase = phase;
                return sound;
            }
            // Taken, it's gone as if beaten: nothing else.
            Impact::Steal { card: true, .. }
                if let Fighter::Enemy(e) = target
                    && self.enemies[e].captured =>
            {
                self.phase = self.fell(e);
                return None;
            }
            Impact::Strike { .. } if !self.missed => Blow::Landed,
            Impact::Spell { spell, .. } => Blow::Spell(spell),
            Impact::Strike { .. } | Impact::Steal { .. } => Blow::Other,
        };
        let (phase, sound) = self.after_hit(who, target, blow, party, npcs);
        self.phase = phase;
        sound
    }

    /// A `part` of what `played` does lands on `target`; the sound of it.
    fn strikes(
        &mut self,
        played: &Played,
        target: Fighter,
        part: Part,
        party: &mut Party,
        inventory: &mut [u8],
    ) -> Option<Sfx> {
        let who = played.who;
        match played.impact {
            // Someone beside the target of a monster's zone technique.
            Impact::Strike { .. } if target != played.target => {
                let beside = |&&(m, _): &&(usize, u16)| target == Fighter::Party(m);
                let &(_, damage) = self.splash.iter().find(beside)?;
                if !self.lands(who, target, party) {
                    self.popup(self.over(target), 0, Number::Miss);
                    return None;
                }
                Some(self.land(who, target, damage, party))
            }
            Impact::Strike {
                damage,
                critical,
                kill,
                drain,
            } => {
                if part.first() {
                    self.missed = !self.lands(who, target, party);
                    if self.missed {
                        self.popup(self.over(target), 0, Number::Miss);
                    }
                }
                if self.missed {
                    return None;
                }
                if let (true, Fighter::Enemy(e)) = (kill, target) {
                    if part.first() {
                        self.enemies[e].hp = 0;
                        self.popup(self.over(target), 0, Number::Death);
                    }
                    return Some(Sfx::Slash);
                }
                let damage = part.share(damage);
                // Too little to share out: the last has it all.
                if damage == 0 && !part.last() {
                    return None;
                }
                let sound = self.land(who, target, damage, party);
                if critical {
                    self.flash = FLASH_TICKS;
                }
                if let (true, Fighter::Enemy(e)) = (drain, who) {
                    let enemy = &mut self.enemies[e];
                    enemy.hp = (enemy.hp + damage).min(enemy.max_hp);
                    self.popup(self.over(who), damage, Number::Hp);
                }
                // One called: half of it.
                if drain && matches!(who, Fighter::Party(_)) {
                    self.mend(who, damage.div_ceil(2), party);
                }
                Some(sound)
            }
            // It's there to take once.
            Impact::Steal { .. } if !part.first() => None,
            Impact::Steal { card, snatch } => Some(match (target, snatch) {
                (Fighter::Enemy(e), _) if card => self.capture(e, party),
                (_, Some(item)) => self.snatch(who, item.into(), party, inventory),
                _ => self.steal(who, target, party, inventory),
            }),
            Impact::Spell {
                damage, sap: true, ..
            } => {
                self.saps(who, target, part.share(damage), party);
                Some(Sfx::Hit)
            }
            Impact::Spell { spell, damage, .. } => {
                // A Mirror on it: all of it back at the caster.
                if let (Fighter::Party(_), Fighter::Enemy(e)) = (who, target)
                    && self.enemies[e].mirror > 0
                {
                    let reflect = Impact::Reflect {
                        spell,
                        caster: who,
                        damage,
                    };
                    return self.begin(ANIM_REFLECT, target, target, reflect);
                }
                self.spell_lands(spell, who, target, (part.share(damage), part.last()), party);
                Some(Sfx::Hit)
            }
            Impact::Blast { damage, spell } => {
                let damage = part.share(damage);
                match spell {
                    Some(spell) => {
                        self.spell_lands(spell, who, target, (damage, part.last()), party);
                    }
                    None => _ = self.land(who, target, damage, party),
                }
                Some(Sfx::Hit)
            }
            Impact::Tech { power } => {
                if let (Fighter::Party(m), Fighter::Enemy(e)) = (who, target) {
                    let damage = part.share(self.tech_damage(m, e, power, party));
                    // A double's element counts, as a spell's.
                    match played.element {
                        Some(element) => {
                            self.spell_lands(element, who, target, (damage, part.last()), party);
                        }
                        None => _ = self.land(who, target, damage, party),
                    }
                }
                Some(Sfx::Slash)
            }
            Impact::Heal { hp } => {
                self.mend(target, part.share(hp), party);
                None
            }
            Impact::Returned { spell, damage } => {
                let part = (part.share(damage), part.last());
                self.spell_lands(spell, who, target, part, party);
                Some(Sfx::Hit)
            }
            Impact::Aid
            | Impact::Revive
            | Impact::Reflect { .. }
            | Impact::Vanish
            | Impact::Appear
            | Impact::Trade => None,
        }
    }

    /// `hp` HP back to `target`, the number showing what's given: one of
    /// the party's even past their most. What a spell gives practises it.
    fn mend(&mut self, target: Fighter, hp: u16, party: &mut Party) {
        match target {
            Fighter::Party(m) => {
                let had = party[m].hp;
                party[m].hp = had.saturating_add(hp).min(party[m].most_hp());
                let gave = party[m].hp - had;
                if matches!(self.turn, Fighter::Party(_)) {
                    self.practise(party, gave);
                }
                self.popup(self.spots[m], hp, Number::Hp);
            }
            Fighter::Enemy(e) => {
                let enemy = &mut self.enemies[e];
                enemy.hp = enemy.hp.saturating_add(hp).min(enemy.max_hp);
                let shown = hp.min(enemy.max_hp);
                self.popup(self.over(target), shown, Number::Hp);
            }
        }
    }

    /// `mp` MP drawn out of `target` for `who`: a monster's only taken, the
    /// party's theirs.
    fn saps(&mut self, who: Fighter, target: Fighter, mp: u16, party: &mut Party) {
        match (who, target) {
            (_, Fighter::Party(m)) => {
                let taken = mp.min(party[m].mp);
                party[m].mp -= taken;
                self.popup(self.spots[m], taken, Number::MpLost);
            }
            // A Mirror on it: nothing.
            (Fighter::Party(m), Fighter::Enemy(e)) if self.enemies[e].mirror == 0 => {
                let had = party[m].mp;
                party[m].mp = had.saturating_add(mp).min(party[m].most_mp());
                let drawn = party[m].mp - had;
                self.practise(party, drawn);
                self.popup(self.spots[m], mp, Number::Mp);
            }
            // Bounced back to a monster, it has none.
            _ => {}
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
                self.help(ANIM_BOOST, self.turn, boosted, Impact::Aid)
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
        }
        if let Some(boost) = boost {
            self.say(format_args!("All: {}!", boost.name()));
        }
        let sound = self.help(ANIM_HEAL, self.turn, standing(party), Impact::Aid);
        sound.unwrap_or(Sfx::Heal)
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
                self.stage(
                    ANIM_SLASH,
                    Fighter::Party(m),
                    Fighter::Enemy(e),
                    Impact::strike(damage),
                )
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
        match self.sparring {
            true => Phase::Show(AFTER),
            false => self.gone(e),
        }
    }

    /// Monster `e` goes up in smoke, its weak points with it.
    fn gone(&self, e: usize) -> Phase {
        let at = self.gone_with(e).fold(1 << e, |mask, w| mask | 1 << w);
        let who = Fighter::Enemy(e);
        self.stage_at(ANIM_VANISH, (who, who), at, Impact::Vanish).0
    }

    /// A spell lands, or a part of it. On one of the party, what they wear
    /// may halve it. On a monster, its element counts,
    /// and if it hurt, the `last` of it may leave a status
    /// ([`STATUS_CHANCE`]), but not on a boss.
    fn spell_lands(
        &mut self,
        spell: Spell,
        who: Fighter,
        target: Fighter,
        (damage, last): (u16, bool),
        party: &mut Party,
    ) {
        let damage = self.spread(damage);
        // A monster's own, bounced back, counts its element too.
        let e = match target {
            Fighter::Enemy(e) => e,
            Fighter::Party(m) => {
                let damage = party[m].resisted(spell, damage);
                self.land(who, target, damage, party);
                return;
            }
        };
        // Its Mirror sends the party's back at whoever cast it.
        if self.enemies[e].mirror > 0
            && let Fighter::Party(m) = who
        {
            let damage = party[m].resisted(spell, damage);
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
        if !last || damage == 0 || enemy.hp == 0 || enemy.def.boss {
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

    /// Got away, and running.
    pub fn fleeing(&self) -> bool {
        matches!(self.phase, Phase::Fled(_))
    }

    /// The battle's monster that is NPC `npc`, if any.
    pub fn enemy_of(&self, npc: usize) -> Option<usize> {
        self.enemies.iter().position(|e| e.npc == npc)
    }
}

impl Battle {}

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

/// A line of what winning brought, icons in it as characters, see
/// [`crate::rich`].
pub type Line = heapless::String<80>;

/// Ticks the party cheers once it's won, before it's over.
const WIN_POSE: usize = crate::TICKS_PER_SECOND as usize;
