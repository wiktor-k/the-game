//! What monsters do in battle.

use defs::{Aim, Effect};

use super::*;

/// What only monsters do.
pub(super) const DEEDS: &[&str] = &[
    "attack", "drain", "steal", "sap", "fire", "ice", "thunder", "rock", "heal-all", "revive",
    "drop", "flee", "pass", "become", "summon", "split", "use", "retreat", "tech", "mirror",
    "hurt",
];

/// What NPCs do too, in another way.
pub(super) const DEEDS_TOO: &[&str] = &["cast", "heal"];

/// What may be done to someone in particular, their last word.
const AIMED: &[&str] = &[
    "attack", "drain", "steal", "sap", "fire", "ice", "thunder", "rock", "cast", "heal", "use",
];

impl Compiler<'_> {
    /// A monster's action.
    pub(super) fn deed(&mut self, head: &str, args: &[Expr], line: Pos) -> Result<(), String> {
        if !self.monster {
            return Err(format!("line {line}: ({head} …) is for monsters"));
        }
        if self.section == "hurt" && !matches!(head, "hurt" | "drop") {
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
            "drain" | "steal" | "revive" | "flee" | "pass" | "retreat" => {
                arity(0..=0)?;
                self.ops.push(match head {
                    "drain" => Op::Drain,
                    "steal" => Op::Steal,
                    "flee" => Op::Flee,
                    "pass" => Op::Pass,
                    "retreat" => Op::Retreat,
                    _ => Op::Revive,
                });
            }
            "tech" => {
                arity(1..=1)?;
                let id = symbol(&args[0])?;
                let tech = self.skills.iter().position(|s| s.id == id);
                match tech.filter(|&n| matches!(self.skills[n].kind, Kind::Tech(..))) {
                    Some(n) => self.ops.push(Op::Tech(n as u16)),
                    None => return Err(format!("line {}: no technique {id}", args[0].pos())),
                }
            }
            "mirror" => {
                arity(1..=1)?;
                self.ops.push(Op::Mirror(int(&args[0], 1..=9)? as u8));
            }
            "sap" => {
                arity(1..=1)?;
                self.ops.push(Op::Sap(int(&args[0], 1..=999)? as u16));
            }
            _ if let Some(spell) = Spell::named(head) => {
                arity(1..=1)?;
                self.ops
                    .push(Op::Spell(spell, int(&args[0], 1..=9999)? as u16));
            }
            // (hurt id n): HP off another in the battle.
            "hurt" => {
                arity(2..=2)?;
                let id = symbol(&args[0])?;
                let Some(monster) = self.monsters.iter().position(|m| m.id == id) else {
                    return Err(format!("line {}: unknown monster {id}", args[0].pos()));
                };
                let damage = self.num(&args[1])?;
                self.ops.push(Op::Hurt {
                    monster: monster as u16,
                    damage,
                });
            }
            // (become id), (summon id), (split): another kind in its place,
            // or another beside it.
            "become" | "summon" => {
                arity(1..=2)?;
                let id = symbol(&args[0])?;
                let Some(monster) = self.monsters.iter().position(|m| m.id == id) else {
                    return Err(format!("line {}: unknown monster {id}", args[0].pos()));
                };
                let monster = monster as u16;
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
            // (cast fire-scroll): a scroll's spell, the scroll shown.
            "cast" => {
                arity(1..=1)?;
                let item = self.item(&args[0])?;
                if !matches!(self.items[usize::from(item)].effect, Effect::Spell(..)) {
                    return Err(format!(
                        "line {line}: (cast …) needs a scroll, a spell item"
                    ));
                }
                self.ops.push(Op::Cast(item));
            }
            // A monster heals one of its side; an NPC, the party.
            "heal" => {
                arity(1..=1)?;
                self.ops.push(Op::HealAlly(int(&args[0], 1..=9999)? as u16));
            }
            "heal-all" => {
                arity(1..=1)?;
                self.ops
                    .push(Op::HealAllies(int(&args[0], 1..=9999)? as u16));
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
