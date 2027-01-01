//! What monsters do in battle.

use defs::{Aim, Boost, Effect, Kind, Offered};

use super::*;

/// What only monsters do.
pub(super) const DEEDS: &[&str] = &[
    "attack", "skill", "defend", "drop", "flee", "pass", "become", "summon", "split", "use",
    "retreat", "hurt", "dispel", "boost", "offer",
];

/// What may be done to someone in particular, their last word.
const AIMED: &[&str] = &["attack", "skill", "use"];

/// Whether a monster can use a skill of `kind`, one of `all`: not what's
/// about cards or the map. Of the boosts, only Haste; of the doubles, those
/// that heal.
pub(crate) fn for_monsters(kind: Kind, all: &[Skill]) -> bool {
    if let Kind::Double { spell, .. } = kind {
        return matches!(all[spell].kind, Kind::Heal(_));
    }
    matches!(
        kind,
        Kind::Spell(..)
            | Kind::Heal(_)
            | Kind::Sap(_)
            | Kind::Mirror(_)
            | Kind::Boost(Boost::Haste)
            | Kind::Tech(..)
            | Kind::Steal
            | Kind::Drain(_)
            | Kind::Charge { .. }
            | Kind::Stance(_)
            | Kind::Recall { .. }
            | Kind::Mime { .. }
            | Kind::Cover
            | Kind::Forage
            | Kind::Scan
    )
}

impl Compiler<'_> {
    /// A monster's action.
    pub(super) fn deed(&mut self, head: &str, args: &[Expr], line: Pos) -> Result<(), String> {
        if !self.monster {
            return Err(format!("line {line}: ({head} …) is for monsters"));
        }
        if self.section == "hurt" && !matches!(head, "hurt" | "drop" | "offer" | "dispel" | "boost")
        {
            return Err(format!(
                "line {line}: ({head} …) does nothing in (on hurt …), it isn't its turn"
            ));
        }
        let args = match args.split_last() {
            Some((last, rest)) if AIMED.contains(&head) => {
                match symbol(last).ok().and_then(Aim::named) {
                    Some(aim) => {
                        self.ops.push(Op::Aim(aim));
                        rest
                    }
                    None => args,
                }
            }
            _ => args,
        };
        let arity = |range| arity(head, args, line, range);
        match head {
            // (attack 250): that many in a hundred of its attack.
            "attack" => {
                arity(0..=1)?;
                let hard = args.first().map_or(Ok(100), |n| int(n, 1..=999))?;
                self.ops.push(Op::Attack(hard as u16));
            }
            "defend" | "flee" | "pass" | "retreat" | "dispel" => {
                arity(0..=0)?;
                self.ops.push(match head {
                    "defend" => Op::Defend,
                    "flee" => Op::Flee,
                    "pass" => Op::Pass,
                    "dispel" => Op::Dispel,
                    _ => Op::Retreat,
                });
            }
            // (boost power 9): for whoever did what's offered, or gave.
            "boost" => {
                arity(1..=2)?;
                let boost = symbol(&args[0]).ok().and_then(Boost::named);
                let boost = boost.ok_or_else(|| {
                    format!("line {line}: expected haste, guard, power, regen or focus")
                })?;
                let turns = args.get(1).map_or(Ok(3), |n| int(n, 1..=99))? as u8;
                self.ops.push(Op::Boost { boost, turns });
            }
            // (skill bolt): one the party could learn, or Drain.
            "skill" => {
                arity(1..=1)?;
                let id = symbol(&args[0])?;
                let Some(n) = self.skills.iter().position(|s| s.id == id) else {
                    return Err(format!("line {}: no skill {id}", args[0].pos()));
                };
                if !for_monsters(self.skills[n].kind, self.skills) {
                    return Err(format!(
                        "line {}: a monster can't use {id}, only spells, techniques, charges, \
                         stances, Steal, Drain, recalls, Mime, Cover, Forage, Scan and doubles that heal",
                        args[0].pos()
                    ));
                }
                self.ops.push(Op::Skill(n as u16));
            }
            // (hurt id n): HP off another in the battle.
            "hurt" => {
                arity(2..=2)?;
                let monster = self.monster_kind(&args[0])?;
                let damage = self.num(&args[1])?;
                self.ops.push(Op::Hurt { monster, damage });
            }
            // (offer "TALK" rin self …): what the party can do by Left from
            // now on, on their turn or anyone's.
            "offer" => {
                let expected = "(offer \"WORD\" who target …), who left out for anyone";
                let [Expr::Str(word, at), rest @ ..] = args else {
                    return Err(format!("line {line}: expected {expected}"));
                };
                let who = rest.first().and_then(|who| self.character(who).ok());
                let [target, body @ ..] = &rest[usize::from(who.is_some())..] else {
                    return Err(format!("line {line}: expected {expected}"));
                };
                let target = match symbol(target)? {
                    "party" => Offered::Party,
                    "self" => Offered::Own,
                    _ => Offered::Point(self.monster_kind(target)?),
                };
                if body.is_empty() {
                    return Err(format!("line {line}: {word} does nothing: {expected}"));
                }
                let end = self.label();
                self.ops.push(Op::Offer {
                    word: keep(&button_word(word, *at)?),
                    who,
                    at: target,
                    end,
                });
                // On the turn of whoever does it.
                let section = core::mem::replace(&mut self.section, "offer".into());
                self.run(body)?;
                self.section = section;
                self.ops.push(Op::End);
                self.place(end);
            }
            // (become id), (summon id), (split): another kind in its place,
            // or another beside it.
            "become" | "summon" => {
                arity(1..=2)?;
                let monster = self.monster_kind(&args[0])?;
                self.ops.push(match (head, &args[1..]) {
                    ("become", []) => Op::Become {
                        monster,
                        full: false,
                    },
                    ("become", [full]) if symbol(full) == Ok("full") => Op::Become {
                        monster,
                        full: true,
                    },
                    ("summon", []) => Op::Summon(monster),
                    _ => {
                        return Err(format!(
                            "line {line}: expected (become id), (become id full) or (summon id)"
                        ));
                    }
                });
            }
            "split" => {
                arity(0..=1)?;
                let full = match args {
                    [] => false,
                    [full] if symbol(full) == Ok("full") => true,
                    _ => return Err(format!("line {line}: expected (split) or (split full)")),
                };
                self.ops.push(Op::Split { full });
            }
            // (use apple): an item, as the party would; food heals its side.
            "use" => {
                arity(1..=1)?;
                let item = self.item(&args[0])?;
                if !matches!(
                    self.items[usize::from(item)].effect,
                    Effect::Heal(_)
                        | Effect::HealFull
                        | Effect::HealAll(_)
                        | Effect::Revive(_)
                        | Effect::Spell(..)
                ) {
                    return Err(format!(
                        "line {line}: a monster can (use …) food, a revive or a scroll"
                    ));
                }
                self.ops.push(Op::UseOwn(item));
            }
            "drop" => {
                arity(2..=2)?;
                let chance = int(&args[1], 1..=100)? as u8;
                self.ops.push(match self.card(&args[0]) {
                    Some(card) => Op::DropCard { card, chance },
                    None => Op::Drop {
                        item: self.item(&args[0])?,
                        chance,
                    },
                });
            }
            _ => return Err(format!("line {line}: unknown command {head}")),
        }
        Ok(())
    }
}
