//! What a script compiles to: its commands, [`Op`], and what they're made
//! of.

use crate::skills::Spell;

/// A way to go or face.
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

/// A script's command, one of a list that jumps go about in.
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

/// Whom a monster's action is at, instead of as usual: the last of the
/// party to attack it, the last to give it an item, or anyone.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Aim {
    Last,
    Giver,
    Random,
}

impl Aim {
    pub(crate) fn named(name: &str) -> Option<Aim> {
        match name {
            "last" => Some(Aim::Last),
            "giver" => Some(Aim::Giver),
            "random" => Some(Aim::Random),
            _ => None,
        }
    }
}

/// A pose the party can strike on the map; the names match the game's
/// `battle::Pose`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Pose {
    Attack,
    Down,
    Cheer,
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

/// What `(tomorrow flag)` sets instead, `flag` with this before it; a
/// night's sleep sets `flag` then.
pub const TOMORROW: &str = "tomorrow:";

/// A flag starting with this is cleared when a map is entered: it lasts
/// only while the player stays on the map, like ice that thaws.
pub const HERE: &str = "here:";

/// Most choices a question has, as many as the game's text box shows.
pub const MAX_CHOICES: usize = 4;

/// The most lines `(page …)` shows: what fits in the game's big window
/// (`PAGE_LINES` in its `dialogue.rs`).
pub const PAGE_LINES: usize = 9;

/// The longest of them, on its 120-pixel screen.
pub const PAGE_COLUMNS: usize = 18;
