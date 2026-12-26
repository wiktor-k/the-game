//! Timed hits, as in Super Mario RPG: A pressed just as a blow of the
//! party's lands makes it land harder; just before a monster's does, it's
//! parried, and takes less.

use core::ops::Range;

use super::*;

/// What being on time adds, or a parry takes off: one part in so many of
/// what lands.
const EXTRA: u16 = 4;

/// How the blow that's playing is timed, from its start.
#[derive(Default)]
pub(super) struct Timing {
    press: Press,
    /// Whether what lands now is the first of it.
    landing: bool,
    /// Whom the first of it landed on, and how hard.
    landed: heapless::Vec<(Fighter, u16), FIGHTERS>,
    /// Whether what lands now is what being on time adds; and whether it
    /// has, or won't.
    adding: bool,
    added: bool,
    /// Whether some of what lands now was parried.
    pub(super) parried: bool,
}

/// The one press a blow takes.
#[derive(Clone, Copy, Default, PartialEq, Eq)]
enum Press {
    #[default]
    None,
    OnTime,
    Off,
}

impl Timing {
    /// The first of a blow lands from now, or doesn't any more.
    pub(super) fn lands(&mut self, landing: bool) {
        self.landing = landing && self.landed.is_empty();
    }

    /// A blow landed on `target` for `damage`: remembered if it's the first
    /// of what's playing.
    pub(super) fn landed(&mut self, target: Fighter, damage: u16) {
        if self.landing && !self.adding && damage > 0 {
            let _ = self.landed.push((target, damage));
        }
    }

    /// Whether what lands now is what being on time adds.
    pub(super) fn adding(&self) -> bool {
        self.adding
    }
}

/// Whose a blow that can be timed is.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Side {
    Party,
    /// A monster's, at the party: parried.
    Foe,
}

impl Battle {
    /// Whose blow `played` is, if it's one that can be timed: a strike, a
    /// technique or a spell.
    fn timed(played: &Played) -> Option<Side> {
        let hurts = match played.impact {
            Impact::Strike { .. } | Impact::Tech { .. } => true,
            Impact::Spell { sap, .. } => !sap,
            Impact::Blast { spell, .. } => spell.is_some(),
            _ => false,
        };
        match (played.who, played.target) {
            (Fighter::Party(_), _) if hurts => Some(Side::Party),
            (Fighter::Enemy(_), Fighter::Party(_)) if hurts => Some(Side::Foe),
            _ => None,
        }
    }

    /// When A is on time in `played`, if it's a blow that can be timed.
    fn window(&self, played: &Played) -> Option<Range<u16>> {
        let play = self.play(played);
        match Self::timed(played)? {
            Side::Party => play.window(),
            Side::Foe => play.parry(),
        }
    }

    /// A pressed `ticks` into `played`: on time or not, once.
    pub(super) fn press(&mut self, played: &Played, ticks: u16) {
        if self.timing.press == Press::None
            && let Some(window) = self.window(played)
        {
            self.timing.press = match window.contains(&ticks) {
                true => Press::OnTime,
                false => Press::Off,
            };
        }
    }

    /// Whether `who`, one of the party, parries `played`: not asleep or
    /// stunned.
    pub(super) fn parries(&self, who: Fighter, played: &Played) -> bool {
        self.timing.press == Press::OnTime
            && Self::timed(played) == Some(Side::Foe)
            && matches!(who, Fighter::Party(_))
            && played.reaches(who)
            && !matches!(self.status(who), Some(Status::Sleep | Status::Stun))
    }

    /// How much of `damage` landing on `who` a parry takes off.
    pub(super) fn parried(&self, who: Fighter, damage: u16) -> u16 {
        match self.phase {
            Phase::Act(played, _) if !self.timing.adding && self.parries(who, &played) => {
                damage.div_ceil(EXTRA).min(damage.saturating_sub(1))
            }
            _ => 0,
        }
    }

    /// Once a blow of `who`'s that's on time has landed: a quarter more on
    /// whoever the first of it landed on, a golden number each, and its
    /// sound. A monster's strikes are by its own `(timed n)`.
    pub(super) fn add_timed(&mut self, played: &Played, party: &mut Party) -> Option<Sfx> {
        if self.timing.landed.is_empty() || self.timing.added {
            return None;
        }
        match (played.who, played.impact) {
            (Fighter::Party(_), _) if self.timing.press != Press::OnTime => return None,
            (Fighter::Party(_), _) => {}
            (Fighter::Enemy(e), Impact::Strike { .. }) => {
                let often = u32::from(self.enemies[e].def.timed);
                self.timing.added = often == 0 || self.roll() % 100 >= often;
            }
            _ => self.timing.added = true,
        }
        if self.timing.added {
            return None;
        }
        (self.timing.added, self.timing.adding) = (true, true);
        for (target, damage) in self.timing.landed.clone() {
            self.land(played.who, target, damage.div_ceil(EXTRA), party);
        }
        self.timing.adding = false;
        Some(Sfx::Ding)
    }

    /// For a bot: whether A would be on time now, while a blow that can be
    /// timed plays and none's been pressed.
    #[cfg(test)]
    pub fn on_time(&self) -> Option<bool> {
        let Phase::Act(played, ticks) = &self.phase else {
            return None;
        };
        let open = *ticks == 0 || self.timing.press == Press::None;
        let window = self.window(played).filter(|_| open)?;
        Some(window.contains(&(ticks + 1)))
    }
}
