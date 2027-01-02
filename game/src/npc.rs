//! NPCs, and the world their scripts see. Every NPC runs its script a
//! little each tick, so scripts never stop the game: see `npc/script.rs`.

mod garden;
mod script;

pub use garden::*;
use script::{DANCE_TURN, Thread, Wait, turned};
pub use script::{SIGNAL_TICKS, shown_key};

pub use defs::{Aim, Idle, Num, Offered, Op, Property, Thing};
use defs::{DiceLevel, MAX_CHOICES, MAX_WARES};

use embedded_graphics::{prelude::*, primitives::Rectangle};

use crate::{
    actor::{Actor, Dir, SUBPX, Sprite, overlaps},
    assets::{
        CARD_CASE, CARD_ICON, CHATTER, EMOTES, ITEMS, NOTE_SFX, SCRIPT_WARPS, SFX_ALL, SPROUT, Sfx,
        Sheet, WEEDS, Warp,
    },
    battle::Pose,
    cards::Card,
    choosing::Choosing,
    dialogue::Dialogue,
    duel::Rules,
    items::{self, Others, Party, Poses, SLOTS, Stats},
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

/// Ticks the screen stays white after `(flash)`.
pub const FLASH_TICKS: u8 = 6;
/// Whether someone in `party` knows `spell` or a scroll of it is in the bag.
pub fn can_cast(party: &Party, inventory: &[u8], spell: usize) -> bool {
    // Steal's isn't used up for a try.
    let used = skills::def(spell).kind != skills::Kind::Steal;
    let scroll = |i: usize| inventory[i] > 0 && skills::taught(i) == Some(spell);
    let scroll = used && (0..inventory.len()).any(scroll);
    scroll || party.iter().any(|s| s.cheapest(spell).is_some())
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
    /// Waiting for it to start and end; losing a `deadly` one is the end;
    /// `one` of the party is picked for it first; after one for `practice`
    /// they're as they were.
    Asking {
        npc: &'static str,
        monster: u16,
        deadly: bool,
        one: bool,
        practice: bool,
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
    /// A game of liar's dice, waiting for it to start and end.
    Dice {
        levels: &'static [DiceLevel],
        each: u8,
        lesson: bool,
        /// Against whom, by their place on the map.
        who: usize,
    },
    /// Whether the party won (`Some(true)`) or lost: neither if it ran
    /// away, backed out of cards or drew.
    Fought(Option<bool>),
}

/// How much dearer, in a hundred, what someone sells is to those they caught
/// stealing.
pub const WARY: i8 = 25;

/// What a shop sells, and for how much each.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Wares {
    list: [(u16, u16); MAX_WARES],
    len: u8,
}

impl Wares {
    /// These.
    pub fn new(wares: &[(u16, u16)]) -> Self {
        let mut all = Self {
            list: [(0, 0); MAX_WARES],
            len: 0,
        };
        wares.iter().for_each(|&ware| all.push(ware));
        all
    }

    fn push(&mut self, ware: (u16, u16)) {
        if let Some(place) = self.list.get_mut(usize::from(self.len)) {
            *place = ware;
            self.len += 1;
        }
    }

    /// These with `some` of those in `of` besides, by `seed`: the same for the
    /// same one, in the order they're in there.
    pub fn with_some(mut self, some: u8, of: &[(u16, u16)], mut seed: u32) -> Self {
        let mut left = u32::from(some);
        for (n, &ware) in of.iter().enumerate() {
            // As likely as there are places left for what's left.
            if roll(&mut seed) % ((of.len() - n) as u32) < left {
                self.push(ware);
                left -= 1;
            }
        }
        self
    }
}

/// A shop a script opened: what it sells and at what prices, for gold or
/// for Scales, and how many in a hundred off, or on top below 0; or a forge.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Shop {
    Gold(Wares, i8),
    Scales(Wares, i8),
    /// Weapons forged from others and cards, for gold besides.
    Forge(&'static [(u16, u16)]),
    /// The cookbook: the dishes in it, made of what's in the bag, if there's
    /// a fire.
    Book(Dishes, bool),
}

/// Some of `ITEMS`' dishes: those in the cookbook.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Dishes(u64);

impl Dishes {
    /// All there are, in the bag's order.
    pub fn all() -> impl Iterator<Item = (usize, crate::items::Dish)> + Clone {
        let items = ITEMS.iter().enumerate();
        items.filter_map(|(item, def)| Some((item, def.cooked?)))
    }

    /// Those that have been cooked.
    pub fn cooked(flags: &[bool]) -> Self {
        let cooked = |n: &(usize, (usize, crate::items::Dish))| flags[usize::from(n.1.1.flag)];
        let all = Self::all().enumerate().filter(cooked);
        Self(all.fold(0, |some, (n, _)| some | 1 << n))
    }

    /// Those in it.
    pub fn iter(self) -> impl Iterator<Item = usize> + Clone {
        let all = Self::all().enumerate();
        all.filter_map(move |(n, (item, _))| (self.0 & 1 << n != 0).then_some(item))
    }
}

impl Shop {
    /// Item `n` of what's listed.
    pub fn row(&self, n: usize) -> Option<usize> {
        match self {
            Shop::Book(dishes, _) => dishes.iter().nth(n),
            _ => self.wares().get(n).map(|&(item, _)| item.into()),
        }
    }

    /// How many it lists.
    pub fn rows(&self) -> usize {
        match self {
            Shop::Book(dishes, _) => dishes.iter().count(),
            _ => self.wares().len(),
        }
    }

    /// Its wares and their prices, with nothing off; a dish has none.
    pub fn wares(&self) -> &[(u16, u16)] {
        match self {
            Shop::Book(..) => &[],
            Shop::Gold(wares, _) | Shop::Scales(wares, _) => &wares.list[..wares.len.into()],
            Shop::Forge(wares) => wares,
        }
    }

    /// What it asks for `item`, if it sells any: with what's off, rounded
    /// up; for gold, no less than shops give for one.
    pub fn asks(self, item: usize) -> Option<u16> {
        let mut wares = self.wares().iter();
        let &(_, price) = wares.find(|&&(ware, _)| usize::from(ware) == item)?;
        let (off, least) = match self {
            Shop::Gold(_, off) => (off, ITEMS[item].sell_price().unwrap_or(1)),
            Shop::Scales(_, off) => (off, 1),
            Shop::Forge(_) | Shop::Book(..) => (0, 0),
        };
        let left = (100 - i32::from(off)).max(0) as u32;
        let asks = (u32::from(price) * left).div_ceil(100) as u16;
        // One that gives less for it than others to begin with still does.
        Some(asks.max(least.min(price)))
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
    /// Waiting for the player to pick a weapon to have forged, at these
    /// prices, see [`Op::Forge`].
    Forging(&'static [(u16, u16)]),
    /// Waiting for the player to cook from the cookbook, and close it.
    Cooking,
    /// Waiting for the player to teach a monster, see [`Op::TeachMonsters`]:
    /// then `Picked`, the scroll it took.
    Teaching,
    /// Waiting for this one of the party to steal from someone, see
    /// [`Op::Steals`].
    Stealing(&'static defs::Pockets, usize),
    /// Whether they stole something, or were caught at it; neither, if they
    /// didn't try.
    Stolen(Option<bool>),
    /// This weapon's to be forged, with this card of the player's.
    Smithing(u16, Card),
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

/// An NPC as placed in Tiled.
pub struct NpcDef {
    /// Name in Tiled: how scripts call it, and what the Skills tab says to
    /// heal, see `menu::Ahead`.
    pub name: &'static str,
    pub sprite: Sprite,
    /// A character's poses, for `(stance …)`: only if its script has one.
    pub poses: Option<&'static Poses>,
    /// How it looks in the water and mirrors, if different: what it really
    /// is, say.
    pub reflection: Option<Sprite>,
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
    /// Which line of its script begins at which op.
    #[cfg(debug_assertions)]
    pub lines: &'static [(u16, crate::trace::Line)],
    /// Codes it tells, by the op that does, `(hint code …)`: for the world
    /// check.
    #[cfg(test)]
    pub codes: &'static [(u16, &'static [u8])],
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
    /// For monsters: attacks the party even if it's too weak to stand a
    /// blow, instead of running, see [`crate::Game::weak`].
    pub brave: bool,
    /// For monsters: somewhere else on the map each time it's entered.
    pub random: bool,
    /// A block the player pushes a tile at a time, by leaning on it, on to
    /// plates (see `MapData::plates`); back where it was when the map's
    /// entered again.
    pub push: bool,
    /// There only while Scan★ reveals it, see `Game::reveal`.
    pub secret: bool,
    /// How far its light reaches, in pixels, in the dark and through a
    /// tint: someone with a lantern. 0 if it has none.
    pub glows: u8,
    /// It's whatever item this name holds, by its icon, see [`Num::Held`];
    /// gone while that's none.
    pub shows: Option<u16>,
    /// Their picture as they play dice, if they do.
    pub bust: Option<&'static Sheet>,
    /// What A does at it, for the buttons in the corner.
    pub a: &'static str,
}

impl NpcDef {
    /// Whether nothing's to say that there's something about it: what A does is
    /// kept quiet, `(on interact hidden …)`, and a spell does nothing either.
    pub fn quiet(&self) -> bool {
        self.a.is_empty() && !self.events.iter().any(|&(event, _)| event == CAST_EVENT)
    }

    /// Whether A reaches it across something solid a tile wide, as someone
    /// behind a counter: not what's to be taken, a chest or a dot, that a
    /// wall may stand before.
    pub fn across(&self) -> bool {
        self.chest.is_none() && !matches!(self.sprite, Sprite::Dot)
    }

    /// A test's own NPC, see [`crate::scripted`]: nothing drawn, nowhere,
    /// its sections the test's script steps. And what other tests make
    /// theirs from.
    #[cfg(test)]
    pub const PROBE: NpcDef = NpcDef {
        name: ":test",
        sprite: Sprite::Hidden(Size::zero()),
        poses: None,
        reflection: None,
        chest: None,
        opened: None,
        plot: None,
        monster: None,
        feet: Point::new(-64, -64),
        level: 0,
        dir: Dir::Down,
        ops: &[],
        #[cfg(debug_assertions)]
        lines: &[],
        codes: &[],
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
        brave: false,
        random: false,
        push: false,
        secret: false,
        glows: 0,
        shows: None,
        bust: None,
        a: "LOOK",
    };
}

/// The event an `(on cast …)` section is, named by the script compiler.
pub const CAST_EVENT: &str = ":cast";

/// What a script sees and changes outside its own NPC.
pub struct World<'a> {
    pub map: &'a Map,
    pub flags: &'a mut [bool],
    /// What `here:` names hold, see [`Num::Held`].
    pub held: &'a mut [u32],
    /// What they picked last for the NPC whose script runs, see
    /// [`Npc::picked`].
    pub picked: Option<u16>,
    /// The places `spot:` names hold, in `SCRIPT_WARPS`.
    pub spots: &'a mut [Option<u16>],
    /// How many of each item the player has.
    pub inventory: &'a mut [u8],
    /// How many of each card the player has.
    pub cards: &'a mut crate::cards::Collection,
    pub log: &'a crate::fishing::log::Log,
    pub gold: &'a mut u32,
    pub dialogue: &'a mut Option<Dialogue>,
    pub party: &'a mut Party,
    /// Those along who aren't walking with it.
    pub waiting: &'a mut Others,
    /// Those who left the party, as they were, to come back the same.
    pub bench: &'a mut Others,
    /// Who walks along being chosen, see [`Op::ChooseParty`].
    pub choosing: &'a mut Option<Choosing>,
    /// Sounds the scripts play this tick.
    pub sounds: &'a mut heapless::Vec<Sfx, 4>,
    /// What `(trap …)` and mistakes like walking nowhere told.
    pub traps: &'a mut heapless::Vec<&'static str, 4>,
    /// The scripts followed, see [`crate::Game::trace`].
    #[cfg(debug_assertions)]
    pub trace: &'a mut crate::trace::Trace,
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
    /// The list a script opened, while it's open.
    pub listing: &'a mut Option<crate::listing::Listing>,
    /// A scene's light, in eighths, and the light it fades to, see
    /// [`Op::Fade`].
    pub light: &'a mut (u8, u8),
    /// Ticks the screen stays white, see [`Op::Flash`]; and shakes, see
    /// [`Op::Shake`].
    pub flash: &'a mut u8,
    pub shake: &'a mut u16,
    /// The leader asleep in a bed, while they are.
    pub sleep: &'a mut Option<Sleep>,
    /// An item a script asks the player to pick.
    pub pick: &'a mut Pick,
    /// Where a script sends the player.
    pub warp: &'a mut Option<&'static Warp>,
    /// Where a script wakes the leader, see [`Op::WakeAt`].
    pub wake: &'a mut Option<&'static Warp>,
    /// Who cast the last spell on the map, by place in the party.
    pub caster: usize,
    /// Set when a script takes the party away from leaf magic, or closer to
    /// it, to show it.
    pub shed: &'a mut Option<crate::leaves::Shed>,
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
    /// The number in a bubble, see [`Op::Bubble`]: over whom, and which.
    pub bubble: &'a mut Option<(Bubbler, u32)>,
    /// Who hops from this tick on, see [`Op::Hop`].
    pub hops: &'a mut heapless::Vec<Bubbler, 4>,
    /// Where notes start rising this tick, see [`Op::Notes`].
    pub notes: &'a mut heapless::Vec<Point, 4>,
    /// How a scene stands the party, see [`Stage`].
    pub stage: &'a mut heapless::Vec<Stage, 4>,
    /// Where a script leads the party, see [`Op::Lead`].
    pub lead: &'a mut Option<&'static Warp>,
    /// How well the last song on the Pan Flute was played.
    pub grade: u8,
    /// The amount picked last, see [`Op::AskAmount`].
    pub offered: &'a mut u32,
    /// The level whoever plays dice plays at.
    pub dice_level: u8,
    /// How many nights the party's slept.
    pub nights: u16,
    /// The journal, and what in it is news, of `ERRANDS`.
    pub journal: &'a mut Journal,
    pub news: &'a mut Option<u8>,
    /// Who has just learnt their limit break.
    pub learner: &'a mut Option<Stats>,
    /// A spark on its way, see [`Op::Spark`].
    pub spark: &'a mut Option<crate::field::Spark>,
    /// A song being taught, see [`Op::Teach`].
    pub teach: &'a mut Option<u16>,
    /// Whether the Pan Flute would do something here, offered when a spell
    /// is asked for too.
    pub flute: bool,
    /// Whether a scene keeps the party where they are, see [`Op::Lock`].
    pub locked: bool,
    /// Where whoever just joined the party comes from, see [`Op::Join`].
    pub joined_at: &'a mut Option<Point>,
    /// Whom the camera follows, see [`Op::Camera`].
    pub camera: &'a mut Option<&'static str>,
    /// What the party rides, and whether the player steers it, see
    /// [`Op::Ride`].
    pub ride: &'a mut Option<(&'static str, bool)>,
    /// The music a script asks for, see [`Op::Music`].
    pub music: &'a mut Option<Option<u8>>,
    /// Events a script triggered this tick, see [`Op::Trigger`].
    pub events: &'a mut heapless::Vec<&'static str, 4>,
    /// Those NPCs are acting on, see [`Op::JumpIfOver`].
    pub acting: &'a [&'static str],
    /// What scripts have others do this tick, see [`Op::With`]: who, whose
    /// script it's in, and where.
    pub with: &'a mut heapless::Vec<(&'static str, &'static NpcDef, u16), 4>,
    /// Those doing it.
    pub helping: &'a [&'static str],
    /// Whether nothing's on its way or fading, see [`Game::calm`].
    ///
    /// [`Game::calm`]: crate::Game::calm
    pub calm: bool,
    /// Whether no sound's playing.
    pub quiet: bool,
    /// The map's clouds, rain and falling leaves.
    pub weather: &'a mut crate::weather::Weather,
    pub leaves: &'a mut crate::leaves::Leaves,
    pub player: &'a Actor,
    /// Hitbox and level of the player (first) and every NPC.
    pub actors: &'a [(Rectangle, u8)],
}

/// Which day it is after so many `nights`, from 1, for `(day)`.
pub fn today(nights: u16) -> u32 {
    u32::from(nights) + 1
}

/// A name an object keeps, `self:`, see [`crate::assets::OWN`].
pub struct Own {
    /// Its number, see [`Num::Held`].
    pub held: u16,
    /// It holds an item, not a number.
    pub item: bool,
}

/// What's known of how things stand without running a script.
pub struct Known<'a> {
    pub flags: &'a [bool],
    /// What names hold.
    pub held: &'a [u32],
    pub nights: u16,
}

impl Known<'_> {
    /// What `n` is, if that's known.
    fn num(&self, n: Num) -> Option<u32> {
        match n {
            Num::Int(n) => Some(n),
            Num::Day => Some(today(self.nights)),
            Num::Held(name) => self.held.get(usize::from(name)).copied(),
            _ => None,
        }
    }
}

impl World<'_> {
    /// Everyone along, those waiting last.
    fn along(&mut self) -> impl Iterator<Item = &mut Stats> {
        self.party.iter_mut().chain(&mut *self.waiting)
    }

    /// Puts `count` of `item` in the bag, held up to be seen.
    fn give(&mut self, item: usize, count: u8) {
        if count == 0 {
            return;
        }
        if !items::add(self.inventory, item, count) {
            let told = "give: no room for all of it, the rest is lost";
            let _ = self.traps.push(told);
        }
        *self.given = Some(item);
    }

    /// The item `name` holds, if any.
    fn item_held(&self, name: u16) -> Option<usize> {
        (self.held[usize::from(name)] as usize).checked_sub(1)
    }

    /// The item `thing` is, if any.
    fn thing(&self, thing: Thing) -> Option<usize> {
        match thing {
            Thing::Item(item) => Some(item.into()),
            Thing::Held(name) => self.item_held(name),
            Thing::Picked => self.picked.map(usize::from),
            Thing::Grows(of, default) => {
                let grown = self.thing(*of).and_then(|item| ITEMS[item].grows);
                grown.or(default).map(usize::from)
            }
        }
    }

    /// What `n` comes to, as many of an item or a card as there can be.
    fn how_many(&mut self, n: Num) -> u8 {
        self.num(n).try_into().unwrap_or(u8::MAX)
    }

    /// What `n` comes to; a trap and 0 for a division by 0.
    fn num(&mut self, n: Num) -> u32 {
        let leaf = |n: Num| match n {
            Num::Int(n) => n,
            Num::Money => *self.gold,
            Num::Day => today(self.nights),
            Num::Grade => u32::from(self.grade),
            Num::Offered => *self.offered,
            Num::DiceLevel => self.dice_level.into(),
            Num::Count(item) => u32::from(self.inventory[usize::from(item)]),
            Num::Held(name) => self.held[usize::from(name)],
            Num::Of(property, thing, default) => {
                let number = self.thing(thing).and_then(|item| match property {
                    Property::Price => ITEMS[item].price.map(u32::from),
                    Property::Yield => ITEMS[item].yields.map(u32::from),
                });
                number.unwrap_or(default)
            }
            // A monster's, never in an NPC's script.
            Num::Turn | Num::Damage | Num::Calc(..) => 0,
        };
        n.value(&leaf).unwrap_or_else(|| {
            let _ = self.traps.push("division by 0");
            0
        })
    }
}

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

#[derive(Clone)]
pub struct Npc {
    /// The monster it is, if any: its kind's, or now and then a rare one,
    /// rolled when the map is entered.
    pub monster: Option<u16>,
    pub def: &'static NpcDef,
    pub actor: Actor,
    /// Gone from the map: not drawn, not in the way, can't be talked to.
    pub hidden: bool,
    /// Hidden by a script: not there until the map is entered again,
    /// whatever its flags say.
    pub gone: bool,
    /// Beaten in battle: not there either, nor for who's soon back, see
    /// [`crate::Game::left`].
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
    /// Lost in a song, minding their pockets less: how well it was played,
    /// 1 to 4, and ticks left of it, see [`Npc::listen`].
    pub listening: Option<(u8, u16)>,
    /// For monsters: running from the party, for so many more ticks.
    pub scared: u8,
    /// Caught someone in the party at their pockets: what they sell is
    /// dearer, [`WARY`], whatever song they've heard, till the map's left.
    pub wary: bool,
    start: Thread,
    /// Runs instead of `start` while talking.
    talk: Option<Thread>,
    /// The event `talk` last was for, see [`Npc::acting`].
    acting: Option<&'static str>,
    /// What the player last picked when the script asked, see [`Op::Use`].
    picked: Option<u16>,
    /// The card that goes into what's forged, see [`Op::Forge`].
    burnt: Option<Card>,
    /// Whether the party won the script's last battle or game of cards, or
    /// lost it, see [`Fight::Fought`].
    won: Option<bool>,
    /// It walked into a wall. In a scene that traps; going about, the world
    /// check finds it.
    pub stuck: bool,
    /// Where it started, see [`Op::Wander`].
    home: Point,
}

impl Npc {
    pub fn new(def: &'static NpcDef, map: &Map) -> Self {
        let actor = Actor::new(def.sprite, map, def.feet, def.level, def.dir);
        Self {
            def,
            home: actor.feet(),
            actor,
            hidden: false,
            gone: false,
            beaten: false,
            lurking: def.ambush,
            veiled: def.secret,
            asleep: false,
            idle: None,
            danced: false,
            listening: None,
            wary: false,
            scared: 0,
            monster: def.monster,
            start: Thread::new(def, def.start),
            talk: None,
            acting: None,
            picked: None,
            burnt: None,
            won: None,
            stuck: false,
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
        self.start = Thread::new(self.def, self.def.start);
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
        let mut thread = Thread::new(self.def, entry);
        let first = entry.and_then(|pc| self.def.ops.get(usize::from(pc)));
        thread.locked = matches!(first, Some(Op::Lock(_)));
        thread
    }

    /// The player walked into it: runs its `touch` section, like talking.
    pub fn touch(&mut self) {
        if self.talk.is_none() && self.def.touch.is_some() {
            self.talk = Some(self.section(self.def.touch));
        }
    }

    /// Whether Y at it would do something: it has an `(on cast …)`
    /// section that, its checks gone through as far as they're `known`,
    /// does something before it ends (a plot with nothing growing doesn't);
    /// one asking for a spell has an `(on cast else …)`, or one of its
    /// spells is `castable`, or the `flute` is of use. Other checks count
    /// as doing something.
    pub fn takes(&self, known: &Known, castable: impl Fn(usize) -> bool, flute: bool) -> bool {
        match self.first_op(CAST_EVENT, known) {
            Some(Op::AskCast {
                spells, otherwise, ..
            }) => {
                let can = spells.iter().any(|&s| castable(usize::from(s)));
                otherwise.is_some() || flute || can
            }
            first => first.is_some(),
        }
    }

    /// The first thing its `(on event name …)` section does, its checks gone
    /// through as far as they're `known`; none if it ends before.
    pub fn first_op(&self, event: &str, known: &Known) -> Option<&'static Op> {
        let &(_, start) = self.def.events.iter().find(|&&(e, _)| e == event)?;
        let mut at = usize::from(start);
        // Each op once at most: a jump back would go round for ever.
        for _ in 0..self.def.ops.len() {
            match self.def.ops.get(at)? {
                &Op::JumpIf {
                    flag,
                    value,
                    target,
                } => match known.flags.get(usize::from(flag)) == Some(&value) {
                    true => at = usize::from(target),
                    false => at += 1,
                },
                op @ &Op::JumpIfCompare {
                    left,
                    cmp,
                    right,
                    value,
                    target,
                } => match (known.num(left), known.num(right)) {
                    (Some(a), Some(b)) if cmp.holds(a, b) == value => at = usize::from(target),
                    (Some(_), Some(_)) => at += 1,
                    _ => return Some(op),
                },
                &Op::Jump(target) => at = usize::from(target),
                Op::End => return None,
                op => return Some(op),
            }
        }
        self.def.ops.get(at)
    }

    /// For a chest that's still shut: the icon of what's in it, what it
    /// really is, known or not.
    pub fn holds(&self, flags: &[bool]) -> Option<&'static Sheet> {
        let shut = self.def.chest.is_some_and(|open| !flags[usize::from(open)]);
        let mut ops = self.def.ops.iter().filter(|_| shut);
        ops.find_map(|op| match op {
            &Op::Give(item, _) => Some(ITEMS[items::known(item.into())].icon),
            Op::GiveCard(..) => Some(&CARD_ICON),
            _ => None,
        })
    }

    /// Runs its `(on event name …)` section if it has one, like talking.
    pub fn trigger(&mut self, event: &str) {
        let section = self.def.events.iter().find(|&&(e, _)| e == event);
        if let Some(&(event, start)) = section {
            self.talk = Some(self.section(Some(start)));
            self.acting = Some(event);
        }
    }

    /// Does what's at `pc` in the script of `other`, like talking.
    pub fn help(&mut self, other: &'static NpcDef, pc: u16) {
        self.talk = Some(Thread::new(other, Some(pc)));
        self.acting = None;
    }

    /// Whether it's doing something out of someone else's script, see
    /// [`Op::With`].
    pub fn helping(&self) -> bool {
        (self.talk).is_some_and(|thread| !core::ptr::eq(thread.def, self.def))
    }

    /// The event it's acting on, till it's done.
    pub fn acting(&self) -> Option<&'static str> {
        self.acting.filter(|_| self.talk.is_some())
    }

    /// What it's waiting to have repeated, see [`Op::Simon`].
    #[cfg(test)]
    pub fn signals(&self) -> Option<script::Signals> {
        match self.talk?.wait {
            Wait::Repeat(signals) => Some(signals),
            _ => None,
        }
    }

    /// Whether it's there and does something on `event`.
    pub fn hears(&self, event: &str) -> bool {
        self.present() && self.def.events.iter().any(|&(e, _)| e == event)
    }

    /// What they have to steal, if their script says.
    pub fn pockets(&self) -> Option<&'static defs::Pockets> {
        self.def.ops.iter().find_map(|op| match *op {
            Op::Steals { pockets, .. } => Some(pockets),
            _ => None,
        })
    }

    /// A tick less of listening to a song.
    pub fn listen(&mut self) {
        let left = |(grade, left): (u8, u16)| left.checked_sub(1).map(|left| (grade, left));
        self.listening = self.listening.and_then(left);
    }

    /// Talking, or handling an event: a monster doesn't attack then.
    pub fn busy(&self) -> bool {
        self.talk.is_some()
    }

    pub fn stop_talking(&mut self) {
        self.talk = None;
    }

    /// At something the player has to stay for, see [`Op::Lock`]: talking,
    /// acting on an event, or what it does by itself.
    pub fn locks(&self) -> bool {
        let locks = |thread: &Thread| thread.locked && thread.wait != Wait::Done;
        self.talk.as_ref().is_some_and(locks) || locks(&self.start)
    }

    /// In a scene the player may skip, see [`Op::Lock`].
    pub fn skippable(&self) -> bool {
        let skips = |thread: &Thread| thread.locked && thread.skippable;
        let on = |thread: &Thread| thread.wait != Wait::Done && skips(thread);
        self.talk.as_ref().is_some_and(on) || on(&self.start)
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
            let talk = self.talk.unwrap_or(self.start);
            let open = world.flags[usize::from(flag)] || talk.open;
            self.actor.sprite = match (self.def.opened, open) {
                (None, open) => Sprite::Chest { open },
                (Some(opened), true) => opened,
                (Some(_), false) => self.def.sprite,
            };
        }
        if let Some(plot) = self.def.plot {
            let (looks, _) = plot.looks(world.held, today(world.nights));
            self.actor.sprite = looks.unwrap_or(self.def.sprite);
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
}
