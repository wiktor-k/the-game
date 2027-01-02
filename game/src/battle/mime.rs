//! Mime: what was done last in a battle, done again by someone else, as
//! strong as they are, for nothing.

use super::*;

/// What someone did, that another can do too.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Did {
    Attack,
    Defend,
    Skill(usize),
}

impl Did {
    /// What `skill` is to be copied as, if it can: not what takes a card,
    /// or two of them, or is done once a battle.
    fn skill(skill: usize) -> Option<Self> {
        let copied = !matches!(
            skills::def(skill).kind,
            Kind::Double { .. }
                | Kind::Card
                | Kind::Forage
                | Kind::Redeem { .. }
                | Kind::Call
                | Kind::Wake { .. }
                | Kind::Reveal { .. }
                | Kind::Mime { .. }
                | Kind::Gain(..)
        );
        copied.then_some(Self::Skill(skill))
    }

    /// Its name, as the menus have it.
    pub fn name(self) -> Name {
        match self {
            Self::Attack => Name::Given("Attack"),
            Self::Defend => Name::Given("Defend"),
            Self::Skill(skill) => skills::def(skill).name,
        }
    }
}

impl Battle {
    /// `who` did `what`: there to be copied by the others. What they copied
    /// it from no longer is, so nobody does the same over and over alone.
    pub(super) fn did(&mut self, who: Fighter, what: Did) {
        if let Some(mime) = self.miming.take() {
            for slot in 0..FIGHTERS {
                if self.sees(who, slot, mime) {
                    self.deeds[slot] = None;
                }
            }
        }
        self.done += 1;
        self.deeds[Self::slot(who)] = Some((what, self.done));
    }

    /// The same with a skill, if it's one to be copied.
    pub(super) fn did_skill(&mut self, who: Fighter, skill: usize) {
        if let Some(what) = Did::skill(skill) {
            self.did(who, what);
        }
    }

    /// Whether `who` doing `mime` copies whoever is in `slot`: anyone else,
    /// or only those on their side.
    fn sees(&self, who: Fighter, slot: usize, mime: usize) -> bool {
        let other = self.fighter(slot);
        let allies = skills::def(mime).kind == Kind::Mime { allies: true };
        let side = |f: Fighter| matches!(f, Fighter::Party(_));
        other != who && (!allies || side(other) == side(who))
    }

    /// What `who` would do, doing `mime` now.
    pub(super) fn mimed(&self, who: Fighter, mime: usize) -> Option<Did> {
        let seen = (0..FIGHTERS).filter(|&slot| self.sees(who, slot, mime));
        let last = seen
            .filter_map(|slot| self.deeds[slot])
            .max_by_key(|&(_, n)| n);
        last.map(|(what, _)| what)
    }

    /// Monster `e` does `mime`, if there's something to copy that's of any
    /// use to it now.
    pub(super) fn mimics(&mut self, e: usize, mime: usize) -> Option<Deed> {
        let deed = match self.mimed(Fighter::Enemy(e), mime)? {
            Did::Attack => Deed::Attack(100),
            Did::Defend => Deed::Defend,
            Did::Skill(skill) => {
                // Monsters do a mastered one, or one out of tiles, as the plain
                // one.
                let skill = skills::base(skill);
                let skill = match skills::def(skill).kind {
                    Kind::Star { of, .. } => of,
                    _ => skill,
                };
                if !self.helps(e, skill) {
                    return None;
                }
                Deed::Skill(skill)
            }
        };
        self.miming = Some(mime);
        self.say(format_args!("{}!", skills::def(mime).name));
        Some(deed)
    }

    /// How long party member `m` doing `skill` keeps them, see
    /// [`NORMAL_RANK`]: copying, what's copied.
    pub(super) fn rank_of(&self, m: usize, skill: usize, party: &Party) -> u32 {
        let what = match skills::def(skill).kind {
            Kind::Mime { .. } => self.mimed(Fighter::Party(m), skill),
            _ => Some(Did::Skill(skill)),
        };
        match what {
            Some(Did::Skill(skill)) => party[m].rank(skill).into(),
            Some(Did::Defend) => QUICK_RANK,
            Some(Did::Attack) | None => NORMAL_RANK,
        }
    }
}
