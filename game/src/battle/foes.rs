//! Monsters' turns: what their scripts decide, and what they do.

use super::*;
use crate::rich;

/// `percent` in a hundred of `attack`.
pub(super) fn harder(attack: u16, percent: u16) -> u16 {
    (u32::from(attack) * u32::from(percent) / 100).min(u16::MAX.into()) as u16
}

impl Battle {
    /// Monster `i`'s turn, as its script decides; it attacks if there's no
    /// script. Stunned, it loses the turn; burning, it loses HP first.
    pub(super) fn enemy_turn(
        &mut self,
        i: usize,
        party: &mut Party,
        npcs: &mut [Npc],
    ) -> Option<Sfx> {
        let alone = self.alone(i);
        let enemy = &mut self.enemies[i];
        enemy.turns = enemy.turns.saturating_add(1);
        enemy.emote = None;
        enemy.alone = if alone {
            enemy.alone.saturating_add(1)
        } else {
            0
        };
        let who = Fighter::Enemy(i);
        let status = self.endure(who);
        if let Some(Status::Stun | Status::Sleep) = status {
            self.phase = self.after_act();
            return None;
        }
        let enemy = &mut self.enemies[i];
        if let Some(lost) = status.and_then(|s| statuses::loses(s, enemy.max_hp)) {
            enemy.hp = enemy.hp.saturating_sub(lost);
            let gone = enemy.hp == 0;
            self.popup(self.over(who), lost, Number::Damage);
            if gone {
                let (phase, sound) = self.after_hit(who, who, false, party, npcs);
                self.phase = phase;
                return sound.or(Some(Sfx::Fire));
            }
        }
        if self.held[Self::slot(who)].is_some() {
            return self.release(who, party);
        }
        let deed = self
            .decide(i, self.enemies[i].def.turn)
            .unwrap_or((Deed::Attack(100), None));
        // Its next turn by the rank of what it does, as the party's.
        let rank = match deed.0 {
            Deed::Skill(skill) => skills::def(skill).rank.into(),
            Deed::Defend | Deed::Eat(_) | Deed::Cast(_) => QUICK_RANK,
            _ => NORMAL_RANK,
        };
        let wait = &mut self.wait[Self::slot(who)];
        *wait = *wait * rank / NORMAL_RANK;
        let (phase, sound) = self.deed(i, deed, None, party, npcs);
        self.phase = phase;
        sound
    }

    /// Runs monster `e`'s script from `start`: saying things, leaving
    /// things behind, until it decides what to do, if anything.
    pub(super) fn decide(&mut self, e: usize, start: Option<u16>) -> Option<(Deed, Option<Aimed>)> {
        self.decide_by(e, self.enemies[e].def.ops, start)
    }

    /// The same by these `ops`: what it offered as another kind, maybe.
    fn decide_by(
        &mut self,
        e: usize,
        ops: &'static [Op],
        start: Option<u16>,
    ) -> Option<(Deed, Option<Aimed>)> {
        let twice = self.enemies[e].overkilled;
        let mut pc = usize::from(start?);
        let (mut dropped, mut ending, mut said) = (false, false, false);
        let mut aim = None;
        for _ in 0..MAX_STEPS {
            let op = *ops.get(pc)?;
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
                    | Op::Skill(_)
                    | Op::Defend
                    | Op::Pass
                    | Op::Flee
                    | Op::Snatch(_)
                    | Op::Retreat
                    | Op::Heal
            );
            if ending && action {
                continue;
            }
            let deed = match op {
                Op::Skill(mime) if let Kind::Mime { .. } = skills::def(usize::from(mime)).kind => {
                    self.mimics(e, mime.into())
                }
                Op::Attack(hard) => Some(Deed::Attack(hard)),
                Op::Pass => Some(Deed::Pass),
                Op::Flee => Some(Deed::Flee),
                Op::Retreat => Some(Deed::Retreat),
                Op::Heal => Some(Deed::Restore),
                // For its MP; and what helps, only with someone to help, but
                // aimed, healing's for one of the party.
                Op::Skill(skill)
                    if (aimed.is_some() || self.helps(e, skill.into()))
                        && self.affords(e, skill.into()) =>
                {
                    Some(Deed::Skill(skill.into()))
                }
                Op::Defend => Some(Deed::Defend),
                Op::Snatch(item) => Some(Deed::Snatch(item)),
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
                Op::JumpIfPoint {
                    monster,
                    value,
                    target,
                } => jump(&mut pc, self.point_of(e, monster).is_some(), value, target),
                Op::Dispel => {
                    self.enemies[e].mirror = 0;
                    self.boosts[Self::slot(Fighter::Enemy(e))] = None;
                }
                Op::Boost { boost, turns } => {
                    if let Some(m) = self.enemies[e].giver.map(usize::from) {
                        let who = Fighter::Party(m);
                        self.give_boost(who, boost, false);
                        self.boosts[Self::slot(who)] = Some((boost, turns));
                        self.chime = self.aside(ANIM_BOOST, who, 1 << m);
                    }
                }
                // In place of what they, or anyone, could do before.
                Op::Offer { word, who, at, end } => {
                    let offers = &mut self.enemies[e].offers;
                    offers.retain(|offer| offer.who != who);
                    let _ = offers.push(Offer {
                        word,
                        who,
                        at,
                        ops,
                        start: pc as u16,
                    });
                    pc = usize::from(end);
                }
                // A point passes a blow on to its boss.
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
                Op::Say(text) => {
                    self.say(format_args!("{text}"));
                    said = true;
                }
                // What it said was for a skill it can't do now.
                Op::Skill(_) if said => {
                    self.message.clear();
                    said = false;
                }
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
        let who = Fighter::Enemy(e);
        if let Deed::Skill(skill) = deed {
            // Copying it, only what that takes.
            self.spend(e, self.miming.unwrap_or(skill));
        }
        // Copying, that's what it's doing, whatever it copies.
        let skill = self.miming.or(match deed {
            Deed::Skill(skill) => Some(skill),
            Deed::Cast(item) => skills::taught(item),
            _ => None,
        });
        match deed {
            Deed::Attack(_) => self.did(who, Did::Attack),
            Deed::Defend => self.did(who, Did::Defend),
            Deed::Skill(skill) => self.did_skill(who, skill),
            _ => {}
        }
        let (phase, sound) = self.do_deed(e, (deed, aim), target, party, npcs);
        self.catch(deed, phase, party);
        let Some(skill) = skill else {
            return (phase, sound);
        };
        (self.doing, self.named) = (Some((e, skill)), self.tick);
        // Casting, it hops as it is.
        if let Phase::Act(played, _) = phase
            && self.play(&played).raised(played.end, false).is_some()
        {
            return (phase, sound);
        }
        self.then = Some((phase, sound));
        (Phase::Hop(0), None)
    }

    /// The skill a monster's doing, if it can be read now: with the Tile Bag, and
    /// written in tiles.
    pub(super) fn readable(&self) -> Option<usize> {
        let (_, skill) = self.doing?;
        (self.tiled && crate::tiles::written(skill).is_some()).then_some(skill)
    }

    /// X is `held`, or not: what a monster's doing is read, for as long.
    pub fn read(&mut self, held: bool) {
        let now = self.readable().filter(|_| held);
        self.reading = match self.reading {
            // Another's begun.
            Some((skill, _)) if now.is_some_and(|now| now != skill) => now.map(|now| (now, 0)),
            Some((skill, open)) if held => Some((skill, (open + 1).min(crate::tiles::UNROLLED))),
            Some((skill, open)) => open.checked_sub(1).map(|open| (skill, open)),
            None => now.map(|now| (now, 0)),
        };
    }

    /// A monster's spell or technique at one of the party with an Empty Scroll in
    /// their weapon: its scroll may be theirs, once it's over, see
    /// [`Battle::soak_up`].
    pub(super) fn catch(&mut self, deed: Deed, phase: Phase, party: &Party) {
        let Phase::Act(
            Played {
                target: Fighter::Party(m),
                ..
            },
            _,
        ) = phase
        else {
            return;
        };
        let scroll = match deed {
            Deed::Skill(skill) => match skills::def(skill).kind {
                Kind::Spell(..) | Kind::Sap(_) | Kind::Tech(..) => {
                    (0..ITEM_COUNT).find(|&i| skills::taught(i) == Some(skill))
                }
                _ => None,
            },
            Deed::Cast(item) => ITEMS[item].teaches.map(|_| item),
            _ => None,
        };
        let taken = self.caught.iter().any(|&(c, _)| c == m);
        if let Some(scroll) = scroll
            && party[m].catching()
            && !taken
        {
            let _ = self.caught.push((m, scroll));
        }
    }

    /// What was at party member `m` is in an Empty Scroll of theirs now, `scroll`,
    /// shown over their head; or with no room for it there, the ink's all over.
    pub(super) fn soak_up(&mut self, m: usize, scroll: usize, party: &mut Party) {
        let who = Fighter::Party(m);
        if !party[m].catch(scroll) {
            self.chime = self.aside(ANIM_VANISH, who, 1 << m);
            return;
        }
        self.bubbles[Self::slot(who)] = Some((ITEMS[scroll].icon, BUBBLE_TICKS));
        self.chime = Some(Sfx::Item);
        // And said, if it's won.
        let mut line = Line::new();
        let icon = rich::icon_char(Gain::Item(scroll));
        let _ = write!(
            line,
            "{} caught {icon}{}!",
            party[m].name, ITEMS[scroll].name
        );
        let _ = self.results.push((line, true, None));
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
        if deed == Deed::Restore {
            let all = (1 << party.len()) - 1;
            let ends = (self.turn, Fighter::Party(0));
            return self.stage_at(ANIM_HEAL, ends, all, Impact::Restore);
        }
        if deed == Deed::Defend {
            self.guarding |= 1 << Self::slot(Fighter::Enemy(e));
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
        // Food, shown while it heals as a spell does; a revive brings back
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
                    return self.back(e, revived, ANIM_REVIVE);
                }
                _ => return (self.after_act(), None),
            };
            return self.do_deed(e, (deed, None), Some(0), party, npcs);
        }
        if let Deed::Skill(skill) = deed
            && let Kind::Recall { .. } = skills::def(skill).kind
        {
            let revived = self.fallen_others(e);
            self.enemies[e].alone = 0;
            self.say_recall(skill, revived);
            self.revive(revived, None, party, npcs);
            let anim = self.enemies[e].def.skill_anim(skill);
            return self.back(e, revived, anim);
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
            let food = Impact::Heal { hp, cures: false };
            return self.stage_at(ANIM_HEAL, between, healed, food);
        }
        if let Deed::Skill(skill) = deed {
            return self.use_skill(e, skill, (aimed.is_some(), target), party);
        }
        let Some(target) = self.someone(target, party) else {
            return (self.after_act(), None);
        };
        let (who, at) = (Fighter::Enemy(e), Fighter::Party(target));
        let def = self.enemies[e].def;
        match deed {
            // A theft goes for whoever wears it, if anyone does.
            Deed::Snatch(item) => {
                let worn = |s: &items::Stats| s.gear.contains(&Some(item));
                let wearer = (0..party.len()).find(|&m| party[m].hp > 0 && worn(&party[m]));
                let steal = Impact::Steal {
                    card: false,
                    snatch: Some(item),
                };
                self.stage(ANIM_STEAL, who, wearer.map_or(at, Fighter::Party), steal)
            }
            // A scroll, an item, goes through a Mirror.
            Deed::Cast(item) => {
                let Effect::Spell(spell, damage) = ITEMS[item].effect else {
                    return (self.after_act(), None);
                };
                let cast = Impact::Spell {
                    spell,
                    damage,
                    scroll: Some(item),
                    sap: false,
                };
                self.stage(SCROLL_ANIMS[spell as usize], who, at, cast)
            }
            _ => {
                let (target, at) = self.met(who, Fighter::Party(target), party);
                // Defended against, a hard one's as any other.
                let hard = match deed {
                    Deed::Attack(hard) if self.guards(at) => hard.min(100),
                    Deed::Attack(hard) => hard,
                    _ => 100,
                };
                let defense = self.party_defense(target, party);
                let damage = self.damage(harder(def.attack, hard), defense);
                let strike = Impact::strike(damage, def.strikes_in());
                self.stage(def.anim, who, at, strike)
            }
        }
    }

    /// Party member `target`, if they're standing, or anyone who is.
    pub(super) fn someone(&mut self, target: Option<usize>, party: &Party) -> Option<usize> {
        let alive: heapless::Vec<usize, MAX_PARTY> =
            (0..party.len()).filter(|&m| party[m].hp > 0).collect();
        match target.filter(|m| alive.contains(m)) {
            Some(m) => Some(m),
            None if alive.is_empty() => None,
            None => Some(alive[self.roll() as usize % alive.len()]),
        }
    }

    /// Whether monster `e` using `skill` now would do anything: healing with
    /// one of its side hurt, a recall with one fallen, Cover with one to cover,
    /// Forage with something to look for,
    /// Haste with one not hasted, a Mirror without one; a double with another who does the other half of it, too; the
    /// rest always.
    pub(super) fn helps(&self, e: usize, skill: usize) -> bool {
        match skills::def(skill).kind {
            Kind::Heal(_) => self.hurt().next().is_some(),
            Kind::Boost(_) => self.unhurried().next().is_some(),
            Kind::Mirror(_) => self.enemies[e].mirror == 0,
            Kind::Recall { .. } => self.fallen_others(e) != 0,
            Kind::Cover => self.targets().any(|o| o != e),
            Kind::Forage => self.forages(e),
            Kind::Double { .. } => self.hurt().next().is_some() && self.pair(e, skill).is_some(),
            _ => true,
        }
    }

    /// Whose MP monster `e` doing `skill` takes, and how much: its own, or
    /// for a double each one's for their half.
    fn costs(&self, e: usize, skill: usize) -> [(usize, u16); 2] {
        match (skills::def(skill).kind, self.pair(e, skill)) {
            (Kind::Double { tech, spell, .. }, Some((doer, giver))) => {
                [(doer, skills::def(tech).mp), (giver, skills::def(spell).mp)]
            }
            _ => [(e, skills::def(skill).mp), (e, 0)],
        }
    }

    /// Whether monster `e` has the MP for `skill`.
    fn affords(&self, e: usize, skill: usize) -> bool {
        let costs = self.costs(e, skill);
        costs.iter().all(|&(e, mp)| self.enemies[e].mp >= mp)
    }

    /// Monster `e` does `skill`: its MP used.
    fn spend(&mut self, e: usize, skill: usize) {
        for (e, mp) in self.costs(e, skill) {
            let has = &mut self.enemies[e].mp;
            *has = has.saturating_sub(mp);
        }
    }

    /// Who does double `skill` with monster `e`: the one doing its technique
    /// and the one giving its spell, each using theirs in its own script.
    fn pair(&self, e: usize, skill: usize) -> Option<(usize, usize)> {
        let Kind::Double { tech, spell, .. } = skills::def(skill).kind else {
            return None;
        };
        let knows = |o: usize, s: usize| self.enemies[o].def.skills.contains(&(s as u16));
        self.targets().filter(|&o| o != e).find_map(|o| match () {
            _ if knows(e, tech) && knows(o, spell) => Some((e, o)),
            _ if knows(o, tech) && knows(e, spell) => Some((o, e)),
            _ => None,
        })
    }

    /// Monster `e` uses `skill`, as strong as it is just learnt:
    /// what helps, on its own side, the rest at party member `target`; or
    /// anything, `aimed`, at them.
    fn use_skill(
        &mut self,
        e: usize,
        skill: usize,
        (aimed, target): (bool, Option<usize>),
        party: &Party,
    ) -> (Phase, Option<Sfx>) {
        let who = Fighter::Enemy(e);
        let anim = self.enemies[e].def.skill_anim(skill);
        let (kind, cures) = (skills::def(skill).kind, skills::def(skill).cures);
        match kind {
            Kind::Heal(hp) if !aimed => {
                let hurt: heapless::Vec<usize, MAX_ENEMIES> = self.hurt().collect();
                let one = Fighter::Enemy(hurt[self.roll() as usize % hurt.len()]);
                return self.stage(anim, who, one, Impact::Heal { hp, cures });
            }
            // A friend's before its own.
            Kind::Boost(boost) => {
                let mut slow: heapless::Vec<usize, MAX_ENEMIES> = self.unhurried().collect();
                if slow.len() > 1 {
                    slow.retain(|&o| o != e);
                }
                let one = Fighter::Enemy(slow[self.roll() as usize % slow.len()]);
                self.give_boost(one, boost, false);
                return self.stage(anim, who, one, Impact::Aid);
            }
            Kind::Mirror(turns) => {
                self.enemies[e].mirror = turns;
                return self.stage(anim, who, who, Impact::Aid);
            }
            // A double that heals all of its side; the other's next turn
            // waits as if it had done it alone.
            Kind::Double { hit, spell, .. } => {
                let (Some((doer, giver)), Kind::Heal(hp)) =
                    (self.pair(e, skill), skills::def(spell).kind)
                else {
                    return (self.after_act(), None);
                };
                let other = Fighter::Enemy(if doer == e { giver } else { doer });
                let rank = u32::from(skills::def(skill).rank);
                self.wait[Self::slot(other)] += self.delay(other, party) * rank / NORMAL_RANK;
                let hp = (u32::from(hp) * u32::from(hit) / 100) as u16;
                let (doer, giver) = (Fighter::Enemy(doer), Fighter::Enemy(giver));
                let side = self.targets().fold(0, |side, o| side | 1 << o);
                let (phase, sound) =
                    self.stage_at(anim, (doer, doer), side, Impact::Heal { hp, cures });
                return (phase.with(giver, None), sound);
            }
            Kind::Cover => {
                self.cover(who);
                return self.stage(anim, who, who, Impact::Aid);
            }
            Kind::Forage => {
                return match self.find(who) {
                    Some(item) => self.stage(anim, who, who, Impact::Forage(item)),
                    None => (self.after_act(), None),
                };
            }
            Kind::Stance(answer) => {
                self.brace(who, skill, answer);
                return self.stage(anim, who, who, Impact::Aid);
            }
            // Held back: whom it's at isn't known till it lands.
            Kind::Charge { hit, .. } => {
                self.held[Self::slot(who)] = Some(Held {
                    skill,
                    power: hit,
                    at: target.filter(|_| aimed),
                });
                return self.stage(ANIM_CHARGE, who, who, Impact::Aid);
            }
            _ => {}
        }
        let Some(target) = self.someone(target, party) else {
            return (self.after_act(), None);
        };
        // One blow at one of them: someone covering steps in.
        let one = matches!(kind, Kind::Drain(_) | Kind::Tech(_, Reach::One));
        let (target, at) = match one {
            true => self.met(who, Fighter::Party(target), party),
            false => (target, Fighter::Party(target)),
        };
        let attack = self.enemies[e].def.attack;
        match kind {
            Kind::Heal(hp) => self.stage(anim, who, at, Impact::Heal { hp, cures }),
            Kind::Spell(spell, damage) => {
                let at = self.bounce(target, who, party);
                self.stage(anim, who, at, Impact::spell(spell, damage))
            }
            Kind::Void(damage) => {
                let spell = None;
                self.stage(anim, who, at, Impact::Blast { damage, spell })
            }
            // Whoever has the most MP, unless it's aimed.
            Kind::Sap(mp) => {
                let most = (0..party.len())
                    .filter(|&m| !aimed && party[m].hp > 0)
                    .max_by_key(|&m| (party[m].mp, core::cmp::Reverse(m)));
                let at = self.bounce(most.unwrap_or(target), who, party);
                self.stage(anim, who, at, Impact::sap(mp))
            }
            Kind::Steal => {
                let steal = Impact::Steal {
                    card: false,
                    snatch: None,
                };
                self.stage(anim, who, at, steal)
            }
            // A stare, and a blow held back for whoever it's at.
            Kind::Scan => {
                self.held[Self::slot(who)] = Some(Held {
                    skill,
                    power: STARE,
                    at: Some(target),
                });
                self.stage(ANIM_STARE, who, at, Impact::Aid)
            }
            Kind::Drain(hit) => {
                let damage = self.damage(attack, self.party_defense(target, party));
                let damage = u32::from(damage) * u32::from(hit);
                let bite = Impact::Strike {
                    damage: damage.div_ceil(100) as u16,
                    critical: false,
                    kill: false,
                    drain: true,
                    weapon: None,
                    element: None,
                    sure: true,
                };
                self.stage(anim, who, at, bite)
            }
            // A technique: a strike so much harder; at those on its line or in its
            // zone too.
            Kind::Tech(hit, reach) => {
                let attack = harder(attack, hit);
                self.splash.clear();
                let mut reached = 1 << target;
                let (from, to) = (self.middle(who), self.middle(at));
                for m in (0..party.len()).filter(|&m| m != target && party[m].hp > 0) {
                    let beside = self.middle(Fighter::Party(m));
                    if sweep::reaches(reach, from, to, beside) {
                        reached |= 1 << m;
                        let hurt = self.damage(attack, self.party_defense(m, party));
                        let _ = self.splash.push((m, hurt));
                    }
                }
                let damage = self.damage(attack, self.party_defense(target, party));
                let strike = Impact::strike(damage, None).sure();
                let (phase, sound) = self.stage_at(anim, (who, at), reached, strike);
                (phase.of(skill), sound)
            }
            // The script crate lets monsters use no others.
            _ => (self.after_act(), None),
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

    /// Living monsters without Haste.
    fn unhurried(&self) -> impl Iterator<Item = usize> + '_ {
        self.targets()
            .filter(|&o| self.boost(Fighter::Enemy(o)) != Some(Boost::Haste))
    }

    /// Says who `skill`, a recall, calls: those monsters in the bit mask
    /// `fallen`, after its scroll's icon, "Call: Flams".
    fn say_recall(&mut self, skill: usize, fallen: u8) {
        let scroll = rich::icon_char(Gain::Item(skills::scroll_of(skill)));
        self.message.clear();
        let _ = write!(self.message, "{scroll} {}: ", skills::def(skill).name);
        let called = || (0..self.enemies.len()).filter(|&o| fallen & 1 << o != 0);
        let mut first = true;
        for o in called() {
            let name = self.enemies[o].def.name;
            // A kind once, however many of it.
            let mut alike = called().filter(|&other| self.enemies[other].def.name == name);
            if alike.next() != Some(o) {
                continue;
            }
            let (comma, s) = (
                if first { "" } else { ", " },
                if alike.next().is_some() { "s" } else { "" },
            );
            let _ = write!(self.message, "{comma}{name}{s}");
            first = false;
        }
    }

    /// Monster `e` has brought back those in the bit mask `revived`, as
    /// animation `anim` plays it.
    pub(super) fn back(&self, e: usize, revived: u8, anim: usize) -> (Phase, Option<Sfx>) {
        let first = Fighter::Enemy(revived.trailing_zeros() as usize % MAX_ENEMIES);
        let between = (Fighter::Enemy(e), first);
        self.stage_at(anim, between, revived, Impact::Revive)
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
            point: None,
        });
    }

    /// Monster `e` turns into `def`, keeping its share of HP unless `full`, and
    /// its flags; its turns from 1 again, with its looks.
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
        enemy.body = def.sprite.body();
        enemy.mp = def.mp;
        enemy.turns = 0;
        enemy.steals = def.steals.iter().copied().take(MAX_STEALS).collect();
        npcs[enemy.npc].actor.sprite = def.sprite;
        self.cure(Fighter::Enemy(e));
        self.held[Self::slot(Fighter::Enemy(e))] = None;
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
        if let Some((_, secret)) = summon.point {
            (enemy.of, enemy.secret) = (self.enemy_of(summon.npc), secret);
            // There all of a sudden, for all to see.
            enemy.ambush = !secret;
        }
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
    /// damage; or with a weapon that may, a kill outright, not of what no
    /// status sticks to.
    pub(super) fn plain_attack(
        &mut self,
        member: usize,
        target: usize,
        party: &Party,
    ) -> (Phase, Option<Sfx>) {
        let who = Fighter::Party(member);
        self.did(who, Did::Attack);
        let (target, at) = self.met(who, Fighter::Enemy(target), party);
        let attack = self.attack(member, party);
        let damage = self.damage(attack, self.defense(target));
        let weapon = party[member].worn(Slot::Weapon);
        let focus = match self.boost(who) {
            Some(Boost::Focus) if self.sung(who) => FOCUS_CRITICAL / 2,
            Some(Boost::Focus) => FOCUS_CRITICAL,
            _ => 0,
        };
        let own = weapon.map_or(0, |w| u32::from(ITEMS[w].critical));
        let chance = BASE_CRITICAL + own + u32::from(party[member].keen()) + focus;
        let critical = self.roll() % 100 < chance;
        let kill = weapon.map_or(0, |w| u32::from(ITEMS[w].kill));
        #[cfg(test)]
        let kill = self.kill_chance.unwrap_or(kill);
        let kill = kill > 0 && !self.enemies[target].def.no_status && self.roll() % 100 < kill;
        let damage = if critical {
            damage.saturating_mul(2)
        } else {
            damage
        };
        // A monster called strikes as its kind does, the rest as their tiles say,
        // or their weapon.
        let element = match party[member].monster() {
            Some(def) => def.strikes_in(),
            None => (party[member].edge()).or(weapon.and_then(|w| ITEMS[w].element)),
        };
        let strike = Impact::Strike {
            damage,
            critical: critical && !kill,
            kill,
            drain: false,
            weapon,
            element,
            sure: false,
        };
        let anim = Self::strike_anim(&party[member]);
        self.stage(anim, who, at, strike)
    }

    /// How `stats` strikes: a monster called as its kind does, the rest as
    /// their weapon says, or everyone's way.
    pub(super) fn strike_anim(stats: &Stats) -> usize {
        match (stats.monster(), stats.worn(Slot::Weapon)) {
            (Some(def), _) => def.anim,
            (None, Some(weapon)) => ITEMS[weapon].anim.unwrap_or(ANIM_SLASH),
            (None, None) => ANIM_SLASH,
        }
    }

    /// Events monsters' scripts triggered, for the NPCs once the battle's
    /// over, see [`Npc::trigger`].
    pub fn events(&self) -> &[&'static str] {
        &self.events
    }

    /// The NPCs of the monsters with no HP left.
    pub fn beaten(&self) -> impl Iterator<Item = usize> + '_ {
        self.enemies.iter().filter(|e| e.hp == 0).map(|e| e.npc)
    }

    /// The NPCs of the monsters that got away in smoke, to stay gone.
    pub fn retreated(&self) -> impl Iterator<Item = usize> + '_ {
        self.enemies.iter().filter(|e| e.retreated).map(|e| e.npc)
    }

    /// Whether NPC `npc` is a secret point in this battle: in colour under
    /// Scan★.
    pub fn secret_npc(&self, npc: usize) -> bool {
        self.enemies.iter().any(|e| e.secret && e.npc == npc)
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

    /// What the party member whose turn it is can do by Left, if anything:
    /// which of which monster's offers, one for them before one for anyone.
    pub(super) fn offered(&self, party: &Party) -> Option<(usize, usize)> {
        let Fighter::Party(m) = self.turn else {
            return None;
        };
        let can = |e: usize, offer: &Offer| {
            let theirs = offer.who.is_none_or(|who| who == party[m].character);
            let there = match offer.at {
                Offered::Point(kind) => self.point_of(e, kind).is_some(),
                _ => true,
            };
            theirs && there && party[m].called.is_none()
        };
        let standing = self.enemies.iter().enumerate().filter(|(_, e)| e.hp > 0);
        standing
            .flat_map(|(e, enemy)| (enemy.offers.iter().enumerate()).map(move |(n, o)| (e, n, o)))
            .filter(|&(e, _, offer)| can(e, offer))
            .min_by_key(|(.., offer)| offer.who.is_none())
            .map(|(e, n, _)| (e, n))
    }

    /// Party member `member` does the nth thing monster `e` offers: what its
    /// script says follows, maybe a deed of the monster's.
    pub(super) fn take_up(
        &mut self,
        (e, n): (usize, usize),
        member: usize,
        party: &Party,
        npcs: &mut [Npc],
    ) -> (Phase, Option<Sfx>) {
        let offer = self.enemies[e].offers.remove(n);
        self.enemies[e].giver = Some(member as u8);
        self.message.clear();
        let sound = Some(Sfx::Cursor);
        match self.decide_by(e, offer.ops, Some(offer.start)) {
            Some(deed) => {
                let (phase, sfx) = self.deed(e, deed, Some(member), party, npcs);
                (phase, sfx.or(sound))
            }
            None => (Phase::Show(SHOW_TICKS), sound),
        }
    }
}
