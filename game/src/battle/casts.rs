//! What the party does on its turns, begun: skills cast, doubles, and any
//! act staged as its animation plays it.

use super::{foes::harder, *};

impl Battle {
    /// Whether `skill`, `progress` along being learnt, fizzles this time:
    /// that says so, the turn gone.
    pub(super) fn fizzles(&mut self, skill: usize, progress: Option<Progress>) -> bool {
        if self.roll() % 100 < skills::success(progress) {
            return false;
        }
        match skills::def(skill).kind {
            Kind::Tech(..) | Kind::Charge { .. } => {
                self.say(format_args!("{} misses!", skills::def(skill).name))
            }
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
        if let Kind::Double { .. } = skills::def(skill).kind {
            return self.double(party, member, skill, target);
        }
        // Copying it, they needn't know it, nor pay.
        let progress = match self.miming {
            Some(_) => None,
            None => {
                let spells = party[member].spells();
                let (_, progress) = *spells.iter().find(|&&(s, _)| s == skill)?;
                self.pay(party, member, party[member].price(skill, progress));
                progress
            }
        };
        let power = party[member].power(skill, progress);
        if self.fizzles(skill, progress) {
            return Some(Sfx::Denied);
        }
        self.did_skill(Fighter::Party(member), skill);
        // One out of runes may be held back, as a charge is.
        if let (Some(_), Fighter::Enemy(e)) = (skills::late(skill), target) {
            let (who, at) = (Fighter::Party(member), Some(e));
            self.held[member] = Some(Held { skill, power, at });
            return self.begin(ANIM_CHARGE, who, who, Impact::Aid);
        }
        self.perform(party, member, (skill, power), target)
    }

    /// `member` does `skill`, so strong, at `target`: it costs nothing any more,
    /// and it works.
    pub(super) fn perform(
        &mut self,
        party: &mut Party,
        member: usize,
        (skill, power): (usize, u16),
        target: Fighter,
    ) -> Option<Sfx> {
        self.practising = Some((member, skill));
        // One called, as its kind does.
        let anim = match party[member].monster() {
            Some(def) => def.skill_anim(skill),
            None => skills::def(skill).anim.unwrap_or(ANIM_SLASH),
        };
        match (skills::def(skill).kind, target) {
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
            // Of no element, as a bomb is.
            (Kind::Void(_), Fighter::Enemy(_)) => {
                let blast = Impact::Blast {
                    damage: power,
                    spell: None,
                };
                self.begin(anim, Fighter::Party(member), target, blast)
            }
            // Not at who's aimed at: at whoever.
            (Kind::Wild(..), Fighter::Enemy(_)) => {
                let (phase, sound) = self.go_wild(member, skill, (WILD, 0), party)?;
                self.phase = phase;
                sound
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
            (Kind::Tech(_, Reach::One), Fighter::Enemy(_)) => {
                let who = Fighter::Party(member);
                let (e, target) = self.met(who, target, party);
                let damage = self.tech_damage(member, e, power, party);
                let strike = Impact::strike(damage, None).sure();
                let (phase, sound) = self.stage(anim, who, target, strike);
                self.phase = phase.of(skill);
                sound
            }
            (Kind::Drain(_), Fighter::Enemy(_)) => {
                let (e, target) = self.met(Fighter::Party(member), target, party);
                let bite = Impact::Strike {
                    damage: self.tech_damage(member, e, power, party),
                    critical: false,
                    kill: false,
                    drain: true,
                    weapon: None,
                    element: None,
                    sure: true,
                };
                self.begin(anim, Fighter::Party(member), target, bite)
            }
            // Held back, till their next turn.
            (Kind::Charge { .. }, Fighter::Enemy(e)) => {
                let who = Fighter::Party(member);
                self.held[member] = Some(Held {
                    skill,
                    power,
                    at: Some(e),
                });
                self.begin(ANIM_CHARGE, who, who, Impact::Aid)
            }
            (Kind::Stance(_), Fighter::Party(m)) => {
                self.brace(target, skill, power);
                self.help(anim, target, 1 << m, Impact::Aid)
            }
            (Kind::Cover, Fighter::Party(m)) => {
                self.cover(target);
                self.help(anim, target, 1 << m, Impact::Aid)
            }
            (Kind::Forage, Fighter::Party(m)) => {
                self.foraged = true;
                let item = self.find(target)?;
                self.help(anim, target, 1 << m, Impact::Forage(item))
            }
            // Those called along, all their HP back; their turns come again.
            (Kind::Recall { .. }, Fighter::Party(_)) => {
                let risen = fallen(party);
                for m in (0..party.len()).filter(|&m| risen & 1 << m != 0) {
                    party[m].hp = party[m].most_hp();
                    self.wait[m] = self.delay(Fighter::Party(m), party);
                }
                self.help(anim, Fighter::Party(member), risen, Impact::Revive)
            }
            // At a line or a zone of them, one after another.
            (Kind::Tech(_, reach), Fighter::Enemy(e)) => {
                let at = self.reached(member, reach, e);
                let who = Fighter::Party(member);
                let (phase, sound) = self.stage_at(anim, (who, target), at, Impact::Tech { power });
                self.phase = phase.of(skill);
                sound
            }
            // Mastered beside its plain one: a spell at a zone, a line or
            // every monster, its element counting; healing for everyone.
            (Kind::Star { of, spread, .. }, Fighter::Enemy(e)) => {
                let spell = match skills::def(of).kind {
                    Kind::Spell(spell, _) => Some(spell),
                    _ => None,
                };
                party[member].lean_with(skill, skills::CAST_STEP);
                let hit = match spread {
                    Spread::Zone => self.reached(member, Reach::Spin, e),
                    Spread::Line => self.reached(member, Reach::Dash, e),
                    Spread::All => self.targets().fold(0, |mask, e| mask | 1 << e),
                };
                let blast = Impact::Blast {
                    damage: power,
                    spell,
                };
                let who = Fighter::Party(member);
                let (phase, sound) = self.stage_at(anim, (who, target), hit, blast);
                self.phase = phase;
                sound
            }
            // Healing, a boost or a Mirror for everyone standing.
            (Kind::Star { of, .. }, Fighter::Party(_)) => {
                party[member].lean_with(skill, skills::CAST_STEP);
                let all = standing(party);
                let impact = match skills::def(of).kind {
                    Kind::Boost(boost) => {
                        self.boost_each(all, boost, power);
                        Impact::Aid
                    }
                    Kind::Mirror(_) => {
                        self.mirror_each(all, power);
                        Impact::Aid
                    }
                    _ => Impact::Heal {
                        hp: power,
                        cures: skills::def(skill).cures,
                    },
                };
                self.help(anim, Fighter::Party(member), all, impact)
            }
            (Kind::Mirror(_), Fighter::Party(m)) => {
                party[member].lean_with(skill, skills::CAST_STEP);
                party[member].practise(skill, MIRROR_PRACTICE);
                self.mirror_each(1 << m, power);
                self.help(anim, Fighter::Party(member), 1 << m, Impact::Aid)
            }
            // A dish's boost, bounced as healing is.
            (Kind::Boost(boost), Fighter::Party(m)) => {
                party[member].lean_with(skill, skills::CAST_STEP);
                party[member].practise(skill, MIRROR_PRACTICE);
                let Fighter::Party(m) = self.bounce(m, Fighter::Party(member), party) else {
                    return None;
                };
                self.boost_each(1 << m, boost, power);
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
                    Impact::Heal {
                        hp: power,
                        cures: skills::def(skill).cures,
                    },
                )
            }
            _ => None,
        }
    }

    /// What nonsense of two spells does next, `left` times more: party member
    /// `m`'s `skill`, one of its two and then the other, at anyone standing it
    /// hasn't been at, those `seen` a bit each, half as strong as it'd be alone.
    pub(super) fn go_wild(
        &mut self,
        m: usize,
        skill: usize,
        (left, seen): (u8, u16),
        party: &Party,
    ) -> Option<(Phase, Option<Sfx>)> {
        let Kind::Wild(one, other) = skills::def(skill).kind else {
            return None;
        };
        let left = left.checked_sub(1)?;
        let up = (0..party.len()).filter(|&m| party[m].hp > 0);
        let all = up
            .map(Fighter::Party)
            .chain(self.targets().map(Fighter::Enemy));
        let all: heapless::Vec<Fighter, FIGHTERS> =
            all.filter(|&f| seen & 1 << Self::slot(f) == 0).collect();
        let roll = self.roll() as usize;
        let &target = all.get(roll % all.len().max(1))?;
        let does = if left % 2 == 1 { one } else { other };
        let half = |n: u16| n.div_ceil(2);
        let impact = match (skills::def(does).kind, target) {
            (Kind::Heal(_), _) => Impact::Heal {
                hp: half(party[m].power(does, None)),
                cures: false,
            },
            (Kind::Spell(spell, _), _) => Impact::Blast {
                damage: half(party[m].power(does, None)),
                spell: Some(spell),
            },
            // A cut, as a plain strike is.
            _ => {
                let defense = match target {
                    Fighter::Party(m) => self.party_defense(m, party),
                    Fighter::Enemy(e) => self.defense(e),
                };
                Impact::Blast {
                    damage: half(self.damage(self.attack(m, party), defense)),
                    spell: None,
                }
            }
        };
        let anim = skills::def(does).anim.unwrap_or(ANIM_SLASH);
        let (phase, sound) = self.stage(anim, Fighter::Party(m), target, impact);
        let seen = seen | 1 << Self::slot(target);
        Some((phase.also(Also::Wild { skill, left, seen }), sound))
    }

    /// `boost` on each of the party in the bit mask `at`, for as long as a
    /// dish's, `power` in a hundred.
    fn boost_each(&mut self, at: u8, boost: Boost, power: u16) {
        let turns = (u16::from(BOOST_TURNS) * power + 50) / 100;
        for m in (0..MAX_PARTY).filter(|m| at & 1 << m != 0) {
            self.give_boost(Fighter::Party(m), boost, false);
            self.boosts[m] = Some((boost, turns.clamp(1, u8::MAX.into()) as u8));
        }
    }

    /// A Mirror on each of the party in the bit mask `at`, for so many turns.
    fn mirror_each(&mut self, at: u8, turns: u16) {
        for m in (0..MAX_PARTY).filter(|m| at & 1 << m != 0) {
            self.mirrors[m] = turns.min(u8::MAX.into()) as u8;
        }
    }

    /// `who` defends, and answers the first strike to land on them till
    /// their next turn, as hard as `power` in a hundred of their attack.
    pub(super) fn brace(&mut self, who: Fighter, skill: usize, power: u16) {
        self.guarding |= 1 << Self::slot(who);
        let at = None;
        self.held[Self::slot(who)] = Some(Held { skill, power, at });
    }

    /// `who` defends, and stands in for the others till their next turn: see
    /// [`Battle::step_in`].
    pub(super) fn cover(&mut self, who: Fighter) {
        self.guarding |= 1 << Self::slot(who);
        self.covering |= 1 << Self::slot(who);
    }

    /// Who meets `who`'s strike at `target`: someone covering the others on
    /// its side steps in between, till it's over; or else `target`.
    pub(super) fn step_in(&mut self, who: Fighter, target: Fighter, party: &Party) -> Fighter {
        let ours = |f: Fighter| matches!(f, Fighter::Party(_));
        let covers = |f: Fighter| self.covering & 1 << Self::slot(f) != 0;
        let guard = (0..FIGHTERS)
            .map(|i| self.fighter(i))
            .find(|&f| covers(f) && ours(f) == ours(target) && self.alive(f, party));
        let Some(guard) = guard.filter(|_| !covers(target) && ours(who) != ours(target)) else {
            return target;
        };
        let way = self.middle(who) - self.middle(target);
        let far = (way.x * way.x + way.y * way.y).isqrt().max(1);
        let between = self.at(target) + way * STEP_IN.min(far / 2) / far;
        self.step_back();
        let slot = Self::slot(guard);
        self.stepped = Some((guard, self.shift[slot], self.tick));
        self.shift[slot] += between - self.at(guard);
        guard
    }

    /// [`Battle::step_in`], and their number on their side.
    pub(super) fn met(&mut self, who: Fighter, target: Fighter, party: &Party) -> (usize, Fighter) {
        let by = self.step_in(who, target, party);
        let (Fighter::Party(n) | Fighter::Enemy(n)) = by;
        (n, by)
    }

    /// Whoever stepped in is back where they stood.
    pub(super) fn step_back(&mut self) {
        if let Some((guard, shift, _)) = self.stepped.take() {
            self.shift[Self::slot(guard)] = shift;
        }
    }

    /// What `who` holds back in a stance, if they are in one: no more.
    pub(super) fn unbrace(&mut self, who: Fighter) -> Option<Held> {
        let stance = |held: &mut Held| matches!(skills::def(held.skill).kind, Kind::Stance(_));
        self.held[Self::slot(who)].take_if(stance)
    }

    /// The blow `who` holds back lands, on whom it's for or, them gone,
    /// anyone.
    pub(super) fn release(&mut self, who: Fighter, party: &mut Party) -> Option<Sfx> {
        let held = self.held[Self::slot(who)].take()?;
        let late = skills::late(held.skill).is_some();
        if late || matches!(skills::def(held.skill).kind, Kind::Charge { .. }) {
            self.did_skill(who, held.skill);
        }
        let target = match who {
            Fighter::Party(m) => {
                self.practising = Some((m, held.skill));
                let at = held.at.filter(|&e| self.targets().any(|t| t == e));
                at.or_else(|| self.targets().next()).map(Fighter::Enemy)
            }
            Fighter::Enemy(_) => self.someone(held.at, party).map(Fighter::Party),
        };
        // A spell or a technique out of runes, as it'd have been at once.
        if let (true, Fighter::Party(m), Some(target)) = (late, who, target) {
            return self.perform(party, m, (held.skill, held.power), target);
        }
        let target = target.map(|target| self.step_in(who, target, party));
        let (phase, sound) = match target {
            Some(target) => self.strike_with(who, held, target, party),
            None => (self.after_act(), None),
        };
        self.phase = phase;
        sound
    }

    /// `who` strikes `target` with a blow `held` back: no harder than any
    /// other on whoever defends.
    pub(super) fn strike_with(
        &mut self,
        who: Fighter,
        held: Held,
        target: Fighter,
        party: &Party,
    ) -> (Phase, Option<Sfx>) {
        let (attack, monster, plain) = match who {
            Fighter::Party(m) => (
                self.attack(m, party),
                party[m].monster(),
                Self::strike_anim(&party[m]),
            ),
            Fighter::Enemy(e) => {
                let def = self.enemies[e].def;
                (def.attack, Some(def), def.anim)
            }
        };
        // A stance's answer is a plain strike.
        let anim = match (monster, skills::def(held.skill).kind) {
            (_, Kind::Stance(_)) => plain,
            (Some(def), _) => def.skill_anim(held.skill),
            (None, _) => skills::def(held.skill).anim.unwrap_or(ANIM_SLASH),
        };
        let defense = match target {
            Fighter::Party(m) => self.party_defense(m, party),
            Fighter::Enemy(e) => self.defense(e),
        };
        let power = match self.guards(target) {
            true => held.power.min(100),
            false => held.power,
        };
        let damage = self.damage(harder(attack, power), defense);
        self.stage(anim, who, target, Impact::strike(damage, None).sure())
    }

    /// `target` was hurt for `damage`, by something of `element` or none:
    /// a blow they hold back may be lost, and is if they fell.
    pub(super) fn jolt(
        &mut self,
        target: Fighter,
        damage: u16,
        element: Option<Spell>,
        party: &Party,
    ) {
        let Some(held) = self.held[Self::slot(target)] else {
            return;
        };
        let (breaks, blow) = match skills::def(held.skill).kind {
            Kind::Charge { element, blow, .. } => (element, blow),
            _ => skills::late(held.skill).unwrap_or((None, None)),
        };
        let most = match target {
            Fighter::Party(m) => party[m].most_hp(),
            Fighter::Enemy(e) => self.enemies[e].max_hp,
        };
        // Rounded up: a scratch is 1.
        let taken = (u32::from(damage) * 100).div_ceil(u32::from(most.max(1)));
        let hard = blow.is_some_and(|n| taken >= n.into());
        let broken = damage > 0 && (hard || element.is_some() && element == breaks);
        if !broken && self.alive(target, party) {
            return;
        }
        self.held[Self::slot(target)] = None;
        self.bubbles[Self::slot(target)] = Some((EMOTES[DIZZY], BUBBLE_TICKS));
        if let Fighter::Enemy(e) = target {
            self.enemies[e].emote = None;
        }
    }

    /// Party member `member` does double technique `skill` at `target` with
    /// whoever does it with them: both pay their MP, and the other's next
    /// turn waits as if they'd done it alone.
    fn double(
        &mut self,
        party: &mut Party,
        member: usize,
        skill: usize,
        target: Fighter,
    ) -> Option<Sfx> {
        let Kind::Double { tech, spell, .. } = skills::def(skill).kind else {
            return None;
        };
        let duet = skills::duet(skill)?;
        let power = skills::duet_power(party, member, skill, self.with)?;
        let (doer, giver) = skills::pair(party, member, skill, self.with)?;
        let shares = [(doer, tech), (giver, spell)];
        for (m, price) in shares.map(|(m, s)| (m, party[m].price(s, None))) {
            self.pay(party, m, price);
        }
        for (m, s) in shares {
            party[m].lean_with(s, skills::CAST_STEP);
        }
        let other = Fighter::Party(if doer == member { giver } else { doer });
        let rank = u32::from(skills::def(skill).rank);
        self.wait[Self::slot(other)] += self.delay(other, party) * rank / NORMAL_RANK;
        let (who, partner) = (Fighter::Party(doer), Fighter::Party(giver));
        let anim = skills::def(skill).anim.unwrap_or(ANIM_SLASH);
        let blast = |spell| Impact::Blast {
            damage: power,
            spell,
        };
        let (mut element, mut also) = (None, Also::Nothing);
        let (phase, sound) = match (duet, target) {
            (Duet::Element(reach, spell), Fighter::Enemy(e)) => {
                element = Some(spell);
                let at = self.reached(doer, reach, e);
                self.stage_at(anim, (who, target), at, Impact::Tech { power })
            }
            (Duet::Steam(elements), Fighter::Enemy(_)) => {
                also = Also::Steam(elements);
                self.stage(anim, who, target, blast(None))
            }
            (Duet::Hurry, Fighter::Enemy(_)) => {
                let at = None;
                self.strike_with(who, Held { skill, power, at }, target, party)
            }
            (Duet::Bounce(spell), Fighter::Enemy(_)) => {
                also = Also::Bounce(BOUNCES);
                self.stage(anim, who, target, blast(Some(spell)))
            }
            (Duet::Heal, Fighter::Party(_)) => {
                let heal = Impact::Heal {
                    hp: power,
                    cures: skills::def(skill).cures,
                };
                self.stage_at(anim, (who, who), standing(party), heal)
            }
            (Duet::Wind, Fighter::Party(_)) => {
                self.wind = Some(power);
                self.stage_at(anim, (who, who), standing(party), Impact::Aid)
            }
            _ => return None,
        };
        self.phase = phase.with(partner, element).also(also);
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
            also: Also::Nothing,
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
