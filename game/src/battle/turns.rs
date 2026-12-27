//! Whose turn it is: the order speed sets, what holds a turn back or
//! hurries it, and what comes with each.

use super::*;

impl Battle {
    pub(super) fn speed(&self, fighter: Fighter, party: &Party) -> u16 {
        match fighter {
            Fighter::Party(i) => party.get(i).map_or(1, |s| s.get(Stat::Speed)),
            Fighter::Enemy(i) => self.enemies.get(i).map_or(1, |e| e.def.speed),
        }
    }

    /// Battle time between `fighter`'s turns: twice as long slowed, half
    /// as long with Haste, two thirds with a song's.
    pub(super) fn delay(&self, fighter: Fighter, party: &Party) -> u32 {
        let mut delay = TURN / u32::from(self.speed(fighter, party).max(1));
        if self.status(fighter) == Some(Status::Slow) {
            delay *= 2;
        }
        match self.boost(fighter) {
            Some(Boost::Haste) => self.hasted(fighter, delay),
            _ => delay,
        }
    }

    /// `wait` with `who`'s Haste: half of it, two thirds with a song's.
    pub(super) fn hasted(&self, who: Fighter, wait: u32) -> u32 {
        match self.sung(who) {
            true => wait * 2 / 3,
            false => wait / 2,
        }
    }

    /// Whoever's turn comes first after `wait`.
    pub(super) fn first(&self, wait: &[u32], party: &Party) -> Option<Fighter> {
        (0..wait.len())
            .map(|i| self.fighter(i))
            .filter(|&f| self.alive(f, party) && !self.weak(f))
            .min_by_key(|&f| wait[Self::slot(f)])
    }

    /// The next turns, starting with the current one, with how long from
    /// now each comes; while a party member chooses, as if they'd done
    /// what's under the cursor, by its rank.
    pub fn turn_order(&self, party: &Party) -> heapless::Vec<(Fighter, u32), PREVIEW> {
        let mut order = heapless::Vec::new();
        let _ = order.push((self.turn, 0));
        let mut wait = self.wait;
        if let Some(rank) = self.pending_rank(party) {
            wait[Self::slot(self.turn)] = self.delay(self.turn, party) * rank / NORMAL_RANK;
            // A double holds back whoever does it with them too.
            if let Some(p) = self.pending_partner(party) {
                let other = Fighter::Party(p);
                wait[p] += self.delay(other, party) * rank / NORMAL_RANK;
            }
        }
        for (slot, by) in self.pending_trip(party) {
            wait[slot] += by;
        }
        while !order.is_full() {
            let Some(next) = self.first(&wait, party) else {
                break;
            };
            let _ = order.push((next, wait[Self::slot(next)]));
            wait[Self::slot(next)] += self.delay(next, party);
        }
        // Choosing a double, whoever does it with them shows, last if
        // that's later.
        if let Some(p) = self.pending_partner(party)
            && !order.iter().skip(1).any(|&(f, _)| f == Fighter::Party(p))
        {
            for _ in 0..PREVIEW * 8 {
                let Some(next) = self.first(&wait, party) else {
                    break;
                };
                if next == Fighter::Party(p) {
                    if let Some(last) = order.last_mut() {
                        *last = (next, wait[Self::slot(next)]);
                    }
                    break;
                }
                wait[Self::slot(next)] += self.delay(next, party);
            }
        }
        order
    }

    /// `who`, tripped: their next turn comes later, by `later` in a hundred
    /// of their usual wait. Once, till that turn comes, or no one would ever
    /// get up.
    pub(super) fn trip(&mut self, who: Fighter, later: u8, party: &Party) {
        let by = self.tripped_by(who, later, party);
        if by > 0 && self.alive(who, party) {
            let slot = Self::slot(who);
            self.wait[slot] += by;
            self.tripped |= 1 << slot;
            self.bubbles[slot] = Some((EMOTES[DIZZY], BUBBLE_TICKS));
        }
    }

    /// How much longer `who` would wait, tripped so.
    fn tripped_by(&self, who: Fighter, later: u8, party: &Party) -> u32 {
        match self.tripped & 1 << Self::slot(who) {
            0 => self.delay(who, party) * u32::from(later) / 100,
            _ => 0,
        }
    }

    /// Those a technique being aimed would trip, by [`Battle::slot`], and
    /// how much longer each would wait.
    fn pending_trip(&self, party: &Party) -> heapless::Vec<(usize, u32), MAX_ENEMIES> {
        let Phase::Target { skill: Some(s), .. } = self.phase else {
            return heapless::Vec::new();
        };
        let aimed = self.aimed(party);
        (0..self.enemies.len())
            .filter(|e| aimed & 1 << e != 0)
            .map(Fighter::Enemy)
            .map(|who| {
                (
                    Self::slot(who),
                    self.tripped_by(who, SKILLS[s].later, party),
                )
            })
            .collect()
    }

    pub(super) fn next_turn(&mut self, party: &mut Party) {
        (self.practising, self.first_strike, self.miming) = (None, None, None);
        let Some(next) = self.first(&self.wait, party) else {
            return;
        };
        let elapsed = self.wait[Self::slot(next)];
        for w in &mut self.wait {
            *w = w.saturating_sub(elapsed);
        }
        // A boost counts down with its turns, as a Mirror does; Regen heals
        // at each.
        match next {
            Fighter::Party(m) => self.mirrors[m] = self.mirrors[m].saturating_sub(1),
            Fighter::Enemy(e) => {
                let enemy = &mut self.enemies[e];
                enemy.mirror = enemy.mirror.saturating_sub(1);
            }
        }
        let slot = Self::slot(next);
        if let Some((boost, turns)) = self.boosts[slot] {
            self.boosts[slot] = turns.checked_sub(1).map(|turns| (boost, turns));
        }
        if let Fighter::Party(m) = next {
            // As RPGs do, the number is what it gives, not what fits.
            let stats = &mut party[m];
            if self.boost(next) == Some(Boost::Regen) && stats.hp > 0 {
                let tenth = if self.sung(next) { 20 } else { 10 };
                let regen = (stats.most_hp() / tenth).max(1);
                stats.hp = stats.hp.saturating_add(regen).min(stats.most_hp());
                self.popup(self.over(Fighter::Party(m)), regen, Number::Hp);
            }
        }
        // Scrolls worn in an accessory: HP and MP back.
        if let Fighter::Party(m) = next
            && party[m].hp > 0
        {
            let (hp, mp) = party[m].trickle();
            let stats = &mut party[m];
            let hp = (u32::from(stats.most_hp()) * u32::from(hp) / 100) as u16;
            let mp = (u32::from(stats.most_mp()) * u32::from(mp) / 100) as u16;
            if hp > 0 {
                stats.hp = stats.hp.saturating_add(hp).min(stats.most_hp());
                self.popup(self.over(Fighter::Party(m)), hp, Number::Hp);
            }
            if mp > 0 {
                stats.mp = stats.mp.saturating_add(mp).min(stats.most_mp());
                self.popup(self.over(Fighter::Party(m)), mp, Number::Mp);
            }
        }
        // A Leak Scroll worn: now and then, a drop of MP.
        if let Fighter::Party(m) = next
            && let Some(n) = party[m].leak()
            && party[m].mp > 0
            && self.roll().is_multiple_of(u32::from(n))
        {
            party[m].mp -= 1;
            self.popup(self.over(Fighter::Party(m)), 1, Number::MpLost);
        }
        // Scan★ held: MP each of the holder's turns, let go without.
        if let Fighter::Party(m) = next
            && self.focus == Some(m)
        {
            party[m].mp = party[m].mp.saturating_sub(1);
            self.popup(self.over(Fighter::Party(m)), 1, Number::MpLost);
            if party[m].mp == 0 {
                self.focus = None;
                self.say(format_args!("The scan fades."));
            }
        }
        self.wait[Self::slot(next)] = self.delay(next, party);
        self.turn = next;
        self.message.clear();
        // A status shows on each of their turns; a monster has its as it
        // moves.
        self.show_status(next);
        self.guarding &= !(1 << slot);
        self.covering &= !(1 << slot);
        self.gone = fallen(party);
        self.tripped &= !(1 << slot);
        self.unbrace(next);
        self.phase = match next {
            Fighter::Party(m) => match self.party_endures(m, party) {
                true => Phase::Show(SHOW_TICKS),
                false if self.held[slot].is_some() => Phase::Windup(SHOW_TICKS / 2),
                false => Phase::Command(0),
            },
            // The strike itself shows who attacks whom.
            Fighter::Enemy(_) => Phase::Windup(SHOW_TICKS / 2),
        };
    }

    /// Whether the column of turns shows: not while a first strike plays
    /// out, so a monster felled by it never sees it, nor once it's won.
    pub(crate) fn shows_turns(&self) -> bool {
        self.first_strike.is_none() && !matches!(self.phase, Phase::Won(_))
    }

    /// The rank of what the party member whose turn it is would do, while
    /// they choose it, see [`NORMAL_RANK`]: the command under the cursor, the
    /// skill, or what they aim.
    pub(super) fn pending_rank(&self, party: &Party) -> Option<u32> {
        let Fighter::Party(m) = self.turn else {
            return None;
        };
        let skill = |s: usize| self.rank_of(m, s, party);
        match self.phase {
            Phase::Command(cursor) => Some(match commands(party, m).get(cursor)? {
                Command::Attack | Command::Skill => NORMAL_RANK,
                Command::Defend | Command::Use | Command::Return => QUICK_RANK,
            }),
            Phase::Skill(cursor) => skill_list(party, m).get(cursor).map(|&(s, ..)| skill(s)),
            Phase::Call(s) => Some(skill(s)),
            Phase::SkillTarget { skill: s, .. } | Phase::Target { skill: Some(s), .. } => {
                Some(skill(s))
            }
            Phase::Item
            | Phase::ItemTarget { .. }
            | Phase::Target { item: Some(_), .. }
            | Phase::Redeem(_)
            | Phase::Confirm(_) => Some(QUICK_RANK),
            Phase::Target { .. } => Some(NORMAL_RANK),
            _ => None,
        }
    }

    /// Who'd do the double technique a party member is choosing with them.
    pub(super) fn pending_partner(&self, party: &Party) -> Option<usize> {
        let Fighter::Party(m) = self.turn else {
            return None;
        };
        let (skill, with) = match self.phase {
            Phase::Skill(cursor) => {
                let &(s, _, with) = skill_list(party, m).get(cursor)?;
                (s, with)
            }
            Phase::Target { skill: Some(s), .. } => (s, self.with),
            _ => return None,
        };
        skills::shares(party, m, skill, with).map(|(_, p, _)| p)
    }
}
