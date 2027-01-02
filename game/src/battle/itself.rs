//! What gear does by itself in a battle, where its tiles say when: what they say
//! besides is done as it starts, as a strike lands, or as one's struck, once what's
//! going on is over.

use super::*;

/// Something gear is about to do by itself.
#[derive(Clone, Copy, Debug)]
pub(super) struct Pending {
    /// Whose gear it is.
    m: usize,
    skill: usize,
    /// For its MP, or free.
    free: bool,
    /// Who was struck, or struck them; nobody as a battle starts.
    other: Option<Fighter>,
    name: &'static str,
}

/// As much as can wait at once: more is lost.
pub(super) const PENDING: usize = 8;

impl Battle {
    /// It's `when` party member `m`'s gear may do something by itself, to `other`
    /// if it's at a foe: it waits for its turn, if it comes up.
    pub(super) fn itself(&mut self, m: usize, when: Ways, other: Option<Fighter>, party: &Party) {
        for habit in party[m].habits() {
            if !habit.def.written.ways.has(when) {
                continue;
            }
            if let (Habit::Casts { often, free }, Some(skill)) =
                (habit.def.does, habit.laid.casts())
                && self.roll() % 100 < habit.often(often).into()
            {
                let name = habit.def.name;
                let pending = Pending {
                    m,
                    skill,
                    free,
                    other,
                    name,
                };
                let _ = self.pending.push(pending);
            }
        }
    }

    /// The next of what gear's about to do is done, if it can: someone's there for
    /// it, and the MP. Its sound; `None` if there's nothing.
    pub(super) fn do_itself(&mut self, party: &mut Party) -> Option<Option<Sfx>> {
        while !self.pending.is_empty() {
            let it = self.pending.remove(0);
            let stats = &party[it.m];
            let mp = if it.free {
                0
            } else {
                stats.cost(it.skill, None)
            };
            if stats.hp == 0 || stats.called.is_some() || stats.mp < mp {
                continue;
            }
            let Some(target) = self.whom(it, party) else {
                continue;
            };
            party[it.m].mp -= mp;
            let power = party[it.m].power(it.skill, None);
            self.say(format_args!("{}!", it.name));
            return Some(self.perform(party, it.m, (it.skill, power), target));
        }
        None
    }

    /// Whom that's at: the foe it's about, or any, as a battle starts; the worst
    /// off, for healing, if anyone's hurt; or its wearer.
    fn whom(&self, it: Pending, party: &Party) -> Option<Fighter> {
        if !skills::on_party(it.skill) {
            return match it.other {
                Some(other) => Some(other).filter(|&other| self.alive(other, party)),
                None => self.targets().next().map(Fighter::Enemy),
            };
        }
        if !skills::heals(it.skill) {
            return Some(Fighter::Party(it.m));
        }
        let left =
            |m: &usize| u32::from(party[*m].hp) * 100 / u32::from(party[*m].most_hp().max(1));
        let hurt = (0..party.len()).filter(|&m| party[m].hp > 0 && left(&m) < 100);
        hurt.min_by_key(left).map(Fighter::Party)
    }
}
