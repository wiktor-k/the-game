//! `skills.lisp`: spells, techniques, doubles and the rest, and how they're
//! mastered.

use defs::{
    ACROSS, Board, Boost, Duet, Growth, Kind, MOST_ROWS, Master, Meaning, NORMAL_RANK, Reach, Root,
    Row, Spell, Spread, Stat, Status, Tile, Ways,
};

use crate::read::{Expr, Pos, ascii, form, int, read, string, symbol};

/// What a spell does cast on the map where nobody takes one, `(map what)`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OnMapSpell {
    /// Turns the water ahead to ice.
    Freeze,
    /// Lights a dark map round the party.
    Light,
}

/// A skill learnt from a scroll in a weapon's slot.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Skill {
    /// Name used by items' `(teaches …)`.
    pub id: String,
    pub name: String,
    pub kind: Kind,
    /// MP to cast it, for a spell.
    pub mp: u16,
    /// AP to learn it.
    pub learn: u16,
    pub about: String,
    /// For a spell, how long until the caster's next turn, in thirds of
    /// their usual wait: 1 to 8, `NORMAL_RANK` if not given.
    pub rank: u8,
    /// How much later the next turn of whoever it hits comes, in a hundred
    /// of their usual wait: a technique's `(later n)`, 0 if not given.
    pub later: u8,
    /// How it's mastered, and what for.
    pub master: Option<Master>,
    /// How it plays out, `(anim name)`, and where that's said; see
    /// [`Skill::anim`].
    pub anim: Option<(String, Pos)>,
    /// What it does on the map.
    pub map: Option<OnMapSpell>,
    /// Healing them, it cures what status they have too: `(cures)`.
    pub cures: bool,
    /// A technique's: what status it may leave, so many times in a hundred,
    /// `(inflicts poison 60)`.
    pub inflicts: Option<(Status, u8)>,
    /// What it's written in, a line after the other, `(tiles "rt rw" …)`: as its
    /// scroll is, if one teaches it, and as it's read when a monster does it.
    pub tiles: Vec<Vec<Option<Tile>>>,
    /// What those say, and so what laid by hand comes to it: none for what's not
    /// written, or says what one before it does, only more or less of it.
    pub written: Option<Meaning>,
    /// Nobody gets it off a monster, `(uncopyable)`: no scroll teaches it, and its
    /// tiles fit on no board.
    pub uncopyable: bool,
    /// What one out of tiles is called, weaker, stronger and strongest,
    /// `(grades "Ember" "Blaze" "Wildfire")`; its own name if it has none.
    pub grades: Option<[String; 3]>,
}

/// A skill's `(tiles …)`, each line a board's width at least.
fn lines(args: &[Expr], line: Pos) -> Result<Vec<Vec<Option<Tile>>>, String> {
    let wrong = || {
        format!(
            "line {line}: expected (tiles \"rt rw\" …), a line each: a tile is a colour, r b g or \
             y, and a sign, t w x o d or p, and .. none"
        )
    };
    if args.is_empty() {
        return Err(wrong());
    }
    let tiles = |expr| {
        let tiles: Option<Vec<_>> = defs::line(string(expr)?).collect();
        let mut tiles = tiles.ok_or_else(wrong)?;
        tiles.resize(tiles.len().max(ACROSS), None);
        Ok(tiles)
    };
    args.iter().map(tiles).collect()
}

/// What skill `id`'s own `tiles` say, if something; they're to fit on a board and
/// mean one thing, or if it's `uncopyable`, not to fit, and be all words.
fn said(
    id: &str,
    tiles: &[Vec<Option<Tile>>],
    uncopyable: bool,
) -> Result<Option<Meaning>, String> {
    if tiles.is_empty() {
        return Ok(None);
    }
    let rows = tiles.iter().map(|line| line.as_slice().try_into().ok());
    let rows: Option<Vec<Row>> = rows.collect();
    let rows = rows.filter(|rows| rows.len() <= MOST_ROWS);
    match (rows, uncopyable) {
        (Some(_), true) => Err(format!(
            "{id} is (uncopyable), but its tiles fit on a board: longer lines, or more than \
             {MOST_ROWS}"
        )),
        (None, false) => Err(format!(
            "{id}'s tiles fit on no board, {ACROSS} wide and {MOST_ROWS} high: fewer, or \
             (uncopyable)"
        )),
        (None, true) => match tiles.iter().find(|line| !defs::words_only(line)) {
            Some(_) => Err(format!("{id}'s tiles aren't all words, one after another")),
            None => Ok(None),
        },
        (Some(rows), false) => match defs::read_tiles(&Board::new(&rows), 0) {
            Ok(said) => Ok(Some(said.meaning)),
            Err(_) => Err(format!("{id}'s tiles don't say one thing")),
        },
    }
}

/// The longest name there's room for "Quick" or "Slow" in.
const LONGEST: usize = 12;

impl Skill {
    /// What ones out of tiles are called: by how strong they are, weaker, plain,
    /// stronger and strongest; then by how far they reach, one, a line, a zone
    /// and all; then by how soon they come, as usual, quicker and a turn late.
    /// None, if they're always called as it is.
    pub fn names(&self) -> Vec<String> {
        let helps = matches!(self.kind, Kind::Heal(_) | Kind::Boost(_) | Kind::Mirror(_));
        let far = match self.kind {
            _ if self.written.is_none() => return Vec::new(),
            _ if helps => ["", " Rain", " Rain", " Rain"],
            Kind::Spell(..) | Kind::Tech(_, Reach::One) => ["", " Line", " Wheel", " Rain"],
            _ => return Vec::new(),
        };
        let plain = &self.name;
        let grades = match &self.grades {
            Some([weaker, stronger, strongest]) => [weaker, plain, stronger, strongest],
            None => [plain; 4],
        };
        let mut names = Vec::new();
        for name in grades {
            for far in far {
                for pace in ["", "Quick ", "Slow "] {
                    let fits = pace.len() + name.len() + far.len() <= LONGEST;
                    let pace = if fits { pace } else { "" };
                    names.push(format!("{pace}{name}{far}"));
                }
            }
        }
        names
    }

    /// Whether a monster can be taught it: what one can do, see
    /// `(skill …)`, all but a double.
    pub fn for_monsters(&self, all: &[Skill]) -> bool {
        !matches!(self.kind, Kind::Double { .. }) && crate::compile::for_monsters(self.kind, all)
    }

    /// Whether it's cast on the map at someone or something there that takes
    /// it, see `(on cast …)`.
    pub fn at_someone(&self) -> bool {
        matches!(
            self.kind,
            Kind::Spell(..)
                | Kind::Heal(_)
                | Kind::Mirror(_)
                | Kind::Sap(_)
                | Kind::Boost(_)
                | Kind::Scan
                | Kind::Steal
        )
    }
}

/// Reads `(written root way…)`, see [`defs::Meaning`].
pub(crate) fn written(args: &[Expr], line: Pos) -> Result<Meaning, String> {
    let wrong = || {
        format!(
            "line {line}: expected (written root way…): fire, ice, thunder, rock, leaf, steel, \
             scan or card, and any of give, take, sting, quick, held, line, zone, all, strike, \
             struck, once, always, cure and fade"
        )
    };
    let [root, ways @ ..] = args else {
        return Err(wrong());
    };
    let root = Root::named(symbol(root)?).ok_or_else(wrong)?;
    let mut all = Ways::default();
    for way in ways {
        all = all.with(Ways::named(symbol(way)?).ok_or_else(wrong)?);
    }
    Ok(Meaning { root, ways: all })
}

/// Reads `(master n what…)`: in its place `(power n)` and `(rank n)`, or
/// beside it `(zone)`, `(line)` or `(all)` with `(mp n)`. The `(anim name)`
/// of one beside it is [`skills`]'s.
pub(crate) fn master(args: &[Expr], kind: Kind, line: Pos) -> Result<Master, String> {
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
        (power, None, Some(Spread::All), Some(mp), Kind::Spell(..) | Kind::Heal(_)) => {
            Ok(Master::Beside {
                points,
                spread: Spread::All,
                mp,
                power: power.unwrap_or(100),
            })
        }
        (power, None, Some(spread), Some(mp), Kind::Spell(..)) => Ok(Master::Beside {
            points,
            spread,
            mp,
            power: power.unwrap_or(100),
        }),
        (_, None, Some(_), Some(_), _) => Err(format!(
            "line {line}: only a spell masters to a zone or a line, or healing to all"
        )),
        // Mastered stealing has two goes at the rarest; Card brings Card★,
        // Scan Scan★ and Call Call★.
        (None, None, None, None, Kind::Steal | Kind::Card | Kind::Scan | Kind::Call) => {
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
    // What's said of each's tiles, by its number: once they're all there.
    let mut tiled = Vec::new();
    for expr in read(src)? {
        let (head, all, line) = form(&expr)?;
        // A spell's rank, a technique's reach and how a skill's mastered,
        // wherever they are.
        let mut rank = None;
        let mut later = None;
        let mut reach = None;
        let mut mastery = None;
        let mut anim = None;
        let mut map = None;
        let mut cures = false;
        let (mut inflicts, mut grades) = (None, None);
        let (mut tiles, mut uncopyable) = (Vec::new(), false);
        let mut args = Vec::new();
        for arg in all {
            match form(arg) {
                Ok(("rank", [n], _)) => rank = Some(int(n, 1..=8)? as u8),
                Ok(("cures", [], _)) => cures = true,
                Ok(("inflicts", [status, n], line)) => {
                    let named = Status::named(symbol(status)?);
                    let status = named.ok_or(format!(
                        "line {line}: expected (inflicts stun|burn|slow|shock|sleep|poison n)"
                    ))?;
                    inflicts = Some((status, int(n, 1..=100)? as u8));
                }
                Ok(("tiles", what, line)) => tiles = lines(what, line)?,
                Ok(("uncopyable", [], _)) => uncopyable = true,
                Ok(("grades", [weaker, stronger, strongest], _)) => {
                    let name = |expr: &Expr| Ok(ascii(string(expr)?, expr.pos())?.to_owned());
                    let names: [Result<String, String>; 3] =
                        [weaker, stronger, strongest].map(name);
                    let [weaker, stronger, strongest] = names;
                    grades = Some([weaker?, stronger?, strongest?]);
                }
                Ok(("later", [n], _)) => later = Some(int(n, 1..=100)? as u8),
                Ok(("anim", name, line)) => anim = Some(crate::anims::named(name, line)?),
                Ok(("map", [what], line)) => {
                    map = Some(match symbol(what)? {
                        "freeze" => OnMapSpell::Freeze,
                        "light" => OnMapSpell::Light,
                        _ => {
                            return Err(format!(
                                "line {line}: expected (map freeze) or (map light)"
                            ));
                        }
                    })
                }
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
        if mastery.is_some()
            && !matches!(
                head,
                "spell" | "tech" | "charge" | "steal" | "card" | "scan" | "call"
            )
        {
            return Err(format!(
                "line {line}: only a spell, a technique, a charge, stealing, Scan, Card or Call is mastered"
            ));
        }
        if anim.is_some()
            && !matches!(
                head,
                "spell"
                    | "tech"
                    | "charge"
                    | "double"
                    | "spread"
                    | "steal"
                    | "drain"
                    | "recall"
                    | "cover"
                    | "forage"
                    | "card"
                    | "call"
            )
        {
            return Err(format!(
                "line {line}: only a spell, a technique, a charge, a double, stealing, Drain, a recall, Cover, Card or Call has an anim"
            ));
        }
        if map.is_some() && head != "spell" {
            return Err(format!(
                "line {line}: only a spell does something on the map"
            ));
        }
        if inflicts.is_some() && head != "tech" {
            return Err(format!(
                "line {line}: only a technique inflicts a status; a spell leaves its element's"
            ));
        }
        tiled.push((skills.len(), tiles, uncopyable, line));
        if later.is_some() && head != "tech" {
            return Err(format!(
                "line {line}: only a technique makes a foe's turn later"
            ));
        }
        let healing = |skill: &Skill| match skill.kind {
            Kind::Heal(_) => true,
            Kind::Double { spell, tech, .. } => {
                Duet::of(skills[tech].kind, skills[spell].kind) == Some(Duet::Heal)
            }
            _ => false,
        };
        let only_healing = || format!("line {line}: only a skill that heals cures");
        if head == "double" {
            let skill = Skill {
                cures,
                ..double(&skills, &args, line, (rank, anim))?
            };
            if cures && !healing(&skill) {
                return Err(only_healing());
            }
            skills.push(skill);
            continue;
        }
        if matches!(head, "redeem" | "reveal" | "wake") {
            skills.push(beside(head, &skills, &args, line, rank)?);
            continue;
        }
        if head == "spread" {
            let skill = spread(&skills, &args, line)?;
            let Kind::Star { of, .. } = skill.kind else {
                unreachable!("{} spreads nothing", skill.id)
            };
            if cures && !healing(&skills[of]) {
                return Err(only_healing());
            }
            // It plays out as what it spreads, unless said.
            let like = || Some((skills[of].anim()?.to_owned(), line));
            skills.push(Skill {
                rank: rank.unwrap_or(NORMAL_RANK),
                anim: anim.or_else(like),
                cures,
                ..skill
            });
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
        // Nobody learns what has no (learn n): it's for monsters, or a
        // weapon's own.
        let own = matches!(
            head,
            "spell"
                | "tech"
                | "charge"
                | "stance"
                | "drain"
                | "recall"
                | "mime"
                | "cover"
                | "forage"
        );
        let learns = |arg: &Expr| matches!(form(arg), Ok(("learn", ..)));
        if own && !args.iter().any(learns) {
            let about = args.len().saturating_sub(1);
            args.insert(about, Expr::Symbol("nobody".into(), line));
        }
        let args = args.as_slice();
        let usage = || {
            format!(
                "line {line}: expected (spell id \"Name\" (fire n) (mp n) [(learn n)] \"About.\"), \
                 fire, ice, thunder, rock, heal, mirror (n turns), sap (n MP drawn) or \
                 boost (haste, guard, power, regen or focus); (tech id \"Name\" (hit n) (mp n) [(learn n)] \"About.\"); \
                 (charge id \"Name\" (hit n) (broken what …) (mp n) [(learn n)] \"About.\"); \
                 (stance id \"Name\" (answer n) (mp n) [(learn n)] \"About.\"); \
                 (double id \"Name\" (of tech spell) (hit n) \"About.\"); \
                 (spread id \"Name\" (of spell) (all) (power n) (mp n) \"About.\"); \
                 (steal id \"Name\" (mp n) (learn n) \"About.\"); \
                 (drain id \"Name\" (hit n) (mp n) \"About.\"); \
                 (recall id \"Name\" (of spell) (mp n) \"About.\"); \
                 (cover id \"Name\" (mp n) \"About.\"); \
                 (forage id \"Name\" (mp n) \"About.\"); \
                 (mime id \"Name\" (of anyone) (mp n) \"About.\"), or (of allies); \
                 (scan id \"Name\" (mp n) (learn n) \"About.\"); \
                 (card id \"Name\" (mp n) (learn n) \"About.\"); \
                 (call id \"Name\" (mp n) (learn n) \"About.\"); \
                 (wake id \"Name\" (of call) (mp n) \"About.\"); \
                 (redeem id \"Name\" (of card) (mp n) \"About.\"); \
                 (reveal id \"Name\" (of scan) (mp n) \"About.\"); \
                 or (gain id \"Name\" (attack n) (learn n) \"About.\"), \
                 attack, defense, speed, max-hp or max-mp"
            )
        };
        let (kind, mp, learn, id, name, about) = match (head, args) {
            ("spell", [id, name, what, mp, learn, about]) => {
                let kind = match form(what)? {
                    ("heal", [n], _) => Kind::Heal(int(n, 1..=999)? as u16),
                    ("void", [n], _) => Kind::Void(int(n, 1..=999)? as u16),
                    ("mirror", [n], _) => Kind::Mirror(int(n, 1..=9)? as u8),
                    ("sap", [n], _) => Kind::Sap(int(n, 1..=99)? as u16),
                    ("boost", [name], _) => {
                        Kind::Boost(Boost::named(symbol(name)?).ok_or_else(usage)?)
                    }
                    (spell, [n], _) if let Some(spell) = Spell::named(spell) => {
                        Kind::Spell(spell, int(n, 1..=999)? as u16)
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
                let kind = Kind::Tech(int(n, 1..=999)? as u16, reach.unwrap_or(Reach::One));
                (kind, int(mp, 0..=99)? as u16, learn, id, name, about)
            }
            (
                head @ ("drain" | "stance" | "recall" | "mime"),
                [id, name, what, mp, learn, about],
            ) => {
                let ("mp", [mp], _) = form(mp)? else {
                    return Err(usage());
                };
                let kind = match (head, form(what)?) {
                    ("drain", ("hit", [n], _)) => Kind::Drain(int(n, 1..=100)? as u16),
                    ("stance", ("answer", [n], _)) => Kind::Stance(int(n, 1..=999)? as u16),
                    ("mime", ("of", [who], _)) => match symbol(who)? {
                        "anyone" => Kind::Mime { allies: false },
                        "allies" => Kind::Mime { allies: true },
                        _ => return Err(usage()),
                    },
                    // By the spell, for its element and its look.
                    ("recall", ("of", [spell], line)) => {
                        let id = symbol(spell)?;
                        let spell = |s: &Skill| s.id == id && matches!(s.kind, Kind::Spell(..));
                        let of = skills.iter().position(spell);
                        Kind::Recall {
                            of: of.ok_or(format!("line {line}: {id} isn't a spell before it"))?,
                        }
                    }
                    _ => return Err(usage()),
                };
                (kind, int(mp, 0..=99)? as u16, learn, id, name, about)
            }
            ("charge", [id, name, hit, broken, mp, learn, about]) => {
                let (("hit", [n], _), ("broken", what, _), ("mp", [mp], _)) =
                    (form(hit)?, form(broken)?, form(mp)?)
                else {
                    return Err(usage());
                };
                let (mut element, mut blow) = (None, None);
                for what in what {
                    match symbol(what).map(Spell::named) {
                        Ok(Some(spell)) if element.is_none() => element = Some(spell),
                        Err(_) if blow.is_none() => blow = Some(int(what, 1..=100)? as u8),
                        _ => {
                            return Err(format!(
                                "line {}: a charge is broken by an element, or a blow taking \
                                 n in a hundred of their HP, or both",
                                what.pos()
                            ));
                        }
                    }
                }
                let hit = int(n, 1..=999)? as u16;
                let kind = Kind::Charge { hit, element, blow };
                (kind, int(mp, 0..=99)? as u16, learn, id, name, about)
            }
            (
                head @ ("steal" | "card" | "call" | "scan" | "cover" | "forage"),
                [id, name, mp, learn, about],
            ) => {
                let ("mp", [mp], _) = form(mp)? else {
                    return Err(usage());
                };
                (
                    match head {
                        "steal" => Kind::Steal,
                        "card" => Kind::Card,
                        "call" => Kind::Call,
                        "cover" => Kind::Cover,
                        "forage" => Kind::Forage,
                        _ => Kind::Scan,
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
                    Kind::Gain(growth, int(n, 1..=99)? as u16),
                    0,
                    learn,
                    id,
                    name,
                    about,
                )
            }
            _ => return Err(usage()),
        };
        let learn = match form(learn) {
            Ok(("learn", [learn], _)) => int(learn, 1..=9999)? as u16,
            _ if own => 0,
            _ => return Err(usage()),
        };
        let id = symbol(id)?;
        if skills.iter().any(|s| s.id == id) {
            return Err(format!("line {line}: skill {id} defined twice"));
        }
        // Mastered beside it, it may play out another way.
        let mut star_anim = None;
        let master = match mastery {
            Some((mut what, line)) => {
                let own = |arg: &Expr| matches!(form(arg), Ok(("anim", ..)));
                if let Some(at) = what.iter().position(own) {
                    let own = what.remove(at);
                    let (_, name, line) = form(&own)?;
                    star_anim = Some(crate::anims::named(name, line)?);
                }
                let master = master(&what, kind, line)?;
                if star_anim.is_some() && !matches!(master, Master::Beside { .. }) {
                    return Err(format!(
                        "line {line}: only a skill mastered beside its plain one, \
                         (zone), (line) or (all), has an anim of its own"
                    ));
                }
                Some(master)
            }
            None => None,
        };
        let skill = Skill {
            id: id.to_owned(),
            name: ascii(string(name)?, name.pos())?.to_owned(),
            kind,
            mp,
            learn,
            about: ascii(string(about)?, about.pos())?.to_owned(),
            rank: rank.unwrap_or(NORMAL_RANK),
            later: later.unwrap_or(0),
            master,
            anim,
            map,
            cures,
            inflicts,
            tiles: Vec::new(),
            written: None,
            uncopyable: false,
            grades,
        };
        if cures && !healing(&skill) {
            return Err(only_healing());
        }
        // Mastered beside it: a skill of its own, right after it.
        let star = match master {
            Some(Master::Beside {
                spread, mp, power, ..
            }) => Some(Skill {
                id: format!("{id}*"),
                kind: Kind::Star {
                    of: skills.len(),
                    spread,
                    power,
                    own: false,
                },
                mp,
                learn: 0,
                about: match (spread, kind) {
                    (Spread::Zone, _) => "All round the foe aimed at.",
                    (Spread::Line, _) => "All along a line of foes.",
                    (Spread::All, Kind::Heal(_)) => "The whole party.",
                    (Spread::All, _) => "Every foe.",
                }
                .into(),
                master: None,
                anim: star_anim.or_else(|| Some((skill.anim()?.to_owned(), line))),
                map: None,
                grades: None,
                ..skill.clone()
            }),
            _ => None,
        };
        skills.push(skill);
        skills.extend(star);
    }
    for (n, tiles, uncopyable, line) in tiled {
        let (before, skill) = skills.split_at_mut(n);
        let skill = &mut skill[0];
        let said = said(&skill.id, &tiles, uncopyable).map_err(|e| format!("line {line}: {e}"))?;
        if uncopyable && skill.learn > 0 {
            return Err(format!(
                "line {line}: nobody learns {}, it's (uncopyable)",
                skill.id
            ));
        }
        // What happens by itself is what gear does, habits.lisp's, but for a gain.
        let gain = matches!(skill.kind, Kind::Gain(..));
        let meant = said.filter(|said| gain || !said.ways.has(Ways::WHEN));
        skill.written = meant.filter(|_| before.iter().all(|other| other.written != meant));
        (skill.tiles, skill.uncopyable) = (tiles, uncopyable);
    }
    Ok(skills)
}

/// A skill of its own that's a spell listed before it, reaching more, as
/// one mastered beside it does: from what's in its form but its rank, its
/// anim and whether it cures.
fn spread(skills: &[Skill], args: &[Expr], line: Pos) -> Result<Skill, String> {
    let usage = || {
        format!(
            "line {line}: expected (spread id \"Name\" (of spell) (all) (power n) (mp n) \
             \"About.\"), zone, line or all; healing, only all"
        )
    };
    let [id, name, of, reach, power, mp, about] = args else {
        return Err(usage());
    };
    let (("of", [of], _), (reach, [], _), ("power", [power], _), ("mp", [mp], _)) =
        (form(of)?, form(reach)?, form(power)?, form(mp)?)
    else {
        return Err(usage());
    };
    let of_id = symbol(of)?;
    let spell = |s: &Skill| s.id == of_id && matches!(s.kind, Kind::Spell(..) | Kind::Heal(_));
    let of = skills.iter().position(spell);
    let of = of.ok_or(format!("line {line}: no spell {of_id} before it"))?;
    let spread = match (reach, skills[of].kind) {
        ("all", _) => Spread::All,
        ("zone", Kind::Spell(..)) => Spread::Zone,
        ("line", Kind::Spell(..)) => Spread::Line,
        _ => return Err(usage()),
    };
    let id = symbol(id)?;
    if skills.iter().any(|s| s.id == id) {
        return Err(format!("line {line}: skill {id} defined twice"));
    }
    Ok(Skill {
        id: id.to_owned(),
        name: ascii(string(name)?, name.pos())?.to_owned(),
        kind: Kind::Star {
            of,
            spread,
            power: int(power, 1..=999)? as u16,
            own: true,
        },
        mp: int(mp, 0..=99)? as u16,
        learn: 0,
        about: ascii(string(about)?, about.pos())?.to_owned(),
        rank: NORMAL_RANK,
        later: 0,
        master: None,
        anim: None,
        map: None,
        cures: false,
        inflicts: None,
        tiles: Vec::new(),
        written: None,
        uncopyable: false,
        grades: None,
    })
}

/// A double technique, from what's in its form but its rank: two skills
/// that do something together, see [`Duet::of`], both listed before, and
/// how much, `(hit n)`, or `(heal n)` for what helps the party.
pub(crate) fn double(
    skills: &[Skill],
    args: &[Expr],
    line: Pos,
    (rank, anim): (Option<u8>, Option<(String, Pos)>),
) -> Result<Skill, String> {
    let usage = || {
        format!(
            "line {line}: expected (double id \"Name\" (of one other) (hit n) \"About.\"), or (heal n)"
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
    let duet = Duet::of(skills[tech].kind, skills[spell].kind);
    if duet.is_none_or(|duet| duet.helps() != (how == "heal")) {
        return Err(format!(
            "line {line}: a double is a technique reaching a line or a zone and a spell, two \
             spells, a charge and Haste, or a Mirror and a spell, (hit n); or such a technique \
             and healing, or healing and a Mirror, (heal n)"
        ));
    }
    let id = symbol(id)?;
    if skills.iter().any(|s| s.id == id) {
        return Err(format!("line {line}: skill {id} defined twice"));
    }
    Ok(Skill {
        id: id.to_owned(),
        name: ascii(string(name)?, name.pos())?.to_owned(),
        kind: Kind::Double {
            hit: int(hit, 1..=999)? as u16,
            tech,
            spell,
        },
        mp: 0,
        learn: 0,
        about: ascii(string(about)?, about.pos())?.to_owned(),
        rank: rank.unwrap_or(NORMAL_RANK),
        later: 0,
        master: None,
        // Its technique's, or healing's, if it names none.
        anim: anim.or_else(|| {
            let like = if how == "heal" { spell } else { tech };
            Some((skills[like].anim()?.to_owned(), line))
        }),
        map: None,
        cures: false,
        inflicts: None,
        tiles: Vec::new(),
        written: None,
        uncopyable: false,
        grades: None,
    })
}

/// A skill beside another once that's mastered, `head` saying which:
/// Card★, `redeem`, redeeming cards for items, beside a Card skill; Scan★,
/// `reveal`, revealing what's hidden on the map, beside a Scan skill;
/// Call★, `wake`, calling by a card there's only one of, beside Call.
pub(crate) fn beside(
    head: &str,
    skills: &[Skill],
    args: &[Expr],
    line: Pos,
    rank: Option<u8>,
) -> Result<Skill, String> {
    let (plain, what) = match head {
        "redeem" => (Kind::Card, "card"),
        "wake" => (Kind::Call, "call"),
        _ => (Kind::Scan, "scan"),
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
            "redeem" => Kind::Redeem { of },
            "wake" => Kind::Wake { of },
            _ => Kind::Reveal { of },
        },
        mp: int(mp, 0..=99)? as u16,
        learn: 0,
        about: ascii(string(about)?, about.pos())?.to_owned(),
        rank: rank.unwrap_or(NORMAL_RANK),
        later: 0,
        master: None,
        anim: None,
        map: None,
        cures: false,
        inflicts: None,
        tiles: Vec::new(),
        written: None,
        uncopyable: false,
        grades: None,
    })
}
