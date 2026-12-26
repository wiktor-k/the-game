//! Timed hits, as in Super Mario RPG: A pressed just as a blow of the
//! party's lands makes it land harder.

use super::*;

/// What being on time adds: one part in so many of what landed.
const EXTRA: u16 = 4;

/// How the blow that's playing is timed, from its start.
#[derive(Default)]
pub(super) struct Timing {
    press: Press,
    /// Whether what lands now is the first of it.
    landing: bool,
    /// Whom the first of it landed on, and how hard.
    landed: heapless::Vec<(Fighter, u16), FIGHTERS>,
    /// Whether what lands now is what being on time adds.
    adding: bool,
}

/// The one press a blow takes.
#[derive(Clone, Copy, Default, PartialEq, Eq)]
enum Press {
    #[default]
    None,
    /// On time: more to come, once it has landed.
    OnTime,
    /// Off, or what it added has landed.
    Spent,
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

impl Battle {
    /// Whether `played` is a blow that can be timed: a strike, a technique
    /// or a spell of the party's.
    fn timed(played: &Played) -> bool {
        let hurts = match played.impact {
            Impact::Strike { .. } | Impact::Tech { .. } => true,
            Impact::Spell { sap, .. } => !sap,
            Impact::Blast { spell, .. } => spell.is_some(),
            _ => false,
        };
        hurts && matches!(played.who, Fighter::Party(_))
    }

    /// A pressed `ticks` into `played`: on time or not, once.
    pub(super) fn press(&mut self, played: &Played, ticks: u16) {
        if Self::timed(played) && self.timing.press == Press::None {
            let window = self.play(played).window();
            self.timing.press = match window.is_some_and(|w| w.contains(&ticks)) {
                true => Press::OnTime,
                false => Press::Spent,
            };
        }
    }

    /// Once a blow of `who`'s that's on time has landed: a quarter more on
    /// whoever the first of it landed on, a golden number each, and its
    /// sound. A monster's strikes are by its own `(timed n)`.
    pub(super) fn add_timed(&mut self, played: &Played, party: &mut Party) -> Option<Sfx> {
        if self.timing.landed.is_empty() || self.timing.press == Press::Spent {
            return None;
        }
        if let (Fighter::Enemy(e), Impact::Strike { .. }) = (played.who, played.impact) {
            let often = u32::from(self.enemies[e].def.timed);
            self.timing.press = match often > 0 && self.roll() % 100 < often {
                true => Press::OnTime,
                false => Press::Spent,
            };
        }
        if self.timing.press != Press::OnTime {
            return None;
        }
        (self.timing.press, self.timing.adding) = (Press::Spent, true);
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
        let open = Self::timed(played) && (*ticks == 0 || self.timing.press == Press::None);
        let window = self.play(played).window().filter(|_| open)?;
        Some(window.contains(&(ticks + 1)))
    }
}
