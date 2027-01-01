//! `monsters.lisp`: the monsters, and their scripts.

use defs::{Affinity, Kind, MAX_POINTS, Op, Spell, Status};

use crate::{
    Skill,
    compile::{UNSET, compile, compile_monster},
    names::Defs,
    ops::{Flags, Script},
    party::LUCK,
    read::{Expr, ascii, form, int, once_each, read, string, symbol},
};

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
    /// The most MP it has, `(mp n)`, what its skills take: all of it met, by
    /// its card's level called.
    pub mp: u16,
    /// What can be stolen from it, `(steal item n)`, n in a hundred; its
    /// chance drops if none.
    pub steals: Vec<(String, u8)>,
    /// A track for its battles instead of the usual one.
    pub music: Option<String>,
    /// What Scan says of it, `(about "…")`.
    pub about: Option<String>,
    /// A boss: there's no running from it, striking it first, or taking its
    /// card.
    pub boss: bool,
    /// What it makes of an element: `(immune fire)` or `(absorb fire)`.
    pub element: Option<(Affinity, Spell)>,
    /// No status sticks to it, nor does a weapon kill it outright:
    /// `(immune status)`.
    pub no_status: bool,
    /// What its strikes leave on whoever they hurt, n in a hundred:
    /// `(inflicts poison n)`.
    pub inflicts: Option<(Status, u8)>,
    /// How often its strikes are on time, landing harder, in a hundred:
    /// `(timed n)`.
    pub timed: u8,
    /// What it does: `(on turn …)`, `(on attacked …)`, `(on dead …)`.
    pub script: Script,
    /// A rare kind it is now and then instead, chance in a hundred:
    /// `(rare gold-slime 5)`.
    pub rare: Option<(String, u8)>,
    /// How far ahead it sees, in tiles, placed without a `reach`:
    /// `(sight n)`, 1 if not given, 2 at most.
    pub sight: u8,
    /// Monsters that come with it into battle and take no turns, and whether
    /// each is only there through Scan★: `(point id)`, `(point id secret)`.
    pub points: Vec<(String, bool)>,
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
    /// How at home it is in each element called, `(affinity (ice 20) …)`, if
    /// not by what it casts and its own element: none of them in `(affinity)`.
    pub affinity: Option<[i8; 5]>,
    /// Skills it knows besides those its script uses, by id, for when it's
    /// called: `(knows skill …)`.
    pub knows: Vec<String>,
}

impl Monster {
    /// The skills its script uses, by number among `all`, each once, and
    /// those it `knows` besides: what it can do, called by its card. No
    /// doubles: those are by what each knows.
    pub fn skills(&self, all: &[Skill]) -> Vec<u16> {
        let mut skills = Vec::new();
        for op in &self.script.ops {
            if let Op::Skill(n) = *op
                && !matches!(all[usize::from(n)].kind, Kind::Double { .. })
                && !skills.contains(&n)
            {
                skills.push(n);
            }
        }
        let known = |n: &u16| self.knows.contains(&all[usize::from(*n)].id);
        for n in (0..all.len() as u16).filter(known) {
            if !skills.contains(&n) {
                skills.push(n);
            }
        }
        skills
    }
}

/// Reads the monster list.
///
/// ```text
/// (monster slime "Slime" "Slime" (hp 30) (attack 8) (defense 4) (speed 6) (ap 6) (gold 3))
/// (monster cyclops "Cyclops" "DemonCyclop" (hp 350) ... (music "34  - Fight") (boss)
///   (on turn (when (alone 5) (skill fire-call)) (attack)))
/// ```
pub fn monsters(src: &str, flags: &mut Flags, defs: Defs) -> Result<Vec<Monster>, String> {
    let mut monsters: Vec<Monster> = Vec::new();
    let mut scripts: Vec<Vec<Expr>> = Vec::new();
    for expr in read(src)? {
        let (head, args, line) = form(&expr)?;
        let ("monster", [id, name, sprite, stats @ ..]) = (head, args) else {
            return Err(format!(
                "line {line}: expected (monster id \"Name\" \"Sprite\" (hp n) (mp n) (attack n) (defense n) (speed n) (ap n) (gold n))"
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
            mp: 0,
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
            no_status: false,
            inflicts: None,
            timed: 0,
            script: Script::default(),
            rare: None,
            points: Vec::new(),
            steals: Vec::new(),
            sight: 1,
            routines: Vec::new(),
            anim: None,
            drain_anim: None,
            sap_anim: None,
            affinity: None,
            knows: Vec::new(),
        };
        once_each(
            stats,
            &["on", "steal", "routine", "anim", "immune", "point"],
        )?;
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
                    let name = Some(crate::anims::named(name, line)?.0);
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
                    m.anim = Some(crate::anims::named(name, line)?.0);
                    continue;
                }
                ("knows", skills, line) if !skills.is_empty() => {
                    for skill in skills {
                        let id = symbol(skill)?;
                        let kind = defs.skills.iter().find(|s| s.id == id).map(|s| s.kind);
                        if !kind.is_some_and(|k| crate::compile::for_monsters(k, defs.skills)) {
                            return Err(format!("line {line}: no skill {id} for a monster"));
                        }
                        m.knows.push(id.to_owned());
                    }
                    continue;
                }
                ("affinity", elements, _) => {
                    m.affinity = Some(crate::party::affinity(elements)?);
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
                ("point", [kind, secret @ ..], line) => {
                    let secret = match secret {
                        [] => false,
                        [word] if symbol(word) == Ok("secret") => true,
                        _ => {
                            return Err(format!(
                                "line {line}: expected (point id) or (point id secret)"
                            ));
                        }
                    };
                    if m.points.len() == MAX_POINTS {
                        return Err(format!("line {line}: {id} has {MAX_POINTS} points at most"));
                    }
                    m.points.push((symbol(kind)?.to_owned(), secret));
                    continue;
                }
                ("rare", [kind, n], _) => {
                    m.rare = Some((symbol(kind)?.to_owned(), int(n, 1..=99)? as u8));
                    continue;
                }
                ("immune", [Expr::Symbol(what, _)], _) if what == "status" => {
                    m.no_status = true;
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
                ("inflicts", [status, n], line) => {
                    let Some(status) = Status::named(symbol(status)?) else {
                        return Err(format!(
                            "line {line}: expected stun, burn, slow, shock, sleep or poison"
                        ));
                    };
                    m.inflicts = Some((status, int(n, 1..=100)? as u8));
                    continue;
                }
                ("timed", [n], _) => {
                    m.timed = int(n, 1..=100)? as u8;
                    continue;
                }
                ("hp", [n], _) => (&mut m.hp, n),
                ("mp", [n], _) => (&mut m.mp, n),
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
    let skills = defs.skills;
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
    // A flag of its own that's set and asked about by another, which it turns
    // into or was before, is no mistake.
    let all: Vec<Op> = (monsters.iter())
        .flat_map(|m| m.script.ops.iter().copied())
        .collect();
    let settled = |name: &str| {
        let own = flags.own.iter().position(|own| own == name);
        let own = own.map(|n| n as u8);
        let any = |is: &dyn Fn(&Op) -> bool| all.iter().any(is);
        any(&|op| matches!(op, Op::SetSelf(flag) if Some(*flag) == own))
            && any(&|op| matches!(op, Op::JumpIfSelf { flag, .. } if Some(*flag) == own))
    };
    for m in &mut monsters {
        let warnings = &mut m.script.warnings;
        warnings.retain(|w| !w.what.split(' ').next().is_some_and(settled));
        if let Some(unset) = warnings.iter().find(|w| w.code == UNSET) {
            return Err(format!("{}: {unset}", m.id));
        }
    }
    for m in &monsters {
        for n in m.skills(skills) {
            let skill = &skills[usize::from(n)];
            if skill.mp > m.mp {
                return Err(format!(
                    "{}: (mp n) of {} or more, for its {}",
                    m.id, skill.mp, skill.id
                ));
            }
        }
        if let Some((kind, _)) = &m.rare
            && !monsters.iter().any(|other| other.id == *kind)
        {
            return Err(format!("{}: no monster {kind} to be now and then", m.id));
        }
        for (kind, _) in &m.points {
            if !monsters.iter().any(|other| other.id == *kind) {
                return Err(format!("{}: no monster {kind} for its point", m.id));
            }
        }
    }
    Ok(monsters)
}
