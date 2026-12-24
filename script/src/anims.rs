//! `anims.lisp`: how blows, spells and techniques play out in battle, and
//! the effects they play.

use crate::{Expr, Monster, Pos, Reach, SFX, Skill, SkillKind, form, int, read, string, symbol};

/// An effect: frames side by side, played over someone or thrown.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Fx {
    pub name: String,
    /// Its sheet, in the pack's `FX`.
    pub file: String,
    /// How wide a frame is, in pixels.
    pub width: u16,
    /// Ticks a frame shows.
    pub pace: u8,
    /// The one frame to show, of a sheet of different ones.
    pub frame: Option<u8>,
}

/// An animation: its steps, one after another.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Anim {
    pub name: String,
    pub steps: Vec<AnimStep>,
}

/// How one of the party holds themselves; the names match the game's
/// `battle::Pose`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AnimPose {
    Stand,
    Attack,
    /// Arms up, casting.
    Cheer,
}

/// A step of an animation; the names match the game's `anim::Beat`.
/// Effects are numbers into [`Anims::effects`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum AnimStep {
    /// A sound effect, by its `Sfx` name.
    Sound(&'static str),
    Pose(AnimPose),
    /// How the other of a double holds themselves.
    Partner(AnimPose),
    /// A small step in toward the target, in so many ticks.
    Lunge(u8),
    /// Up to the target, so many pixels a tick.
    Run(u8),
    /// Back to where they stand, in so many ticks.
    Back(u8),
    /// An effect over each of those it's at, or whoever does it, a frame
    /// every so many ticks.
    Effect {
        effect: usize,
        pace: u8,
        own: bool,
    },
    /// What it does lands.
    Hit,
    /// The screen shakes so many ticks.
    Shake(u8),
    /// The screen flashes white.
    Flash,
    /// So many ticks, or till the effects playing are over.
    Wait(Option<u8>),
    /// A line or a zone of them, cut one by one as what cuts passes, an
    /// effect on each: the user, dashing, or what's thrown or swirls.
    Cut {
        reach: Reach,
        thrown: Option<usize>,
        each: Option<usize>,
        /// An effect left behind, again and again, by what cuts.
        trail: Option<usize>,
    },
    /// Something thrown once round all of those it's at, for the party.
    Round {
        thrown: usize,
        trail: Option<usize>,
    },
}

/// What's in `anims.lisp`.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Anims {
    pub effects: Vec<Fx>,
    pub anims: Vec<Anim>,
}

/// The animations the game plays unless a skill or a monster names
/// another: the party's plain strike and a monster's, a theft, a bomb's
/// blast over every foe, the spells by element, a scroll's, used by a
/// monster, and what helps: healing, food too, a Mirror, a boost, and
/// coming back from the fallen.
pub const ANIMS: [&str; 16] = [
    "slash",
    "claw",
    "steal",
    "blast",
    "fire",
    "ice",
    "thunder",
    "rock",
    "fire-scroll",
    "ice-scroll",
    "thunder-scroll",
    "rock-scroll",
    "heal",
    "mirror",
    "boost",
    "revive",
];

/// What an animation is for, which says what it has to do.
#[derive(Clone, Copy)]
enum For {
    /// Something landing on whoever it's at, its `(hit)`.
    One,
    /// A technique at a line or a zone, cutting along it.
    Reach(Reach),
    /// A monster's, at one of the party: either.
    Monster,
    /// Nothing lands: a Mirror, a boost, coming back.
    Show,
}

impl Anims {
    /// The number of the animation named `name`.
    pub fn named(&self, name: &str) -> Option<usize> {
        self.anims.iter().position(|a| a.name == name)
    }

    /// Whether there's all the game needs: the animations it plays by
    /// itself, and those `skills` and `monsters` name, each fit for what
    /// it's for: a technique at a line or a zone cuts along it, what
    /// strikes or heals lands.
    pub fn check(&self, skills: &[Skill], monsters: &[Monster]) -> Result<(), String> {
        for name in ANIMS {
            let what = match name {
                "mirror" | "boost" | "revive" => For::Show,
                _ => For::One,
            };
            self.fits(name, what)
                .map_err(|e| format!("anims.lisp: {e}"))?;
        }
        for skill in skills {
            if let Some(name) = skill.anim() {
                let reaching = |tech: &Skill| match tech.kind {
                    SkillKind::Tech(_, reach) if reach != Reach::One => For::Reach(reach),
                    _ => For::One,
                };
                let what = match skill.kind {
                    SkillKind::Double { spell, .. }
                        if matches!(skills[spell].kind, SkillKind::Heal(_)) =>
                    {
                        For::One
                    }
                    SkillKind::Double { tech, .. } => reaching(&skills[tech]),
                    SkillKind::Mirror(_) | SkillKind::Boost(_) => For::Show,
                    _ => reaching(skill),
                };
                self.fits(name, what)
                    .map_err(|e| format!("skills.lisp: {}: {e}", skill.id))?;
            }
        }
        for monster in monsters {
            let own = [&monster.anim, &monster.drain_anim, &monster.sap_anim];
            for name in own.into_iter().flatten() {
                self.fits(name, For::Monster)
                    .map_err(|e| format!("monsters.lisp: {}: {e}", monster.id))?;
            }
        }
        Ok(())
    }

    /// Whether the animation `name` is there, and does what it's for.
    fn fits(&self, name: &str, what: For) -> Result<(), String> {
        let n = self
            .named(name)
            .ok_or_else(|| format!("no anim {name} in anims.lisp"))?;
        let steps = &self.anims[n].steps;
        let lands = steps.contains(&AnimStep::Hit);
        let cuts = steps.iter().find_map(|s| match s {
            AnimStep::Cut { reach, .. } => Some(*reach),
            _ => None,
        });
        match (what, cuts) {
            (For::Reach(reach), Some(cut)) if cut.line() == reach.line() => Ok(()),
            (For::Reach(reach), _) if reach.line() => {
                Err(format!("the anim {name} needs a (dash) or a (throw …)"))
            }
            (For::Reach(_), _) => Err(format!("the anim {name} needs a (circle …) or a (spin …)")),
            (For::One | For::Show, Some(_)) => {
                Err(format!("the anim {name} is for a line or a zone of foes"))
            }
            (For::One | For::Monster, None) if !lands => {
                Err(format!("the anim {name} needs a (hit)"))
            }
            _ => Ok(()),
        }
    }
}

/// Reads `anims.lisp`:
///
/// ```text
/// (effect slash "Attack/Cut/SpriteSheet.png" 32)
/// (anim slash (pose attack) (lunge) (effect slash) (hit) (wait 10) (back))
/// ```
pub fn anims(src: &str) -> Result<Anims, String> {
    let mut all = Anims::default();
    for expr in read(src)? {
        let (head, args, line) = form(&expr)?;
        match (head, args) {
            ("effect", [name, file, width, how @ ..]) => {
                let name = symbol(name)?.to_owned();
                if all.effects.iter().any(|e| e.name == name) {
                    return Err(format!("line {line}: effect {name} defined twice"));
                }
                let mut effect = Fx {
                    name,
                    file: string(file)?.to_owned(),
                    width: int(width, 1..=256)? as u16,
                    pace: 4,
                    frame: None,
                };
                for how in how {
                    match form(how)? {
                        ("pace", [n], _) => effect.pace = int(n, 1..=60)? as u8,
                        ("frame", [n], _) => effect.frame = Some(int(n, 0..=63)? as u8),
                        (_, _, line) => {
                            return Err(format!("line {line}: expected (pace ticks) or (frame n)"));
                        }
                    }
                }
                all.effects.push(effect);
            }
            ("anim", [name, steps @ ..]) => {
                let name = symbol(name)?.to_owned();
                if all.named(&name).is_some() {
                    return Err(format!("line {line}: anim {name} defined twice"));
                }
                let steps = steps
                    .iter()
                    .map(|s| step(s, &all.effects))
                    .collect::<Result<Vec<_>, _>>()?;
                check_steps(&steps).map_err(|e| format!("line {line}: {name}: {e}"))?;
                all.anims.push(Anim { name, steps });
            }
            _ => {
                return Err(format!(
                    "line {line}: expected (effect name \"file\" width …) or (anim name step …)"
                ));
            }
        }
    }
    Ok(all)
}

/// Whether `steps` make an animation: if they land, it's a moment after the
/// start; or they cut along a line or a zone, once, not both.
fn check_steps(steps: &[AnimStep]) -> Result<(), String> {
    let takes = |s: &AnimStep| {
        !matches!(
            s,
            AnimStep::Sound(_)
                | AnimStep::Pose(_)
                | AnimStep::Partner(_)
                | AnimStep::Effect { .. }
                | AnimStep::Shake(_)
                | AnimStep::Flash
                | AnimStep::Hit
        )
    };
    let hits = steps.iter().filter(|s| **s == AnimStep::Hit).count();
    let cuts = (steps.iter())
        .filter(|s| matches!(s, AnimStep::Cut { .. }))
        .count();
    match (hits, cuts) {
        (0, 1) => return Ok(()),
        (0, 0) => return Ok(()),
        (1.., 0) => {}
        _ => return Err("it's (hit), or one dash, throw, circle or spin".into()),
    }
    let first = steps.iter().position(|s| *s == AnimStep::Hit).unwrap_or(0);
    match steps[..first].iter().any(takes) {
        true => Ok(()),
        false => Err("the first (hit) needs a step that takes time before it".into()),
    }
}

/// One step, naming `effects`.
fn step(expr: &Expr, effects: &[Fx]) -> Result<AnimStep, String> {
    let (head, args, line) = form(expr)?;
    let effect = |e: &Expr| {
        let name = symbol(e)?;
        (effects.iter().position(|e| e.name == name))
            .ok_or_else(|| format!("line {}: no effect {name} before it", e.pos()))
    };
    let ticks = |default: u8, most: i64| match args {
        [] => Ok(default),
        [n] => int(n, 1..=most).map(|n| n as u8),
        _ => Err(format!("line {line}: ({head}) takes one number at most")),
    };
    let cut = |reach, thrown: Option<&Expr>, effects: &[Expr]| {
        if effects.len() > 2 {
            return Err(format!(
                "line {line}: an effect on each and one left behind, at most"
            ));
        }
        Ok(AnimStep::Cut {
            reach,
            thrown: thrown.map(effect).transpose()?,
            each: effects.first().map(effect).transpose()?,
            trail: effects.get(1).map(effect).transpose()?,
        })
    };
    let pose = |pose: &Expr| match symbol(pose)? {
        "stand" => Ok(AnimPose::Stand),
        "attack" => Ok(AnimPose::Attack),
        "cheer" => Ok(AnimPose::Cheer),
        _ => Err(format!("line {line}: expected stand, attack or cheer")),
    };
    Ok(match (head, args) {
        ("sound", [name]) => {
            let name = symbol(name)?;
            let sfx = SFX.iter().find(|(s, _)| s.to_lowercase() == name);
            let (sfx, _) = sfx.ok_or_else(|| format!("line {line}: no sound {name}"))?;
            AnimStep::Sound(sfx)
        }
        ("pose", [how]) => AnimStep::Pose(pose(how)?),
        ("pose", [how, who]) if symbol(who) == Ok("partner") => AnimStep::Partner(pose(how)?),
        ("lunge", _) => AnimStep::Lunge(ticks(8, 60)?),
        ("walk-to", _) => AnimStep::Run(ticks(2, 16)?),
        ("run-to", _) => AnimStep::Run(ticks(4, 16)?),
        ("back", _) => AnimStep::Back(ticks(8, 60)?),
        ("effect", [name, how @ ..]) => {
            let effect = effect(name)?;
            let (mut pace, mut own) = (effects[effect].pace, false);
            for how in how {
                match how {
                    Expr::Symbol(s, _) if s == "self" => own = true,
                    n => pace = int(n, 1..=60)? as u8,
                }
            }
            AnimStep::Effect { effect, pace, own }
        }
        ("hit", []) => AnimStep::Hit,
        ("shake", [n]) => AnimStep::Shake(int(n, 1..=60)? as u8),
        ("flash", []) => AnimStep::Flash,
        ("wait", []) => AnimStep::Wait(None),
        ("wait", [n]) => AnimStep::Wait(Some(int(n, 1..=240)? as u8)),
        ("dash", effects) => cut(Reach::Dash, None, effects)?,
        ("throw", [what, effects @ ..]) => cut(Reach::Stone, Some(what), effects)?,
        ("circle", [what, effects @ ..]) => cut(Reach::Shuriken, Some(what), effects)?,
        ("spin", [what, effects @ ..]) => cut(Reach::Spin, Some(what), effects)?,
        ("round", [what]) => AnimStep::Round {
            thrown: effect(what)?,
            trail: None,
        },
        ("round", [what, trail]) => AnimStep::Round {
            thrown: effect(what)?,
            trail: Some(effect(trail)?),
        },
        _ => {
            return Err(format!(
                "line {line}: expected (sound name), (pose attack), (lunge), (walk-to), (run-to), \
                 (back), (effect name), (hit), (shake n), (flash), (wait), (dash), (throw what), \
                 (circle what), (spin what) or (round what)"
            ));
        }
    })
}

impl AnimStep {
    /// Rust expression building the game's `anim::Beat`.
    pub fn to_rust(&self) -> String {
        match self {
            AnimStep::Sound(sfx) => format!("Beat::Sound(Sfx::{sfx})"),
            AnimStep::Pose(pose) => format!("Beat::Pose(Pose::{pose:?})"),
            AnimStep::Partner(pose) => format!("Beat::Partner(Pose::{pose:?})"),
            AnimStep::Wait(n) => format!("Beat::Wait({n:?})"),
            AnimStep::Cut {
                reach,
                thrown,
                each,
                trail,
            } => format!(
                "Beat::Cut {{ reach: Reach::{reach:?}, thrown: {thrown:?}, each: {each:?}, \
                 trail: {trail:?} }}"
            ),
            other => format!("Beat::{other:?}"),
        }
    }
}

impl Skill {
    /// The animation it plays, if it does: the one it names (a double's
    /// always there), or a spell's element's or what it helps with, a
    /// strike, or by how it reaches a line or a zone.
    pub fn anim(&self) -> Option<&str> {
        if let Some((name, _)) = &self.anim {
            return Some(name);
        }
        Some(match self.kind {
            SkillKind::Spell(spell, _) => spell.anim(),
            SkillKind::Sap(_) => "ice",
            SkillKind::Tech(_, reach) => match reach {
                Reach::One => "slash",
                Reach::Dash => "dash",
                Reach::Stone => "stone",
                Reach::Shuriken => "shuriken",
                Reach::Spin => "spin",
            },
            SkillKind::Steal | SkillKind::Card => "steal",
            SkillKind::Heal(_) => "heal",
            SkillKind::Mirror(_) => "mirror",
            SkillKind::Boost(_) => "boost",
            _ => return None,
        })
    }
}

impl crate::Spell {
    /// The animation of a spell of its element.
    pub fn anim(self) -> &'static str {
        match self {
            crate::Spell::Fire => "fire",
            crate::Spell::Ice => "ice",
            crate::Spell::Thunder => "thunder",
            crate::Spell::Rock => "rock",
        }
    }
}

/// `(anim name)` in a skill or a monster: the name and where.
pub(crate) fn named(args: &[Expr], line: Pos) -> Result<(String, Pos), String> {
    match args {
        [name] => Ok((symbol(name)?.to_owned(), line)),
        _ => Err(format!("line {line}: expected (anim name)")),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const EFFECTS: &str = "(effect slash \"Cut.png\" 32) \
        (effect pebble \"Rock.png\" 16 (pace 2) (frame 1))";

    fn read_one(anim: &str) -> Result<Vec<AnimStep>, String> {
        anims(&format!("{EFFECTS} {anim}")).map(|a| a.anims[0].steps.clone())
    }

    /// Effects with their pace, and an animation's steps, naming them; what
    /// makes no animation, refused.
    #[test]
    fn anims_and_their_effects() {
        let all = anims(EFFECTS).unwrap();
        let pebble = &all.effects[1];
        assert_eq!(
            (pebble.width, pebble.pace, pebble.frame),
            (16, 2, Some(1)),
            "{pebble:?}"
        );
        let slash = "(anim slash (pose attack) (sound slash) (lunge) (effect slash) (hit) (wait 10) (back 6))";
        assert_eq!(
            read_one(slash).unwrap(),
            [
                AnimStep::Pose(AnimPose::Attack),
                AnimStep::Sound("Slash"),
                AnimStep::Lunge(8),
                AnimStep::Effect {
                    effect: 0,
                    pace: 4,
                    own: false
                },
                AnimStep::Hit,
                AnimStep::Wait(Some(10)),
                AnimStep::Back(6),
            ]
        );
        let cut = read_one("(anim skip (throw pebble slash))").unwrap();
        let expected = AnimStep::Cut {
            reach: Reach::Stone,
            thrown: Some(1),
            each: Some(0),
            trail: None,
        };
        assert_eq!(cut, [expected]);
        let wheel = read_one("(anim wheel (pose cheer partner) (round pebble slash) (hit))");
        let expected = [
            AnimStep::Partner(AnimPose::Cheer),
            AnimStep::Round {
                thrown: 1,
                trail: Some(0),
            },
            AnimStep::Hit,
        ];
        assert_eq!(wheel.unwrap(), expected);
        let wrong = |anim: &str| read_one(anim).unwrap_err();
        assert!(wrong("(anim a (dash slash slash slash))").contains("one left behind"));
        assert!(wrong("(anim a (sound hit) (hit))").contains("takes time before it"));
        assert!(wrong("(anim a (lunge) (hit) (dash))").contains("or one dash"));
        assert!(wrong("(anim a (effect nope) (wait) (hit))").contains("no effect nope"));
        assert!(wrong("(anim a (sound nope) (wait 1) (hit))").contains("no sound nope"));
        assert!(wrong("(anim a (jump))").contains("expected (sound name)"));
    }

    /// A skill's animation is there, and does what the skill does: a line's
    /// cuts along it, a strike lands.
    #[test]
    fn anims_fit_their_skills() {
        let own: Vec<String> = (ANIMS.iter())
            .map(|a| format!("(anim {a} (wait 1) (hit))"))
            .collect();
        let all = anims(&format!("{EFFECTS} {} (anim dash (dash))", own.join(" "))).unwrap();
        let check = |how: &str| {
            let tech = format!("(tech t \"T\" (hit 100) {how} (mp 1) (learn 1) \"About.\")");
            all.check(&crate::skills(&tech).unwrap(), &[])
        };
        assert_eq!(check(""), Ok(()));
        assert_eq!(check("(line dash)"), Ok(()));
        assert_eq!(check("(line stone) (anim dash)"), Ok(()));
        assert!(check("(line stone)").unwrap_err().contains("no anim stone"));
        assert!(check("(anim dash)").unwrap_err().contains("for a line"));
        assert!(
            check("(zone spin) (anim dash)")
                .unwrap_err()
                .contains("(spin …)")
        );
        assert!(
            check("(line dash) (anim slash)")
                .unwrap_err()
                .contains("(dash)")
        );
        // What strikes or heals lands; a boost needn't.
        let shown = anims(&format!(
            "{EFFECTS} {} (anim glow (effect slash))",
            own.join(" ")
        ));
        let check = |spell: &str| {
            let spell = format!("(spell s \"S\" {spell} (mp 1) (learn 1) (anim glow) \"About.\")");
            shown
                .as_ref()
                .unwrap()
                .check(&crate::skills(&spell).unwrap(), &[])
        };
        assert_eq!(check("(boost haste)"), Ok(()));
        assert!(check("(heal 30)").unwrap_err().contains("needs a (hit)"));
        assert!(check("(fire 30)").unwrap_err().contains("needs a (hit)"));
        let few = anims(EFFECTS).unwrap();
        assert!(few.check(&[], &[]).unwrap_err().contains("no anim slash"));
    }
}
