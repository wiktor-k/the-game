//! Statuses: what a spell or a bite leaves on a fighter, monster or party,
//! for so many of their turns. They're the battle's, gone with it.

use super::{draw::boost_color, *};

/// The colour of the ring blinking around whoever has `status`, and its
/// bubble.
fn look(status: Status) -> (Rgb565, &'static Sheet) {
    match status {
        Status::Stun => (WHITE, &EMOTE_STUN),
        Status::Burn => (Rgb565::new(31, 28, 5), &EMOTE_BURN),
        Status::Slow => (Rgb565::new(12, 51, 31), &EMOTE_SLOW),
        Status::Shock => (Rgb565::new(31, 56, 6), &EMOTE_SHOCK),
        Status::Sleep => (Rgb565::new(20, 40, 31), EMOTES[SLEEPY]),
        Status::Poison => (Rgb565::new(21, 18, 28), &EMOTE_POISON),
    }
}

/// For how many of their turns `status` lasts: poison till they're healed,
/// or the battle's over.
fn lasts(status: Status) -> u8 {
    match status {
        Status::Stun | Status::Sleep => 1,
        Status::Burn | Status::Slow | Status::Shock => 3,
        Status::Poison => u8::MAX,
    }
}

/// HP lost to `status` at the start of a turn, out of `most`.
pub(super) fn loses(status: Status, most: u16) -> Option<u16> {
    let share = match status {
        Status::Burn => 10,
        Status::Poison => 20,
        _ => return None,
    };
    Some((most / share).max(1))
}

impl Battle {
    /// What `who` has, if anything.
    pub(super) fn status(&self, who: Fighter) -> Option<Status> {
        self.statuses[Self::slot(who)].map(|(status, _)| status)
    }

    /// Whether a status could stick to `who`: they're standing, and not a
    /// monster, met or called, that has none.
    pub(super) fn may_have(&self, who: Fighter, party: &Party) -> bool {
        self.alive(who, party) && !self.kind(who, party).is_some_and(|def| def.no_status)
    }

    /// Whether `who` may have `status`, and isn't guarded against it this time by
    /// what they wear.
    pub(super) fn catches(&mut self, who: Fighter, status: Status, party: &Party) -> bool {
        let proof = match who {
            Fighter::Party(m) => u32::from(party[m].proof(status)),
            Fighter::Enemy(_) => 0,
        };
        self.may_have(who, party) && (proof == 0 || self.roll() % 100 >= proof)
    }

    /// `who` has `status` from now on, in place of any before.
    pub(super) fn afflict(&mut self, who: Fighter, status: Status) {
        // Slowed now: what's left of the wait doubles too.
        if status == Status::Slow && self.status(who) != Some(Status::Slow) {
            self.wait[Self::slot(who)] *= 2;
        }
        self.statuses[Self::slot(who)] = Some((status, lasts(status)));
        self.show_status(who);
    }

    /// A bubble over `who`'s head for what they have, if anything.
    pub(super) fn show_status(&mut self, who: Fighter) {
        // Any other stays as long as it does.
        if let Some(status) = self.status(who) {
            self.bubbles[Self::slot(who)] = Some((look(status).1, BUBBLE_TICKS));
        }
    }

    /// Whatever `who` had is gone.
    pub(super) fn cure(&mut self, who: Fighter) {
        if self.status(who) == Some(Status::Slow) {
            self.wait[Self::slot(who)] /= 2;
        }
        self.statuses[Self::slot(who)] = None;
        self.bubbles[Self::slot(who)] = None;
    }

    /// `who`'s turn: what they have for it, a turn less of it left.
    pub(super) fn endure(&mut self, who: Fighter) -> Option<Status> {
        let left = &mut self.statuses[Self::slot(who)];
        let (status, turns) = (*left)?;
        *left = (turns > 1).then_some((status, turns - 1));
        Some(status)
    }

    /// Party member `m`'s turn comes with what they have: HP lost, never
    /// their last; whether the turn's lost too.
    pub(super) fn party_endures(&mut self, m: usize, party: &mut Party) -> bool {
        let Some(status) = self.endure(Fighter::Party(m)) else {
            return false;
        };
        let stats = &mut party[m];
        if let Some(lost) = loses(status, stats.most_hp()) {
            let lost = lost.min(stats.hp.saturating_sub(1));
            stats.hp -= lost;
            if lost > 0 {
                self.popup(self.over(Fighter::Party(m)), lost, Number::Damage);
            }
        }
        matches!(status, Status::Stun | Status::Sleep)
    }

    /// Whether a spell's status sticks this time, its caster having
    /// `mastered` it or not.
    pub(crate) fn status_sticks(&mut self, mastered: bool) -> bool {
        self.sticks(match mastered {
            true => STATUS_CHANCE_MASTERED,
            false => STATUS_CHANCE,
        })
    }

    /// Whether a status sticks, `chance` in a hundred.
    pub(super) fn sticks(&mut self, chance: u32) -> bool {
        #[cfg(test)]
        if self.sure_statuses {
            return true;
        }
        self.roll() % 100 < chance
    }

    /// The bubble over `who`'s head, while it shows.
    pub(super) fn status_bubble(&self, who: Fighter) -> Option<&'static Sheet> {
        self.bubbles[Self::slot(who)].map(|(bubble, _)| bubble)
    }

    /// The colours of the rings around `who`: a boost's, a status's, a
    /// Mirror's and a blow's held back, a monster's bracing itself,
    /// someone's whom it stares at, or holds a blow back for.
    pub(crate) fn rings(&self, who: Fighter) -> heapless::Vec<Rgb565, 6> {
        let (mirror, own) = match who {
            Fighter::Party(m) => {
                let mut held = self.held[MAX_PARTY..].iter().flatten();
                let aimed = held.any(|held| held.at == Some(m));
                (self.mirrors[m], aimed.then_some(STARED_RING))
            }
            Fighter::Enemy(e) => {
                let braced = self.guards(who).then(|| boost_color(Boost::Guard));
                (self.enemies.get(e).map_or(0, |e| e.mirror), braced)
            }
        };
        [
            own,
            self.held[Self::slot(who)].map(|_| HELD_RING),
            self.boost(who).map(boost_color),
            self.status(who).map(|status| look(status).0),
            (mirror > 0).then_some(MIRROR_RING),
            (self.wind.is_some() && matches!(who, Fighter::Party(_))).then_some(WIND_RING),
        ]
        .into_iter()
        .flatten()
        .collect()
    }

    /// The colour of the ring around `who`, while it blinks on: each of
    /// theirs in turn.
    pub fn ring(&self, who: Fighter) -> Option<Rgb565> {
        let rings = self.rings(who);
        let blink = usize::from(self.tick / RING_BLINK);
        if rings.is_empty() || !blink.is_multiple_of(2) {
            return None;
        }
        Some(rings[blink / 2 % rings.len()])
    }
}
