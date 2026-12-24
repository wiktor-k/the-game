//! `skills.lisp`: spells, techniques, doubles and the rest, and how they're
//! mastered.

use crate::{
    items::{Boost, Growth, Stat},
    read::{Expr, Pos, ascii, form, int, read, string, symbol},
};

/// A spell: so much damage to one foe, whatever its defense, with its own
/// look and sound. The names match the game's `items::Spell`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Spell {
    Fire,
    Ice,
    Thunder,
    Rock,
}

impl Spell {
    /// The spell named `name` in scripts, e.g. `fire`.
    pub(crate) fn named(name: &str) -> Option<Spell> {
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
pub(crate) fn master(args: &[Expr], kind: SkillKind, line: Pos) -> Result<Master, String> {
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
                Ok(("anim", name, line)) => anim = Some(crate::anims::named(name, line)?),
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
pub(crate) fn double(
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
pub(crate) fn beside(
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
