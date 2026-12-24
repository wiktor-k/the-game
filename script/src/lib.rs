//! Compiler for NPC scripts, run by `game/build.rs`.
//!
//! Scripts are S-expressions with a section per event:
//!
//! ```text
//! (on start
//!   (loop (walk left 2) (wait 60) (walk right 2)))
//! (on interact
//!   (face player)
//!   (if met-old-man
//!     (say "Still here?")
//!     (do (say "Hello!") (set met-old-man))))
//! ```
//!
//! They compile to a flat list of [`Op`]s with jumps, which the game runs
//! without allocating. Flag, item and character names become numbers; items
//! and characters must be defined in their lists (see [`items`] and
//! [`characters`]). See `README.md` here for the language.

mod anims;
mod fmt;
mod include;
mod read;

pub use anims::{ANIMS, Anim, AnimPose, AnimStep, Anims, Fx, anims};
pub use fmt::{format, format_tmx};
pub use include::{Included, include};
pub use read::{Expr, Pos, read};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Dir {
    Up,
    Down,
    Left,
    Right,
}

/// The rules a game of cards is played by, any of them.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Rules {
    /// No card changes hands, nor do the player's learn anything.
    pub friendly: bool,
    /// Both hands are shown.
    pub open: bool,
    /// After a draw it goes on, each with the cards that are theirs on the
    /// board, till someone wins.
    pub sudden_death: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Op {
    Say(String),
    /// What Scan reads in a mind: said in a thought bubble.
    Think(String),
    /// Lines in a big window, one to a line, see [`PAGE_LINES`].
    Page(String),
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
    /// Item and count.
    Give(u16, u8),
    Take(u16, u8),
    /// A card and how many; only taken in with the Cards (`card-case`).
    GiveCard(u16, u8),
    /// Jump to `target` if the flag equals `value`.
    JumpIf {
        flag: u16,
        value: bool,
        target: usize,
    },
    /// Jump to `target` if having at least `count` of the item equals `value`.
    JumpIfHas {
        item: u16,
        count: u8,
        value: bool,
        target: usize,
    },
    /// Jump to `target` if `left cmp right` equals `value`.
    JumpIfCompare {
        left: Num,
        cmp: Cmp,
        right: Num,
        value: bool,
        target: usize,
    },
    /// Jump to `target` if the character being in the party equals `value`.
    JumpIfMember {
        member: u16,
        value: bool,
        target: usize,
    },
    /// Jump to `target` if someone in the party wearing `item` equals
    /// `value`.
    JumpIfWorn {
        item: u16,
        value: bool,
        target: usize,
    },
    /// Jump to `target` if the item picked by the last `Use` being `item`
    /// equals `value`.
    JumpIfPicked {
        item: u16,
        value: bool,
        target: usize,
    },
    /// Jump to `target` if having the Cards and a hand's worth of cards
    /// to play equals `value`.
    JumpIfCards {
        value: bool,
        target: usize,
    },
    /// Jump to `target` if having every card there is, or `card` if given,
    /// equals `value`.
    JumpIfAllCards {
        card: Option<u16>,
        value: bool,
        target: usize,
    },
    /// A monster's: the battle is over, nobody won.
    EndBattle,
    /// Every NPC on the map with an `(on event name …)` runs it: right
    /// away in a map's script, once the battle's over in a monster's.
    Trigger(String),
    /// Jump to `target` if having won the last `Fight` or `Cards` equals
    /// `value`.
    JumpIfWon {
        value: bool,
        target: usize,
    },
    /// Jump to `target` if having lost it equals `value`: not winning isn't
    /// losing when the player ran away, backed out or drew.
    JumpIfLost {
        value: bool,
        target: usize,
    },
    /// Jump to `target` if the leader standing on the NPC, a place on the
    /// map, equals `value`.
    JumpIfOn {
        value: bool,
        target: usize,
    },
    /// Jump to `target` if the party having no room for more equals
    /// `value`.
    JumpIfFull {
        value: bool,
        target: usize,
    },
    /// Jump to `target` if anyone in the party wearing something cursed
    /// equals `value`.
    JumpIfCursed {
        value: bool,
        target: usize,
    },
    /// Takes off anything cursed the party wears, into the bag.
    LiftCurse,
    /// Jump to `target` if a roll coming in under `percent` in a hundred
    /// equals `value`.
    JumpIfChance {
        percent: u8,
        value: bool,
        target: usize,
    },
    /// A monster's: jump to `target` if being alone equals `value`: the
    /// others there were have all fallen, and with `turns` above 0, this is
    /// its `turns`th turn like that.
    JumpIfAlone {
        turns: u8,
        value: bool,
        target: usize,
    },
    /// A monster's: jump to `target` if its HP being under `percent` of
    /// its most equals `value`.
    JumpIfHpBelow {
        percent: u8,
        value: bool,
        target: usize,
    },
    /// A monster's own flags, `self:name`, numbered in its script: set,
    /// cleared, or jump to `target` if it being set equals `value`.
    SetSelf(u8),
    ClearSelf(u8),
    JumpIfSelf {
        flag: u8,
        value: bool,
        target: usize,
    },
    /// Goes on with one of the next this many ops, `Jump`s, at random.
    OneOf(u16),
    /// A tile's step in a free direction, at random, staying this many tiles
    /// from where the NPC started.
    Wander(u8),
    /// A monster busy for so many ticks: dozing, eating, dancing or
    /// chatting, which changes what it sees.
    Idle(Idle, u16),
    Jump(usize),
    End,
    /// Shows the text with a choice of the `Choice`s right after it, then
    /// jumps to the chosen one's target.
    Ask(String),
    Choice(String, usize),
    /// Shows the text with a keypad for a code this long, then jumps to the
    /// target of the `Key` right after it that's entered, or goes on past
    /// them.
    Code(String, u8),
    /// A code's buttons, see [`NOTES`].
    Key(Vec<u8>, usize),
    /// Notes a favour, or the main goal, in the journal.
    Errand(Errand),
    /// The favour with this id is done, if it's in the journal.
    Done(String),
    /// Adds a character to the party.
    Join(u16),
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
    /// Notes rising over the NPC's head, as it plays.
    Notes,
    /// Something that shouldn't happen: told on the console where there's
    /// one, for finding script mistakes.
    Trap(String),
    /// A note on the console where there's one, nothing wrong: to follow
    /// what a script does.
    Log(String),
    /// Brings it back.
    Show,
    /// Restores everyone's HP and MP.
    Heal,
    /// Opens the save screen.
    Save,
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
    WakeAt {
        map: String,
        point: String,
    },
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
    /// Opens a shop selling these items for gold, at these prices.
    Shop(Vec<(u16, u16)>),
    /// Opens a shop selling these items for Scales, at these prices.
    ScaleShop(Vec<(u16, u16)>),
    /// Opens the Cards to give them away, each for its strength in Scales.
    GiveCards,
    /// The party stands in a pose on the map, `None` as usual.
    Pose(Option<Pose>),
    /// The NPC itself stands in a pose, `None` as usual.
    Stance(Option<Pose>),
    /// The camera follows the NPC with this name, `None` the party again.
    Camera(Option<String>),
    /// Plays this music track, `None` the map's own; the one playing
    /// already goes on.
    Music(Option<String>),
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
        items: Vec<u16>,
        title: Option<String>,
        otherwise: Option<usize>,
        pairs: Vec<(u16, u16)>,
    },
    /// Asks the player to cast one of these spells, or use a scroll that
    /// teaches one (`scrolls`); the picker takes the scroll or the MP. Then
    /// as `Use`, with the spell as what was picked.
    AskCast {
        spells: Vec<u16>,
        scrolls: Vec<u16>,
        otherwise: Option<usize>,
    },
    /// Jump to `target` if having a scroll for `spell` in the bag, or
    /// someone in the party knowing it, equals `value`.
    JumpIfCanCast {
        spell: u16,
        value: bool,
        target: usize,
    },
    /// A chest's lid, open until the talk is over.
    Open,
    /// Keeps the player from walking away until the talk is over.
    Lock,
    /// Takes the player to the point named in a map (file name without
    /// `.tmx`), as a warp object does. The build resolves the names.
    Warp {
        map: String,
        point: String,
    },
    /// The leader walks to the point with this name on the NPC's map, the
    /// party following; waits until they're there.
    Lead(String),
    /// A spark runs along the line (a polyline) with this name on the
    /// NPC's map, as far as a plate that's not pressed; waits until it's
    /// done.
    Spark(String),
    /// Takes one of the item picked by the last `Use`.
    TakePicked,
    /// A battle against the NPC with this name on the map, as this monster;
    /// losing it isn't the end of the game, unless it's `deadly`.
    Fight {
        npc: String,
        monster: u16,
        deadly: bool,
    },
    /// A game of cards against `who`, with a hand from `deck` (cards) and
    /// as well as `skill` (0 to 3) allows: from the first, growing with
    /// wins against them up to the second; the winner takes a card unless
    /// it's `friendly`. Waits until it's over.
    Cards {
        who: String,
        deck: Vec<u16>,
        skill: (u8, u8),
        rules: Rules,
    },
    /// A monster's actions, each ending its script: a strike at someone in
    /// the party, or the one who attacked it; a weaker bite that heals it
    /// as much; a spell; healing a hurt one of its side, itself too, or
    /// all of them; bringing the fallen others back. Healing and reviving
    /// only if there's anyone to heal or bring back, else the script goes
    /// on.
    Attack,
    Drain,
    /// A monster takes an item from the party's bag, given back if it's
    /// beaten.
    Steal,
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
    /// Another of its kind comes beside it, each with half its HP, or
    /// `full`, the new one with all.
    Split {
        full: bool,
    },
    /// A monster uses an item: food heals its side, a scroll hits the
    /// party.
    UseOwn(u16),
    /// So much MP from whoever in the party has most: an ice spell.
    Sap(u16),
    /// A technique from skills.lisp, by number: a strike that much harder,
    /// at one of the party, and with a zone, those beside them too.
    Tech(u16),
    /// A Mirror on the monster itself, for so many of its turns: the
    /// party's spells come back at whoever cast them.
    Mirror(u8),
    Spell(Spell, u16),
    /// Uses up a scroll, an item, casting its spell; it shows which.
    Cast(u16),
    HealAlly(u16),
    HealAllies(u16),
    Revive,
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

impl Op {
    /// Rust expression building the game's `script::Op`.
    pub fn to_rust(&self) -> String {
        match self {
            Op::Say(text) => format!("Op::Say({text:?})"),
            Op::Think(text) => format!("Op::Think({text:?})"),
            Op::Page(text) => format!("Op::Page({text:?})"),
            Op::Walk(dir, tiles) => format!("Op::Walk(Dir::{dir:?}, {tiles})"),
            Op::Run(dir, tiles) => format!("Op::Run(Dir::{dir:?}, {tiles})"),
            Op::Face(dir) => format!("Op::Face(Dir::{dir:?})"),
            Op::FacePlayer => "Op::FacePlayer".into(),
            Op::Wait(ticks) => format!("Op::Wait({ticks})"),
            Op::Set(flag) => format!("Op::Set({flag})"),
            Op::Clear(flag) => format!("Op::Clear({flag})"),
            Op::Give(item, count) => format!("Op::Give({item}, {count})"),
            Op::GiveCard(card, count) => format!("Op::GiveCard({card}, {count})"),
            Op::Take(item, count) => format!("Op::Take({item}, {count})"),
            Op::JumpIf {
                flag,
                value,
                target,
            } => {
                format!("Op::JumpIf {{ flag: {flag}, value: {value}, target: {target} }}")
            }
            Op::JumpIfHas {
                item,
                count,
                value,
                target,
            } => format!(
                "Op::JumpIfHas {{ item: {item}, count: {count}, value: {value}, target: {target} }}"
            ),
            Op::JumpIfMember {
                member,
                value,
                target,
            } => {
                format!("Op::JumpIfMember {{ member: {member}, value: {value}, target: {target} }}")
            }
            Op::JumpIfWorn {
                item,
                value,
                target,
            } => format!("Op::JumpIfWorn {{ item: {item}, value: {value}, target: {target} }}"),
            Op::JumpIfPicked {
                item,
                value,
                target,
            } => format!("Op::JumpIfPicked {{ item: {item}, value: {value}, target: {target} }}"),
            Op::JumpIfAllCards {
                card,
                value,
                target,
            } => {
                format!("Op::JumpIfAllCards {{ card: {card:?}, value: {value}, target: {target} }}")
            }
            Op::JumpIfCards { value, target } => {
                format!("Op::JumpIfCards {{ value: {value}, target: {target} }}")
            }
            Op::EndBattle => "Op::EndBattle".into(),
            Op::Trigger(event) => format!("Op::Trigger({event:?})"),
            Op::JumpIfWon { value, target } => {
                format!("Op::JumpIfWon {{ value: {value}, target: {target} }}")
            }
            Op::JumpIfLost { value, target } => {
                format!("Op::JumpIfLost {{ value: {value}, target: {target} }}")
            }
            Op::JumpIfOn { value, target } => {
                format!("Op::JumpIfOn {{ value: {value}, target: {target} }}")
            }
            Op::JumpIfFull { value, target } => {
                format!("Op::JumpIfFull {{ value: {value}, target: {target} }}")
            }
            Op::JumpIfCursed { value, target } => {
                format!("Op::JumpIfCursed {{ value: {value}, target: {target} }}")
            }
            Op::LiftCurse => "Op::LiftCurse".into(),
            Op::JumpIfChance {
                percent,
                value,
                target,
            } => format!(
                "Op::JumpIfChance {{ percent: {percent}, value: {value}, target: {target} }}"
            ),
            Op::JumpIfAlone {
                turns,
                value,
                target,
            } => format!("Op::JumpIfAlone {{ turns: {turns}, value: {value}, target: {target} }}"),
            Op::JumpIfHpBelow {
                percent,
                value,
                target,
            } => format!(
                "Op::JumpIfHpBelow {{ percent: {percent}, value: {value}, target: {target} }}"
            ),
            Op::SetSelf(flag) => format!("Op::SetSelf({flag})"),
            Op::ClearSelf(flag) => format!("Op::ClearSelf({flag})"),
            Op::JumpIfSelf {
                flag,
                value,
                target,
            } => format!("Op::JumpIfSelf {{ flag: {flag}, value: {value}, target: {target} }}"),
            Op::Attack => "Op::Attack".into(),
            Op::Drain => "Op::Drain".into(),
            Op::Steal => "Op::Steal".into(),
            Op::Pass => "Op::Pass".into(),
            Op::Aim(aim) => format!("Op::Aim(Aim::{aim:?})"),
            Op::Become { monster, full } => {
                format!("Op::Become {{ monster: {monster}, full: {full} }}")
            }
            Op::Summon(monster) => format!("Op::Summon({monster})"),
            Op::Hurt { monster, damage } => {
                format!(
                    "Op::Hurt {{ monster: {monster}, damage: {} }}",
                    damage.to_rust()
                )
            }
            Op::Split { full } => format!("Op::Split {{ full: {full} }}"),
            Op::UseOwn(item) => format!("Op::UseOwn({item})"),
            Op::Sap(mp) => format!("Op::Sap({mp})"),
            Op::Spell(spell, damage) => format!("Op::Spell(Spell::{spell:?}, {damage})"),
            Op::Cast(item) => format!("Op::Cast({item})"),
            Op::HealAlly(hp) => format!("Op::HealAlly({hp})"),
            Op::HealAllies(hp) => format!("Op::HealAllies({hp})"),
            Op::Revive => "Op::Revive".into(),
            Op::Flee => "Op::Flee".into(),
            Op::Retreat => "Op::Retreat".into(),
            Op::Snatch(item) => format!("Op::Snatch({item})"),
            Op::Tech(skill) => format!("Op::Tech({skill})"),
            Op::Mirror(turns) => format!("Op::Mirror({turns})"),
            Op::Drop { item, chance } => format!("Op::Drop {{ item: {item}, chance: {chance} }}"),
            Op::DropCard { card, chance } => {
                format!("Op::DropCard {{ card: {card}, chance: {chance} }}")
            }
            Op::OneOf(n) => format!("Op::OneOf({n})"),
            Op::Wander(n) => format!("Op::Wander({n})"),
            Op::Idle(idle, ticks) => format!("Op::Idle(Idle::{idle:?}, {ticks})"),
            Op::TakePicked => "Op::TakePicked".into(),
            Op::Fight {
                npc,
                monster,
                deadly,
            } => {
                format!("Op::Fight {{ npc: {npc:?}, monster: {monster}, deadly: {deadly} }}")
            }
            Op::Cards {
                who,
                deck,
                skill,
                rules,
            } => format!(
                "Op::Cards {{ who: {who:?}, deck: &{deck:?}, skill: {skill:?}, rules: {rules:?} }}"
            ),
            Op::Jump(target) => format!("Op::Jump({target})"),
            Op::End => "Op::End".into(),
            Op::Ask(text) => format!("Op::Ask({text:?})"),
            Op::Choice(text, target) => format!("Op::Choice({text:?}, {target})"),
            Op::Code(text, length) => format!("Op::Code({text:?}, {length})"),
            Op::Key(code, target) => format!("Op::Key(&{code:?}, {target})"),
            Op::Join(member) => format!("Op::Join({member})"),
            Op::Spread => "Op::Spread".into(),
            Op::TurnTo(member) => format!("Op::TurnTo({member})"),
            Op::Leave(member) => format!("Op::Leave({member})"),
            Op::Hide => "Op::Hide".into(),
            Op::Vanish => "Op::Vanish".into(),
            Op::Emote(n, who) => format!("Op::Emote({n}, {who:?})"),
            Op::Notes => "Op::Notes".into(),
            Op::Trap(text) => format!("Op::Trap({text:?})"),
            Op::Log(text) => format!("Op::Log({text:?})"),
            Op::Show => "Op::Show".into(),
            Op::Heal => "Op::Heal".into(),
            Op::Save => "Op::Save".into(),
            Op::Fade(light) => format!("Op::Fade({light})"),
            Op::Flash => "Op::Flash".into(),
            Op::Sleep => "Op::Sleep".into(),
            Op::Wake => "Op::Wake".into(),
            Op::GiveGold(gold) => format!("Op::GiveGold({})", gold.to_rust()),
            Op::TakeGold(gold) => format!("Op::TakeGold({})", gold.to_rust()),
            Op::JumpIfCompare {
                left,
                cmp,
                right,
                value,
                target,
            } => format!(
                "Op::JumpIfCompare {{ left: {}, cmp: Cmp::{cmp:?}, right: {}, value: {value}, target: {target} }}",
                left.to_rust(),
                right.to_rust()
            ),
            Op::Sound(sound) => format!("Op::Sound({sound})"),
            Op::Teach { song, flag } => format!("Op::Teach {{ song: {song}, flag: {flag} }}"),
            Op::Shop(wares) => format!("Op::Shop(&{wares:?})"),
            Op::ScaleShop(wares) => format!("Op::ScaleShop(&{wares:?})"),
            Op::GiveCards => "Op::GiveCards".into(),
            Op::Clouds(n) => format!("Op::Clouds({n})"),
            Op::Rain(on) => format!("Op::Rain({on})"),
            Op::Leaves(n) => format!("Op::Leaves({n})"),
            Op::Stance(pose) => match pose {
                Some(pose) => format!("Op::Stance(Some(Pose::{pose:?}))"),
                None => "Op::Stance(None)".into(),
            },
            Op::Camera(npc) => format!("Op::Camera({npc:?})"),
            // Numbered by the game's build, as the tracks are.
            Op::Music(track) => format!("Op::Music({track:?})"),
            Op::Pose(pose) => match pose {
                Some(pose) => format!("Op::Pose(Some(Pose::{pose:?}))"),
                None => "Op::Pose(None)".into(),
            },
            Op::Use {
                items,
                title,
                otherwise,
                pairs,
            } => format!(
                "Op::Use {{ items: &{items:?}, title: {title:?}, otherwise: {otherwise:?}, pairs: &{pairs:?} }}"
            ),
            Op::AskCast {
                spells,
                scrolls,
                otherwise,
            } => format!(
                "Op::AskCast {{ spells: &{spells:?}, scrolls: &{scrolls:?}, otherwise: {otherwise:?} }}"
            ),
            Op::JumpIfCanCast {
                spell,
                value,
                target,
            } => {
                format!("Op::JumpIfCanCast {{ spell: {spell}, value: {value}, target: {target} }}")
            }
            Op::Open => "Op::Open".into(),
            Op::Lock => "Op::Lock".into(),
            Op::Warp { .. }
            | Op::WakeAt { .. }
            | Op::Lead(_)
            | Op::Spark(_)
            | Op::Errand(_)
            | Op::Done(_) => {
                unreachable!("the build numbers warps once it knows the maps")
            }
        }
    }
}

/// The event an `(on cast …)` section is: what spells cast from the field
/// do to the NPC.
pub const CAST_EVENT: &str = ":cast";

/// A compiled script: ops and where its sections start.
#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub struct Script {
    pub ops: Vec<Op>,
    pub start: Option<usize>,
    pub talk: Option<usize>,
    /// Runs when the player walks into it.
    pub touch: Option<usize>,
    /// An NPC's: what it does on an event a monster's script triggers,
    /// `(on event name …)`.
    pub events: Vec<(String, usize)>,
    /// A monster's: what it does with an item the party gives it in
    /// battle, `(on item id …)`.
    pub items: Vec<(String, usize)>,
    /// A monster's: what it does when a plain strike lands on it, `(on hit
    /// …)`, and when each element's spell does, `(on cast fire …)`, by
    /// [`Spell`]: instead of `(on attacked …)`.
    pub hit: Option<usize>,
    pub casts: [Option<usize>; 4],
    /// A monster's: what it does at once whenever a blow hurts it, any
    /// blow, `(on hurt …)`; no actions, those are its answers' sections'.
    pub hurt: Option<usize>,
    /// A monster's: deciding its turn, what it does when attacked, and as
    /// it falls.
    pub turn: Option<usize>,
    pub attacked: Option<usize>,
    pub dead: Option<usize>,
}

/// An entry for the journal, `(errand id "Title" item "Text.")`, or the
/// main goal, `(goal "Title" "Text.")`: its id its title, no item.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Errand {
    pub id: String,
    pub title: String,
    /// The item it's about, its icon in the journal.
    pub item: Option<String>,
    pub text: String,
}

/// The longest title of an entry in the journal.
pub const ERRAND_TITLE: usize = 14;

/// Flag names, numbered in order of first use.
#[derive(Debug, Default)]
pub struct Flags {
    names: Vec<String>,
}

impl Flags {
    pub fn id(&mut self, name: &str) -> u16 {
        let id = match self.names.iter().position(|n| n == name) {
            Some(id) => id,
            None => {
                self.names.push(name.to_owned());
                self.names.len() - 1
            }
        };
        u16::try_from(id).expect("too many flags")
    }

    pub fn names(&self) -> &[String] {
        &self.names
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Effect {
    Heal(u16),
    /// All of one's HP.
    HealFull,
    /// So much HP to everyone in the party.
    HealAll(u16),
    /// A fallen party member back on their feet with so much HP.
    Revive(u16),
    /// So much MP to one of the party.
    Mp(u16),
    /// Not used up: kept for scripts to check and take.
    Key,
    /// Only goes in a weapon's slot, to learn its skill from.
    Scroll,
    /// Gets the party away from a battle.
    Flee,
    /// Worn in a slot, raising a stat.
    Equip(Slot, Stat, u16),
    /// In battle, a spell at one foe.
    Spell(Spell, u16),
    /// In battle, so much damage to every foe, whatever its defense and
    /// element.
    Blast(u16),
    /// Planted in a garden, grows so many of an item overnight.
    Seed(String, u8),
    /// Used from the menu, turns into one of these items or cards, by how
    /// often, out of their sum.
    Random(Vec<(String, u8)>),
    /// Eaten, raises max HP or a stat by so much, for good.
    Grow(Growth, u16),
}

/// What a dish raises for good; the names match the game's `items::Growth`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Growth {
    MaxHp,
    MaxMp,
    Stat(Stat),
}

impl Effect {
    /// Whether it's eaten: anything that heals or revives, all food.
    pub fn edible(&self) -> bool {
        matches!(
            self,
            Effect::Heal(_)
                | Effect::HealFull
                | Effect::HealAll(_)
                | Effect::Revive(_)
                | Effect::Grow(..)
        )
    }
}

/// A spell: so much damage to one foe, whatever its defense, with its own
/// look and sound. The names match the game's `items::Spell`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Spell {
    Fire,
    Ice,
    Thunder,
    Rock,
}

/// Whom a monster's action is at, instead of as usual: the last of the
/// party to attack it, the last to give it an item, or anyone.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Aim {
    Last,
    Giver,
    Random,
}

impl Aim {
    fn named(name: &str) -> Option<Aim> {
        match name {
            "last" => Some(Aim::Last),
            "giver" => Some(Aim::Giver),
            "random" => Some(Aim::Random),
            _ => None,
        }
    }
}

impl Spell {
    /// The spell named `name` in scripts, e.g. `fire`.
    fn named(name: &str) -> Option<Spell> {
        match name {
            "fire" => Some(Spell::Fire),
            "ice" => Some(Spell::Ice),
            "thunder" => Some(Spell::Thunder),
            "rock" => Some(Spell::Rock),
            _ => None,
        }
    }
}

/// What a skill does, from skills.lisp.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SkillKind {
    /// So much damage to one foe.
    Spell(Spell, u16),
    /// So much HP to one of the party.
    Heal(u16),
    /// A barrier on one of the party for so many of their turns: spells cast
    /// at them bounce back to the caster. An ice spell.
    Mirror(u8),
    /// So much more of a stat, for good, each time it's learnt.
    Gain(Growth, u16),
    /// So much MP drawn out of a foe for the caster, as monsters sap the
    /// party's. An ice spell.
    Sap(u16),
    /// A dish's boost for one of the party, for its turns.
    Boost(Boost),
    /// A technique: a strike, so many in a hundred of a plain attack's
    /// damage, each foe's defense counting; no element. At one foe, or more
    /// in a line or a zone, by how it's done.
    Tech(u16, Reach),
    /// Taking an item a foe has to steal: Steal.
    Steal,
    /// Seeing into a foe: its HP, elements, what it has; on the map, into
    /// someone's mind. Scan.
    Scan,
    /// Turning a foe into its card, the weaker the likelier: Card.
    Card,
    /// Card skill `of` mastered, beside it: a card redeemed for its two
    /// items. Never learnt: there once `of` is mastered.
    Redeem { of: usize },
    /// Scan skill `of` mastered, beside it: on the map, what's hidden
    /// around revealed (Scan★). Never learnt: there once `of` is mastered.
    Reveal { of: usize },
    /// A double technique, as in Chrono Trigger: one does technique `tech`
    /// (a skill's number) and another gives it spell `spell`'s element,
    /// `hit` in a hundred of a plain attack's damage.
    Double { hit: u16, tech: usize, spell: usize },
    /// Spell `of` mastered, beside it: the same, reaching more. Never
    /// learnt: there once `of` is mastered. Made by `(master …)`.
    /// Mastered beside skill `of`, reaching more, `power` in a hundred of
    /// its.
    Star {
        of: usize,
        spread: Spread,
        power: u16,
    },
}

/// How a technique is done, and so whom it reaches.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Reach {
    /// One foe, stepped up to.
    One,
    /// A line from the user through the foe aimed at and on: dashed along,
    /// cutting each.
    Dash,
    /// The same line, a stone skipping from foe to foe.
    Stone,
    /// A zone round the foe aimed at: a shuriken spinning round it.
    Shuriken,
    /// The same zone: the user spins through it.
    Spin,
}

impl Reach {
    /// Whether it reaches a line of foes.
    pub fn line(self) -> bool {
        matches!(self, Reach::Dash | Reach::Stone)
    }
}

impl SkillKind {
    /// Rust expression building the game's `skills::Kind`.
    pub fn to_rust(&self) -> String {
        match self {
            SkillKind::Spell(spell, n) => format!("Kind::Spell(Spell::{spell:?}, {n})"),
            SkillKind::Heal(n) => format!("Kind::Heal({n})"),
            SkillKind::Mirror(n) => format!("Kind::Mirror({n})"),
            SkillKind::Sap(n) => format!("Kind::Sap({n})"),
            SkillKind::Boost(boost) => format!("Kind::Boost(Boost::{boost:?})"),
            SkillKind::Gain(Growth::Stat(stat), n) => {
                format!("Kind::Gain(Growth::Stat(Stat::{stat:?}), {n})")
            }
            SkillKind::Gain(growth, n) => format!("Kind::Gain(Growth::{growth:?}, {n})"),
            SkillKind::Tech(n, reach) => format!("Kind::Tech({n}, Reach::{reach:?})"),
            SkillKind::Steal => "Kind::Steal".into(),
            SkillKind::Scan => "Kind::Scan".into(),
            SkillKind::Card => "Kind::Card".into(),
            SkillKind::Redeem { of } => format!("Kind::Redeem {{ of: {of} }}"),
            SkillKind::Reveal { of } => format!("Kind::Reveal {{ of: {of} }}"),
            SkillKind::Double { hit, tech, spell } => {
                format!("Kind::Double {{ hit: {hit}, tech: {tech}, spell: {spell} }}")
            }
            SkillKind::Star { of, spread, power } => {
                format!("Kind::Star {{ of: {of}, spread: Spread::{spread:?}, power: {power} }}")
            }
        }
    }
}

/// A skill learnt from a scroll in a weapon's slot.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Skill {
    /// Name used by items' `(teaches …)`.
    pub id: String,
    pub name: String,
    pub kind: SkillKind,
    /// MP to cast it, for a spell.
    pub mp: u16,
    /// AP to learn it.
    pub learn: u16,
    pub about: String,
    /// For a spell, how long until the caster's next turn, in thirds of
    /// their usual wait: 1 to 8, `NORMAL_RANK` if not given.
    pub rank: u8,
    /// How it's mastered, and what for.
    pub master: Option<Master>,
    /// How it plays out, `(anim name)`, and where that's said; see
    /// [`Skill::anim`].
    pub anim: Option<(String, Pos)>,
}

/// Mastering a skill, as in Tales of Phantasia: a scroll of a skill known
/// already, in a weapon's slot, counts the HP its uses take off foes or
/// heal in battle; at `points` it's mastered, a star after its name.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Master {
    /// In its place, so many in a hundred as strong, and its rank.
    Better {
        points: u16,
        power: u16,
        rank: Option<u8>,
    },
    /// Beside it, reaching more for its own MP, `power` in a hundred as
    /// strong.
    Beside {
        points: u16,
        spread: Spread,
        mp: u16,
        power: u16,
    },
}

/// Whom a mastered skill beside its plain one reaches.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Spread {
    /// Every foe round the one aimed at.
    Zone,
    /// Every foe on the line from the caster through the one aimed at.
    Line,
    /// Every foe, or for healing, the whole party.
    All,
}

impl Master {
    /// Rust expression building the game's `skills::Master`.
    pub fn to_rust(&self) -> String {
        match self {
            Master::Better {
                points,
                power,
                rank,
            } => {
                let rank = rank.map_or("None".into(), |r| format!("Some({r})"));
                format!("Master::Better {{ points: {points}, power: {power}, rank: {rank} }}")
            }
            Master::Beside {
                points, spread, mp, ..
            } => {
                format!(
                    "Master::Beside {{ points: {points}, spread: Spread::{spread:?}, mp: {mp} }}"
                )
            }
        }
    }
}

/// Reads `(master n what…)`: in its place `(power n)` and `(rank n)`, or
/// beside it `(zone)`, `(line)` or `(all)` with `(mp n)`.
fn master(args: &[Expr], kind: SkillKind, line: Pos) -> Result<Master, String> {
    let usage = || {
        format!(
            "line {line}: expected (master n (power n) (rank n)), either or both, or \
             (master n (zone) (mp n)), zone, line or all, and maybe (power n)"
        )
    };
    let [points, what @ ..] = args else {
        return Err(usage());
    };
    let points = int(points, 1..=60000)? as u16;
    let (mut power, mut rank, mut spread, mut mp) = (None, None, None, None);
    for arg in what {
        match form(arg)? {
            ("power", [n], _) => power = Some(int(n, 101..=999)? as u16),
            ("rank", [n], _) => rank = Some(int(n, 1..=8)? as u8),
            ("mp", [n], _) => mp = Some(int(n, 0..=99)? as u16),
            ("zone", [], _) => spread = Some(Spread::Zone),
            ("line", [], _) => spread = Some(Spread::Line),
            ("all", [], _) => spread = Some(Spread::All),
            _ => return Err(usage()),
        }
    }
    match (power, rank, spread, mp, kind) {
        (power, None, Some(Spread::All), Some(mp), SkillKind::Spell(..) | SkillKind::Heal(_)) => {
            Ok(Master::Beside {
                points,
                spread: Spread::All,
                mp,
                power: power.unwrap_or(100),
            })
        }
        (power, None, Some(spread), Some(mp), SkillKind::Spell(..)) => Ok(Master::Beside {
            points,
            spread,
            mp,
            power: power.unwrap_or(100),
        }),
        (_, None, Some(_), Some(_), _) => Err(format!(
            "line {line}: only a spell masters to a zone or a line, or healing to all"
        )),
        // Mastered stealing has two goes at the rarest; Card brings Card★.
        (None, None, None, None, SkillKind::Steal | SkillKind::Card | SkillKind::Scan) => {
            Ok(Master::Better {
                points,
                power: 100,
                rank: None,
            })
        }
        (power, rank, None, None, _) if power.is_some() || rank.is_some() => Ok(Master::Better {
            points,
            power: power.unwrap_or(100),
            rank,
        }),
        _ => Err(usage()),
    }
}

/// A spell's rank unless it says otherwise, and an attack's, as in Final
/// Fantasy X.
pub const NORMAL_RANK: u8 = 3;

/// Reads the skill list; a skill's number is its position in it.
///
/// ```text
/// (spell fire "Fire" (fire 40) (mp 6) (learn 150) "Burns one foe.")
/// (spell heal "Heal" (heal 30) (mp 5) (learn 120) (rank 2) "Heals one of you.")
/// (gain power "Power" (attack 3) (learn 100) "Hits harder.")
/// (double flame-cut "Flame Cut" (of passing-cut fire) (hit 150) "Fiery.")
/// ```
pub fn skills(src: &str) -> Result<Vec<Skill>, String> {
    let mut skills: Vec<Skill> = Vec::new();
    for expr in read(src)? {
        let (head, all, line) = form(&expr)?;
        // A spell's rank, a technique's reach and how a skill's mastered,
        // wherever they are.
        let mut rank = None;
        let mut reach = None;
        let mut mastery = None;
        let mut anim = None;
        let mut args = Vec::new();
        for arg in all {
            match form(arg) {
                Ok(("rank", [n], _)) => rank = Some(int(n, 1..=8)? as u8),
                Ok(("anim", name, line)) => anim = Some(anims::named(name, line)?),
                Ok(("master", what, line)) => mastery = Some((what.to_vec(), line)),
                Ok((shape @ ("line" | "zone"), [how], _)) => {
                    reach = Some(match (shape, symbol(how)?) {
                        ("line", "dash") => Reach::Dash,
                        ("line", "stone") => Reach::Stone,
                        ("zone", "shuriken") => Reach::Shuriken,
                        ("zone", "spin") => Reach::Spin,
                        _ => {
                            return Err(format!(
                                "line {line}: expected (line dash), (line stone), \
                                 (zone shuriken) or (zone spin)"
                            ));
                        }
                    })
                }
                _ => args.push(arg.clone()),
            }
        }
        if mastery.is_some() && !matches!(head, "spell" | "tech" | "steal" | "card" | "scan") {
            return Err(format!(
                "line {line}: only a spell, a technique, stealing, Scan or Card is mastered"
            ));
        }
        if anim.is_some() && !matches!(head, "spell" | "tech" | "double" | "steal" | "card") {
            return Err(format!(
                "line {line}: only a spell, a technique, a double, stealing or Card has an anim"
            ));
        }
        if head == "double" {
            skills.push(double(&skills, &args, line, (rank, anim))?);
            continue;
        }
        if head == "redeem" || head == "reveal" {
            skills.push(beside(head, &skills, &args, line, rank)?);
            continue;
        }
        if head == "gain" && rank.is_some() {
            return Err(format!("line {line}: a gain has no rank, it isn't cast"));
        }
        if head != "tech" && reach.is_some() {
            return Err(format!(
                "line {line}: only a technique reaches a line or a zone"
            ));
        }
        let args = args.as_slice();
        let usage = || {
            format!(
                "line {line}: expected (spell id \"Name\" (fire n) (mp n) (learn n) \"About.\"), \
                 fire, ice, thunder, rock, heal, mirror (n turns), sap (n MP drawn) or \
                 boost (haste, guard, power, regen or focus); (tech id \"Name\" (hit n) (mp n) (learn n) \"About.\"); \
                 (double id \"Name\" (of tech spell) (hit n) \"About.\"); \
                 (steal id \"Name\" (mp n) (learn n) \"About.\"); \
                 (scan id \"Name\" (mp n) (learn n) \"About.\"); \
                 (card id \"Name\" (mp n) (learn n) \"About.\"); \
                 (redeem id \"Name\" (of card) (mp n) \"About.\"); \
                 (reveal id \"Name\" (of scan) (mp n) \"About.\"); \
                 or (gain id \"Name\" (attack n) (learn n) \"About.\"), \
                 attack, defense, speed, max-hp or max-mp"
            )
        };
        let (kind, mp, learn, id, name, about) = match (head, args) {
            ("spell", [id, name, what, mp, learn, about]) => {
                let kind = match form(what)? {
                    ("heal", [n], _) => SkillKind::Heal(int(n, 1..=999)? as u16),
                    ("mirror", [n], _) => SkillKind::Mirror(int(n, 1..=9)? as u8),
                    ("sap", [n], _) => SkillKind::Sap(int(n, 1..=99)? as u16),
                    ("boost", [name], _) => {
                        SkillKind::Boost(Boost::named(symbol(name)?).ok_or_else(usage)?)
                    }
                    (spell, [n], _) if let Some(spell) = Spell::named(spell) => {
                        SkillKind::Spell(spell, int(n, 1..=999)? as u16)
                    }
                    _ => return Err(usage()),
                };
                let ("mp", [mp], _) = form(mp)? else {
                    return Err(usage());
                };
                (kind, int(mp, 0..=99)? as u16, learn, id, name, about)
            }
            ("tech", [id, name, what, mp, learn, about]) => {
                let (("hit", [n], _), ("mp", [mp], _)) = (form(what)?, form(mp)?) else {
                    return Err(usage());
                };
                let kind = SkillKind::Tech(int(n, 1..=999)? as u16, reach.unwrap_or(Reach::One));
                (kind, int(mp, 0..=99)? as u16, learn, id, name, about)
            }
            (head @ ("steal" | "card" | "scan"), [id, name, mp, learn, about]) => {
                let ("mp", [mp], _) = form(mp)? else {
                    return Err(usage());
                };
                (
                    match head {
                        "steal" => SkillKind::Steal,
                        "card" => SkillKind::Card,
                        _ => SkillKind::Scan,
                    },
                    int(mp, 0..=99)? as u16,
                    learn,
                    id,
                    name,
                    about,
                )
            }
            ("gain", [id, name, what, learn, about]) => {
                let (stat, [n], _) = form(what)? else {
                    return Err(usage());
                };
                let growth = match stat {
                    "max-hp" => Growth::MaxHp,
                    "max-mp" => Growth::MaxMp,
                    "attack" => Growth::Stat(Stat::Attack),
                    "defense" => Growth::Stat(Stat::Defense),
                    "speed" => Growth::Stat(Stat::Speed),
                    _ => return Err(usage()),
                };
                (
                    SkillKind::Gain(growth, int(n, 1..=99)? as u16),
                    0,
                    learn,
                    id,
                    name,
                    about,
                )
            }
            _ => return Err(usage()),
        };
        let ("learn", [learn], _) = form(learn)? else {
            return Err(usage());
        };
        let id = symbol(id)?;
        if skills.iter().any(|s| s.id == id) {
            return Err(format!("line {line}: skill {id} defined twice"));
        }
        let master = match mastery {
            Some((what, line)) => Some(master(&what, kind, line)?),
            None => None,
        };
        let skill = Skill {
            id: id.to_owned(),
            name: ascii(string(name)?, name.pos())?.to_owned(),
            kind,
            mp,
            learn: int(learn, 1..=9999)? as u16,
            about: ascii(string(about)?, about.pos())?.to_owned(),
            rank: rank.unwrap_or(NORMAL_RANK),
            master,
            anim,
        };
        // Mastered beside it: a skill of its own, right after it.
        let star = match master {
            Some(Master::Beside {
                spread, mp, power, ..
            }) => Some(Skill {
                id: format!("{id}*"),
                kind: SkillKind::Star {
                    of: skills.len(),
                    spread,
                    power,
                },
                mp,
                learn: 0,
                about: match (spread, kind) {
                    (Spread::Zone, _) => "All round the foe aimed at.",
                    (Spread::Line, _) => "All along a line of foes.",
                    (Spread::All, SkillKind::Heal(_)) => "The whole party.",
                    (Spread::All, _) => "Every foe.",
                }
                .into(),
                master: None,
                anim: skill.anim().map(|a| (a.to_owned(), line)),
                ..skill.clone()
            }),
            _ => None,
        };
        skills.push(skill);
        skills.extend(star);
    }
    Ok(skills)
}

/// A double technique, from what's in its form but its rank: a technique
/// reaching a line or a zone, and an elemental spell, `(hit n)`, or
/// healing, `(heal n)`, both listed before.
fn double(
    skills: &[Skill],
    args: &[Expr],
    line: Pos,
    (rank, anim): (Option<u8>, Option<(String, Pos)>),
) -> Result<Skill, String> {
    let usage = || {
        format!(
            "line {line}: expected (double id \"Name\" (of tech spell) (hit n) \"About.\"), or (heal n)"
        )
    };
    let [id, name, of, hit, about] = args else {
        return Err(usage());
    };
    let (("of", [tech, spell], _), (how @ ("hit" | "heal"), [hit], _)) = (form(of)?, form(hit)?)
    else {
        return Err(usage());
    };
    let find = |what: &Expr| {
        let id = symbol(what)?;
        skills
            .iter()
            .position(|s| s.id == id)
            .ok_or(format!("line {line}: no skill {id} before it"))
    };
    let (tech, spell) = (find(tech)?, find(spell)?);
    match (skills[tech].kind, skills[spell].kind, how) {
        (SkillKind::Tech(_, reach), SkillKind::Spell(..), "hit")
        | (SkillKind::Tech(_, reach), SkillKind::Heal(_), "heal")
            if reach != Reach::One => {}
        _ => {
            return Err(format!(
                "line {line}: a double is a technique reaching a line or a zone, and a spell \
                 (hit n) or healing (heal n)"
            ));
        }
    }
    let id = symbol(id)?;
    if skills.iter().any(|s| s.id == id) {
        return Err(format!("line {line}: skill {id} defined twice"));
    }
    Ok(Skill {
        id: id.to_owned(),
        name: ascii(string(name)?, name.pos())?.to_owned(),
        kind: SkillKind::Double {
            hit: int(hit, 1..=999)? as u16,
            tech,
            spell,
        },
        mp: 0,
        learn: 0,
        about: ascii(string(about)?, about.pos())?.to_owned(),
        rank: rank.unwrap_or(NORMAL_RANK),
        master: None,
        // Its technique's, or healing's, if it names none.
        anim: anim.or_else(|| {
            let like = if how == "heal" { spell } else { tech };
            Some((skills[like].anim()?.to_owned(), line))
        }),
    })
}

/// A skill beside another once that's mastered, `head` saying which:
/// Card★, `redeem`, redeeming cards for items, beside a Card skill; Scan★,
/// `reveal`, revealing what's hidden on the map, beside a Scan skill.
fn beside(
    head: &str,
    skills: &[Skill],
    args: &[Expr],
    line: Pos,
    rank: Option<u8>,
) -> Result<Skill, String> {
    let (plain, what) = match head {
        "redeem" => (SkillKind::Card, "card"),
        _ => (SkillKind::Scan, "scan"),
    };
    let usage =
        || format!("line {line}: expected ({head} id \"Name\" (of {what}) (mp n) \"About.\")");
    let [id, name, of, mp, about] = args else {
        return Err(usage());
    };
    let (("of", [of], _), ("mp", [mp], _)) = (form(of)?, form(mp)?) else {
        return Err(usage());
    };
    let of_id = symbol(of)?;
    let Some(of) = skills
        .iter()
        .position(|s| s.id == of_id && s.kind == plain && s.master.is_some())
    else {
        return Err(format!(
            "line {line}: {of_id} isn't a {what} skill before it, with (master n)"
        ));
    };
    let id = symbol(id)?;
    if skills.iter().any(|s| s.id == id) {
        return Err(format!("line {line}: skill {id} defined twice"));
    }
    Ok(Skill {
        id: id.to_owned(),
        name: ascii(string(name)?, name.pos())?.to_owned(),
        kind: match head {
            "redeem" => SkillKind::Redeem { of },
            _ => SkillKind::Reveal { of },
        },
        mp: int(mp, 0..=99)? as u16,
        learn: 0,
        about: ascii(string(about)?, about.pos())?.to_owned(),
        rank: rank.unwrap_or(NORMAL_RANK),
        master: None,
        anim: None,
    })
}

/// Which fish go for a bait, `(bait)` or `(bait big)`; the names match
/// the game's `items::Bait`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Bait {
    /// Any fish.
    Any,
    /// Only big ones, from farther.
    Big,
}

/// What a cooked dish does in battle besides healing, for a few turns;
/// the names match the game's `items::Boost`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Boost {
    Haste,
    Guard,
    Power,
    Regen,
    Focus,
}

impl Boost {
    /// The boost named `name` in items.lisp, e.g. `haste`.
    fn named(name: &str) -> Option<Boost> {
        match name {
            "haste" => Some(Boost::Haste),
            "guard" => Some(Boost::Guard),
            "power" => Some(Boost::Power),
            "regen" => Some(Boost::Regen),
            "focus" => Some(Boost::Focus),
            _ => None,
        }
    }
}

/// Where gear is worn; the names match the game's `items::Slot`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Slot {
    Weapon,
    Armor,
    Accessory,
}

/// A pose the party can strike on the map; the names match the game's
/// `battle::Pose`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Pose {
    Attack,
    Down,
    Cheer,
}

/// What gear raises; the names match the game's `items::Stat`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Stat {
    Attack,
    Defense,
    Speed,
    /// Only from an accessory.
    Luck,
}

impl Effect {
    /// Rust expression building the game's `items::Effect`.
    pub fn to_rust(&self) -> String {
        match self {
            Effect::Heal(hp) => format!("Effect::Heal({hp})"),
            Effect::HealFull => "Effect::HealFull".into(),
            Effect::HealAll(hp) => format!("Effect::HealAll({hp})"),
            Effect::Revive(hp) => format!("Effect::Revive({hp})"),
            Effect::Mp(mp) => format!("Effect::Mp({mp})"),
            Effect::Key => "Effect::Key".into(),
            Effect::Scroll => "Effect::Scroll".into(),
            Effect::Flee => "Effect::Flee".into(),
            Effect::Spell(spell, damage) => format!("Effect::Spell(Spell::{spell:?}, {damage})"),
            Effect::Blast(damage) => format!("Effect::Blast({damage})"),
            Effect::Equip(slot, stat, n) => {
                format!("Effect::Equip(Slot::{slot:?}, Stat::{stat:?}, {n})")
            }
            // They name other items and cards, which build.rs looks up.
            Effect::Grow(Growth::MaxHp, n) => format!("Effect::Grow(Growth::MaxHp, {n})"),
            Effect::Grow(Growth::MaxMp, n) => format!("Effect::Grow(Growth::MaxMp, {n})"),
            Effect::Grow(Growth::Stat(stat), n) => {
                format!("Effect::Grow(Growth::Stat(Stat::{stat:?}), {n})")
            }
            Effect::Seed(..) | Effect::Random(_) => unreachable!("written by build.rs"),
        }
    }
}

/// A card for the card game, from `cards.lisp`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Card {
    /// Name used in scripts, e.g. `(give slime-card)`.
    pub id: String,
    /// Name shown in the game.
    pub name: String,
    /// A character's or monster's sprite folder, for its picture; or an
    /// icon in Items, a file.
    pub sprite: String,
    /// 1 to 9: who wins when two cards point at each other.
    pub strength: u8,
    /// Which ways it points, a bit each, clockwise from up: see `ARROWS`.
    pub arrows: u8,
    pub about: String,
    /// One of a kind: opponents don't play it once the player has one.
    pub unique: bool,
    /// The two items it's redeemed for (Card★), by id.
    pub becomes: [String; 2],
    /// The row of the Cards it's in, by id, and what the snake gives for
    /// all of that, in Scales.
    pub row: String,
    pub scales: u8,
}

/// Cards in a row of `cards.lisp`, and side by side in the Cards.
pub const CARD_ROW: usize = 5;

/// Arrow names, clockwise from up, the bit of each its place.
pub const ARROWS: [&str; 8] = ["n", "ne", "e", "se", "s", "sw", "w", "nw"];

/// Parses `cards.lisp`: `(row id (scales n) (card …) …)`s of [`CARD_ROW`]
/// cards each, the last maybe fewer.
pub fn cards(src: &str) -> Result<Vec<Card>, String> {
    let mut cards: Vec<Card> = Vec::new();
    let rows = read(src)?;
    for (i, row) in rows.iter().enumerate() {
        let (head, args, line) = form(row)?;
        let usage = || format!("line {line}: expected (row id (scales n) (card …) …)");
        let ("row", [id, scales, row @ ..]) = (head, args) else {
            return Err(usage());
        };
        let ("scales", [n], _) = form(scales)? else {
            return Err(usage());
        };
        let (id, scales) = (symbol(id)?, int(n, 1..=99)? as u8);
        if cards.iter().any(|card| card.row == id) {
            return Err(format!("line {line}: row {id} twice"));
        }
        let last = i + 1 == rows.len();
        if row.len() != CARD_ROW && !(last && (1..CARD_ROW).contains(&row.len())) {
            return Err(format!(
                "line {line}: row {id} has {} cards, not {CARD_ROW}; only the last may have fewer",
                row.len()
            ));
        }
        for expr in row {
            let card = card(expr, id, scales)?;
            if cards.iter().any(|other| other.id == card.id) {
                return Err(format!(
                    "line {}: card {} defined twice",
                    expr.pos(),
                    card.id
                ));
            }
            cards.push(card);
        }
    }
    Ok(cards)
}

/// `forms` with each `(each-row …)` in them written out, once for each row
/// of `cards`: in it `{row}` in a name is the row's id, `{cards}` its
/// cards, one after another, and `{scales}` what the snake gives for it,
/// in text too.
fn each_row(forms: &[Expr], cards: &[Card]) -> Result<Vec<Expr>, String> {
    let mut out = Vec::new();
    for expr in forms {
        match expr {
            Expr::List(..) if let Ok(("each-row", body, line)) = form(expr) => {
                // Not quietly nothing: a test of it would pass.
                if cards.is_empty() {
                    return Err(format!("line {line}: (each-row …) without cards"));
                }
                for row in cards.chunk_by(|a, b| a.row == b.row) {
                    out.extend(each_row(&in_row(body, row), cards)?);
                }
            }
            Expr::List(list, at) => out.push(Expr::List(each_row(list, cards)?, *at)),
            other => out.push(other.clone()),
        }
    }
    Ok(out)
}

/// `forms` of an `(each-row …)` for the `row` of these cards.
fn in_row(forms: &[Expr], row: &[Card]) -> Vec<Expr> {
    let scales = row[0].scales;
    let mut out = Vec::new();
    for expr in forms {
        match expr {
            Expr::Symbol(word, at) if word == "{cards}" => {
                out.extend(row.iter().map(|card| Expr::Symbol(card.id.clone(), *at)));
            }
            Expr::Symbol(word, at) if word == "{scales}" => {
                out.push(Expr::Int(scales.into(), *at));
            }
            Expr::Symbol(word, at) => {
                out.push(Expr::Symbol(word.replace("{row}", &row[0].row), *at));
            }
            Expr::Str(text, at) => {
                out.push(Expr::Str(
                    text.replace("{scales}", &scales.to_string()),
                    *at,
                ));
            }
            Expr::List(list, at) => out.push(Expr::List(in_row(list, row), *at)),
            Expr::Int(..) => out.push(expr.clone()),
        }
    }
    out
}

/// One `(card id "Name" "Sprite" (strength n) (arrows dir …) "About it."
/// (becomes item item))` of the `row` worth `scales`.
fn card(expr: &Expr, row: &str, scales: u8) -> Result<Card, String> {
    let (head, args, line) = form(expr)?;
    let usage = || {
        format!(
            "line {line}: expected (card id \"Name\" \"Sprite\" (strength 1-15) \
                 (arrows n ne e se s sw w nw) \"About it.\" (becomes item item)), maybe unique \
                 after it; or (strength 0) (arrows) for a blocker"
        )
    };
    let ("card", [id, name, sprite, strength, arrows, about, rest @ ..]) = (head, args) else {
        return Err(usage());
    };
    let (mut unique, mut becomes) = (false, None);
    for expr in rest {
        match expr {
            Expr::Symbol(word, _) if word == "unique" && !unique => unique = true,
            _ => match form(expr) {
                Ok(("becomes", [a, b], _)) if becomes.is_none() => {
                    becomes = Some([symbol(a)?.to_owned(), symbol(b)?.to_owned()]);
                }
                _ => return Err(usage()),
            },
        }
    }
    let Some(becomes) = becomes else {
        return Err(usage());
    };
    let id = symbol(id)?;
    let ("strength", [n], _) = form(strength)? else {
        return Err(usage());
    };
    let ("arrows", dirs, _) = form(arrows)? else {
        return Err(usage());
    };
    let mut bits = 0u8;
    for dir in dirs {
        let name = symbol(dir)?;
        let Some(bit) = ARROWS.iter().position(|&a| a == name) else {
            return Err(format!(
                "line {}: {name} isn't an arrow: {}",
                dir.pos(),
                ARROWS.join(" ")
            ));
        };
        bits |= 1 << bit;
    }
    // Strength 0 and no arrows: a blocker, nothing else.
    let strength = int(n, 0..=15)? as u8;
    if (bits == 0) != (strength == 0) {
        return Err(format!(
            "line {line}: card {id} needs an arrow, or strength 0 and none"
        ));
    }
    Ok(Card {
        id: id.to_owned(),
        name: ascii(string(name)?, name.pos())?.to_owned(),
        sprite: string(sprite)?.to_owned(),
        strength,
        arrows: bits,
        about: ascii(string(about)?, about.pos())?.to_owned(),
        unique,
        becomes,
        row: row.to_owned(),
        scales,
    })
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Item {
    /// Name used in scripts.
    pub id: String,
    /// Name shown in the game.
    pub name: String,
    /// Image file.
    pub icon: String,
    pub effect: Effect,
    pub description: String,
    /// What shops ask for it; it sells for half. Without one, shops don't
    /// buy or sell it.
    pub price: Option<u16>,
    /// The most the bag holds of it, `(most n)`.
    pub most: u8,
    /// Hidden, for weapons: added chance in a hundred of a critical hit.
    pub critical: u8,
    /// Hidden, for weapons: chance in a hundred that a hit kills outright.
    pub kill: u8,
    /// Hidden, for gear: chance in a hundred of striking back when hit.
    pub counter: u8,
    /// For gear: another stat it changes, up or down.
    pub also: Option<(Stat, i16)>,
    /// For a weapon: how many scrolls it holds; for an accessory, how many
    /// are burned in.
    pub slots: u8,
    /// The skill a scroll teaches in a weapon's slot, from skills.lisp.
    pub teaches: Option<String>,
    /// A dark scroll's curse, instead of teaching anything.
    pub curse: Option<Curse>,
    /// A scroll burned into a weapon for so many times the AP its other
    /// slots get, instead of teaching anything.
    pub ap_times: Option<u8>,
    /// A scroll burned into an accessory for HP or MP back in battle,
    /// instead of teaching anything.
    pub passive: Option<Passive>,
    /// The Empty Scroll, `(empty)`: in a catching accessory's slot, it
    /// turns into the scroll of a foe's skill that hits the wearer.
    pub empty: bool,
    /// An accessory whose slot takes only the Empty Scroll, `(accessory
    /// (catches))`.
    pub catches: bool,
    /// Bait for fishing, `(bait)`, and which fish go for it.
    pub bait: Option<Bait>,
    /// A rod, an accessory whose slot takes only bait, `(accessory
    /// (bait))`.
    pub rod: bool,
    /// Gear only some can wear, `(only …)`.
    pub only: Option<Only>,
    /// A bad scroll's penalty while it's worn, instead of teaching
    /// anything; and the scroll it purifies into, by id.
    pub bad: Option<Bad>,
    pub purifies: Option<String>,
    /// For a weapon: the scrolls burned into its first slots, by id, there
    /// while it's worn and never coming out. For an accessory: scrolls
    /// whose gains are its stats, see [`burn_in`].
    pub burned: Vec<String>,
    /// For food: what it does in battle besides healing.
    pub boost: Option<Boost>,
}

/// Whom gear is for, if not for everyone.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Only {
    /// `(only id)`: one character, by id.
    One(String),
    /// `(only girls)`: every `(girl)` of party.lisp.
    Girls,
    /// `(only boys)`: every `(boy)`.
    Boys,
}

impl Only {
    /// Whether `character` can wear it.
    pub fn fits(&self, character: &Character) -> bool {
        match self {
            Only::One(id) => *id == character.id,
            Only::Girls => character.girl == Some(true),
            Only::Boys => character.girl == Some(false),
        }
    }
}

/// Most scrolls burned into an accessory, as a weapon holds at most.
const MAX_BURNED: usize = 2;

/// Folds the gains of the scrolls burned into accessories into their
/// stats, as if their own: `(accessory (burned wall-scroll))` is DEF +6;
/// a bad scroll's stat penalty too, after the good ones: with
/// `sloth-scroll`, SPD -3 besides. A bad scroll's Leak is the game's, in
/// battle.
/// Scrolls of a gain or with a passive burn into one, two stats at most
/// with its own; a passive's, and a gain to HP or MP, are the game's.
pub fn burn_in(items: &mut [Item], skills: &[Skill]) -> Result<(), String> {
    for i in 0..items.len() {
        // Each burned scroll: whether it's dark, its skill or what's bad
        // about it; the good ones first, so the bad ones' penalties fall on
        // other stats.
        let mut burned: Vec<_> = items[i]
            .burned
            .iter()
            .map(|id| {
                let scroll = items.iter().find(|item| item.id == *id);
                let kind = scroll
                    .and_then(|scroll| scroll.teaches.as_deref())
                    .and_then(|t| skills.iter().find(|s| s.id == t))
                    .map(|s| s.kind);
                // Dark, or more AP: into a weapon, teaching nothing; or one
                // with a passive, into an accessory.
                let dark = scroll.is_some_and(|s| s.curse.is_some() || s.ap_times.is_some());
                let passive = scroll.is_some_and(|s| s.passive.is_some());
                (id.clone(), dark, passive, kind, scroll.and_then(|s| s.bad))
            })
            .collect();
        burned.sort_by_key(|(.., bad)| bad.is_some());
        let Item {
            id: gear,
            effect,
            also,
            ..
        } = &mut items[i];
        for (id, dark, passive, kind, bad) in &burned {
            let Effect::Equip(slot, raised, n) = effect else {
                return Err(format!("{gear}: only gear has scrolls burned in"));
            };
            let wrong = || {
                format!(
                    "{gear}: {id} can't be burned in: only dark scrolls, those giving \
                     more AP, and those that teach a spell or technique, go into a weapon, \
                     and scrolls raising a stat, bad ones, or those with a (passive …), \
                     into an accessory"
                )
            };
            let more = || format!("{gear}: more than two stats");
            match (*slot, kind, bad) {
                (Slot::Weapon, ..) if *dark => {}
                (Slot::Accessory, ..) if *passive => {}
                // Lent while it's held, see the game's `Stats::lent`.
                (Slot::Weapon, Some(kind), None) if !matches!(kind, SkillKind::Gain(..)) => {}
                (Slot::Accessory, Some(SkillKind::Gain(Growth::Stat(stat), gain)), _) => match also
                {
                    _ if *n == 0 => (*raised, *n) = (*stat, *gain),
                    _ if raised == stat => *n += gain,
                    None => *also = Some((*stat, *gain as i16)),
                    Some((other, m)) if other == stat => *m += *gain as i16,
                    Some(_) => return Err(more()),
                },
                (Slot::Accessory, Some(SkillKind::Gain(..)), _) => {}
                (Slot::Accessory, _, Some(Bad::Leak(_))) => {}
                (Slot::Accessory, _, Some(Bad::Stat(stat, by))) => match also {
                    _ if raised == stat && *n > 0 => {
                        return Err(format!("{gear}: {id} lowers what it raises"));
                    }
                    None => *also = Some((*stat, (*by).into())),
                    Some((other, m)) if other == stat => *m += i16::from(*by),
                    Some(_) => return Err(more()),
                },
                _ => return Err(wrong()),
            }
        }
        // Bad gear: something good about it too, its own stat or a scroll.
        let bad = burned.iter().any(|(.., bad)| bad.is_some());
        let good = burned.iter().any(|(.., bad)| bad.is_none());
        if bad && !good && matches!(effect, Effect::Equip(_, _, 0)) {
            return Err(format!("{gear}: a bad scroll needs a good one beside it"));
        }
    }
    Ok(())
}

/// What a bad scroll does to whoever wears it, burned into an accessory;
/// the names match the game's `items::Bad`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Bad {
    /// One in this many of their turns in battle, 1 MP lost.
    Leak(u8),
    /// So much off a stat: attack, defense or speed.
    Stat(Stat, i8),
}

/// What a scroll gives whoever wears it, burned into an accessory, where
/// in a weapon it teaches; the names match the game's `items::Passive`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Passive {
    /// At each of their turns in battle, so much in a hundred of their
    /// most HP or MP back.
    Hp(u8),
    Mp(u8),
    /// This element's damage halved.
    Resist(Spell),
    /// A monster's spell bounced back, so many times in a hundred.
    Mirror(u8),
    /// A dish's boost as a battle starts.
    Boost(Boost),
    /// The monsters' HP bars.
    Scan,
}

impl Passive {
    pub fn to_rust(self) -> String {
        match self {
            Passive::Resist(spell) => format!("Passive::Resist(Spell::{spell:?})"),
            Passive::Boost(boost) => format!("Passive::Boost(Boost::{boost:?})"),
            other => format!("Passive::{other:?}"),
        }
    }
}

/// What a dark scroll does to whoever wears it, burned into their weapon;
/// the names match the game's `items::Curse`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Curse {
    /// Techniques cost this many times their MP, in HP, and no MP.
    Blood(u8),
    /// One in this many of the HP their blows take comes back at them.
    Recoil(u8),
}

/// Reads the item list; an item's number is its position in it.
///
/// ```text
/// (item potion "Potion" "Potion/LifePot.png" (heal 30) "Restores 30 HP.")
/// (item katana "Katana" "WeaponCharacter/Katana/Sprite.png" (weapon (attack 4) (critical 15)) "A fine blade.")
/// (item mail "Mail" "Gear/Armor.png" (armor (defense 4) (speed -1)) "Heavy.")
/// (item sushi "Sushi" "Food/Sushi.png" (heal 80) "Fresh." (price 120) (boost haste))
/// ```
pub fn items(src: &str) -> Result<Vec<Item>, String> {
    let mut items: Vec<Item> = Vec::new();
    for expr in read(src)? {
        let (head, args, line) = form(&expr)?;
        let usage = || {
            format!(
                "line {line}: expected (item id \"Name\" \"icon.png\" effect \"Description\"), \
                 optionally followed by (price n), (teaches skill) or, for a dark scroll, \
                 (curse (blood n)) or (curse (recoil n)), for a bad one, \
                 (bad (leak n)) or (bad (speed -n)) (or attack, defense) and \
                 (purifies scroll), for one giving more AP, (ap-times n), for one \
                 that teaches, what it gives in an accessory, (passive what), hp n, mp n, \
                 resist element, mirror n, boost name or scan, for what heals, \
                 (boost haste|guard|power|regen|focus), and for bait, (bait) or (bait big); \
                 and (most n), how many the bag holds, 250 at most"
            )
        };
        let ("item", [id, name, icon, effect, description, rest @ ..]) = (head, args) else {
            return Err(usage());
        };
        let (mut price, mut boost, mut teaches, mut cursed) = (None, None, None, None);
        let mut most = 99;
        let (mut bad, mut purifies, mut ap_times, mut passive) = (None, None, None, None);
        let (mut empty, mut bait) = (false, None);
        for option in rest {
            match form(option)? {
                ("bait", [], _) if bait.is_none() => bait = Some(Bait::Any),
                ("bait", [which], _) if bait.is_none() && symbol(which)? == "big" => {
                    bait = Some(Bait::Big);
                }
                ("price", [n], _) if price.is_none() => price = Some(int(n, 1..=9999)? as u16),
                ("most", [n], _) => most = int(n, 1..=250)? as u8,
                ("teaches", [skill], _) if teaches.is_none() => {
                    teaches = Some(symbol(skill)?.to_owned());
                }
                ("curse", [curse], _) if cursed.is_none() => {
                    cursed = Some(match form(curse)? {
                        ("blood", [n], _) => Curse::Blood(int(n, 1..=9)? as u8),
                        ("recoil", [n], _) => Curse::Recoil(int(n, 1..=99)? as u8),
                        _ => return Err(usage()),
                    });
                }
                ("boost", [name], _) if boost.is_none() => {
                    boost = Some(Boost::named(symbol(name)?).ok_or_else(usage)?);
                }
                ("bad", [what], _) if bad.is_none() => {
                    bad = Some(match form(what)? {
                        ("leak", [n], _) => Bad::Leak(int(n, 1..=9)? as u8),
                        (stat, [n], _) => {
                            let stat = match stat {
                                "attack" => Stat::Attack,
                                "defense" => Stat::Defense,
                                "speed" => Stat::Speed,
                                _ => return Err(usage()),
                            };
                            Bad::Stat(stat, int(n, -99..=-1)? as i8)
                        }
                        _ => return Err(usage()),
                    });
                }
                ("purifies", [scroll], _) if purifies.is_none() => {
                    purifies = Some(symbol(scroll)?.to_owned());
                }
                ("ap-times", [n], _) if ap_times.is_none() => ap_times = Some(int(n, 2..=9)? as u8),
                ("empty", [], _) if !empty => empty = true,
                ("passive", [what], _) if passive.is_none() => {
                    passive = Some(match form(what)? {
                        ("hp", [n], _) => Passive::Hp(int(n, 1..=50)? as u8),
                        ("mp", [n], _) => Passive::Mp(int(n, 1..=50)? as u8),
                        ("mirror", [n], _) => Passive::Mirror(int(n, 1..=100)? as u8),
                        ("resist", [spell], _) => {
                            Passive::Resist(Spell::named(symbol(spell)?).ok_or_else(usage)?)
                        }
                        ("boost", [name], _) => {
                            Passive::Boost(Boost::named(symbol(name)?).ok_or_else(usage)?)
                        }
                        ("scan", [], _) => Passive::Scan,
                        _ => return Err(usage()),
                    });
                }
                _ => return Err(usage()),
            }
        }
        let id = symbol(id)?;
        if items.iter().any(|item| item.id == id) {
            return Err(format!("line {line}: item {id} defined twice"));
        }
        let wrong = || {
            format!(
                "line {}: expected (heal hp), (heal full), (heal-all hp), (revive hp), (fire n), (ice n), (thunder n), (rock n), key, flee, scroll, \
                 (seed item n), (random (item n) …), (grow max-hp|max-mp|attack|defense|speed n), \
                 or gear: (weapon (attack n)), \
                 (armor (defense n)) or (accessory (speed n)), any of attack, defense, speed \
                 (and luck for an accessory); \
                 a weapon may add (critical n), (kill n), (slots 1 or 2) and (burned scroll …), \
                 an accessory (burned scroll …), 1 or 2, with or without a stat of its own, \
                 or (slots 1), to purify a bad scroll in, (catches), a slot for the Empty \
                 Scroll, or (bait), a rod's, for bait, \
                 any gear (counter n), (only character, girls or boys) \
                 and another stat, up or down, like (speed -1)",
                effect.pos()
            )
        };
        let (mut critical, mut kill, mut counter, mut also, mut slots) = (0, 0, 0, None, 0);
        let (mut catches, mut rod, mut only) = (false, false, None);
        let mut burned = Vec::new();
        let effect = match effect {
            Expr::Symbol(key, _) if key == "key" => Effect::Key,
            Expr::Symbol(scroll, _) if scroll == "scroll" => Effect::Scroll,
            Expr::Symbol(flee, _) if flee == "flee" => Effect::Flee,
            _ => match form(effect)? {
                ("heal", [Expr::Symbol(full, _)], _) if full == "full" => Effect::HealFull,
                ("heal-all", [hp], _) => Effect::HealAll(int(hp, 1..=9999)? as u16),
                ("blast", [n], _) => Effect::Blast(int(n, 1..=9999)? as u16),
                ("revive", [hp], _) => Effect::Revive(int(hp, 1..=9999)? as u16),
                ("heal", [hp], _) => Effect::Heal(int(hp, 1..=9999)? as u16),
                ("mp", [mp], _) => Effect::Mp(int(mp, 1..=999)? as u16),
                ("grow", [stat, n], _) => {
                    let growth = match symbol(stat)? {
                        "max-hp" => Growth::MaxHp,
                        "max-mp" => Growth::MaxMp,
                        "attack" => Growth::Stat(Stat::Attack),
                        "defense" => Growth::Stat(Stat::Defense),
                        "speed" => Growth::Stat(Stat::Speed),
                        _ => return Err(wrong()),
                    };
                    Effect::Grow(growth, int(n, 1..=99)? as u16)
                }
                ("seed", [crop, n], _) => {
                    Effect::Seed(symbol(crop)?.to_owned(), int(n, 1..=99)? as u8)
                }
                ("random", choices, _) if !choices.is_empty() => {
                    let mut out = Vec::new();
                    for choice in choices {
                        let (id, [n], _) = form(choice)? else {
                            return Err(wrong());
                        };
                        out.push((id.to_owned(), int(n, 1..=255)? as u8));
                    }
                    Effect::Random(out)
                }
                (name, [n], _) if let Some(spell) = Spell::named(name) => {
                    Effect::Spell(spell, int(n, 1..=9999)? as u16)
                }
                (slot @ ("weapon" | "armor" | "accessory"), [first, extra @ ..], _) => {
                    let slot = match slot {
                        "weapon" => Slot::Weapon,
                        "armor" => Slot::Armor,
                        _ => Slot::Accessory,
                    };
                    let stat = |name| match name {
                        "attack" => Some(Stat::Attack),
                        "defense" => Some(Stat::Defense),
                        "speed" => Some(Stat::Speed),
                        "luck" if slot == Slot::Accessory => Some(Stat::Luck),
                        _ => None,
                    };
                    // An accessory may have no stat of its own, its burned
                    // scrolls' gains its stats: see `burn_in`; or a slot.
                    let (raised, own, extra) = match form(first)? {
                        ("burned" | "slots" | "catches" | "bait", _, _)
                            if slot == Slot::Accessory =>
                        {
                            (
                                Stat::Defense,
                                0,
                                core::slice::from_ref(first).iter().chain(extra),
                            )
                        }
                        (raised, [n], _) => (
                            stat(raised).ok_or_else(wrong)?,
                            int(n, 1..=999)? as u16,
                            [].iter().chain(extra),
                        ),
                        _ => return Err(wrong()),
                    };
                    // A weapon may add to the chance of critical hits, any
                    // gear a chance to strike back, and another stat.
                    for extra in extra {
                        match (slot, form(extra)?) {
                            (Slot::Weapon, ("critical", [n], _)) => {
                                critical = int(n, 0..=100)? as u8;
                            }
                            (Slot::Weapon, ("kill", [n], _)) => kill = int(n, 0..=100)? as u8,
                            (Slot::Weapon, ("slots", [n], _)) => slots = int(n, 1..=2)? as u8,
                            // A slot to purify a bad scroll in, nothing
                            // burned.
                            (Slot::Accessory, ("slots", [n], _)) if slots == 0 => {
                                slots = int(n, 1..=1)? as u8;
                            }
                            // A slot for the Empty Scroll only.
                            (Slot::Accessory, ("catches", [], _)) if slots == 0 => {
                                (slots, catches) = (1, true);
                            }
                            // A rod's, for bait only.
                            (Slot::Accessory, ("bait", [], _)) if slots == 0 => {
                                (slots, rod) = (1, true);
                            }
                            (_, ("only", [who], _)) if only.is_none() => {
                                only = Some(match symbol(who)? {
                                    "girls" => Only::Girls,
                                    "boys" => Only::Boys,
                                    id => Only::One(id.to_owned()),
                                });
                            }
                            (Slot::Weapon | Slot::Accessory, ("burned", scrolls, _))
                                if !scrolls.is_empty() && burned.is_empty() =>
                            {
                                for scroll in scrolls {
                                    burned.push(symbol(scroll)?.to_owned());
                                }
                                if slot == Slot::Accessory {
                                    if slots > 0 {
                                        return Err(format!(
                                            "line {line}: an accessory has a slot or \
                                             scrolls burned in, not both"
                                        ));
                                    }
                                    if burned.len() > MAX_BURNED {
                                        return Err(format!(
                                            "line {line}: {} scrolls burned into an accessory, \
                                             {MAX_BURNED} at most",
                                            burned.len()
                                        ));
                                    }
                                    slots = burned.len() as u8;
                                }
                            }
                            (_, ("counter", [n], _)) => counter = int(n, 0..=100)? as u8,
                            (_, (name, [n], _))
                                if let Some(other) = stat(name)
                                    && other != raised
                                    && own > 0
                                    && also.is_none() =>
                            {
                                let n = int(n, -999..=999)?;
                                if n == 0 {
                                    return Err(wrong());
                                }
                                also = Some((other, n as i16));
                            }
                            _ => return Err(wrong()),
                        }
                    }
                    Effect::Equip(slot, raised, own)
                }
                _ => return Err(wrong()),
            },
        };
        let heals = matches!(
            effect,
            Effect::Heal(_) | Effect::HealFull | Effect::HealAll(_)
        );
        if boost.is_some() && !heals {
            return Err(format!("line {line}: only what heals can boost"));
        }
        let kinds = [
            teaches.is_some(),
            cursed.is_some(),
            bad.is_some(),
            ap_times.is_some(),
            empty,
        ];
        let one = kinds.iter().filter(|&&k| k).count() == 1;
        if effect == Effect::Scroll && (!one || price.is_some()) {
            return Err(format!(
                "line {line}: a scroll needs (teaches skill) or, a dark one, (curse …), \
                 a bad one, (bad …), one giving more AP, (ap-times n), or the Empty \
                 Scroll, (empty); and isn't sold"
            ));
        }
        let scrolls_only = [cursed.is_some(), bad.is_some(), ap_times.is_some(), empty];
        if effect != Effect::Scroll && scrolls_only.contains(&true) {
            return Err(format!(
                "line {line}: only a scroll is dark, bad or gives more AP"
            ));
        }
        if passive.is_some() && teaches.is_none() {
            return Err(format!(
                "line {line}: only a scroll that teaches has a (passive …)"
            ));
        }
        if bad.is_some() != purifies.is_some() {
            return Err(format!(
                "line {line}: a bad scroll needs (purifies scroll), and only a bad one has it"
            ));
        }
        if burned.len() > usize::from(slots) {
            return Err(format!(
                "line {line}: {} scrolls burned into {slots} slots",
                burned.len()
            ));
        }
        let text = |expr| string(expr).and_then(|s| ascii(s, expr.pos()));
        items.push(Item {
            id: id.to_owned(),
            name: text(name)?.to_owned(),
            icon: string(icon)?.to_owned(),
            effect,
            description: text(description)?.to_owned(),
            price,
            most,
            critical,
            kill,
            counter,
            also,
            slots,
            teaches,
            curse: cursed,
            ap_times,
            passive,
            empty,
            catches,
            bait,
            rod,
            only,
            bad,
            purifies,
            burned,
            boost,
        });
    }
    // A bad scroll purifies into one that teaches.
    for item in &items {
        if let Some(id) = &item.purifies {
            let clean = items.iter().find(|i| i.id == *id);
            if clean.is_none_or(|i| i.effect != Effect::Scroll || i.teaches.is_none()) {
                return Err(format!(
                    "{}: purifies into {id}, which isn't a scroll that teaches",
                    item.id
                ));
            }
        }
    }
    // What's burned into gear is a scroll: Care heals too.
    for item in &items {
        for id in &item.burned {
            let scroll = items.iter().find(|i| i.id == *id);
            if scroll.is_none_or(|i| i.effect != Effect::Scroll && i.teaches.is_none()) {
                return Err(format!("{}: {id}, burned in, isn't a scroll", item.id));
            }
        }
    }
    if items.len() > usize::from(u16::MAX) {
        return Err("too many items".into());
    }
    // What seeds grow must be items, and not seeds themselves.
    for item in &items {
        if let Effect::Seed(crop, _) = &item.effect {
            let grown = items.iter().find(|i| i.id == *crop);
            if grown.is_none_or(|i| matches!(i.effect, Effect::Seed(..))) {
                return Err(format!(
                    "{}: grows {crop}, which isn't an item to eat or use",
                    item.id
                ));
            }
        }
    }
    Ok(items)
}

/// A song for the Pan Flute, from `songs.lisp`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Song {
    /// Name used in scripts, e.g. `(teach-song lullaby)`.
    pub id: String,
    pub name: String,
    /// Its notes, by [`NOTES`].
    pub notes: Vec<u8>,
    /// How long each note lasts, in tenths of a second.
    pub beats: Vec<u8>,
    pub about: String,
    /// What it does played in battle, if anything.
    pub battle: Option<SongEffect>,
    /// What it does played on the map, if anything, besides what NPCs
    /// make of it.
    pub map: Option<OnMap>,
}

/// What a song does played on the map: `(map sleep)`, `(map dance)`,
/// `(map clear)` or `(map rain)`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OnMap {
    /// Monsters nearby fall asleep: no fight unless struck first.
    Sleep,
    /// Monsters nearby dance, seeing nothing, till the map's left.
    Dance,
    /// The day's rain clears.
    Clear,
    /// It rains for the day, where it can.
    Rain,
}

/// What a monster is busy with on the map, see [`Op::Idle`]; the names
/// match the game's `npc::Idle`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Idle {
    /// Asleep: sees nothing, and wakes when someone comes near, unless
    /// they sneak.
    Doze,
    /// Sees half as far.
    Eat,
    /// Hops and turns about.
    Dance,
    /// Faces another of its kind nearby, bubbles going; sees half as far.
    Chat,
}

/// What a song does played in battle.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SongEffect {
    /// A dish's boost on everyone standing, half as strong.
    Boost(Boost),
    /// The monsters lose their next turn, but not a boss.
    Sleep,
    /// The monsters' turns come half as often for three of them, but not
    /// a boss's.
    Slow,
}

/// The Pan Flute's notes, low to high, by the button that plays each.
pub const NOTES: [&str; 7] = ["down", "left", "right", "up", "a", "x", "y"];
/// The most notes a song has, and the fewest.
pub const SONG_NOTES: std::ops::RangeInclusive<usize> = 3..=13;
/// The flag a song learnt sets, this before its id; and the event an
/// `(on song …)` runs on, this before the song's id, or a tune's notes.
pub const SONG_FLAG: &str = "song:";

/// Ticks each note of a `(hum (notes …))` lasts.
const HUM_TICKS: u16 = 30;

/// The event `(on song (notes …) …)` runs on, a tune of the player's own
/// heard: [`SONG_FLAG`], then a digit each note, see [`NOTES`].
pub fn tune_event(notes: &[u8]) -> String {
    let digits: String = notes.iter().map(|&n| char::from(b'0' + n)).collect();
    format!("{SONG_FLAG}{digits}")
}

/// The most buttons a code has, `(code …)`; must match `MAX_CODE` in the
/// game's `dialogue.rs`.
pub const MAX_CODE: usize = 8;

/// The buttons `list` names, see [`NOTES`].
fn buttons(list: &[Expr], what: &str) -> Result<Vec<u8>, String> {
    (list.iter())
        .map(|button| {
            let name = symbol(button)?;
            let n = NOTES.iter().position(|&n| n == name);
            n.map(|n| n as u8).ok_or_else(|| {
                let at = button.pos();
                format!("line {at}: no {what} {name} ({})", NOTES.join(", "))
            })
        })
        .collect()
}

/// A code's buttons, 1 to [`MAX_CODE`] of them.
fn code(list: &[Expr], at: Pos) -> Result<Vec<u8>, String> {
    let code = buttons(list, "button")?;
    match (1..=MAX_CODE).contains(&code.len()) {
        true => Ok(code),
        false => Err(format!("line {at}: a code has 1 to {MAX_CODE} buttons")),
    }
}

/// The notes `list` names, each a button, see [`NOTES`]: from 3 to 13 of
/// them, as a song's.
fn notes(list: &[Expr], at: Pos) -> Result<Vec<u8>, String> {
    let notes = buttons(list, "note")?;
    if !SONG_NOTES.contains(&notes.len()) {
        return Err(format!(
            "line {at}: a song has {} to {} notes",
            SONG_NOTES.start(),
            SONG_NOTES.end()
        ));
    }
    Ok(notes)
}

/// The songs in `src`: `(song id "Name" (notes …) (beats …) "About
/// it.")`, each note a button, see [`NOTES`], and how long it lasts, in
/// tenths of a second; then, if it does something on the map, `(map …)`,
/// see [`OnMap`], and in battle, `(battle sleep)`, `(battle slow)` or a
/// boost, see [`SongEffect`]. No song may end the way a shorter one goes,
/// or it would never be played.
pub fn songs(src: &str) -> Result<Vec<Song>, String> {
    let mut songs: Vec<Song> = Vec::new();
    for expr in read(src)? {
        let (head, args, line) = form(&expr)?;
        let usage = || {
            format!(
                "line {line}: expected (song id \"Name\" (notes …) (beats …) \"About it.\" \
                 [(map sleep|dance|clear)] [(battle sleep|slow|haste|guard|power|regen|focus)])"
            )
        };
        let ("song", [id, name, notes, beats, about, extra @ ..]) = (head, args) else {
            return Err(usage());
        };
        let (mut map, mut battle) = (None, None);
        for expr in extra {
            match form(expr)? {
                ("map", [effect], _) if map.is_none() => {
                    map = Some(match symbol(effect)? {
                        "sleep" => OnMap::Sleep,
                        "dance" => OnMap::Dance,
                        "clear" => OnMap::Clear,
                        "rain" => OnMap::Rain,
                        _ => return Err(usage()),
                    });
                }
                ("battle", [effect], _) if battle.is_none() => {
                    battle = Some(match symbol(effect)? {
                        "sleep" => SongEffect::Sleep,
                        "slow" => SongEffect::Slow,
                        name => SongEffect::Boost(Boost::named(name).ok_or_else(usage)?),
                    });
                }
                _ => return Err(usage()),
            }
        }
        let id = symbol(id)?;
        if songs.iter().any(|song| song.id == id) {
            return Err(format!("line {line}: song {id} defined twice"));
        }
        let ("notes", notes, at) = form(notes)? else {
            return Err(format!("line {line}: expected (notes …)"));
        };
        let notes = self::notes(notes, at)?;
        if let Some(other) =
            (songs.iter()).find(|o| o.notes.ends_with(&notes) || notes.ends_with(&o.notes))
        {
            return Err(format!("line {line}: {id} ends as {} goes", other.id));
        }
        let ("beats", beats, at) = form(beats)? else {
            return Err(format!("line {line}: expected (beats …)"));
        };
        let beats = (beats.iter())
            .map(|b| int(b, 1..=20).map(|b| b as u8))
            .collect::<Result<Vec<u8>, String>>()?;
        if beats.len() != notes.len() {
            return Err(format!(
                "line {at}: a beat for each of the {} notes",
                notes.len()
            ));
        }
        songs.push(Song {
            id: id.to_owned(),
            name: ascii(string(name)?, line)?.to_owned(),
            notes,
            beats,
            about: ascii(string(about)?, line)?.to_owned(),
            battle,
            map,
        });
    }
    Ok(songs)
}

/// A character who can be in the party.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Character {
    /// Name used in scripts.
    pub id: String,
    pub name: String,
    /// Folder in the characters' assets.
    pub sprite: String,
    pub hp: u16,
    pub max_hp: u16,
    pub mp: u16,
    pub max_mp: u16,
    pub attack: u16,
    pub defense: u16,
    /// Turns come around faster for higher speed.
    pub speed: u16,
    /// Against a foe's, how likely their strikes land: [`LUCK`] if not
    /// given.
    pub luck: u16,
    /// Ids of the items they start with on.
    pub gear: Vec<String>,
    /// Scrolls they start with in their weapon's free slots, by id, and
    /// the AP each has towards its skill.
    pub scrolls: Vec<(String, u16)>,
    /// The id of a food that heals them half as much again.
    pub favorite: Option<String>,
    /// Whether gear for girls fits them, `(girl)`, or for boys, `(boy)`;
    /// neither if not given.
    pub girl: Option<bool>,
    /// What they say, one or another, to a cursed weapon when most at home
    /// in leaf magic.
    pub refuses: Vec<String>,
    /// How at home with each element they are, -50 to 50, in the order of
    /// [`Spell`], then leaf magic (healing): faster to learn, stronger to
    /// cast.
    pub affinity: [i8; 5],
}

/// The longest line of a `(refuses …)`, their name before it: must match the
/// game's `items::Message`.
const REFUSAL: usize = 40;

/// Reads the character list; a character's number is its position in it.
///
/// ```text
/// (character hiro "Hiro" "NinjaBlue" (hp 64 100) (mp 10 10) (attack 12) (defense 8) (speed 10) (gear ninjaku))
/// ```
pub fn characters(src: &str) -> Result<Vec<Character>, String> {
    let mut characters: Vec<Character> = Vec::new();
    for expr in read(src)? {
        let (head, args, line) = form(&expr)?;
        let ("character", [id, name, sprite, stats @ ..]) = (head, args) else {
            return Err(format!(
                "line {line}: expected (character id \"Name\" \"Sprite\" (hp now max) (mp now max) (attack n) (defense n) (speed n))"
            ));
        };
        let id = symbol(id)?;
        if characters.iter().any(|c| c.id == id) {
            return Err(format!("line {line}: character {id} defined twice"));
        }
        let mut c = Character {
            id: id.to_owned(),
            name: ascii(string(name)?, name.pos())?.to_owned(),
            sprite: string(sprite)?.to_owned(),
            hp: 0,
            max_hp: 0,
            mp: 0,
            max_mp: 0,
            attack: 0,
            defense: 0,
            speed: 0,
            luck: LUCK,
            gear: Vec::new(),
            scrolls: Vec::new(),
            favorite: None,
            girl: None,
            refuses: Vec::new(),
            affinity: [0; 5],
        };
        let stat = |e: &Expr| int(e, 0..=9999).map(|n| n as u16);
        for expr in stats {
            match form(expr)? {
                ("hp", [now, max], _) => (c.hp, c.max_hp) = (stat(now)?, stat(max)?),
                ("mp", [now, max], _) => (c.mp, c.max_mp) = (stat(now)?, stat(max)?),
                ("attack", [n], _) => c.attack = stat(n)?,
                ("defense", [n], _) => c.defense = stat(n)?,
                ("speed", [n], _) => c.speed = stat(n)?,
                ("luck", [n], _) => c.luck = stat(n)?,
                ("gear", items, _) => {
                    for item in items {
                        c.gear.push(symbol(item)?.to_owned());
                    }
                }
                ("favorite", [item], _) => c.favorite = Some(symbol(item)?.to_owned()),
                ("girl", [], _) => c.girl = Some(true),
                ("boy", [], _) => c.girl = Some(false),
                ("refuses", lines @ [_, ..], _) => {
                    for said in lines {
                        let (said, at) = (string(said)?, said.pos());
                        // "Hana: " before it.
                        let long = c.name.len() + 2 + ascii(said, at)?.len();
                        if long > REFUSAL {
                            return Err(format!(
                                "line {at}: {long} letters with their name, {REFUSAL} at most"
                            ));
                        }
                        c.refuses.push(said.to_owned());
                    }
                }
                ("scrolls", scrolls, _) => {
                    for scroll in scrolls {
                        let (id, [ap], _) = form(scroll)? else {
                            return Err(format!("line {line}: expected (scrolls (item ap) …)"));
                        };
                        c.scrolls.push((id.to_owned(), stat(ap)?));
                    }
                }
                ("affinity", elements, _) => {
                    for element in elements {
                        let (name, [n], line) = form(element)? else {
                            return Err(format!("line {}: expected (fire n)", element.pos()));
                        };
                        // Leaf magic after the elements, with no opposite.
                        let at = match (Spell::named(name), name) {
                            (Some(spell), _) => spell as usize,
                            (None, "leaf") => 4,
                            _ => return Err(format!("line {line}: no element {name}")),
                        };
                        c.affinity[at] = int(n, -50..=50)? as i8;
                    }
                }
                (other, _, line) => return Err(format!("line {line}: unknown stat {other}")),
            }
        }
        if c.max_hp == 0 || c.hp > c.max_hp || c.mp > c.max_mp {
            return Err(format!(
                "line {line}: {id} needs (hp now max) with now <= max, max > 0"
            ));
        }
        if c.speed == 0 {
            return Err(format!("line {line}: {id} needs (speed n) above 0"));
        }
        characters.push(c);
    }
    if characters.is_empty() {
        return Err("no characters; the first one starts in the party".into());
    }
    Ok(characters)
}

/// A kind of monster.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Monster {
    /// Name used in maps.
    pub id: String,
    pub name: String,
    /// Folder in the monsters' assets.
    pub sprite: String,
    pub hp: u16,
    pub attack: u16,
    pub defense: u16,
    pub speed: u16,
    /// Against a foe's, how likely its strikes land: [`LUCK`] if not given.
    pub luck: u16,
    /// What beating one gives the party.
    /// What beating it teaches the scrolls in the party's weapons.
    pub ap: u16,
    pub gold: u16,
    /// What can be stolen from it, `(steal item n)`, n in a hundred; its
    /// chance drops if none.
    pub steals: Vec<(String, u8)>,
    /// A track for its battles instead of the usual one.
    pub music: Option<String>,
    /// What Scan says of it, `(about "…")`.
    pub about: Option<String>,
    /// A boss: there's no running from it.
    pub boss: bool,
    /// What it makes of an element: `(immune fire)` or `(absorb fire)`.
    pub element: Option<(Affinity, Spell)>,
    /// What it does: `(on turn …)`, `(on attacked …)`, `(on dead …)`.
    pub script: Script,
    /// A rare kind it is now and then instead, chance in a hundred:
    /// `(rare gold-slime 5)`.
    pub rare: Option<(String, u8)>,
    /// How far ahead it sees, in tiles, placed without a `reach`:
    /// `(sight n)`, 1 if not given, 2 at most.
    pub sight: u8,
    /// A monster that comes with it into battle, in the middle, seen only
    /// through Scan★, doing nothing: `(weak-point id)`.
    pub weak_point: Option<String>,
    /// What it does on the map, placed without a script of its own: NPC
    /// scripts made of `(routine [name] …)`'s steps, the unnamed one by
    /// default, a named one picked by a `routine` property. Each starts a
    /// random while in, then loops, so two of a kind don't go in step.
    pub routines: Vec<(Option<String>, String)>,
    /// How it strikes, `(anim name)`: `claw` if not given; how it bites to
    /// drain, `(anim drain name)`, as it strikes if not given; and saps,
    /// `(anim sap name)`, `ice` if not given.
    pub anim: Option<String>,
    pub drain_anim: Option<String>,
    pub sap_anim: Option<String>,
}

/// What a monster makes of an element, see [`Monster::element`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Affinity {
    Immune,
    Absorb,
}

/// Reads the monster list.
///
/// ```text
/// (monster slime "Slime" "Slime" (hp 30) (attack 8) (defense 4) (speed 6) (ap 6) (gold 3))
/// (monster cyclops "Cyclops" "DemonCyclop" (hp 350) ... (music "34  - Fight") (boss)
///   (on turn (when (alone 5) (revive)) (attack)))
/// ```
pub fn monsters(src: &str, flags: &mut Flags, defs: Defs) -> Result<Vec<Monster>, String> {
    let mut monsters: Vec<Monster> = Vec::new();
    let mut scripts: Vec<Vec<Expr>> = Vec::new();
    for expr in read(src)? {
        let (head, args, line) = form(&expr)?;
        let ("monster", [id, name, sprite, stats @ ..]) = (head, args) else {
            return Err(format!(
                "line {line}: expected (monster id \"Name\" \"Sprite\" (hp n) (attack n) (defense n) (speed n) (ap n) (gold n))"
            ));
        };
        let id = symbol(id)?;
        if monsters.iter().any(|m| m.id == id) {
            return Err(format!("line {line}: monster {id} defined twice"));
        }
        let mut m = Monster {
            id: id.to_owned(),
            name: ascii(string(name)?, name.pos())?.to_owned(),
            sprite: string(sprite)?.to_owned(),
            hp: 0,
            attack: 0,
            defense: 0,
            speed: 0,
            luck: LUCK,
            ap: 0,
            gold: 0,
            music: None,
            about: None,
            boss: false,
            element: None,
            script: Script::default(),
            rare: None,
            weak_point: None,
            steals: Vec::new(),
            sight: 1,
            routines: Vec::new(),
            anim: None,
            drain_anim: None,
            sap_anim: None,
        };
        let mut sections = Vec::new();
        for expr in stats {
            let (stat, value) = match form(expr)? {
                ("on", _, _) => {
                    sections.push(expr.clone());
                    continue;
                }
                ("music", [track], _) => {
                    m.music = Some(string(track)?.to_owned());
                    continue;
                }
                ("boss", [], _) => {
                    m.boss = true;
                    continue;
                }
                ("about", [text], _) => {
                    m.about = Some(ascii(string(text)?, text.pos())?.to_owned());
                    continue;
                }
                ("steal", [item, n], _) => {
                    m.steals
                        .push((symbol(item)?.to_owned(), int(n, 1..=99)? as u8));
                    continue;
                }
                ("anim", [what, name @ ..], line) if !name.is_empty() => {
                    let name = Some(anims::named(name, line)?.0);
                    match symbol(what)? {
                        "drain" => m.drain_anim = name,
                        "sap" => m.sap_anim = name,
                        _ => {
                            return Err(format!(
                                "line {line}: expected (anim name), (anim drain name) or \
                                 (anim sap name)"
                            ));
                        }
                    }
                    continue;
                }
                ("anim", name, line) => {
                    m.anim = Some(anims::named(name, line)?.0);
                    continue;
                }
                ("sight", [n], _) => {
                    m.sight = int(n, 0..=2)? as u8;
                    continue;
                }
                ("routine", args, line) => {
                    let (name, steps) = match args {
                        [Expr::Symbol(name, _), steps @ ..] => (Some(name.clone()), steps),
                        steps => (None, steps),
                    };
                    if m.routines.iter().any(|(n, _)| *n == name) {
                        return Err(format!("line {line}: {id} has that routine already"));
                    }
                    let steps: Vec<String> = steps.iter().map(|s| s.to_string()).collect();
                    let source = format!(
                        "(on start (one-of (wait 1) (wait 30) (wait 60) (wait 90) (wait 120)) \
                         (loop {}))",
                        steps.join(" ")
                    );
                    // Checked here, compiled for each one placed.
                    compile(&source, flags, defs)
                        .map_err(|e| format!("line {line}: {id}'s routine: {e}"))?;
                    m.routines.push((name, source));
                    continue;
                }
                ("weak-point", [kind], _) => {
                    m.weak_point = Some(symbol(kind)?.to_owned());
                    continue;
                }
                ("rare", [kind, n], _) => {
                    m.rare = Some((symbol(kind)?.to_owned(), int(n, 1..=99)? as u8));
                    continue;
                }
                (affinity @ ("immune" | "absorb"), [element], line) => {
                    let Some(spell) = Spell::named(symbol(element)?) else {
                        return Err(format!("line {line}: expected fire, ice, thunder or rock"));
                    };
                    if m.element.is_some() {
                        return Err(format!("line {line}: {id} has an element already"));
                    }
                    let affinity = match affinity {
                        "immune" => Affinity::Immune,
                        _ => Affinity::Absorb,
                    };
                    m.element = Some((affinity, spell));
                    continue;
                }
                ("hp", [n], _) => (&mut m.hp, n),
                ("attack", [n], _) => (&mut m.attack, n),
                ("defense", [n], _) => (&mut m.defense, n),
                ("speed", [n], _) => (&mut m.speed, n),
                ("luck", [n], _) => (&mut m.luck, n),
                ("ap", [n], _) => (&mut m.ap, n),
                ("gold", [n], _) => (&mut m.gold, n),
                (other, _, line) => return Err(format!("line {line}: unknown stat {other}")),
            };
            *stat = int(value, 0..=9999)? as u16;
        }
        if m.hp == 0 || m.speed == 0 || m.luck == 0 {
            return Err(format!(
                "line {line}: {id} needs (hp n), (speed n) and (luck n) above 0"
            ));
        }
        monsters.push(m);
        scripts.push(sections);
    }
    // Scripts last, to name any monster.
    let defs = Defs {
        monsters: &monsters,
        ..defs
    };
    let scripts: Vec<Script> = monsters
        .iter()
        .zip(&scripts)
        .map(|(m, sections)| {
            compile_monster(sections, flags, defs).map_err(|e| format!("{}: {e}", m.id))
        })
        .collect::<Result<_, _>>()?;
    for (m, script) in monsters.iter_mut().zip(scripts) {
        m.script = script;
    }
    for m in &monsters {
        if let Some((kind, _)) = &m.rare
            && !monsters.iter().any(|other| other.id == *kind)
        {
            return Err(format!("{}: no monster {kind} to be now and then", m.id));
        }
        if let Some(kind) = &m.weak_point
            && !monsters.iter().any(|other| other.id == *kind)
        {
            return Err(format!("{}: no monster {kind} for its weak point", m.id));
        }
    }
    Ok(monsters)
}

/// Luck, of characters and monsters, unless given.
pub const LUCK: u16 = 10;

/// Sound effects scripts can play, `(sound name)` in lower case: the
/// game's `Sfx` variant, and its file in the asset pack's `Audio`.
pub const SFX: &[(&str, &str)] = &[
    ("Talk", "Sounds/Menu/Move1.wav"),
    ("Cursor", "Sounds/Menu/Move2.wav"),
    ("Open", "Sounds/Menu/Menu8.wav"),
    ("Close", "Sounds/Menu/Cancel2.wav"),
    ("Item", "Jingles/Success1.wav"),
    ("Heal", "Sounds/Magic & Skill/Heal.wav"),
    ("Denied", "Sounds/Menu/Cancel.wav"),
    ("Door", "Sounds/Whoosh & Slash/Whoosh.wav"),
    ("Encounter", "Sounds/Alert/Alert3.wav"),
    ("Slash", "Sounds/Whoosh & Slash/Slash.wav"),
    ("Hit", "Sounds/Hit & Impact/Hit1.wav"),
    ("Defeat", "Sounds/Hit & Impact/Impact.wav"),
    ("Win", "Jingles/Success2.wav"),
    ("LevelUp", "Jingles/LevelUp1.wav"),
    ("GameOver", "Jingles/GameOver2.wav"),
    ("Boom", "Sounds/Elemental/Explosion2.wav"),
    ("Equip", "Sounds/Whoosh & Slash/Sword2.wav"),
    ("Coin", "Sounds/Bonus/Coin.wav"),
    ("Fire", "Sounds/Elemental/Fire.wav"),
    ("Revive", "Sounds/Magic & Skill/Spirit.wav"),
    ("Rest", "Jingles/Success3.wav"),
    ("Bird", "Sounds/Creature/Bird.wav"),
    ("Ice", "Sounds/Magic & Skill/Magic1.wav"),
    ("Thunder", "Sounds/Elemental/Explosion4.wav"),
    ("Rock", "Sounds/Hit & Impact/Impact3.wav"),
    ("Curse", "Jingles/GameOver4.wav"),
    ("Jump", "Sounds/Jump & Bounce/Jump.wav"),
    // A rustle, as the flute's sheets of songs move.
    ("Page", "Sounds/Elemental/Grass2.wav"),
];

/// The names [`SFX`] gives scripts.
pub fn sounds() -> Vec<String> {
    SFX.iter().map(|(name, _)| name.to_lowercase()).collect()
}

/// What goes where a command takes something, for an editor's completion,
/// see [`arg`].
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Arg {
    Command,
    Emote,
    Item,
    Flag,
    Character,
    Monster,
    Skill,
    Sound,
    Music,
    Card,
    Song,
}

/// What argument `n` (from 0) of command `head` is; with no head yet, what
/// starts a list inside one headed `parent`, like `pick-item`'s arms. Kept
/// by the compiler, and checked against it by its tests.
pub fn arg(head: Option<&str>, n: usize, parent: Option<&str>) -> Option<Arg> {
    let Some(head) = head else {
        return Some(match parent {
            Some("pick-item" | "take-items" | "shop" | "shop-scales") => Arg::Item,
            Some("take-spell") => Arg::Skill,
            _ => Arg::Command,
        });
    };
    Some(match (head, n) {
        ("take" | "has" | "worn" | "picked" | "drop" | "steal" | "use", 0) | ("give", _) => {
            Arg::Item
        }
        ("shop" | "shop-scales" | "pick-item" | "take-items", _) => Arg::Item,
        (
            "set" | "clear" | "tomorrow" | "when" | "unless" | "if" | "not" | "and" | "or" | "flag",
            _,
        ) => Arg::Flag,
        ("join" | "leave" | "in-party" | "turn-to", 0) | ("emote", 1) => Arg::Character,
        ("emote", 0) => Arg::Emote,
        ("fight", 1) | ("summon" | "become" | "hurt", 0) => Arg::Monster,
        ("cast" | "can-cast" | "tech", 0) => Arg::Skill,
        ("sound", 0) => Arg::Sound,
        ("music", 0) => Arg::Music,
        ("teach-song" | "knows-song", 0) => Arg::Song,
        ("errand", 2) => Arg::Item,
        ("deck", _) => Arg::Card,
        _ => return None,
    })
}

/// What scripts can name, to check names and number them.
#[derive(Debug, Default, Clone, Copy)]
pub struct Defs<'a> {
    pub items: &'a [Item],
    /// For `(cast …)`.
    pub skills: &'a [Skill],
    pub cards: &'a [Card],
    pub characters: &'a [Character],
    /// Sound effects, as `(sound name)` names them.
    pub sounds: &'a [String],
    /// For `(teach-song …)` and `(on song …)`.
    pub songs: &'a [Song],
    pub monsters: &'a [Monster],
    /// Names for `{id}` in text, from `consts.lisp`.
    pub consts: &'a [(String, String)],
    /// Where `(include "file")` finds files.
    pub dir: Option<&'a std::path::Path>,
    /// The object's properties, by name, for `prop:name`.
    pub props: &'a [(String, String)],
}

/// Names written into text as `{id}`, from `(const id "text")` forms.
pub fn consts(src: &str) -> Result<Vec<(String, String)>, String> {
    let forms = read(src)?;
    if let Some(other) = forms.iter().find(|e| !is_const(e)) {
        let line = form(other).map_or(Pos::default(), |(_, _, line)| line);
        return Err(format!("line {line}: expected (const id \"text\")"));
    }
    local_consts(&forms)
}

/// Whether `expr` is a `(const …)` form.
fn is_const(expr: &Expr) -> bool {
    form(expr).is_ok_and(|(head, _, _)| head == "const")
}

/// The names `(const id "text")` forms among `forms` give, for `{id}` in
/// text: `consts.lisp`'s, or a script file's own, for its text and tests.
pub fn local_consts(forms: &[Expr]) -> Result<Vec<(String, String)>, String> {
    let mut list: Vec<(String, String)> = Vec::new();
    for expr in forms.iter().filter(|e| is_const(e)) {
        let (_, args, line) = form(expr)?;
        let [id, text] = args else {
            return Err(format!("line {line}: expected (const id \"text\")"));
        };
        let id = symbol(id)?;
        if list.iter().any(|(n, _)| n == id) {
            return Err(format!("line {line}: {id} twice"));
        }
        list.push((id.to_owned(), ascii(string(text)?, line)?.to_owned()));
    }
    Ok(list)
}

/// `text` with each `{id}` written out as `find` names it; one it doesn't
/// name is an error, or with `keep`, left as it is.
fn fill<'a>(
    text: &str,
    line: Pos,
    find: impl Fn(&str) -> Option<&'a str>,
    keep: bool,
) -> Result<String, String> {
    let mut out = String::new();
    let mut rest = text;
    while let Some(open) = rest.find('{') {
        let Some(close) = rest[open..].find('}') else {
            return Err(format!("line {line}: a {{ without a }}"));
        };
        let id = &rest[open + 1..open + close];
        out += &rest[..open];
        match find(id) {
            Some(name) => out += name,
            None if keep => out += &rest[open..=open + close],
            None => return Err(format!("line {line}: unknown name {{{id}}}")),
        }
        rest = &rest[open + close + 1..];
    }
    out += rest;
    Ok(out)
}

/// The `(const id "text")` of the script `src`, in `dir`, and of what it
/// includes: one script, its tests in a file included at the bottom
/// naming the consts at its top.
fn script_consts(
    src: &str,
    dir: Option<&std::path::Path>,
    depth: usize,
) -> Result<Vec<(String, String)>, String> {
    let forms = read(src)?;
    let mut consts = local_consts(&forms)?;
    let includes = forms.iter().filter_map(|e| match form(e) {
        Ok(("include", [file], _)) => string(file).ok(),
        _ => None,
    });
    for file in includes {
        // The compiler says what's wrong with an include.
        let (Some(dir), true) = (dir, depth < 4) else {
            continue;
        };
        let Ok(src) = std::fs::read_to_string(dir.join(file)) else {
            continue;
        };
        let theirs =
            script_consts(&src, Some(dir), depth + 1).map_err(|e| format!("{file}: {e}"))?;
        for (id, text) in theirs {
            if consts.iter().any(|(n, _)| *n == id) {
                return Err(format!("{file}: {id} twice"));
            }
            consts.push((id, text));
        }
    }
    Ok(consts)
}

/// The names for `{id}` in a script's text, from its `consts`: its own
/// `(const …)` (their text may name the rest), `consts.lisp`'s, and the
/// characters'.
fn names(consts: Vec<(String, String)>, defs: Defs) -> Result<Vec<(String, String)>, String> {
    let globals: Vec<(String, String)> = (defs.consts.iter().cloned())
        .chain((defs.characters.iter()).map(|c| (c.id.clone(), c.name.clone())))
        .collect();
    let mut names = Vec::new();
    for (id, text) in consts {
        let find = |id: &str| {
            globals
                .iter()
                .find(|(n, _)| n == id)
                .map(|(_, t)| t.as_str())
        };
        names.push((id, fill(&text, Pos::default(), find, false)?));
    }
    names.extend(globals);
    Ok(names)
}

/// `expr` with `{id}` in its text written out as `names` has it.
fn fill_all(expr: &Expr, names: &[(String, String)]) -> Result<Expr, String> {
    let find = |id: &str| names.iter().find(|(n, _)| n == id).map(|(_, t)| t.as_str());
    Ok(match expr {
        Expr::Str(text, line) => Expr::Str(fill(text, *line, find, false)?, *line),
        Expr::List(list, line) => Expr::List(
            list.iter()
                .map(|e| fill_all(e, names))
                .collect::<Result<_, _>>()?,
            *line,
        ),
        other => other.clone(),
    })
}

/// A number: a constant, the money there is, how many of an item are in
/// the bag, or two worked out.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Num {
    Int(u32),
    Money,
    /// How well the last song on the Pan Flute was played, 0 to 4.
    Grade,
    Count(u16),
    /// A monster's: its turn, from 1.
    Turn,
    /// A monster's, in `(on hit …)`: the damage of the blow that hit it.
    Damage,
    Calc(Calc, Box<Num>, Box<Num>),
}

impl Num {
    fn to_rust(&self) -> String {
        match self {
            Num::Calc(calc, a, b) => {
                format!(
                    "Num::Calc(Calc::{calc:?}, &{}, &{})",
                    a.to_rust(),
                    b.to_rust()
                )
            }
            num => format!("Num::{num:?}"),
        }
    }

    /// What it comes to, `leaf` saying what each number not worked out
    /// is; `None` for a division by 0.
    pub fn value(&self, leaf: &impl Fn(&Num) -> u32) -> Option<u32> {
        match self {
            Num::Calc(calc, a, b) => calc.apply(a.value(leaf)?, b.value(leaf)?),
            n => Some(leaf(n)),
        }
    }
}

/// Working two numbers out: never below 0 nor past the most there can be;
/// a division rounds down.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Calc {
    Add,
    Sub,
    Mul,
    Div,
    /// What's left after dividing.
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
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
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

/// Most things one `(give …)` gives.
const MAX_GIVEN: usize = 8;

/// Most items one shop sells.
pub const MAX_WARES: usize = 16;

/// Most items or branches one `(pick-item …)` has.
const MAX_PICKS: usize = 32;

/// The bubbles of `(emote …)`, in the order of the asset pack's
/// `Ui/Emote/emote1.png` to `emote30.png`.
pub const EMOTES: [&str; 30] = [
    "gasp",
    "nervous",
    "dizzy",
    "angry",
    "blank",
    "grin",
    "suspicious",
    "wink",
    "smug",
    "annoyed",
    "smile",
    "worried",
    "sad",
    "bored",
    "scared",
    "crying",
    "upset",
    "content",
    "frustrated",
    "dots",
    "alert",
    "alarm",
    "question",
    "figure",
    "puzzled",
    "heartbreak",
    "love",
    "sleepy",
    "star",
    "cross",
];
/// What `(tomorrow flag)` sets instead, `flag` with this before it; a
/// night's sleep sets `flag` then.
pub const TOMORROW: &str = "tomorrow:";
/// A flag starting with this is cleared when a map is entered: it lasts
/// only while the player stays on the map, like ice that thaws.
pub const HERE: &str = "here:";
/// Most choices a question has, as many as the game's text box shows.
pub const MAX_CHOICES: usize = 4;
/// Most guarded choices, `(when cond (choice …))`, in one question: each
/// doubles the copies of it.
const MAX_GUARDS: usize = 3;
/// What `(pick-item …)` asks for the second of a pair.
const SECOND_TITLE: &str = "And with what?";

/// What [`Compiler::guarded`] emits once for each way the guards go.
type Header<'a, 'f> = dyn FnMut(&mut Compiler<'a>, &[bool]) -> Result<(), String> + 'f;

/// The arms of a question, `(when cond arm)` and `(unless cond arm)`
/// unwrapped: each with the number of its guard, and the guards, each a
/// condition and whether it's `unless`.
#[allow(clippy::type_complexity)]
fn guarded_arms(
    args: &[Expr],
) -> Result<(Vec<(&Expr, Option<usize>)>, Vec<(&Expr, bool)>), String> {
    let (mut arms, mut guards) = (Vec::new(), Vec::new());
    for arg in args {
        match arg {
            Expr::List(parts, line)
                if matches!(parts.first().map(symbol), Some(Ok("when" | "unless"))) =>
            {
                let [head, cond, arm] = parts.as_slice() else {
                    return Err(format!("line {line}: expected (when cond (choice …))"));
                };
                arms.push((arm, Some(guards.len())));
                guards.push((cond, symbol(head) == Ok("unless")));
            }
            _ => arms.push((arg, None)),
        }
    }
    Ok((arms, guards))
}

/// A test in an NPC's script, `(test "name" step …)`: it plays the game
/// from beside the NPC, a step at a time. See the README's Tests.
#[derive(Debug, Clone, PartialEq)]
pub struct Test {
    pub name: String,
    /// The file it's in, if it's one the script includes.
    pub file: Option<String>,
    pub line: Pos,
    /// The map it plays on, `(map id)`, for a script on more than one.
    pub map: Option<String>,
    pub steps: Vec<TestStep>,
}

/// A step of a [`Test`], where it is and as written.
#[derive(Debug, Clone, PartialEq)]
pub struct TestStep {
    pub line: Pos,
    pub source: String,
    pub does: TestDoes,
}

/// Where a test step goes: someone on the map, a named point, or a tile.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Place {
    Named(String),
    Tile(i32, i32),
}

/// What a test step does.
#[derive(Debug, Clone, PartialEq)]
pub enum TestDoes {
    /// Script commands as written: run by an NPC of the test's own,
    /// nowhere to be seen.
    Script(String),
    /// A script condition as written, run so too: it holds.
    Expect(String),
    /// Standing beside someone, facing them, or on a point or a tile.
    At(Place),
    /// Walking there, the way found around what's in the way.
    WalkTo(Place),
    /// A at whoever's ahead, as `(on interact …)`, then A through what's
    /// said, to the end or to a question.
    Interact,
    /// The choice so named picked, then on as `Interact`.
    Answer(String),
    /// A button, by [`TEST_BUTTONS`], held for so many ticks.
    Press(u8, u16),
    /// Walking into a block that way, by [`Dir`], till it slides.
    Push(Dir),
    Wait(u16),
    /// Y, and the skill so named picked, cast; then on as `Talk`.
    Cast(String),
    /// The song so named played on the Pan Flute; then on as `Talk`.
    Play(String),
    /// These notes played on the Pan Flute, a tune; then on as `Talk`.
    Tune(Vec<u8>),
    /// These buttons pressed on the keypad up, a code.
    Enter(Vec<u8>),
    /// A picture of the screen so named saved, when they're asked for.
    Shot(String),
    /// The skill learnt, mastered or not, by the leader or a party member.
    Learn {
        skill: String,
        mastered: bool,
        who: Option<String>,
    },
    LearnSong(String),
    /// The monsters on the map gone, for a test that's not about them.
    NoMonsters,
    /// The game's random numbers started from this, for chance to come out
    /// the same each time.
    Seed(u32),
    /// This item picked from the bag, as a script's `pick-item` asks.
    Pick(String),
    /// The leader wears this item, from the bag.
    Wear(String),
    /// Everyone's HP down to at most this.
    Wound(u16),
    /// A night's sleep where the leader stands.
    Sleep,
    /// The battle that's up fought out, the party much too strong for it
    /// (won), or too weak (lost).
    Fight(bool),
    /// The game of cards that's up over, won or lost; neither, a draw.
    Cards(Option<bool>),
    /// Everyone at full HP, or not.
    FullHp(bool),
    /// A fight's up with this many foes in it, or not.
    Foes(u8, bool),
    /// The question asked offers a choice with this in it, or not.
    Offers(String, bool),
    /// This favour's in the journal, open or, `true`, done; or it isn't.
    Errand(String, bool, bool),
    /// The journal's main goal has this title, or doesn't.
    Goal(String, bool),
    /// What was said, or thought, since the last step that wasn't an
    /// `expect`, has this in it; or, `false`, doesn't.
    Said(String, bool),
    Thought(String, bool),
    /// The map the party's on is this one, or isn't.
    OnMap(String, bool),
    /// A shop up selling this item, or not.
    Sells(String, bool),
    /// This up, or not: one of [`TEST_UPS`].
    Up(String, bool),
}

/// The buttons `(press …)` names, in [`TestDoes::Press`]'s order.
/// What a test's `(up what)` can see up: a shop, the menu, a battle, a
/// game of cards, the flute, the save slots.
pub const TEST_UPS: &[&str] = &["shop", "menu", "fight", "cards", "giving", "flute", "save"];

pub const TEST_BUTTONS: [&str; 8] = ["down", "left", "right", "up", "a", "b", "x", "y"];

/// The tests in `src` and the files it includes (from `dir`), see
/// [`Test`]; anything but `(test …)` and `(include …)` skipped.
pub fn tests(src: &str, dir: Option<&std::path::Path>, defs: Defs) -> Result<Vec<Test>, String> {
    tests_as_in(src, dir, src, dir, defs)
}

/// The tests in `src`, a file in `dir`, and in what it includes; `{id}` in
/// them as in `script`, the whole script it's part of, in `script_dir`:
/// its own `(const …)`, those of what it includes, `consts.lisp`'s. A
/// test file included at the bottom of a script, read on its own, is
/// read as in that script.
pub fn tests_as_in(
    src: &str,
    dir: Option<&std::path::Path>,
    script: &str,
    script_dir: Option<&std::path::Path>,
    defs: Defs,
) -> Result<Vec<Test>, String> {
    let names = names(script_consts(script, script_dir, 0)?, defs)?;
    tests_named(src, dir, &names, defs.cards)
}

/// The tests in `src`, a file in `dir`, and in what it includes, `{id}`
/// in them as `names` has them, `(each-row …)` for the rows of `cards`.
fn tests_named(
    src: &str,
    dir: Option<&std::path::Path>,
    names: &[(String, String)],
    cards: &[Card],
) -> Result<Vec<Test>, String> {
    let mut tests = Vec::new();
    let forms = each_row(&read(src)?, cards)?;
    for expr in forms {
        let Ok((head, ..)) = form(&expr) else {
            continue;
        };
        // `{id}` in a test's text as in the script's.
        let expr = if head == "test" {
            fill_all(&expr, names)?
        } else {
            expr
        };
        let Ok((head, args, line)) = form(&expr) else {
            continue;
        };
        match (head, args) {
            ("include", [file]) => {
                let (file, Some(dir)) = (string(file)?, dir) else {
                    continue;
                };
                let src = std::fs::read_to_string(dir.join(file))
                    .map_err(|e| format!("line {line}: {file}: {e}"))?;
                let included = tests_named(&src, Some(dir), names, cards)
                    .map_err(|e| format!("{file}: {e}"))?;
                tests.extend(included.into_iter().map(|test| Test {
                    file: test.file.clone().or_else(|| Some(file.to_owned())),
                    ..test
                }));
            }
            ("test", [name, steps @ ..]) => tests.push(test(string(name)?, line, steps)?),
            ("test", _) => return Err(format!("line {line}: expected (test \"name\" step …)")),
            _ => {}
        }
    }
    Ok(tests)
}

impl Test {
    /// Checks the skills, songs and characters it names, and compiles its
    /// script steps and expects of script conditions: the script of the
    /// test's own NPC, a section `(on event step-n …)` for step `n`. An
    /// error names the test and the step's line.
    pub fn compile(&self, flags: &mut Flags, defs: Defs) -> Result<Script, String> {
        use std::fmt::Write;
        let at = |line: Pos, e: String| format!("line {line}: test {:?}: {e}", self.name);
        let (mut probe, mut lines) = (String::new(), Vec::new());
        for (k, step) in self.steps.iter().enumerate() {
            let named = |list: Vec<&str>, what: &str, id: &str| match list.contains(&id) {
                true => Ok(()),
                false => Err(at(step.line, format!("no {what} {id}"))),
            };
            let skills = || defs.skills.iter().map(|s| s.id.as_str()).collect();
            let songs = || defs.songs.iter().map(|s| s.id.as_str()).collect();
            match &step.does {
                TestDoes::Script(src) => writeln!(probe, "(on event step-{k} {src})").unwrap(),
                // A trap saying what didn't hold, unless it does.
                TestDoes::Expect(cond) => {
                    let trap = format!("{:?}", format!("expected {cond}"));
                    writeln!(probe, "(on event step-{k} (unless {cond} (trap {trap})))").unwrap();
                }
                TestDoes::Cast(id) => named(skills(), "skill", id)?,
                TestDoes::Learn { skill, who, .. } => {
                    named(skills(), "skill", skill)?;
                    if let Some(who) = who {
                        let characters = defs.characters.iter().map(|c| c.id.as_str()).collect();
                        named(characters, "character", who)?;
                    }
                }
                TestDoes::Play(id) | TestDoes::LearnSong(id) => named(songs(), "song", id)?,
                TestDoes::Sells(id, _) | TestDoes::Pick(id) | TestDoes::Wear(id) => {
                    named(
                        defs.items.iter().map(|i| i.id.as_str()).collect(),
                        "item",
                        id,
                    )?;
                }
                _ => continue,
            }
            if matches!(step.does, TestDoes::Script(_) | TestDoes::Expect(_)) {
                lines.push(step.line);
            }
        }
        // An error's line in the probe is a step's.
        compile(&probe, flags, defs).map_err(|e| {
            let line = e
                .strip_prefix("line ")
                .and_then(|rest| rest.split([':', ' ']).next())
                .and_then(|n| n.parse::<usize>().ok());
            match line.and_then(|n| lines.get(n - 1)) {
                Some(&line) => at(
                    line,
                    e.split_once(": ")
                        .map_or(e.clone(), |(_, rest)| rest.to_owned()),
                ),
                None => at(self.line, e),
            }
        })
    }
}

/// `(test "name" step …)`'s steps.
fn test(name: &str, line: Pos, steps: &[Expr]) -> Result<Test, String> {
    let mut test = Test {
        name: name.to_owned(),
        file: None,
        line,
        map: None,
        steps: Vec::new(),
    };
    for step in steps {
        let (head, args, at) = form(step)?;
        let place = |args: &[Expr]| match args {
            [name] => Ok(Place::Named(symbol(name)?.to_owned())),
            [x, y] => Ok(Place::Tile(
                int(x, 0..=999)? as i32,
                int(y, 0..=999)? as i32,
            )),
            _ => Err(format!(
                "line {at}: expected ({head} name) or ({head} x y), a tile"
            )),
        };
        let usage = |what: &str| format!("line {at}: expected {what}");
        let does = match (head, args) {
            ("map", [id]) if test.steps.is_empty() && test.map.is_none() => {
                test.map = Some(symbol(id)?.to_owned());
                continue;
            }
            ("map", _) => return Err(usage("(map id), first")),
            ("at", _) => TestDoes::At(place(args)?),
            ("walk-to", _) => TestDoes::WalkTo(place(args)?),
            ("interact", []) => TestDoes::Interact,
            ("answer", [choice]) => TestDoes::Answer(string(choice)?.to_owned()),
            ("press", [button, ticks @ ..]) if ticks.len() <= 1 => {
                let name = symbol(button)?;
                let Some(button) = TEST_BUTTONS.iter().position(|&b| b == name) else {
                    return Err(usage(&format!("a button: {}", TEST_BUTTONS.join(", "))));
                };
                let ticks = ticks.first().map_or(Ok(1), |t| int(t, 1..=9999))?;
                TestDoes::Press(button as u8, ticks as u16)
            }
            ("push", [way]) => TestDoes::Push(dir(way)?),
            ("wait", ticks) if ticks.len() <= 1 => {
                TestDoes::Wait(ticks.first().map_or(Ok(60), |t| int(t, 1..=9999))? as u16)
            }
            ("cast", [skill]) => TestDoes::Cast(symbol(skill)?.to_owned()),
            ("play", [Expr::List(list, at)]) => TestDoes::Tune(notes(list, *at)?),
            ("enter", [Expr::List(list, at)]) => TestDoes::Enter(code(list, *at)?),
            ("shot", [name]) => TestDoes::Shot(symbol(name)?.to_owned()),
            ("play", [song]) => TestDoes::Play(symbol(song)?.to_owned()),
            ("learn" | "master", [skill, who @ ..]) if who.len() <= 1 => TestDoes::Learn {
                skill: symbol(skill)?.to_owned(),
                mastered: head == "master",
                who: who.first().map(symbol).transpose()?.map(str::to_owned),
            },
            ("learn-song", [song]) => TestDoes::LearnSong(symbol(song)?.to_owned()),
            ("no-monsters", []) => TestDoes::NoMonsters,
            ("seed", [n]) => TestDoes::Seed(int(n, 1..=999_999)? as u32),
            ("pick", [item]) => TestDoes::Pick(symbol(item)?.to_owned()),
            ("wear", [item]) => TestDoes::Wear(symbol(item)?.to_owned()),
            ("wound", [hp]) => TestDoes::Wound(int(hp, 1..=999)? as u16),
            ("sleep", []) => TestDoes::Sleep,
            ("fight", [how]) => match symbol(how)? {
                "win" => TestDoes::Fight(true),
                "lose" => TestDoes::Fight(false),
                _ => return Err(usage("(fight win) or (fight lose)")),
            },
            ("cards", [how]) => match symbol(how)? {
                "win" => TestDoes::Cards(Some(true)),
                "lose" => TestDoes::Cards(Some(false)),
                "draw" => TestDoes::Cards(None),
                _ => return Err(usage("(cards win), (cards lose) or (cards draw)")),
            },
            ("expect", [cond]) => {
                expected(cond, true)?.unwrap_or(TestDoes::Expect(cond.to_string()))
            }
            (
                "interact" | "answer" | "press" | "push" | "wait" | "cast" | "play" | "enter"
                | "shot" | "learn" | "master" | "learn-song" | "no-monsters" | "seed" | "pick"
                | "wear" | "wound" | "sleep" | "fight" | "cards" | "expect",
                _,
            ) => return Err(usage("other arguments, see the README's Tests")),
            _ => TestDoes::Script(step.to_string()),
        };
        test.steps.push(TestStep {
            line: at,
            source: step.to_string(),
            does,
        });
    }
    Ok(test)
}

/// `(expect cond)` of what only a test sees: what was said or thought, the
/// map; `want` false under `(not …)`. `None` for script conditions.
fn expected(cond: &Expr, want: bool) -> Result<Option<TestDoes>, String> {
    let Ok((head, args, _)) = form(cond) else {
        return Ok(None);
    };
    Ok(Some(match (head, args) {
        ("not", [cond]) => return expected(cond, !want),
        ("said", [text]) => TestDoes::Said(string(text)?.to_owned(), want),
        ("thought", [text]) => TestDoes::Thought(string(text)?.to_owned(), want),
        ("on-map", [id]) => TestDoes::OnMap(symbol(id)?.to_owned(), want),
        ("sells", [item]) => TestDoes::Sells(symbol(item)?.to_owned(), want),
        ("full-hp", []) => TestDoes::FullHp(want),
        ("foes", [n]) => TestDoes::Foes(int(n, 1..=8)? as u8, want),
        ("offers", [text]) => TestDoes::Offers(string(text)?.to_owned(), want),
        ("errand", [id]) => TestDoes::Errand(symbol(id)?.to_owned(), false, want),
        ("done", [id]) => TestDoes::Errand(symbol(id)?.to_owned(), true, want),
        ("goal", [title]) => TestDoes::Goal(string(title)?.to_owned(), want),
        ("up", [what]) if TEST_UPS.contains(&symbol(what)?) => {
            TestDoes::Up(symbol(what)?.to_owned(), want)
        }
        ("up", _) => return Err(format!("expected (up what), what {}", TEST_UPS.join(", "))),
        _ => return Ok(None),
    }))
}

/// Compiles a script.
pub fn compile(src: &str, flags: &mut Flags, defs: Defs) -> Result<Script, String> {
    compile_with(flags, defs, false, |c, script| {
        c.sections(script, src, defs.dir, 0)
    })
}

/// Compiles a monster's sections, `(on turn …)`, `(on attacked …)` and
/// `(on dead …)`.
fn compile_monster(sections: &[Expr], flags: &mut Flags, defs: Defs) -> Result<Script, String> {
    compile_with(flags, defs, true, |c, script| {
        sections
            .iter()
            .try_for_each(|expr| c.section(script, &c.named(expr)?))
    })
}

fn compile_with(
    flags: &mut Flags,
    defs: Defs,
    monster: bool,
    sections: impl FnOnce(&mut Compiler, &mut Script) -> Result<(), String>,
) -> Result<Script, String> {
    let mut c = Compiler {
        ops: Vec::new(),
        labels: Vec::new(),
        flags,
        items: defs.items,
        cards: defs.cards,
        characters: defs.characters,
        consts: defs.consts,
        names: Vec::new(),
        props: defs.props,
        sounds: defs.sounds,
        songs: defs.songs,
        monsters: defs.monsters,
        monster,
        loops: Vec::new(),
        skills: defs.skills,
        cast: None,
        cast_blocks: Vec::new(),
        self_flags: Vec::new(),
    };
    let mut script = Script::default();
    sections(&mut c, &mut script)?;
    if !c.cast_blocks.is_empty() {
        c.cast_dispatch(&mut script)?;
    }
    if c.cast.is_some_and(|label| c.labels[label] == usize::MAX) {
        return Err("(take-spell) needs an (on cast spell …) section".into());
    }
    // Jump targets are label numbers until here.
    script.ops = c.ops;
    for op in &mut script.ops {
        if let Op::Jump(target)
        | Op::JumpIf { target, .. }
        | Op::JumpIfHas { target, .. }
        | Op::JumpIfCompare { target, .. }
        | Op::JumpIfMember { target, .. }
        | Op::JumpIfWorn { target, .. }
        | Op::JumpIfPicked { target, .. }
        | Op::Use {
            otherwise: Some(target),
            ..
        }
        | Op::JumpIfWon { target, .. }
        | Op::JumpIfCards { target, .. }
        | Op::JumpIfAllCards { target, .. }
        | Op::JumpIfCanCast { target, .. }
        | Op::AskCast {
            otherwise: Some(target),
            ..
        }
        | Op::JumpIfLost { target, .. }
        | Op::JumpIfOn { target, .. }
        | Op::JumpIfFull { target, .. }
        | Op::JumpIfCursed { target, .. }
        | Op::JumpIfSelf { target, .. }
        | Op::JumpIfChance { target, .. }
        | Op::JumpIfAlone { target, .. }
        | Op::JumpIfHpBelow { target, .. }
        | Op::Choice(_, target)
        | Op::Key(_, target) = op
        {
            *target = c.labels[*target];
        }
    }
    Ok(script)
}

struct Compiler<'a> {
    ops: Vec<Op>,
    skills: &'a [Skill],
    /// Op index of each label.
    labels: Vec<usize>,
    flags: &'a mut Flags,
    items: &'a [Item],
    cards: &'a [Card],
    characters: &'a [Character],
    consts: &'a [(String, String)],
    /// The names for `{id}` in the file being compiled, its own
    /// `(const …)` first, see [`names`].
    names: Vec<(String, String)>,
    /// The object's properties, for `prop:name`.
    props: &'a [(String, String)],
    sounds: &'a [String],
    songs: &'a [Song],
    monsters: &'a [Monster],
    /// Compiling a monster's script: battle commands only.
    monster: bool,
    /// The end of each loop the commands are in, innermost last, for
    /// `(break)`.
    loops: Vec<usize>,
    /// The `(on cast …)` sections' asking label, once `(take-spell)` or a
    /// section needs it.
    cast: Option<usize>,
    /// Each `(on cast spell …)` section, `None` for `(on cast else …)`, and
    /// its label.
    cast_blocks: Vec<(Option<u16>, usize)>,
    /// A monster's own flags, `self:name`, by number.
    self_flags: Vec<String>,
}

/// Most flags of its own a monster has.
const MAX_SELF_FLAGS: usize = 8;

/// A flag: global, by number in [`Flags`], or a monster's own.
enum Flag {
    Global(u16),
    Own(u8),
}

/// The longest line a monster says, its battle message: the game's
/// `Message`.
const MAX_BATTLE_SAY: usize = 40;

/// The most lines `(page …)` shows, and the longest: what fits in the
/// game's big window (`PAGE_LINES` in its `dialogue.rs`) on its 120-pixel
/// screen.
pub const PAGE_LINES: usize = 9;
pub const PAGE_COLUMNS: usize = 18;

/// What a monster's script can do.
const MONSTER_COMMANDS: &[&str] = &[
    "say",
    "if",
    "when",
    "unless",
    "do",
    "one-of",
    "attack",
    "drain",
    "steal",
    "sap",
    "fire",
    "ice",
    "thunder",
    "rock",
    "cast",
    "heal",
    "heal-all",
    "revive",
    "drop",
    "flee",
    "retreat",
    "snatch",
    "tech",
    "mirror",
    "end-battle",
    "trigger",
    "set",
    "clear",
    "pass",
    "become",
    "summon",
    "split",
    "use",
    "hurt",
];

impl<'a> Compiler<'a> {
    /// Number of the character named by `expr`.
    fn character(&self, expr: &Expr) -> Result<u16, String> {
        let id = symbol(expr)?;
        match self.characters.iter().position(|c| c.id == id) {
            Some(n) => Ok(n as u16),
            None => {
                let known: Vec<&str> = self.characters.iter().map(|c| c.id.as_str()).collect();
                Err(format!(
                    "line {}: unknown character {id} (characters: {})",
                    expr.pos(),
                    known.join(", ")
                ))
            }
        }
    }

    /// Number of the item named by `expr`.
    /// An item, or with `food` every edible one.
    fn items_of(&self, expr: &Expr) -> Result<Vec<u16>, String> {
        if symbol(expr) != Ok("food") {
            return Ok(vec![self.item(expr)?]);
        }
        let edible = self.items.iter().enumerate();
        Ok(edible
            .filter(|(_, item)| item.effect.edible())
            .map(|(n, _)| n as u16)
            .collect())
    }

    /// Number of the spell named by `expr`, from skills.lisp: one cast on
    /// the map, Scan too.
    fn spell(&self, expr: &Expr) -> Result<u16, String> {
        let id = symbol(expr)?;
        match self.skills.iter().position(|s| s.id == id) {
            Some(n)
                if matches!(
                    self.skills[n].kind,
                    SkillKind::Spell(..)
                        | SkillKind::Heal(_)
                        | SkillKind::Mirror(_)
                        | SkillKind::Sap(_)
                        | SkillKind::Boost(_)
                        | SkillKind::Scan
                ) =>
            {
                Ok(n as u16)
            }
            _ => Err(format!("line {}: no spell {id}", expr.pos())),
        }
    }

    fn item(&self, expr: &Expr) -> Result<u16, String> {
        let id = symbol(expr)?;
        match self.items.iter().position(|item| item.id == id) {
            Some(n) => Ok(n as u16),
            None => {
                let known: Vec<&str> = self.items.iter().map(|item| item.id.as_str()).collect();
                Err(format!(
                    "line {}: unknown item {id} (items: {})",
                    expr.pos(),
                    known.join(", ")
                ))
            }
        }
    }

    /// An item a shop sells: never gear with scrolls burned in, which only
    /// chests and monsters give, one at a time.
    fn ware(&self, expr: &Expr) -> Result<u16, String> {
        let item = self.item(expr)?;
        let def = &self.items[usize::from(item)];
        if !def.burned.is_empty() {
            return Err(format!(
                "line {}: {} has scrolls burned in: no shop sells such gear",
                expr.pos(),
                def.id
            ));
        }
        Ok(item)
    }

    /// Item and count of `(give item)`, `(give item 2)` and the like.
    /// Number of the card named by `expr`, if it names one.
    fn card(&self, expr: &Expr) -> Option<u16> {
        let id = symbol(expr).ok()?;
        self.cards
            .iter()
            .position(|card| card.id == id)
            .map(|n| n as u16)
    }

    fn item_count(&self, args: &[Expr]) -> Result<(u16, u8), String> {
        let count = args.get(1).map_or(Ok(1), |n| int(n, 1..=99))?;
        Ok((self.item(&args[0])?, count as u8))
    }

    /// Compiles the sections in `src` into `script`; `(include "file")`
    /// brings in the sections of a file in `dir`.
    fn sections(
        &mut self,
        script: &mut Script,
        src: &str,
        dir: Option<&std::path::Path>,
        depth: usize,
    ) -> Result<(), String> {
        let forms = each_row(&read(src)?, self.cards)?;
        let defs = Defs {
            consts: self.consts,
            characters: self.characters,
            ..Defs::default()
        };
        // `{id}` as in the whole script: its `(const …)` and those of what
        // it includes, `consts.lisp`'s.
        let outer = match depth {
            0 => Some(core::mem::replace(
                &mut self.names,
                names(script_consts(src, dir, 0)?, defs)?,
            )),
            _ => None,
        };
        for expr in forms.iter().filter(|e| !is_const(e)) {
            // Tests, see [`tests`].
            if form(expr).is_ok_and(|(head, ..)| head == "test") {
                continue;
            }
            let expr = self.named(expr)?;
            let (head, args, line) = form(&expr)?;
            if head == "include" {
                let ([file], Some(dir)) = (args, dir) else {
                    return Err(format!("line {line}: expected (include \"file\")"));
                };
                let file = string(file)?;
                if depth >= 4 {
                    return Err(format!("line {line}: {file} includes too deep"));
                }
                let src = std::fs::read_to_string(dir.join(file))
                    .map_err(|e| format!("line {line}: {file}: {e}"))?;
                self.sections(script, &src, Some(dir), depth + 1)
                    .map_err(|e| format!("{file}: {e}"))?;
                continue;
            }
            self.section(script, &expr)?;
        }
        if let Some(outer) = outer {
            self.names = outer;
        }
        Ok(())
    }

    /// Compiles one `(on name …)` section into `script`.
    fn section(&mut self, script: &mut Script, expr: &Expr) -> Result<(), String> {
        let (head, args, line) = form(expr)?;
        let section = args.first().and_then(|arg| symbol(arg).ok());
        let start = self.ops.len();
        // A named one, (on item honey …) or (on event card-game …).
        let named = |list: &mut Vec<(String, usize)>, kind: &str| {
            let name = args.get(1).map(symbol).transpose()?;
            let Some(name) = name else {
                return Err(format!("line {line}: expected (on {kind} name …)"));
            };
            if list.iter().any(|(n, _)| n == name) {
                return Err(format!("line {line}: (on {kind} {name} …) defined twice"));
            }
            list.push((name.to_owned(), start));
            Ok(2)
        };
        let body = match (head, section, self.monster) {
            ("on", Some("item"), true) => {
                let item = args.get(1).map(symbol).transpose()?.unwrap_or_default();
                if !self.items.iter().any(|i| i.id == item) {
                    let at = args.get(1).map_or(line, Expr::pos);
                    return Err(format!("line {at}: no item {item}"));
                }
                named(&mut script.items, "item")?
            }
            ("on", Some("event"), false) => named(&mut script.events, "event")?,
            // The Pan Flute playing a song nearby; `else`, any song without
            // a section of its own; or a tune of the player's own, by its
            // notes. Heard as soon as the notes end as it goes, so it's in
            // no song, else that would stop there; nor a song in it, else
            // that would play first.
            ("on", Some("song"), false) => {
                let event = match args.get(1) {
                    Some(Expr::List(list, at)) => {
                        let notes = notes(list, *at)?;
                        let within = |long: &[u8], short: &[u8]| {
                            long.windows(short.len()).any(|w| w == short)
                        };
                        let clash = (self.songs.iter())
                            .find(|s| within(&s.notes, &notes) || within(&notes, &s.notes));
                        if let Some(song) = clash {
                            return Err(format!(
                                "line {at}: the tune's notes run as {}'s",
                                song.id
                            ));
                        }
                        tune_event(&notes)
                    }
                    arg => {
                        let song = arg.map(symbol).transpose()?.unwrap_or_default();
                        if song != "else" && !self.songs.iter().any(|s| s.id == song) {
                            let at = arg.map_or(line, Expr::pos);
                            return Err(format!("line {at}: no song {song}"));
                        }
                        format!("{SONG_FLAG}{song}")
                    }
                };
                if script.events.iter().any(|(e, _)| *e == event) {
                    return Err(format!("line {line}: the same (on song …) twice"));
                }
                script.events.push((event, start));
                2
            }
            // A monster's, when the party's spell of an element hits it.
            ("on", Some("cast"), true) => {
                let element = args
                    .get(1)
                    .and_then(|a| symbol(a).ok())
                    .and_then(Spell::named);
                let Some(element) = element else {
                    return Err(format!(
                        "line {line}: expected (on cast element …): fire, ice, thunder or rock"
                    ));
                };
                let entry = &mut script.casts[element as usize];
                if entry.is_some() {
                    return Err(format!("line {line}: the same (on cast …) twice"));
                }
                *entry = Some(start);
                2
            }
            // Y on the field casting a spell at it, one section each, and
            // (on cast else …) for nothing cast.
            ("on", Some("cast"), false) if args.get(1).is_some_and(|a| symbol(a).is_ok()) => {
                let spell = match &args[1] {
                    arg if symbol(arg) == Ok("else") => None,
                    arg => Some(self.spell(arg)?),
                };
                if self.cast_blocks.iter().any(|&(s, _)| s == spell) {
                    return Err(format!("line {line}: the same (on cast …) twice"));
                }
                let label = self.label();
                self.place(label);
                self.cast_blocks.push((spell, label));
                2
            }
            // Or one section asking itself, with (take-spell (spell …) …),
            // maybe only now and then.
            ("on", Some("cast"), false) => {
                if script.events.iter().any(|(e, _)| e == CAST_EVENT) {
                    return Err(format!("line {line}: (on cast …) defined twice"));
                }
                script.events.push((CAST_EVENT.into(), start));
                let section = self.cast_section();
                self.place(section);
                1
            }
            _ => {
                let entry = match (head, section, self.monster) {
                    ("on", Some("start"), false) => &mut script.start,
                    ("on", Some("interact"), false) => &mut script.talk,
                    ("on", Some("touch"), false) => &mut script.touch,
                    ("on", Some("turn"), true) => &mut script.turn,
                    ("on", Some("attacked"), true) => &mut script.attacked,
                    ("on", Some("hit"), true) => &mut script.hit,
                    ("on", Some("hurt"), true) => &mut script.hurt,
                    ("on", Some("dead"), true) => &mut script.dead,
                    (.., true) => {
                        return Err(format!(
                            "line {line}: expected (on turn …), (on attacked …), (on hit …), \
                             (on hurt …), (on cast element …), (on dead …) or (on item id …)"
                        ));
                    }
                    _ => {
                        return Err(format!(
                            "line {line}: expected (on start …), (on interact …), (on touch …), (on cast spell …), (on event name …) or (include \"file\")"
                        ));
                    }
                };
                if entry.is_some() {
                    return Err(format!("line {line}: section defined twice"));
                }
                *entry = Some(start);
                1
            }
        };
        for stmt in &args[body..] {
            self.stmt(stmt)?;
        }
        self.ops.push(Op::End);
        // A monster leaves one thing behind, the first drop that comes up,
        // so they're listed rarest first; a sure one (100) comes on top.
        let chances = self.ops[start..].iter().filter_map(|op| match op {
            Op::Drop { chance, .. } | Op::DropCard { chance, .. } if *chance < 100 => Some(*chance),
            _ => None,
        });
        if !chances.is_sorted() {
            return Err(format!("line {line}: list drops rarest first"));
        }
        Ok(())
    }

    /// `expr` with `{id}` in its text written out: the file's own
    /// `(const …)`, a name from `consts.lisp`, or a character's, `{rin}`
    /// for "Rin"; and each
    /// `prop:name` the object's property `name`, which must be there: one
    /// word, number or "text", not a fragment of script.
    fn named(&self, expr: &Expr) -> Result<Expr, String> {
        Ok(match expr {
            Expr::Symbol(word, line) if let Some(prop) = word.strip_prefix("prop:") => {
                let Some((_, value)) = self.props.iter().find(|(name, _)| name == prop) else {
                    return Err(format!("line {line}: {word}: no property {prop} on it"));
                };
                match read(value)?.as_slice() {
                    [Expr::Symbol(s, _)] => Expr::Symbol(s.clone(), *line),
                    [Expr::Int(n, _)] => Expr::Int(*n, *line),
                    [Expr::Str(s, _)] => self.named(&Expr::Str(s.clone(), *line))?,
                    _ => {
                        return Err(format!(
                            "line {line}: {word} is {value:?}: one word, number or \"text\""
                        ));
                    }
                }
            }
            Expr::Symbol(word, line) if word.contains('{') => {
                return Err(format!("line {line}: {word}: only in (each-row …)"));
            }
            // Outside a file's sections (a monster's), the global names.
            Expr::Str(text, line) if text.contains('{') => {
                let find = |id: &str| {
                    let own = self
                        .names
                        .iter()
                        .find(|(n, _)| n == id)
                        .map(|(_, t)| t.as_str());
                    let global = || {
                        self.consts
                            .iter()
                            .find(|(n, _)| n == id)
                            .map(|(_, t)| t.as_str())
                    };
                    let character = || {
                        (self.characters.iter())
                            .find(|c| c.id == id)
                            .map(|c| c.name.as_str())
                    };
                    own.or_else(global).or_else(character)
                };
                Expr::Str(fill(text, *line, find, false)?, *line)
            }
            Expr::List(list, line) => Expr::List(
                list.iter()
                    .map(|e| self.named(e))
                    .collect::<Result<_, _>>()?,
                *line,
            ),
            other => other.clone(),
        })
    }

    /// After the `(on cast spell …)` sections: asking which spell (or
    /// scroll), then on to its section. Y on the field starts here.
    fn cast_dispatch(&mut self, script: &mut Script) -> Result<(), String> {
        if script.events.iter().any(|(e, _)| e == CAST_EVENT) {
            return Err("(on cast spell …) and a plain (on cast …) both".into());
        }
        script.events.push((CAST_EVENT.into(), self.ops.len()));
        let section = self.cast_section();
        self.place(section);
        let blocks = std::mem::take(&mut self.cast_blocks);
        let spells: Vec<u16> = blocks.iter().filter_map(|&(s, _)| s).collect();
        if spells.is_empty() {
            return Err("(on cast else …) needs an (on cast spell …)".into());
        }
        let otherwise = blocks.iter().find(|(s, _)| s.is_none()).map(|&(_, l)| l);
        self.ops.push(Op::AskCast {
            scrolls: self.scrolls_teaching(&spells),
            spells,
            otherwise,
        });
        for (spell, label) in blocks {
            if let Some(spell) = spell {
                self.ops.push(Op::JumpIfPicked {
                    item: spell,
                    value: true,
                    target: label,
                });
            }
        }
        self.ops.push(Op::End);
        Ok(())
    }

    /// The scrolls that teach any of `spells`.
    fn scrolls_teaching(&self, spells: &[u16]) -> Vec<u16> {
        let teaches = |item: &Item| {
            let skill = self
                .skills
                .iter()
                .position(|s| Some(&s.id) == item.teaches.as_ref());
            skill.is_some_and(|s| spells.contains(&(s as u16)))
        };
        (self.items.iter().enumerate())
            .filter(|(_, item)| teaches(item))
            .map(|(n, _)| n as u16)
            .collect()
    }

    /// `(take-spell …)`'s branches, one for each spell: `(fire commands…)`, and
    /// `(else …)` for nothing picked. Asks for one of them, by spell or
    /// scroll, then runs its branch.
    fn cast_branches(&mut self, args: &[Expr], line: Pos) -> Result<(), String> {
        let (mut branches, mut otherwise) = (Vec::new(), None);
        for arg in args {
            let Expr::List(parts, line) = arg else {
                return Err(format!("line {line}: expected (spell commands…)"));
            };
            match parts.split_first() {
                Some((head, body)) if symbol(head) == Ok("else") => otherwise = Some(body),
                Some((spell, body)) => branches.push((self.spell(spell)?, body)),
                None => return Err(format!("line {line}: expected (spell commands…)")),
            }
        }
        if branches.is_empty() {
            return Err(format!("line {line}: (take-spell …) needs a spell"));
        }
        let spells: Vec<u16> = branches.iter().map(|&(spell, _)| spell).collect();
        // The scrolls that teach them do too.
        let teaches = |item: &Item| {
            let skill = self
                .skills
                .iter()
                .position(|s| Some(&s.id) == item.teaches.as_ref());
            skill.is_some_and(|s| spells.contains(&(s as u16)))
        };
        let scrolls = (self.items.iter().enumerate())
            .filter(|(_, item)| teaches(item))
            .map(|(n, _)| n as u16)
            .collect();
        let none = otherwise.map(|_| self.label());
        self.ops.push(Op::AskCast {
            spells,
            scrolls,
            otherwise: none,
        });
        let end = self.label();
        for (spell, body) in branches {
            let next = self.label();
            self.ops.push(Op::JumpIfPicked {
                item: spell,
                value: false,
                target: next,
            });
            for stmt in body {
                self.stmt(stmt)?;
            }
            self.ops.push(Op::Jump(end));
            self.place(next);
        }
        if let (Some(none), Some(body)) = (none, otherwise) {
            self.place(none);
            for stmt in body {
                self.stmt(stmt)?;
            }
        }
        self.place(end);
        Ok(())
    }

    /// Emits `header` once for each way `guards` can go, under nested ifs:
    /// `offered[n]` says whether guard `n` holds there. A header doesn't
    /// fall through to the next.
    fn guarded(
        &mut self,
        guards: &[(&Expr, bool)],
        header: &mut Header<'a, '_>,
    ) -> Result<(), String> {
        fn go<'c>(
            c: &mut Compiler<'c>,
            guards: &[(&Expr, bool)],
            offered: &mut Vec<bool>,
            header: &mut Header<'c, '_>,
        ) -> Result<(), String> {
            let Some(&(cond, unless)) = guards.get(offered.len()) else {
                return header(c, offered);
            };
            let not = c.label();
            c.cond(cond, unless, not)?;
            offered.push(true);
            go(c, guards, offered, header)?;
            offered.pop();
            c.place(not);
            offered.push(false);
            go(c, guards, offered, header)?;
            offered.pop();
            Ok(())
        }
        if guards.len() > MAX_GUARDS {
            return Err(format!(
                "at most {MAX_GUARDS} (when …) choices in one question"
            ));
        }
        go(self, guards, &mut Vec::new(), header)
    }

    /// The label of the `(on cast …)` sections' asking.
    fn cast_section(&mut self) -> usize {
        if self.cast.is_none() {
            self.cast = Some(self.label());
        }
        self.cast.unwrap_or_default()
    }

    fn label(&mut self) -> usize {
        self.labels.push(usize::MAX);
        self.labels.len() - 1
    }

    fn place(&mut self, label: usize) {
        self.labels[label] = self.ops.len();
    }

    fn stmt(&mut self, expr: &Expr) -> Result<(), String> {
        let (head, args, line) = form(expr)?;
        // A monster's action at someone in particular: its last word.
        let aimed = [
            "attack", "drain", "steal", "sap", "fire", "ice", "thunder", "rock", "cast", "heal",
            "use",
        ];
        let args = match args.split_last() {
            Some((last, rest)) if self.monster && aimed.contains(&head) => {
                match symbol(last).ok().and_then(Aim::named) {
                    Some(aim) => {
                        self.ops.push(Op::Aim(aim));
                        rest
                    }
                    None => args,
                }
            }
            _ => args,
        };
        let arity = |range: std::ops::RangeInclusive<usize>| {
            if range.contains(&args.len()) {
                Ok(())
            } else {
                Err(format!("line {line}: wrong number of arguments for {head}"))
            }
        };
        let for_monsters = MONSTER_COMMANDS.contains(&head);
        if self.monster && !for_monsters {
            return Err(format!("line {line}: monsters can't ({head} …)"));
        }
        let battle = [
            "attack", "drain", "steal", "sap", "fire", "ice", "thunder", "rock", "heal-all",
            "revive", "drop", "flee", "pass", "become", "summon", "split", "use", "snatch",
            "retreat", "tech", "mirror", "hurt",
        ]
        .contains(&head);
        if !self.monster && battle {
            return Err(format!("line {line}: ({head} …) is for monsters"));
        }
        match head {
            "attack" | "drain" | "steal" | "revive" | "flee" | "pass" | "retreat" => {
                arity(0..=0)?;
                self.ops.push(match head {
                    "attack" => Op::Attack,
                    "drain" => Op::Drain,
                    "steal" => Op::Steal,
                    "flee" => Op::Flee,
                    "pass" => Op::Pass,
                    "retreat" => Op::Retreat,
                    _ => Op::Revive,
                });
            }
            "snatch" => {
                arity(1..=1)?;
                self.ops.push(Op::Snatch(self.item(&args[0])?));
            }
            "tech" => {
                arity(1..=1)?;
                let id = symbol(&args[0])?;
                let tech = self.skills.iter().position(|s| s.id == id);
                match tech.filter(|&n| matches!(self.skills[n].kind, SkillKind::Tech(..))) {
                    Some(n) => self.ops.push(Op::Tech(n as u16)),
                    None => return Err(format!("line {}: no technique {id}", args[0].pos())),
                }
            }
            "mirror" => {
                arity(1..=1)?;
                self.ops.push(Op::Mirror(int(&args[0], 1..=9)? as u8));
            }
            "sap" => {
                arity(1..=1)?;
                self.ops.push(Op::Sap(int(&args[0], 1..=999)? as u16));
            }
            _ if let Some(spell) = Spell::named(head) => {
                arity(1..=1)?;
                self.ops
                    .push(Op::Spell(spell, int(&args[0], 1..=9999)? as u16));
            }
            // (hurt id n): HP off another in the battle.
            "hurt" => {
                arity(2..=2)?;
                let id = symbol(&args[0])?;
                let Some(monster) = self.monsters.iter().position(|m| m.id == id) else {
                    return Err(format!("line {}: unknown monster {id}", args[0].pos()));
                };
                let damage = self.num(&args[1])?;
                self.ops.push(Op::Hurt {
                    monster: monster as u16,
                    damage,
                });
            }
            // (become id), (summon id), (split): another kind in its place,
            // or another beside it.
            "become" | "summon" => {
                arity(1..=2)?;
                let id = symbol(&args[0])?;
                let Some(monster) = self.monsters.iter().position(|m| m.id == id) else {
                    return Err(format!("line {}: unknown monster {id}", args[0].pos()));
                };
                let monster = monster as u16;
                self.ops.push(match (head, &args[1..]) {
                    ("become", []) => Op::Become {
                        monster,
                        full: false,
                    },
                    ("become", [full]) if symbol(full) == Ok("full") => Op::Become {
                        monster,
                        full: true,
                    },
                    ("summon", []) => Op::Summon(monster),
                    _ => {
                        return Err(format!(
                            "line {line}: expected (become id), (become id full) or (summon id)"
                        ));
                    }
                });
            }
            "split" => {
                arity(0..=1)?;
                let full = match args {
                    [] => false,
                    [full] if symbol(full) == Ok("full") => true,
                    _ => return Err(format!("line {line}: expected (split) or (split full)")),
                };
                self.ops.push(Op::Split { full });
            }
            // (use apple): an item, as the party would; food heals its side.
            "use" => {
                arity(1..=1)?;
                let item = self.item(&args[0])?;
                if !matches!(
                    self.items[usize::from(item)].effect,
                    Effect::Heal(_)
                        | Effect::HealFull
                        | Effect::HealAll(_)
                        | Effect::Revive(_)
                        | Effect::Spell(..)
                ) {
                    return Err(format!(
                        "line {line}: a monster can (use …) food, a revive or a scroll"
                    ));
                }
                self.ops.push(Op::UseOwn(item));
            }
            // (cast fire-scroll): a scroll's spell, the scroll shown.
            "cast" if self.monster => {
                arity(1..=1)?;
                let item = self.item(&args[0])?;
                if !matches!(self.items[usize::from(item)].effect, Effect::Spell(..)) {
                    return Err(format!(
                        "line {line}: (cast …) needs a scroll, a spell item"
                    ));
                }
                self.ops.push(Op::Cast(item));
            }
            // A monster heals one of its side; an NPC, the party.
            "heal" if self.monster => {
                arity(1..=1)?;
                self.ops.push(Op::HealAlly(int(&args[0], 1..=9999)? as u16));
            }
            "heal-all" => {
                arity(1..=1)?;
                self.ops
                    .push(Op::HealAllies(int(&args[0], 1..=9999)? as u16));
            }
            "drop" => {
                arity(2..=2)?;
                let chance = int(&args[1], 1..=100)? as u8;
                self.ops.push(match self.card(&args[0]) {
                    Some(card) => Op::DropCard { card, chance },
                    None => Op::Drop {
                        item: self.item(&args[0])?,
                        chance,
                    },
                });
            }
            "think" if !self.monster => {
                arity(1..=usize::MAX)?;
                for arg in args {
                    let text = ascii(string(arg)?, arg.pos())?;
                    self.ops.push(Op::Think(text.to_owned()));
                }
            }
            "page" if !self.monster => {
                arity(1..=PAGE_LINES)?;
                let mut lines = Vec::new();
                for arg in args {
                    let line = ascii(string(arg)?, arg.pos())?;
                    if line.len() > PAGE_COLUMNS {
                        return Err(format!(
                            "line {}: a page's line is {PAGE_COLUMNS} letters at most, this is {}",
                            arg.pos(),
                            line.len()
                        ));
                    }
                    lines.push(line);
                }
                self.ops.push(Op::Page(lines.join("\n")));
            }
            "say" => {
                arity(1..=usize::MAX)?;
                for arg in args {
                    let text = ascii(string(arg)?, arg.pos())?;
                    // A battle's message is short.
                    if self.monster && text.len() > MAX_BATTLE_SAY {
                        return Err(format!(
                            "line {}: a monster says {MAX_BATTLE_SAY} letters at most",
                            arg.pos()
                        ));
                    }
                    self.ops.push(Op::Say(text.to_owned()));
                }
            }
            "walk" | "run" => {
                arity(1..=2)?;
                let tiles = args.get(1).map_or(Ok(1), |n| int(n, 1..=255))? as u8;
                let dir = dir(&args[0])?;
                self.ops.push(match head {
                    "walk" => Op::Walk(dir, tiles),
                    _ => Op::Run(dir, tiles),
                });
            }
            "stance" => {
                arity(1..=1)?;
                let pose = match symbol(&args[0])? {
                    "stand" => None,
                    "attack" => Some(Pose::Attack),
                    "down" => Some(Pose::Down),
                    "cheer" => Some(Pose::Cheer),
                    _ => {
                        return Err(format!(
                            "line {line}: expected stand, attack, down or cheer"
                        ));
                    }
                };
                self.ops.push(Op::Stance(pose));
            }
            "music" => {
                arity(0..=1)?;
                let track = args.first().map(string).transpose()?;
                self.ops.push(Op::Music(track.map(str::to_owned)));
            }
            "camera" => {
                arity(1..=1)?;
                self.ops.push(Op::Camera(match symbol(&args[0])? {
                    "party" => None,
                    npc => Some(npc.to_owned()),
                }));
            }
            "face" => {
                arity(1..=1)?;
                self.ops.push(match symbol(&args[0])? {
                    "player" => Op::FacePlayer,
                    _ => Op::Face(dir(&args[0])?),
                });
            }
            "wait" => {
                arity(1..=1)?;
                self.ops
                    .push(Op::Wait(int(&args[0], 0..=u16::MAX.into())? as u16));
            }
            "tomorrow" => {
                arity(1..=1)?;
                let flag = self.flags.id(&format!("{TOMORROW}{}", symbol(&args[0])?));
                self.ops.push(Op::Set(flag));
            }
            "set" | "clear" => {
                arity(1..=1)?;
                let set = head == "set";
                let flag = self.flag(&args[0])?;
                self.ops.push(match flag {
                    Flag::Global(flag) if set => Op::Set(flag),
                    Flag::Global(flag) => Op::Clear(flag),
                    Flag::Own(flag) if set => Op::SetSelf(flag),
                    Flag::Own(flag) => Op::ClearSelf(flag),
                });
            }
            "take" if args.len() == 1 && symbol(&args[0]) == Ok("picked") => {
                self.ops.push(Op::TakePicked);
            }
            "give-money" | "take-money" => {
                arity(1..=1)?;
                let gold = self.num(&args[0])?;
                self.ops.push(if head == "give-money" {
                    Op::GiveGold(gold)
                } else {
                    Op::TakeGold(gold)
                });
            }
            "give" => {
                if let [_, Expr::Int(n, _)] = args {
                    return Err(format!(
                        "line {line}: (give item {n}) is now (give (item {n}))"
                    ));
                }
                arity(1..=MAX_GIVEN)?;
                // Items first, then cards: the Cards given with them hold
                // them.
                let (mut items, mut cards) = (Vec::new(), Vec::new());
                for arg in args {
                    let (id, count) = match arg {
                        Expr::List(pair, _) if let [id, n] = pair.as_slice() => {
                            (id, int(n, 1..=99)? as u8)
                        }
                        _ => (arg, 1),
                    };
                    match self.card(id) {
                        Some(card) => cards.push(Op::GiveCard(card, count)),
                        None => items.push(Op::Give(self.item(id)?, count)),
                    }
                }
                self.ops.extend(items.into_iter().chain(cards));
            }
            "take" => {
                arity(1..=2)?;
                let (item, count) = self.item_count(args)?;
                self.ops.push(Op::Take(item, count));
            }
            "end" => {
                arity(0..=0)?;
                self.ops.push(Op::End);
            }
            "join" | "leave" | "turn-to" => {
                arity(1..=1)?;
                let member = self.character(&args[0])?;
                self.ops.push(match head {
                    "join" => Op::Join(member),
                    "turn-to" => Op::TurnTo(member),
                    _ => Op::Leave(member),
                });
            }
            "spread" => {
                arity(0..=0)?;
                self.ops.push(Op::Spread);
            }
            // The flute's notes come after the other sounds, see `SFX_ALL`.
            "hum" if !self.monster => {
                arity(1..=1)?;
                let Expr::List(list, at) = &args[0] else {
                    return Err(format!("line {line}: expected (hum (left up …))"));
                };
                for note in notes(list, *at)? {
                    let sound = self.sounds.len() + usize::from(note);
                    self.ops.push(Op::Sound(sound as u16));
                    self.ops.push(Op::Wait(HUM_TICKS));
                }
            }
            "notes" if !self.monster => {
                arity(0..=0)?;
                self.ops.push(Op::Notes);
            }
            "emote" => {
                arity(1..=2)?;
                let name = symbol(&args[0])?;
                let Some(n) = EMOTES.iter().position(|&e| e == name) else {
                    return Err(format!(
                        "line {}: unknown emote {name} (emotes: {})",
                        args[0].pos(),
                        EMOTES.join(", ")
                    ));
                };
                let who = args.get(1).map(|c| self.character(c)).transpose()?;
                self.ops.push(Op::Emote(n as u8, who));
            }
            "vanish" => {
                arity(0..=0)?;
                self.ops.push(Op::Vanish);
            }
            "trap" | "log" => {
                arity(1..=1)?;
                let text = ascii(string(&args[0])?, line)?.to_owned();
                self.ops.push(match head {
                    "trap" => Op::Trap(text),
                    _ => Op::Log(text),
                });
            }
            // A trap naming the condition, unless it holds.
            "expect" => {
                arity(1..=1)?;
                let end = self.label();
                self.cond(&args[0], true, end)?;
                self.ops
                    .push(Op::Trap(format!("line {line}: expected {}", args[0])));
                self.place(end);
            }
            "hide" | "show" => {
                arity(0..=0)?;
                self.ops
                    .push(if head == "hide" { Op::Hide } else { Op::Show });
            }
            "heal" => {
                arity(0..=0)?;
                self.ops.push(Op::Heal);
            }
            "lift-curse" => {
                arity(0..=0)?;
                self.ops.push(Op::LiftCurse);
            }
            "fade" => {
                arity(1..=1)?;
                self.ops.push(Op::Fade(match symbol(&args[0])? {
                    "out" => 0,
                    "in" => 8,
                    other => {
                        return Err(format!(
                            "line {}: (fade out) or (fade in), not {other}",
                            args[0].pos()
                        ));
                    }
                }));
            }
            "darken" => {
                arity(1..=1)?;
                self.ops.push(Op::Fade(int(&args[0], 0..=8)? as u8));
            }
            "flash" => {
                arity(0..=0)?;
                self.ops.push(Op::Flash);
            }
            "save" => {
                arity(0..=0)?;
                self.ops.push(Op::Save);
            }
            "give-cards" => {
                arity(0..=0)?;
                self.ops.push(Op::GiveCards);
            }
            "clouds" => {
                arity(1..=1)?;
                self.ops.push(Op::Clouds(int(&args[0], 0..=4)? as u8));
            }
            "leaves" => {
                arity(1..=1)?;
                self.ops.push(Op::Leaves(int(&args[0], 0..=8)? as u8));
            }
            "rain" => {
                arity(0..=1)?;
                let on = match args.first().map(symbol).transpose()? {
                    None | Some("on") => true,
                    Some("off") => false,
                    _ => return Err(format!("line {line}: expected (rain) or (rain off)")),
                };
                self.ops.push(Op::Rain(on));
            }
            "pose" => {
                arity(1..=1)?;
                let pose = match symbol(&args[0])? {
                    "stand" => None,
                    "attack" => Some(Pose::Attack),
                    "cheer" => Some(Pose::Cheer),
                    _ => return Err(format!("line {line}: expected stand, attack or cheer")),
                };
                self.ops.push(Op::Pose(pose));
            }
            "sleep" => {
                arity(0..=0)?;
                self.ops.push(Op::Sleep);
            }
            // In this bed, or taken to one in another map.
            "wake" => {
                arity(0..=2)?;
                self.ops.push(match args {
                    [] => Op::Wake,
                    [map, point] => Op::WakeAt {
                        map: symbol(map)?.to_owned(),
                        point: symbol(point)?.to_owned(),
                    },
                    _ => return Err(format!("line {line}: (wake) or (wake map point)")),
                });
            }
            // Asks which spell, as Y does, and goes on to its (on cast …)
            // section; the script ends there. With branches, asks for one of
            // them: (take-spell (fire commands…) (else …)).
            "take-spell" if args.is_empty() => {
                let section = self.cast_section();
                self.ops.push(Op::Jump(section));
            }
            "take-spell" => self.cast_branches(args, line)?,
            // The Refiner: a piece of bad gear picked from the bag splits
            // into its scrolls, the piece gone; (else commands…) if none
            // is. As (pick-item "Refine what?" (brawl-band (take
            // brawl-band) (give fury-scroll) (give leak-scroll)) …).
            "refine" => {
                let sym = |s: &str| Expr::Symbol(s.to_owned(), line);
                let list = |v| Expr::List(v, line);
                let bad = |id: &String| self.items.iter().any(|i| i.id == *id && i.bad.is_some());
                let mut pick = vec![sym("pick-item"), Expr::Str("Refine what?".into(), line)];
                for gear in self.items.iter().filter(|i| i.burned.iter().any(bad)) {
                    let mut arm = vec![sym(&gear.id), list(vec![sym("take"), sym(&gear.id)])];
                    let scrolls = gear.burned.iter();
                    arm.extend(scrolls.map(|s| list(vec![sym("give"), sym(s)])));
                    pick.push(list(arm));
                }
                if pick.len() == 2 {
                    return Err(format!(
                        "line {line}: (refine) needs bad gear in items.lisp"
                    ));
                }
                pick.extend(args.iter().cloned());
                self.stmt(&list(pick))?;
            }
            "pick-item" | "take-items" => {
                let take = head == "take-items";
                // A title first, like "Give what?", instead of "Use what?".
                let (title, args) = match args.split_first() {
                    Some((Expr::Str(title, _), rest)) => (Some(title.clone()), rest),
                    _ => (None, args),
                };
                if args.is_empty() || args.len() > MAX_PICKS {
                    return Err(format!(
                        "line {line}: ({head} …) takes 1 to {MAX_PICKS} items"
                    ));
                }
                // The items, for (picked …) to check after, or a branch for
                // each: (pick-item (apple commands…) (cookie commands…)).
                // `food` is anything edible. take-items takes what's picked
                // from the bag first.
                if !args.iter().all(|arg| matches!(arg, Expr::List(..))) {
                    let mut items = Vec::new();
                    for arg in args {
                        items.extend(self.items_of(arg)?);
                    }
                    self.ops.push(Op::Use {
                        items,
                        title,
                        otherwise: None,
                        pairs: Vec::new(),
                    });
                    if take {
                        self.ops.push(Op::TakePicked);
                    }
                    return Ok(());
                }
                // (else commands…) runs if nothing is picked. A branch is
                // for one item, or a pair, picked one after the other in
                // either order: ((onigiri fish) commands…).
                // A branch may be offered only (when …) or (unless …).
                let (arms, guards) = guarded_arms(args)?;
                let (mut branches, mut pairs, mut otherwise) = (Vec::new(), Vec::new(), None);
                let mut guard_of = Vec::new();
                for (arg, guard) in arms {
                    let Expr::List(parts, line) = arg else {
                        return Err(format!("line {}: expected (item commands…)", arg.pos()));
                    };
                    match parts.split_first() {
                        Some((head, _)) if guard.is_some() && symbol(head) == Ok("else") => {
                            return Err(format!("line {line}: (else …) can't be guarded"));
                        }
                        Some((Expr::List(..), _)) if guard.is_some() => {
                            return Err(format!("line {line}: a pair can't be guarded"));
                        }
                        Some((head, body)) if symbol(head) == Ok("else") => otherwise = Some(body),
                        Some((Expr::List(pair, _), body)) => {
                            let [a, b] = pair.as_slice() else {
                                return Err(format!("line {line}: a pair is two items"));
                            };
                            let (a, b) = (self.item(a)?, self.item(b)?);
                            if a == b {
                                return Err(format!("line {line}: a pair is two different items"));
                            }
                            pairs.push(((a, b), body));
                        }
                        Some((items, body)) => {
                            branches.push((self.items_of(items)?, body));
                            guard_of.push(guard);
                        }
                        None => return Err(format!("line {line}: expected (item commands…)")),
                    }
                }
                if branches.is_empty() && pairs.is_empty() {
                    return Err(format!("line {line}: (pick-item …) needs an item"));
                }
                // Each item means one thing when picked first.
                let items: Vec<u16> = branches
                    .iter()
                    .flat_map(|(items, _)| items.clone())
                    .collect();
                let mut paired: Vec<u16> = Vec::new();
                for (n, &((a, b), _)) in pairs.iter().enumerate() {
                    if pairs[..n]
                        .iter()
                        .any(|&((c, d), _)| (c, d) == (a, b) || (c, d) == (b, a))
                    {
                        return Err(format!("line {line}: a pair twice"));
                    }
                    for item in [a, b] {
                        if items.contains(&item) {
                            let id = &self.items[usize::from(item)].id;
                            return Err(format!("line {line}: {id} is both alone and in a pair"));
                        }
                        if !paired.contains(&item) {
                            paired.push(item);
                        }
                    }
                }
                let none = otherwise.map(|_| self.label());
                // The items offered, one copy for each way the guards can
                // go, then on to what was picked.
                let picked = self.label();
                let both: Vec<(u16, u16)> = pairs.iter().map(|&(pair, _)| pair).collect();
                self.guarded(&guards, &mut |c, offered| {
                    let alone = (branches.iter().zip(&guard_of))
                        .filter(|(_, guard)| guard.is_none_or(|g| offered[g]))
                        .flat_map(|((items, _), _)| items.clone());
                    c.ops.push(Op::Use {
                        items: alone.chain(paired.iter().copied()).collect(),
                        title: title.clone(),
                        otherwise: none,
                        pairs: both.clone(),
                    });
                    c.ops.push(Op::Jump(picked));
                    Ok(())
                })?;
                self.place(picked);
                let end = self.label();
                for (items, body) in branches {
                    let (next, run) = (self.label(), self.label());
                    let (last, others) = items.split_last().expect("at least one item");
                    for &item in others {
                        self.ops.push(Op::JumpIfPicked {
                            item,
                            value: true,
                            target: run,
                        });
                    }
                    self.ops.push(Op::JumpIfPicked {
                        item: *last,
                        value: false,
                        target: next,
                    });
                    self.place(run);
                    if take {
                        self.ops.push(Op::TakePicked);
                    }
                    for stmt in body {
                        self.stmt(stmt)?;
                    }
                    self.ops.push(Op::Jump(end));
                    self.place(next);
                }
                // The first of a pair asks for the second, among those that
                // go with it.
                let runs: Vec<usize> = pairs.iter().map(|_| self.label()).collect();
                for &first in &paired {
                    let next = self.label();
                    self.ops.push(Op::JumpIfPicked {
                        item: first,
                        value: false,
                        target: next,
                    });
                    let with: Vec<(u16, usize)> = pairs
                        .iter()
                        .zip(&runs)
                        .filter_map(|(&((a, b), _), &run)| match first {
                            _ if a == first => Some((b, run)),
                            _ if b == first => Some((a, run)),
                            _ => None,
                        })
                        .collect();
                    self.ops.push(Op::Use {
                        items: with.iter().map(|&(item, _)| item).collect(),
                        title: Some(SECOND_TITLE.into()),
                        otherwise: none,
                        pairs: Vec::new(),
                    });
                    for (item, run) in with {
                        self.ops.push(Op::JumpIfPicked {
                            item,
                            value: true,
                            target: run,
                        });
                    }
                    self.ops.push(Op::Jump(end));
                    self.place(next);
                }
                if !pairs.is_empty() {
                    self.ops.push(Op::Jump(end));
                }
                for (((a, b), body), run) in pairs.into_iter().zip(runs) {
                    self.place(run);
                    if take {
                        self.ops.push(Op::Take(a, 1));
                        self.ops.push(Op::Take(b, 1));
                    }
                    for stmt in body {
                        self.stmt(stmt)?;
                    }
                    self.ops.push(Op::Jump(end));
                }
                if let (Some(none), Some(body)) = (none, otherwise) {
                    self.place(none);
                    for stmt in body {
                        self.stmt(stmt)?;
                    }
                }
                self.place(end);
            }
            "fight" => {
                arity(2..=3)?;
                let id = symbol(&args[1])?;
                let Some(monster) = self.monsters.iter().position(|m| m.id == id) else {
                    return Err(format!("line {}: unknown monster {id}", args[1].pos()));
                };
                let deadly = match args.get(2).map(symbol).transpose()? {
                    None => false,
                    Some("deadly") => true,
                    Some(_) => {
                        return Err(format!("line {line}: expected (fight npc monster deadly)"));
                    }
                };
                self.ops.push(Op::Fight {
                    npc: symbol(&args[0])?.to_owned(),
                    monster: monster as u16,
                    deadly,
                });
            }
            // (cards who (deck card…) (skill n) friendly)
            "cards" => {
                arity(2..=6)?;
                let who = symbol(&args[0])?.to_owned();
                let (mut deck, mut skill) = (Vec::new(), (0, 0));
                let mut rules = Rules::default();
                for arg in &args[1..] {
                    match arg {
                        Expr::Symbol(s, _) if s == "friendly" => rules.friendly = true,
                        Expr::Symbol(s, _) if s == "open" => rules.open = true,
                        Expr::Symbol(s, _) if s == "sudden-death" => rules.sudden_death = true,
                        Expr::List(parts, line) => match parts.split_first() {
                            Some((head, cards)) if symbol(head) == Ok("deck") => {
                                for card in cards {
                                    let Some(n) = self.card(card) else {
                                        let name = symbol(card).unwrap_or_default();
                                        return Err(format!(
                                            "line {}: unknown card {name}",
                                            card.pos()
                                        ));
                                    };
                                    let card = n;
                                    deck.push(card);
                                }
                            }
                            Some((head, [n])) if symbol(head) == Ok("skill") => {
                                let n = int(n, 0..=3)? as u8;
                                skill = (n, n);
                            }
                            // Growing with wins, up to the most.
                            Some((head, [n, most])) if symbol(head) == Ok("skill") => {
                                let n = int(n, 0..=3)? as u8;
                                skill = (n, int(most, i64::from(n)..=3)? as u8);
                            }
                            _ => {
                                return Err(format!(
                                    "line {line}: expected (deck …) or (skill n [most])"
                                ));
                            }
                        },
                        other => {
                            return Err(format!(
                                "line {}: expected (deck …), (skill n), friendly, open or \
                                 sudden-death",
                                other.pos()
                            ));
                        }
                    }
                }
                if deck.is_empty() {
                    return Err(format!("line {line}: (cards …) needs a (deck …)"));
                }
                self.ops.push(Op::Cards {
                    who,
                    deck,
                    skill,
                    rules,
                });
            }
            "open" | "lock" => {
                arity(0..=0)?;
                self.ops
                    .push(if head == "open" { Op::Open } else { Op::Lock });
            }
            "wander" => {
                arity(1..=1)?;
                self.ops.push(Op::Wander(int(&args[0], 1..=16)? as u8));
            }
            "doze" | "eat" | "dance" | "chat" => {
                arity(1..=1)?;
                let idle = match head {
                    "doze" => Idle::Doze,
                    "eat" => Idle::Eat,
                    "dance" => Idle::Dance,
                    _ => Idle::Chat,
                };
                let ticks = int(&args[0], 1..=u16::MAX.into())? as u16;
                self.ops.push(Op::Idle(idle, ticks));
            }
            "one-of" => {
                arity(1..=255)?;
                let end = self.label();
                self.ops.push(Op::OneOf(args.len() as u16));
                let labels: Vec<usize> = args.iter().map(|_| self.label()).collect();
                for &label in &labels {
                    self.ops.push(Op::Jump(label));
                }
                for (label, stmt) in labels.into_iter().zip(args) {
                    self.place(label);
                    self.stmt(stmt)?;
                    self.ops.push(Op::Jump(end));
                }
                self.place(end);
            }
            "lead" => {
                arity(1..=1)?;
                self.ops.push(Op::Lead(symbol(&args[0])?.to_owned()));
            }
            "spark" if !self.monster => {
                arity(1..=1)?;
                self.ops.push(Op::Spark(symbol(&args[0])?.to_owned()));
            }
            "warp" => {
                arity(2..=2)?;
                self.ops.push(Op::Warp {
                    map: symbol(&args[0])?.to_owned(),
                    point: symbol(&args[1])?.to_owned(),
                });
            }
            "shop" => {
                arity(1..=MAX_WARES)?;
                // An item at its own price, or (item price) at this one,
                // even one with none.
                let mut wares = Vec::new();
                for ware in args {
                    if let Expr::List(parts, line) = ware {
                        let [item, price] = parts.as_slice() else {
                            return Err(format!("line {line}: expected item or (item price)"));
                        };
                        wares.push((self.ware(item)?, int(price, 1..=9999)? as u16));
                        continue;
                    }
                    let item = self.ware(ware)?;
                    let def = &self.items[usize::from(item)];
                    let Some(price) = def.price else {
                        return Err(format!(
                            "line {}: {} has no (price n) in items.lisp: give it one, \
                             ({} price)",
                            ware.pos(),
                            def.id,
                            def.id
                        ));
                    };
                    wares.push((item, price));
                }
                self.ops.push(Op::Shop(wares));
            }
            "shop-scales" => {
                arity(1..=MAX_WARES)?;
                let mut wares = Vec::new();
                for ware in args {
                    let Expr::List(parts, line) = ware else {
                        return Err(format!("line {}: expected (item price)", ware.pos()));
                    };
                    let [item, price] = parts.as_slice() else {
                        return Err(format!("line {line}: expected (item price)"));
                    };
                    wares.push((self.ware(item)?, int(price, 1..=999)? as u16));
                }
                self.ops.push(Op::ScaleShop(wares));
            }
            // Its notes shown, played after them: learnt if right.
            "teach-song" if !self.monster => {
                arity(1..=1)?;
                let (song, flag) = self.song(&args[0])?;
                self.ops.push(Op::Teach { song, flag });
            }
            "sound" => {
                arity(1..=1)?;
                let name = symbol(&args[0])?;
                let Some(n) = self.sounds.iter().position(|s| s == name) else {
                    return Err(format!(
                        "line {}: unknown sound {name} (sounds: {})",
                        args[0].pos(),
                        self.sounds.join(", ")
                    ));
                };
                self.ops.push(Op::Sound(n as u16));
            }
            "ask" => {
                arity(3..=usize::MAX)?;
                let question = ascii(string(&args[0])?, args[0].pos())?.to_owned();
                // Each choice, maybe offered only (when …) or (unless …).
                let (arms, guards) = guarded_arms(&args[1..])?;
                let end = self.label();
                let mut branches = Vec::new();
                for &(option, _) in &arms {
                    let Expr::List(parts, line) = option else {
                        return Err(format!(
                            "line {}: expected (\"Option\" commands…)",
                            option.pos()
                        ));
                    };
                    let Some((text, body)) = parts.split_first() else {
                        return Err(format!("line {line}: expected (\"Option\" commands…)"));
                    };
                    let text = ascii(string(text)?, *line)?.to_owned();
                    branches.push((text, self.label(), body));
                }
                // The question and the choices offered right after it, one
                // copy for each way the guards can go, then the branches.
                self.guarded(&guards, &mut |c, offered| {
                    let choices = (arms.iter().zip(&branches))
                        .filter(|((_, guard), _)| guard.is_none_or(|g| offered[g]));
                    let choices: Vec<_> = choices
                        .map(|(_, (text, label, _))| (text, *label))
                        .collect();
                    if choices.is_empty() || choices.len() > MAX_CHOICES {
                        return Err(format!("line {line}: asks with 1 to {MAX_CHOICES} choices"));
                    }
                    c.ops.push(Op::Ask(question.clone()));
                    for (text, label) in choices {
                        c.ops.push(Op::Choice(text.clone(), label));
                    }
                    Ok(())
                })?;
                for (_, label, body) in branches {
                    self.place(label);
                    for stmt in body {
                        self.stmt(stmt)?;
                    }
                    self.ops.push(Op::Jump(end));
                }
                self.place(end);
            }
            "errand" | "goal" if !self.monster => {
                let favour = head == "errand";
                let (id, title, item, text) = match args {
                    [id, title, item, text] if favour => {
                        let name = symbol(item)?;
                        self.item(item)?;
                        (symbol(id)?, title, Some(name.to_owned()), text)
                    }
                    [title, text] if !favour => (string(title)?, title, None, text),
                    _ => {
                        return Err(format!(
                            "line {line}: expected (errand id \"Title\" item \"Text.\") or \
                             (goal \"Title\" \"Text.\")"
                        ));
                    }
                };
                let (at, text) = (text.pos(), ascii(string(text)?, text.pos())?);
                let name = ascii(string(title)?, title.pos())?;
                if name.len() > ERRAND_TITLE {
                    return Err(format!(
                        "line {}: a title is {ERRAND_TITLE} letters at most, this is {}",
                        title.pos(),
                        name.len()
                    ));
                }
                if wrapped(text, PAGE_COLUMNS) > 2 {
                    return Err(format!(
                        "line {at}: more than two lines of {PAGE_COLUMNS} letters"
                    ));
                }
                self.ops.push(Op::Errand(Errand {
                    id: id.to_owned(),
                    title: name.to_owned(),
                    item,
                    text: text.to_owned(),
                }));
            }
            "done" if !self.monster => {
                arity(1..=1)?;
                self.ops.push(Op::Done(symbol(&args[0])?.to_owned()));
            }
            "code" => {
                arity(2..=usize::MAX)?;
                let prompt = ascii(string(&args[0])?, args[0].pos())?.to_owned();
                let usage = |at| format!("line {at}: expected ((up down …) commands…)");
                let mut branches: Vec<(Vec<u8>, usize, &[Expr])> = Vec::new();
                let mut otherwise: &[Expr] = &[];
                for (i, arm) in args[1..].iter().enumerate() {
                    let Expr::List(parts, at) = arm else {
                        return Err(usage(arm.pos()));
                    };
                    match parts.split_first() {
                        Some((Expr::List(list, at), body)) => {
                            let code = code(list, *at)?;
                            if let Some((other, ..)) = branches.first()
                                && other.len() != code.len()
                            {
                                return Err(format!("line {at}: codes here must be as long"));
                            }
                            if branches.iter().any(|(other, ..)| *other == code) {
                                return Err(format!("line {at}: the same code twice"));
                            }
                            branches.push((code, self.label(), body));
                        }
                        Some((head, body)) if symbol(head) == Ok("else") && i + 2 == args.len() => {
                            otherwise = body;
                        }
                        _ => return Err(usage(*at)),
                    }
                }
                let Some((first, ..)) = branches.first() else {
                    return Err(format!("line {line}: a code to enter"));
                };
                let end = self.label();
                self.ops.push(Op::Code(prompt, first.len() as u8));
                for (code, label, _) in &branches {
                    self.ops.push(Op::Key(code.clone(), *label));
                }
                for stmt in otherwise {
                    self.stmt(stmt)?;
                }
                self.ops.push(Op::Jump(end));
                for (_, label, body) in branches {
                    self.place(label);
                    for stmt in body {
                        self.stmt(stmt)?;
                    }
                    self.ops.push(Op::Jump(end));
                }
                self.place(end);
            }
            "do" => {
                for stmt in args {
                    self.stmt(stmt)?;
                }
            }
            "loop" => {
                let (top, end) = (self.label(), self.label());
                self.place(top);
                self.loops.push(end);
                for stmt in args {
                    self.stmt(stmt)?;
                }
                self.loops.pop();
                self.ops.push(Op::Jump(top));
                self.place(end);
            }
            "end-battle" if !self.monster => {
                return Err(format!("line {line}: {head} is for monsters' scripts"));
            }
            "end-battle" => {
                arity(0..=0)?;
                self.ops.push(Op::EndBattle);
            }
            "trigger" => {
                arity(1..=1)?;
                self.ops.push(Op::Trigger(symbol(&args[0])?.to_owned()));
            }
            "break" => {
                arity(0..=0)?;
                let Some(&end) = self.loops.last() else {
                    return Err(format!("line {line}: break outside a loop"));
                };
                self.ops.push(Op::Jump(end));
            }
            "if" => {
                arity(2..=3)?;
                let otherwise = self.label();
                self.cond(&args[0], false, otherwise)?;
                self.stmt(&args[1])?;
                if let Some(else_branch) = args.get(2) {
                    let end = self.label();
                    self.ops.push(Op::Jump(end));
                    self.place(otherwise);
                    self.stmt(else_branch)?;
                    self.place(end);
                } else {
                    self.place(otherwise);
                }
            }
            "when" | "unless" => {
                arity(1..=usize::MAX)?;
                let end = self.label();
                self.cond(&args[0], head == "unless", end)?;
                for stmt in &args[1..] {
                    self.stmt(stmt)?;
                }
                self.place(end);
            }
            _ => return Err(format!("line {line}: unknown command {head}")),
        }
        Ok(())
    }

    /// The flag `expr` names: a global one, or in a monster's script, one
    /// of its own, `self:name`, and only that, as battles don't see the
    /// others.
    fn flag(&mut self, expr: &Expr) -> Result<Flag, String> {
        let name = symbol(expr)?;
        let line = expr.pos();
        match (name.strip_prefix("self:"), self.monster) {
            (None, false) => Ok(Flag::Global(self.flags.id(name))),
            (Some(_), false) => Err(format!(
                "line {line}: {name}: self: flags are a monster's own"
            )),
            (None, true) => Err(format!(
                "line {line}: {name}: a monster's flags are its own, self:{name}"
            )),
            (Some(_), true) => {
                let n = match self.self_flags.iter().position(|f| f == name) {
                    Some(n) => n,
                    None => {
                        self.self_flags.push(name.to_owned());
                        self.self_flags.len() - 1
                    }
                };
                if n >= MAX_SELF_FLAGS {
                    return Err(format!(
                        "line {line}: more than {MAX_SELF_FLAGS} self: flags"
                    ));
                }
                Ok(Flag::Own(n as u8))
            }
        }
    }

    /// A number: `5`, `(money)`, `(count item)`, or `+`, `-`, `*` or `/`
    /// of two or more of them, from the left: `(- (money) 5)`. In a
    /// monster's script, `(turn)` and no money or items.
    fn num(&self, expr: &Expr) -> Result<Num, String> {
        if let Expr::Int(..) = expr {
            return Ok(Num::Int(int(expr, 0..=i64::from(u32::MAX))? as u32));
        }
        let calc = |op: &str| match op {
            "+" => Some(Calc::Add),
            "-" => Some(Calc::Sub),
            "*" => Some(Calc::Mul),
            "/" => Some(Calc::Div),
            "%" => Some(Calc::Rem),
            _ => None,
        };
        match form(expr)? {
            ("turn", [], _) if self.monster => Ok(Num::Turn),
            ("damage", [], _) if self.monster => Ok(Num::Damage),
            ("damage", [], line) => Err(format!("line {line}: (damage) is a monster's")),
            (head @ ("money" | "count" | "grade"), _, line) if self.monster => {
                Err(format!("line {line}: battles don't see ({head} …)"))
            }
            ("turn", [], line) => Err(format!("line {line}: (turn) is a monster's")),
            ("money", [], _) => Ok(Num::Money),
            ("grade", [], _) => Ok(Num::Grade),
            ("count", [item], _) => Ok(Num::Count(self.item(item)?)),
            (op, [first, rest @ ..], _)
                if !rest.is_empty()
                    && let Some(calc) = calc(op) =>
            {
                rest.iter().try_fold(self.num(first)?, |a, b| {
                    Ok(Num::Calc(calc, Box::new(a), Box::new(self.num(b)?)))
                })
            }
            (_, _, line) => Err(format!(
                "line {line}: expected a number, (money), (count item), (grade), or \
                 (+ a b), (- a b), (* a b), (/ a b) or (% a b)"
            )),
        }
    }

    /// Emits jumps to `target`, taken when `cond` evaluates to `when`.
    /// Song `id`, by its place in `songs.lisp`, and its flag.
    fn song(&mut self, id: &Expr) -> Result<(u16, u16), String> {
        let name = symbol(id)?;
        let Some(song) = self.songs.iter().position(|s| s.id == name) else {
            return Err(format!("line {}: no song {name}", id.pos()));
        };
        Ok((song as u16, self.flags.id(&format!("{SONG_FLAG}{name}"))))
    }

    fn cond(&mut self, cond: &Expr, when: bool, target: usize) -> Result<(), String> {
        if let Expr::Symbol(..) = cond {
            let flag = self.flag(cond)?;
            self.ops.push(match flag {
                Flag::Global(flag) => Op::JumpIf {
                    flag,
                    value: when,
                    target,
                },
                Flag::Own(flag) => Op::JumpIfSelf {
                    flag,
                    value: when,
                    target,
                },
            });
            return Ok(());
        }
        let (head, args, line) = form(cond)?;
        match (head, args) {
            ("flag", [flag]) => self.cond(flag, when, target),
            ("<" | "<=" | ">" | ">=" | "=", [left, right]) => {
                let cmp = match head {
                    "<" => Cmp::Lt,
                    "<=" => Cmp::Le,
                    ">" => Cmp::Gt,
                    ">=" => Cmp::Ge,
                    _ => Cmp::Eq,
                };
                let (left, right) = (self.num(left)?, self.num(right)?);
                self.ops.push(Op::JumpIfCompare {
                    left,
                    cmp,
                    right,
                    value: when,
                    target,
                });
                Ok(())
            }
            ("has", [_] | [_, _]) => {
                let (item, count) = self.item_count(args)?;
                self.ops.push(Op::JumpIfHas {
                    item,
                    count,
                    value: when,
                    target,
                });
                Ok(())
            }
            ("worn", [item]) => {
                let item = self.item(item)?;
                self.ops.push(Op::JumpIfWorn {
                    item,
                    value: when,
                    target,
                });
                Ok(())
            }
            ("in-party", [member]) => {
                let member = self.character(member)?;
                self.ops.push(Op::JumpIfMember {
                    member,
                    value: when,
                    target,
                });
                Ok(())
            }
            ("chance", [n]) => {
                self.ops.push(Op::JumpIfChance {
                    percent: int(n, 1..=100)? as u8,
                    value: when,
                    target,
                });
                Ok(())
            }
            ("alone", [] | [_]) if self.monster => {
                let turns = match args {
                    [n] => int(n, 1..=99)? as u8,
                    _ => 0,
                };
                self.ops.push(Op::JumpIfAlone {
                    turns,
                    value: when,
                    target,
                });
                Ok(())
            }
            ("hp-below", [n]) if self.monster => {
                self.ops.push(Op::JumpIfHpBelow {
                    percent: int(n, 1..=100)? as u8,
                    value: when,
                    target,
                });
                Ok(())
            }
            ("knows-song", [song]) if !self.monster => {
                let (_, flag) = self.song(song)?;
                self.ops.push(Op::JumpIf {
                    flag,
                    value: when,
                    target,
                });
                Ok(())
            }
            ("player-on", []) if !self.monster => {
                self.ops.push(Op::JumpIfOn {
                    value: when,
                    target,
                });
                Ok(())
            }
            ("party-full", []) => {
                self.ops.push(Op::JumpIfFull {
                    value: when,
                    target,
                });
                Ok(())
            }
            ("cursed", []) => {
                self.ops.push(Op::JumpIfCursed {
                    value: when,
                    target,
                });
                Ok(())
            }
            ("can-cast", [spell]) => {
                let spell = self.spell(spell)?;
                self.ops.push(Op::JumpIfCanCast {
                    spell,
                    value: when,
                    target,
                });
                Ok(())
            }
            ("enough-cards", []) => {
                self.ops.push(Op::JumpIfCards {
                    value: when,
                    target,
                });
                Ok(())
            }
            ("all-cards", []) => {
                self.ops.push(Op::JumpIfAllCards {
                    card: None,
                    value: when,
                    target,
                });
                Ok(())
            }
            // Several: all of them.
            ("has-card", [_, _, ..]) => {
                let word = |word: &str| Expr::Symbol(word.into(), line);
                let one = |card: &Expr| Expr::List(vec![word(head), card.clone()], line);
                let all = [word("and")].into_iter().chain(args.iter().map(one));
                self.cond(&Expr::List(all.collect(), line), when, target)
            }
            ("has-card", [card]) => {
                let Some(card) = self.card(card) else {
                    let name = symbol(card).unwrap_or_default();
                    return Err(format!("line {}: unknown card {name}", card.pos()));
                };
                self.ops.push(Op::JumpIfAllCards {
                    card: Some(card),
                    value: when,
                    target,
                });
                Ok(())
            }
            ("won", []) => {
                self.ops.push(Op::JumpIfWon {
                    value: when,
                    target,
                });
                Ok(())
            }
            ("lost", []) => {
                self.ops.push(Op::JumpIfLost {
                    value: when,
                    target,
                });
                Ok(())
            }
            ("picked", [item]) => {
                let item = self.item(item)?;
                self.ops.push(Op::JumpIfPicked {
                    item,
                    value: when,
                    target,
                });
                Ok(())
            }
            ("not", [inner]) => self.cond(inner, !when, target),
            ("and" | "or", [init @ .., last]) => {
                // `and` is decided early by a false part, `or` by a true one.
                if when == (head == "or") {
                    for part in args {
                        self.cond(part, when, target)?;
                    }
                } else {
                    let skip = self.label();
                    for part in init {
                        self.cond(part, !when, skip)?;
                    }
                    self.cond(last, when, target)?;
                    self.place(skip);
                }
                Ok(())
            }
            _ => Err(format!(
                "line {line}: expected a flag, (has …), (in-party …), (picked …), (won), (party-full), (chance n), for monsters (alone), (alone n) and (hp-below n), (not …), (and …) or (or …)"
            )),
        }
    }
}

/// Splits `(head args…)`.
fn form(expr: &Expr) -> Result<(&str, &[Expr], Pos), String> {
    match expr {
        Expr::List(items, line) => match items.split_first() {
            Some((Expr::Symbol(head, _), args)) => Ok((head, args, *line)),
            _ => Err(format!("line {line}: expected (command …)")),
        },
        other => Err(format!("line {}: expected (command …)", other.pos())),
    }
}

fn symbol(expr: &Expr) -> Result<&str, String> {
    match expr {
        Expr::Symbol(s, _) => Ok(s),
        other => Err(format!("line {}: expected a name", other.pos())),
    }
}

fn string(expr: &Expr) -> Result<&str, String> {
    match expr {
        Expr::Str(s, _) => Ok(s),
        other => Err(format!("line {}: expected \"text\"", other.pos())),
    }
}

/// How many lines of `columns` letters `text` takes, broken at spaces, as
/// `lines` in the game's `dialogue.rs`.
fn wrapped(text: &str, columns: usize) -> usize {
    let (mut lines, mut width) = (1, 0);
    for word in text.split(' ') {
        if width > 0 && width + 1 + word.len() > columns {
            (lines, width) = (lines + 1, word.len());
        } else {
            width += usize::from(width > 0) + word.len();
        }
    }
    lines
}

fn ascii(text: &str, line: Pos) -> Result<&str, String> {
    if text.is_ascii() {
        Ok(text)
    } else {
        Err(format!("line {line}: only ASCII text is supported"))
    }
}

fn int(expr: &Expr, range: std::ops::RangeInclusive<i64>) -> Result<i64, String> {
    match expr {
        Expr::Int(n, _) if range.contains(n) => Ok(*n),
        other => Err(format!(
            "line {}: expected a number in {range:?}",
            other.pos()
        )),
    }
}

fn dir(expr: &Expr) -> Result<Dir, String> {
    match symbol(expr)? {
        "up" => Ok(Dir::Up),
        "down" => Ok(Dir::Down),
        "left" => Ok(Dir::Left),
        "right" => Ok(Dir::Right),
        _ => Err(format!(
            "line {}: expected up, down, left or right",
            expr.pos()
        )),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const ITEMS: &str = r#"
        (item potion "Potion" "Potion/LifePot.png" (heal 30) "Restores 30 HP." (price 30))
        (item medipack "Medipack" "Potion/Medipack.png" (heal full) "Restores all HP.")
        (item key "Key" "Other/Key.png" key "Opens a door.")
        (item rock-scroll "Rock Scroll" "Scroll/ScrollRock.png" (rock 35) "Rocks." (teaches rock))
        (item fury-scroll "Fury Scroll" "Scroll/Scroll.png" scroll "Hot." (teaches fury))
        (item band "Band" "Gear/Ring.png" (accessory (burned fury-scroll)) "Odd." (price 9))"#;

    const SKILLS: &str = r#"
        (spell rock "Rock" (rock 45) (mp 5) (learn 160) "A falling boulder.")
        (spell care "Care" (heal 30) (mp 4) (learn 120) "Leaf magic that heals.")
        (gain fury "Fury" (attack 3) (learn 100) "Hits harder, for good.")"#;

    const CHARACTERS: &str = r#"
        (character hiro "Hiro" "NinjaBlue" (hp 64 100) (mp 10 10) (attack 12) (defense 8) (speed 10))
        (character rin "Rin" "Samurai" (hp 90 90) (mp 20 20) (attack 10) (defense 6) (speed 13))"#;

    const CARDS: &str = r#"
        (row few (scales 14)
          (card slime-card "Slime" "Slime" (strength 1) (arrows e s) "Sticky." (becomes potion potion))
          (card rin-card "Rin" "Samurai" (strength 6) (arrows n ne e s sw w) "Rin's own card."
            unique (becomes potion potion)))"#;

    const SONGS: &str = r#"
        (song lullaby "Lullaby" (notes a up right a up right) (beats 2 2 4 2 2 4) "Sleepy.")"#;

    /// The test lists, leaked: tests only.
    fn defs() -> Defs<'static> {
        let defs = Defs {
            items: Box::leak(items(ITEMS).unwrap().into_boxed_slice()),
            skills: Box::leak(skills(SKILLS).unwrap().into_boxed_slice()),
            cards: Box::leak(cards(CARDS).unwrap().into_boxed_slice()),
            characters: Box::leak(characters(CHARACTERS).unwrap().into_boxed_slice()),
            sounds: Box::leak(vec!["boom".to_string(), "item".to_string()].into_boxed_slice()),
            songs: Box::leak(songs(SONGS).unwrap().into_boxed_slice()),
            monsters: &[],
            consts: Box::leak(
                consts(r#"(const town "Ashby")"#)
                    .unwrap()
                    .into_boxed_slice(),
            ),
            dir: None,
            props: &[],
        };
        let slime = r#"(monster slime "Slime" "Slime" (hp 5) (speed 3))"#;
        let monsters = monsters(slime, &mut Flags::default(), defs).unwrap();
        Defs {
            monsters: Box::leak(monsters.into_boxed_slice()),
            ..defs
        }
    }

    fn monsters_of(src: &str) -> Result<Vec<Monster>, String> {
        monsters(src, &mut Flags::default(), defs())
    }

    #[derive(Default)]
    struct State {
        flags: Vec<bool>,
        items: [u8; 2],
        party: Vec<u16>,
        /// Answer to questions.
        answer: usize,
        /// The item picked when asked to.
        picked: u16,
        /// Items picked one after the other, before `picked`.
        picks: Vec<u16>,
        /// Whether fights are won, or lost.
        won: bool,
        lost: bool,
        /// Which of `(one-of …)` happens.
        one_of: usize,
        gold: u32,
        /// Whether anyone wears something cursed; what's worn.
        cursed: bool,
        worn: Vec<u16>,
    }

    /// What `n` comes to in `state`.
    fn num(n: &Num, state: &State) -> u32 {
        let leaf = |n: &Num| match *n {
            Num::Int(n) => n,
            Num::Money => state.gold,
            Num::Grade => 0,
            Num::Count(item) => u32::from(state.items[usize::from(item)]),
            _ => 0,
        };
        n.value(&leaf).unwrap_or(0)
    }

    /// Runs a section, ignoring movement, and returns what was said.
    fn run(script: &Script, entry: usize, state: &mut State) -> Vec<String> {
        let mut said = Vec::new();
        let mut pc = entry;
        for _ in 0..1000 {
            let jump = match &script.ops[pc] {
                Op::Say(text) | Op::Think(text) | Op::Page(text) => {
                    said.push(text.clone());
                    None
                }
                Op::Set(f) | Op::Clear(f) => {
                    state.flags[*f as usize] = matches!(script.ops[pc], Op::Set(_));
                    None
                }
                Op::Give(item, n) => {
                    state.items[*item as usize] += n;
                    None
                }
                Op::Take(item, n) => {
                    state.items[*item as usize] -= n;
                    None
                }
                Op::JumpIf {
                    flag,
                    value,
                    target,
                } => (state.flags[*flag as usize] == *value).then_some(*target),
                Op::JumpIfHas {
                    item,
                    count,
                    value,
                    target,
                } => ((state.items[*item as usize] >= *count) == *value).then_some(*target),
                Op::JumpIfMember {
                    member,
                    value,
                    target,
                } => (state.party.contains(member) == *value).then_some(*target),
                Op::JumpIfWorn {
                    item,
                    value,
                    target,
                } => (state.worn.contains(item) == *value).then_some(*target),
                Op::JumpIfPicked {
                    item,
                    value,
                    target,
                } => ((state.picked == *item) == *value).then_some(*target),
                Op::Warp { map, point } | Op::WakeAt { map, point } => {
                    said.push(format!("warp {map} {point}"));
                    None
                }
                Op::JumpIfWon { value, target } => (state.won == *value).then_some(*target),
                Op::JumpIfLost { value, target } => (state.lost == *value).then_some(*target),
                Op::JumpIfFull { value, target } => {
                    ((state.party.len() >= 3) == *value).then_some(*target)
                }
                Op::JumpIfCursed { value, target } => (state.cursed == *value).then_some(*target),
                Op::LiftCurse => {
                    said.push("curse lifted".into());
                    state.cursed = false;
                    None
                }
                Op::OneOf(n) => Some(pc + 1 + state.one_of.min(usize::from(*n) - 1)),
                Op::TakePicked => {
                    state.items[state.picked as usize] -= 1;
                    None
                }
                Op::Fight { npc, .. } => {
                    said.push(format!("fight {npc}"));
                    None
                }
                Op::Cards { who, .. } => {
                    said.push(format!("cards {who}"));
                    None
                }
                Op::GiveGold(gold) => {
                    let gold = num(gold, state);
                    said.push(format!("{gold} gold"));
                    state.gold += gold;
                    None
                }
                Op::TakeGold(gold) => {
                    state.gold = state.gold.saturating_sub(num(gold, state));
                    None
                }
                Op::JumpIfCompare {
                    left,
                    cmp,
                    right,
                    value,
                    target,
                } => (cmp.holds(num(left, state), num(right, state)) == *value).then_some(*target),
                Op::Ask(text) => {
                    said.push(text.clone());
                    match &script.ops[pc + 1 + state.answer] {
                        Op::Choice(_, target) => Some(*target),
                        other => panic!("expected a choice, got {other:?}"),
                    }
                }
                Op::Join(member) => {
                    state.party.push(*member);
                    None
                }
                Op::Trap(text) => {
                    said.push(format!("trap: {text}"));
                    None
                }
                Op::Log(text) => {
                    said.push(format!("log: {text}"));
                    None
                }
                Op::Leave(member) => {
                    state.party.retain(|m| m != member);
                    None
                }
                Op::Use {
                    items, otherwise, ..
                } if {
                    if !state.picks.is_empty() {
                        state.picked = state.picks.remove(0);
                    }
                    !items.contains(&state.picked)
                } =>
                {
                    match otherwise {
                        Some(target) => Some(*target),
                        None => return said,
                    }
                }
                Op::Jump(target) => Some(*target),
                Op::End => return said,
                _ => None,
            };
            pc = jump.unwrap_or(pc + 1);
        }
        panic!("didn't end");
    }

    fn talk(src: &str, state: &mut State) -> Vec<String> {
        let mut names = Flags::default();
        let script = compile(src, &mut names, defs()).unwrap();
        state.flags.resize(names.names().len(), false);
        run(&script, script.talk.unwrap(), state)
    }

    fn err(src: &str) -> String {
        compile(src, &mut Flags::default(), defs()).unwrap_err()
    }

    /// `(page …)`: its lines in one big window, each checked to fit.
    #[test]
    fn a_page_is_lines_that_fit() {
        let mut state = State::default();
        let said = talk(
            r#"(on interact (page "Credits" "" "Art: someone"))"#,
            &mut state,
        );
        assert_eq!(said, ["Credits\n\nArt: someone"]);
        let long = err(r#"(on interact (page "Nineteen letters!!!"))"#);
        assert!(long.contains("18 letters at most"), "{long}");
        let lines = (0..=PAGE_LINES)
            .map(|_| r#""a""#)
            .collect::<Vec<_>>()
            .join(" ");
        assert!(err(&format!("(on interact (page {lines}))")).contains("arguments"));
    }

    /// A script and what it includes name each other's `(const …)`: a
    /// test file at the bottom the script's, its tests those of what it
    /// includes; the test file read on its own, as in the script.
    #[test]
    fn tests_name_the_whole_scripts_consts() {
        let dir = std::env::temp_dir().join(format!("script-consts-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let talk = "(const no \"Not now\")\n(on interact (say \"{yes}\"))";
        std::fs::write(dir.join("talk.lisp"), talk).unwrap();
        let test = r#"(test "both" (answer "{no}") (answer "{yes}"))"#;
        std::fs::write(dir.join("x.test.lisp"), test).unwrap();
        let script = r#"(const yes "Sure")
(include "talk.lisp")
(test "mine" (answer "{no}"))
(include "x.test.lisp")"#;
        let answers = |tests: Vec<Test>| -> Vec<Vec<TestDoes>> {
            tests
                .into_iter()
                .map(|t| t.steps.into_iter().map(|s| s.does).collect())
                .collect()
        };
        let in_dir = Defs {
            dir: Some(&dir),
            ..defs()
        };
        assert!(compile(script, &mut Flags::default(), in_dir).is_ok());
        let (no, yes) = (
            TestDoes::Answer("Not now".into()),
            TestDoes::Answer("Sure".into()),
        );
        let found = super::tests(script, Some(&dir), Defs::default()).unwrap();
        assert_eq!(
            answers(found),
            [vec![no.clone()], vec![no.clone(), yes.clone()]]
        );
        let alone = super::tests(test, Some(&dir), Defs::default());
        assert!(alone.is_err_and(|e| e.contains("{no}")));
        let as_in = tests_as_in(test, Some(&dir), script, Some(&dir), Defs::default()).unwrap();
        assert_eq!(answers(as_in), [vec![no, yes]]);
        std::fs::remove_dir_all(&dir).unwrap();
    }

    /// `(test …)`: skipped compiling; read by [`tests`], its steps the
    /// game plays or a script's, an `(expect …)` of what was said one of
    /// the game's.
    #[test]
    fn tests_beside_the_script() {
        let src = r#"(on interact (say "Hi"))
(test "says hi"
  (map village)
  (give potion)
  (walk-to 3 4)
  (interact)
  (expect (not (said "Bye")))
  (expect (has potion))
  (press a 2))"#;
        let script = compile(src, &mut Flags::default(), defs()).unwrap();
        assert!(script.talk.is_some());
        let test = &super::tests(src, None, Defs::default()).unwrap()[0];
        assert_eq!(
            (test.name.as_str(), test.map.as_deref()),
            ("says hi", Some("village"))
        );
        let does: Vec<&TestDoes> = test.steps.iter().map(|s| &s.does).collect();
        assert_eq!(
            does,
            [
                &TestDoes::Script("(give potion)".into()),
                &TestDoes::WalkTo(Place::Tile(3, 4)),
                &TestDoes::Interact,
                &TestDoes::Said("Bye".into(), false),
                &TestDoes::Expect("(has potion)".into()),
                &TestDoes::Press(4, 2),
            ]
        );
        assert_eq!(test.steps[1].line, Pos::new(5, 3));
        let err = |src: &str| super::tests(src, None, Defs::default()).unwrap_err();
        assert!(err(r#"(test "t" (interact) (map village))"#).contains("first"));
        assert!(err(r#"(test "t" (press z))"#).contains("a button"));
        assert!(err(r#"(test "t" (interact 2))"#).contains("other arguments"));
    }

    /// `(expect cond)`: a trap naming the condition and its line, unless
    /// it holds.
    #[test]
    fn expect_traps_unless() {
        let src = "(on interact\n  (expect (has potion 2)) (say \"Ok\"))";
        let mut state = State::default();
        assert_eq!(
            talk(src, &mut state),
            ["trap: line 2:3: expected (has potion 2)", "Ok"]
        );
        state.items[0] = 2;
        assert_eq!(talk(src, &mut state), ["Ok"]);
    }

    /// A thought, as said, names in it; not in a battle.
    #[test]
    fn thoughts() {
        let script = compile(
            r#"(on cast rock (think "Heavy, in {town}."))"#,
            &mut Flags::default(),
            defs(),
        )
        .unwrap();
        assert!(script.ops.contains(&Op::Think("Heavy, in Ashby.".into())));
        let wrong = monsters_of(
            r#"(monster m "M" "Slime" (hp 1) (attack 1) (defense 1) (speed 1) (ap 1) (gold 1) (on turn (think "Hm")))"#,
        );
        assert!(wrong.is_err());
    }

    /// Songs: their notes by button; taught, played after their notes,
    /// `(knows-song …)` reads the song's flag; `(on song …)` an event of
    /// its own.
    #[test]
    fn songs_taught_and_heard() {
        let lullaby = &defs().songs[0];
        assert_eq!(lullaby.notes, [4, 3, 2, 4, 3, 2]);
        assert_eq!(lullaby.beats, [2, 2, 4, 2, 2, 4]);
        let both = format!(
            "{SONGS} (song other \"Other\" (notes down a up right a up right) (beats 1 1 1 1 1 1 1) \"No.\")"
        );
        assert!(songs(&both).unwrap_err().contains("ends as lullaby"));
        assert!(songs(r#"(song s "S" (notes a b) (beats 1 1) "Two.")"#).is_err());
        let beats = r#"(song s "S" (notes a up x) (beats 1 1) "Short.")"#;
        assert!(songs(beats).unwrap_err().contains("a beat for each"));
        // In battle: a boost, or sleep.
        let song = |battle: &str| {
            songs(&format!(
                "(song s \"S\" (notes a up x) (beats 1 1 1) \"S.\" {battle})"
            ))
        };
        assert_eq!(song("").unwrap()[0].battle, None);
        let power = Some(SongEffect::Boost(Boost::Power));
        assert_eq!(song("(battle power)").unwrap()[0].battle, power);
        assert_eq!(
            song("(battle sleep)").unwrap()[0].battle,
            Some(SongEffect::Sleep)
        );
        assert!(song("(battle zoom)").is_err());
        let both = song("(map dance) (battle slow)").unwrap();
        assert_eq!(
            (both[0].map, both[0].battle),
            (Some(OnMap::Dance), Some(SongEffect::Slow))
        );
        assert!(song("(map dance) (map sleep)").is_err());
        let mut flags = Flags::default();
        let script = compile(
            "(on interact (teach-song lullaby) (when (knows-song lullaby) (say \"Yes\")))
             (on song lullaby (say \"Zzz\"))",
            &mut flags,
            defs(),
        )
        .unwrap();
        let flag = flags.id("song:lullaby");
        assert_eq!(script.ops[0], Op::Teach { song: 0, flag });
        assert!(matches!(script.ops[1], Op::JumpIf { flag: f, value: false, .. } if f == flag));
        assert_eq!(script.events[0].0, "song:lullaby");
        assert!(err("(on song nope (say \"a\"))").contains("no song nope"));
    }

    /// `(on song (notes …) …)`: a tune of the player's own heard, an event
    /// by its notes; as many as a song has, in no song, no song in it.
    /// Played in a test by its notes.
    #[test]
    fn tunes_heard() {
        let mut flags = Flags::default();
        let src = "(on song (left up up down right right) (say \"Open!\"))";
        let script = compile(src, &mut flags, defs()).unwrap();
        assert_eq!(script.events[0].0, "song:133022");
        assert!(err("(on song (left up) (say \"a\"))").contains("3 to 13 notes"));
        assert!(err("(on song (left b up) (say \"a\"))").contains("no note b"));
        // Lullaby: a up right a up right.
        for notes in [
            "up right a up right",
            "right a up",
            "down a up right a up right x",
        ] {
            let src = format!("(on song ({notes}) (say \"a\"))");
            assert!(err(&src).contains("run as lullaby's"), "{notes}");
        }
        let twice = "(on song (left up up) (say \"a\")) (on song (left up up) (say \"b\"))";
        assert!(err(twice).contains("twice"));
        let test = r#"(test "t" (play (left up up down)))"#;
        let test = &super::tests(test, None, Defs::default()).unwrap()[0];
        assert_eq!(test.steps[0].does, TestDoes::Tune(vec![1, 3, 3, 0]));
    }

    /// What `arg` says goes where is what the compiler takes there: an
    /// unknown one's an error naming it, a known one isn't.
    #[test]
    fn args_are_what_the_compiler_takes() {
        let cases = [
            ((Some("give"), 0, None), Arg::Item, "(give {})", "potion"),
            ((Some("take"), 0, None), Arg::Item, "(take {})", "potion"),
            (
                (Some("has"), 0, None),
                Arg::Item,
                "(when (has {}) (say \"a\"))",
                "potion",
            ),
            (
                (None, 0, Some("pick-item")),
                Arg::Item,
                "(pick-item \"What?\" ({} (say \"a\")))",
                "potion",
            ),
            ((Some("join"), 0, None), Arg::Character, "(join {})", "rin"),
            (
                (Some("in-party"), 0, None),
                Arg::Character,
                "(when (in-party {}) (say \"a\"))",
                "rin",
            ),
            (
                (Some("fight"), 1, None),
                Arg::Monster,
                "(fight foe {})",
                "slime",
            ),
            ((Some("sound"), 0, None), Arg::Sound, "(sound {})", "boom"),
            ((Some("emote"), 0, None), Arg::Emote, "(emote {})", "alert"),
            (
                (Some("emote"), 1, None),
                Arg::Character,
                "(emote love {})",
                "rin",
            ),
            (
                (Some("can-cast"), 0, None),
                Arg::Skill,
                "(when (can-cast {}) (say \"a\"))",
                "rock",
            ),
            (
                (Some("teach-song"), 0, None),
                Arg::Song,
                "(teach-song {})",
                "lullaby",
            ),
        ];
        for ((head, n, parent), kind, form, good) in cases {
            assert_eq!(arg(head, n, parent), Some(kind), "{form}");
            let src = |id: &str| format!("(on interact {})", form.replace("{}", id));
            // An unknown one: an error naming it, where it is.
            let wrong = src("nope-xyz");
            let at = format!("line 1:{}: ", wrong.find("nope-xyz").unwrap() + 1);
            let bad = compile(&wrong, &mut Flags::default(), defs()).unwrap_err();
            assert!(
                bad.contains("nope-xyz") && bad.starts_with(&at),
                "{form}: {bad}"
            );
            let fine = compile(&src(good), &mut Flags::default(), defs());
            assert!(fine.is_ok(), "{form}: {fine:?}");
        }
    }

    #[test]
    fn ask_branches_and_join() {
        let src = r#"(on interact
            (when (in-party rin) (say "Let's go!") (end))
            (ask "Join?"
              ("Yes" (join rin) (say "Great."))
              ("No" (say "Shame.")))
            (say "Bye."))"#;
        let mut state = State {
            answer: 1,
            ..State::default()
        };
        assert_eq!(talk(src, &mut state), ["Join?", "Shame.", "Bye."]);
        state.answer = 0;
        assert_eq!(talk(src, &mut state), ["Join?", "Great.", "Bye."]);
        assert_eq!(state.party, [1]);
        assert_eq!(talk(src, &mut state), ["Let's go!"]);
        talk("(on interact (leave rin))", &mut state);
        assert!(state.party.is_empty());
        let full = r#"(on interact (if (party-full) (say "No room.") (join rin)))"#;
        state.party = vec![0, 2, 3];
        assert_eq!(talk(full, &mut state), ["No room."]);
        assert_eq!(state.party, [0, 2, 3]);
    }

    /// Money given and taken, and compared, as are items' counts.
    #[test]
    fn money_and_comparisons() {
        let src = r#"(on interact
            (if (>= (money) 5) (do (take-money 5) (say "paid")) (say "too poor"))
            (when (< (count potion) 1) (say "no potion")))"#;
        let mut state = State {
            gold: 6,
            ..State::default()
        };
        assert_eq!(talk(src, &mut state), ["paid", "no potion"]);
        assert_eq!(state.gold, 1);
        state.items = [2, 0];
        assert_eq!(talk(src, &mut state), ["too poor"]);
        let err = |src: &str| compile(src, &mut Flags::default(), defs()).unwrap_err();
        assert!(err("(on interact (when (> (gold) 1) (end)))").contains("expected a number"));
        assert!(err("(on interact (when (> (+ 1) 1) (end)))").contains("expected a number"));
    }

    /// `(cursed)` and `(lift-curse)`, for the frog.
    #[test]
    fn curses() {
        let src = r#"(on interact (if (cursed) (do (lift-curse) (say "lifted")) (say "clean")))"#;
        let mut state = State {
            cursed: true,
            ..State::default()
        };
        assert_eq!(talk(src, &mut state), ["curse lifted", "lifted"]);
        assert_eq!(talk(src, &mut state), ["clean"]);
        let monster = r#"(monster g "G" "G" (hp 1) (speed 1) (on turn (lift-curse)))"#;
        assert!(monsters_of(monster).is_err());
    }

    /// A monster's routines: the unnamed one and named ones, each name
    /// once, each starting a random while in.
    #[test]
    fn routines_by_name() {
        let kind = |routines: &str| {
            monsters_of(&format!(
                r#"(monster g "G" "G" (hp 1) (speed 1) {routines})"#
            ))
        };
        let g = kind("(routine (wander 2)) (routine sleepy (doze 600))").unwrap();
        let names: Vec<_> = g[0].routines.iter().map(|(n, _)| n.as_deref()).collect();
        assert_eq!(names, [None, Some("sleepy")]);
        assert!(g[0].routines[1].1.contains("(one-of (wait 1)"));
        assert!(kind("(routine a (wander 2)) (routine a (wait 1))").is_err());
        assert!(kind("(routine a (fly 2))").is_err());
    }

    /// Arithmetic: from the left, never below 0; dividing by 0 is a
    /// mistake.
    #[test]
    fn arithmetic() {
        let src = r#"(on interact
            (take-money (- (money) 5))
            (give-money (* (count potion) 10 2))
            (when (= (money) (+ 5 40)) (say "right"))
            (when (> (- 1 2 3) 0) (say "below 0"))
            (when (= (/ 7 2) 3) (say "rounds down"))
            (when (= (% 7 5) 2) (say "what's left")))"#;
        let mut state = State {
            gold: 12,
            items: [2, 0],
            ..State::default()
        };
        assert_eq!(
            talk(src, &mut state),
            ["40 gold", "right", "rounds down", "what's left"]
        );
        let by_0 = Num::Calc(Calc::Div, Box::new(Num::Int(1)), Box::new(Num::Int(0)));
        assert_eq!(by_0.value(&|n| num(n, &state)), None);
        let script = compile(
            "(on interact (give-money (- (money) 5)))",
            &mut Flags::default(),
            defs(),
        )
        .unwrap();
        assert_eq!(
            script.ops[script.talk.unwrap()].to_rust(),
            "Op::GiveGold(Num::Calc(Calc::Sub, &Num::Money, &Num::Int(5)))"
        );
    }

    /// Scrolls burned into an accessory are its stats: alone, with its own,
    /// or as its second; only gains to attack, defense or speed, two stats
    /// at most, and only dark scrolls in weapons.
    #[test]
    fn burned_into_accessories() {
        let skills = skills(
            r#"(gain fury "Fury" (attack 3) (learn 1) "") (gain wall "Wall" (defense 6) (learn 1) "")
               (gain life "Life" (max-hp 15) (learn 1) "") (spell rock "Rock" (rock 9) (mp 1) (learn 1) "")"#,
        )
        .unwrap();
        let scrolls = r#"(item fury-scroll "F" "f.png" scroll "" (teaches fury))
            (item wall-scroll "W" "w.png" scroll "" (teaches wall))
            (item life-scroll "L" "l.png" scroll "" (teaches life))
            (item rock-scroll "R" "r.png" scroll "" (teaches rock))
            (item dark-scroll "D" "d.png" scroll "" (curse (blood 2)))
            (item twice-scroll "T" "t.png" scroll "" (ap-times 2))
            (item heal-scroll "H" "h.png" (heal 40) "" (teaches rock) (passive (hp 10)))
            (item leak-scroll "Lk" "l.png" scroll "" (bad (leak 3)) (purifies rock-scroll))
            (item sloth-scroll "S" "s.png" scroll "" (bad (speed -3)) (purifies rock-scroll))"#;
        let gear = |gear: &str| {
            let mut items = items(&format!(r#"{scrolls} (item g "G" "g.png" {gear} "")"#))?;
            burn_in(&mut items, &skills)?;
            let g = items.pop().unwrap();
            Ok::<_, String>((g.effect, g.also, g.slots))
        };
        let ring = |stat, n, also| Ok((Effect::Equip(Slot::Accessory, stat, n), also, 1));
        assert_eq!(
            gear("(accessory (burned wall-scroll))"),
            ring(Stat::Defense, 6, None)
        );
        assert_eq!(
            gear("(accessory (defense 2) (burned wall-scroll))"),
            ring(Stat::Defense, 8, None)
        );
        let speedy = gear("(accessory (speed 1) (burned wall-scroll))");
        assert_eq!(speedy, ring(Stat::Speed, 1, Some((Stat::Defense, 6))));
        let two = gear("(accessory (burned fury-scroll wall-scroll))").unwrap();
        let twice = (
            Effect::Equip(Slot::Accessory, Stat::Attack, 3),
            Some((Stat::Defense, 6)),
            2,
        );
        assert_eq!(two, twice);
        let err = |g| gear(g).unwrap_err();
        assert!(
            err("(accessory (speed 1) (defense 1) (burned fury-scroll))").contains("two stats")
        );
        // HP, a passive: nothing of theirs is a stat.
        for good in ["life-scroll", "heal-scroll"] {
            let worn = gear(&format!("(accessory (burned {good}))"));
            assert_eq!(worn, ring(Stat::Defense, 0, None), "{good}");
        }
        assert!(err("(accessory (burned rock-scroll))").contains("can't be burned in"));
        assert!(
            err("(accessory (burned fury-scroll fury-scroll wall-scroll))").contains("2 at most")
        );
        assert!(err("(accessory (burned fury-scroll) (speed 1))").contains("expected"));
        assert!(err("(armor (burned fury-scroll))").contains("expected"));
        assert!(err("(weapon (attack 1) (slots 1) (burned fury-scroll))").contains("can't be"));
        assert!(gear("(weapon (attack 1) (slots 1) (burned dark-scroll))").is_ok());
        // More AP: weapons only, and only scrolls.
        assert!(gear("(weapon (attack 1) (slots 2) (burned twice-scroll))").is_ok());
        assert!(err("(accessory (burned twice-scroll))").contains("can't be burned in"));
        let wrong = items(r#"(item a "A" "a.png" (heal 1) "" (ap-times 2))"#).unwrap_err();
        assert!(wrong.contains("only a scroll"), "{wrong}");
        // One with a passive makes up for a bad one.
        assert!(gear("(accessory (burned heal-scroll leak-scroll))").is_ok());
        let passive = |what: &str| {
            let src = format!(r#"(item a "A" "a.png" scroll "" (teaches x) (passive {what}))"#);
            items(&src).map(|items| items[0].passive.unwrap())
        };
        assert_eq!(passive("(resist fire)"), Ok(Passive::Resist(Spell::Fire)));
        assert_eq!(passive("(boost haste)"), Ok(Passive::Boost(Boost::Haste)));
        assert_eq!(passive("(mirror 25)"), Ok(Passive::Mirror(25)));
        assert_eq!(passive("(scan)"), Ok(Passive::Scan));
        assert!(passive("(resist leaf)").is_err() && passive("(luck 2)").is_err());
        let alone = items(r#"(item a "A" "a.png" scroll "" (passive (hp 10)))"#);
        assert!(alone.is_err(), "teaches nothing");
        // Bad gear: the good scroll's gain, a bad one's penalty besides,
        // whichever is first; a Leak is the game's.
        let anklet = (
            Effect::Equip(Slot::Accessory, Stat::Defense, 6),
            Some((Stat::Speed, -3)),
            2,
        );
        assert_eq!(
            gear("(accessory (burned sloth-scroll wall-scroll))"),
            Ok(anklet)
        );
        let band = (Effect::Equip(Slot::Accessory, Stat::Attack, 3), None, 2);
        assert_eq!(
            gear("(accessory (burned fury-scroll leak-scroll))"),
            Ok(band)
        );
        assert!(err("(accessory (burned leak-scroll))").contains("a good one beside it"));
        assert!(err("(accessory (speed 2) (burned sloth-scroll))").contains("lowers what"));
        assert!(err("(weapon (attack 1) (slots 1) (burned leak-scroll))").contains("can't be"));
        // The Lotus Charm's: a slot, nothing burned.
        let charm = (Effect::Equip(Slot::Accessory, Stat::Defense, 0), None, 1);
        assert_eq!(gear("(accessory (slots 1))"), Ok(charm));
        assert!(err("(accessory (slots 2))").contains("1..=1"));
        assert!(err("(accessory (slots 1) (burned wall-scroll))").contains("not both"));
        assert!(err("(accessory (burned wall-scroll) (slots 1))").contains("expected"));
    }

    /// A bad scroll: a penalty, attack, defense or speed down or a Leak, and
    /// a scroll that teaches to purify into; only a scroll, unsold.
    #[test]
    fn bad_scrolls() {
        let rock = r#"(item rock-scroll "R" "r.png" scroll "" (teaches rock))"#;
        let bad = |src: &str| items(&format!("{rock} {src}"));
        let leak = bad(r#"(item l "L" "l.png" scroll "" (bad (leak 3)) (purifies rock-scroll))"#);
        let leak = leak.unwrap().pop().unwrap();
        assert_eq!(leak.bad, Some(Bad::Leak(3)));
        assert_eq!(leak.purifies.as_deref(), Some("rock-scroll"));
        let slow = bad(r#"(item s "S" "s.png" scroll "" (bad (speed -3)) (purifies rock-scroll))"#);
        assert_eq!(slow.unwrap()[1].bad, Some(Bad::Stat(Stat::Speed, -3)));
        let err = |src| bad(src).unwrap_err();
        assert!(err(r#"(item l "L" "l.png" scroll "" (bad (leak 3)))"#).contains("(purifies"));
        assert!(
            err(r#"(item l "L" "l.png" scroll "" (bad (luck -1)) (purifies rock-scroll))"#)
                .contains("expected")
        );
        assert!(
            err(r#"(item l "L" "l.png" scroll "" (bad (speed 2)) (purifies rock-scroll))"#)
                .contains("-99..=-1")
        );
        assert!(
            err(r#"(item l "L" "l.png" (heal 1) "" (bad (leak 3)) (purifies rock-scroll))"#)
                .contains("only a scroll")
        );
        assert!(
            err(r#"(item l "L" "l.png" scroll "" (bad (leak 3)) (purifies l))"#)
                .contains("isn't a scroll that teaches")
        );
        assert!(err(r#"(item l "L" "l.png" scroll "" (teaches rock) (bad (leak 3)) (purifies rock-scroll))"#)
            .contains("(bad …)"));
    }

    /// Card, mastered by points, and its redeeming star: of a Card skill
    /// before it that can be mastered.
    #[test]
    fn card_and_redeeming() {
        let card = r#"(card c "C" (mp 4) (learn 9) (master 12) "C.")"#;
        let list = skills(&format!(
            r#"{card} (redeem r "C" (of c) (mp 1) (rank 2) "R.")"#
        ));
        let list = list.unwrap();
        assert_eq!(
            (list[0].kind, list[1].kind),
            (SkillKind::Card, SkillKind::Redeem { of: 0 })
        );
        assert_eq!((list[1].mp, list[1].rank, list[1].learn), (1, 2, 0));
        let err = |src: &str| skills(src).unwrap_err();
        assert!(err(r#"(redeem r "C" (of c) (mp 1) "R.")"#).contains("isn't a card skill"));
        let unmastered = r#"(card c "C" (mp 4) (learn 9) "C.") (redeem r "C" (of c) (mp 1) "R.")"#;
        assert!(err(unmastered).contains("(master n)"));
        assert!(err(&format!(r#"{card} (redeem r "C" (mp 1) "R.")"#)).contains("(of card)"));
        // Scan★ the same, beside Scan.
        let scan = r#"(scan s "S" (mp 1) (learn 9) (master 6) "S.")"#;
        let list = skills(&format!(r#"{scan} (reveal r "S" (of s) (mp 1) "R.")"#)).unwrap();
        assert_eq!(list[1].kind, SkillKind::Reveal { of: 0 });
        assert!(
            err(&format!(r#"{card} (reveal r "S" (of c) (mp 1) "R.")"#))
                .contains("isn't a scan skill")
        );
    }

    /// Stealing: a skill mastered by points alone; a monster's own steal
    /// list; a monster stealing, which an NPC can't.
    #[test]
    fn stealing() {
        let list = skills(r#"(steal s "S" (mp 2) (learn 9) (master 99) "S.")"#).unwrap();
        assert_eq!(list[0].kind, SkillKind::Steal);
        let better = Master::Better {
            points: 99,
            power: 100,
            rank: None,
        };
        assert_eq!(list[0].master, Some(better));
        let src = r#"(monster t "T" "T" (hp 1) (speed 1) (steal potion 20) (steal medipack 5)
                 (on turn (steal)))"#;
        let thief = &monsters_of(src).unwrap()[0];
        let steals = [("potion".to_owned(), 20), ("medipack".to_owned(), 5)];
        assert_eq!(thief.steals, steals);
        assert!(thief.script.ops.contains(&Op::Steal));
        let err = compile("(on interact (steal))", &mut Flags::default(), defs()).unwrap_err();
        assert!(err.contains("monsters"), "{err}");
    }

    /// How a monster strikes, bites and saps, each its own anim.
    #[test]
    fn monsters_anims() {
        let monster = |anims: &str| {
            let stats = "(hp 1) (attack 1) (defense 1) (speed 1) (ap 1) (gold 1)";
            monsters_of(&format!(r#"(monster m "M" "S" {stats} {anims})"#))
        };
        let own = &monster("(anim arms) (anim sap ink) (anim drain bite)").unwrap()[0];
        let named = [&own.anim, &own.sap_anim, &own.drain_anim];
        assert_eq!(
            named.map(|n| n.as_deref().unwrap()),
            ["arms", "ink", "bite"]
        );
        assert!(
            monster("(anim heal ink)")
                .unwrap_err()
                .contains("(anim sap")
        );
    }

    /// A monster's own flags, its turn, passing, and sections for being
    /// hit and for each element cast at it.
    #[test]
    fn monster_flags_turns_and_reactions() {
        let src = r#"(monster g "G" "G" (hp 1) (speed 1)
            (on turn
              (when self:charging (clear self:charging) (rock 60))
              (when (= (turn) 3) (set self:charging) (say "Gathering...") (pass))
              (attack))
            (on hit (when (chance 50) (set self:angry)))
            (on cast ice (when self:charging (clear self:charging) (say "Broken!"))))"#;
        let m = &monsters_of(src).unwrap()[0];
        let ops = &m.script.ops;
        assert!(ops.contains(&Op::SetSelf(0)) && ops.contains(&Op::ClearSelf(0)));
        assert!(ops.contains(&Op::SetSelf(1)) && ops.contains(&Op::Pass));
        assert!(ops.iter().any(|op| matches!(
            op,
            Op::JumpIfCompare {
                left: Num::Turn,
                ..
            }
        )));
        // Its own flags' jumps land on ops, not labels.
        let self_jump = ops.iter().find_map(|op| match op {
            Op::JumpIfSelf { target, .. } => Some(*target),
            _ => None,
        });
        let after = ops
            .iter()
            .position(|op| *op == Op::Spell(Spell::Rock, 60))
            .unwrap()
            + 1;
        assert_eq!(self_jump, Some(after), "to after the when");
        assert!(m.script.hit.is_some());
        assert!(m.script.casts[Spell::Ice as usize].is_some());
        assert!(m.script.casts[Spell::Fire as usize].is_none());
        let err = |src: &str| monsters_of(src).unwrap_err();
        let monster = |body: &str| format!(r#"(monster g "G" "G" (hp 1) (speed 1) {body})"#);
        assert!(err(&monster("(on turn (set charging))")).contains("self:charging"));
        assert!(err(&monster("(on turn (when (> (money) 1) (pass)))")).contains("(money"));
        assert!(err(&monster("(on cast heal (pass))")).contains("fire, ice"));
        // Aimed: the last word.
        let aimed =
            monster("(on item potion (heal 20 giver)) (on turn (fire 30 random) (attack last))");
        let ops = &monsters_of(&aimed).unwrap()[0].script.ops;
        for pair in [
            [Op::Aim(Aim::Giver), Op::HealAlly(20)],
            [Op::Aim(Aim::Random), Op::Spell(Spell::Fire, 30)],
            [Op::Aim(Aim::Last), Op::Attack],
        ] {
            assert!(ops.windows(2).any(|w| w == pair), "{pair:?}");
        }
        assert!(monsters_of(&monster("(on turn (heal-all 5 giver))")).is_err());
        // Becoming, summoning and splitting, any monster, defined later too.
        let src = r#"(monster a "A" "A" (hp 1) (speed 1)
              (on turn (become b) (become b full) (summon b) (split) (split full)))
            (monster b "B" "B" (hp 1) (speed 1))"#;
        let ops = &monsters_of(src).unwrap()[0].script.ops;
        for op in [
            Op::Become {
                monster: 1,
                full: false,
            },
            Op::Become {
                monster: 1,
                full: true,
            },
            Op::Summon(1),
            Op::Split { full: false },
            Op::Split { full: true },
        ] {
            assert!(ops.contains(&op), "{op:?}");
        }
        assert!(monsters_of(&monster("(on turn (become nobody))")).is_err());
        let used = monster("(on turn (use potion) (use potion last))");
        let ops = &monsters_of(&used).unwrap()[0].script.ops;
        assert!(
            ops.windows(2)
                .any(|w| w == [Op::Aim(Aim::Last), Op::UseOwn(0)])
        );
        assert!(
            monsters_of(&monster("(on turn (use key))"))
                .unwrap_err()
                .contains("(use")
        );
        assert!(monsters_of(&monster("(on turn (summon g full))")).is_err());
        let compile = |src: &str| compile(src, &mut Flags::default(), defs());
        assert!(
            compile("(on interact (set self:x))")
                .unwrap_err()
                .contains("monster's own")
        );
        assert!(compile("(on interact (when (= (turn) 1) (end)))").is_err());
        assert!(compile("(on interact (pass))").is_err());
    }

    /// `{id}` in text: a name from `consts.lisp`, or a character's.
    #[test]
    fn names_in_text() {
        let src = r#"(on interact (say "Hi from {town}, {rin}!"))"#;
        assert_eq!(talk(src, &mut State::default()), ["Hi from Ashby, Rin!"]);
        let err = |src: &str| compile(src, &mut Flags::default(), defs()).unwrap_err();
        assert!(err(r#"(on interact (say "{nobody}"))"#).contains("unknown name {nobody}"));
        assert!(err(r#"(on interact (say "{town"))"#).contains("without"));
        assert!(consts(r#"(const a "A") (const a "B")"#).is_err());
        assert!(consts(r#"(const a "A") (on talk)"#).is_err());
    }

    /// A script's own `(const …)`: for its text, before `consts.lisp`'s,
    /// and its tests' text; not for another file's.
    #[test]
    fn a_scripts_own_names() {
        let src = r#"(const hello "Hello from {town}?")
            (const town "Here")
            (on interact (say "{hello}"))
            (test "greets" (talk) (expect (said "{hello}")) (expect (said "{rin}")))"#;
        assert_eq!(talk(src, &mut State::default()), ["Hello from Ashby?"]);
        let test = &tests(src, None, defs()).unwrap()[0];
        assert_eq!(
            test.steps[1].does,
            TestDoes::Said("Hello from Ashby?".into(), true)
        );
        assert_eq!(test.steps[2].does, TestDoes::Said("Rin".into(), true));
        let other = r#"(on interact (say "{hello}"))"#;
        let err = compile(other, &mut Flags::default(), defs()).unwrap_err();
        assert!(err.contains("unknown name {hello}"));
    }

    /// `(worn item)`: someone wears it.
    #[test]
    fn worn_gear() {
        let src = r#"(on interact (if (worn potion) (say "Worn") (say "Not")))"#;
        let mut state = State::default();
        assert_eq!(talk(src, &mut state), ["Not"]);
        state.worn = vec![0];
        assert_eq!(talk(src, &mut state), ["Worn"]);
    }

    /// A choice offered only (when …) or (unless …): the question once for
    /// each way the guards go.
    #[test]
    fn guarded_choices() {
        let src = r#"(on interact
            (ask "Play?"
              (when (party-full) ("Full" (say "full")))
              (unless (in-party rin) ("Alone" (say "alone")))
              ("Leave" (say "bye"))))"#;
        let mut state = State::default();
        assert_eq!(talk(src, &mut state), ["Play?", "alone"]);
        state.party = vec![1];
        assert_eq!(talk(src, &mut state), ["Play?", "bye"]);
        state.party = vec![0, 2, 3];
        assert_eq!(talk(src, &mut state), ["Play?", "full"]);
        state.answer = 1;
        assert_eq!(talk(src, &mut state), ["Play?", "alone"]);
        let err = |src: &str| compile(src, &mut Flags::default(), defs()).unwrap_err();
        let only = r#"(on interact (ask "?" (when a ("A")) (when b ("B"))))"#;
        assert!(err(only).contains("1 to"));
        let many = r#"(on interact (ask "?" (when a ("A")) (when b ("B")) (when c ("C")) (when d ("D")) ("E")))"#;
        assert!(err(many).contains("at most"));
        // Items to pick the same way.
        let src =
            r#"(on interact (pick-item (when ready (potion (say "p"))) (medipack (say "m"))))"#;
        let script = compile(src, &mut Flags::default(), defs()).unwrap();
        let offered: Vec<&Vec<u16>> = (script.ops.iter())
            .filter_map(|op| match op {
                Op::Use { items, .. } => Some(items),
                _ => None,
            })
            .collect();
        assert_eq!(offered, [&vec![0, 1], &vec![1]]);
        let pair = r#"(on interact (pick-item (when ready ((potion medipack) (say "p")))))"#;
        assert!(err(pair).contains("pair"));
    }

    #[test]
    fn character_list() {
        let list = characters(CHARACTERS).unwrap();
        assert_eq!(
            (list[1].name.as_str(), list[1].hp, list[1].max_mp),
            ("Rin", 90, 20)
        );
        assert!(
            characters(r#"(character x "X" "Y" (hp 5 1))"#)
                .unwrap_err()
                .contains("hp")
        );
        assert!(characters("").is_err());
        assert!(
            characters(r#"(character x "X" "Y" (hp 1 1))"#)
                .unwrap_err()
                .contains("speed")
        );
        let slime =
            &monsters_of(r#"(monster slime "Slime" "Slime" (hp 30) (speed 6) (ap 6))"#).unwrap()[0];
        assert_eq!((slime.hp, slime.speed, slime.ap, slime.gold), (30, 6, 6, 0));
        assert_eq!(slime.luck, LUCK);
        let lucky = monsters_of(r#"(monster x "X" "X" (hp 1) (speed 1) (luck 3))"#).unwrap();
        assert_eq!(lucky[0].luck, 3);
        assert!(
            monsters_of(r#"(monster x "X" "X" (hp 1) (speed 1) (lucky 3))"#)
                .unwrap_err()
                .contains("lucky")
        );
        let src = r#"(monster b "B" "B" (hp 9) (speed 1) (music "Fight") (boss)
                 (on turn (when (alone 5) (say "Rise!") (revive)) (if (chance 40) (drain) (attack)))
                 (on attacked (unless (alone) (fire 20)) (when (chance 50) (heal 9)) (heal-all 4) (cast rock-scroll))
                 (on dead (drop potion 100) (when (hp-below 50) (attack))))"#;
        let boss = &monsters_of(src).unwrap()[0];
        assert_eq!((boss.music.as_deref(), boss.boss), (Some("Fight"), true));
        let script = &boss.script;
        assert!(script.turn.is_some() && script.attacked.is_some() && script.dead.is_some());
        assert!(script.ops.contains(&Op::Drop {
            item: 0,
            chance: 100
        }));
        assert!(script.ops.contains(&Op::Revive));
        assert!(script.ops.contains(&Op::Spell(Spell::Fire, 20)));
        assert!(script.ops.contains(&Op::Cast(3)));
        assert!(script.ops.contains(&Op::HealAlly(9)));
        assert!(script.ops.contains(&Op::HealAllies(4)));
        assert_eq!(
            Op::Spell(Spell::Ice, 5).to_rust(),
            "Op::Spell(Spell::Ice, 5)"
        );
        assert_eq!((slime.music.as_deref(), slime.boss), (None, false));
        // What it makes of an element: one at most, a scroll to cast.
        let src = r#"(monster f "F" "F" (hp 9) (speed 1) (absorb fire))"#;
        let flam = &monsters_of(src).unwrap()[0];
        assert_eq!(flam.element, Some((Affinity::Absorb, Spell::Fire)));
        let twice = r#"(monster f "F" "F" (hp 9) (speed 1) (immune ice) (absorb fire))"#;
        assert!(monsters_of(twice).unwrap_err().contains("element already"));
        let src = r#"(monster f "F" "F" (hp 9) (speed 1) (on turn (cast potion)))"#;
        assert!(monsters_of(src).unwrap_err().contains("needs a scroll"));
        assert_eq!(slime.script, Script::default());
        let monster_err = |script: &str| {
            let src = format!(r#"(monster b "B" "B" (hp 9) (speed 1) {script})"#);
            monsters_of(&src).unwrap_err()
        };
        assert!(monster_err("(on turn (walk up 1))").contains("monsters can't (walk"));
        let long = format!("(on turn (say \"{}\") (attack))", "a".repeat(41));
        assert!(monster_err(&long).contains("40 letters"));
        // A theft, and getting away.
        let src =
            r#"(monster b "B" "B" (hp 9) (speed 1) (on turn (snatch potion)) (on dead (retreat)))"#;
        let ops = &monsters_of(src).unwrap()[0].script.ops;
        assert!(ops.contains(&Op::Snatch(0)) && ops.contains(&Op::Retreat));
        // A technique of its own, and a Mirror on itself.
        let src = r#"(monster b "B" "B" (hp 9) (speed 1) (on turn (mirror 3) (tech fury)))"#;
        assert!(monsters_of(src).unwrap_err().contains("no technique fury"));
        assert!(monster_err("(on turn (mirror 10))").contains("1..=9"));
        assert!(err("(on interact (retreat))").contains("is for monsters"));
        // Running away is a monster's; a rare kind must be one.
        assert!(err("(on interact (flee))").contains("is for monsters"));
        let rare = r#"(monster a "A" "A" (hp 9) (speed 1) (rare b 5)) (monster b "B" "B" (hp 9) (speed 1))"#;
        assert_eq!(monsters_of(rare).unwrap()[0].rare, Some(("b".into(), 5)));
        let rare = r#"(monster a "A" "A" (hp 9) (speed 1) (rare zz 5))"#;
        assert!(monsters_of(rare).unwrap_err().contains("no monster zz"));
        // What it does with an item given it, once each item: ending the
        // battle and triggering an event, only a monster's.
        let sweet = r#"(monster a "A" "A" (hp 9) (speed 1)
            (on item medipack (end-battle) (trigger yum)) (on item potion (attack)))"#;
        let script = &monsters_of(sweet).unwrap()[0].script;
        let starts: Vec<&str> = script.items.iter().map(|(i, _)| i.as_str()).collect();
        assert_eq!(starts, ["medipack", "potion"]);
        let at = script.items[0].1;
        assert_eq!(
            script.ops[at..at + 2],
            [Op::EndBattle, Op::Trigger("yum".into())]
        );
        let twice = r#"(monster a "A" "A" (hp 9) (speed 1) (on item potion) (on item potion))"#;
        assert!(monsters_of(twice).unwrap_err().contains("defined twice"));
        let sweet = r#"(monster a "A" "A" (hp 9) (speed 1) (on item cake))"#;
        assert!(monsters_of(sweet).unwrap_err().contains("no item cake"));
        assert!(err("(on interact (end-battle))").contains("is for monsters"));
        // One drop each, so the rarest come first; sure ones go anywhere.
        let drops =
            "(on dead (drop key 100) (drop slime-card 2) (drop potion 30) (drop medipack 100))";
        assert!(monsters_of(&format!(r#"(monster b "B" "B" (hp 9) (speed 1) {drops})"#)).is_ok());
        assert!(
            monster_err("(on dead (drop potion 30) (drop slime-card 2))")
                .contains("list drops rarest first")
        );
        assert!(monster_err("(on interact (say \"Hi\"))").contains("expected (on turn"));
        assert!(err("(on interact (attack))").contains("is for monsters"));
        assert!(err("(on interact (thunder 3))").contains("is for monsters"));
        assert!(monster_err("(on turn (fire))").contains("wrong number"));
        assert!(monster_err("(on turn (heal))").contains("wrong number"));
        assert!(err("(on interact (when (alone) (say \"x\")))").contains("expected a flag"));
        assert!(
            err("(on interact (join kai))")
                .contains("unknown character kai (characters: hiro, rin)")
        );
        assert!(err(r#"(on interact (ask "Q?" ("Only one")))"#).contains("wrong number"));
        assert!(
            err("(on interact (sound bang))").contains("unknown sound bang (sounds: boom, item)")
        );
        let errand = |args: &str| err(&format!("(on interact (errand x {args}))"));
        assert!(errand("\"Hi\" potion").contains("expected (errand id"));
        assert!(errand("\"Hi\" rope \"Get it.\"").contains("unknown item rope"));
        assert!(errand("\"Fifteen letters\" potion \"Hi.\"").contains("14 letters at most"));
        let long = "\"Hi\" potion \"One two three four five six seven eight nine ten.\"";
        assert!(errand(long).contains("more than two lines"));
        assert!(err("(on interact (hum (a b c)))").contains("no note b"));
        let code = |arms: &str| err(&format!("(on interact (code \"?\" {arms}))"));
        assert!(code("((up b) (end))").contains("no button b"));
        assert!(code("((up a) (end)) ((up) (end))").contains("must be as long"));
        assert!(code("((up a) (end)) ((up a) (end))").contains("the same code twice"));
        assert!(code("((a a a a a a a a a) (end))").contains("1 to 8 buttons"));
        assert!(code("(else (end))").contains("a code to enter"));
        assert!(code("(else (end)) ((up) (end))").contains("expected ((up down"));
        assert!(err("(on interact (hum a))").contains("expected (hum"));
        let rude =
            r#"(character x "Long Name" "Y" (refuses "Not this one, not in a thousand years!"))"#;
        assert!(characters(rude).unwrap_err().contains("40 at most"));
        let geared =
            &characters(r#"(character x "X" "Y" (hp 1 1) (speed 1) (gear sai gi))"#).unwrap()[0];
        assert_eq!(geared.gear, ["sai", "gi"]);
        let key = &super::items(r#"(item rope "Rope" "x.png" key "A rope.")"#).unwrap()[0];
        assert_eq!(key.effect, Effect::Key);
        // A golden dish: a stat for good.
        let gold = r#"(item g "G" "x.png" (grow speed 1) "Gold.")"#;
        assert_eq!(
            super::items(gold).unwrap()[0].effect,
            Effect::Grow(Growth::Stat(Stat::Speed), 1)
        );
        assert!(
            super::items(r#"(item g "G" "x.png" (grow luck 1) "G.")"#)
                .unwrap_err()
                .contains("(grow")
        );
        // A dish's boost, after its price or before.
        let dish = r#"(item sushi "Sushi" "x.png" (heal 80) "Fresh." (boost haste) (price 90))"#;
        let dish = &super::items(dish).unwrap()[0];
        assert_eq!((dish.boost, dish.price), (Some(Boost::Haste), Some(90)));
        let whole = r#"(item ramen "Ramen" "x.png" (heal full) "All." (boost guard))"#;
        assert_eq!(super::items(whole).unwrap()[0].boost, Some(Boost::Guard));
        let mind = r#"(item g "G" "x.png" (grow max-mp 5) "")"#;
        assert_eq!(
            super::items(mind).unwrap()[0].effect,
            Effect::Grow(Growth::MaxMp, 5)
        );
        let boost_err = |item: &str| super::items(item).unwrap_err();
        assert!(
            boost_err(r#"(item r "R" "x.png" key "R." (boost haste))"#).contains("only what heals")
        );
        assert!(
            boost_err(r#"(item r "R" "x.png" (heal 1) "R." (boost zoom))"#)
                .contains("(boost haste")
        );
        let fond = r#"(character x "X" "Y" (hp 1 1) (speed 1) (favorite sushi))"#;
        assert_eq!(
            characters(fond).unwrap()[0].favorite.as_deref(),
            Some("sushi")
        );
    }

    /// (take-spell …) asks for spells, their scrolls with them; a branch
    /// each.
    #[test]
    fn casting_spells() {
        let mut flags = Flags::default();
        let src = r#"(on interact (when (can-cast rock) (take-spell)))
            (on cast (take-spell (rock (say "smash")) (care (say "grow")) (else (say "no"))))"#;
        let script = compile(src, &mut flags, defs()).unwrap();
        assert!(matches!(
            script.ops[0],
            Op::JumpIfCanCast {
                spell: 0,
                value: false,
                ..
            }
        ));
        // (take-spell) goes on to the (on cast …) section, an event.
        assert_eq!(script.ops[1], Op::Jump(3));
        assert_eq!(script.events, [(CAST_EVENT.to_owned(), 3)]);
        let Op::AskCast {
            spells,
            scrolls,
            otherwise,
        } = &script.ops[3]
        else {
            panic!("{:?}", script.ops[3]);
        };
        assert_eq!(
            (spells.as_slice(), scrolls.as_slice()),
            (&[0, 1][..], &[3][..])
        );
        assert!(otherwise.is_some());
        let err = |src: &str| compile(src, &mut Flags::default(), defs()).unwrap_err();
        assert!(err("(on interact (take-spell (fury)))").contains("no spell fury"));
        assert!(err("(on interact (take-spell (else)))").contains("needs a spell"));
        assert!(err("(on interact (take-spell))").contains("needs an (on cast"));
        assert!(err("(on cast (end)) (on cast (end))").contains("twice"));
    }

    /// (on cast spell …) sections, one per spell: one question for them
    /// all, Y's too, then on to the spell's section.
    #[test]
    fn a_section_per_spell() {
        let mut flags = Flags::default();
        let src = r#"(on interact (take-spell))
            (on cast rock (say "smash"))
            (on cast care (say "grow"))
            (on cast else (say "no"))"#;
        let script = compile(src, &mut flags, defs()).unwrap();
        let (_, ask) = script.events[0];
        assert_eq!(script.events[0].0, CAST_EVENT);
        assert_eq!(script.ops[0], Op::Jump(ask));
        let Op::AskCast {
            spells,
            scrolls,
            otherwise: Some(otherwise),
        } = &script.ops[ask]
        else {
            panic!("{:?}", script.ops[ask]);
        };
        assert_eq!(
            (spells.as_slice(), scrolls.as_slice()),
            (&[0, 1][..], &[3][..])
        );
        assert_eq!(script.ops[*otherwise], Op::Say("no".into()));
        let Op::JumpIfPicked {
            item: 1,
            value: true,
            target,
        } = script.ops[ask + 2]
        else {
            panic!("{:?}", script.ops[ask + 2]);
        };
        assert_eq!(script.ops[target], Op::Say("grow".into()));
        let err = |src: &str| compile(src, &mut Flags::default(), defs()).unwrap_err();
        assert!(err("(on cast rock) (on cast rock)").contains("twice"));
        assert!(err("(on cast else)").contains("needs an (on cast spell"));
        assert!(err("(on cast rock) (on cast (end))").contains("both"));
    }

    /// An NPC's (on event name …) sections, each once.
    #[test]
    fn events() {
        let mut flags = Flags::default();
        let src = r#"(on event yum (when (enough-cards) (say "cards"))) (on event yuck)"#;
        let script = compile(src, &mut flags, defs()).unwrap();
        let events: Vec<_> = script
            .events
            .iter()
            .map(|(e, at)| (e.as_str(), *at))
            .collect();
        assert_eq!(events, [("yum", 0), ("yuck", 3)]);
        assert!(matches!(
            script.ops[0],
            Op::JumpIfCards { value: false, .. }
        ));
        let all = compile("(on interact (when (all-cards) (end)))", &mut flags, defs()).unwrap();
        assert!(matches!(
            all.ops[0],
            Op::JumpIfAllCards {
                card: None,
                value: false,
                ..
            }
        ));
        let one = compile(
            "(on interact (when (has-card slime-card) (end)))",
            &mut flags,
            defs(),
        );
        assert!(matches!(
            one.unwrap().ops[0],
            Op::JumpIfAllCards {
                card: Some(_),
                value: false,
                ..
            }
        ));
        let twice = compile("(on event a) (on event a)", &mut flags, defs());
        assert!(twice.unwrap_err().contains("defined twice"));
    }

    /// (break) leaves the loop it's in, going on after it.
    #[test]
    fn break_leaves_a_loop() {
        let src = r#"(on interact
            (loop (say "again") (when done (break)) (set done))
            (say "out"))"#;
        assert_eq!(talk(src, &mut State::default()), ["again", "again", "out"]);
        let mut flags = Flags::default();
        let err = compile("(on interact (break))", &mut flags, defs()).unwrap_err();
        assert!(err.contains("break outside a loop"), "{err}");
    }

    #[test]
    fn if_with_flags() {
        let src = r#"(on interact (if met (say "again") (do (say "hello") (set met))))"#;
        let mut state = State::default();
        assert_eq!(talk(src, &mut state), ["hello"]);
        assert_eq!(talk(src, &mut state), ["again"]);
    }

    /// prop:name is the object's property name, one word, number or
    /// "text"; one that isn't there, or a fragment, fails.
    #[test]
    fn props_are_words() {
        let props = [
            ("own".to_string(), "here:a-dry".to_string()),
            ("other".to_string(), "here:b-dry".to_string()),
            ("n".to_string(), "3".to_string()),
            ("line".to_string(), "\"Hi from {town}\"".to_string()),
            ("both".to_string(), "(set a)".to_string()),
        ];
        let defs = Defs {
            props: &props,
            ..defs()
        };
        let src = "(on interact (set prop:own) (when prop:other (say prop:line)) (wait prop:n))";
        let mut flags = Flags::default();
        let script = compile(src, &mut flags, defs).unwrap();
        assert_eq!(flags.names(), ["here:a-dry", "here:b-dry"]);
        assert!(script.ops.contains(&Op::Say("Hi from Ashby".into())));
        assert!(script.ops.contains(&Op::Wait(3)));
        // A code's branches come after what's run if it's wrong.
        let code = "(on interact (code \"?\" ((up a) (set b)) (else (set c))))";
        let code = compile(code, &mut Flags::default(), defs).unwrap();
        assert_eq!(
            code.ops,
            [
                Op::Code("?".into(), 2),
                Op::Key(vec![3, 4], 4),
                Op::Set(0),
                Op::Jump(6),
                Op::Set(1),
                Op::Jump(6),
                Op::End
            ]
        );
        // Two sounds before the flute's notes: up is its fourth.
        let hum = compile("(on interact (hum (up a down)))", &mut flags, defs).unwrap();
        assert_eq!(
            hum.ops[..4],
            [Op::Sound(5), Op::Wait(30), Op::Sound(6), Op::Wait(30)]
        );
        let err = |src| compile(src, &mut Flags::default(), defs).unwrap_err();
        assert_eq!(
            err("(on interact\n  (set prop:mine))"),
            "line 2:8: prop:mine: no property mine on it"
        );
        assert!(err("(on interact (prop:both))").contains("one word, number or"));
    }

    /// (tomorrow egg) sets a flag of its own, for a night's sleep to turn
    /// into egg.
    #[test]
    fn tomorrow_sets_its_own_flag() {
        let mut flags = Flags::default();
        let script = compile("(on interact (tomorrow egg))", &mut flags, defs()).unwrap();
        let id = flags.id("tomorrow:egg");
        assert_eq!(script.ops[0], Op::Set(id));
        assert_eq!(
            flags.names(),
            ["tomorrow:egg"],
            "egg itself is the build's to add"
        );
    }

    #[test]
    fn and_or_not() {
        let src = r#"(on interact
            (when (and a (not b)) (say "and"))
            (when (or a b) (say "or"))
            (unless (or a b) (say "neither")))"#;
        for (a, b, expected) in [
            (false, false, &["neither"][..]),
            (true, false, &["and", "or"]),
            (false, true, &["or"]),
            (true, true, &["or"]),
        ] {
            let mut state = State {
                flags: vec![a, b],
                ..State::default()
            };
            assert_eq!(talk(src, &mut state), expected, "a = {a}, b = {b}");
        }
    }

    #[test]
    fn items_are_numbered_and_counted() {
        let src = r#"(on interact
            (if (has medipack 2)
              (do (take medipack 2) (say "traded"))
              (do (give potion) (say "have a potion"))))"#;
        let mut state = State::default();
        assert_eq!(talk(src, &mut state), ["have a potion"]);
        assert_eq!(state.items, [1, 0]);
        state.items[1] = 2;
        assert_eq!(talk(src, &mut state), ["traded"]);
        assert_eq!(state.items, [1, 0]);
    }

    #[test]
    fn doors_ask_for_an_item_when_walked_into() {
        let script = compile(
            "(on touch (pick-item potion) (take potion))",
            &mut Flags::default(),
            defs(),
        )
        .unwrap();
        assert_eq!(script.touch, Some(0));
        let only = |items: Vec<u16>| Op::Use {
            items,
            title: None,
            otherwise: None,
            pairs: vec![],
        };
        assert_eq!(script.ops[0], only(vec![0]));
        assert_eq!(
            only(vec![1]).to_rust(),
            "Op::Use { items: &[1], title: None, otherwise: None, pairs: &[] }"
        );
        assert!(err("(on bump (say \"Hi\"))").contains("(on touch …)"));
    }

    #[test]
    fn offering_an_item_branches_on_which() {
        let src = r#"(on interact
            (pick-item potion medipack)
            (if (picked potion) (do (take potion) (say "Yum.")) (warp grod entrance)))"#;
        let mut state = State {
            items: [1, 1],
            ..State::default()
        };
        assert_eq!(talk(src, &mut state), ["Yum."]);
        assert_eq!(state.items, [0, 1]);
        state.picked = 1;
        assert_eq!(talk(src, &mut state), ["warp grod entrance"]);
        assert!(err("(on interact (warp grod))").contains("wrong number of arguments"));
    }

    /// Spells cost MP, gains none; both take AP to learn. Scrolls teach
    /// them, weapons hold scrolls, characters lean to elements.
    #[test]
    fn skills_scrolls_slots_and_affinity() {
        let list = skills(
            r#"(spell fire "Fire" (fire 40) (mp 6) (learn 150) "Burns.")
               (spell heal "Heal" (heal 30) (mp 5) (learn 120) (rank 2) "Heals.")
               (gain life "Life" (max-hp 15) (learn 100) "Tougher.")"#,
        )
        .unwrap();
        // Ranks: normal unless given, 1 to 8, for spells.
        assert_eq!((list[0].rank, list[1].rank), (NORMAL_RANK, 2));
        assert!(skills(r#"(spell x "X" (fire 1) (mp 1) (learn 1) (rank 9) "")"#).is_err());
        assert!(skills(r#"(gain x "X" (attack 1) (learn 1) (rank 2) "")"#).is_err());
        assert_eq!(list[0].kind, SkillKind::Spell(Spell::Fire, 40));
        let tech = skills(r#"(tech cut "Cut" (hit 150) (mp 3) (learn 120) (rank 2) "Swift.")"#);
        let tech = &tech.unwrap()[0];
        assert_eq!(
            (tech.kind, tech.mp, tech.rank),
            (SkillKind::Tech(150, Reach::One), 3, 2)
        );
        assert_eq!(tech.kind.to_rust(), "Kind::Tech(150, Reach::One)");
        // A line or a zone, and how.
        let wide = skills(r#"(tech w "W" (hit 110) (zone spin) (mp 6) (learn 1) "")"#);
        assert_eq!(wide.unwrap()[0].kind, SkillKind::Tech(110, Reach::Spin));
        assert!(skills(r#"(tech w "W" (hit 1) (zone dash) (mp 1) (learn 1) "")"#).is_err());
        assert!(skills(r#"(spell w "W" (fire 1) (line dash) (mp 1) (learn 1) "")"#).is_err());
        // A double: a technique reaching more than one, and a spell.
        let src = r#"(spell f "F" (fire 1) (mp 1) (learn 1) "")
            (tech c "C" (hit 1) (line dash) (mp 1) (learn 1) "")
            (tech q "Q" (hit 1) (mp 1) (learn 1) "")"#;
        let with = |double: &str| skills(&format!("{src} {double}"));
        let doubles = with(r#"(double fc "FC" (of c f) (hit 150) (rank 5) "")"#).unwrap();
        let expected = SkillKind::Double {
            hit: 150,
            tech: 1,
            spell: 0,
        };
        assert_eq!((doubles[3].kind, doubles[3].rank), (expected, 5));
        assert!(with(r#"(double fq "FQ" (of q f) (hit 150) "")"#).is_err());
        assert!(with(r#"(double ff "FF" (of c c) (hit 150) "")"#).is_err());
        assert!(with(r#"(double fx "FX" (of c x) (hit 150) "")"#).is_err());
        // Healing, with (heal n); not the other way round.
        let heal = r#"(spell h "H" (heal 30) (mp 4) (learn 1) "")"#;
        let with_heal = |double: &str| skills(&format!("{src} {heal} {double}"));
        assert!(with_heal(r#"(double ch "CH" (of c h) (heal 130) "")"#).is_ok());
        assert!(with_heal(r#"(double ch "CH" (of c h) (hit 130) "")"#).is_err());
        assert!(with_heal(r#"(double cf "CF" (of c f) (heal 130) "")"#).is_err());
        // Mastering: in its place, or beside it.
        let master = |src: &str| skills(src).map(|list| list[0].master);
        let better =
            master(r#"(tech c "C" (hit 1) (mp 1) (learn 1) (master 4000 (power 150)) "")"#);
        let expected = Master::Better {
            points: 4000,
            power: 150,
            rank: None,
        };
        assert_eq!(better, Ok(Some(expected)));
        let beside =
            master(r#"(spell f "F" (fire 1) (mp 1) (learn 1) (master 9 (zone) (mp 8)) "")"#);
        let expected = Master::Beside {
            points: 9,
            spread: Spread::Zone,
            mp: 8,
            power: 100,
        };
        assert_eq!(beside, Ok(Some(expected)));
        let stronger = master(
            r#"(spell f "F" (fire 1) (mp 1) (learn 1) (master 9 (zone) (mp 8) (power 120)) "")"#,
        );
        assert!(matches!(
            stronger,
            Ok(Some(Master::Beside { power: 120, .. }))
        ));
        let all = master(r#"(spell h "H" (heal 1) (mp 1) (learn 1) (master 9 (all) (mp 8)) "")"#);
        assert!(matches!(
            all,
            Ok(Some(Master::Beside {
                spread: Spread::All,
                ..
            }))
        ));
        // Beside it, a skill of its own right after it.
        let stars =
            skills(r#"(spell f "F" (fire 1) (mp 1) (learn 1) (master 9 (zone) (mp 8)) "")"#);
        let star = &stars.unwrap()[1];
        assert_eq!(
            (star.id.as_str(), star.name.as_str(), star.mp),
            ("f*", "F", 8)
        );
        assert_eq!(
            star.kind,
            SkillKind::Star {
                of: 0,
                spread: Spread::Zone,
                power: 100,
            }
        );
        for wrong in [
            r#"(spell h "H" (heal 1) (mp 1) (learn 1) (master 9 (zone) (mp 8)) "")"#,
            r#"(tech c "C" (hit 1) (mp 1) (learn 1) (master 9 (line) (mp 8)) "")"#,
            r#"(spell f "F" (fire 1) (mp 1) (learn 1) (master 9 (zone)) "")"#,
            r#"(spell f "F" (fire 1) (mp 1) (learn 1) (master 9 (power 150) (mp 8)) "")"#,
            r#"(spell f "F" (fire 1) (mp 1) (learn 1) (master 9) "")"#,
            r#"(gain g "G" (attack 1) (learn 1) (master 9 (power 150)) "")"#,
        ] {
            assert!(master(wrong).is_err(), "{wrong}");
        }
        assert_eq!((list[0].mp, list[0].learn), (6, 150));
        assert_eq!(list[1].kind, SkillKind::Heal(30));
        assert_eq!(list[2].kind, SkillKind::Gain(Growth::MaxHp, 15));
        assert_eq!(list[2].kind.to_rust(), "Kind::Gain(Growth::MaxHp, 15)");
        assert!(skills(r#"(gain x "X" (luck 1) (learn 1) "")"#).is_err());
        assert!(skills(r#"(spell x "X" (fire 1) (learn 1) "")"#).is_err());
        let scroll = items(r#"(item p "Power Scroll" "s.png" scroll "" (teaches power))"#).unwrap();
        assert_eq!(
            (scroll[0].effect.clone(), scroll[0].teaches.as_deref()),
            (Effect::Scroll, Some("power"))
        );
        assert!(
            items(r#"(item p "P" "s.png" scroll "")"#).is_err(),
            "teaches nothing"
        );
        assert!(
            items(r#"(item p "P" "s.png" scroll "" (teaches x) (price 5))"#).is_err(),
            "sold"
        );
        let qube = items(r#"(item q "Star Qube" "q.png" (blast 999) "")"#).unwrap();
        assert_eq!(qube[0].effect, Effect::Blast(999));
        let staff = items(r#"(item b "Bo Staff" "b.png" (weapon (attack 2) (slots 2)) "")"#);
        assert_eq!(staff.unwrap()[0].slots, 2);
        assert!(items(r#"(item b "B" "b.png" (armor (defense 2) (slots 1)) "")"#).is_err());
        let hero = characters(
            r#"(character h "H" "Boy" (hp 1 1) (mp 0 0) (speed 1) (affinity (fire 10) (ice -10)))"#,
        )
        .unwrap();
        assert_eq!(hero[0].affinity, [10, -10, 0, 0, 0]);
        let healer = characters(
            r#"(character h "H" "Boy" (hp 1 1) (mp 0 0) (speed 1) (affinity (leaf 20)))"#,
        );
        assert_eq!(healer.unwrap()[0].affinity, [0, 0, 0, 0, 20]);
    }

    #[test]
    fn cards_and_giving_them() {
        let all = cards(CARDS).unwrap();
        assert_eq!(all[0].arrows, 0b0001_0100, "e and s");
        assert_eq!((all[1].strength, all[1].arrows.count_ones()), (6, 6));
        assert_eq!(all[0].becomes, ["potion", "potion"]);
        let cards = |src: &str| cards(&format!("(row r (scales 1) {src})"));
        let err = |src: &str| cards(&format!("{src} (becomes a b))")).unwrap_err();
        assert!(err(r#"(card a "A" "S" (strength 16) (arrows n) "x""#).contains("0..=15"));
        assert!(err(r#"(card a "A" "S" (strength 0) (arrows n) "x""#).contains("strength 0"));
        assert!(err(r#"(card a "A" "S" (strength 3) (arrows up) "x""#).contains("isn't an arrow"));
        assert!(err(r#"(card a "A" "S" (strength 3) (arrows) "x""#).contains("needs an arrow"));
        let blocker = r#"(card a "A" "S" (strength 0) (arrows) "x" (becomes a b))"#;
        let blocker = cards(blocker).unwrap();
        assert_eq!((blocker[0].strength, blocker[0].arrows), (0, 0));
        assert!(!all[0].unique && all[1].unique);
        let one = r#"(card a "A" "S" (strength 3) (arrows n) "x" (becomes a b) unique)"#;
        assert!(cards(one).unwrap()[0].unique);
        assert!(err(r#"(card a "A" "S" (strength 3) (arrows n) "x" rare"#).contains("unique"));
        // Two items, always.
        let no_items = cards(r#"(card a "A" "S" (strength 3) (arrows n) "x")"#);
        assert!(no_items.unwrap_err().contains("becomes"));
        assert!(
            err(r#"(card a "A" "S" (strength 3) (arrows n) "x" (becomes a)"#).contains("becomes")
        );
        let script = compile(
            "(on interact (give rin-card (slime-card 2) potion))",
            &mut Flags::default(),
            defs(),
        )
        .unwrap();
        assert_eq!(
            &script.ops[..3],
            &[Op::Give(0, 1), Op::GiveCard(1, 1), Op::GiveCard(0, 2)]
        );
        let slime = monsters_of(
            r#"(monster s "S" "Slime" (hp 5) (speed 3) (on dead (drop slime-card 5)))"#,
        );
        let ops = &slime.unwrap()[0].script.ops;
        assert!(ops.contains(&Op::DropCard { card: 0, chance: 5 }));
    }

    /// Five cards a row, but the last.
    #[test]
    fn cards_in_rows() {
        let row = |id: &str, from: usize, n: usize| {
            let card =
                |i| format!(r#"(card c{i} "C" "S" (strength 1) (arrows n) "x" (becomes a b))"#);
            let all: String = (from..from + n).map(card).collect();
            format!("(row {id} (scales {}) {all})", 10 + n)
        };
        let two = cards(&(row("one", 0, 5) + &row("two", 5, 2))).unwrap();
        assert_eq!((two.len(), &two[4].row[..], two[4].scales), (7, "one", 15));
        assert_eq!((&two[5].row[..], two[5].scales), ("two", 12));
        let err = |src: String| cards(&src).unwrap_err();
        assert!(err(row("one", 0, 4) + &row("two", 5, 5)).contains("has 4 cards"));
        assert!(err(row("one", 0, 6)).contains("has 6 cards"));
        assert!(err(row("one", 0, 5) + &row("one", 5, 5)).contains("row one twice"));
        assert!(err(row("one", 0, 5) + &row("two", 4, 5)).contains("c4 defined twice"));
        assert!(err(row("one", 0, 5) + "(card a)").contains("expected (row"));
    }

    /// `(each-row …)` is as if written out for each row, in scripts and
    /// tests alike; what it fills in isn't to be used outside it.
    #[test]
    fn each_row_written_out() {
        let ops = |src: &str| compile(src, &mut Flags::default(), defs());
        let each = ops(
            r#"(on interact (each-row (when (and (has-card {cards}) (not got-{row}))
                 (set got-{row}) (say "{scales} it is.") (give (potion {scales})))))"#,
        );
        let by_hand = ops(
            r#"(on interact (when (and (and (has-card slime-card) (has-card rin-card)) (not got-few))
                 (set got-few) (say "14 it is.") (give (potion 14))))"#,
        );
        assert_eq!(each.unwrap().ops, by_hand.unwrap().ops);
        let outside = ops("(on interact (set got-{row}))").unwrap_err();
        assert!(outside.contains("only in (each-row"), "{outside}");
        let src = r#"(test "t" (each-row (give {cards}) (expect got-{row})))"#;
        assert!(tests(src, None, Defs::default()).is_err(), "no cards");
        let test = &tests(src, None, defs()).unwrap()[0];
        assert_eq!(test.steps.len(), 2);
        test.compile(&mut Flags::default(), defs()).unwrap();
    }

    #[test]
    fn playing_cards() {
        let script = compile(
            "(on interact (cards mira (deck slime-card rin-card slime-card) (skill 2) friendly open))",
            &mut Flags::default(),
            defs(),
        )
        .unwrap();
        let game = Op::Cards {
            who: "mira".into(),
            deck: vec![0, 1, 0],
            skill: (2, 2),
            rules: Rules {
                friendly: true,
                open: true,
                sudden_death: false,
            },
        };
        assert_eq!(script.ops[0], game);
        assert_eq!(
            game.to_rust(),
            r#"Op::Cards { who: "mira", deck: &[0, 1, 0], skill: (2, 2), rules: Rules { friendly: true, open: true, sudden_death: false } }"#
        );
        let script = compile(
            "(on interact (cards ben (deck slime-card) sudden-death))",
            &mut Flags::default(),
            defs(),
        );
        assert!(matches!(
            &script.unwrap().ops[0],
            Op::Cards {
                skill: (0, 0),
                rules: Rules {
                    friendly: false,
                    open: false,
                    sudden_death: true
                },
                ..
            }
        ));
        assert!(err("(on interact (cards ben (skill 1)))").contains("needs a (deck"));
        assert!(err("(on interact (cards ben (deck potion)))").contains("unknown card"));
        assert!(err("(on interact (cards ben (deck slime-card) (skill 4)))").contains("0..=3"));
        // Won, lost, or neither: backed out, or a draw.
        let src = r#"(on interact
            (cards ben (deck slime-card))
            (if (won) (say "Well played.") (if (lost) (say "Mine now.") (say "Another time."))))"#;
        for (won, lost, said) in [
            (true, false, "Well played."),
            (false, true, "Mine now."),
            (false, false, "Another time."),
        ] {
            let mut state = State {
                won,
                lost,
                ..State::default()
            };
            assert_eq!(talk(src, &mut state), ["cards ben", said]);
        }
    }

    #[test]
    fn allowance_once_and_waking_up() {
        let src = r#"(on interact (unless paid (set paid) (give-money 200)) (say "Be good."))"#;
        let mut state = State::default();
        assert_eq!(talk(src, &mut state), ["200 gold", "Be good."]);
        assert_eq!(talk(src, &mut state), ["Be good."]);
        let script = compile("(on start (wake))", &mut Flags::default(), defs()).unwrap();
        assert_eq!(script.ops[0], Op::Wake);
        assert!(err("(on interact (give gold))").contains("unknown item gold"));
    }

    /// (take-items …) is (pick-item …) taking what's picked first.
    #[test]
    fn taking_an_item_runs_its_branch() {
        let src = r#"(on interact (take-items (potion (say "Yum.")) (medipack (say "Ouch."))))"#;
        let mut state = State {
            items: [1, 1],
            ..State::default()
        };
        assert_eq!(talk(src, &mut state), ["Yum."]);
        assert_eq!(state.items, [0, 1]);
    }

    #[test]
    fn offering_an_item_runs_its_branch() {
        let src = r#"(on interact
            (pick-item (potion (take potion) (say "Yum.")) (medipack (say "Ouch.")))
            (say "Bye."))"#;
        let mut state = State {
            items: [1, 1],
            ..State::default()
        };
        assert_eq!(talk(src, &mut state), ["Yum.", "Bye."]);
        assert_eq!(state.items, [0, 1]);
        state.picked = 1;
        assert_eq!(talk(src, &mut state), ["Ouch.", "Bye."]);
        // Nothing picked: the talk stops.
        state.picked = 2;
        assert_eq!(talk(src, &mut state), Vec::<String>::new());
        assert!(err("(on interact (pick-item (potion) medipack))").contains("expected a name"));
        assert!(err("(on interact (pick-item ()))").contains("expected (item commands…)"));
    }

    /// A title instead of "Use what?", and `food` for anything edible: what
    /// heals or revives, not keys.
    #[test]
    fn offering_food_by_another_name() {
        let src = r#"(on interact (pick-item "Give what?" (food (say "Yum."))) (say "Bye."))"#;
        let script = compile(src, &mut Flags::default(), defs()).unwrap();
        let title = Some("Give what?".to_string());
        assert_eq!(
            script.ops[0],
            Op::Use {
                items: vec![0, 1],
                title,
                otherwise: None,
                pairs: vec![]
            }
        );
        for (picked, said) in [
            (0, vec!["Yum.", "Bye."]),
            (1, vec!["Yum.", "Bye."]),
            (2, vec![]),
        ] {
            let mut state = State {
                items: [1, 1],
                picked,
                ..State::default()
            };
            assert_eq!(talk(src, &mut state), said, "picked {picked}");
        }
        let script = compile(
            "(on interact (pick-item food))",
            &mut Flags::default(),
            defs(),
        )
        .unwrap();
        assert_eq!(
            script.ops[0],
            Op::Use {
                items: vec![0, 1],
                title: None,
                otherwise: None,
                pairs: vec![]
            }
        );
        assert!(err(r#"(on interact (pick-item "Give what?"))"#).contains("takes 1 to"));
        assert!(err(r#"(on interact (pick-item (else (say "No?"))))"#).contains("needs an item"));
        // A pair: either item first, then the other; one alone, at once.
        let src = r#"(on interact
            (pick-item ((potion medipack) (say "Mixed.")) (key (say "Locked.")) (else (say "None?")))
            (say "Bye."))"#;
        for (picks, said) in [
            (vec![0, 1], vec!["Mixed.", "Bye."]),
            (vec![1, 0], vec!["Mixed.", "Bye."]),
            (vec![2], vec!["Locked.", "Bye."]),
            (vec![0, 9], vec!["None?", "Bye."]),
        ] {
            let mut state = State {
                items: [1, 1],
                picks: picks.clone(),
                ..State::default()
            };
            assert_eq!(talk(src, &mut state), said, "picked {picks:?}");
        }
        let script = compile(src, &mut Flags::default(), defs()).unwrap();
        assert!(matches!(&script.ops[0], Op::Use { items, pairs, .. }
            if *items == [2, 0, 1] && *pairs == [(0, 1)]));
        let use_err = |branches: &str| err(&format!("(on interact (pick-item {branches}))"));
        assert!(use_err("((potion potion) (say \"x\"))").contains("two different items"));
        assert!(use_err("((potion) (say \"x\"))").contains("a pair is two items"));
        assert!(use_err("((potion key)) ((key potion))").contains("a pair twice"));
        assert!(use_err("((potion key)) (key)").contains("key is both alone and in a pair"));
        // Nothing picked runs (else …) instead of stopping.
        let src = r#"(on interact (pick-item (potion (say "Thanks.")) (else (say "None?"))) (say "Bye."))"#;
        for (picked, said) in [(0, vec!["Thanks.", "Bye."]), (2, vec!["None?", "Bye."])] {
            let mut state = State {
                items: [1, 1],
                picked,
                ..State::default()
            };
            assert_eq!(talk(src, &mut state), said, "picked {picked}");
        }
    }

    #[test]
    fn fights_one_of_and_taking_what_was_picked() {
        let src = r#"(on interact
            (pick-item potion medipack)
            (take picked)
            (fight sensei slime)
            (if (won) (say "You win.") (one-of (say "Ha!") (say "Weak!"))))"#;
        let mut state = State {
            items: [1, 1],
            picked: 1,
            won: true,
            ..State::default()
        };
        assert_eq!(talk(src, &mut state), ["fight sensei", "You win."]);
        assert_eq!(state.items, [1, 0]);
        (state.won, state.one_of, state.items) = (false, 1, [1, 1]);
        assert_eq!(talk(src, &mut state), ["fight sensei", "Weak!"]);
        assert_eq!(
            err("(on interact (fight sensei dragon))"),
            "line 1:28: unknown monster dragon"
        );
        assert!(err("(include \"x.lisp\")").contains("expected (include"));
    }

    #[test]
    fn include_brings_in_a_files_sections() {
        let dir = std::env::temp_dir().join(format!("script-include-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("talk.lisp"), r#"(on interact (say "Hi"))"#).unwrap();
        let defs = Defs {
            dir: Some(&dir),
            ..defs()
        };
        let src = r#"(on start (wait 1)) (include "talk.lisp")"#;
        let script = compile(src, &mut Flags::default(), defs).unwrap();
        assert!(script.start.is_some() && script.talk.is_some());
        let twice = r#"(include "talk.lisp") (include "talk.lisp")"#;
        assert!(compile(twice, &mut Flags::default(), defs).is_err());
        std::fs::remove_dir_all(dir).unwrap();
    }

    /// A scene's commands: running, a pose of the NPC's own, the camera on
    /// someone and back, music and the map's own again, an event for the
    /// others, a fight to the death.
    #[test]
    fn scene_commands() {
        let src = "(on start (run left 3) (stance down) (stance stand) (camera girl) \
                   (camera party) (music \"28 - Tension\") (music) (trigger chase) \
                   (fight villain slime deadly) (fight villain slime))";
        let ops = compile(src, &mut Flags::default(), defs()).unwrap().ops;
        let fight = |deadly| Op::Fight {
            npc: "villain".into(),
            monster: 0,
            deadly,
        };
        assert_eq!(
            ops[..10],
            [
                Op::Run(Dir::Left, 3),
                Op::Stance(Some(Pose::Down)),
                Op::Stance(None),
                Op::Camera(Some("girl".into())),
                Op::Camera(None),
                Op::Music(Some("28 - Tension".into())),
                Op::Music(None),
                Op::Trigger("chase".into()),
                fight(true),
                fight(false),
            ]
        );
        assert_eq!(
            Op::Stance(Some(Pose::Attack)).to_rust(),
            "Op::Stance(Some(Pose::Attack))"
        );
        assert_eq!(Op::Camera(None).to_rust(), "Op::Camera(None)");
        // The party stood for a scene.
        let ops = compile(
            "(on start (spread) (turn-to rin))",
            &mut Flags::default(),
            defs(),
        )
        .unwrap()
        .ops;
        assert_eq!(ops[..2], [Op::Spread, Op::TurnTo(1)]);
        assert!(err("(on start (stance sit))").contains("stand, attack, down or cheer"));
        assert!(err("(on start (fight villain slime softly))").contains("deadly"));
    }

    /// The snake's shop sells for Scales, at its own prices, anything;
    /// cards go for Scales; the party strikes poses.
    #[test]
    fn scales_cards_and_poses() {
        let src = "(on interact (pose attack) (give-cards) (shop-scales (medipack 8) (key 40)) (pose stand))";
        let script = compile(src, &mut Flags::default(), defs()).unwrap();
        assert!(script.ops.contains(&Op::ScaleShop(vec![(1, 8), (2, 40)])));
        assert!(script.ops.contains(&Op::GiveCards));
        assert!(script.ops.contains(&Op::Pose(Some(Pose::Attack))));
        assert_eq!(Op::Pose(None).to_rust(), "Op::Pose(None)");
        assert_eq!(
            Op::ScaleShop(vec![(1, 8)]).to_rust(),
            "Op::ScaleShop(&[(1, 8)])"
        );
        assert!(err("(on interact (shop-scales medipack))").contains("(item price)"));
        assert!(err("(on interact (shop-scales (band 1)))").contains("no shop sells"));
        assert!(err("(on interact (pose dance))").contains("stand, attack or cheer"));
    }

    /// The Refiner: bad gear picked from the bag splits into its scrolls;
    /// good gear isn't offered.
    #[test]
    fn refining_bad_gear() {
        let more = r#"(item leak-scroll "Leak Scroll" "Scroll/Scroll.png" scroll "Damp."
                (bad (leak 3)) (purifies fury-scroll))
            (item bad-band "Bad Band" "Gear/Ring.png" (accessory (burned fury-scroll leak-scroll)) "Ugh.")"#;
        let items = Box::leak(
            items(&format!("{ITEMS} {more}"))
                .unwrap()
                .into_boxed_slice(),
        );
        let defs = Defs { items, ..defs() };
        let src = r#"(on interact (refine (else (say "Nothing odd."))) (say "Done."))"#;
        let ops = compile(src, &mut Flags::default(), defs).unwrap().ops;
        let (fury, leak, bad) = (4, 6, 7);
        assert!(
            ops.iter()
                .any(|op| matches!(op, Op::Use { items, title: Some(t), .. }
            if items == &[bad] && t == "Refine what?"))
        );
        for op in [Op::Take(bad, 1), Op::Give(fury, 1), Op::Give(leak, 1)] {
            assert!(ops.contains(&op), "{op:?} in {ops:?}");
        }
    }

    /// A shop sells items at their prices, or (item price) at its own,
    /// even one with none.
    #[test]
    fn shops_sell_priced_items() {
        let script = compile("(on interact (shop potion))", &mut Flags::default(), defs()).unwrap();
        assert!(script.ops.contains(&Op::Shop(vec![(0, 30)])));
        let src = "(on interact (shop (potion 1) (medipack 5) potion))";
        let script = compile(src, &mut Flags::default(), defs()).unwrap();
        assert!(
            script
                .ops
                .contains(&Op::Shop(vec![(0, 1), (1, 5), (0, 30)]))
        );
        assert!(err("(on interact (shop (medipack)))").contains("(item price)"));
        assert!(err("(on interact (refine))").contains("needs bad gear"));
        assert!(err("(on interact (shop band))").contains("no shop sells"));
        assert!(err("(on interact (shop (band 5)))").contains("no shop sells"));
        assert!(err("(on interact (shop (medipack 0)))").contains("1..=9999"));
        assert_eq!(
            Op::Shop(vec![(0, 30), (3, 1)]).to_rust(),
            "Op::Shop(&[(0, 30), (3, 1)])"
        );
        assert_eq!(
            err("(on interact (shop medipack))"),
            "line 1:20: medipack has no (price n) in items.lisp: give it one, (medipack price)"
        );
        let items = items(ITEMS).unwrap();
        assert_eq!((items[0].price, items[1].price), (Some(30), None));
        assert_eq!(items[0].most, 99);
        let many = super::items(r#"(item s "S" "s.png" key "" (most 250))"#);
        assert_eq!(many.unwrap()[0].most, 250);
        assert!(super::items(r#"(item x "X" "x.png" key "" (cost 3))"#).is_err());
    }

    #[test]
    fn item_list() {
        let items = items(ITEMS).unwrap();
        assert_eq!(items[1].effect, Effect::HealFull);
        let all = super::items(r#"(item tea "Tea" "t.png" (heal-all 20) "Warm.")"#).unwrap();
        assert_eq!(all[0].effect.to_rust(), "Effect::HealAll(20)");
        let up = super::items(r#"(item herb "Herb" "h.png" (revive 30) "Wakes.")"#).unwrap();
        assert_eq!(up[0].effect.to_rust(), "Effect::Revive(30)");
        assert_eq!(items[0].effect.to_rust(), "Effect::Heal(30)");
        assert!(
            super::items(r#"(item x "X" "x.png" (fly) "")"#)
                .unwrap_err()
                .starts_with("line 1:21: expected (heal hp), (heal full), (heal-all hp)")
        );
        let bomb = super::items(r#"(item bomb "Bomb" "b.png" flee "Poof.")"#).unwrap();
        assert_eq!(bomb[0].effect.to_rust(), "Effect::Flee");
        let scroll = super::items(r#"(item s "Scroll" "s.png" (thunder 50) "Zap.")"#).unwrap();
        assert_eq!(scroll[0].effect, Effect::Spell(Spell::Thunder, 50));
        assert_eq!(
            scroll[0].effect.to_rust(),
            "Effect::Spell(Spell::Thunder, 50)"
        );
        let katana = &super::items(
            r#"(item katana "Katana" "k.png" (weapon (attack 4)) "Sharp.")
               (item boots "Boots" "b.png" (accessory (speed 2)) "Fast.")"#,
        )
        .unwrap();
        assert_eq!(
            katana[0].effect,
            Effect::Equip(Slot::Weapon, Stat::Attack, 4)
        );
        assert_eq!(
            katana[1].effect.to_rust(),
            "Effect::Equip(Slot::Accessory, Stat::Speed, 2)"
        );
        // Luck from an accessory only.
        assert!(super::items(r#"(item x "X" "x.png" (armor (luck 2)) "")"#).is_err());
        let lucky = super::items(r#"(item x "X" "x.png" (accessory (luck 2)) "")"#).unwrap();
        assert_eq!(
            lucky[0].effect.to_rust(),
            "Effect::Equip(Slot::Accessory, Stat::Luck, 2)"
        );
        let also = super::items(r#"(item x "X" "x.png" (accessory (speed 1) (luck 3)) "")"#);
        assert_eq!(also.unwrap()[0].also, Some((Stat::Luck, 3)));
        let sharp = super::items(r#"(item k "K" "k.png" (weapon (attack 4) (critical 15)) "")"#);
        assert_eq!(sharp.unwrap()[0].critical, 15);
        let deadly = super::items(r#"(item k "K" "k.png" (weapon (attack 4) (kill 5)) "")"#);
        assert_eq!(deadly.unwrap()[0].kill, 5);
        let charm = super::items(r#"(item c "C" "c.png" (accessory (defense 2) (counter 25)) "")"#);
        assert_eq!(charm.unwrap()[0].counter, 25);
        let heavy = super::items(r#"(item m "M" "m.png" (armor (defense 4) (speed -1)) "")"#);
        assert_eq!(heavy.unwrap()[0].also, Some((Stat::Speed, -1)));
        // Not the stat it raises, nor two more.
        assert!(
            super::items(r#"(item m "M" "m.png" (armor (defense 4) (defense -1)) "")"#).is_err()
        );
        let two = r#"(item m "M" "m.png" (armor (defense 4) (speed -1) (attack 1)) "")"#;
        assert!(super::items(two).is_err());
        assert!(
            super::items(r#"(item r "R" "r.png" (armor (defense 2) (critical 5)) "")"#).is_err()
        );
    }

    /// Bait, for any fish or big ones; a rod, an accessory with a slot for
    /// it, that only one character wears.
    #[test]
    fn bait_and_rods() {
        let items = super::items(
            r#"(item worms "Worms" "w.png" (heal 1) "Wriggly." (bait))
               (item shrimp "Shrimp" "s.png" (heal 12) "Fresh." (bait big))
               (item rod "Rod" "r.png" (accessory (bait) (only hiro)) "Long.")"#,
        )
        .unwrap();
        assert_eq!(
            (items[0].bait, items[1].bait),
            (Some(Bait::Any), Some(Bait::Big))
        );
        assert!(items[2].rod && items[2].slots == 1 && items[2].bait.is_none());
        assert_eq!(items[2].only, Some(Only::One("hiro".into())));
        assert!(super::items(r#"(item w "W" "w.png" key "" (bait small))"#).is_err());
        let both = r#"(item r "R" "r.png" (accessory (bait) (catches)) "")"#;
        assert!(super::items(both).is_err(), "two slots");
    }

    /// Gear for one, for girls or for boys: whom it fits.
    #[test]
    fn whom_gear_fits() {
        let party = super::characters(
            r#"(character a "A" "a" (hp 1 1) (mp 0 0) (speed 1) (girl))
               (character b "B" "b" (hp 1 1) (mp 0 0) (speed 1) (boy))
               (character c "C" "c" (hp 1 1) (mp 0 0) (speed 1))"#,
        )
        .unwrap();
        let fits = |only: &str| {
            let item = format!(r#"(item i "I" "i.png" (armor (defense 1) (only {only})) "")"#);
            let only = super::items(&item).unwrap()[0].only.clone().unwrap();
            party.iter().map(|c| only.fits(c)).collect::<Vec<_>>()
        };
        assert_eq!(fits("girls"), [true, false, false]);
        assert_eq!(fits("boys"), [false, true, false]);
        assert_eq!(fits("c"), [false, false, true]);
    }

    #[test]
    fn sections_and_movement() {
        let script = compile(
            "(on start (loop (walk left 2) (wait 60)))",
            &mut Flags::default(),
            Defs::default(),
        )
        .unwrap();
        assert_eq!(script.start, Some(0));
        assert_eq!(script.talk, None);
        assert_eq!(
            script.ops,
            [Op::Walk(Dir::Left, 2), Op::Wait(60), Op::Jump(0), Op::End]
        );
        assert_eq!(script.ops[0].to_rust(), "Op::Walk(Dir::Left, 2)");
    }

    #[test]
    fn errors() {
        assert_eq!(
            err("(on interact\n (twirl))"),
            "line 2:2: unknown command twirl"
        );
        assert_eq!(
            err("(on interact (walk sideways))"),
            "line 1:20: expected up, down, left or right"
        );
        assert_eq!(
            err("(say \"hi\")"),
            "line 1:1: expected (on start …), (on interact …), (on touch …), (on cast spell …), (on event name …) or (include \"file\")"
        );
        assert_eq!(
            err("(on interact (wait))"),
            "line 1:14: wrong number of arguments for wait"
        );
        assert_eq!(
            err("(on interact (give porion))"),
            "line 1:20: unknown item porion (items: potion, medipack, key, rock-scroll, fury-scroll, band)"
        );
    }
}
