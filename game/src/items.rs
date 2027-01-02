//! Items (defined in `items.lisp`) and the player's stats.

pub use defs::{
    Bad, Bait, Boost, Curse, Effect, FilledBy, Gain, Growth, Input, LIMIT_FULL, Passive, Places,
    Row, Slot, Spell, Stat, Status,
};

use core::fmt::Write;

use crate::{
    anim::Fx,
    assets::{
        BOOST_FOCUS, BOOST_GUARD, BOOST_HASTE, BOOST_POWER, BOOST_REGEN, CHARACTERS, ITEMS,
        SKILL_COUNT, SKILLS, Sheet,
    },
    cards::Card,
    skills::{Kind, Laid, MAX_SLOTS, MOST_OWN, Socketed, force, much, much_mp},
};

pub struct ItemDef {
    pub name: &'static str,
    pub icon: &'static Sheet,
    pub effect: Effect,
    pub description: &'static str,
    /// A weapon as held when striking: four square frames, pointing down,
    /// up, left and right, with the handle in the middle.
    pub in_hand: Option<&'static Sheet>,
    /// The most the bag holds of it.
    pub most: u8,
    /// What shops ask for it; they buy it back for half.
    pub price: Option<u16>,
    /// Hidden, for weapons: added chance in a hundred of a critical hit.
    pub critical: u8,
    /// Hidden, for weapons: chance in a hundred that a hit kills outright,
    /// not a boss.
    pub kill: u8,
    /// Hidden, for weapons: the element an Attack's in, which counts at a
    /// monster of one; what it leaves, how often in a hundred, not on a
    /// boss; and how much of its damage comes back as HP, in a hundred.
    pub element: Option<Spell>,
    pub inflicts: Option<(Status, u8)>,
    pub drains: u8,
    /// A weapon's own way to strike, from `anims.lisp`, for its Attacks.
    pub anim: Option<usize>,
    /// A tinted weapon's own slash, for its Attacks.
    pub slash: Option<&'static Fx>,
    /// For weapons: what it's forged from; and what a forge makes instead
    /// from a card at this level or up, an index into `ITEMS`.
    pub forged: Option<Recipe>,
    pub finer: Option<(u16, u8)>,
    /// What grows of it, and how many.
    pub grows: Option<u16>,
    pub yields: Option<u8>,
    /// For a dish: what it's made of.
    pub cooked: Option<Dish>,
    /// Hidden, for gear: chance in a hundred of striking back when hit.
    pub counter: u8,
    /// MP back for each blow its wearer parries.
    pub parry: u8,
    /// For gear: another stat it changes, up or down.
    pub also: Option<(Stat, i16)>,
    /// For a weapon: how many scrolls it holds.
    pub slots: u8,
    /// For a scroll: the skill it teaches in a weapon's slot, an index into
    /// [`SKILLS`](crate::assets::SKILLS).
    pub teaches: Option<u8>,
    /// A dark scroll's curse, instead of teaching anything.
    pub curse: Option<Curse>,
    /// Burned into a weapon, so many times the battles' AP for its other
    /// slot; 1 for all but an AP x2 or x3 Scroll.
    pub ap_times: u8,
    /// For a scroll: how many teach a monster its skill, 0 for one that
    /// can't, see [`crate::case::Teaching`].
    pub lesson: u8,
    /// Burned into an accessory, what it gives whoever wears it.
    pub passive: Option<Passive>,
    /// The Empty Scroll: in a weapon's slot, it turns into the scroll of a
    /// monster's spell or technique that hits who holds it.
    pub empty: bool,
    /// Whether it's eaten; scripts' `food` is worked out as they're built.
    #[cfg(test)]
    pub food: bool,
    /// How big one caught is, in cm, from and to.
    pub size: Option<(u8, u8)>,
    /// Bait for fishing, and which fish go for it.
    pub bait: Option<Bait>,
    /// A rod: an accessory whose slot takes only bait, which it fishes
    /// with, worn.
    pub rod: bool,
    /// Gear only some can wear, or a scroll only some can learn from.
    pub only: Option<Only>,
    /// A bad scroll's penalty while it's worn, instead of teaching
    /// anything; and the scroll it purifies into.
    pub bad: Option<Bad>,
    pub purifies: Option<u16>,
    /// For a weapon: the scrolls burned into its first slots, there while
    /// it's worn and never coming out. For an accessory, those whose gains
    /// and penalties are its stats, a bad one's Leak besides.
    pub burned: &'static [u16],
    /// For a dish: what it does in battle besides healing.
    pub boost: Option<Boost>,
    /// For a scroll: the runes it's written in.
    pub runes: &'static [Row],
    /// For a weapon: the board of each of its slots.
    pub boards: &'static [&'static Places],
    /// Gear or a scroll that isn't known yet: what it is, an index into
    /// `ITEMS`.
    pub unknown: Option<u16>,
}

/// What a weapon is forged from, used up: another, index into `ITEMS`, a
/// card, index into `CARDS`, and gold.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Recipe {
    pub weapon: usize,
    pub card: usize,
    pub gold: u16,
}

/// What a dish is made of: two things, indices into `ITEMS`, each pair
/// another way to make it; and the flag that says it's been made, and so is
/// in the cookbook.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Dish {
    pub from: &'static [(u16, u16)],
    pub flag: u16,
}

impl Dish {
    /// The two things in the bag there's enough of for most of it, and for
    /// how much.
    pub fn best(&self, bag: &[u8]) -> ((usize, usize), u8) {
        let pairs = self.from.iter().map(|&(a, b)| {
            let (a, b) = (usize::from(a), usize::from(b));
            ((a, b), bag[a].min(bag[b]))
        });
        // The first of them, if there's as much of another.
        pairs.rev().max_by_key(|&(_, n)| n).unwrap_or_default()
    }
}

/// What there isn't enough of to forge something.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Lack {
    Weapon,
    /// A card to spare: the last of a kind is kept.
    Card,
    Gold,
}

impl Recipe {
    /// What's missing of it, the weapon in the bag, not worn, and asking
    /// for `price`.
    pub fn lacks(&self, bag: &[u8], cards: &[u8], gold: u32, price: u32) -> Option<Lack> {
        match () {
            _ if bag[self.weapon] == 0 => Some(Lack::Weapon),
            _ if cards[self.card] < 2 => Some(Lack::Card),
            _ if gold < price => Some(Lack::Gold),
            _ => None,
        }
    }
}

/// Said of a bad scroll in a weapon, and of the weapon: neither comes out or
/// off yet.
pub const STUCK: &str = "Stuck, for now.";

/// Whether `item` is cursed: a dark scroll burned into it. Worn, it won't
/// come off.
pub fn cursed(item: usize) -> bool {
    ITEMS[item]
        .burned
        .iter()
        .any(|&s| ITEMS[usize::from(s)].curse.is_some())
}

/// What `item` is, if it's gear or a scroll that isn't known; or `item`.
pub fn known(item: usize) -> usize {
    ITEMS[item].unknown.map_or(item, usize::from)
}

/// A boost's icon, after a dish's effect in the menu, and in battle.
pub fn boost_icon(boost: Boost) -> &'static Sheet {
    match boost {
        Boost::Haste => &BOOST_HASTE,
        Boost::Guard => &BOOST_GUARD,
        Boost::Power => &BOOST_POWER,
        Boost::Regen => &BOOST_REGEN,
        Boost::Focus => &BOOST_FOCUS,
    }
}

pub const SLOTS: [Slot; 3] = [Slot::Weapon, Slot::Armor, Slot::Accessory];

pub const STATS: [Stat; 4] = [Stat::Attack, Stat::Defense, Stat::Speed, Stat::Luck];

/// What `item` does used from the menu, if it has a script.
pub fn script(item: usize) -> Option<&'static crate::npc::NpcDef> {
    let mut scripts = crate::assets::ITEM_SCRIPTS.iter();
    scripts.find_map(|(i, def)| (usize::from(*i) == item).then_some(def))
}

/// What a forge makes of weapon `item` with `card`: a finer one, from one
/// at its level.
pub fn makes(item: usize, card: Card) -> usize {
    match ITEMS[item].finer {
        Some((finer, level)) if card.level() >= level => finer.into(),
        _ => item,
    }
}

impl ItemDef {
    /// Whether it's for the whole party at once, not one of them: then
    /// everyone standing is pointed at before it's used.
    pub fn for_all(&self) -> bool {
        matches!(self.effect, Effect::HealAll(_) | Effect::Flee)
    }

    /// Whether it can be used from the menu: used up or worn.
    pub fn usable(&self) -> bool {
        !matches!(
            self.effect,
            Effect::Key
                | Effect::Scroll
                | Effect::Flee
                | Effect::Spell(..)
                | Effect::Blast(_)
                | Effect::Seed
                | Effect::Script
        )
    }

    /// What a shop pays for one.
    pub fn sell_price(&self) -> Option<u16> {
        self.price.map(|price| (price / 2).max(1))
    }

    /// What it does, e.g. "Restores some HP" or "Weapon ATK +4"; hidden
    /// effects stay hidden.
    pub fn write_effect(&self, w: &mut impl Write) {
        let _ = match self.effect {
            Effect::Heal(hp) => write!(w, "Restores {} HP", much(hp)),
            Effect::HealFull => w.write_str("Restores all HP"),
            Effect::HealAll(hp) => write!(w, "Restores {} HP to all", much(hp)),
            Effect::Revive(hp) => write!(w, "Revives with {} HP", much(hp)),
            Effect::Mp(mp) => write!(w, "Restores {} MP", much_mp(mp)),
            Effect::Key => w.write_str("Key item"),
            // A dark one, what it does to whoever wears it.
            Effect::Scroll if let Some(curse) = self.curse => match curse {
                Curse::Blood(_) => w.write_str("Techs cost HP, not MP"),
                Curse::Recoil(_) => w.write_str("Blows hurt you back"),
            },
            // A bad one, what it does while it's worn.
            Effect::Scroll if let Some(bad) = self.bad => match bad {
                Bad::Leak(_) => w.write_str("MP drips away"),
                Bad::Stat(stat, n) => write!(w, "{} {n}", stat.label()),
            },
            Effect::Scroll if self.ap_times > 1 => w.write_str("More AP for the other slot"),
            Effect::Scroll if self.empty => w.write_str("Takes in a foe's skill"),
            Effect::Scroll => match self.teaches.map(|s| SKILLS[usize::from(s)].kind) {
                Some(Kind::Gain(growth, n)) => write!(w, "Learn {} +{n}", growth.short()),
                _ => w.write_str("Goes in a weapon"),
            },
            Effect::Flee => w.write_str("Escape battle or dungeon"),
            Effect::Spell(spell, n) => {
                write!(w, "Does {} {} damage", force(n), spell.name())
            }
            Effect::Blast(n) => write!(w, "Does {} damage to all foes", force(n)),
            Effect::Seed => w.write_str("Plant it in soil"),
            Effect::Script => Ok(()),
            // An accessory might raise anything.
            Effect::Equip(slot, stat, _) if self.unknown.is_some() => match slot {
                Slot::Accessory => write!(w, "{} +?", slot.name()),
                _ => write!(w, "{} {} +?", slot.name(), stat.label()),
            },
            // Nothing of its own: a slot to purify in.
            Effect::Equip(Slot::Accessory, _, 0) if self.rod => w.write_str("Bait in its slot"),
            Effect::Equip(Slot::Accessory, _, 0) if self.burned.is_empty() => {
                w.write_str("Purifies bad scrolls")
            }
            // Its scrolls' passives after its stats.
            Effect::Equip(Slot::Accessory, stat, n)
                if self.lends().next().is_some() || self.also.is_some() =>
            {
                self.write_worn((stat, n), w)
            }
            // With another stat, no room for the slot.
            Effect::Equip(_, stat, n) if let Some((other, m)) = self.also => {
                write!(w, "{} +{n}, {} {m:+}", stat.label(), other.label())
            }
            Effect::Equip(slot, stat, n) => write!(w, "{} {} +{n}", slot.name(), stat.label()),
            Effect::Grow(growth, n) => write!(w, "{} +{n} for good", growth.label()),
        };
        if let Some(only) = self.only {
            let _ = match only.home {
                Some((_, n)) => write!(w, ", takes {} {n}", only.whom),
                None => write!(w, ", {} only", only.whom),
            };
        }
    }

    /// Whether `who` can wear it, or learn from it.
    pub fn fits(&self, who: &Stats) -> bool {
        self.only.is_none_or(|only| {
            let home = |(home, n)| who.affinity[usize::from(home)] >= n;
            only.who.contains(&who.character) && only.home.is_none_or(home)
        })
    }

    /// The scrolls burned into an accessory whose gift isn't one of its
    /// stats: with a passive, or more HP or MP.
    fn lends(&self) -> impl Iterator<Item = &'static ItemDef> + '_ {
        let scrolls = self.burned.iter().map(|&s| &ITEMS[usize::from(s)]);
        scrolls.filter(|scroll| scroll.gives())
    }

    /// For a scroll teaching more HP or MP: which, and how much.
    pub fn more(&self) -> Option<(Growth, u16)> {
        match SKILLS[usize::from(self.teaches?)].kind {
            Kind::Gain(growth @ (Growth::MaxHp | Growth::MaxMp), n) => Some((growth, n)),
            _ => None,
        }
    }

    /// What an accessory gives, "SPD +2, half thunder damage": a `stat`
    /// if it's any, another, then its scrolls' gifts.
    fn write_worn(&self, (stat, n): (Stat, u16), w: &mut impl Write) -> core::fmt::Result {
        let mut comma = "";
        let mut next = |w: &mut dyn Write| w.write_str(core::mem::replace(&mut comma, ", "));
        if n > 0 {
            next(w)?;
            write!(w, "{} +{n}", stat.label())?;
        }
        if let Some((stat, n)) = self.also {
            next(w)?;
            write!(w, "{} {n:+}", stat.label())?;
        }
        for scroll in self.lends() {
            next(w)?;
            scroll.write_passive(w)?;
        }
        Ok(())
    }

    /// How many slots gear has, those with a scroll burned in too, and a board for
    /// runes.
    pub fn dots(&self) -> usize {
        let slots = usize::from(self.slots);
        match self.effect {
            Effect::Equip(Slot::Weapon, ..) => slots,
            _ => slots.max(self.burned.len()) + self.boards.len(),
        }
    }

    /// Whether a scroll gives something burned into an accessory besides
    /// stats: a passive, or more HP or MP.
    pub fn gives(&self) -> bool {
        self.passive.is_some() || self.more().is_some()
    }

    /// What a scroll gives burned into an accessory, if it [`gives`]
    /// anything.
    ///
    /// [`gives`]: Self::gives
    pub fn write_passive(&self, w: &mut impl Write) -> core::fmt::Result {
        match (self.passive, self.more()) {
            (Some(passive), _) => passive.write(w),
            (None, Some((growth, n))) => write!(w, "{} +{n}", growth.short()),
            (None, None) => Ok(()),
        }
    }
}

/// One of `choices` that `fits`, by how often, out of their sum.
pub fn pick(choices: &[(Gain, u8)], fits: impl Fn(Gain) -> bool, rng: &mut u32) -> Option<Gain> {
    let can = |&&(gain, _): &&(Gain, u8)| fits(gain);
    let total: u32 = choices.iter().filter(can).map(|&(_, w)| u32::from(w)).sum();
    let mut pick = crate::npc::roll(rng) % total.max(1);
    for &(gain, weight) in choices.iter().filter(can) {
        match pick.checked_sub(u32::from(weight)) {
            Some(rest) => pick = rest,
            None => return Some(gain),
        }
    }
    None
}

/// Puts `n` of `item` in the bag, as many as fit, see [`ItemDef::most`];
/// whether they all did.
pub fn add(inventory: &mut [u8], item: usize, n: u8) -> bool {
    let room = ITEMS[item].most.saturating_sub(inventory[item]);
    inventory[item] += n.min(room);
    n <= room
}

/// Short text shown after using an item.
pub type Message = heapless::String<{ defs::MESSAGE }>;

/// Most characters in the party, like in Chrono Trigger.
pub const MAX_PARTY: usize = 3;
pub type Party = heapless::Vec<Stats, MAX_PARTY>;
/// How many more there can be: all but the leader.
pub const OTHERS: usize = CHARACTERS.len() - 1;
/// Everyone along: the party, then those waiting to walk in it.
pub const ALONG: usize = MAX_PARTY + OTHERS;
/// Those who aren't walking in it.
pub type Others = heapless::Vec<Stats, OTHERS>;

/// Takes one of `item` for good: out of the bag, or off whoever of `all` wears
/// it; whether there was any.
pub fn lose<'a>(
    item: usize,
    all: impl IntoIterator<Item = &'a mut Stats>,
    inventory: &mut [u8],
) -> bool {
    if inventory[item] > 0 {
        inventory[item] -= 1;
        return true;
    }
    let worn = (all.into_iter().flat_map(|s| &mut s.gear)).find(|g| **g == Some(item as u16));
    worn.map(|slot| *slot = None).is_some()
}

/// A character who can be in the party, from `party.lisp`.
pub struct CharacterDef {
    pub name: &'static str,
    pub sprite: &'static Sheet,
    pub poses: Poses,
    pub hp: u16,
    pub max_hp: u16,
    pub mp: u16,
    pub max_mp: u16,
    pub attack: u16,
    pub defense: u16,
    pub speed: u16,
    /// Against a foe's, how likely their strikes land.
    pub luck: u16,
    /// What they start with on: an item per slot.
    pub gear: [Option<u16>; SLOTS.len()],
    /// A food that heals them half as much again.
    pub favorite: Option<u16>,
    /// What they say to a cursed weapon, one or another, see
    /// [`Stats::refuses`].
    pub refuses: &'static [&'static str],
    /// How at home with each element, -50 to 50, see [`Stats::affinity`].
    pub affinity: [i8; 5],
    /// Scrolls they start with in their weapon's free slots, and AP each.
    pub scrolls: &'static [(u16, u16)],
    /// Their limit break, once it's learnt, see [`Stats::limit`].
    pub limit: Option<LimitDef>,
}

/// A limit break, see `battle/limit.rs`.
pub struct LimitDef {
    pub name: &'static str,
    pub input: Input,
    /// What each part of it that's done right does: so many in a hundred of a
    /// plain attack's damage, or of everyone's most HP and MP.
    pub power: u16,
    pub by: FilledBy,
}

/// Whom a piece of gear is for, if not for everyone.
#[derive(Clone, Copy)]
pub struct Only {
    /// What they're called: "girls", or a name; or what they're at home in.
    pub whom: &'static str,
    /// Which characters, indexes into `CHARACTERS`.
    pub who: &'static [u16],
    /// At home in what, by its place in [`Stats::affinity`], and how much
    /// at least.
    pub home: Option<(u8, i8)>,
}

impl Only {
    /// Told to someone it's not for, who'd `do` something with it.
    pub fn told(&self, w: &mut impl Write, does: &str) -> core::fmt::Result {
        match self.home {
            Some((_, n)) => write!(w, "It takes {} {n} to {does} it.", self.whom),
            None => write!(w, "Only {} can {does} it.", self.whom),
        }
    }
}

/// A character's battle poses, 16×16 sprites.
pub struct Poses {
    /// Striking, four directions like the walking sheet.
    pub attack: &'static Sheet,
    /// Knocked out.
    pub down: &'static Sheet,
    /// Arms up after winning.
    pub cheer: &'static Sheet,
    /// In the air, four directions like the walking sheet.
    pub jump: &'static Sheet,
}

/// A character's stats.
#[derive(Clone, Copy)]
pub struct Stats {
    /// Index into [`CHARACTERS`].
    pub character: u16,
    /// A monster called into their place, an index into `MONSTERS`: see
    /// `battle/call.rs`.
    pub called: Option<u16>,
    pub name: &'static str,
    pub hp: u16,
    pub max_hp: u16,
    pub mp: u16,
    pub max_mp: u16,
    /// Without gear; see [`Stats::get`].
    pub attack: u16,
    pub defense: u16,
    pub speed: u16,
    /// What they have on: an item per slot, in the order of [`SLOTS`].
    pub gear: [Option<u16>; SLOTS.len()],
    /// Scrolls in their weapon's slots, learning.
    pub scrolls: [Option<Socketed>; MAX_SLOTS],
    /// The bad scroll in their accessory's slot, the Lotus Charm's, being
    /// purified: its AP so far; or a fishing rod's bait.
    pub charm: Option<Socketed>,
    /// How many times they've learnt each skill: spells once, gains again
    /// and again.
    pub learnt: [u8; SKILL_COUNT],
    /// The skills they've learnt out of runes, in the order they did.
    pub own: [Option<Laid>; MOST_OWN],
    /// The runes laid in their weapon's slots: where there are some, the slot
    /// has an `OWN_SCROLL`.
    pub laid: [Option<Laid>; MAX_SLOTS],
    /// The runes on the boards of their armor and their accessory.
    pub pieces: [Option<Laid>; 2],
    /// How at home with each element they are, -50 to 50, in the order of
    /// [`Spell`], then leaf magic (healing, `skills::LEAF`, with no
    /// opposite): spells learn faster and are stronger. Learning one, and
    /// casting it, moves it.
    pub affinity: [i8; 5],
    /// How full their limit break's gauge is, up to [`LIMIT_FULL`], once
    /// they've learnt it.
    pub limit: Option<u8>,
}

impl Stats {
    /// A character as they join the party.
    pub fn new(character: u16) -> Self {
        let def = &CHARACTERS[usize::from(character)];
        let mut stats = Self {
            character,
            called: None,
            name: def.name,
            hp: def.hp,
            max_hp: def.max_hp,
            mp: def.mp,
            max_mp: def.max_mp,
            attack: def.attack,
            defense: def.defense,
            speed: def.speed,
            gear: def.gear,
            scrolls: [None; MAX_SLOTS],
            charm: None,
            learnt: [0; SKILL_COUNT],
            own: [None; MOST_OWN],
            laid: [None; MAX_SLOTS],
            pieces: [None; 2],
            affinity: def.affinity,
            limit: None,
        };
        stats.burn_in();
        // Then theirs in the free slots, with what they've learnt so far.
        let free = stats.scrolls.iter_mut().filter(|s| s.is_none());
        for (slot, &(scroll, ap)) in free.zip(def.scrolls) {
            *slot = Some(Socketed {
                scroll,
                ap,
                gained: 0,
            });
        }
        stats
    }

    /// Their limit break, if they've learnt it; not a monster called.
    pub fn limit_break(&self) -> Option<&'static LimitDef> {
        let def = CHARACTERS[usize::from(self.character)].limit.as_ref()?;
        (self.limit.is_some() && self.called.is_none()).then_some(def)
    }

    /// Whether its gauge is full.
    pub fn at_limit(&self) -> bool {
        self.limit_break().is_some() && self.limit == Some(LIMIT_FULL)
    }

    /// Its gauge `by` fuller, if they've learnt it; whether that fills it.
    pub fn fill_limit(&mut self, by: u32) -> bool {
        let (Some(_), Some(had)) = (self.limit_break(), self.limit) else {
            return false;
        };
        let now = (u32::from(had) + by).min(LIMIT_FULL.into()) as u8;
        self.limit = Some(now);
        had < LIMIT_FULL && now == LIMIT_FULL
    }

    /// A stat with what the gear adds.
    pub fn get(&self, stat: Stat) -> u16 {
        let base = match stat {
            Stat::Attack => self.attack,
            Stat::Defense => self.defense,
            Stat::Speed => self.speed,
            Stat::Luck => match self.monster() {
                Some(def) => def.luck,
                None => CHARACTERS[usize::from(self.character)].luck,
            },
        };
        let worn = self.gear.iter().flatten();
        let gear = worn
            .map(|&item| {
                let def = &ITEMS[usize::from(item)];
                let raised = match def.effect {
                    Effect::Equip(_, raised, n) if raised == stat => n as i32,
                    _ => 0,
                };
                let also = def.also.filter(|&(s, _)| s == stat).map_or(0, |(_, n)| n);
                raised + i32::from(also)
            })
            .sum::<i32>();
        // A bad scroll being purified: its penalty meanwhile.
        let purifying = self.purified().map(|scroll| match ITEMS[scroll].bad {
            Some(Bad::Stat(s, n)) if s == stat => i32::from(n),
            _ => 0,
        });
        let purifying: i32 = purifying.sum();
        let runes = i32::from(self.raised(stat));
        (i32::from(base) + gear + purifying + runes).max(0) as u16
    }

    /// The scrolls in their charm and in their weapon's slots: a bad one there
    /// is being purified.
    fn purified(&self) -> impl Iterator<Item = usize> {
        let slots = self.scrolls.iter().chain([&self.charm]).flatten();
        slots.map(|slot| usize::from(slot.scroll))
    }

    /// The item worn in `slot`.
    pub fn worn(&self, slot: Slot) -> Option<usize> {
        self.gear[slot as usize].map(usize::from)
    }

    /// The scrolls burned into the accessory they wear.
    fn worn_scrolls(&self) -> impl Iterator<Item = &'static ItemDef> {
        let burned = (self.worn(Slot::Accessory)).map_or(&[][..], |item| ITEMS[item].burned);
        burned.iter().map(|&scroll| &ITEMS[usize::from(scroll)])
    }

    /// What those give them, and what runes do the same.
    pub fn passives(&self) -> impl Iterator<Item = Passive> {
        let scrolls = self.worn_scrolls().filter_map(|scroll| scroll.passive);
        scrolls.chain(self.given())
    }

    /// What comes back at each of their turns in battle, in a hundred of
    /// their most: HP, MP.
    pub fn trickle(&self) -> (u16, u16) {
        (self.passives()).fold((0, 0), |(hp, mp), passive| match passive {
            Passive::Hp(n) => (hp + u16::from(n), mp),
            Passive::Mp(n) => (hp, mp + u16::from(n)),
            _ => (hp, mp),
        })
    }

    /// `damage` of `spell`, halved if what they wear resists it.
    pub fn resisted(&self, spell: Spell, damage: u16) -> u16 {
        match self.passives().any(|p| p == Passive::Resist(spell)) {
            true => damage.div_ceil(2),
            false => damage,
        }
    }

    /// The most HP they can have, with what they wear.
    pub fn most_hp(&self) -> u16 {
        self.with_worn(Growth::MaxHp, self.max_hp)
    }

    /// The most MP they can have, with what they wear.
    pub fn most_mp(&self) -> u16 {
        self.with_worn(Growth::MaxMp, self.max_mp)
    }

    /// `most` of `growth`, and what the scrolls they wear add to it.
    fn with_worn(&self, growth: Growth, most: u16) -> u16 {
        let more = self.worn_scrolls().filter_map(|scroll| scroll.more());
        let more = more.filter(|&(g, _)| g == growth).map(|(_, n)| n);
        most.saturating_add(more.sum())
            .saturating_add(self.grown(growth))
    }

    /// With a Leak Scroll in what they wear, burned in or being purified,
    /// one in how many of their turns in battle they lose 1 MP; the worst,
    /// with two.
    pub fn leak(&self) -> Option<u8> {
        let worn = self.gear.iter().flatten();
        let burned = worn.flat_map(|&item| ITEMS[usize::from(item)].burned);
        let burned = burned.map(|&scroll| usize::from(scroll));
        let scrolls = burned.chain(self.purified());
        let leaks = scrolls.filter_map(|scroll| match ITEMS[scroll].bad {
            Some(Bad::Leak(n)) => Some(n),
            _ => None,
        });
        leaks.min()
    }

    /// Chance in a hundred that their gear strikes back when they're hit.
    pub fn counter(&self) -> u8 {
        let chances = self
            .gear
            .iter()
            .flatten()
            .map(|&i| ITEMS[usize::from(i)].counter);
        let gear = chances.fold(0, u8::saturating_add);
        (u16::from(gear) + self.counters()).min(100) as u8
    }

    /// MP back for each blow they parry, by their gear.
    pub fn parry(&self) -> u16 {
        let gear = self.gear.iter().flatten();
        let gear: u16 = gear.map(|&i| u16::from(ITEMS[usize::from(i)].parry)).sum();
        gear + self.parries()
    }

    /// Why what's in `slot` won't come off, if it won't: it's cursed, or a bad
    /// scroll is stuck in it, which only takes time.
    pub fn clings(&self, slot: Slot) -> Option<&'static str> {
        let stuck = slot == Slot::Weapon && (0..self.scrolls.len()).any(|n| self.stuck(n));
        match self.worn(slot).is_some_and(cursed) {
            true => Some("It won't come off!"),
            false => stuck.then_some(STUCK),
        }
    }

    /// Takes off what's in `slot`, back into `inventory`, unless it won't
    /// come off. Whether it did.
    pub fn unequip(&mut self, inventory: &mut [u8], slot: Slot) -> bool {
        if self.clings(slot).is_some() {
            return false;
        }
        self.take_off(inventory, slot)
    }

    /// Takes off anything cursed they wear, back into `inventory`, and out a
    /// bad scroll that's stuck: the curse lifted. Whether there was anything.
    pub fn lift_curse(&mut self, inventory: &mut [u8]) -> bool {
        let stuck = |s: &mut Socketed| ITEMS[usize::from(s.scroll)].bad.is_some();
        let mut freed = false;
        for slot in &mut self.scrolls {
            if let Some(bad) = slot.take_if(stuck) {
                add(inventory, bad.scroll.into(), 1);
                freed = true;
            }
        }
        let cursed = SLOTS
            .iter()
            .filter(|&&slot| self.worn(slot).is_some_and(cursed));
        let slots: heapless::Vec<Slot, { SLOTS.len() }> = cursed.copied().collect();
        for &slot in &slots {
            self.take_off(inventory, slot);
        }
        freed || !slots.is_empty()
    }

    /// Takes off what's in `slot`, back into `inventory`, cursed or not.
    fn take_off(&mut self, inventory: &mut [u8], slot: Slot) -> bool {
        // A weapon's scrolls come out with it, their progress lost; a
        // charm's too.
        match slot {
            Slot::Weapon => self.unsocket_all(inventory),
            Slot::Accessory => self.purify(inventory, None),
            Slot::Armor => {}
        }
        self.clear_piece(inventory, slot);
        let Some(item) = self.gear[slot as usize].take() else {
            return false;
        };
        add(inventory, item.into(), 1);
        // The HP and MP it gave go with it.
        (self.hp, self.mp) = (self.hp.min(self.most_hp()), self.mp.min(self.most_mp()));
        true
    }

    /// Raises max HP (and HP with it) or a stat by `n`, for good.
    fn grow(&mut self, growth: Growth, n: u16) {
        let stat = match growth {
            Growth::MaxHp => {
                self.hp = self.hp.saturating_add(n);
                &mut self.max_hp
            }
            Growth::MaxMp => {
                self.mp = self.mp.saturating_add(n);
                &mut self.max_mp
            }
            Growth::Stat(Stat::Attack) => &mut self.attack,
            Growth::Stat(Stat::Defense) => &mut self.defense,
            Growth::Stat(Stat::Speed) => &mut self.speed,
            // Never grown: it comes from accessories.
            Growth::Stat(Stat::Luck) => return,
        };
        *stat = stat.saturating_add(n);
    }

    /// Whether `item` is their favorite food.
    pub fn loves(&self, item: usize) -> bool {
        self.called.is_none()
            && CHARACTERS[usize::from(self.character)].favorite == Some(item as u16)
    }

    /// How much HP item `item` gives them, before their max cuts it: half
    /// as much again if it's their favorite. `None` if it gives none.
    pub fn heal_of(&self, item: usize) -> Option<u16> {
        let heal = match ITEMS[item].effect {
            Effect::Heal(hp) | Effect::HealAll(hp) | Effect::Revive(hp) => hp,
            Effect::HealFull => self.most_hp(),
            _ => return None,
        };
        Some(match self.loves(item) {
            true => heal.saturating_add(heal / 2),
            false => heal,
        })
    }

    /// What item `item` would do: the stat it changes, its value now and
    /// after. `None` for what's only for battles, and keys, and for gear
    /// that isn't known.
    pub fn effect_of(&self, item: usize) -> Option<(&'static str, u16, u16)> {
        if ITEMS[item].unknown.is_some() {
            return None;
        }
        let heal = match ITEMS[item].effect {
            Effect::Heal(_) | Effect::HealAll(_) | Effect::HealFull => self.heal_of(item)?,
            Effect::Revive(_) => {
                let after = match self.hp {
                    0 => self.heal_of(item)?.min(self.most_hp()),
                    hp => hp,
                };
                return Some(("HP", self.hp, after));
            }
            Effect::Mp(mp) => {
                let after = match self.hp {
                    0 => self.mp,
                    _ => self.mp.saturating_add(mp).min(self.most_mp()),
                };
                return Some(("MP", self.mp, after));
            }
            Effect::Equip(slot, stat, _) => {
                let mut geared = *self;
                geared.gear[slot as usize] = Some(item as u16);
                return Some((stat.label(), self.get(stat), geared.get(stat)));
            }
            // Max HP up raises HP as much, which fits the window better.
            Effect::Grow(growth, n) => {
                let mut grown = *self;
                grown.grow(growth, n);
                let of = |s: &Stats| match growth {
                    Growth::MaxHp => s.hp,
                    Growth::MaxMp => s.mp,
                    Growth::Stat(stat) => s.get(stat),
                };
                return Some((growth.short(), of(self), of(&grown)));
            }
            Effect::Key
            | Effect::Scroll
            | Effect::Flee
            | Effect::Spell(..)
            | Effect::Blast(_)
            | Effect::Seed
            | Effect::Script => return None,
        };
        // The fallen need reviving first.
        let after = match self.hp {
            0 => 0,
            hp => hp.saturating_add(heal).min(self.most_hp()),
        };
        Some(("HP", self.hp, after))
    }

    /// The stat `item`, gear that isn't known, would change, and what it is
    /// now; not an accessory, which might change any.
    pub fn unsure_of(&self, item: usize) -> Option<(&'static str, u16)> {
        match ITEMS[item].effect {
            Effect::Equip(Slot::Weapon | Slot::Armor, stat, _) if ITEMS[item].unknown.is_some() => {
                Some((stat.label(), self.get(stat)))
            }
            _ => None,
        }
    }

    /// What else putting `item` in `slot` changes (`None`: taking off
    /// what's there), besides the stat the piece put on or taken off
    /// raises: each other stat now and after, with the piece it comes
    /// from, the new one for its own other stat, or else the old one.
    /// Nothing for one that isn't known.
    pub fn side_effects(
        &self,
        slot: Slot,
        item: Option<usize>,
    ) -> heapless::Vec<(usize, &'static str, u16, u16), 2> {
        if item.is_some_and(|item| ITEMS[item].unknown.is_some()) {
            return heapless::Vec::new();
        }
        let old = self.worn(slot);
        let raised = |item: usize| match ITEMS[item].effect {
            Effect::Equip(_, stat, _) => Some(stat),
            _ => None,
        };
        let main = item.or(old).and_then(raised);
        let mut changed = *self;
        changed.gear[slot as usize] = item.map(|item| item as u16);
        // A charm's scroll comes out with it.
        if slot == Slot::Accessory {
            changed.charm = None;
        }
        STATS
            .into_iter()
            .filter(|&stat| Some(stat) != main)
            .filter_map(|stat| {
                let (now, after) = (self.get(stat), changed.get(stat));
                let own = item.filter(|&i| ITEMS[i].also.is_some_and(|(s, _)| s == stat));
                (now != after).then_some((own.or(old)?, stat.label(), now, after))
            })
            .collect()
    }

    /// Whether they won't put on `item`, a cursed weapon, or put a bad scroll
    /// in one: those most at home in leaf magic (on a tie too) can't stand
    /// them, even if it isn't known what it is. One already on stays.
    pub fn refuses(&self, item: usize) -> bool {
        let what = known(item);
        let foul = match ITEMS[item].effect {
            Effect::Equip(Slot::Weapon, ..) => cursed(what),
            Effect::Scroll => ITEMS[what].bad.is_some(),
            _ => false,
        };
        foul && crate::skills::leaning(self).any(|home| home == crate::skills::LEAF)
    }

    /// What they say to it, a line of theirs picked by `dice`; or, without
    /// any, what they do.
    pub fn refusal(&self, dice: u32) -> Message {
        let lines = CHARACTERS[usize::from(self.character)].refuses;
        let mut message = Message::new();
        let _ = match lines.len() {
            0 => write!(message, "{} refuses to equip it.", self.name),
            n => write!(message, "{}: {}", self.name, lines[dice as usize % n]),
        };
        message
    }

    /// Uses one of item `item` from `inventory`, if it would do anything;
    /// one that heals all, only on this one: see [`use_on`].
    pub fn use_item(&mut self, inventory: &mut [u8], item: usize) -> Message {
        let mut message = Message::new();
        if inventory[item] == 0 {
            return message;
        }
        if let Effect::Equip(slot, ..) = ITEMS[item].effect {
            return self.put_on(inventory, item, slot);
        }
        let Some((_, now, after)) = self.effect_of(item) else {
            let _ = message.push_str("Keep it for later.");
            return message;
        };
        if let (Effect::Grow(..), Some(_)) = (ITEMS[item].effect, self.called) {
            let _ = message.push_str("It would be wasted.");
        } else if let Effect::Grow(growth, n) = ITEMS[item].effect {
            self.grow(growth, n);
            inventory[item] -= 1;
            let _ = write!(message, "{} +{n} for good!", growth.label());
        } else if let Effect::Mp(_) = ITEMS[item].effect {
            if after == now {
                let full = if self.hp == 0 {
                    "Needs reviving first."
                } else {
                    "MP is full."
                };
                let _ = message.push_str(full);
            } else {
                self.mp = after;
                inventory[item] -= 1;
                let _ = write!(message, "+{} MP", after - now);
            }
        } else if after == now {
            let _ = message.push_str(match ITEMS[item].effect {
                Effect::Revive(_) => "Still standing.",
                _ if now == 0 => "Needs reviving first.",
                _ => "HP is full.",
            });
        } else {
            self.hp = after;
            inventory[item] -= 1;
            // Bait is edible, just about.
            let yuck = if item == crate::assets::BAIT {
                "Yuck! "
            } else {
                ""
            };
            let loves = if self.loves(item) { "Loves it! " } else { "" };
            let _ = write!(message, "{yuck}{loves}+{} HP", after - now);
        }
        message
    }

    /// Puts on `item`, one of those in `inventory`, in `slot`, unless it
    /// isn't for them, or what's there won't come off. If it wasn't known
    /// what it is, it is now.
    fn put_on(&mut self, inventory: &mut [u8], item: usize, slot: Slot) -> Message {
        let mut message = Message::new();
        if let Some(only) = ITEMS[item].only
            && !ITEMS[item].fits(self)
        {
            let _ = only.told(&mut message, "wear");
            return message;
        }
        if self.refuses(item) {
            return self.refusal(0);
        }
        // What was on goes back in the bag, unless it's cursed.
        if let Some(why) = self.clings(slot) {
            let _ = message.push_str(why);
            return message;
        }
        self.unequip(inventory, slot);
        let what = known(item);
        self.gear[slot as usize] = Some(what as u16);
        self.burn_in();
        inventory[item] -= 1;
        if what != item {
            let _ = write!(message, "{}!", ITEMS[what].name);
        }
        let _ = match (cursed(what), what != item) {
            (true, true) => write!(message, " It won't let go of {}!", self.name),
            (true, false) => write!(message, "It won't let go of {}!", self.name),
            (false, true) => Ok(()),
            (false, false) => message.write_str("Equipped."),
        };
        message
    }
}

/// Uses one of item `item` from `inventory` on party member `who`, or on
/// everyone if it heals all, if it would do anything: what to say after.
pub fn use_on(party: &mut [Stats], who: usize, inventory: &mut [u8], item: usize) -> Message {
    let Effect::HealAll(_) = ITEMS[item].effect else {
        return party[who].use_item(inventory, item);
    };
    let mut message = Message::new();
    if inventory[item] == 0 {
        return message;
    }
    let mut healed = false;
    for stats in party.iter_mut() {
        if let Some((_, now, after)) = stats.effect_of(item) {
            stats.hp = after;
            healed |= after > now;
        }
    }
    if healed {
        inventory[item] -= 1;
        let _ = message.push_str("Everyone feels better.");
    } else {
        let _ = message.push_str("HP is full.");
    }
    message
}
