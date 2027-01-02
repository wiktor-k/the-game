//! What an act does as it plays out: what lands, on whom, what comes of
//! it, who falls.

use super::*;

impl Battle {
    /// `played` goes on, `ticks` in: its sounds, what lands, and once it's
    /// over, what comes of it.
    pub(super) fn play_on(
        &mut self,
        played: Played,
        ticks: u16,
        party: &mut Party,
        (inventory, cards): (&mut [u8], &mut cards::Collection),
        npcs: &mut [Npc],
    ) -> Option<Sfx> {
        let play = self.play(&played);
        let mut sound = None;
        for cue in play.cues(ticks) {
            match cue {
                Beat::Sound(n) => sound = Some(SFX_ALL[usize::from(n)]),
                Beat::Shake(ticks) => self.shake = ticks.into(),
                Beat::Flash => self.flash = FLASH_TICKS,
                _ => {}
            }
        }
        let (who, target) = (played.who, played.target);
        let everyone = (0..self.enemies.len())
            .map(Fighter::Enemy)
            .chain((0..party.len()).map(Fighter::Party));
        self.timing.lands(true);
        for (_, part) in play.hits().filter(|&(when, _)| when == ticks) {
            sound = match played.impact {
                Impact::Blast { .. } | Impact::Heal { .. } | Impact::Restore => {
                    let mut all = None;
                    for who in everyone.clone().filter(|&who| played.reaches(who)) {
                        let one = self.strikes(&played, who, part, party, inventory);
                        all = one.or(all);
                    }
                    all.or(sound)
                }
                Impact::Vanish => {
                    for e in (0..self.enemies.len()).filter(|&e| played.reaches(Fighter::Enemy(e)))
                    {
                        (self.enemies[e].hp, self.enemies[e].down) = (0, true);
                        let npc = &mut npcs[self.enemies[e].npc];
                        (npc.hidden, npc.beaten) = (true, true);
                    }
                    sound
                }
                Impact::Trade => {
                    self.trade_places(party);
                    sound
                }
                Impact::Card(card) => {
                    self.popup(self.over(who), card.into(), Number::Card);
                    sound
                }
                _ => self.strikes(&played, target, part, party, inventory),
            };
            // A Mirror turned it back: that plays now.
            if self.phase != Phase::Act(played, ticks) {
                return sound;
            }
        }
        for cut in everyone.filter(|&who| played.cut(who) == Some(ticks)) {
            sound = self.strikes(&played, cut, Part::WHOLE, party, inventory);
            // A Mirror turned it back: that plays now.
            if self.phase != Phase::Act(played, ticks) {
                return sound;
            }
        }
        self.timing.lands(false);
        sound = self.add_timed(&played, party).or(sound);
        if self.timing.spared == Some(ticks) {
            sound = Some(Sfx::Parry);
        }
        if ticks < played.end {
            return sound;
        }
        if let (Also::Wild { skill, left, seen }, Fighter::Party(m)) = (played.also, who)
            && let Some((phase, next)) = self.go_wild(m, skill, (left, seen), party)
        {
            self.phase = phase;
            return next.or(sound);
        }
        let landed = match played.impact {
            Impact::Heal { .. }
            | Impact::Restore
            | Impact::Aid
            | Impact::Revive
            | Impact::Appear
            | Impact::Trade => {
                let (phase, next) = self.next_fall(self.turn, party, npcs);
                self.phase = phase;
                return next.or(sound);
            }
            Impact::Card(card) => return self.does(who, card, party),
            Impact::Forage(item) => {
                if let Fighter::Party(_) = who
                    && let Some(had) = self.has_it(item, party)
                {
                    return Some(had);
                }
                let (phase, next) = match who {
                    Fighter::Enemy(e) if self.eats(item) => {
                        self.do_deed(e, (Deed::Eat(item), None), None, party, npcs)
                    }
                    _ => self.next_fall(self.turn, party, npcs),
                };
                self.phase = phase;
                return next.or(sound);
            }
            // What it left behind, in the bag right away.
            Impact::Vanish => {
                let got = self.collect(inventory, cards).then_some(Sfx::Item);
                // Another felled by the same blow, if there is.
                let (phase, sound) = self.next_fall(self.turn, party, npcs);
                self.phase = phase;
                return got.or(sound);
            }
            Impact::Reflect {
                spell,
                caster,
                damage,
            } => {
                let back = Impact::Returned { spell, damage };
                return self.begin(SPELL_ANIMS[spell as usize], target, caster, back);
            }
            // To the one behind the Mirror, it was cast at them all the same.
            Impact::Returned { spell, .. } => {
                self.touch(who, spell);
                let (phase, sound) = self.after_hit(target, who, false, party, npcs);
                self.phase = phase;
                return sound;
            }
            Impact::Blast { .. } | Impact::Tech { .. } => {
                let (phase, sound) = match self.bounces(&played) {
                    Some(next) => next,
                    None => self.next_fall(who, party, npcs),
                };
                self.phase = phase;
                return sound;
            }
            // Taken, it's gone as if beaten: nothing else.
            Impact::Steal { card: true, .. }
                if let Fighter::Enemy(e) = target
                    && self.enemies[e].captured =>
            {
                self.phase = self.fell(e);
                return None;
            }
            Impact::Strike { .. } => !self.missed,
            Impact::Spell { .. } | Impact::Steal { .. } => false,
        };
        let (phase, sound) = self.after_hit(who, target, landed, party, npcs);
        self.phase = phase;
        sound
    }

    /// A `part` of what `played` does lands on `target`; the sound of it.
    pub(super) fn strikes(
        &mut self,
        played: &Played,
        target: Fighter,
        part: Part,
        party: &mut Party,
        inventory: &mut [u8],
    ) -> Option<Sfx> {
        let who = played.who;
        match played.impact {
            // Someone else in the line or the zone of a monster's technique.
            Impact::Strike { .. } if target != played.target => {
                let beside = |&&(m, _): &&(usize, u16)| target == Fighter::Party(m);
                let &(_, damage) = self.splash.iter().find(beside)?;
                let sound = self.land(who, target, (damage, None), party);
                self.does_also(played.also, target, party);
                Some(sound)
            }
            Impact::Strike {
                damage,
                critical,
                kill,
                drain,
                weapon,
                element,
                sure,
            } => {
                if part.first() {
                    self.missed = !sure && !self.lands(who, target, party);
                    if self.missed {
                        self.popup(self.over(target), 0, Number::Miss);
                    }
                }
                if self.missed {
                    return None;
                }
                if let (true, Fighter::Enemy(e)) = (kill, target) {
                    if part.first() {
                        self.enemies[e].hp = 0;
                        self.popup(self.over(target), 0, Number::Death);
                    }
                    return Some(Sfx::Slash);
                }
                let damage = part.share(damage);
                // Too little to share out: the last has it all.
                if damage == 0 && !part.last() {
                    return None;
                }
                let plain = damage;
                let (damage, feeds) = match (element, target) {
                    (Some(spell), Fighter::Enemy(e)) => {
                        elemental(self.enemies[e].def, spell, damage)
                    }
                    (Some(spell), Fighter::Party(m)) => party[m].suffers(spell, damage),
                    (None, _) => (damage, false),
                };
                // Said once, over the last of it.
                let said = Number::by_element(plain, damage).filter(|_| part.last());
                if let Some(element) = element.filter(|_| part.last()) {
                    self.touch(target, element);
                }
                if feeds {
                    self.mend(target, damage, party);
                    return Some(Sfx::Slash);
                }
                let sound = self.land(who, target, (damage, said), party);
                self.jolt(target, damage, element, party);
                if critical {
                    self.flash = FLASH_TICKS;
                }
                // With what they hold, or bare hands; not a technique.
                if let Fighter::Party(m) = who
                    && !sure
                    && weapon == party[m].worn(Slot::Weapon)
                {
                    self.gear_does(weapon, m, target, (damage, part.last()), party);
                }
                if part.last() {
                    self.does_also(played.also, target, party);
                }
                if drain {
                    self.drink(who, damage - self.parried(target, damage), party);
                }
                // What a monster's strikes leave, its bite's poison; one
                // called's too.
                let striker = self.kind(who, party);
                if let Some((status, chance)) = striker.and_then(|def| def.inflicts)
                    && part.last()
                    && self.catches(target, status, party)
                    && self.sticks(chance.into())
                {
                    self.afflict(target, status);
                }
                Some(sound)
            }
            // It's there to take once.
            Impact::Steal { .. } if !part.first() => None,
            Impact::Steal { card, snatch } => Some(match (target, snatch) {
                (Fighter::Enemy(e), _) if card => self.capture(e, party),
                (_, Some(item)) => self.snatch(who, item.into(), party, inventory),
                _ => self.steal(who, target, party, inventory),
            }),
            Impact::Spell {
                damage, sap: true, ..
            } => {
                self.saps(who, target, part.share(damage), party);
                Some(Sfx::Hit)
            }
            Impact::Spell { spell, damage, .. } => {
                // A Mirror on it: all of it back at the caster.
                if let (Fighter::Party(_), Fighter::Enemy(e)) = (who, target)
                    && self.enemies[e].mirror > 0
                {
                    let reflect = Impact::Reflect {
                        spell,
                        caster: who,
                        damage,
                    };
                    return self.begin(ANIM_REFLECT, target, target, reflect);
                }
                self.spell_lands(spell, who, target, (part.share(damage), part.last()), party);
                Some(Sfx::Hit)
            }
            Impact::Blast { damage, spell } => {
                let damage = part.share(damage);
                match spell {
                    Some(spell) => {
                        self.spell_lands(spell, who, target, (damage, part.last()), party);
                    }
                    None => _ = self.land(who, target, (damage, None), party),
                }
                if part.last() {
                    self.does_also(played.also, target, party);
                }
                Some(Sfx::Hit)
            }
            Impact::Tech { power } => {
                if let (Fighter::Party(m), Fighter::Enemy(e)) = (who, target) {
                    let damage = part.share(self.tech_damage(m, e, power, party));
                    // A double's element counts, as a spell's.
                    match played.element {
                        Some(element) => {
                            self.spell_lands(element, who, target, (damage, part.last()), party);
                        }
                        None => _ = self.land(who, target, (damage, None), party),
                    }
                    if part.last() {
                        self.does_also(played.also, target, party);
                    }
                }
                Some(Sfx::Slash)
            }
            Impact::Forage(item) => (part.first()).then(|| self.found(who, item, party, inventory)),
            Impact::Heal { hp, cures } => {
                if cures {
                    self.cure(target);
                }
                self.mend(target, part.share(hp), party);
                None
            }
            // All there at once.
            Impact::Restore => {
                if let (Fighter::Party(m), true) = (target, part.first()) {
                    self.cure(target);
                    self.restore(m, party);
                }
                None
            }
            Impact::Returned { spell, damage } => {
                let part = (part.share(damage), part.last());
                self.spell_lands(spell, who, target, part, party);
                Some(Sfx::Hit)
            }
            Impact::Aid
            | Impact::Revive
            | Impact::Reflect { .. }
            | Impact::Vanish
            | Impact::Appear
            | Impact::Card(_)
            | Impact::Trade => None,
        }
    }

    /// What an act does besides to `target`, having hit it.
    fn does_also(&mut self, also: Also, target: Fighter, party: &Party) {
        match (also, target) {
            (Also::Tech(skill), _) => {
                let def = skills::def(skill);
                self.trip(target, def.later, party);
                if let Some((status, chance)) = def.inflicts
                    && self.may_have(target, party)
                    && self.sticks(chance.into())
                {
                    self.afflict(target, status);
                }
            }
            (Also::Steam(elements), _) => {
                for element in elements {
                    self.touch(target, element);
                    // It hurt, however little.
                    self.jolt(target, 1, Some(element), party);
                }
                if self.may_have(target, party) {
                    self.afflict(target, Status::Shock);
                }
            }
            _ => {}
        }
    }

    /// What `played` does next, if it bounces and A was on time: the same at
    /// the next monster standing, or the same one, alone.
    fn bounces(&self, played: &Played) -> Option<(Phase, Option<Sfx>)> {
        let (Also::Bounce(left), Fighter::Enemy(from)) = (played.also, played.target) else {
            return None;
        };
        let left = left.checked_sub(1).filter(|_| self.timing.on_time())?;
        let next = (self.targets().find(|&e| e > from)).or_else(|| self.targets().next())?;
        let target = Fighter::Enemy(next);
        let (phase, sound) = self.stage(ANIM_BOUNCE, played.who, target, played.impact);
        Some((phase.also(Also::Bounce(left)), sound))
    }

    /// Whoever of the party a Second Wind gets back up now, and with how much HP:
    /// it's gone then; or what they wear does, once for each.
    pub(super) fn risen(&mut self, party: &Party) -> Option<(Fighter, Impact)> {
        let rises = |m: &usize| self.rose & 1 << m == 0 && party[*m].hp == 0;
        let itself = (0..party.len()).filter(rises);
        let itself = itself.filter_map(|m| Some((m, party[m].rises()?))).next();
        if let Some((m, often)) = itself {
            self.rose |= 1 << m;
            let hp = u32::from(party[m].most_hp()) * u32::from(often) / 100;
            let hp = hp.max(1) as u16;
            return Some((Fighter::Party(m), Impact::Heal { hp, cures: false }));
        }
        let fallen = party.iter().position(|s| s.hp == 0)?;
        let hp = self.wind.take()?;
        Some((Fighter::Party(fallen), Impact::Heal { hp, cures: false }))
    }

    /// What party member `m`'s `weapon`, and runes on any gear, do besides, their
    /// Attack having hit `target` for `damage`, the `last` of it or not.
    fn gear_does(
        &mut self,
        weapon: Option<usize>,
        m: usize,
        target: Fighter,
        (damage, last): (u16, bool),
        party: &mut Party,
    ) {
        let (own, inflicts) = weapon.map_or((0, None), |w| (ITEMS[w].drains, ITEMS[w].inflicts));
        let drains = u32::from(own) + u32::from(party[m].drains());
        if drains > 0 && damage > 0 {
            let hp = (u32::from(damage) * drains).div_ceil(100) as u16;
            self.drink(Fighter::Party(m), hp, party);
        }
        if !last {
            return;
        }
        // Its own, and what runes say.
        let own = inflicts.map(|(status, often)| (status, often.into()));
        for (status, often) in own.into_iter().chain(party[m].leaves()) {
            if self.may_have(target, party) && self.sticks(often.into()) {
                self.afflict(target, status);
            }
        }
        self.itself(m, Ways::STRIKE, Some(target), party);
    }

    /// `hp` HP drained out of someone, `who`'s now, if they're standing. It
    /// heals nothing they have, unlike Care.
    fn drink(&mut self, who: Fighter, hp: u16, party: &mut Party) {
        let (most, had) = match who {
            Fighter::Party(m) => (party[m].most_hp(), &mut party[m].hp),
            Fighter::Enemy(e) => (self.enemies[e].max_hp, &mut self.enemies[e].hp),
        };
        if *had > 0 {
            *had = had.saturating_add(hp).min(most);
            self.popup(self.over(who), hp, Number::Hp);
        }
    }

    /// `hp` HP back to `target`, the number showing what's given: one of
    /// the party's even past their most. What a spell gives practises it.
    pub(super) fn mend(&mut self, target: Fighter, hp: u16, party: &mut Party) {
        match target {
            Fighter::Party(m) => {
                let had = party[m].hp;
                party[m].hp = had.saturating_add(hp).min(party[m].most_hp());
                let gave = party[m].hp - had;
                if matches!(self.turn, Fighter::Party(_)) {
                    self.practise(party, gave);
                }
                self.popup(self.over(Fighter::Party(m)), hp, Number::Hp);
            }
            Fighter::Enemy(e) => {
                let enemy = &mut self.enemies[e];
                enemy.hp = enemy.hp.saturating_add(hp).min(enemy.max_hp);
                let shown = hp.min(enemy.max_hp);
                self.popup(self.over(target), shown, Number::Hp);
            }
        }
    }

    /// Party member `m` has all their HP and MP again, on their feet if they'd
    /// fallen.
    fn restore(&mut self, m: usize, party: &mut Party) {
        let (who, stats) = (Fighter::Party(m), &mut party[m]);
        let (fallen, hp, mp) = (stats.hp == 0, stats.most_hp(), stats.most_mp());
        let gains = [
            (hp.saturating_sub(stats.hp), Number::Hp),
            (mp.saturating_sub(stats.mp), Number::Mp),
        ];
        (stats.hp, stats.mp) = (stats.hp.max(hp), stats.mp.max(mp));
        for (gain, kind) in gains.into_iter().filter(|&(gain, _)| gain > 0) {
            self.popup(self.over(who), gain, kind);
        }
        // Their turns come again.
        if fallen {
            self.wait[Self::slot(who)] = self.delay(who, party);
        }
    }

    /// Party member `m` has parried: what MP their gear gives for it.
    fn steady(&mut self, m: usize, party: &mut Party) {
        let stats = &mut party[m];
        let left = stats.most_mp().saturating_sub(stats.mp);
        let mp = stats.parry().min(left);
        if mp > 0 && stats.hp > 0 {
            stats.mp += mp;
            self.popup(self.over(Fighter::Party(m)), mp, Number::Mp);
        }
    }

    /// `mp` MP drawn out of `target` for `who`, no more than they have, nor
    /// than `who` has room for.
    pub(super) fn saps(&mut self, who: Fighter, target: Fighter, mp: u16, party: &mut Party) {
        match (who, target) {
            (_, Fighter::Party(m)) => {
                let taken = mp.min(party[m].mp);
                party[m].mp -= taken;
                if let Fighter::Enemy(e) = who {
                    let enemy = &mut self.enemies[e];
                    enemy.mp = enemy.mp.saturating_add(taken).min(enemy.def.mp);
                }
                self.popup(self.over(Fighter::Party(m)), taken, Number::MpLost);
            }
            // A Mirror on it: nothing.
            (Fighter::Party(m), Fighter::Enemy(e)) if self.enemies[e].mirror == 0 => {
                let enemy = &mut self.enemies[e];
                let taken = mp.min(enemy.mp);
                enemy.mp -= taken;
                let had = party[m].mp;
                party[m].mp = had.saturating_add(taken).min(party[m].most_mp());
                let drawn = party[m].mp - had;
                self.practise(party, drawn);
                self.popup(self.over(Fighter::Party(m)), taken, Number::Mp);
            }
            // Bounced back at a monster: its own.
            _ => {}
        }
    }

    /// Something of `element` hit `target`: if that's a monster, it may
    /// answer once it's over, see [`Battle::answer`].
    fn touch(&mut self, target: Fighter, element: Spell) {
        if let Fighter::Enemy(e) = target {
            self.enemies[e].touched |= 1 << element as u8;
        }
    }

    /// Monster `e`'s section for an element that hit it since it was last
    /// asked, `(on element fire …)`, if it has one: of several, the first.
    fn answer(&mut self, e: usize) -> Option<u16> {
        let enemy = &mut self.enemies[e];
        let touched = core::mem::take(&mut enemy.touched);
        (Spell::ALL.into_iter())
            .filter(|&element| touched & 1 << element as u8 != 0)
            .find_map(|element| enemy.def.elements[element as usize])
    }

    /// What comes after `who` hits `target`, a strike that `landed` or
    /// anything else, and its sound: a monster beaten may do one last thing,
    /// then falls; gear may strike back at a monster's strike that landed; a
    /// monster hit by the party may answer.
    pub(super) fn after_hit(
        &mut self,
        who: Fighter,
        target: Fighter,
        landed: bool,
        party: &Party,
        npcs: &mut [Npc],
    ) -> (Phase, Option<Sfx>) {
        if let (Fighter::Enemy(_), Fighter::Party(m), true) = (who, target, landed) {
            self.itself(m, Ways::STRUCK, Some(who), party);
        }
        match (who, target) {
            (_, Fighter::Enemy(e)) if self.enemies[e].hp == 0 => {
                self.enemies[e].down = true;
                let killer = match who {
                    Fighter::Party(m) => Some(m),
                    Fighter::Enemy(_) => None,
                };
                // What it stole, back.
                for item in core::mem::take(&mut self.enemies[e].stolen) {
                    self.dropped[usize::from(item)] += 1;
                }
                match self.decide(e, self.enemies[e].def.dead) {
                    Some(deed) => {
                        self.dying = Some(e);
                        let (phase, sound) = self.deed(e, deed, killer, party, npcs);
                        (phase, sound.or(Some(Sfx::Defeat)))
                    }
                    None => (self.fell(e), Some(Sfx::Defeat)),
                }
            }
            // In a stance: answered, once.
            _ if landed
                && self.alive(who, party)
                && let Some(held) = self.unbrace(target) =>
            {
                if let (Fighter::Party(m), Fighter::Enemy(e)) = (who, target) {
                    self.enemies[e].last = Some(m as u8);
                }
                self.strike_with(target, held, who, party)
            }
            (Fighter::Enemy(e), Fighter::Party(m))
                if landed
                    && party[m].hp > 0
                    && self.enemies[e].hp > 0
                    && self.roll() % 100 < u32::from(party[m].counter()) =>
            {
                let attack = self.attack(m, party);
                let damage = self.damage(attack, self.defense(e));
                self.stage(
                    Self::strike_anim(&party[m]),
                    Fighter::Party(m),
                    Fighter::Enemy(e),
                    Impact::strike(damage, None),
                )
            }
            // What it answers with: for anything of an element or a strike
            // landing, its own section if it has one.
            (Fighter::Party(m), Fighter::Enemy(e)) => {
                self.enemies[e].last = Some(m as u8);
                let def = self.enemies[e].def;
                let section = self.answer(e).or(def.hit.filter(|_| landed));
                // With no answer, any its script felled falls.
                match self.decide(e, section.or(def.attacked)) {
                    Some(deed) => self.deed(e, deed, Some(m), party, npcs),
                    None => self.next_fall(who, party, npcs),
                }
            }
            _ => self.next_fall(who, party, npcs),
        }
    }

    /// After a blast, the next monster it felled whose fall wasn't seen to
    /// yet falls, as if `who` had struck it; when there's none, the next one
    /// with an answer to the blast's element gives it, and then it's on.
    pub(super) fn next_fall(
        &mut self,
        who: Fighter,
        party: &Party,
        npcs: &mut [Npc],
    ) -> (Phase, Option<Sfx>) {
        let fallen = (0..self.enemies.len()).find(|&e| {
            let enemy = &self.enemies[e];
            enemy.hp == 0 && !enemy.down && !enemy.fled
        });
        if let Some(e) = fallen {
            return self.after_hit(who, Fighter::Enemy(e), false, party, npcs);
        }
        let by = match who {
            Fighter::Party(m) => Some(m),
            Fighter::Enemy(_) => None,
        };
        for e in 0..self.enemies.len() {
            let section = self.answer(e).filter(|_| self.enemies[e].hp > 0);
            if let Some(section) = section {
                self.enemies[e].last = by.map(|m| m as u8).or(self.enemies[e].last);
                if let Some(deed) = self.decide(e, Some(section)) {
                    return self.deed(e, deed, by, party, npcs);
                }
            }
        }
        (self.after_act(), None)
    }

    /// What comes after an act: a monster that did one last thing falls.
    pub(super) fn after_act(&mut self) -> Phase {
        self.using = None;
        match self.dying.take() {
            Some(e) => self.fell(e),
            None => Phase::Show(AFTER),
        }
    }

    /// Monster `e` falls: it goes up in smoke, but a sparring partner
    /// stays put.
    pub(super) fn fell(&self, e: usize) -> Phase {
        match self.sparring {
            true => Phase::Show(AFTER),
            false => self.gone(e),
        }
    }

    /// Monster `e` goes up in smoke, its points with it.
    pub(super) fn gone(&self, e: usize) -> Phase {
        let at = self.gone_with(e).fold(1 << e, |mask, w| mask | 1 << w);
        let who = Fighter::Enemy(e);
        self.stage_at(ANIM_VANISH, (who, who), at, Impact::Vanish).0
    }

    /// A spell lands, or a part of it. On one of the party, what they wear
    /// may halve it; on a monster, called or not, its element counts. If it hurt, the
    /// `last` of it may leave a status ([`STATUS_CHANCE`]).
    pub(super) fn spell_lands(
        &mut self,
        spell: Spell,
        who: Fighter,
        target: Fighter,
        (damage, last): (u16, bool),
        party: &mut Party,
    ) {
        let damage = self.spread(damage);
        // A monster's own, bounced back, counts its element too.
        let e = match target {
            Fighter::Enemy(e) => e,
            Fighter::Party(m) => {
                let damage = self.spell_on(m, who, spell, (damage, last), party);
                if last
                    && damage > 0
                    && self.catches(target, spell.leaves(), party)
                    && self.status_sticks(false)
                {
                    self.afflict(target, spell.leaves());
                }
                return;
            }
        };
        // Even one that its Mirror sends back.
        if last {
            self.touch(target, spell);
        }
        // Its Mirror sends the party's back at whoever cast it.
        if self.enemies[e].mirror > 0
            && let Fighter::Party(m) = who
        {
            self.spell_on(m, target, spell, (damage, last), party);
            return;
        }
        let plain = damage;
        let (damage, heals) = elemental(self.enemies[e].def, spell, damage);
        let said = Number::by_element(plain, damage).filter(|_| last);
        if heals {
            let enemy = &mut self.enemies[e];
            enemy.hp = enemy.hp.saturating_add(damage).min(enemy.max_hp);
            self.popup(self.over(target), damage, Number::Hp);
            return;
        }
        self.land(who, target, (damage, said), party);
        self.jolt(target, damage, Some(spell), party);
        if !last || damage == 0 || !self.may_have(target, party) {
            return;
        }
        let sticks = match self.practising {
            // One out of runes as often as they say.
            Some((_, skill)) if skills::own(skill) => {
                let often = skills::def(skill).inflicts.map_or(0, |(_, often)| often);
                self.sticks(often.into())
            }
            Some((m, s)) => self.status_sticks(party[m].mastered(s) || party[m].starred(s)),
            None => self.status_sticks(false),
        };
        if sticks {
            self.afflict(target, spell.leaves());
        }
    }

    /// So much `damage` of a spell of `who`'s, or the `last` of it, lands on
    /// party member `m`, or heals a monster called that feeds on it. Gives the damage done.
    fn spell_on(
        &mut self,
        m: usize,
        who: Fighter,
        spell: Spell,
        (damage, last): (u16, bool),
        party: &mut Party,
    ) -> u16 {
        let target = Fighter::Party(m);
        let plain = damage;
        let (damage, heals) = party[m].suffers(spell, damage);
        // What they wear may eat it.
        let eats = u32::from(party[m].eats(spell));
        let heals = heals || eats > 0 && self.roll() % 100 < eats;
        let said = Number::by_element(plain, damage).filter(|_| last);
        if !heals {
            self.land(who, target, (damage, said), party);
            self.jolt(target, damage, Some(spell), party);
            return damage;
        }
        party[m].hp = party[m].hp.saturating_add(damage).min(party[m].most_hp());
        self.popup(self.over(target), damage, Number::Hp);
        0
    }

    /// A strike lands: the damage, its number, with a word for what an element
    /// did to it if there's one to be `said`, its sound; parried, less, what
    /// it took off golden beside it.
    pub(super) fn land(
        &mut self,
        who: Fighter,
        target: Fighter,
        (damage, said): (u16, Option<Number>),
        party: &mut Party,
    ) -> Sfx {
        let parried = self.parried(target, damage);
        let damage = damage - parried;
        self.timing.landed(target, damage);
        // A Bane Scroll worn: some of a blow at a monster comes back.
        if let (Fighter::Party(m), Fighter::Enemy(_)) = (who, target)
            && let Some(n) = party[m].recoil()
        {
            let back = damage.div_ceil(n).min(party[m].hp.saturating_sub(1));
            if back > 0 {
                party[m].hp -= back;
                self.popup(self.over(Fighter::Party(m)), back, Number::Damage);
            }
        }
        let sound = match target {
            Fighter::Enemy(e) => {
                let enemy = &self.enemies[e];
                let taken = damage.min(enemy.hp);
                let big = u32::from(damage) * 100 >= u32::from(enemy.max_hp) * OVERKILL;
                let overkill = enemy.hp > 0 && taken == enemy.hp && big;
                let counted = if overkill {
                    overkill_bonus(taken.into())
                } else {
                    taken.into()
                };
                self.practise(party, counted.min(u16::MAX.into()) as u16);
                let enemy = &mut self.enemies[e];
                enemy.hp = enemy.hp.saturating_sub(damage);
                (enemy.overkilled, enemy.hit) = (enemy.overkilled | overkill, damage);
                // Any blow: its (on hurt …) at once, a point's passing
                // it on; what it'd do in answer is for its other sections.
                if let Some(hurt) = enemy.def.hurt.filter(|_| damage > 0) {
                    let _ = self.decide(e, Some(hurt));
                }
                // An overkill says so over a first strike.
                let kind = match () {
                    _ if self.timing.adding() => Number::Timed,
                    _ if overkill => Number::Overkill,
                    _ if let Some(said) = said => said,
                    _ if self.first_strike.is_some() => Number::Sneak,
                    _ => Number::Damage,
                };
                self.popup(self.over(target), damage, kind);
                Sfx::Slash
            }
            Fighter::Party(m) => {
                party[m].hp = party[m].hp.saturating_sub(damage);
                self.strain(m, damage, party);
                let kind = match self.timing.adding() {
                    true => Number::Timed,
                    false => said.unwrap_or(Number::Damage),
                };
                self.popup(self.over(Fighter::Party(m)), damage, kind);
                if parried > 0 {
                    self.popup(self.over(Fighter::Party(m)), parried, Number::Parried);
                    self.found.block = true;
                    self.steady(m, party);
                    if let Phase::Act(_, ticks) = self.phase {
                        self.timing.spared = Some(ticks);
                    }
                }
                // Struck, Scan★'s holder may lose hold of it.
                if self.focus == Some(m) && self.roll() % 100 < FOCUS_LOST {
                    self.focus = None;
                    self.say(format_args!("{} loses focus!", party[m].name));
                }
                Sfx::Hit
            }
        };
        self.jolt(target, damage, None, party);
        if !self.alive(target, party) {
            self.cure(target);
        }
        sound
    }
}
