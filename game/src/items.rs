//! Items (defined in `items.lisp`) and the player's stats.

use core::fmt::Write;

use crate::{
    assets::{
        BOOST_FOCUS, BOOST_GUARD, BOOST_HASTE, BOOST_POWER, BOOST_REGEN, CHARACTERS, ITEMS,
        SKILL_COUNT, SKILLS, Sheet,
    },
    skills::{Kind, MAX_SLOTS, Socketed},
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
    /// Hidden, for gear: chance in a hundred of striking back when hit.
    pub counter: u8,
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
    /// Burned into an accessory, what it gives whoever wears it.
    pub passive: Option<Passive>,
    /// The Empty Scroll: in a catching accessory's slot, it turns into the
    /// scroll of a monster's spell or technique that hits the wearer.
    pub empty: bool,
    /// An accessory whose slot takes only the Empty Scroll.
    pub catches: bool,
    /// Bait for fishing, and which fish go for it.
    pub bait: Option<Bait>,
    /// A rod: an accessory whose slot takes only bait, which it fishes
    /// with, worn.
    pub rod: bool,
    /// Gear only some can wear.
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
}

/// Which fish go for a bait.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[allow(dead_code)] // which are made depends on items.lisp
pub enum Bait {
    /// Any fish.
    Any,
    /// Only big ones, from farther.
    Big,
}

/// What a dark scroll does to whoever wears it, burned into their weapon.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[allow(dead_code)] // which are made depends on items.lisp
pub enum Curse {
    /// Techniques cost this many times their MP, in HP, and no MP.
    Blood(u8),
    /// One in this many of the HP their blows take comes back at them.
    Recoil(u8),
}

/// What a scroll gives whoever wears it, burned into an accessory, where
/// in a weapon it teaches.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[allow(dead_code)] // which are made depends on items.lisp
pub enum Passive {
    /// At each of their turns in battle, so much in a hundred of their
    /// most HP or MP back.
    Hp(u8),
    Mp(u8),
    /// This element's damage halved.
    Resist(Spell),
    /// A monster's spell bounced back at it, so many times in a hundred.
    Mirror(u8),
    /// A dish's boost as a battle starts.
    Boost(Boost),
    /// The monsters' HP bars.
    Scan,
}

impl Passive {
    /// In a few words, for the menu.
    fn write(self, w: &mut impl Write) -> core::fmt::Result {
        match self {
            Passive::Hp(n) => write!(w, "HP +{n}% a turn"),
            Passive::Mp(n) => write!(w, "MP +{n}% a turn"),
            Passive::Resist(spell) => write!(w, "half {} damage", spell.name()),
            Passive::Mirror(n) => write!(w, "{n}% of spells bounce"),
            Passive::Boost(boost) => write!(w, "{} at the start", boost.name()),
            Passive::Scan => w.write_str("foes' HP bars"),
        }
    }
}

/// What a bad scroll does to whoever wears it, burned into an accessory.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[allow(dead_code)] // which are made depends on items.lisp
pub enum Bad {
    /// One in this many of their turns in battle, 1 MP lost.
    Leak(u8),
    /// So much off a stat, folded into the piece's at build.
    Stat(Stat, i8),
}

/// Whether `item` is cursed: a dark scroll burned into it. Worn, it won't
/// come off.
pub fn cursed(item: usize) -> bool {
    ITEMS[item]
        .burned
        .iter()
        .any(|&s| ITEMS[usize::from(s)].curse.is_some())
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Effect {
    Heal(u16),
    /// All of one's HP.
    HealFull,
    /// So much HP to everyone in the party, see [`use_on`].
    HealAll(u16),
    /// A fallen one back on their feet with so much HP; other healing
    /// doesn't reach the fallen.
    Revive(u16),
    /// So much MP to one of the party, standing.
    Mp(u16),
    /// Kept for a script to take, like a key.
    Key,
    /// Only goes in a weapon's slot, to learn its skill from.
    Scroll,
    /// Gets the party away from a battle, not a boss's.
    Flee,
    /// Worn in a slot, raising a stat.
    Equip(Slot, Stat, u16),
    /// In battle, a spell at one monster.
    Spell(Spell, u16),
    /// In battle, so much damage to every monster, whatever its defense
    /// and element.
    Blast(u16),
    /// Planted in a garden, grows so many of an item overnight.
    Seed(u16, u8),
    /// Used from the menu, turns into one of these, by how often, out of
    /// their sum (a card only with the Cards).
    Random(&'static [(Gain, u8)]),
    /// Eaten, raises max HP or a stat by so much, for good: like gear, but
    /// it stays, in battle too.
    Grow(Growth, u16),
}

/// What a dish raises for good.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Growth {
    MaxHp,
    MaxMp,
    Stat(Stat),
}

impl Growth {
    pub fn label(self) -> &'static str {
        match self {
            Growth::MaxHp => "Max HP",
            Growth::MaxMp => "Max MP",
            Growth::Stat(stat) => stat.label(),
        }
    }

    /// Short, for lists: "HP", "ATK".
    pub fn short(self) -> &'static str {
        match self {
            Growth::MaxHp => "HP",
            Growth::MaxMp => "MP",
            Growth::Stat(stat) => stat.label(),
        }
    }
}

/// What a cooked dish does in battle besides healing, for a few of the
/// eater's turns.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Boost {
    /// Turns come twice as often.
    Haste,
    /// Half as much defense again.
    Guard,
    /// Half as much attack again.
    Power,
    /// A tenth of their HP back at each turn.
    Regen,
    /// More critical hits.
    Focus,
}

impl Boost {
    /// Its icon, after a dish's effect in the menu, and in battle.
    pub fn icon(self) -> &'static Sheet {
        match self {
            Boost::Haste => &BOOST_HASTE,
            Boost::Guard => &BOOST_GUARD,
            Boost::Power => &BOOST_POWER,
            Boost::Regen => &BOOST_REGEN,
            Boost::Focus => &BOOST_FOCUS,
        }
    }

    pub fn name(self) -> &'static str {
        match self {
            Boost::Haste => "Haste",
            Boost::Guard => "Guard",
            Boost::Power => "Power",
            Boost::Regen => "Regen",
            Boost::Focus => "Focus",
        }
    }
}

/// So much damage to one foe, whatever its defense, each with its own look
/// and sound.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Spell {
    Fire,
    Ice,
    Thunder,
    Rock,
}

impl Spell {
    pub fn name(self) -> &'static str {
        match self {
            Spell::Fire => "fire",
            Spell::Ice => "ice",
            Spell::Thunder => "thunder",
            Spell::Rock => "rock",
        }
    }

    /// The element it's strong against what's at home in: fire and ice,
    /// thunder and rock.
    pub fn opposite(self) -> Spell {
        match self {
            Spell::Fire => Spell::Ice,
            Spell::Ice => Spell::Fire,
            Spell::Thunder => Spell::Rock,
            Spell::Rock => Spell::Thunder,
        }
    }
}

/// Where gear is worn, one piece each.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Slot {
    Weapon,
    Armor,
    Accessory,
}

pub const SLOTS: [Slot; 3] = [Slot::Weapon, Slot::Armor, Slot::Accessory];

impl Slot {
    pub fn name(self) -> &'static str {
        match self {
            Slot::Weapon => "Weapon",
            Slot::Armor => "Armor",
            Slot::Accessory => "Accessory",
        }
    }
}

/// A stat gear can raise.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Stat {
    Attack,
    Defense,
    Speed,
    /// How likely strikes land, against a foe's; from accessories.
    Luck,
}

pub const STATS: [Stat; 4] = [Stat::Attack, Stat::Defense, Stat::Speed, Stat::Luck];

impl Stat {
    pub fn label(self) -> &'static str {
        match self {
            Stat::Attack => "ATK",
            Stat::Defense => "DEF",
            Stat::Speed => "SPD",
            Stat::Luck => "LUK",
        }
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
                | Effect::Seed(..)
                | Effect::Random(_)
        )
    }

    /// What a shop pays for one.
    pub fn sell_price(&self) -> Option<u16> {
        self.price.map(|price| (price / 2).max(1))
    }

    /// What it does, e.g. "Restores 10 HP" or "Weapon ATK +4"; hidden
    /// effects stay hidden.
    pub fn write_effect(&self, w: &mut impl Write) {
        let _ = match self.effect {
            Effect::Heal(hp) => write!(w, "Restores {hp} HP"),
            Effect::HealFull => w.write_str("Restores all HP"),
            Effect::HealAll(hp) => write!(w, "Everyone +{hp} HP"),
            Effect::Revive(hp) => write!(w, "Revives, {hp} HP"),
            Effect::Mp(mp) => write!(w, "Restores {mp} MP"),
            Effect::Key => w.write_str("Key item"),
            // A dark one, what it does to whoever wears it.
            Effect::Scroll if let Some(curse) = self.curse => match curse {
                Curse::Blood(n) => write!(w, "Techs cost {n}x MP, in HP"),
                Curse::Recoil(n) => write!(w, "1/{n} of blows comes back"),
            },
            // A bad one, what it does while it's worn.
            Effect::Scroll if let Some(bad) = self.bad => match bad {
                Bad::Leak(n) => write!(w, "1/{n} turns: -1 MP"),
                Bad::Stat(stat, n) => write!(w, "{} {n}", stat.label()),
            },
            Effect::Scroll if self.ap_times > 1 => {
                write!(w, "{}x AP for the other slot", self.ap_times)
            }
            Effect::Scroll if self.empty => w.write_str("Takes in a foe's skill"),
            Effect::Scroll => match self.teaches.map(|s| SKILLS[usize::from(s)].kind) {
                Some(Kind::Gain(growth, n)) => write!(w, "Learn {} +{n}", growth.short()),
                _ => w.write_str("Goes in a weapon"),
            },
            Effect::Flee => w.write_str("Escape battle or mine"),
            Effect::Spell(spell, n) => write!(w, "{n} {} damage", spell.name()),
            Effect::Blast(n) => write!(w, "{n} damage to all foes"),
            Effect::Seed(..) => w.write_str("Plant it in soil"),
            Effect::Random(_) => w.write_str("Open it and see"),
            // Nothing of its own: a slot to purify in.
            Effect::Equip(Slot::Accessory, _, 0) if self.catches => {
                w.write_str("Catches a foe's skill")
            }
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
            let _ = write!(w, ", {} only", only.whom);
        }
    }

    /// Whether `character`, an index into `CHARACTERS`, can wear it.
    pub fn fits(&self, character: u16) -> bool {
        self.only.is_none_or(|only| only.who.contains(&character))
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

/// One of `choices` by how often, out of their sum; a card only with the
/// Cards to keep it in (`case`).
pub fn pick(choices: &[(Gain, u8)], case: bool, rng: &mut u32) -> Option<Gain> {
    let can = |&&(gain, _): &&(Gain, u8)| case || !matches!(gain, Gain::Card(_));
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
pub type Message = heapless::String<40>;

/// Most characters in the party, like in Chrono Trigger.
pub const MAX_PARTY: usize = 3;
pub type Party = heapless::Vec<Stats, MAX_PARTY>;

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
}

/// Whom a piece of gear is for, if not for everyone.
#[derive(Clone, Copy)]
pub struct Only {
    /// What they're called: "girls", or a name.
    pub whom: &'static str,
    /// Which characters, indexes into `CHARACTERS`.
    pub who: &'static [u16],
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
    /// purified: its AP so far.
    pub charm: Option<Socketed>,
    /// How many times they've learnt each skill: spells once, gains again
    /// and again.
    pub learnt: [u8; SKILL_COUNT],
    /// How at home with each element they are, -50 to 50, in the order of
    /// [`Spell`], then leaf magic (healing, `skills::LEAF`, with no
    /// opposite): spells learn faster and are stronger. Learning one, and
    /// casting it, moves it.
    pub affinity: [i8; 5],
}

impl Stats {
    /// A character as they join the party.
    pub fn new(character: u16) -> Self {
        let def = &CHARACTERS[usize::from(character)];
        let mut stats = Self {
            character,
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
            affinity: def.affinity,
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

    /// A stat with what the gear adds.
    pub fn get(&self, stat: Stat) -> u16 {
        let base = match stat {
            Stat::Attack => self.attack,
            Stat::Defense => self.defense,
            Stat::Speed => self.speed,
            Stat::Luck => CHARACTERS[usize::from(self.character)].luck,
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
        let purifying = match self.charm.and_then(|c| ITEMS[usize::from(c.scroll)].bad) {
            Some(Bad::Stat(s, n)) if s == stat => i32::from(n),
            _ => 0,
        };
        (i32::from(base) + gear + purifying).max(0) as u16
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

    /// What those give them.
    pub fn passives(&self) -> impl Iterator<Item = Passive> {
        self.worn_scrolls().filter_map(|scroll| scroll.passive)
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
    }

    /// With a Leak Scroll in what they wear, burned in or being purified,
    /// one in how many of their turns in battle they lose 1 MP; the worst,
    /// with two.
    pub fn leak(&self) -> Option<u8> {
        let worn = self.gear.iter().flatten();
        let burned = worn.flat_map(|&item| ITEMS[usize::from(item)].burned);
        let purifying = self.charm.map(|c| c.scroll);
        let scrolls = burned.copied().chain(purifying);
        let leaks = scrolls.filter_map(|scroll| match ITEMS[usize::from(scroll)].bad {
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
        chances.fold(0, u8::saturating_add).min(100)
    }

    /// Takes off what's in `slot`, back into `inventory`, unless it's
    /// cursed. Whether it came off.
    pub fn unequip(&mut self, inventory: &mut [u8], slot: Slot) -> bool {
        if self.worn(slot).is_some_and(cursed) {
            return false;
        }
        self.take_off(inventory, slot)
    }

    /// Takes off anything cursed they wear, back into `inventory`: the
    /// curse lifted. Whether there was anything.
    pub fn lift_curse(&mut self, inventory: &mut [u8]) -> bool {
        let cursed = SLOTS
            .iter()
            .filter(|&&slot| self.worn(slot).is_some_and(cursed));
        let slots: heapless::Vec<Slot, { SLOTS.len() }> = cursed.copied().collect();
        for &slot in &slots {
            self.take_off(inventory, slot);
        }
        !slots.is_empty()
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
        CHARACTERS[usize::from(self.character)].favorite == Some(item as u16)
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
    /// after. `None` for what's only for battles, and keys.
    pub fn effect_of(&self, item: usize) -> Option<(&'static str, u16, u16)> {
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
            | Effect::Seed(..)
            | Effect::Random(_) => return None,
        };
        // The fallen need reviving first.
        let after = match self.hp {
            0 => 0,
            hp => hp.saturating_add(heal).min(self.most_hp()),
        };
        Some(("HP", self.hp, after))
    }

    /// What else putting `item` in `slot` changes (`None`: taking off
    /// what's there), besides the stat the piece put on or taken off
    /// raises: each other stat now and after, with the piece it comes
    /// from, the new one for its own other stat, or else the old one.
    pub fn side_effects(
        &self,
        slot: Slot,
        item: Option<usize>,
    ) -> heapless::Vec<(usize, &'static str, u16, u16), 2> {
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

    /// Whether they won't put on `item`, a cursed weapon: those most at home
    /// in leaf magic (on a tie too) can't stand one. One already on stays.
    pub fn refuses(&self, item: usize) -> bool {
        matches!(ITEMS[item].effect, Effect::Equip(Slot::Weapon, ..))
            && cursed(item)
            && crate::skills::leaning(self).any(|home| home == crate::skills::LEAF)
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
        let Some((_, now, after)) = self.effect_of(item) else {
            let _ = message.push_str("Keep it for later.");
            return message;
        };
        if let Effect::Grow(growth, n) = ITEMS[item].effect {
            self.grow(growth, n);
            inventory[item] -= 1;
            let _ = write!(message, "{} +{n} for good!", growth.label());
        } else if let Effect::Equip(slot, ..) = ITEMS[item].effect {
            if let Some(only) = ITEMS[item].only
                && !ITEMS[item].fits(self.character)
            {
                let _ = write!(message, "Only {} can wear it.", only.whom);
                return message;
            }
            if self.refuses(item) {
                return self.refusal(0);
            }
            // What was on goes back in the bag, unless it's cursed.
            if !self.unequip(inventory, slot) && self.worn(slot).is_some() {
                let _ = message.push_str("It won't come off!");
                return message;
            }
            self.gear[slot as usize] = Some(item as u16);
            self.burn_in();
            inventory[item] -= 1;
            if cursed(item) {
                let _ = write!(message, "It won't let go of {}!", self.name);
            } else {
                let _ = message.push_str("Equipped.");
            }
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

/// Something gained, for a note: "Got Potion", "Got Slime card".
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Gain {
    /// Index into `ITEMS`.
    Item(usize),
    /// Index into `CARDS`.
    Card(usize),
    /// Cards of more than one kind at once.
    Cards,
}
