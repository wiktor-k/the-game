//! Timed hits, as in Super Mario RPG: A pressed just as a blow of the
//! party's lands makes it land harder; just before a monster's does, it's
//! parried, and takes less. A blow of several hits is a try for each,
//! [`Play::try_at`].

use core::ops::Range;

use super::*;

/// What being on time adds, or a parry takes off: one part in so many of
/// what lands.
const EXTRA: u16 = 4;

/// What the player has found out about timing: whether a blow of the party's has
/// ever been on time, and a monster's parried. From then on the buttons say so.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Found {
    pub hit: bool,
    pub block: bool,
}

/// How the blow that's playing is timed, in the try it's in.
#[derive(Default)]
pub(super) struct Timing {
    /// Which try, from 0.
    pub(super) n: usize,
    press: Press,
    /// Whether a monster's own blow is on time, once that's rolled.
    lucky: Option<bool>,
    /// Whether what lands now is the blow's.
    landing: bool,
    /// Whom it landed on, and how hard, nothing added yet.
    landed: heapless::Vec<(Fighter, u16), FIGHTERS>,
    /// Whether what lands now is what being on time adds.
    adding: bool,
    /// When what was parried last landed, in this try or one before.
    pub(super) spared: Option<u16>,
}

/// The one press a try takes.
#[derive(Clone, Copy, Default, PartialEq, Eq)]
enum Press {
    #[default]
    None,
    OnTime,
    Off,
}

impl Timing {
    /// The blow lands from now, or doesn't any more.
    pub(super) fn lands(&mut self, landing: bool) {
        self.landing = landing;
    }

    /// `damage` landed on `target`: remembered if it's the blow's.
    pub(super) fn landed(&mut self, target: Fighter, damage: u16) {
        if self.landing && !self.adding && damage > 0 {
            let _ = self.landed.push((target, damage));
        }
    }

    /// Whether the try just gone was on time.
    pub(super) fn on_time(&self) -> bool {
        self.press == Press::OnTime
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
            // No bomb: a mastered spell, or a double.
            Impact::Blast { spell, .. } => spell.is_some() || played.partner.is_some(),
            _ => false,
        };
        match (played.who, played.target) {
            (Fighter::Party(_), _) if hurts => Some(Side::Party),
            (Fighter::Enemy(_), Fighter::Party(_)) if hurts => Some(Side::Foe),
            _ => None,
        }
    }

    /// Which try `played` is in, `ticks` in, and when A is on time for it, if
    /// it's a blow that can be timed.
    fn window(&self, played: &Played, ticks: u16) -> Option<(usize, Range<u16>)> {
        let play = self.play(played);
        let side = Self::timed(played)?;
        let one = play.try_at(ticks)?;
        let window = match side {
            Side::Party => play.window(&one),
            Side::Foe => play.parry(&one),
        };
        Some((one.n, window))
    }

    /// `played` is `ticks` in, A `pressed` or not: on time or off, once a
    /// try, a new one beginning afresh.
    pub(super) fn time(&mut self, played: &Played, ticks: u16, pressed: bool) {
        let window = self.window(played, ticks);
        let n = window.as_ref().map_or(0, |(n, _)| *n);
        if ticks == 1 || n != self.timing.n {
            self.timing = Timing {
                n,
                spared: self.timing.spared.filter(|_| ticks > 1),
                ..Timing::default()
            };
        }
        if let Some((_, window)) = window
            && pressed
            && self.timing.press == Press::None
        {
            self.timing.press = match window.contains(&ticks) {
                true => Press::OnTime,
                false => Press::Off,
            };
        }
    }

    /// What A does to the blow that's playing, or about to, in a word, once the
    /// player's found out: from its start till there's nothing more to be on time
    /// for.
    pub(super) fn timed_word(&self) -> Option<&'static str> {
        let (played, ticks) = match (self.phase, self.then) {
            (Phase::Act(played, ticks), _) => (played, ticks),
            (Phase::Hop(_), Some((Phase::Act(played, _), _))) => (played, 0),
            _ => return None,
        };
        let word = match Self::timed(&played)? {
            Side::Party => self.found.hit.then_some("HIT")?,
            Side::Foe => {
                let mut party = (0..MAX_PARTY).map(Fighter::Party);
                let may = party.any(|who| self.may_parry(who, &played));
                (self.found.block && may).then_some("BLOCK")?
            }
        };
        // The last try has no end.
        let more = self.play(&played).try_at(ticks)?.within.end < u16::MAX;
        let (_, window) = self.window(&played, ticks)?;
        (more || ticks < window.end).then_some(word)
    }

    /// A ring from A while its word's there, see [`ui::Pad::ripple`]: ticks since
    /// it's time, or if it isn't, since the word came up.
    pub(super) fn timed_ring(&self) -> Option<u32> {
        self.timed_word()?;
        let time = match self.phase {
            Phase::Act(played, ticks) => {
                let window = self.window(&played, ticks).map(|(_, window)| window);
                window
                    .filter(|w| w.contains(&ticks))
                    .map(|w| ticks - w.start)
            }
            _ => None,
        };
        Some(time.unwrap_or(self.worded).into())
    }

    /// Whether `who`, one of the party, parries what lands of `played` in
    /// the try it's in.
    pub(super) fn parries(&self, who: Fighter, played: &Played) -> bool {
        self.timing.on_time() && self.may_parry(who, played)
    }

    /// Whether `who` flinches from what landed of `played` at tick `at`, not
    /// having parried it.
    pub(super) fn flinches(&self, who: Fighter, played: &Played, at: u16) -> bool {
        self.timing.spared != Some(at) || !self.may_parry(who, played)
    }

    /// Whether `played` is a blow at `who`, one of the party, for them to
    /// parry: not asleep or stunned.
    fn may_parry(&self, who: Fighter, played: &Played) -> bool {
        Self::timed(played) == Some(Side::Foe)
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
    /// whoever it landed on, a golden number each, and its sound. A
    /// monster's strikes are by its own `(timed n)`.
    pub(super) fn add_timed(&mut self, played: &Played, party: &mut Party) -> Option<Sfx> {
        if self.timing.landed.is_empty() {
            return None;
        }
        let on_time = match (played.who, played.impact) {
            (Fighter::Party(_), _) => self.timing.on_time(),
            (Fighter::Enemy(e), Impact::Strike { .. }) => {
                let often = u32::from(self.enemies[e].def.timed);
                let lucky =
                    (self.timing.lucky).unwrap_or_else(|| often > 0 && self.roll() % 100 < often);
                self.timing.lucky = Some(lucky);
                lucky
            }
            _ => false,
        };
        if !on_time {
            return None;
        }
        self.timing.adding = true;
        for (target, damage) in core::mem::take(&mut self.timing.landed) {
            self.land(played.who, target, (damage.div_ceil(EXTRA), None), party);
        }
        self.timing.adding = false;
        self.found.hit |= matches!(played.who, Fighter::Party(_));
        Some(Sfx::Ding)
    }

    /// For a bot: whether A would be on time now, while a blow that can be
    /// timed plays and none's been pressed.
    #[cfg(test)]
    pub fn on_time(&self) -> Option<bool> {
        let Phase::Act(played, ticks) = &self.phase else {
            return None;
        };
        let (n, window) = self.window(played, ticks + 1)?;
        let open = *ticks == 0 || n != self.timing.n || self.timing.press == Press::None;
        open.then(|| window.contains(&(ticks + 1)))
    }

    /// For a bot: which try [`Battle::on_time`] is about.
    #[cfg(test)]
    pub fn nth_try(&self) -> Option<usize> {
        let Phase::Act(played, ticks) = &self.phase else {
            return None;
        };
        Some(self.window(played, ticks + 1)?.0)
    }
}
