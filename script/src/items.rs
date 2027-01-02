//! `items.lisp`: items, gear and scrolls, and what they do.

use defs::{
    Bad, Bait, Board, Boost, Curse, Effect, Growth, Kind, MOST_ROWS, Passive, Row, Rune, SOUNDS,
    Slot, Spell, Stat, Status,
};

use crate::{
    party::Character,
    read::{Expr, ascii, form, int, once_each, read, string, symbol},
    skills::Skill,
};

/// An item, as `items.lisp` has it.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Item {
    /// Name used in scripts.
    pub id: String,
    /// Name shown in the game.
    pub name: String,
    /// Image file.
    pub icon: String,
    pub effect: Effect,
    /// What grows of it, by id, `(grows turnip)`, and how many, `(yield n)`.
    pub grows: Option<String>,
    pub yields: Option<u8>,
    /// The kinds it says it's of, `(kind food)`, see [`Item::is`].
    pub kinds: Vec<String>,
    /// Its script, `(on interact …)`, for one that does as it says: see
    /// [`item_script`](crate::item_script).
    pub script: Option<Expr>,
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
    /// Hidden, for weapons: the element an Attack's in, `(element fire)`.
    pub element: Option<Spell>,
    /// Hidden, for weapons: what an Attack leaves on a monster, and how
    /// often in a hundred, `(inflicts poison n)`.
    pub inflicts: Option<(Status, u8)>,
    /// Hidden, for weapons: how much of an Attack's damage comes back as
    /// HP, in a hundred, `(drains n)`.
    pub drains: u8,
    /// For a weapon: how its Attacks play out, from `anims.lisp`, if not as
    /// everyone's, `(anim name)`.
    pub anim: Option<String>,
    /// For weapons: the colours its metal and its strike are drawn in
    /// instead, light, middle and dark, `(tint "ffecaa" "f68c42" "c44236")`.
    pub tint: Option<[u32; 3]>,
    /// For weapons: what it's forged from, `(forged katana flam-card 200)`.
    pub forged: Option<Recipe>,
    /// For weapons: what a forge makes instead of another, by id, from a
    /// card at this level or up, `(finer flam-katana 2)`.
    pub finer: Option<(String, u8)>,
    /// For a dish: what it's made of by the cookbook, two things by id, each
    /// pair another way, `(cooked (onigiri fish) …)`.
    pub cooked: Vec<(String, String)>,
    /// Hidden, for gear: chance in a hundred of striking back when hit.
    pub counter: u8,
    /// MP back for each blow they parry, by `(parry n)`.
    pub parry: u8,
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
    /// How many of a scroll teach a monster its skill, `(lesson n)`.
    pub lesson: Option<u8>,
    /// A scroll burned into an accessory for HP or MP back in battle,
    /// instead of teaching anything.
    pub passive: Option<Passive>,
    /// The Empty Scroll, `(empty)`: in a weapon's slot, it turns into the
    /// scroll of a foe's skill that hits who holds it.
    pub empty: bool,
    /// How big one caught is, in cm, `(size from to)`.
    pub size: Option<(u8, u8)>,
    /// Bait for fishing, `(bait)`, and which fish go for it.
    pub bait: Option<Bait>,
    /// A rod, an accessory whose slot takes only bait, `(accessory
    /// (bait))`.
    pub rod: bool,
    /// Gear only some can wear, or a scroll only some can learn from,
    /// `(only …)`.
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
    /// For a scroll: the runes it's written in, row by row, what it teaches's, see
    /// [`burn_in`], or if that's nothing its own, `(runes "rt rw" …)`.
    pub runes: Vec<Row>,
    /// Gear or a scroll that isn't known yet: what it is, by id. See
    /// [`unknowns`].
    pub unknown: Option<String>,
    /// For a weapon: its slots' boards, row by row, each place with its colour,
    /// if runes of that colour are at home there, `(board "#b" "y#" …)` for
    /// each; those it doesn't have are three plain rows. For another piece: the one
    /// it has, if it does.
    pub boards: Vec<Vec<[Option<u8>; defs::ACROSS]>>,
    /// A rune, on its own; or several in one piece, in a line: see [`add_runes`].
    pub rune: Option<Rune>,
    pub joined: Vec<Row>,
}

/// What the id of gear, or a scroll, that isn't known yet starts with, then the id of
/// what it is: `unknown:dew-ring`.
pub const UNKNOWN: &str = "unknown:";

/// What shops ask for gear that isn't known, whatever it is: its own price
/// would tell.
const UNKNOWN_PRICE: u16 = 100;

/// The gear among `items` that's `wanted`, by id, and scrolls that go in a
/// weapon's slot, or would be taken for one that does, bad ones: each as
/// long as it isn't known what it is, only what it's worn as, and by whom.
pub fn unknowns(items: &[Item], wanted: impl Fn(&str) -> bool) -> Vec<Item> {
    let made = |item: &Item| {
        let (name, effect) = match item.effect {
            Effect::Equip(slot, stat, _) => (slot.name(), Effect::Equip(slot, stat, 0)),
            Effect::Scroll if item.teaches.is_some() || item.bad.is_some() => {
                ("Scroll", Effect::Scroll)
            }
            _ => return None,
        };
        Some(Item {
            id: format!("{UNKNOWN}{}", item.id),
            name: name.to_owned(),
            icon: format!("Gear/Unknown{name}.png"),
            effect,
            description: "Who knows what.".to_owned(),
            price: Some(UNKNOWN_PRICE),
            most: 99,
            only: item.only.clone(),
            unknown: Some(item.id.clone()),
            ..Item::default()
        })
    };
    let wanted = items.iter().filter(|item| wanted(&item.id));
    wanted.filter_map(made).collect()
}

/// What a rune's id starts with, as an item, then its letters: `rune-rt`.
pub const RUNE: &str = "rune-";

/// Each rune as an item, for scripts to give, to ask for and to sell as they do
/// the rest: the single ones in the order of their numbers, then those in one
/// piece there are among `items`, last of them all. In the bag they're in the
/// Runes.
pub fn add_runes(items: &mut Vec<Item>) {
    items.extend((0..Rune::COUNT as u8).map(Rune).map(|rune| Item {
        name: "Rune".to_owned(),
        rune: Some(rune),
        ..rune_item(&[[Some(rune), None]])
    }));
    items.sort_by_key(|item| !item.joined.is_empty());
}

/// Those on `rows`, in one piece, as an item, called as they sound: `rune-rt-rw`,
/// a "Rami", down a column; bent, those beside each other in one,
/// `rune-rt-rwrx`, and `_` where there's none before one: `rune-_rt-rwrx`.
fn rune_item(rows: &[Row]) -> Item {
    let letters: Vec<String> = (rows.iter())
        .map(|row| match row {
            [None, Some(rune)] => format!("_{}", String::from_iter(rune.letters())),
            row => (row.iter().flatten().flat_map(|rune| rune.letters())).collect(),
        })
        .collect();
    let runes = rows.iter().flatten().flatten();
    let mut name: String = runes.map(|rune| SOUNDS[rune.sign()]).collect();
    name[..1].make_ascii_uppercase();
    Item {
        id: format!("{RUNE}{}", letters.join("-")),
        name,
        description: "A piece of a scroll.".to_owned(),
        kinds: vec!["rune".to_owned()],
        most: 99,
        ..Item::default()
    }
}

/// The rows of a `(joined rt rw …)`, a rune each; or of a bent one, `(joined "rt .."
/// "rw rx")`, all one piece, from the corner on.
fn joined(args: &[Expr]) -> Option<Vec<Row>> {
    let rows = args.iter().map(|arg| match arg {
        Expr::Str(..) => defs::row(string(arg).ok()?),
        _ => Some([Some(Rune::named(symbol(arg).ok()?)?), None]),
    });
    let rows = rows.collect::<Option<Vec<Row>>>()?;
    let board = Board::one_piece(&rows);
    let whole = rows.len() <= MOST_ROWS && board.size().0 == rows.len();
    let piece = board.pieces().next()?;
    let one = board.pieces().count() == 1 && piece.count_ones() > 1;
    (whole && one && Board::corner(piece) == (0, 0)).then_some(rows)
}

/// The ids of what's given unknown in `src`, a script or a map: in a
/// `(give-unknown …)`, or named `unknown:…`.
pub fn unknown_in(src: &str) -> impl Iterator<Item = &str> {
    let given = src.split("(give-unknown ").skip(1);
    let given = given.flat_map(|rest| rest.split(')').next().unwrap_or("").split_whitespace());
    let named = src.split(UNKNOWN).skip(1).map(|rest| {
        let end = rest.find(|c: char| !c.is_ascii_alphanumeric() && c != '-');
        &rest[..end.unwrap_or(rest.len())]
    });
    given.chain(named)
}

impl Item {
    /// What kind of thing it is: the word it has after its icon, `key`,
    /// `scroll`, `seed`, `(weapon …)`, `(armor …)` or `(accessory …)`.
    fn kind(&self) -> Option<&'static str> {
        Some(match self.effect {
            Effect::Key => "key",
            Effect::Scroll => "scroll",
            Effect::Seed => "seed",
            Effect::Equip(Slot::Weapon, ..) => "weapon",
            Effect::Equip(Slot::Armor, ..) => "armor",
            Effect::Equip(Slot::Accessory, ..) => "accessory",
            _ => return None,
        })
    }

    /// Whether it's of this kind, by that word or its `(kind …)`.
    pub fn is(&self, kind: &str) -> bool {
        self.kind() == Some(kind) || self.kinds.iter().any(|k| k == kind)
    }

    /// Every kind it's of.
    pub fn all_kinds(&self) -> impl Iterator<Item = &str> {
        self.kind()
            .into_iter()
            .chain(self.kinds.iter().map(String::as_str))
    }
}

/// What a weapon is forged from, all of it used up: another, a card, both
/// by id, and gold.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Recipe {
    pub weapon: String,
    pub card: String,
    pub gold: u16,
}

/// The flag a dish sets once it's been cooked, this before its id: it's in the
/// cookbook.
pub const COOKED: &str = "cooked:";

/// Whom gear is for, if not for everyone.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Only {
    /// `(only id)`: one character, by id.
    One(String),
    /// `(only girls)`: every `(girl)` of party.lisp.
    Girls,
    /// `(only boys)`: every `(boy)`.
    Boys,
    /// `(only (leaf 30))`: whoever's as much at home in an element, or in
    /// leaf magic, `None`.
    Home(Option<Spell>, i8),
}

impl Only {
    /// As `(only …)` names them.
    fn named(who: &Expr) -> Result<Self, String> {
        if let Ok((home, [n], line)) = form(who) {
            let spell = Spell::named(home);
            if spell.is_none() && home != "leaf" {
                return Err(format!(
                    "line {line}: (only (home n)): fire, ice, thunder, rock or leaf"
                ));
            }
            return Ok(Only::Home(spell, int(n, 1..=50)? as i8));
        }
        Ok(match symbol(who)? {
            "girls" => Only::Girls,
            "boys" => Only::Boys,
            id => Only::One(id.to_owned()),
        })
    }

    /// Whether `character` can wear it, whatever they're at home in.
    pub fn fits(&self, character: &Character) -> bool {
        match self {
            Only::One(id) => *id == character.id,
            Only::Girls => character.girl == Some(true),
            Only::Boys => character.girl == Some(false),
            Only::Home(..) => true,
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
///
/// And every scroll is written as the skill it teaches is.
pub fn burn_in(items: &mut [Item], skills: &[Skill]) -> Result<(), String> {
    for item in items.iter_mut() {
        let teaches = |s: &&Skill| item.teaches.as_ref() == Some(&s.id);
        let Some(skill) = skills.iter().find(teaches) else {
            continue;
        };
        let id = &item.id;
        if skill.uncopyable {
            return Err(format!("{id} teaches {}, which is (uncopyable)", skill.id));
        }
        let rows = skill.runes.iter().map(|line| line.as_slice().try_into());
        let rows: Result<Vec<Row>, _> = rows.collect();
        item.runes = rows.map_err(|_| format!("{id}: {}'s runes fit on no scroll", skill.id))?;
    }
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
                (Slot::Weapon, Some(kind), None) if !matches!(kind, Kind::Gain(..)) => {}
                (Slot::Accessory, Some(Kind::Gain(Growth::Stat(stat), gain)), _) => match also {
                    _ if *n == 0 => (*raised, *n) = (*stat, *gain),
                    _ if raised == stat => *n += gain,
                    None => *also = Some((*stat, *gain as i16)),
                    Some((other, m)) if other == stat => *m += *gain as i16,
                    Some(_) => return Err(more()),
                },
                (Slot::Accessory, Some(Kind::Gain(..)), _) => {}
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
                 resist element, mirror n, boost name or scan, for one only some can learn \
                 from, (only character, girls or boys), for what heals, \
                 (boost haste|guard|power|regen|focus), for a seed, (grows item) and (yield n), \
                 for any, (kind food) and the like, and for bait, (bait) or (bait big); \
                 for what's caught, (size from to), in cm; \
                 for a dish, (cooked (item item) …); \
                 for a weapon, (tint \"light\" \"middle\" \"dark\"), each like \"ffecaa\", \
                 and (forged weapon card gold) or (finer weapon level); \
                 for a scroll, (runes \"rt rw\" …), up to four rows of two; \
                 and (most n), how many the bag holds, 250 at most"
            )
        };
        if head == "joined" {
            let joined = joined(args).ok_or_else(|| {
                format!(
                    "line {line}: expected two runes to {MOST_ROWS}, each by its colour's letter \
                     and its sign's: (joined rt rw rx); or a bent piece's rows, from its corner \
                     on: (joined \"rt ..\" \"rw rx\")"
                )
            })?;
            // Turned it's the same piece.
            let piece = Board::one_piece(&joined);
            let same = |rows: &[Row]| {
                (0..4).any(|n| Board::one_piece(rows).turned(n).as_ref() == Some(&piece))
            };
            if (items.iter()).any(|item| !item.joined.is_empty() && same(&item.joined)) {
                return Err(format!("line {line}: these are joined already"));
            }
            items.push(Item {
                joined: joined.clone(),
                ..rune_item(&joined)
            });
            continue;
        }
        let ("item", [id, name, icon, effect, description, rest @ ..]) = (head, args) else {
            return Err(usage());
        };
        let (mut price, mut boost, mut teaches, mut cursed) = (None, None, None, None);
        let mut most = 99;
        let (mut grows, mut yields, mut kinds) = (None, None, Vec::new());
        let (mut bad, mut purifies, mut ap_times, mut passive) = (None, None, None, None);
        let mut lesson = None;
        let (mut empty, mut bait, mut only_scroll) = (false, None, None);
        let mut size = None;
        let (mut tint, mut forged, mut finer) = (None, None, None);
        let (mut cooked, mut runes) = (Vec::new(), Vec::new());
        once_each(rest, &["kind"])?;
        for option in rest {
            match form(option)? {
                ("kind", [kind], _) => kinds.push(symbol(kind)?.to_owned()),
                ("grows", [crop], _) => grows = Some(symbol(crop)?.to_owned()),
                ("yield", [n], _) => yields = Some(int(n, 1..=99)? as u8),
                ("bait", [], _) if bait.is_none() => bait = Some(Bait::Any),
                ("bait", [which], _) if bait.is_none() && symbol(which)? == "big" => {
                    bait = Some(Bait::Big);
                }
                ("price", [n], _) if price.is_none() => price = Some(int(n, 1..=9999)? as u16),
                ("only", [who], _) if only_scroll.is_none() => {
                    only_scroll = Some(Only::named(who)?);
                }
                ("most", [n], _) => most = int(n, 1..=250)? as u8,
                ("size", [from, to], _) if size.is_none() => {
                    let from = int(from, 1..=255)?;
                    size = Some((from as u8, int(to, from..=255)? as u8));
                }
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
                ("lesson", [n], _) => lesson = Some(int(n, 1..=99)? as u8),
                ("empty", [], _) if !empty => empty = true,
                ("forged", [weapon, card, gold], _) => {
                    forged = Some(Recipe {
                        weapon: symbol(weapon)?.to_owned(),
                        card: symbol(card)?.to_owned(),
                        gold: int(gold, 1..=9999)? as u16,
                    });
                }
                ("cooked", pairs, _) if !pairs.is_empty() => {
                    let pair = |expr: &Expr| match expr {
                        Expr::List(pair, _) if let [a, b] = pair.as_slice() => {
                            Ok((symbol(a)?.to_owned(), symbol(b)?.to_owned()))
                        }
                        _ => Err(usage()),
                    };
                    cooked = pairs.iter().map(pair).collect::<Result<_, _>>()?;
                }
                ("runes", rows, line) if (1..=defs::MOST_ROWS).contains(&rows.len()) => {
                    let row = |expr| {
                        defs::row(string(expr)?).ok_or_else(|| {
                            format!(
                                "line {line}: a row of runes is two places, like \"rt ..\": a \
                                 colour, r b g or y, and a sign, t w x o d or p, or .. for none"
                            )
                        })
                    };
                    runes = rows.iter().map(row).collect::<Result<_, String>>()?;
                }
                ("finer", [weapon, level], _) => {
                    finer = Some((symbol(weapon)?.to_owned(), int(level, 1..=3)? as u8));
                }
                ("tint", [light, middle, dark], _) => {
                    let color = |expr| {
                        let hex = string(expr)?;
                        let color = u32::from_str_radix(hex, 16).ok().filter(|_| hex.len() == 6);
                        color.ok_or_else(usage)
                    };
                    tint = Some([color(light)?, color(middle)?, color(dark)?]);
                }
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
                        ("steal", [], _) => Passive::Steal,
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
        if let Some(other) = items.iter().find(|item| string(name) == Ok(&item.name)) {
            return Err(format!("line {line}: {id} is called as {} is", other.id));
        }
        let wrong = || {
            format!(
                "line {}: expected (heal hp), (heal full), (heal-all hp), (revive hp), (fire n), (ice n), (thunder n), (rock n), key, flee, scroll, \
                 seed, (on interact command …), (grow max-hp|max-mp|attack|defense|speed n), \
                 or gear: (weapon (attack n)), \
                 (armor (defense n)) or (accessory (speed n)), any of attack, defense, speed \
                 (and luck for an accessory); \
                 a weapon may add (critical n), (kill n), (element fire|ice|thunder|rock), \
                 (inflicts stun|burn|slow|shock|sleep|poison n), (drains n), (anim name), \
                 (slots 1 or 2), for each of them (board \"#b\" …), and (burned scroll …), \
                 an accessory (burned scroll …), 1 or 2, with or without a stat of its own, \
                 or (slots 1), to purify a bad scroll in, or (bait), a rod's, for bait, \
                 any gear (counter n), (parry n), (only character, girls or boys) \
                 and another stat, up or down, like (speed -1)",
                effect.pos()
            )
        };
        let (mut critical, mut kill, mut also, mut slots) = (0, 0, None, 0);
        let (mut counter, mut parry) = (0, 0);
        let (mut rod, mut only) = (false, None);
        let (mut element, mut inflicts, mut drains) = (None, None, 0);
        let mut boards = Vec::new();
        let mut anim = None;
        let mut burned = Vec::new();
        let mut script = None;
        let effect = match effect {
            Expr::Symbol(key, _) if key == "key" => Effect::Key,
            Expr::Symbol(scroll, _) if scroll == "scroll" => Effect::Scroll,
            Expr::Symbol(seed, _) if seed == "seed" => Effect::Seed,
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
                ("on", [what, ..], _) if symbol(what) == Ok("interact") => {
                    script = Some(effect.clone());
                    Effect::Script
                }
                (name, [n], _) if let Some(spell) = Spell::named(name) => {
                    Effect::Spell(spell, int(n, 1..=9999)? as u16)
                }
                (slot @ ("weapon" | "armor" | "accessory"), given @ [first, extra @ ..], _) => {
                    once_each(given, &["board"])?;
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
                        ("burned" | "slots" | "bait" | "board", _, _)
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
                            (Slot::Weapon, ("element", [spell], _)) => {
                                element = Some(Spell::named(symbol(spell)?).ok_or_else(wrong)?);
                            }
                            (Slot::Weapon, ("inflicts", [status, n], _)) => {
                                let status = Status::named(symbol(status)?).ok_or_else(wrong)?;
                                inflicts = Some((status, int(n, 1..=100)? as u8));
                            }
                            (Slot::Weapon, ("drains", [n], _)) => {
                                drains = int(n, 1..=100)? as u8;
                            }
                            (Slot::Weapon, ("anim", args, line)) => {
                                anim = Some(crate::anims::named(args, line)?.0);
                            }
                            (Slot::Weapon, ("slots", [n], _)) => slots = int(n, 1..=2)? as u8,
                            (_, ("board", rows, line))
                                if (1..=defs::MOST_ROWS).contains(&rows.len())
                                    && boards.len()
                                        < match slot {
                                            Slot::Weapon => usize::from(slots),
                                            _ => 1,
                                        } =>
                            {
                                let row = |expr| {
                                    defs::places(string(expr)?).ok_or_else(|| {
                                        format!(
                                            "line {line}: a board's row is two places, each # or \
                                             the colour that's at home there, r b g or y: \"#b\""
                                        )
                                    })
                                };
                                if rows.len() < 3 {
                                    return Err(format!(
                                        "line {line}: a board with fewer than three rows has no \
                                         room for an element, three runes in a column"
                                    ));
                                }
                                boards.push(rows.iter().map(row).collect::<Result<_, String>>()?);
                            }
                            // A slot to purify a bad scroll in, nothing
                            // burned.
                            (Slot::Accessory, ("slots", [n], _)) if slots == 0 => {
                                slots = int(n, 1..=1)? as u8;
                            }
                            // A rod's, for bait only.
                            (Slot::Accessory, ("bait", [], _)) if slots == 0 => {
                                (slots, rod) = (1, true);
                            }
                            (_, ("only", [who], _)) if only.is_none() => {
                                only = Some(Only::named(who)?);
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
                            (_, ("parry", [n], _)) => parry = int(n, 1..=99)? as u8,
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
        let weapon = matches!(effect, Effect::Equip(Slot::Weapon, ..));
        if (tint.is_some() || forged.is_some() || finer.is_some()) && !weapon {
            return Err(format!(
                "line {line}: only a weapon has a (tint …), is (forged …) or (finer …)"
            ));
        }
        if forged.is_some() && finer.is_some() {
            return Err(format!(
                "line {line}: (finer …) is forged as the weapon it names is"
            ));
        }
        let does = [
            teaches.is_some(),
            cursed.is_some(),
            bad.is_some(),
            ap_times.is_some(),
            empty,
        ];
        let one = does.iter().filter(|&&k| k).count() == 1;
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
        if only_scroll.is_some() && effect != Effect::Scroll {
            return Err(format!(
                "line {line}: gear has its (only …) inside; only a scroll has it after"
            ));
        }
        if lesson.is_some() && teaches.is_none() {
            return Err(format!(
                "line {line}: only a scroll that teaches has a (lesson …)"
            ));
        }
        let scroll = effect == Effect::Scroll || teaches.is_some();
        if !runes.is_empty() && (!scroll || teaches.is_some()) {
            return Err(format!(
                "line {line}: only a scroll that teaches nothing has (runes …) of its own: the \
                 others' are the skill's, in skills.lisp"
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
        let weapon = matches!(effect, Effect::Equip(Slot::Weapon, ..));
        if weapon && burned.len() + boards.len() > usize::from(slots) {
            return Err(format!(
                "line {line}: {} boards for {} free slots",
                boards.len(),
                usize::from(slots) - burned.len()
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
            grows,
            yields,
            kinds,
            script,
            critical,
            kill,
            element,
            inflicts,
            drains,
            anim,
            tint,
            forged,
            finer,
            cooked,
            counter,
            parry,
            also,
            slots,
            teaches,
            curse: cursed,
            ap_times,
            lesson,
            passive,
            empty,
            size,
            bait,
            rod,
            only: only.or(only_scroll),
            bad,
            purifies,
            burned,
            boost,
            runes,
            unknown: None,
            boards,
            rune: None,
            joined: Vec::new(),
        });
    }
    // A seed grows into something; nothing else does.
    for item in &items {
        let grown = item.grows.as_ref();
        if (item.effect == Effect::Seed) != grown.is_some()
            || item.yields.is_some() && grown.is_none()
        {
            return Err(format!("{}: a seed, and only one, (grows item)", item.id));
        }
        if let Some(crop) = grown.filter(|crop| !items.iter().any(|i| i.id == **crop)) {
            return Err(format!("{}: grows {crop}, which isn't an item", item.id));
        }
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
    // Forged from a weapon; the cards are the game's to check.
    for item in &items {
        if let Some(recipe) = &item.forged {
            let from = items
                .iter()
                .find(|i| i.id == recipe.weapon && i.id != item.id);
            if from.is_none_or(|i| !matches!(i.effect, Effect::Equip(Slot::Weapon, ..))) {
                return Err(format!(
                    "{}: forged from {}, which isn't another weapon",
                    item.id, recipe.weapon
                ));
            }
        }
    }
    // A dish is made of other things, and two things make one dish.
    let mut pairs: Vec<(&str, &str)> = Vec::new();
    for item in &items {
        for (a, b) in &item.cooked {
            let other = |id: &String| items.iter().any(|i| i.id == *id && i.id != item.id);
            if let Some(id) = [a, b].into_iter().find(|id| !other(id)) {
                return Err(format!(
                    "{}: made of {id}, which isn't another item",
                    item.id
                ));
            }
            if a == b || pairs.contains(&(a, b)) || pairs.contains(&(b, a)) {
                return Err(format!("{}: {a} and {b} are a dish already", item.id));
            }
            pairs.push((a, b));
        }
    }
    // Finer than something forged, one of each.
    for (n, item) in items.iter().enumerate() {
        if let Some((than, _)) = &item.finer {
            let forged = |i: &&Item| i.id == *than && i.forged.is_some();
            if items.iter().find(forged).is_none() {
                return Err(format!(
                    "{}: finer than {than}, which isn't forged",
                    item.id
                ));
            }
            let same = |i: &&Item| i.finer.as_ref().is_some_and(|(other, _)| other == than);
            if let Some(other) = items[..n].iter().find(same) {
                return Err(format!(
                    "{}: {} is finer than {than} already",
                    item.id, other.id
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
    // Last, wherever they're written: see `add_runes`.
    items.sort_by_key(|item| !item.joined.is_empty());
    Ok(items)
}
