//! What a script compiles to: a flat list of commands, [`Op`], with jumps,
//! which the game runs without allocating.

use embedded_graphics::prelude::Point;

use crate::{Boost, Pose};

/// The event the game triggers itself, as the last monster on a map is
/// beaten: `(on event cleared …)`.
pub const CLEARED: &str = "cleared";
/// The event of someone a song brings, `(map (visit map who))`.
pub const VISIT: &str = "visit";
/// The event of everyone on a map as rain starts there, or the party comes
/// while it rains: `(on event rain …)`.
pub const RAIN: &str = "rain";
/// The events the game triggers itself.
pub const BY_GAME: [&str; 3] = [CLEARED, VISIT, RAIN];

/// A script's command, one of a list that jumps go about in.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[cfg_attr(feature = "bake", derive(databake::Bake), databake(path = defs))]
pub enum Op {
    Say(&'static str),
    /// What Scan reads in a mind: said in a thought bubble.
    Think(&'static str),
    /// Lines in a big window, one to a line, see [`PAGE_LINES`].
    Page(&'static str),
    /// Direction and number of tiles.
    Walk(Dir, u8),
    /// The same, running, as fast as the party runs.
    Run(Dir, u8),
    Face(Dir),
    FacePlayer,
    /// Ticks.
    Wait(u16),
    Set(u16),
    Clear(u16),
    /// A `here:` name holds this number from now on, or this item, see
    /// [`Num::Held`].
    Hold(u16, Num),
    HoldItem(u16, Thing),
    /// Item and count.
    Give(u16, Num),
    /// The same of one only known as it's played.
    GiveThing(Thing, Num),
    /// What's written of it in `items.lisp`, said.
    Describe(u16),
    Take(u16, Num),
    TakeThing(Thing, Num),
    /// A card and how many; only taken in with the Cards (`card-case`).
    GiveCard(u16, Num),
    /// Jump to `target` if the flag equals `value`.
    JumpIf {
        flag: u16,
        value: bool,
        target: u16,
    },
    /// Jump to `target` if having at least `count` of the item equals `value`.
    JumpIfHas {
        item: u16,
        count: u8,
        value: bool,
        target: u16,
    },
    /// Jump to `target` if `left cmp right` equals `value`.
    JumpIfCompare {
        left: Num,
        cmp: Cmp,
        right: Num,
        value: bool,
        target: u16,
    },
    /// Jump to `target` if the character being in the party equals `value`.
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
    /// Jump to `target` if the item picked by the last `Use` being `item`
    /// equals `value`.
    JumpIfPicked {
        item: u16,
        value: bool,
        target: u16,
    },
    /// Jump to `target` if having the Cards and a hand's worth of cards
    /// to play equals `value`.
    JumpIfCards {
        value: bool,
        target: u16,
    },
    /// Jump to `target` if having every card there is, or `card` if given,
    /// equals `value`.
    JumpIfAllCards {
        card: Option<u16>,
        value: bool,
        target: u16,
    },
    /// Jump to `target` if there being Scales to pay for cards set free,
    /// and room for some, equals `value`.
    JumpIfFreed {
        value: bool,
        target: u16,
    },
    /// Jump to `target` if having caught `item`, as the Fishing Log has it,
    /// equals `value`.
    JumpIfCaught {
        item: u16,
        value: bool,
        target: u16,
    },
    /// A monster's: the battle is over, nobody won.
    EndBattle,
    /// The NPC with this name does what comes next, up to its `End`, right
    /// away; the script goes on at `end` once they're done.
    With {
        npc: &'static str,
        end: u16,
    },
    /// Every NPC on the map with an `(on event name …)` runs it: right
    /// away in a map's script, once the battle's over in a monster's.
    Trigger(&'static str),
    /// Jump to `target` if having won the last `Fight` or `Cards` equals
    /// `value`.
    JumpIfWon {
        value: bool,
        target: u16,
    },
    /// Jump to `target` if having lost it equals `value`: not winning isn't
    /// losing when the player ran away, backed out or drew.
    JumpIfLost {
        value: bool,
        target: u16,
    },
    /// Jump to `target` if the leader standing on the NPC, a place on the
    /// map, equals `value`.
    JumpIfOn {
        value: bool,
        target: u16,
    },
    /// Jump to `target` if the party having no room for more equals
    /// `value`.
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
    /// A character in the party learns their limit break, its gauge full; or
    /// has it full again.
    LearnLimit(u16),
    /// Jump to `target` if a roll coming in under `percent` in a hundred
    /// equals `value`.
    JumpIfChance {
        percent: u8,
        value: bool,
        target: u16,
    },
    /// A monster's: jump to `target` if being alone equals `value`: the
    /// others there were have all fallen, and with `turns` above 0, this is
    /// its `turns`th turn like that.
    JumpIfAlone {
        turns: u8,
        value: bool,
        target: u16,
    },
    /// A monster's: jump to `target` if its HP being under `percent` of
    /// its most equals `value`.
    JumpIfHpBelow {
        percent: u8,
        value: bool,
        target: u16,
    },
    /// A monster's: jump to `target` if its point of this kind standing
    /// equals `value`.
    JumpIfPoint {
        monster: u16,
        value: bool,
        target: u16,
    },
    /// A monster's own flags, `self:name`, numbered for all of them: set,
    /// cleared, or jump to `target` if it being set equals `value`.
    SetSelf(u8),
    ClearSelf(u8),
    JumpIfSelf {
        flag: u8,
        value: bool,
        target: u16,
    },
    /// Goes on with one of the next this many ops, `Jump`s, at random.
    OneOf(u16),
    /// A tile's step in a free direction, at random, staying this many tiles
    /// from where the NPC started.
    Wander(u8),
    /// A monster busy for so many ticks: dozing, eating, dancing or
    /// chatting, which changes what it sees.
    Idle(Idle, u16),
    Jump(u16),
    End,
    /// Shows the text with a choice of the `Choice`s right after it, then
    /// jumps to the chosen one's target; with one of its own, B picks none
    /// of them and jumps there.
    Ask(&'static str, Option<u16>),
    Choice(&'static str, u16),
    /// Shows the text with a keypad for a code this long, then jumps to the
    /// target of the `Key` right after it that's entered, or goes on past
    /// them.
    Code(&'static str, u8),
    /// Asks for an amount, of money or an item; [`Num::Offered`] is what's
    /// picked. Backed out of, it's none, and the script goes on at
    /// `otherwise`, or ends without.
    AskAmount {
        text: &'static str,
        amounts: &'static Amounts,
        otherwise: Option<u16>,
    },
    /// A code's buttons, see [`NOTES`].
    Key(&'static [u8], u16),
    /// Notes a favour, or the main goal, in the journal.
    Errand(u16),
    /// The favour with this id is done, if it's in the journal.
    Done(u16),
    /// Adds a character to the party.
    Join(u16),
    /// Walks these tiles that way, or runs, looking another way all along.
    Sidle {
        dir: Dir,
        look: Dir,
        tiles: u8,
        run: bool,
    },
    /// Walks to the point with this name on the NPC's map, the way found
    /// around what's in it.
    WalkTo(u16),
    /// The same, three times as fast.
    RunTo(u16),
    /// The NPC hops, or this character in the party.
    Hop(Option<u16>),
    /// The screen shakes for this many ticks, the script going on.
    Shake(u16),
    /// What's on the map turns to these colours, slowly, the script going
    /// on: red, green and blue, how much of each stays, of 255.
    Tint([u8; 3]),
    /// Jump to `target` if no sound playing equals `value`.
    JumpIfQuiet {
        value: bool,
        target: u16,
    },
    /// For a scene: the party stands side by side, facing the leader's
    /// way, till the player walks.
    Spread,
    /// For a scene: the party turns to this character among them, and they
    /// to the leader, till the player walks.
    TurnTo(u16),
    /// Takes a character out of the party, but never the leader; their gear
    /// goes in the bag.
    Leave(u16),
    /// Removes the NPC from the map.
    Hide,
    /// The same, in a puff of smoke.
    Vanish,
    /// A bubble over the NPC's head for a moment, `EMOTES[n]`, or over a
    /// party member's, this character.
    Emote(u8, Option<u16>),
    /// A number in a bubble over the NPC's head, or the leader's, till the
    /// next one; none at all without a number.
    Bubble {
        number: Option<Num>,
        leader: bool,
    },
    /// Notes rising over the NPC's head, as it plays.
    Notes,
    /// Something that shouldn't happen: told on the console where there's
    /// one, for finding script mistakes.
    Trap(&'static str),
    /// A note on the console where there's one, nothing wrong: to follow
    /// what a script does.
    Log(&'static str),
    /// Brings it back.
    Show,
    /// Restores everyone's HP and MP.
    Heal,
    /// Opens the save screen.
    Save,
    /// The place by this NPC is one the party can go back to, see
    /// [`Op::Travel`]: this one of the list the build makes.
    Waypoint(u16),
    /// Lists the waypoints been to, and takes the party to the one picked.
    Travel,
    /// Lists the game's flags, to set and clear: for trying things out.
    Flags,
    /// The screen fades to this many eighths of the light, 0 dark, 8 as
    /// usual; waits until it has.
    Fade(u8),
    /// The screen flashes white.
    Flash,
    /// The leader sleeps in this bed: the screen fades out and back in.
    Sleep,
    /// The leader wakes up in this bed: the screen, dark until what's said
    /// next is read, fades in and they get up.
    Wake,
    /// The leader wakes up in the bed nearest the point named in a map,
    /// taken there in the dark, and gets up to the point; the script ends
    /// there, as with `Warp`. The build resolves the names.
    WakeAt(u16),
    /// Gold for the party.
    GiveGold(Num),
    /// Takes this much money, or all there is.
    TakeGold(Num),
    /// Plays a sound effect.
    Sound(u16),
    /// Opens the Pan Flute to play song `song` after its notes shown;
    /// played right, its `flag` is set. Waits till it's put away.
    Teach {
        song: u16,
        flag: u16,
    },
    /// Opens a shop selling these items for gold, at these prices, so many
    /// in a hundred off.
    Shop(&'static [(u16, u16)], Num),
    /// The same with `some` more of these, others after each night's sleep.
    ShopSome {
        wares: &'static [(u16, u16)],
        some: u8,
        of: &'static [(u16, u16)],
        off: Num,
    },
    /// Opens a shop selling these items for Scales, the same.
    ScaleShop(&'static [(u16, u16)], Num),
    /// Opens the Cards to give them away, each for its strength in Scales.
    GiveCards,
    /// The player teaches a monster of their Cards a skill, for scrolls of
    /// it, or backs out: then the script ends.
    TeachMonsters,
    /// Whoever cast Steal picks from their pockets, till they back out or
    /// the tries are up; or they're caught: then `caught`.
    Steals {
        pockets: &'static Pockets,
        caught: u16,
    },
    /// Moves whoever cast, or the leader, `by` towards what's at `home` in
    /// [`Affinities`](crate::Affinities), and the rest of the party half as
    /// far.
    Sway {
        home: u8,
        by: i8,
    },
    /// The player picks one of these weapons to have forged, at these
    /// prices, or nothing: then `otherwise`, or the script ends.
    Forge {
        wares: &'static [(u16, u16)],
        otherwise: Option<u16>,
    },
    /// The weapon picked is theirs, what it's forged from used up; `free`,
    /// but for the gold.
    Forged {
        free: bool,
    },
    /// Opens the cookbook to cook from; once it's closed, the script goes on.
    Cookbook,
    /// Gives the Scales the cards set free are worth, as many as fit in the
    /// bag; the rest stay owed.
    PayFreed,
    /// The party stands in a pose on the map, `None` as usual.
    Pose(Option<Pose>),
    /// The NPC itself stands in a pose, `None` as usual.
    Stance(Option<Pose>),
    /// The camera follows the NPC with this name, `None` the party again.
    Camera(Option<&'static str>),
    /// The party gets into the NPC with this name and goes where it goes,
    /// or where the player steers it, over water; `None` out of it again.
    Ride(Option<&'static str>, bool),
    /// Plays this music track, `None` the map's own; the one playing
    /// already goes on.
    Music(Option<u16>),
    /// The map's weather from now till it's left: so many clouds' shadows,
    /// rain or not, so many falling leaves.
    Clouds(u8),
    Rain(bool),
    Leaves(u8),
    /// Asks the player to pick one of these items from the bag, with
    /// `title` instead of "Use what?"; the script goes on if they do, and
    /// if they don't it jumps to `otherwise`, or stops without one. An item
    /// in `pairs` can only be picked with one to go with it in the bag.
    Use {
        items: &'static [u16],
        title: Option<&'static str>,
        otherwise: Option<u16>,
        pairs: &'static [(u16, u16)],
    },
    /// Asks the player to cast one of these spells, or use a scroll that
    /// teaches one (`scrolls`); the picker takes the scroll or the MP. Then
    /// as `Use`, with the spell as what was picked.
    AskCast {
        spells: &'static [u16],
        scrolls: &'static [u16],
        otherwise: Option<u16>,
    },
    /// Jump to `target` if having a scroll for `spell` in the bag, or
    /// someone in the party knowing it, equals `value`.
    JumpIfCanCast {
        spell: u16,
        value: bool,
        target: u16,
    },
    /// Jump to `target` if whoever acts on this event is done with it.
    JumpIfOver {
        event: &'static str,
        value: bool,
        target: u16,
    },
    /// Jump to `target` if nothing's on its way or fading on the screen.
    JumpIfCalm {
        value: bool,
        target: u16,
    },
    /// Simon says: so many buttons shown over the NPC's head one after
    /// another, the first `keys` of the flute's notes picked at random,
    /// then asked for on the keypad with this text; won if they're right.
    Simon {
        text: &'static str,
        count: u8,
        keys: u8,
    },
    /// A chest's lid, open until the talk is over, or till `Close`.
    Open,
    Close,
    /// Keeps the player from walking away until the talk is over, or till
    /// `Unlock`, the end of the block it's in; whether they may skip it from
    /// here on.
    Lock(bool),
    Unlock,
    /// Takes the player to the point named in a map (file name without
    /// `.tmx`), as a warp object does. The build resolves the names.
    Warp(u16),
    /// A `spot:` name holds the place from now on; and as `Warp`, there, or
    /// with none held, to the place `otherwise`.
    SetSpot {
        spot: u16,
        place: u16,
    },
    WarpSpot {
        spot: u16,
        otherwise: u16,
    },
    /// The leader walks to the point with this name on the NPC's map, the
    /// party following; waits until they're there.
    Lead(u16),
    /// A spark runs along the line (a polyline) with this name on the
    /// NPC's map, as far as a plate that's not pressed; waits until it's
    /// done.
    Spark(u16),
    /// A battle against the NPC with this name on the map, as this monster;
    /// losing it isn't the end of the game, unless it's `deadly`; with
    /// `one`, for one of the party alone, whom the player picks; for `practice`,
    /// it takes nothing and brings nothing.
    Fight {
        npc: &'static str,
        monster: u16,
        deadly: bool,
        one: bool,
        practice: bool,
    },
    /// A game of cards against `who`, with a hand from `deck` (cards) and
    /// as well as `skill` (0 to 3) allows: from the first, growing with
    /// wins against them up to the second; the winner takes a card unless
    /// it's `friendly`. Waits until it's over.
    Cards {
        who: &'static str,
        deck: &'static [u16],
        skill: (u8, u8),
        rules: Rules,
    },
    /// A game of liar's dice, against someone as good as the one of
    /// `levels` the player's got to, see [`DiceLevel`], with so many dice
    /// each to begin with; the first round with the cups off in a
    /// `lesson`. Waits until it's over.
    Dice {
        levels: &'static [DiceLevel],
        each: u8,
        lesson: bool,
    },
    /// A monster's action, ending its script: a strike at someone in the
    /// party, or the one who attacked it, so hard, in a hundred of its
    /// attack.
    Attack(u16),
    /// A monster's action: a skill from skills.lisp, by number, as strong
    /// as the party's just learnt. What helps goes to its own side, only
    /// if there's anyone to help, else the script goes on.
    Skill(u16),
    /// A monster braces itself: twice the defense till its next turn.
    Defend,
    /// A monster takes this item for good, from the bag or off whoever
    /// wears it: a scene's theft, always landing.
    Snatch(u16),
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
    /// Another monster comes, beside it, with its full HP.
    Summon(u16),
    /// The monster of this kind in the battle, if any, loses so much HP:
    /// a weak point passing a blow on.
    Hurt {
        monster: u16,
        damage: Num,
    },
    /// What's on it goes: its Mirror, its boost.
    Dispel,
    /// Whoever of the party last gave it something, or did what it offers,
    /// gets a dish's boost for so many of their turns.
    Boost {
        boost: Boost,
        turns: u8,
    },
    /// From now on, on `who`'s turn (anyone's, if none), the party can do
    /// this by Left, `word` beside the arrow: pointed `at` whom it's for, for
    /// the turn. What it does then follows, an `End` after it; the script
    /// goes on at `end`.
    Offer {
        word: &'static str,
        who: Option<u16>,
        at: Offered,
        end: u16,
    },
    /// Another of its kind comes beside it, each with half its HP, or
    /// `full`, the new one with all.
    Split {
        full: bool,
    },
    /// A monster uses an item: food heals its side, a scroll hits the
    /// party.
    UseOwn(u16),
    /// A monster runs away: gone, without leaving anything.
    Flee,
    /// A monster leaves in a puff of smoke, beaten as if it had fallen:
    /// its AP, gold and drops (its `(on dead …)` section's) the party's.
    Retreat,
    /// A monster's: it may leave `item` behind, `chance` in a hundred.
    Drop {
        item: u16,
        chance: u8,
    },
    /// The same for a card.
    DropCard {
        card: u16,
        chance: u8,
    },
}

/// A number: a constant, the money there is, how many of an item are in
/// the bag, what's held, or two worked out.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[cfg_attr(feature = "bake", derive(databake::Bake), databake(path = defs))]
pub enum Num {
    Int(u32),
    Money,
    /// Which day it is, from 1: the nights slept and one.
    Day,
    /// How well the last song on the Pan Flute was played, see
    /// [`crate::melody::Grade::points`].
    Grade,
    /// The amount picked last, see [`Op::AskAmount`].
    Offered,
    /// The level whoever plays dice plays at, from 0, see [`Op::Dice`].
    DiceLevel,
    Count(u16),
    /// What a name holds: a number, 0 to begin with; an item's is
    /// one more than its place in the list, 0 for none.
    Held(u16),
    /// What `items.lisp` has of an item, or this for one without, or none.
    Of(Property, Thing, u32),
    /// A monster's: its turn, from 1.
    Turn,
    /// A monster's, in `(on hit …)`: the damage of the blow that hit it.
    Damage,
    Calc(Calc, &'static Num, &'static Num),
}

/// A number `items.lisp` may have of an item, for `(get item property)`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[cfg_attr(feature = "bake", derive(databake::Bake), databake(path = defs))]
pub enum Property {
    /// What shops ask for it.
    Price,
    /// How many of what it grows come of it.
    Yield,
}

/// An item: one by its number, one only known as it's played, or none.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[cfg_attr(feature = "bake", derive(databake::Bake), databake(path = defs))]
pub enum Thing {
    Item(u16),
    /// What a name holds, see [`Num::Held`].
    Held(u16),
    /// What the player picked last, see [`Op::Use`].
    Picked,
    /// What grows of it, or this of one nothing grows of.
    Grows(&'static Thing, Option<u16>),
}

impl Op {
    /// Where it may jump to, by number in the list.
    pub fn target(&mut self) -> Option<&mut u16> {
        match self {
            Op::Jump(target)
            | Op::With { end: target, .. }
            | Op::Choice(_, target)
            | Op::Key(_, target)
            | Op::JumpIf { target, .. }
            | Op::JumpIfHas { target, .. }
            | Op::JumpIfCompare { target, .. }
            | Op::JumpIfMember { target, .. }
            | Op::JumpIfWorn { target, .. }
            | Op::JumpIfPicked { target, .. }
            | Op::JumpIfCards { target, .. }
            | Op::JumpIfAllCards { target, .. }
            | Op::JumpIfFreed { target, .. }
            | Op::JumpIfCaught { target, .. }
            | Op::JumpIfWon { target, .. }
            | Op::JumpIfLost { target, .. }
            | Op::JumpIfOn { target, .. }
            | Op::JumpIfFull { target, .. }
            | Op::JumpIfCursed { target, .. }
            | Op::JumpIfChance { target, .. }
            | Op::JumpIfAlone { target, .. }
            | Op::JumpIfHpBelow { target, .. }
            | Op::JumpIfPoint { target, .. }
            | Op::Offer { end: target, .. }
            | Op::JumpIfSelf { target, .. }
            | Op::JumpIfCanCast { target, .. }
            | Op::Steals { caught: target, .. }
            | Op::JumpIfOver { target, .. }
            | Op::JumpIfCalm { target, .. }
            | Op::JumpIfQuiet { target, .. } => Some(target),
            Op::Ask(_, otherwise)
            | Op::Use { otherwise, .. }
            | Op::AskCast { otherwise, .. }
            | Op::AskAmount { otherwise, .. }
            | Op::Forge { otherwise, .. } => otherwise.as_mut(),
            _ => None,
        }
    }
}

impl Num {
    /// What it comes to, `leaf` saying what each number not worked out
    /// is; `None` for a division by 0.
    pub fn value(self, leaf: &impl Fn(Num) -> u32) -> Option<u32> {
        match self {
            Num::Calc(calc, a, b) => calc.apply(a.value(leaf)?, b.value(leaf)?),
            n => Some(leaf(n)),
        }
    }
}

/// What someone has that can be stolen, see [`Op::Steals`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[cfg_attr(feature = "bake", derive(databake::Bake), databake(path = defs))]
pub struct Pockets {
    /// Whose, by a hash of `map:object`: what's gone from them is saved by
    /// it.
    pub who: u32,
    /// How often it can be tried, ever.
    pub tries: u8,
    /// What's in them, and how likely each is to be had, in a hundred.
    pub things: &'static [(Loot, u8)],
}

/// What can be stolen from someone.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[cfg_attr(feature = "bake", derive(databake::Bake), databake(path = defs))]
pub enum Loot {
    /// Index into `ITEMS`.
    Item(u16),
    /// Index into `CARDS`.
    Card(u16),
    Gold(u16),
}

/// What [`Op::AskAmount`] asks for: at least and at most so much, or what
/// there is, `usual` to begin with, going up and down by `step`, or by
/// the least; and what B does, in a word.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[cfg_attr(feature = "bake", derive(databake::Bake), databake(path = defs))]
pub struct Amounts {
    /// Of this item, or of money.
    pub item: Option<u16>,
    pub least: Num,
    pub usual: Num,
    pub most: Num,
    pub step: Option<Num>,
    pub back: &'static str,
}

/// Working two numbers out: never below 0 nor past the most there can be;
/// a division rounds down.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[cfg_attr(feature = "bake", derive(databake::Bake), databake(path = defs))]
pub enum Calc {
    Add,
    Sub,
    Mul,
    Div,
    Rem,
}

impl Calc {
    /// `a` and `b` worked out; `None` for a division by 0.
    pub fn apply(self, a: u32, b: u32) -> Option<u32> {
        match self {
            Calc::Add => Some(a.saturating_add(b)),
            Calc::Sub => Some(a.saturating_sub(b)),
            Calc::Mul => Some(a.saturating_mul(b)),
            Calc::Div => a.checked_div(b),
            Calc::Rem => a.checked_rem(b),
        }
    }
}

/// How a condition compares two numbers.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[cfg_attr(feature = "bake", derive(databake::Bake), databake(path = defs))]
pub enum Cmp {
    Lt,
    Le,
    Gt,
    Ge,
    Eq,
}

impl Cmp {
    /// Whether `a` compares so to `b`.
    pub fn holds(self, a: u32, b: u32) -> bool {
        match self {
            Cmp::Lt => a < b,
            Cmp::Le => a <= b,
            Cmp::Gt => a > b,
            Cmp::Ge => a >= b,
            Cmp::Eq => a == b,
        }
    }
}

/// Whom a monster's action is at, instead of as usual: the last of the
/// party to attack it, the last to give it an item, or anyone.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[cfg_attr(feature = "bake", derive(databake::Bake), databake(path = defs))]
pub enum Aim {
    Last,
    Giver,
    Random,
}

/// Whom something offered in battle is for: the whole party, the monster
/// offering it, or a point of its, by its kind.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[cfg_attr(feature = "bake", derive(databake::Bake), databake(path = defs))]
pub enum Offered {
    Party,
    Own,
    Point(u16),
}

impl Aim {
    pub fn named(name: &str) -> Option<Aim> {
        match name {
            "last" => Some(Aim::Last),
            "giver" => Some(Aim::Giver),
            "random" => Some(Aim::Random),
            _ => None,
        }
    }
}

/// What a monster is busy with on the map, for a while: `(doze …)`,
/// `(eat …)`, `(dance …)` or `(chat …)`. It changes what it sees, see
/// [`Npc::sight`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[cfg_attr(feature = "bake", derive(databake::Bake), databake(path = defs))]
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

/// The rules a game of cards is played by, any of them.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord)]
#[cfg_attr(feature = "bake", derive(databake::Bake), databake(path = defs))]
pub struct Rules {
    /// No card changes hands, nor do the player's learn anything.
    pub friendly: bool,
    /// Both hands are shown.
    pub open: bool,
    /// After a draw it goes on, each with the cards that are theirs on the
    /// board, till someone wins.
    pub sudden_death: bool,
    /// How many levels up the opponent's cards are from the start.
    pub level: u8,
}

impl Rules {
    /// Cards change hands, nothing else.
    pub const KEEPS: Rules = Rules {
        friendly: false,
        open: false,
        sudden_death: false,
        level: 0,
    };
}

/// How someone plays liar's dice, each in percent: how often they bid as if
/// they had dice they don't; how much likelier than by chance they take each
/// of the player's hidden dice to show a number the player bid; how likely
/// a bid has to be, less than that and they call it a lie; and how often
/// they sweat over a bid of their own that's likelier false than not.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
#[cfg_attr(feature = "bake", derive(databake::Bake), databake(path = defs))]
pub struct DiceLevel {
    pub bluff: u8,
    pub trust: u8,
    pub call: u8,
    pub sweat: u8,
}

/// The most dice each begins a game of liar's dice with, and as many
/// unless said.
pub const MOST_DICE: u8 = 3;

/// A way to go or face.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[cfg_attr(feature = "bake", derive(databake::Bake), databake(path = defs))]
pub enum Dir {
    Up,
    Down,
    Left,
    Right,
}

impl Dir {
    pub fn opposite(self) -> Self {
        match self {
            Dir::Up => Dir::Down,
            Dir::Down => Dir::Up,
            Dir::Left => Dir::Right,
            Dir::Right => Dir::Left,
        }
    }

    /// How it looks from behind, in a mirror up the map: only up and down
    /// change.
    pub fn mirrored(self) -> Self {
        match self {
            Dir::Up | Dir::Down => self.opposite(),
            _ => self,
        }
    }

    pub fn delta(self) -> Point {
        match self {
            Dir::Up => Point::new(0, -1),
            Dir::Down => Point::new(0, 1),
            Dir::Left => Point::new(-1, 0),
            Dir::Right => Point::new(1, 0),
        }
    }

    /// Direction from `from` to `to` along the longer axis.
    pub fn towards(from: Point, to: Point) -> Dir {
        let d = to - from;
        match (d.x.abs() > d.y.abs(), d.x < 0, d.y < 0) {
            (true, true, _) => Dir::Left,
            (true, false, _) => Dir::Right,
            (false, _, true) => Dir::Up,
            (false, _, false) => Dir::Down,
        }
    }
}
