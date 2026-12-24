//! `items.lisp`: items, gear and scrolls, and what they do.

use crate::{
    party::Character,
    read::{Expr, ascii, form, int, read, string, symbol},
    skills::{Skill, SkillKind, Spell},
};

/// What an item does.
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
    pub(crate) fn named(name: &str) -> Option<Boost> {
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

/// An item, as `items.lisp` has it.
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
