//! Monsters' turns: what their scripts decide, and what they do.

use super::*;

/// `percent` in a hundred of `attack`.
fn harder(attack: u16, percent: u16) -> u16 {
    (u32::from(attack) * u32::from(percent) / 100).min(u16::MAX.into()) as u16
}

impl Battle {
    /// Monster `i`'s turn, as its script decides; it attacks if there's no
    /// script. Stunned, it loses the turn; burning, it loses HP first.
    pub(super) fn enemy_turn(&mut self, i: usize, party: &Party, npcs: &mut [Npc]) -> Option<Sfx> {
        let alone = self.alone(i);
        let enemy = &mut self.enemies[i];
        enemy.turns = enemy.turns.saturating_add(1);
        enemy.emote = None;
        enemy.alone = if alone {
            enemy.alone.saturating_add(1)
        } else {
            0
        };
        // A status counts down with its turns.
        let status = enemy.status;
        if let Some((what, turns)) = status {
            enemy.status = (turns > 1).then_some((what, turns - 1));
        }
        match status.map(|(what, _)| what) {
            Some(Status::Stun | Status::Sleep) => {
                self.phase = self.after_act();
                return None;
            }
            Some(Status::Burn) => {
                let burn = (enemy.max_hp / 10).max(1);
                enemy.hp = enemy.hp.saturating_sub(burn);
                let (who, gone) = (Fighter::Enemy(i), enemy.hp == 0);
                self.popup(self.over(who), burn, Number::Damage);
                if gone {
                    let (phase, sound) = self.after_hit(who, who, Blow::Other, party, npcs);
                    self.phase = phase;
                    return sound.or(Some(Sfx::Fire));
                }
            }
            _ => {}
        }
        let deed = self
            .decide(i, self.enemies[i].def.turn)
            .unwrap_or((Deed::Attack(100), None));
        let (phase, sound) = self.deed(i, deed, None, party, npcs);
        self.phase = phase;
        sound
    }

    /// Runs monster `e`'s script from `start`: saying things, leaving
    /// things behind, until it decides what to do, if anything.
    pub(super) fn decide(&mut self, e: usize, start: Option<u16>) -> Option<(Deed, Option<Aimed>)> {
        let (def, twice) = (self.enemies[e].def, self.enemies[e].overkilled);
        let mut pc = usize::from(start?);
        let (mut dropped, mut ending) = (false, false);
        let mut aim = None;
        for _ in 0..MAX_STEPS {
            let op = *def.ops.get(pc)?;
            pc += 1;
            // An aim is for the action right after it.
            let aimed = aim.take();
            let jump = |pc: &mut usize, yes: bool, value: bool, target: u16| {
                if yes == value {
                    *pc = usize::from(target);
                }
            };
            // Ending the battle, the rest still says and triggers things,
            // but does nothing else.
            let action = matches!(
                op,
                Op::Attack(_)
                    | Op::Pass
                    | Op::Flee
                    | Op::Drain
                    | Op::Steal
                    | Op::Snatch(_)
                    | Op::Retreat
                    | Op::Tech(_)
                    | Op::Mirror(_)
                    | Op::Sap(_)
                    | Op::Spell(..)
                    | Op::Cast(_)
                    | Op::HealAlly(_)
                    | Op::HealAllies(_)
                    | Op::Revive
            );
            if ending && action {
                continue;
            }
            let deed = match op {
                Op::Attack(hard) => Some(Deed::Attack(hard)),
                Op::Pass => Some(Deed::Pass),
                Op::Flee => Some(Deed::Flee),
                Op::Retreat => Some(Deed::Retreat),
                Op::Drain => Some(Deed::Drain),
                Op::Steal => Some(Deed::Steal),
                Op::Snatch(item) => Some(Deed::Snatch(item)),
                Op::Tech(skill) => Some(Deed::Tech(skill)),
                Op::Mirror(turns) => Some(Deed::Mirror(turns)),
                Op::Sap(mp) => Some(Deed::Sap(mp)),
                Op::Spell(spell, damage) => Some(Deed::Spell(spell, damage)),
                Op::Cast(item) => Some(Deed::Cast(usize::from(item))),
                // Aimed at one of the party, healing them; else only with
                // someone to heal or bring back.
                Op::HealAlly(hp) if aimed.is_some() => Some(Deed::Mend(hp)),
                Op::HealAlly(hp) if self.hurt().next().is_some() => Some(Deed::Heal(hp)),
                Op::HealAllies(hp) if self.hurt().next().is_some() => Some(Deed::HealAll(hp)),
                Op::Revive if self.fallen_others(e) != 0 => Some(Deed::Revive),
                // An item, as the party would; food and revives only with
                // someone for them.
                Op::UseOwn(item) => match ITEMS[usize::from(item)].effect {
                    Effect::Spell(..) => Some(Deed::Cast(usize::from(item))),
                    Effect::Revive(_) if self.fallen_others(e) != 0 => {
                        Some(Deed::Eat(usize::from(item)))
                    }
                    Effect::Heal(_) | Effect::HealFull | Effect::HealAll(_)
                        if self.hurt().next().is_some() =>
                    {
                        Some(Deed::Eat(usize::from(item)))
                    }
                    _ => None,
                },
                Op::Become { monster, full } => Some(Deed::Become(monster, full)),
                // Only with room for another, and HP to share.
                Op::Summon(monster) if self.room() => Some(Deed::Summon(monster)),
                Op::Split { full } if self.room() && (full || self.enemies[e].hp > 1) => {
                    Some(Deed::Split(full))
                }
                _ => None,
            };
            if deed.is_some() {
                return deed.map(|deed| (deed, aimed));
            }
            match op {
                Op::Aim(to) => aim = Some(to),
                Op::SetSelf(flag) => self.enemies[e].flags |= 1 << flag,
                Op::ClearSelf(flag) => self.enemies[e].flags &= !(1 << flag),
                Op::JumpIfSelf {
                    flag,
                    value,
                    target,
                } => jump(
                    &mut pc,
                    self.enemies[e].flags & 1 << flag != 0,
                    value,
                    target,
                ),
                Op::JumpIfCompare {
                    left,
                    cmp,
                    right,
                    value,
                    target,
                } => {
                    // Battles see no money or items, nor divide by 0.
                    let leaf = self.leaf(e);
                    let (a, b) = (left.value(&leaf), right.value(&leaf));
                    let yes = cmp.holds(a.unwrap_or(0), b.unwrap_or(0));
                    jump(&mut pc, yes, value, target);
                }
                Op::EndBattle => ending = true,
                // A weak point passes a blow on to its boss.
                Op::Hurt { monster, damage } => {
                    let damage = damage.value(&self.leaf(e)).unwrap_or(0);
                    let damage = damage.min(u32::from(u16::MAX)) as u16;
                    let kind = kind_of(monster);
                    let hurt = (0..self.enemies.len()).find(|&b| {
                        b != e && self.enemies[b].hp > 0 && core::ptr::eq(self.enemies[b].def, kind)
                    });
                    if let Some(b) = hurt {
                        let boss = &mut self.enemies[b];
                        boss.hp = boss.hp.saturating_sub(damage);
                        self.popup(self.over(Fighter::Enemy(b)), damage, Number::Damage);
                    }
                }
                Op::Trigger(event) => {
                    let _ = self.events.push(event);
                }
                Op::Say(text) => self.say(format_args!("{text}")),
                Op::Emote(emote, _) => self.enemies[e].emote = Some(emote),
                // One thing left behind, the first that comes up (the
                // rarest), and anything sure on top; cards only with the
                // Cards to keep them in.
                Op::Drop { item, chance }
                    if chance >= 100 || self.drop(&mut dropped, chance, twice) =>
                {
                    let n = &mut self.dropped[usize::from(item)];
                    *n = n.saturating_add(1);
                }
                Op::DropCard { card, chance }
                    if self.cards && (chance >= 100 || self.drop(&mut dropped, chance, twice)) =>
                {
                    let n = &mut self.dropped_cards[usize::from(card)];
                    *n = n.saturating_add(1);
                    // An overkill's comes a level up.
                    if twice {
                        let n = &mut self.levelled_cards[usize::from(card)];
                        *n = n.saturating_add(1);
                    }
                }
                Op::Jump(target) => pc = usize::from(target),
                // One of the jumps after it, at random.
                Op::OneOf(n) => pc += (self.roll() % u32::from(n.max(1))) as usize,
                Op::JumpIfChance {
                    percent,
                    value,
                    target,
                } => {
                    let yes = self.roll() % 100 < u32::from(percent);
                    jump(&mut pc, yes, value, target);
                }
                Op::JumpIfAlone {
                    turns,
                    value,
                    target,
                } => {
                    let enemy = &self.enemies[e];
                    let yes = self.alone(e) && (turns == 0 || enemy.alone == turns);
                    jump(&mut pc, yes, value, target);
                }
                Op::JumpIfHpBelow {
                    percent,
                    value,
                    target,
                } => {
                    let hp = u32::from(self.enemies[e].hp) * 100;
                    jump(
                        &mut pc,
                        hp < u32::from(self.enemies[e].max_hp) * u32::from(percent),
                        value,
                        target,
                    );
                }
                Op::End => return ending.then_some((Deed::End, None)),
                _ => {}
            }
        }
        None
    }

    /// What monster `e` doing `deed` to party member `target` (or anyone
    /// still standing) takes: the act and its sound.
    pub(super) fn deed(
        &mut self,
        e: usize,
        (deed, aim): (Deed, Option<Aimed>),
        target: Option<usize>,
        party: &Party,
        npcs: &mut [Npc],
    ) -> (Phase, Option<Sfx>) {
        let (phase, sound) = self.do_deed(e, (deed, aim), target, party, npcs);
        self.catch(deed, phase, party);
        (phase, sound)
    }

    /// A monster's spell or technique at one of the party with the Empty
    /// Scroll in their accessory's slot: the scroll of it, theirs now,
    /// the slot empty (in [`Battle::update`]).
    pub(super) fn catch(&mut self, deed: Deed, phase: Phase, party: &Party) {
        let teaching = |skill: usize| (0..ITEM_COUNT).find(|&i| skills::taught(i) == Some(skill));
        let (m, scroll) = match (phase, deed) {
            (
                Phase::Act(
                    Played {
                        who: Fighter::Enemy(_),
                        target: Fighter::Party(m),
                        impact:
                            Impact::Spell {
                                spell, scroll, sap, ..
                            },
                        ..
                    },
                    _,
                ),
                _,
            ) => {
                let spell_scroll = |i: usize| {
                    ITEMS[i].teaches.is_some()
                        && matches!(ITEMS[i].effect, Effect::Spell(s, _) if s == spell)
                };
                let sap_scroll = |i: usize| {
                    skills::taught(i).is_some_and(|s| matches!(SKILLS[s].kind, Kind::Sap(_)))
                };
                let found = match (scroll, sap) {
                    (Some(item), _) if ITEMS[item].teaches.is_some() => Some(item),
                    (_, true) => (0..ITEM_COUNT).find(|&i| sap_scroll(i)),
                    _ => (0..ITEM_COUNT).find(|&i| spell_scroll(i)),
                };
                (m, found)
            }
            (
                Phase::Act(
                    Played {
                        target: Fighter::Party(m),
                        impact: Impact::Strike { .. },
                        ..
                    },
                    _,
                ),
                Deed::Tech(skill),
            ) => (m, teaching(usize::from(skill))),
            _ => return,
        };
        let taken = self.caught.iter().any(|&(c, _)| c == m);
        if let Some(scroll) = scroll
            && party[m].catching()
            && !taken
        {
            let _ = self.caught.push((m, scroll));
        }
    }

    pub(super) fn do_deed(
        &mut self,
        e: usize,
        (deed, aim): (Deed, Option<Aimed>),
        target: Option<usize>,
        party: &Party,
        npcs: &mut [Npc],
    ) -> (Phase, Option<Sfx>) {
        // Whom its script aimed it at, if it did: `Some(None)` for anyone.
        let aimed = aim.map(|aim| match aim {
            Aimed::Last => self.enemies[e].last.map(usize::from),
            Aimed::Giver => self.enemies[e].giver.map(usize::from),
            Aimed::Random => None,
        });
        let target = aimed.unwrap_or(target);
        if deed == Deed::End {
            return (Phase::Ending(ENDING_TICKS), None);
        }
        if deed == Deed::Pass {
            return (Phase::Show(SHOW_TICKS), None);
        }
        // Another kind, or another monster, in a puff of smoke.
        if let Deed::Become(..) | Deed::Summon(_) | Deed::Split(_) = deed {
            let puff = match deed {
                Deed::Become(kind, full) => {
                    self.change(e, kind_of(kind), full, npcs);
                    1 << e
                }
                _ => {
                    self.summon(e, deed);
                    0
                }
            };
            let who = Fighter::Enemy(e);
            return self.stage_at(ANIM_APPEAR, (who, who), puff, Impact::Appear);
        }
        if deed == Deed::Flee {
            let enemy = &mut self.enemies[e];
            (enemy.hp, enemy.fled) = (0, true);
            let name = enemy.def.name;
            self.say(format_args!("The {name} ran away!"));
            return (self.fell(e), Some(Sfx::Door));
        }
        // Gone as if fallen, what it said still showing: its drops, and
        // what it stole goes with it.
        if deed == Deed::Retreat {
            let dying = self.dying == Some(e);
            let enemy = &mut self.enemies[e];
            (enemy.hp, enemy.down, enemy.retreated) = (0, true, true);
            enemy.stolen.clear();
            if !dying {
                let message = self.message.clone();
                let _ = self.decide(e, self.enemies[e].def.dead);
                self.message = message;
            }
            // Even from a script's fight, where the beaten stay.
            return (self.gone(e), Some(Sfx::Door));
        }
        // Food, shown while it heals as (heal …) does; a revive brings back
        // one with so much HP.
        if let Deed::Eat(item) = deed {
            self.using = Some(item);
            let deed = match ITEMS[item].effect {
                Effect::Heal(hp) => Deed::Heal(hp),
                Effect::HealFull => Deed::Heal(u16::MAX),
                Effect::HealAll(hp) => Deed::HealAll(hp),
                Effect::Revive(hp) => {
                    let fallen = self.fallen_others(e);
                    let one = fallen.isolate_lowest_one();
                    let revived = self.revive(one, Some(hp), party, npcs);
                    return self.back(e, revived);
                }
                _ => return (self.after_act(), None),
            };
            return self.do_deed(e, (deed, None), Some(0), party, npcs);
        }
        if deed == Deed::Revive {
            let revived = self.fallen_others(e);
            self.enemies[e].alone = 0;
            self.revive(revived, None, party, npcs);
            return self.back(e, revived);
        }
        if let Deed::Heal(hp) | Deed::HealAll(hp) = deed {
            let mut hurt: heapless::Vec<usize, MAX_ENEMIES> = self.hurt().collect();
            if hurt.is_empty() {
                return (self.after_act(), None);
            }
            if let Deed::Heal(_) = deed {
                let one = hurt[self.roll() as usize % hurt.len()];
                hurt.retain(|&o| o == one);
            }
            let healed = hurt.iter().fold(0, |mask, o| mask | 1 << o);
            let between = (Fighter::Enemy(e), Fighter::Enemy(hurt[0]));
            return self.stage_at(ANIM_HEAL, between, healed, Impact::Heal { hp });
        }
        let alive: heapless::Vec<usize, MAX_PARTY> =
            (0..party.len()).filter(|&m| party[m].hp > 0).collect();
        let target = match target.filter(|&m| party[m].hp > 0) {
            Some(m) => m,
            None if alive.is_empty() => return (self.after_act(), None),
            None => alive[(self.roll() as usize) % alive.len()],
        };
        // Sapping: whoever has the most MP, unless aimed, an ice spell
        // taking it.
        if let Deed::Sap(mp) = deed {
            let most = alive
                .iter()
                .copied()
                .max_by_key(|&m| (party[m].mp, core::cmp::Reverse(m)));
            let target = match aimed {
                Some(_) => target,
                None => most.unwrap_or(target),
            };
            let target = self.bounce(target, Fighter::Enemy(e), party);
            let anim = self.enemies[e].def.sap_anim;
            return self.stage(anim, Fighter::Enemy(e), target, Impact::sap(mp));
        }
        if let Deed::Mend(hp) = deed {
            let target = Fighter::Party(target);
            return self.stage(ANIM_HEAL, Fighter::Enemy(e), target, Impact::Heal { hp });
        }
        // A Mirror on itself.
        if let Deed::Mirror(turns) = deed {
            self.enemies[e].mirror = turns;
            let own = Fighter::Enemy(e);
            return self.stage(ANIM_MIRROR, own, own, Impact::Aid);
        }
        let attack = self.enemies[e].def.attack;
        let guard = if self.guarding & 1 << target != 0 {
            2
        } else {
            1
        };
        let defense = self.party_defense(target, party).saturating_mul(guard);
        let scroll = match deed {
            Deed::Cast(item) => match ITEMS[item].effect {
                Effect::Spell(spell, damage) => Some((item, spell, damage)),
                _ => None,
            },
            _ => None,
        };
        match deed {
            Deed::Steal | Deed::Snatch(_) => {
                // A theft goes for whoever wears it, if anyone does.
                let snatch = match deed {
                    Deed::Snatch(item) => Some(item),
                    _ => None,
                };
                let wearer = snatch.and_then(|item| {
                    let worn = |s: &items::Stats| s.gear.contains(&Some(item));
                    (0..party.len()).find(|&m| party[m].hp > 0 && worn(&party[m]))
                });
                let steal = Impact::Steal {
                    card: false,
                    snatch,
                };
                let target = Fighter::Party(wearer.unwrap_or(target));
                self.stage(ANIM_STEAL, Fighter::Enemy(e), target, steal)
            }
            Deed::Spell(..) | Deed::Cast(_) => {
                let (scroll, spell, damage) = match (deed, scroll) {
                    (Deed::Spell(spell, damage), _) => (None, spell, damage),
                    (_, Some((item, spell, damage))) => (Some(item), spell, damage),
                    _ => return (self.after_act(), None),
                };
                // A scroll, an item, goes through a Mirror.
                let target = match scroll {
                    Some(_) => Fighter::Party(target),
                    None => self.bounce(target, Fighter::Enemy(e), party),
                };
                let anims = match scroll {
                    Some(_) => SCROLL_ANIMS,
                    None => SPELL_ANIMS,
                };
                let cast = Impact::Spell {
                    spell,
                    damage,
                    scroll,
                    sap: false,
                };
                self.stage(anims[spell as usize], Fighter::Enemy(e), target, cast)
            }
            // A technique: a strike so much harder, named; a zone's at
            // those beside the target too.
            Deed::Tech(skill) => {
                let skill = usize::from(skill);
                let (hit, reach) = match SKILLS[skill].kind {
                    Kind::Tech(hit, reach) => (hit, reach),
                    _ => (100, Reach::One),
                };
                let zone = matches!(reach, Reach::Shuriken | Reach::Spin);
                let attack = harder(attack, hit);
                self.say(format_args!(
                    "{} uses {}!",
                    self.enemies[e].def.name, SKILLS[skill].name
                ));
                self.splash.clear();
                let mut at = 1 << target;
                let (from, to) = (
                    self.middle(Fighter::Enemy(e)),
                    self.middle(Fighter::Party(target)),
                );
                for m in (0..party.len()).filter(|&m| m != target && party[m].hp > 0) {
                    let beside = self.middle(Fighter::Party(m));
                    if zone && sweep::reaches(reach, from, to, beside) {
                        at |= 1 << m;
                        let guard = if self.guarding & 1 << m != 0 { 2 } else { 1 };
                        let defense = self.party_defense(m, party).saturating_mul(guard);
                        let hurt = self.damage(attack, defense);
                        let _ = self.splash.push((m, hurt));
                    }
                }
                let strike = Impact::strike(self.damage(attack, defense));
                let anim = SKILLS[skill].anim.unwrap_or(ANIM_SLASH);
                let between = (Fighter::Enemy(e), Fighter::Party(target));
                self.stage_at(anim, between, at, strike)
            }
            _ => {
                // Draining: half the damage, back to it.
                let drain = deed == Deed::Drain;
                // Defended against, a hard one's as any other.
                let hard = match deed {
                    Deed::Attack(hard) if guard > 1 => hard.min(100),
                    Deed::Attack(hard) => hard,
                    _ => 100,
                };
                let damage = self.damage(harder(attack, hard), defense);
                let strike = Impact::Strike {
                    damage: if drain { damage.div_ceil(2) } else { damage },
                    critical: false,
                    kill: false,
                    drain,
                };
                let def = self.enemies[e].def;
                let anim = if drain { def.drain_anim } else { def.anim };
                self.stage(anim, Fighter::Enemy(e), Fighter::Party(target), strike)
            }
        }
    }

    /// Whether monster `e` is alone: there were others, and they've all
    /// fallen.
    pub(super) fn alone(&self, e: usize) -> bool {
        let count = self.enemies.len();
        count > 1 && (0..count).all(|o| o == e || self.enemies[o].hp == 0)
    }

    /// The others that have fallen beside monster `e`, a bit each.
    pub(super) fn fallen_others(&self, e: usize) -> u8 {
        (0..self.enemies.len())
            .filter(|&o| o != e && self.enemies[o].hp == 0 && !self.enemies[o].fled)
            .fold(0, |mask, o| mask | 1 << o)
    }

    /// Living monsters short of their HP.
    pub(super) fn hurt(&self) -> impl Iterator<Item = usize> + '_ {
        self.targets()
            .filter(|&o| self.enemies[o].hp < self.enemies[o].max_hp)
    }

    /// Monster `e` has brought back those in the bit mask `revived`.
    pub(super) fn back(&self, e: usize, revived: u8) -> (Phase, Option<Sfx>) {
        let first = Fighter::Enemy(revived.trailing_zeros() as usize % MAX_ENEMIES);
        let between = (Fighter::Enemy(e), first);
        self.stage_at(ANIM_REVIVE, between, revived, Impact::Revive)
    }

    /// Monster `e` summons another, or splits, beside it where there's
    /// room; it comes once the game has made its NPC.
    pub(super) fn summon(&mut self, e: usize, deed: Deed) {
        let enemy = &self.enemies[e];
        let (def, sprite, hp, max_hp) = match deed {
            Deed::Summon(kind) => {
                let def = kind_of(kind);
                (def, def.sprite, def.hp, def.hp)
            }
            Deed::Split(true) => (enemy.def, enemy.sprite, enemy.max_hp, enemy.max_hp),
            _ => (enemy.def, enemy.sprite, enemy.hp / 2, enemy.max_hp),
        };
        if deed == Deed::Split(false) {
            self.enemies[e].hp -= hp;
        }
        // The first spot beside it clear of everyone.
        let taken: heapless::Vec<Point, { MAX_PARTY + 2 * MAX_ENEMIES }> = (self.enemies.iter())
            .map(|other| other.at)
            .chain(self.summons.iter().map(|s| self.enemies[e].at + s.offset))
            .chain(self.spots.iter().copied())
            .collect();
        let at = self.enemies[e].at;
        let offset = [
            (-24, 0),
            (24, 0),
            (0, -24),
            (0, 24),
            (-24, -24),
            (24, -24),
            (-24, 24),
            (24, 24),
        ]
        .map(|(x, y)| Point::new(x, y))
        .into_iter()
        .find(|&d| {
            taken
                .iter()
                .all(|&p| (at + d - p).x.abs() >= 16 || (at + d - p).y.abs() >= 16)
        })
        .unwrap_or(Point::new(-24, 0));
        let npc = self.enemies[e].npc;
        let _ = self.summons.push(Summon {
            npc,
            def,
            offset,
            sprite,
            hp,
            max_hp,
        });
    }

    /// Monster `e` turns into `def`, keeping its share of HP unless `full`;
    /// as new to its script, with its looks.
    pub(super) fn change(
        &mut self,
        e: usize,
        def: &'static MonsterDef,
        full: bool,
        npcs: &mut [Npc],
    ) {
        let enemy = &mut self.enemies[e];
        let share = u32::from(enemy.hp) * u32::from(def.hp) / u32::from(enemy.max_hp.max(1));
        enemy.hp = if full { def.hp } else { (share as u16).max(1) };
        (enemy.def, enemy.max_hp, enemy.sprite) = (def, def.hp, def.sprite);
        (enemy.flags, enemy.turns, enemy.status) = (0, 0, None);
        enemy.steals = def.steals.iter().copied().take(MAX_STEALS).collect();
        npcs[enemy.npc].actor.sprite = def.sprite;
    }

    /// The monsters summoned, for the game to make their NPCs.
    pub fn take_summons(&mut self) -> heapless::Vec<Summon, MAX_ENEMIES> {
        core::mem::take(&mut self.summons)
    }

    /// `summon` comes into the battle as NPC `npc`, in the puff of smoke
    /// that's playing.
    pub fn join(&mut self, npc: usize, summon: &Summon, npcs: &[Npc], party: &Party) {
        let mut enemy = Enemy::new(npc, summon.def, &npcs[npc], summon.max_hp);
        enemy.hp = summon.hp;
        let weak_point = |b: &Enemy| b.def.weak_point.map(kind_of);
        enemy.weak = (self.enemies.iter())
            .any(|b| weak_point(b).is_some_and(|w| core::ptr::eq(w, summon.def)));
        let e = self.enemies.len();
        if self.enemies.push(enemy).is_err() {
            return;
        }
        self.summoned_from.get_or_insert(npc);
        self.wait[Self::slot(Fighter::Enemy(e))] = self.delay(Fighter::Enemy(e), party);
        if let Phase::Act(play, _) = &mut self.phase
            && play.impact == Impact::Appear
        {
            play.at |= 1 << e;
        }
    }

    /// What numbers in monster `e`'s script come to: its turn, the
    /// damage of the blow that hit it; battles see no money or items.
    pub(super) fn leaf(&self, e: usize) -> impl Fn(Num) -> u32 + use<> {
        let (turns, hit) = (self.enemies[e].turns, self.enemies[e].hit);
        move |n: Num| match n {
            Num::Int(n) => n,
            Num::Turn => u32::from(turns),
            Num::Damage => u32::from(hit),
            _ => 0,
        }
    }

    /// Whether there's room for another monster.
    pub(super) fn room(&self) -> bool {
        self.enemies.len() + self.summons.len() < MAX_ENEMIES
    }

    /// Party member `member`'s Attack at monster `target`: now and then a
    /// critical hit, more often with a sharp weapon or Focus, twice the
    /// damage; or with a weapon that may, a kill outright, not a boss.
    pub(super) fn plain_attack(
        &mut self,
        member: usize,
        target: usize,
        party: &Party,
    ) -> (Phase, Option<Sfx>) {
        let attack = self.attack(member, party);
        let damage = self.damage(attack, self.defense(target));
        let weapon = party[member].worn(Slot::Weapon);
        let focus = match self.boost(member) {
            Some(Boost::Focus) if self.sung(member) => FOCUS_CRITICAL / 2,
            Some(Boost::Focus) => FOCUS_CRITICAL,
            _ => 0,
        };
        let chance = BASE_CRITICAL + weapon.map_or(0, |w| u32::from(ITEMS[w].critical)) + focus;
        let critical = self.roll() % 100 < chance;
        let kill = weapon.map_or(0, |w| u32::from(ITEMS[w].kill));
        #[cfg(test)]
        let kill = self.kill_chance.unwrap_or(kill);
        let kill = kill > 0 && !self.enemies[target].def.boss && self.roll() % 100 < kill;
        let damage = if critical {
            damage.saturating_mul(2)
        } else {
            damage
        };
        let mut strike = Impact::Strike {
            damage,
            critical: critical && !kill,
            kill,
            drain: party[member].called.is_some_and(|called| called.drains),
        };
        let mut anim = ANIM_SLASH;
        // A monster called strikes as its kind does; one that feeds on an
        // element, in it.
        if let Some(def) = party[member].monster() {
            anim = def.anim;
            if let Some((Affinity::Absorb, spell)) = def.element {
                strike = Impact::spell(spell, damage);
            }
        }
        self.stage(anim, Fighter::Party(member), Fighter::Enemy(target), strike)
    }

    /// Events monsters' scripts triggered, for the NPCs once the battle's
    /// over, see [`Npc::trigger`].
    pub fn events(&self) -> &[&'static str] {
        &self.events
    }

    /// The NPCs of the monsters that got away in smoke, to stay gone.
    pub fn retreated(&self) -> impl Iterator<Item = usize> + '_ {
        self.enemies.iter().filter(|e| e.retreated).map(|e| e.npc)
    }

    /// Whether NPC `npc` is a weak point in this battle: in colour under
    /// Scan★.
    pub fn weak_npc(&self, npc: usize) -> bool {
        self.enemies.iter().any(|e| e.weak && e.npc == npc)
    }

    /// Where monster `e`'s `(on item …)` for `item` starts, if it has one.
    pub(super) fn handler(&self, e: usize, item: usize) -> Option<u16> {
        let items = self.enemies[e].def.items;
        let found = items.iter().find(|&&(i, _)| usize::from(i) == item);
        found.map(|&(_, start)| start)
    }

    /// The party gives monster `e` `item`: it takes it and does what its
    /// `(on item …)` says, answering like when it's attacked, maybe ending
    /// the battle.
    pub(super) fn give(
        &mut self,
        e: usize,
        item: usize,
        member: usize,
        (party, inventory, npcs): (&Party, &mut [u8], &mut [Npc]),
    ) -> (Phase, Option<Sfx>) {
        self.items = None;
        inventory[item] -= 1;
        self.message.clear();
        self.enemies[e].giver = Some(member as u8);
        let deed = self.decide(e, self.handler(e, item));
        if self.message.is_empty() {
            let name = self.enemies[e].def.name;
            self.say(format_args!("The {name} takes the {}!", ITEMS[item].name));
        }
        match deed {
            Some(deed) => {
                let (phase, sound) = self.deed(e, deed, Some(member), party, npcs);
                (phase, sound.or(Some(Sfx::Item)))
            }
            None => (Phase::Show(SHOW_TICKS), Some(Sfx::Item)),
        }
    }
}
