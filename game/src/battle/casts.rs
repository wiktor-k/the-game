//! What the party does on its turns, begun: skills cast, doubles, and any
//! act staged as its animation plays it.

use super::*;

impl Battle {
    /// Whether `skill`, `progress` along being learnt, fizzles this time:
    /// that says so, the turn gone.
    pub(super) fn fizzles(&mut self, skill: usize, progress: Option<Progress>) -> bool {
        if self.roll() % 100 < skills::success(progress) {
            return false;
        }
        match SKILLS[skill].kind {
            Kind::Tech(..) => self.say(format_args!("{} misses!", SKILLS[skill].name)),
            _ => self.say(format_args!("The spell fizzles!")),
        }
        self.phase = Phase::Show(SHOW_TICKS);
        true
    }

    /// `member` casts `skill` at `target`: its MP used, and if it doesn't
    /// fizzle (while it's being learnt it may), the spell or the healing.
    pub(super) fn cast(
        &mut self,
        party: &mut Party,
        member: usize,
        skill: usize,
        target: Fighter,
    ) -> Option<Sfx> {
        match (SKILLS[skill].kind, target) {
            (Kind::Double { .. }, Fighter::Enemy(e)) => {
                return self.double(party, member, skill, e);
            }
            (Kind::Double { .. }, Fighter::Party(_)) => return self.wheel(party, member, skill),
            _ => {}
        }
        let spells = party[member].spells();
        let (_, progress) = *spells.iter().find(|&&(s, _)| s == skill)?;
        let stats = &mut party[member];
        let (price, power) = (stats.price(skill, progress), stats.power(skill, progress));
        self.pay(party, member, price);
        if self.fizzles(skill, progress) {
            return Some(Sfx::Denied);
        }
        self.practising = Some((member, skill));
        // One called, as its kind does.
        let anim = match party[member].monster() {
            Some(def) => def.skill_anim(skill),
            None => SKILLS[skill].anim.unwrap_or(ANIM_SLASH),
        };
        match (SKILLS[skill].kind, target) {
            (Kind::Spell(spell, _), Fighter::Enemy(_)) => {
                // Each cast a little more at home in its element.
                party[member].lean(spell, skills::CAST_STEP);
                self.begin(
                    anim,
                    Fighter::Party(member),
                    target,
                    Impact::spell(spell, power),
                )
            }
            // Ice drawing MP out of the foe, as monsters sap the party's.
            (Kind::Sap(_), Fighter::Enemy(_)) => {
                party[member].lean(Spell::Ice, skills::CAST_STEP);
                self.begin(anim, Fighter::Party(member), target, Impact::sap(power))
            }
            // Seeing into it; mastered it's the same in battle, Scan★ is
            // for the map.
            (Kind::Scan, Fighter::Enemy(e)) => {
                party[member].practise(skill, MIRROR_PRACTICE);
                self.phase = Phase::Scan(e);
                Some(Sfx::Open)
            }
            (kind @ (Kind::Steal | Kind::Card), Fighter::Enemy(_)) => {
                let steal = Impact::Steal {
                    card: kind == Kind::Card,
                    snatch: None,
                };
                self.begin(anim, Fighter::Party(member), target, steal)
            }
            // A technique: a strike, `power` in a hundred of a plain one.
            (Kind::Tech(_, Reach::One), Fighter::Enemy(e)) => {
                let strike = Impact::strike(self.tech_damage(member, e, power, party));
                self.begin(anim, Fighter::Party(member), target, strike)
            }
            (Kind::Drain(_), Fighter::Enemy(e)) => {
                let bite = Impact::Strike {
                    damage: self.tech_damage(member, e, power, party),
                    critical: false,
                    kill: false,
                    drain: true,
                    weapon: None,
                };
                self.begin(anim, Fighter::Party(member), target, bite)
            }
            // At a line or a zone of them, one after another.
            (Kind::Tech(_, reach), Fighter::Enemy(e)) => {
                let at = self.reached(member, reach, e);
                let who = Fighter::Party(member);
                let (phase, sound) = self.stage_at(anim, (who, target), at, Impact::Tech { power });
                self.phase = phase;
                sound
            }
            // Mastered beside its plain one: a spell at a zone, a line or
            // every monster, its element counting; healing for everyone.
            (Kind::Star { of, spread, .. }, Fighter::Enemy(e)) => {
                let Kind::Spell(spell, _) = SKILLS[of].kind else {
                    return None;
                };
                party[member].lean(spell, skills::CAST_STEP);
                let hit = match spread {
                    Spread::Zone => self.reached(member, Reach::Spin, e),
                    Spread::Line => self.reached(member, Reach::Dash, e),
                    Spread::All => self.targets().fold(0, |mask, e| mask | 1 << e),
                };
                let blast = Impact::Blast {
                    damage: power,
                    spell: Some(spell),
                };
                let who = Fighter::Party(member);
                let (phase, sound) = self.stage_at(anim, (who, target), hit, blast);
                self.phase = phase;
                sound
            }
            (Kind::Star { .. }, Fighter::Party(_)) => {
                party[member].lean_with(skill, skills::CAST_STEP);
                self.help(
                    anim,
                    Fighter::Party(member),
                    standing(party),
                    Impact::Heal { hp: power },
                )
            }
            (Kind::Mirror(_), Fighter::Party(m)) => {
                party[member].lean_with(skill, skills::CAST_STEP);
                party[member].practise(skill, MIRROR_PRACTICE);
                self.mirrors[m] = power.min(u8::MAX.into()) as u8;
                self.help(anim, Fighter::Party(member), 1 << m, Impact::Aid)
            }
            // A dish's boost, bounced as healing is.
            (Kind::Boost(boost), Fighter::Party(m)) => {
                party[member].lean_with(skill, skills::CAST_STEP);
                party[member].practise(skill, MIRROR_PRACTICE);
                let Fighter::Party(m) = self.bounce(m, Fighter::Party(member), party) else {
                    return None;
                };
                self.give_boost(Fighter::Party(m), boost, false);
                self.help(anim, Fighter::Party(member), 1 << m, Impact::Aid)
            }
            (Kind::Heal(_), Fighter::Party(m)) => {
                let Fighter::Party(m) = self.bounce(m, Fighter::Party(member), party) else {
                    return None;
                };
                party[member].lean_with(skill, skills::CAST_STEP);
                self.help(
                    anim,
                    Fighter::Party(member),
                    1 << m,
                    Impact::Heal { hp: power },
                )
            }
            _ => None,
        }
    }

    /// Party member `member` does double technique `skill` at monster
    /// `target` with whoever does it with them: both pay their MP, and the
    /// other's next turn waits as if they'd done it alone.
    pub(super) fn double(
        &mut self,
        party: &mut Party,
        member: usize,
        skill: usize,
        target: usize,
    ) -> Option<Sfx> {
        let Kind::Double { hit, tech, spell } = SKILLS[skill].kind else {
            return None;
        };
        let (Kind::Tech(_, reach), Kind::Spell(element, _)) =
            (SKILLS[tech].kind, SKILLS[spell].kind)
        else {
            return None;
        };
        let (doer, giver) = skills::pair(party, member, skill, self.with)?;
        let (theirs, own) = (
            party[doer].price(tech, None),
            party[giver].price(spell, None),
        );
        self.pay(party, doer, theirs);
        self.pay(party, giver, own);
        party[giver].lean(element, skills::CAST_STEP);
        let other = Fighter::Party(if doer == member { giver } else { doer });
        let rank = u32::from(SKILLS[skill].rank);
        self.wait[Self::slot(other)] += self.delay(other, party) * rank / NORMAL_RANK;
        let at = self.reached(doer, reach, target);
        let (phase, sound) = self.stage_at(
            SKILLS[skill].anim.unwrap_or(ANIM_SLASH),
            (Fighter::Party(doer), Fighter::Enemy(target)),
            at,
            Impact::Tech { power: hit },
        );
        self.phase = phase.with(giver, Some(element));
        sound
    }

    /// Party member `member` does healing double `skill` with whoever
    /// does it with them, for the party: both pay their MP, the other
    /// waits, as for [`Self::double`].
    pub(super) fn wheel(&mut self, party: &mut Party, member: usize, skill: usize) -> Option<Sfx> {
        let Kind::Double { tech, spell, .. } = SKILLS[skill].kind else {
            return None;
        };
        let hp = skills::mend_hp(party, member, skill, self.with)?;
        let (doer, giver) = skills::pair(party, member, skill, self.with)?;
        let (theirs, own) = (
            party[doer].price(tech, None),
            party[giver].price(spell, None),
        );
        self.pay(party, doer, theirs);
        self.pay(party, giver, own);
        party[giver].lean_with(spell, skills::CAST_STEP);
        let other = Fighter::Party(if doer == member { giver } else { doer });
        let rank = u32::from(SKILLS[skill].rank);
        self.wait[Self::slot(other)] += self.delay(other, party) * rank / NORMAL_RANK;
        let (phase, sound) = self.stage_at(
            SKILLS[skill].anim.unwrap_or(ANIM_HEAL),
            (Fighter::Party(doer), Fighter::Party(doer)),
            standing(party),
            Impact::Heal { hp },
        );
        self.phase = phase.with(giver, None);
        sound
    }

    /// `who` helps those of the party in the bit mask `at`, as animation
    /// `anim` plays it; the sound it starts with.
    pub(super) fn help(
        &mut self,
        anim: usize,
        who: Fighter,
        at: u8,
        impact: Impact,
    ) -> Option<Sfx> {
        let first = Fighter::Party(at.trailing_zeros() as usize);
        let (phase, sound) = self.stage_at(anim, (who, first), at, impact);
        self.phase = phase;
        sound
    }

    /// `impact` from `who` at `target`, as animation `anim` plays it, and
    /// the sound it starts with.
    pub(super) fn stage(
        &self,
        anim: usize,
        who: Fighter,
        target: Fighter,
        impact: Impact,
    ) -> (Phase, Option<Sfx>) {
        let (Fighter::Enemy(n) | Fighter::Party(n)) = target;
        self.stage_at(anim, (who, target), 1 << n, impact)
    }

    /// The same at those in the bit mask `at`, `target` aimed at.
    pub(super) fn stage_at(
        &self,
        anim: usize,
        (who, target): (Fighter, Fighter),
        at: u8,
        impact: Impact,
    ) -> (Phase, Option<Sfx>) {
        let mut played = Played {
            anim,
            who,
            target,
            impact,
            at,
            cuts: [0; MAX_ENEMIES],
            end: 0,
            partner: None,
            element: None,
        };
        let play = self.play(&played);
        (played.cuts, played.end) = (play.cuts(), play.end());
        let sound = play.cues(0).find_map(|beat| match beat {
            Beat::Sound(n) => Some(SFX_ALL[usize::from(n)]),
            _ => None,
        });
        (Phase::Act(played, 0), sound)
    }

    /// [`Self::stage`], from now.
    pub(super) fn begin(
        &mut self,
        anim: usize,
        who: Fighter,
        target: Fighter,
        impact: Impact,
    ) -> Option<Sfx> {
        let (phase, sound) = self.stage(anim, who, target, impact);
        self.phase = phase;
        sound
    }

    /// The animation `played` plays, between where everyone stands.
    pub(super) fn play(&self, played: &Played) -> Play {
        let to = self.middle(played.target);
        let foes = match played.target {
            Fighter::Party(_) => (0..MAX_PARTY)
                .filter(|&m| played.at & 1 << m != 0)
                .map(|m| (m, self.middle(Fighter::Party(m))))
                .collect(),
            Fighter::Enemy(_) => self.middles(played.at),
        };
        let mut play = Play::new(played.anim, (self.middle(played.who), to), foes);
        if let Impact::Strike { weapon, .. } = played.impact {
            play.slash = weapon.and_then(|w| ITEMS[w].slash);
        }
        play
    }

    /// Party member `m`'s technique's damage to monster `e`: `power` in a
    /// hundred of a plain strike's.
    pub(super) fn tech_damage(&mut self, m: usize, e: usize, power: u16, party: &Party) -> u16 {
        let attack = self.attack(m, party);
        let damage = u32::from(self.damage(attack, self.defense(e))) * u32::from(power) / 100;
        (damage as u16).max(1)
    }
}
